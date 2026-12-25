use super::cadastro::{self, campo, exigido, Entidade, Tipo};
use super::clientes::{divergencias, nome as nome_cliente};
use super::*;
use crate::app::{ir, tela, App, Saida, R};
use crate::pedido::Pedido;
use crate::texto::{self, fmt_data, fmt_decimal, ler_data, somar_meses};
use crate::vista::{
    acao, botao, col, col_fixa, col_num, entrada, filtros, link, nota, paragrafo, secao, secao_com, selo as etiqueta, t, tabela_ou, titulo,
    Bloco, Celula, Cor, Tabela, Trecho,
};
use crate::Res;
use rusqlite::{params, params_from_iter, types::Value as Valor, OptionalExtension};

// Mais usadas primeiro: as listas são longas.
pub const SEGURADORAS: &str =
    "SELECT g.id,g.nome FROM seguradoras g LEFT JOIN (SELECT seguradora_id k,count(*) n FROM seguros GROUP BY 1) u ON u.k=g.id \
     ORDER BY coalesce(u.n,0) DESC,g.nome COLLATE NOCASE";
pub const RAMOS: &str = "SELECT g.id,g.nome FROM ramos g LEFT JOIN (SELECT ramo_id k,count(*) n FROM seguros GROUP BY 1) u ON u.k=g.id \
     ORDER BY coalesce(u.n,0) DESC,g.nome COLLATE NOCASE";
const FORMAS: &str =
    "SELECT g.id,g.nome FROM formas_pagamento g LEFT JOIN (SELECT forma_id k,count(*) n FROM seguros GROUP BY 1) u ON u.k=g.id \
     ORDER BY coalesce(u.n,0) DESC,g.nome COLLATE NOCASE";
const TIPOS: &[(&str, &str)] = &[("N", "Seguro novo"), ("R", "Renovação"), ("E", "Endosso")];

static SEGURO: Entidade = Entidade {
    tabela: "seguros",
    nome: "apólice",
    campos: &[
        exigido("tipo", "Tipo", Tipo::Opcoes(TIPOS), 2),
        exigido("ramo_id", "Ramo", Tipo::Ref(RAMOS), 2),
        exigido("seguradora_id", "Seguradora", Tipo::Ref(SEGURADORAS), 2),
        campo("proposta", "Nº da proposta", Tipo::Texto, 2),
        campo("apolice", "Nº da apólice", Tipo::Texto, 2),
        campo("endosso", "Nº do endosso", Tipo::Texto, 1),
        campo("emissao", "Emissão", Tipo::Data, 1),
        exigido("inicio", "Início da vigência", Tipo::Data, 2),
        exigido("termino", "Término da vigência", Tipo::Data, 2),
        campo("movimento", "Motivo do endosso", Tipo::Texto, 2),
        campo("premio_liquido_c", "Prêmio líquido (R$)", Tipo::Dinheiro, 1),
        campo("adicional_c", "Adicional (R$)", Tipo::Dinheiro, 1),
        campo("custo_c", "Custo de apólice (R$)", Tipo::Dinheiro, 1),
        campo("iof_pc", "IOF (%)", Tipo::Decimal, 1),
        campo("premio_total_c", "Prêmio total (R$)", Tipo::Dinheiro, 1),
        campo("comissao_pc", "Comissão (%)", Tipo::Decimal, 1),
        campo("forma_id", "Forma de pagamento", Tipo::Ref(FORMAS), 3),
        campo("qt_parcelas", "Parcelas", Tipo::Inteiro, 1),
        campo("susep", "SUSEP", Tipo::Texto, 2),
        campo("cancelado", "Cancelada", Tipo::SimNao, 1),
        campo("nao_renovar", "Não renovar", Tipo::SimNao, 1),
        campo("obs", "Observações", Tipo::Area, 6),
    ],
};
static VEICULO: Entidade = Entidade {
    tabela: "veiculos",
    nome: "veículo",
    campos: &[
        exigido("descricao", "Veículo (marca e modelo)", Tipo::Texto, 4),
        campo("placa", "Placa", Tipo::Codigo, 1),
        campo("cor", "Cor", Tipo::Texto, 1),
        campo("chassi", "Chassi", Tipo::Codigo, 2),
        campo("renavam", "Renavam", Tipo::Digitos, 2),
        campo("ano_fab", "Ano fabricação", Tipo::Inteiro, 1),
        campo("ano_mod", "Ano modelo", Tipo::Inteiro, 1),
        campo("cidade", "Cidade onde circula", Tipo::Texto, 2),
        campo("bonus", "Classe de bônus", Tipo::Inteiro, 1),
        campo("franquia_c", "Franquia (R$)", Tipo::Dinheiro, 1),
        campo("premio_c", "Prêmio do item (R$)", Tipo::Dinheiro, 2),
        campo("is_casco_c", "Casco (R$)", Tipo::Dinheiro, 1),
        campo("is_dm_c", "Danos materiais (R$)", Tipo::Dinheiro, 1),
        campo("is_dp_c", "Danos corporais (R$)", Tipo::Dinheiro, 1),
        campo("is_dmo_c", "Danos morais (R$)", Tipo::Dinheiro, 1),
        campo("is_app_morte_c", "APP morte (R$)", Tipo::Dinheiro, 1),
        campo("is_app_inv_c", "APP invalidez (R$)", Tipo::Dinheiro, 1),
        campo("obs", "Observações", Tipo::Area, 6),
    ],
};
static RISCO: Entidade = Entidade {
    tabela: "riscos",
    nome: "local segurado",
    campos: &[
        exigido("local", "Endereço do local segurado", Tipo::Texto, 6),
        campo("atividade", "Atividade", Tipo::Texto, 3),
        campo("bens", "Bens", Tipo::Texto, 3),
        campo("obs", "Observações", Tipo::Area, 6),
    ],
};
static COBERTURA: Entidade = Entidade {
    tabela: "coberturas",
    nome: "cobertura",
    campos: &[
        exigido("descricao", "Cobertura", Tipo::Texto, 3),
        campo("is_c", "Importância segurada (R$)", Tipo::Dinheiro, 1),
        campo("premio_c", "Prêmio (R$)", Tipo::Dinheiro, 1),
        campo("franquia", "Franquia", Tipo::Texto, 1),
    ],
};
static DETALHE: Entidade = Entidade {
    tabela: "detalhes",
    nome: "detalhe",
    campos: &[
        exigido("grupo", "Grupo (condutores, cláusulas, acessórios…)", Tipo::Texto, 2),
        exigido("nome", "Descrição", Tipo::Texto, 4),
        campo("valor", "Informação", Tipo::Area, 6),
    ],
};
static PARCELA: Entidade = Entidade {
    tabela: "parcelas",
    nome: "parcela",
    campos: &[
        exigido("numero", "Número", Tipo::Inteiro, 1),
        exigido("vencimento", "Vencimento", Tipo::Data, 1),
        campo("valor_c", "Valor (R$)", Tipo::Dinheiro, 1),
        campo("pago_em", "Paga em", Tipo::Data, 1),
        campo("meio", "Meio de pagamento", Tipo::Texto, 2),
        campo("documento", "Documento / banco", Tipo::Texto, 3),
        campo("comissao_prevista_c", "Comissão prevista (R$)", Tipo::Dinheiro, 1),
        campo("comissao_recebida_c", "Comissão recebida (R$)", Tipo::Dinheiro, 1),
        campo("comissao_em", "Recebida em", Tipo::Data, 1),
    ],
};

