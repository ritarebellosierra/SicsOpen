use super::financeiro::{filtro_periodo, periodo};
use super::painel::RENOVAVEL;
use super::*;
use crate::app::{ir, tela, App, Saida, R};
use crate::pedido::Pedido;
use crate::texto::{fmt_cep, fmt_data, fmt_doc, fmt_int, fmt_valor, somar_dias};
use crate::vista::{
    acao, cartao, col, col_fixa, col_num, entrada, filtros, nota, tabela_ou, titulo, titulo_com, Bloco, Cartao, Coluna, Tabela,
};
use crate::Res;
use rusqlite::types::Value as Valor;

#[derive(Clone, Copy, PartialEq)]
enum F {
    Txt,
    Data,
    Doc,
    Int,
    /// Dinheiro, somado no rodapé.
    Reais,
}
use F::*;

struct Rel {
    id: &'static str,
    nome: &'static str,
    descricao: &'static str,
    colunas: &'static [(&'static str, F)],
    /// ?1 = de, ?2 = até (sempre preenchidos).
    sql: &'static str,
    /// Dias antes/depois de hoje sugeridos; None = todo o histórico.
    sugestao: Option<(i64, i64)>,
}

const TEL: &str = "coalesce((SELECT group_concat(CASE WHEN ddd<>'' THEN '('||ddd||') ' ELSE '' END||numero,' / ') FROM telefones WHERE cliente_id=c.id AND atual=1),'')";
const JOINS: &str =
    "JOIN clientes c ON c.id=s.cliente_id LEFT JOIN ramos r ON r.id=s.ramo_id LEFT JOIN seguradoras g ON g.id=s.seguradora_id";

const RELATORIOS: &[Rel] = &[
    Rel {
        id: "renovacoes",
        nome: "Apólices para Renovação",
        descricao: "Apólices que vencem no período, com telefone do cliente.",
        colunas: &[("Vencimento", Data), ("Cliente", Txt), ("Telefones", Txt), ("Ramo", Txt), ("Seguradora", Txt), ("Apólice", Txt), ("Prêmio", Reais)],
        sql: "SELECT s.termino,c.nome,{TEL},r.nome,g.nome,s.apolice,s.premio_total_c FROM seguros s {JOINS} WHERE s.termino BETWEEN ?1 AND ?2 AND {RENOVAVEL} ORDER BY s.termino,c.nome_busca",
        sugestao: Some((0, 60)),
    },
    Rel {
        id: "producao-ano",
        nome: "Produção por Período",
        descricao: "Quantidade de apólices e prêmios pelo ano de início.",
        colunas: &[("Ano", Txt), ("Apólices", Int), ("Novas", Int), ("Renovações", Int), ("Prêmio total", Reais), ("Comissão prevista", Reais)],
        sql: "SELECT substr(s.inicio,1,4),count(*),sum(s.tipo='N'),sum(s.tipo='R'),sum(s.premio_total_c),
              sum((SELECT coalesce(sum(comissao_prevista_c),0) FROM parcelas WHERE seguro_id=s.id)) FROM seguros s
              WHERE s.inicio BETWEEN ?1 AND ?2 AND s.tipo<>'E' AND s.cancelado=0 GROUP BY 1 ORDER BY 1 DESC",
        sugestao: None,
    },
    Rel {
        id: "producao-seguradora",
        nome: "Produção por Seguradora",
        descricao: "Apólices e prêmios de cada seguradora no período de início.",
        colunas: &[("Seguradora", Txt), ("Apólices", Int), ("Prêmio total", Reais)],
        sql: "SELECT coalesce(g.nome,'(sem seguradora)'),count(*),sum(s.premio_total_c) FROM seguros s {JOINS} WHERE s.inicio BETWEEN ?1 AND ?2 AND s.tipo<>'E' AND s.cancelado=0 GROUP BY 1 ORDER BY 3 DESC",
        sugestao: None,
    },
    Rel {
        id: "producao-ramo",
        nome: "Produção por Ramo",
        descricao: "Apólices e prêmios de cada ramo no período de início.",
        colunas: &[("Ramo", Txt), ("Apólices", Int), ("Prêmio total", Reais)],
        sql: "SELECT coalesce(r.nome,'(sem ramo)'),count(*),sum(s.premio_total_c) FROM seguros s {JOINS} WHERE s.inicio BETWEEN ?1 AND ?2 AND s.tipo<>'E' AND s.cancelado=0 GROUP BY 1 ORDER BY 3 DESC",
        sugestao: None,
    },
    Rel {
        id: "comissoes",
        nome: "Comissões Recebidas",
        descricao: "Comissões recebidas, por mês e seguradora.",
        colunas: &[("Mês", Txt), ("Seguradora", Txt), ("Lançamentos", Int), ("Comissão", Reais)],
        sql: "SELECT substr(x.data,6,2)||'/'||substr(x.data,1,4),coalesce(g.nome,''),count(*),sum(x.valor_c) FROM comissoes x LEFT JOIN seguradoras g ON g.id=x.seguradora_id
              WHERE x.data BETWEEN ?1 AND ?2 GROUP BY substr(x.data,1,7),2 ORDER BY substr(x.data,1,7) DESC,4 DESC",
        sugestao: None,
    },
    Rel {
        id: "parcelas",
        nome: "Parcelas que estão Vencendo",
        descricao: "Parcelas sem baixa, lançadas no SicsOpen, com vencimento no período.",
        colunas: &[("Vencimento", Data), ("Cliente", Txt), ("Telefones", Txt), ("Apólice", Txt), ("Parcela", Int), ("Valor", Reais)],
        sql: "SELECT p.vencimento,c.nome,{TEL},s.apolice,p.numero,p.valor_c FROM parcelas p JOIN seguros s ON s.id=p.seguro_id JOIN clientes c ON c.id=s.cliente_id
              WHERE p.vencimento BETWEEN ?1 AND ?2 AND p.pago_em='' AND p.situacao_legado IS NULL AND s.cancelado=0 ORDER BY p.vencimento,c.nome_busca",
        sugestao: Some((-365, 30)),
    },
    Rel {
        id: "aniversariantes",
        nome: "Relatório de Aniversariantes",
        descricao: "Clientes que fazem aniversário entre as duas datas.",
        colunas: &[("Dia", Txt), ("Cliente", Txt), ("Nascimento", Data), ("Telefones", Txt), ("E-mail", Txt)],
        sql: "SELECT substr(nascimento,9,2)||'/'||substr(nascimento,6,2),c.nome,nascimento,{TEL},email FROM clientes c WHERE pessoa='F' AND nascimento<>'' AND
              CASE WHEN julianday(?2)-julianday(?1)>=365 THEN 1 WHEN substr(?1,6)<=substr(?2,6) THEN substr(nascimento,6) BETWEEN substr(?1,6) AND substr(?2,6)
              ELSE substr(nascimento,6)>=substr(?1,6) OR substr(nascimento,6)<=substr(?2,6) END ORDER BY substr(nascimento,6),c.nome_busca",
        sugestao: Some((0, 30)),
    },
    Rel {
        id: "clientes",
        nome: "Clientes em Ordem Alfabética",
        descricao: "Todos os clientes com contatos e última vigência no período.",
        colunas: &[("Cliente", Txt), ("CPF/CNPJ", Doc), ("Telefones", Txt), ("E-mail", Txt), ("Apólices", Int), ("Última vigência", Data)],
        sql: "SELECT nome,doc,{TEL},email,(SELECT count(*) FROM seguros WHERE cliente_id=c.id),u FROM
              (SELECT *,coalesce((SELECT max(termino) FROM seguros WHERE cliente_id=clientes.id),'') u FROM clientes) c
              WHERE (u='' AND ?1<='1900-01-01') OR u BETWEEN ?1 AND ?2 ORDER BY nome_busca",
        sugestao: None,
    },
    Rel {
        id: "sinistros",
        nome: "Sinistros por Data de Ocorrência",
        descricao: "Sinistros ocorridos no período.",
        colunas: &[("Ocorrência", Data), ("Cliente", Txt), ("Seguradora", Txt), ("Nº", Txt), ("Situação", Txt), ("Estimado", Reais), ("Indenizado", Reais)],
        sql: "SELECT x.ocorrencia,c.nome,g.nome,x.numero,x.situacao,x.estimado_c,x.indenizado_c FROM sinistros x JOIN seguros s ON s.id=x.seguro_id {JOINS} WHERE x.ocorrencia BETWEEN ?1 AND ?2 ORDER BY x.ocorrencia DESC",
        sugestao: None,
    },
    Rel {
        id: "vencimentos",
        nome: "Apólices por Data de Vencimento",
        descricao: "Todas as apólices que terminam no período.",
        colunas: &[("Vencimento", Data), ("Cliente", Txt), ("Ramo", Txt), ("Seguradora", Txt), ("Apólice", Txt), ("Prêmio", Reais)],
        sql: "SELECT s.termino,c.nome,r.nome,g.nome,s.apolice,s.premio_total_c FROM seguros s {JOINS} WHERE s.termino BETWEEN ?1 AND ?2 AND s.tipo<>'E' AND s.cancelado=0 ORDER BY s.termino DESC,c.nome_busca",
        sugestao: None,
    },
    Rel {
        id: "livro",
        nome: "Livro de Registro de Produção",
        descricao: "Apólices, endossos e propostas pela data de emissão, das mais recentes para as mais antigas.",
        colunas: &[("Emissão", Data), ("Apólice", Txt), ("Segurado", Txt), ("Ramo / seguradora", Txt), ("Início", Data), ("Término", Data), ("Líquido", Reais), ("Total", Reais)],
        sql: "SELECT s.emissao,CASE WHEN s.apolice<>'' THEN s.apolice WHEN s.proposta<>'' THEN 'prop. '||s.proposta ELSE '' END||CASE WHEN s.endosso<>'' THEN ' end. '||s.endosso ELSE '' END,
              c.nome,coalesce(r.nome,'')||' - '||coalesce(g.nome,''),s.inicio,s.termino,s.premio_liquido_c,s.premio_total_c FROM seguros s {JOINS}
              WHERE CASE WHEN s.emissao<>'' THEN s.emissao ELSE s.inicio END BETWEEN ?1 AND ?2 ORDER BY CASE WHEN s.emissao<>'' THEN s.emissao ELSE s.inicio END DESC,s.id DESC",
        sugestao: None,
    },
    Rel {
        id: "nao-emitidas",
        nome: "Apólices e Endossos não Emitidos",
        descricao: "Propostas que ainda não têm número de apólice.",
        colunas: &[("Início", Data), ("Cliente", Txt), ("Ramo", Txt), ("Seguradora", Txt), ("Proposta", Txt), ("Tipo", Txt), ("Prêmio", Reais)],
        sql: "SELECT s.inicio,c.nome,r.nome,g.nome,s.proposta,CASE s.tipo WHEN 'E' THEN 'Endosso' WHEN 'R' THEN 'Renovação' ELSE 'Novo' END,s.premio_total_c FROM seguros s {JOINS} WHERE s.inicio BETWEEN ?1 AND ?2 AND s.cancelado=0 AND s.apolice='' ORDER BY s.inicio DESC",
        sugestao: None,
    },
    Rel {
        id: "com-receber",
        nome: "Comissões a Receber",
        descricao: "Parcelas com comissão prevista e ainda não recebida.",
        colunas: &[("Vencimento", Data), ("Cliente", Txt), ("Seguradora", Txt), ("Apólice", Txt), ("Parcela", Int), ("Valor", Reais), ("Comissão prevista", Reais)],
        sql: "SELECT p.vencimento,c.nome,g.nome,s.apolice,p.numero,p.valor_c,p.comissao_prevista_c FROM parcelas p JOIN seguros s ON s.id=p.seguro_id {JOINS} WHERE p.vencimento BETWEEN ?1 AND ?2 AND p.comissao_prevista_c>0 AND p.comissao_recebida_c=0 AND s.cancelado=0 ORDER BY p.vencimento DESC",
        sugestao: None,
    },
    Rel {
        id: "com-det",
        nome: "Comissões Recebidas - Detalhadas",
        descricao: "Cada lançamento de comissão recebida no período.",
        colunas: &[("Data", Data), ("Segurado", Txt), ("Seguradora", Txt), ("Documento", Txt), ("Parcela", Int), ("Prêmio", Reais), ("Comissão", Reais)],
        sql: "SELECT x.data,x.segurado,coalesce(g.nome,''),x.documento,x.parcela,x.premio_c,x.valor_c FROM comissoes x LEFT JOIN seguradoras g ON g.id=x.seguradora_id WHERE x.data BETWEEN ?1 AND ?2 ORDER BY x.data DESC,x.id",
        sugestao: None,
    },
    Rel {
        id: "resumo",
        nome: "Resumo de Comissões",
        descricao: "Lotes de comissão somados por ano e seguradora.",
        colunas: &[("Ano", Txt), ("Seguradora", Txt), ("Lotes", Int), ("Bruto", Reais), ("Imposto de renda", Reais), ("Líquido", Reais)],
        sql: "SELECT substr(l.data,1,4),coalesce(g.nome,''),count(*),sum(bruto_c),sum(ir_c),sum(liquido_c) FROM lotes_comissao l LEFT JOIN seguradoras g ON g.id=l.seguradora_id WHERE l.data BETWEEN ?1 AND ?2 GROUP BY 1,2 ORDER BY 1 DESC,4 DESC",
        sugestao: None,
    },
    Rel {
        id: "placa",
        nome: "Licenciamento por Final de Placa",
        descricao: "Veículos segurados em ordem do último número da placa.",
        colunas: &[("Final", Txt), ("Placa", Txt), ("Veículo", Txt), ("Cliente", Txt), ("Telefones", Txt), ("Vigência até", Data)],
        sql: "SELECT substr(v.placa,-1),v.placa,v.descricao,c.nome,{TEL},max(s.termino) FROM veiculos v JOIN seguros s ON s.id=v.seguro_id JOIN clientes c ON c.id=s.cliente_id WHERE v.placa<>'' AND s.termino BETWEEN ?1 AND ?2 AND s.cancelado=0 GROUP BY v.placa,c.id ORDER BY 1,2",
        sugestao: None,
    },
    Rel {
        id: "cnh",
        nome: "Vencimento da CNH",
        descricao: "Clientes com carteira de motorista vencendo no período.",
        colunas: &[("Vencimento", Data), ("Cliente", Txt), ("CNH", Txt), ("Categoria", Txt), ("Telefones", Txt)],
        sql: "SELECT c.cnh_vencimento,c.nome,c.cnh,c.cnh_categoria,{TEL} FROM clientes c WHERE c.cnh_vencimento BETWEEN ?1 AND ?2 AND c.cnh_vencimento<>'' ORDER BY c.cnh_vencimento",
        sugestao: None,
    },
    Rel {
        id: "operacao",
        nome: "Produção por Tipo de Operação",
        descricao: "Apólices novas, renovações e endossos no período de início.",
        colunas: &[("Operação", Txt), ("Quantidade", Int), ("Prêmio total", Reais)],
        sql: "SELECT CASE s.tipo WHEN 'E' THEN 'Endosso' WHEN 'R' THEN 'Renovação' ELSE 'Apólice nova' END,count(*),sum(s.premio_total_c) FROM seguros s WHERE s.inicio BETWEEN ?1 AND ?2 AND s.cancelado=0 GROUP BY 1 ORDER BY 2 DESC",
        sugestao: None,
    },
    Rel {
        id: "sin-premio",
        nome: "Sinistro / Prêmio",
        descricao: "Prêmios e indenizações de cada seguradora.",
        colunas: &[("Seguradora", Txt), ("Apólices", Int), ("Prêmio total", Reais), ("Sinistros", Int), ("Indenizado", Reais)],
        sql: "SELECT coalesce(g.nome,''),count(*),sum(s.premio_total_c),sum((SELECT count(*) FROM sinistros WHERE seguro_id=s.id)),sum((SELECT coalesce(sum(indenizado_c),0) FROM sinistros WHERE seguro_id=s.id)) FROM seguros s {JOINS} WHERE s.inicio BETWEEN ?1 AND ?2 AND s.cancelado=0 GROUP BY 1 ORDER BY 5 DESC,3 DESC",
        sugestao: None,
    },
    Rel {
        id: "nao-renovadas",
        nome: "Apólices que não foram Renovadas",
        descricao: "Venceram no período e não têm renovação lançada.",
        colunas: &[("Vencimento", Data), ("Cliente", Txt), ("Telefones", Txt), ("Ramo", Txt), ("Seguradora", Txt), ("Apólice", Txt)],
        sql: "SELECT s.termino,c.nome,{TEL},r.nome,g.nome,s.apolice FROM seguros s {JOINS} WHERE s.termino BETWEEN ?1 AND ?2 AND s.termino<date('now','localtime') AND s.tipo<>'E' AND s.cancelado=0 AND NOT EXISTS(SELECT 1 FROM seguros n WHERE n.cadeia=s.cadeia AND n.cadeia<>'' AND n.termino>s.termino) ORDER BY s.termino DESC",
        sugestao: None,
    },
    Rel {
        id: "telemarketing",
        nome: "Relatório para Tele-marketing",
        descricao: "Clientes com telefones e os ramos que já tiveram; filtra pela última vigência.",
        colunas: &[("Cliente", Txt), ("Telefones", Txt), ("E-mail", Txt), ("Ramos", Txt), ("Última vigência", Data)],
        sql: "SELECT c.nome,{TEL},c.email,(SELECT group_concat(DISTINCT r.nome) FROM seguros s JOIN ramos r ON r.id=s.ramo_id WHERE s.cliente_id=c.id),u FROM (SELECT *,coalesce((SELECT max(termino) FROM seguros WHERE cliente_id=clientes.id),'') u FROM clientes) c WHERE (u='' AND ?1<='1900-01-01') OR u BETWEEN ?1 AND ?2 ORDER BY nome_busca",
        sugestao: None,
    },
    Rel {
        id: "cpf",
        nome: "Clientes em Ordem de CPF/CNPJ",
        descricao: "Todos os clientes com documento. O período não altera a lista.",
        colunas: &[("CPF/CNPJ", Doc), ("Cliente", Txt), ("Nascimento", Data)],
        sql: "SELECT c.doc,c.nome,c.nascimento FROM clientes c WHERE c.doc<>'' AND ?1<=?2 ORDER BY length(c.doc),c.doc",
        sugestao: None,
    },
    Rel {
        id: "canceladas",
        nome: "Apólices Canceladas",
        descricao: "Apólices e endossos cancelados, pela data de início.",
        colunas: &[("Início", Data), ("Cliente", Txt), ("Ramo", Txt), ("Seguradora", Txt), ("Apólice", Txt), ("Motivo", Txt)],
        sql: "SELECT s.inicio,c.nome,r.nome,g.nome,s.apolice,s.movimento FROM seguros s {JOINS} WHERE s.inicio BETWEEN ?1 AND ?2 AND s.cancelado=1 ORDER BY s.inicio DESC",
        sugestao: None,
    },
    Rel {
        id: "cia-ramo",
        nome: "Seguradoras por Ramo",
        descricao: "Quantidade e prêmio de cada seguradora em cada ramo.",
        colunas: &[("Ramo", Txt), ("Seguradora", Txt), ("Apólices", Int), ("Prêmio total", Reais)],
        sql: "SELECT coalesce(r.nome,''),coalesce(g.nome,''),count(*),sum(s.premio_total_c) FROM seguros s {JOINS} WHERE s.inicio BETWEEN ?1 AND ?2 AND s.tipo<>'E' AND s.cancelado=0 GROUP BY 1,2 ORDER BY 1,3 DESC",
        sugestao: None,
    },
];