fn filho(n: &str) -> Option<&'static Entidade> {
    match n {
        "veiculos" => Some(&VEICULO),
        "riscos" => Some(&RISCO),
        "coberturas" => Some(&COBERTURA),
        "detalhes" => Some(&DETALHE),
        "parcelas" => Some(&PARCELA),
        _ => None,
    }
}

pub fn rota(a: &mut App, p: &Pedido, r: &[&str]) -> R {
    match r {
        [] => lista(a, p),
        ["novo"] => match p.q.i("cliente") {
            Some(c) if nome_cliente(a, c)?.is_some() => editar(a, p, None, c),
            _ => ir("Escolha primeiro o cliente e use “Nova apólice”.", "/clientes"),
        },
        [id, resto @ ..] => {
            let Ok(id) = id.parse::<i64>() else { return Ok(Saida::NaoAchei) };
            let cli: Option<i64> = a.c.query_row("SELECT cliente_id FROM seguros WHERE id=?1", [id], |r| r.get(0)).optional()?;
            let Some(cli) = cli else { return Ok(Saida::NaoAchei) };
            match resto {
                [] => ver(a, id, cli),
                ["editar"] => editar(a, p, Some(id), cli),
                ["renovar"] if p.post => renovar(a, id),
                ["parcelar"] if p.post => {
                    let n = gerar_parcelas(a, id)?;
                    ir(format!("{n} parcela(s) gerada(s)."), format!("/seguros/{id}"))
                }
                ["excluir"] => excluir(a, p, id, cli),
                [t, item] => match filho(t) {
                    Some(e) => item_filho(a, p, id, e, item),
                    None => Ok(Saida::NaoAchei),
                },
                [t, item, "excluir"] if p.post => match filho(t) {
                    Some(e) => {
                        a.c.execute(&format!("DELETE FROM {} WHERE id=?1 AND seguro_id=?2", e.tabela), params![item, id])?;
                        ir("Excluído.", format!("/seguros/{id}"))
                    }
                    None => Ok(Saida::NaoAchei),
                },
                _ => Ok(Saida::NaoAchei),
            }
        }
    }
}

pub fn selo(cancelado: bool, inicio: &str, termino: &str, hoje: &str) -> Trecho {
    if cancelado {
        etiqueta("cancelada", Cor::Ruim)
    } else if termino < hoje {
        etiqueta("encerrada", Cor::Neutra)
    } else if inicio > hoje {
        etiqueta("futura", Cor::Alerta)
    } else {
        etiqueta("vigente", Cor::Ok)
    }
}