pub fn rota(a: &mut App, p: &Pedido, r: &[&str]) -> R {
    match r {
        [] => {
            let um = |nome: &str, id: &str, descricao: &str| Cartao {
                descricao: descricao.to_string(),
                ..cartao(nome, format!("/relatorios/{id}"))
            };
            let cartoes = RELATORIOS
                .iter()
                .map(|x| um(x.nome, x.id, x.descricao))
                .chain([um("Etiquetas", "etiquetas", "Etiquetas de endereço para mala direta, prontas para imprimir.")])
                .collect();
            tela("Relatórios", "/relatorios", vec![titulo("Relatórios"), Bloco::Cartoes(cartoes)])
        }
        ["etiquetas"] => etiquetas(a, p),
        [id] => match RELATORIOS.iter().find(|x| x.id == *id) {
            Some(x) => relatorio(a, p, x, false),
            None => Ok(Saida::NaoAchei),
        },
        [id, "planilha"] if p.post => match RELATORIOS.iter().find(|x| x.id == *id) {
            Some(x) => relatorio(a, p, x, true),
            None => Ok(Saida::NaoAchei),
        },
        _ => Ok(Saida::NaoAchei),
    }
}

fn celula(f: F, v: &Valor) -> String {
    let s = crate::legado::texto_de(v);
    match (f, v) {
        (Data, _) => fmt_data(&s),
        (Doc, _) => fmt_doc(&s),
        (Reais, Valor::Integer(i)) => fmt_valor(*i),
        (Int, Valor::Integer(i)) => fmt_int(*i),
        _ => s,
    }
}