struct Linha {
    id: i64,
    cli: i64,
    cliente: String,
    ramo: String,
    cia: String,
    tipo: String,
    apolice: String,
    objeto: String,
    inicio: String,
    termino: String,
    premio: i64,
    cancelado: bool,
}

/// Tabela de apólices para uma condição sobre `s` (seguros) e `c` (clientes).
pub fn tabela(a: &App, cond: &str, v: &[Valor], ordem: &str, limite: i64, salto: i64, com_cliente: bool) -> Res<Bloco> {
    let mut st = a.c.prepare_cached(&format!(
        "SELECT s.id,c.id,c.nome,coalesce(r.nome,''),coalesce(g.nome,''),s.tipo,CASE WHEN s.apolice<>'' THEN s.apolice WHEN s.proposta<>'' THEN 'prop. '||s.proposta ELSE '' END,
          coalesce((SELECT descricao||CASE WHEN placa<>'' THEN ' · '||placa ELSE '' END FROM veiculos WHERE seguro_id=s.id ORDER BY item LIMIT 1),
                   (SELECT local FROM riscos WHERE seguro_id=s.id ORDER BY item LIMIT 1),''),
          s.inicio,s.termino,s.premio_total_c,s.cancelado
         FROM seguros s JOIN clientes c ON c.id=s.cliente_id LEFT JOIN ramos r ON r.id=s.ramo_id LEFT JOIN seguradoras g ON g.id=s.seguradora_id
         WHERE {cond} ORDER BY {ordem} LIMIT {limite} OFFSET {salto}"
    ))?;
    let l: Vec<Linha> = st
        .query_map(params_from_iter(v), |r| {
            Ok(Linha {
                id: r.get(0)?,
                cli: r.get(1)?,
                cliente: r.get(2)?,
                ramo: r.get(3)?,
                cia: r.get(4)?,
                tipo: r.get(5)?,
                apolice: r.get(6)?,
                objeto: r.get(7)?,
                inicio: r.get(8)?,
                termino: r.get(9)?,
                premio: r.get(10)?,
                cancelado: r.get(11)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    let mut colunas =
        vec![col_fixa("Vigência"), col("Ramo / seguradora"), col("Apólice"), col("Objeto"), col_num("Prêmio"), col_fixa("Situação")];
    if com_cliente {
        colunas.insert(1, col("Cliente"));
    }
    let linhas = l
        .iter()
        .map(|x| {
            let tipo = match x.tipo.as_str() {
                "E" => etiqueta("endosso", Cor::Neutra),
                "R" => t("renovação").fraco(),
                _ => t(""),
            };
            let mut c: Vec<Celula> = vec![
                Celula::de(vec![vec![link(fmt_data(&x.inicio), format!("/seguros/{}", x.id))], vec![t(fmt_data(&x.termino))]]),
                Celula::de(vec![vec![t(&x.ramo)], vec![t(&x.cia).fraco()]]),
                Celula::de(vec![vec![t(&x.apolice)], vec![tipo]]),
                (&x.objeto).into(),
                reais(x.premio).into(),
                selo(x.cancelado, &x.inicio, &x.termino, &a.hoje).into(),
            ];
            if com_cliente {
                c.insert(1, link(&x.cliente, format!("/clientes/{}", x.cli)).into());
            }
            c
        })
        .collect();
    Ok(tabela_ou(Tabela::new(colunas, linhas), "Nenhuma apólice."))
}

fn lista(a: &mut App, p: &Pedido) -> R {
    let q = &p.q;
    let mut cond = vec!["1=1".to_string()];
    let mut v: Vec<Valor> = Vec::new();
    let mut com = |c: &str, x: Valor| {
        v.push(x);
        cond.push(c.replace('?', &format!("?{}", v.len())));
    };
    let texto_q = q.get("q");
    if !texto_q.is_empty() {
        let limpo: String = texto_q.to_uppercase().chars().filter(|c| c.is_alphanumeric()).collect();
        com("(instr(s.apolice,?)>0 OR instr(s.proposta,?)>0 OR EXISTS(SELECT 1 FROM veiculos x WHERE x.seguro_id=s.id AND (instr(x.placa,?)>0 OR instr(x.chassi,?)>0)) OR instr(replace(upper(c.nome_busca),' ',''),?)>0)", Valor::Text(limpo));
    }
    for (k, col) in [("ramo", "s.ramo_id=?"), ("cia", "s.seguradora_id=?")] {
        if let Some(i) = q.i(k) {
            com(col, Valor::Integer(i));
        }
    }
    let hoje = Valor::Text(a.hoje.clone());
    let sit = q.get("situacao");
    match sit {
        "vigentes" => com("s.cancelado=0 AND s.tipo<>'E' AND ? BETWEEN s.inicio AND s.termino", hoje),
        "encerradas" => com("s.termino<?", hoje),
        "canceladas" => com("s.cancelado=?", Valor::Integer(1)),
        "renovar" => com(&format!("s.termino>=date(?,'-30 days') AND {}", super::painel::RENOVAVEL), hoje),
        _ => {}
    }
    let mut invalida = false;
    for (k, c) in [("de", "s.termino>=?"), ("ate", "s.termino<=?")] {
        if !q.get(k).is_empty() {
            match ler_data(q.get(k)) {
                Some(d) => com(c, Valor::Text(d)),
                None => invalida = true,
            }
        }
    }
    let cond = cond.join(" AND ");
    let (total, soma): (i64, i64) =
        a.c.prepare_cached(&format!(
            "SELECT count(*),coalesce(sum(s.premio_total_c),0) FROM seguros s JOIN clientes c ON c.id=s.cliente_id WHERE {cond}"
        ))?
        .query_row(params_from_iter(&v), |r| Ok((r.get(0)?, r.get(1)?)))?;
    let pag = q.i("p").unwrap_or(1).max(1);
    let ordem = if sit == "renovar" { "s.termino,s.id" } else { "s.termino DESC,s.id DESC" };
    let resultado = tabela(a, &cond, &v, ordem, PAGINA, (pag - 1) * PAGINA, true)?;
    let ramos = cadastro::opcoes(&a.c, "SELECT id,nome FROM ramos WHERE id IN (SELECT ramo_id FROM seguros) ORDER BY nome")?;
    let cias = cadastro::opcoes(&a.c, "SELECT id,nome FROM seguradoras WHERE id IN (SELECT seguradora_id FROM seguros) ORDER BY nome")?;
    if invalida {
        a.avisar(false, "Data inválida no filtro. Use dia/mês/ano.");
    }
    let lista = |id: &str, rot: &str, op: Vec<(String, String)>| {
        entrada(id, rot, q.get(id)).opcoes(std::iter::once((String::new(), "Todos".to_string())).chain(op))
    };
    let sits =
        [("", "Todas"), ("vigentes", "Vigentes"), ("renovar", "A renovar"), ("encerradas", "Encerradas"), ("canceladas", "Canceladas")];
    let mut form = filtros(
        vec![
            entrada("q", "Cliente, nº da apólice, placa ou chassi", texto_q).largura(3).foco(true),
            entrada("situacao", "Situação", sit).opcoes(sits),
            lista("ramo", "Ramo", ramos),
            lista("cia", "Seguradora", cias),
            entrada("de", "Vence de", q.get("de")).dica("dd/mm/aaaa").largura(1),
            entrada("ate", "até", q.get("ate")).dica("dd/mm/aaaa").largura(1),
        ],
        "Filtrar",
    );
    form.botoes = vec![botao("Limpar", "/seguros")];
    let m = vec![
        titulo("Apólices"),
        form.into(),
        resultado,
        nota(format!("Soma dos prêmios: {}", texto::fmt_reais(soma))),
        paginas("/seguros", q, pag, total),
    ];
    tela("Apólices", "/seguros", m)
}

/// Total = (líquido + adicional + custo) × (1 + IOF), a mesma conta do SICS.
pub fn total(liquido: i64, adicional: i64, custo: i64, iof: f64) -> i64 {
    ((liquido + adicional + custo) as f64 * (1.0 + iof / 100.0)).round() as i64
}

fn editar(a: &mut App, p: &Pedido, id: Option<i64>, cli: i64) -> R {
    let mut erros = Vec::new();
    let mut f = p.f.clone();
    let voltar = id.map_or(format!("/clientes/{cli}"), |i| format!("/seguros/{i}"));
    if p.post {
        match cadastro::validar(&SEGURO, &f) {
            Ok(mut v) => {
                let pos = |c: &str| SEGURO.campos.iter().position(|x| x.col == c).unwrap();
                let int = |v: &[Valor], c: &str| if let Valor::Integer(i) = v[pos(c)] { i } else { 0 };
                let (ini, fim) = (ler_data(f.get("inicio")).unwrap_or_default(), ler_data(f.get("termino")).unwrap_or_default());
                let n = int(&v, "qt_parcelas");
                if fim < ini {
                    erros.push(("termino", "O término é antes do início.".into()));
                } else if !(0..=120).contains(&n) {
                    erros.push(("qt_parcelas", "Entre 1 e 120.".into()));
                } else {
                    v[pos("qt_parcelas")] = Valor::Integer(n.max(1));
                    if int(&v, "premio_total_c") == 0 {
                        let iof = if let Valor::Real(r) = v[pos("iof_pc")] { r } else { 0.0 };
                        v[pos("premio_total_c")] =
                            Valor::Integer(total(int(&v, "premio_liquido_c"), int(&v, "adicional_c"), int(&v, "custo_c"), iof));
                    }
                    let agora: String = a.c.query_row("SELECT datetime('now','localtime')", [], |r| r.get(0))?;
                    let tx = a.c.unchecked_transaction()?;
                    let novo =
                        cadastro::gravar(&tx, &SEGURO, id, v, &[("cliente_id", Valor::Integer(cli)), ("alterado_em", Valor::Text(agora))])?;
                    if id.is_none() {
                        tx.execute("UPDATE seguros SET cadeia='S'||id WHERE id=?1", [novo])?;
                    }
                    tx.commit()?;
                    if id.is_none() {
                        gerar_parcelas(a, novo)?;
                    }
                    return ir("Apólice salva.", format!("/seguros/{novo}"));
                }
            }
            Err(e) => erros = e,
        }
    } else if let Some(i) = id {
        f = cadastro::carregar(&a.c, &SEGURO, i)?.unwrap_or_default();
    } else {
        f.definir("tipo", "N");
        f.definir("inicio", fmt_data(&a.hoje));
        f.definir("termino", fmt_data(&somar_meses(&a.hoje, 12).unwrap_or_default()));
        f.definir("iof_pc", "7,38");
        f.definir("qt_parcelas", "1");
    }
    let nome = nome_cliente(a, cli)?.unwrap_or_default();
    let cabecalho = if id.is_some() { "Editar apólice" } else { "Nova apólice" };
    let mut m = vec![
        titulo(cabecalho),
        paragrafo(vec![
            t("Cliente:"),
            t(nome).forte(),
            t("· Deixe o prêmio total vazio para calcular: (líquido + adicional + custo) + IOF.").fraco(),
        ]),
    ];
    m.extend(cadastro::formulario(&a.c, &SEGURO, &f, &erros, &voltar)?);
    tela(cabecalho, "/seguros", m)
}

/// Cria as parcelas mensais que faltam. A diferença de centavos vai na primeira.
pub fn gerar_parcelas(a: &App, id: i64) -> Res<i64> {
    let (n, total, liquido, com, inicio, ja): (i64, i64, i64, f64, String, i64) = a.c.query_row(
        "SELECT qt_parcelas,premio_total_c,premio_liquido_c,comissao_pc,inicio,(SELECT count(*) FROM parcelas WHERE seguro_id=seguros.id) FROM seguros WHERE id=?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
    )?;
    if ja > 0 || total <= 0 {
        return Ok(0);
    }
    let comissao = (liquido as f64 * com / 100.0).round() as i64;
    let parte = |t: i64, i: i64| t / n + if i == 1 { t % n } else { 0 };
    let tx = a.c.unchecked_transaction()?;
    for i in 1..=n {
        tx.execute(
            "INSERT INTO parcelas(seguro_id,numero,vencimento,valor_c,comissao_prevista_c) VALUES(?1,?2,?3,?4,?5)",
            params![id, i, somar_meses(&inicio, i - 1).unwrap_or_default(), parte(total, i), parte(comissao, i)],
        )?;
    }
    tx.commit()?;
    Ok(n)
}

/// Nova apólice de um ano a partir desta, com os mesmos itens.
fn renovar(a: &mut App, id: i64) -> R {
    let tx = a.c.unchecked_transaction()?;
    let ja: Option<i64> = tx
        .query_row(
            "SELECT n.id FROM seguros n JOIN seguros s ON s.id=?1 WHERE n.cadeia=s.cadeia AND s.cadeia<>'' AND n.inicio>=s.termino AND n.tipo<>'E' LIMIT 1",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(n) = ja {
        drop(tx);
        return ir("Esta apólice já tinha renovação. Aqui está ela.", format!("/seguros/{n}"));
    }
    let termino: String = tx.query_row("SELECT termino FROM seguros WHERE id=?1", [id], |r| r.get(0))?;
    let fim = somar_meses(&termino, 12).ok_or("O término desta apólice é inválido.")?;
    tx.execute("UPDATE seguros SET cadeia='S'||id WHERE id=?1 AND cadeia=''", [id])?;
    tx.execute(
        "INSERT INTO seguros(cliente_id,seguradora_id,ramo_id,tipo,cadeia,sequencia,apolice_anterior,seguradora_anterior_id,inicio,termino,susep,forma_id,
           qt_parcelas,premio_liquido_c,custo_c,adicional_c,iof_pc,comissao_pc,premio_total_c)
         SELECT cliente_id,seguradora_id,ramo_id,'R',cadeia,(SELECT max(sequencia)+1 FROM seguros x WHERE x.cadeia=s.cadeia),apolice,seguradora_id,termino,?2,susep,
           forma_id,qt_parcelas,premio_liquido_c,custo_c,adicional_c,iof_pc,comissao_pc,premio_total_c FROM seguros s WHERE id=?1",
        params![id, fim],
    )?;
    let novo = tx.last_insert_rowid();
    for (t, cols) in [
        ("veiculos", "item,descricao,placa,chassi,renavam,ano_fab,ano_mod,cor,cidade,bonus,is_casco_c,is_dm_c,is_dp_c,is_dmo_c,is_app_morte_c,is_app_inv_c,premio_c,franquia_c,comissao_pc,obs"),
        ("riscos", "item,local,atividade,bens,obs"),
        ("coberturas", "item,descricao,is_c,premio_c,franquia"),
        ("detalhes", "item,grupo,nome,valor"),
    ] {
        tx.execute(&format!("INSERT INTO {t}(seguro_id,{cols}) SELECT ?2,{cols} FROM {t} WHERE seguro_id=?1"), [id, novo])?;
    }
    tx.commit()?;
    ir("Renovação criada com os dados do ano anterior. Confira o prêmio e gere as parcelas.", format!("/seguros/{novo}/editar"))
}

fn excluir(a: &mut App, p: &Pedido, id: i64, cli: i64) -> R {
    if p.post {
        a.c.execute("DELETE FROM divergencias WHERE entidade='seguro' AND registro_id=?1", [id])?;
        a.c.execute("DELETE FROM seguros WHERE id=?1", [id])?;
        return ir("Apólice excluída.", format!("/clientes/{cli}"));
    }
    let m = confirmar(
        "Excluir esta apólice?",
        "As parcelas, os itens e os sinistros dela também serão apagados. Se ela foi cancelada, prefira editar e marcar “Cancelada”.",
        &format!("/seguros/{id}/excluir"),
        &format!("/seguros/{id}"),
    );
    tela("Excluir apólice", "/seguros", m)
}

fn item_filho(a: &mut App, p: &Pedido, seg: i64, e: &'static Entidade, item: &str) -> R {
    let id = match item {
        "novo" => None,
        x => match x.parse::<i64>() {
            Ok(i) => Some(i),
            Err(_) => return Ok(Saida::NaoAchei),
        },
    };
    if let Some(i) = id {
        let deste: bool =
            a.c.query_row(&format!("SELECT EXISTS(SELECT 1 FROM {} WHERE id=?1 AND seguro_id=?2)", e.tabela), params![i, seg], |r| {
                r.get(0)
            })?;
        if !deste {
            return Ok(Saida::NaoAchei);
        }
    }
    let voltar = format!("/seguros/{seg}");
    let mut erros = Vec::new();
    let mut f = p.f.clone();
    if p.post {
        match cadastro::validar(e, &f) {
            Ok(v) => {
                let repetida = e.tabela == "parcelas"
                    && a.c.query_row(
                        "SELECT EXISTS(SELECT 1 FROM parcelas WHERE seguro_id=?1 AND numero=?2 AND id<>?3)",
                        params![seg, f.i("numero"), id.unwrap_or(0)],
                        |r| r.get(0),
                    )?;
                if repetida {
                    erros.push(("numero", "Já existe esta parcela.".into()));
                } else {
                    cadastro::gravar(&a.c, e, id, v, &[("seguro_id", Valor::Integer(seg))])?;
                    return ir("Salvo.", voltar);
                }
            }
            Err(x) => erros = x,
        }
    } else if let Some(i) = id {
        f = cadastro::carregar(&a.c, e, i)?.unwrap_or_default();
    }
    let mut m = vec![titulo(format!("{}{}", if id.is_some() { "Editar " } else { "Adicionar " }, e.nome))];
    m.extend(cadastro::formulario(&a.c, e, &f, &erros, &voltar)?);
    if let Some(i) = id {
        m.push(Bloco::Botoes(vec![acao("Excluir", format!("/seguros/{seg}/{}/{i}/excluir", e.tabela)).perigo()]));
    }
    tela(e.nome, "/seguros", m)
}

fn ver(a: &mut App, id: i64, cli: i64) -> R {
    let u = format!("/seguros/{id}");
    let f = cadastro::carregar(&a.c, &SEGURO, id)?.unwrap_or_default();
    struct S {
        ramo: String,
        cia: String,
        cia_ant: String,
        forma: String,
        apolice_ant: String,
        inicio: String,
        termino: String,
        cancelado: bool,
        cadeia: String,
        fonte: String,
        cod: String,
    }
    let s = a.c.query_row(
        "SELECT coalesce(r.nome,''),coalesce(g.nome,''),coalesce(h.nome,''),coalesce(p.nome,''),apolice_anterior,inicio,termino,cancelado,cadeia,coalesce(f.nome,''),s.cod_legado
         FROM seguros s LEFT JOIN ramos r ON r.id=ramo_id LEFT JOIN seguradoras g ON g.id=seguradora_id LEFT JOIN seguradoras h ON h.id=seguradora_anterior_id
         LEFT JOIN formas_pagamento p ON p.id=forma_id LEFT JOIN fontes f ON f.id=s.fonte WHERE s.id=?1",
        [id],
        |r| Ok(S { ramo: r.get(0)?, cia: r.get(1)?, cia_ant: r.get(2)?, forma: r.get(3)?, apolice_ant: r.get(4)?, inicio: r.get(5)?, termino: r.get(6)?,
            cancelado: r.get(7)?, cadeia: r.get(8)?, fonte: r.get(9)?, cod: r.get(10)? }),
    )?;
    let nome = nome_cliente(a, cli)?.unwrap_or_default();

    struct V {
        id: i64,
        desc: String,
        placa: String,
        chassi: String,
        renavam: String,
        anos: String,
        cor: String,
        cidade: String,
        bonus: i64,
        v: [i64; 8],
        obs: String,
    }
    let mut st = a.c.prepare_cached(
        "SELECT id,descricao,placa,chassi,renavam,ano_fab||'/'||ano_mod,cor,cidade,bonus,is_casco_c,is_dm_c,is_dp_c,is_dmo_c,is_app_morte_c,is_app_inv_c,premio_c,franquia_c,obs
         FROM veiculos WHERE seguro_id=?1 ORDER BY item,id",
    )?;
    let veic: Vec<V> = st
        .query_map([id], |r| {
            let mut v = [0; 8];
            for (k, x) in v.iter_mut().enumerate() {
                *x = r.get(9 + k)?;
            }
            Ok(V {
                id: r.get(0)?,
                desc: r.get(1)?,
                placa: r.get(2)?,
                chassi: r.get(3)?,
                renavam: r.get(4)?,
                anos: r.get(5)?,
                cor: r.get(6)?,
                cidade: r.get(7)?,
                bonus: r.get(8)?,
                v,
                obs: r.get(17)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    let mut st = a.c.prepare_cached("SELECT id,local,atividade,bens,obs FROM riscos WHERE seguro_id=?1 ORDER BY item,id")?;
    let riscos: Vec<(i64, String, String, String, String)> =
        st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<Result<_, _>>()?;
    let mut st = a.c.prepare_cached("SELECT id,descricao,is_c,premio_c,franquia FROM coberturas WHERE seguro_id=?1 ORDER BY item,id")?;
    let cob: Vec<(i64, String, i64, i64, String)> =
        st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<Result<_, _>>()?;
    let mut st =
        a.c.prepare_cached("SELECT id,grupo,nome,valor FROM detalhes WHERE seguro_id=?1 ORDER BY grupo='Questionário',grupo,item,id")?;
    type Det = (i64, String, String, String);
    let det: Vec<Det> = st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
    let mut grupos: Vec<(&str, Vec<&Det>)> = Vec::new();
    for d in &det {
        match grupos.last_mut().filter(|g| g.0 == d.1) {
            Some(g) => g.1.push(d),
            None => grupos.push((&d.1, vec![d])),
        }
    }
    let parcelas = super::financeiro::tabela_parcelas(a, "p.seguro_id=?1", &[Valor::Integer(id)], "p.numero", 200, 0, false)?;
    let tem_parcelas: bool = a.c.query_row("SELECT EXISTS(SELECT 1 FROM parcelas WHERE seguro_id=?1)", [id], |r| r.get(0))?;
    let mut st =
        a.c.prepare_cached("SELECT data,parcela,percentual,valor_c,historico FROM comissoes WHERE seguro_id=?1 ORDER BY data,item")?;
    let com: Vec<(String, i64, f64, i64, String)> =
        st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<Result<_, _>>()?;
    let mut st = a.c.prepare_cached("SELECT id,ocorrencia,numero,situacao FROM sinistros WHERE seguro_id=?1 ORDER BY ocorrencia")?;
    let sin: Vec<(i64, String, String, String)> =
        st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
    let mut outras = None;
    if !s.cadeia.is_empty() {
        let n: i64 = a.c.query_row("SELECT count(*) FROM seguros WHERE cadeia=?1", [&s.cadeia], |r| r.get(0))?;
        if n > 1 {
            let historico = tabela(a, "s.cadeia=?1", &[Valor::Text(s.cadeia.clone())], "s.sequencia DESC,s.id DESC", 100, 0, false)?;
            outras = Some(Bloco::SoNaTela(vec![Bloco::Recolhivel {
                titulo: format!("Histórico deste seguro: renovações e endossos ({n})"),
                aberto: false,
                blocos: vec![historico],
            }]));
        }
    }
    let nome_ramo = if s.ramo.is_empty() { "Apólice".to_string() } else { s.ramo.clone() };
    let mut m = vec![Bloco::Titulo {
        texto: nome_ramo.clone(),
        selo: Some(selo(s.cancelado, &s.inicio, &s.termino, &a.hoje)),
        botoes: vec![
            acao("Renovar", format!("{u}/renovar")).principal(),
            botao("Editar", format!("{u}/editar")).tecla('e'),
            botao("Avisar sinistro", format!("/sinistros/novo?seguro={id}")),
            botao_imprimir(),
            botao("Excluir", format!("{u}/excluir")).perigo(),
        ],
    }];
    let custos = [f.get("custo_c"), f.get("adicional_c")].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" + ");
    let origem = if s.cod.is_empty() { s.fonte.clone() } else { format!("{} (código {})", s.fonte, s.cod) };
    let dados = [
        dado("Seguradora", &s.cia),
        dado("Apólice", f.get("apolice")),
        dado("Proposta", f.get("proposta")),
        dado("Endosso", f.get("endosso")),
        dado("Tipo", TIPOS.iter().find(|x| x.0 == f.get("tipo")).map_or("", |x| x.1)),
        dado("Movimento", f.get("movimento")),
        dado("Emissão", f.get("emissao")),
        dado("Vigência", &format!("{} a {}", fmt_data(&s.inicio), fmt_data(&s.termino))),
        dado("Prêmio líquido", f.get("premio_liquido_c")),
        dado("Custo + adicional", &custos),
        dado("IOF (%)", f.get("iof_pc")),
        dado("Prêmio total", f.get("premio_total_c")),
        dado("Comissão (%)", f.get("comissao_pc")),
        dado("Pagamento", &format!("{} ({}x)", s.forma, f.get("qt_parcelas"))),
        dado("Apólice anterior", &s.apolice_ant),
        dado("Seguradora anterior", if s.cia_ant == s.cia { "" } else { &s.cia_ant }),
        dado("SUSEP", f.get("susep")),
        dado("Renovação", if f.get("nao_renovar") == "1" { "Não renovar" } else { "" }),
        dado("Origem", &origem),
    ];
    let mut ficha = vec![
        paragrafo(vec![t("Segurado:"), link(nome.as_str(), format!("/clientes/{cli}")).forte()]),
        Bloco::Dados(dados.into_iter().flatten().collect()),
    ];
    if !f.get("obs").is_empty() {
        ficha.push(secao("Observações"));
        ficha.push(paragrafo(vec![t(f.get("obs"))]));
    }
    m.push(Bloco::Quadro(ficha));
    for v in &veic {
        let mut d = vec![
            dado("Placa", &v.placa),
            dado("Chassi", &v.chassi),
            dado("Renavam", &v.renavam),
            dado("Ano fab./modelo", if v.anos == "0/0" { "" } else { &v.anos }),
            dado("Cor", &v.cor),
            dado("Circula em", &v.cidade),
            dado("Classe de bônus", &if v.bonus > 0 { v.bonus.to_string() } else { String::new() }),
        ];
        const VALORES: [&str; 8] =
            ["Casco", "Danos materiais", "Danos corporais", "Danos morais", "APP morte", "APP invalidez", "Prêmio do item", "Franquia"];
        d.extend(VALORES.iter().zip(v.v).map(|(r, x)| dado(r, &reais(x))));
        let mut q = vec![
            secao_com(v.desc.as_str(), vec![botao("Editar veículo", format!("{u}/veiculos/{}", v.id))]),
            Bloco::Dados(d.into_iter().flatten().collect()),
        ];
        if !v.obs.is_empty() {
            q.push(paragrafo(vec![t(v.obs.as_str())]));
        }
        m.push(Bloco::Quadro(q));
    }
    for (i, l, at, b, o) in &riscos {
        let d = [dado("Endereço", l), dado("Atividade", at), dado("Bens (código SICS)", b), dado("Observações", o)];
        m.push(Bloco::Quadro(vec![
            secao_com("Local segurado", vec![botao("Editar local", format!("{u}/riscos/{i}"))]),
            Bloco::Dados(d.into_iter().flatten().collect()),
        ]));
    }
    if !cob.is_empty() {
        let linhas = cob
            .iter()
            .map(|(i, d, is, pr, fr)| vec![link(d, format!("{u}/coberturas/{i}")).into(), reais(*is).into(), reais(*pr).into(), fr.into()])
            .collect();
        m.push(secao("Coberturas"));
        m.push(Tabela::new(vec![col("Cobertura"), col_num("Importância segurada"), col_num("Prêmio"), col("Franquia")], linhas).into());
    }
    for (g, itens) in &grupos {
        let linhas = itens.iter().map(|(i, _, n, v)| vec![link(n, format!("{u}/detalhes/{i}")).into(), v.into()]).collect();
        m.push(Bloco::Recolhivel {
            titulo: format!("{g} ({})", itens.len()),
            aberto: itens.len() <= 6,
            blocos: vec![Tabela::new(vec![col(""), col("")], linhas).into()],
        });
    }
    let adicionar = |t: &str, r: &str| botao(r, format!("{u}/{t}/novo"));
    m.push(Bloco::SoNaTela(vec![Bloco::Botoes(vec![
        adicionar("veiculos", "Adicionar veículo"),
        adicionar("riscos", "Adicionar local"),
        adicionar("coberturas", "Adicionar cobertura"),
        adicionar("detalhes", "Adicionar detalhe"),
    ])]));
    let mut botoes = vec![adicionar("parcelas", "Adicionar parcela")];
    if !tem_parcelas {
        botoes.insert(0, acao("Gerar parcelas", format!("{u}/parcelar")));
    }
    m.push(secao_com("Parcelas", botoes));
    m.push(parcelas);
    if !com.is_empty() {
        let linhas = com
            .iter()
            .map(|(d, n, pc, v, h)| {
                vec![fmt_data(d).into(), n.to_string().into(), fmt_decimal(*pc).into(), texto::fmt_reais(*v).into(), h.into()]
            })
            .collect();
        m.push(secao("Comissões recebidas"));
        m.push(Tabela::new(vec![col_fixa("Data"), col_num("Parcela"), col_num("%"), col_num("Valor"), col("Histórico")], linhas).into());
    }
    if !sin.is_empty() {
        let linhas =
            sin.iter().map(|(i, d, n, si)| vec![link(fmt_data(d), format!("/sinistros/{i}")).into(), n.into(), si.into()]).collect();
        m.push(secao("Sinistros"));
        m.push(Tabela::new(vec![col_fixa(""), col(""), col("")], linhas).into());
    }
    m.extend(outras);
    m.extend(divergencias(a, "seguro", id)?);
    tela(format!("{nome_ramo} — {nome}"), "/seguros", m)
}