fn csv(f: F, s: &str) -> String {
    // Textos que a planilha interpretaria como fórmula ganham um apóstrofo.
    let s = if f == Txt && s.starts_with(['=', '@', '+', '-', '\t', '\r']) { format!("'{s}") } else { s.to_string() };
    if s.contains([';', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

fn relatorio(a: &mut App, p: &Pedido, x: &Rel, planilha: bool) -> R {
    let (de, ate) = periodo(a, p);
    let mut q = p.clone();
    let (de, ate) = match (de, ate, x.sugestao) {
        (None, None, Some((i, f))) => {
            let (i, f) = (somar_dias(&a.hoje, i).unwrap_or_default(), somar_dias(&a.hoje, f).unwrap_or_default());
            q.q.definir("de", fmt_data(&i));
            q.q.definir("ate", fmt_data(&f));
            (i, f)
        }
        (d, t, _) => (d.unwrap_or_else(|| "1900-01-01".into()), t.unwrap_or_else(|| "9999-12-31".into())),
    };
    let sql = x.sql.replace("{TEL}", TEL).replace("{JOINS}", JOINS).replace("{RENOVAVEL}", RENOVAVEL);
    let mut st = a.c.prepare_cached(&sql)?;
    let linhas: Vec<Vec<Valor>> =
        st.query_map([&de, &ate], |r| (0..x.colunas.len()).map(|i| r.get::<_, Valor>(i)).collect())?.collect::<Result<_, _>>()?;
    let somas: Vec<i64> =
        (0..x.colunas.len()).map(|i| linhas.iter().map(|l| if let Valor::Integer(v) = l[i] { v } else { 0 }).sum()).collect();
    drop(st);
    if planilha {
        // Separador ; e BOM: abre certo no LibreOffice e no Excel em português.
        let mut s = String::from("\u{feff}");
        s.push_str(&x.colunas.iter().map(|c| csv(Txt, c.0)).collect::<Vec<_>>().join(";"));
        for l in &linhas {
            s.push_str("\r\n");
            s.push_str(&l.iter().zip(x.colunas).map(|(v, c)| csv(c.1, &celula(c.1, v))).collect::<Vec<_>>().join(";"));
        }
        s.push_str("\r\n");
        std::fs::create_dir_all(&a.docs)?;
        let hora: String = a.c.query_row("SELECT strftime('%Y-%m-%d_%H%M%S','now','localtime')", [], |r| r.get(0))?;
        let arq = a.docs.join(format!("{}_{hora}.csv", x.id));
        std::fs::write(&arq, s)?;
        crate::banco::restringir(&arq, 0o600);
        return ir(format!("Planilha salva em {}", arq.display()), format!("/relatorios/{}{}", x.id, p.q.com("p", "")));
    }
    let colunas: Vec<Coluna> = x
        .colunas
        .iter()
        .map(|(nome, f)| match f {
            Reais | Int => col_num(*nome),
            Data | Doc => col_fixa(*nome),
            Txt => col(*nome),
        })
        .collect();
    let tem_soma = x.colunas.iter().any(|c| c.1 == Reais);
    // Na tela, em partes; a impressão traz tudo.
    let total = linhas.len();
    let inteiro = p.q.get("imprimir") == "1";
    let pag = (p.q.i("p").unwrap_or(1).max(1) as usize).min(total.div_ceil(PAGINA_RELATORIO).max(1));
    let parte = if inteiro { &linhas[..] } else { &linhas[((pag - 1) * PAGINA_RELATORIO).min(total)..(pag * PAGINA_RELATORIO).min(total)] };
    let mut tabela =
        Tabela::new(colunas, parte.iter().map(|l| l.iter().zip(x.colunas).map(|(v, c)| celula(c.1, v).into()).collect()).collect());
    if tem_soma {
        tabela.rodape = x
            .colunas
            .iter()
            .enumerate()
            .map(|(i, c)| match (i, c.1) {
                (0, _) => "Total".into(),
                (_, Reais) => fmt_valor(somas[i]),
                _ => String::new(),
            })
            .collect();
    }
    let mut m = vec![
        titulo_com(x.nome, vec![acao("Salvar planilha", format!("/relatorios/{}/planilha{}", x.id, q.q.com("p", ""))), botao_imprimir()]),
        nota(x.descricao),
        filtros(filtro_periodo(&q).into(), "Atualizar").into(),
        tabela_ou(tabela, "Nada neste período."),
    ];
    if total > PAGINA_RELATORIO && !inteiro {
        let endereco = format!("/relatorios/{}", x.id);
        m.push(paginas_de(&endereco, &q.q, pag as i64, total as i64, PAGINA_RELATORIO as i64));
    }
    m.push(nota(format!("{} linha(s) · emitido em {}", fmt_int(total as i64), fmt_data(&a.hoje))));
    tela(x.nome, "/relatorios", m)
}

/// Etiquetas por página na tela.
const ETIQUETAS: usize = 60;

fn etiquetas(a: &App, p: &Pedido) -> R {
    let quem = p.q.get("quem");
    let cond = match quem {
        "mes" => "c.pessoa='F' AND substr(c.nascimento,6,2)=substr(?1,6,2)",
        "todos" => "?1<>''",
        _ => "EXISTS(SELECT 1 FROM seguros s WHERE s.cliente_id=c.id AND s.cancelado=0 AND ?1 BETWEEN s.inicio AND s.termino)",
    };
    let l: Vec<[String; 5]> = consulta_etiquetas(a, cond)?;
    let total = l.len();
    let inteiro = p.q.get("imprimir") == "1";
    let pag = (p.q.i("p").unwrap_or(1).max(1) as usize).min(total.div_ceil(ETIQUETAS).max(1));
    let parte = if inteiro { &l[..] } else { &l[((pag - 1) * ETIQUETAS).min(total)..(pag * ETIQUETAS).min(total)] };
    let quais = [("vigentes", "Clientes com apólice vigente"), ("mes", "Aniversariantes do mês"), ("todos", "Todos os clientes")];
    let mut m = vec![
        titulo_com("Etiquetas", vec![botao_imprimir()]),
        filtros(vec![entrada("quem", "Para quem", quem).opcoes(quais).largura(3)], "Mostrar").into(),
    ];
    if l.is_empty() {
        m.push(vazio("Nenhum cliente com endereço completo nesta seleção."));
    } else {
        let etiquetas = parte
            .iter()
            .map(|[n, rua, bairro, cid, cep]| vec![n.clone(), rua.clone(), bairro.clone(), cid.clone(), format!("CEP {}", fmt_cep(cep))])
            .collect();
        m.push(Bloco::Etiquetas(etiquetas));
        m.push(paginas_de("/relatorios/etiquetas", &p.q, pag as i64, total as i64, ETIQUETAS as i64));
    }
    tela("Etiquetas", "/relatorios", m)
}

fn consulta_etiquetas(a: &App, cond: &str) -> Res<Vec<[String; 5]>> {
    let mut st = a.c.prepare_cached(&format!(
        "SELECT c.nome,e.logradouro||CASE WHEN e.numero<>'' THEN ', '||e.numero ELSE '' END||CASE WHEN e.complemento<>'' THEN ' '||e.complemento ELSE '' END,
           e.bairro,e.cidade||CASE WHEN e.uf<>'' THEN ' - '||e.uf ELSE '' END,e.cep
         FROM clientes c JOIN enderecos e ON e.id=(SELECT id FROM enderecos WHERE cliente_id=c.id AND logradouro<>'' AND cep<>'' ORDER BY atual DESC,id LIMIT 1)
         WHERE {cond} ORDER BY c.nome_busca"
    ))?;
    let v = st.query_map([&a.hoje], |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?]))?.collect::<Result<_, _>>()?;
    Ok(v)
}
