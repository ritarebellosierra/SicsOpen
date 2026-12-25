use super::cadastro::{self, campo, exigido, Entidade, Tipo};
use super::*;
use crate::app::{ir, tela, App, Saida, R};
use crate::pedido::codificar;
use crate::pedido::Pedido;
use crate::texto::{digitos, fmt_cep, fmt_data, fmt_doc, fmt_telefone, normalizar};
use crate::vista::{
    self, botao, botao_linha, col, col_fixa, col_num, entrada, filtros, link, paragrafo, secao, secao_com, selo, t, tabela_ou, titulo,
    titulo_com, Bloco, Celula, Cor, Tabela, Trecho,
};
use crate::Res;
use rusqlite::{params, types::Value as Valor, OptionalExtension};

pub const UF: &[(&str, &str)] = &[
    ("AC", "AC"),
    ("AL", "AL"),
    ("AM", "AM"),
    ("AP", "AP"),
    ("BA", "BA"),
    ("CE", "CE"),
    ("DF", "DF"),
    ("ES", "ES"),
    ("GO", "GO"),
    ("MA", "MA"),
    ("MG", "MG"),
    ("MS", "MS"),
    ("MT", "MT"),
    ("PA", "PA"),
    ("PB", "PB"),
    ("PE", "PE"),
    ("PI", "PI"),
    ("PR", "PR"),
    ("RJ", "RJ"),
    ("RN", "RN"),
    ("RO", "RO"),
    ("RR", "RR"),
    ("RS", "RS"),
    ("SC", "SC"),
    ("SE", "SE"),
    ("SP", "SP"),
    ("TO", "TO"),
];
const MAXIMO_VINCULO: i64 = 50;
const CIVIL: &[(&str, &str)] =
    &[("S", "Solteiro(a)"), ("C", "Casado(a)"), ("D", "Divorciado(a)/Separado(a)"), ("V", "Viúvo(a)"), ("U", "União estável")];

static CLIENTE: Entidade = Entidade {
    tabela: "clientes",
    nome: "cliente",
    campos: &[
        exigido("nome", "Nome completo ou razão social", Tipo::Texto, 4),
        exigido("pessoa", "Tipo", Tipo::Opcoes(&[("F", "Pessoa física"), ("J", "Empresa")]), 2),
        campo("doc", "CPF ou CNPJ", Tipo::Documento, 2),
        campo("nascimento", "Nascimento / fundação", Tipo::Data, 2),
        campo("sexo", "Sexo", Tipo::Opcoes(&[("F", "Feminino"), ("M", "Masculino")]), 1),
        campo("estado_civil", "Estado civil", Tipo::Opcoes(CIVIL), 1),
        campo("email", "E-mail", Tipo::Email, 3),
        campo("profissao", "Profissão / atividade", Tipo::Texto, 3),
        campo("rg", "RG", Tipo::Texto, 2),
        campo("rg_orgao", "Órgão emissor", Tipo::Texto, 1),
        campo("rg_data", "Emissão do RG", Tipo::Data, 1),
        campo("contato", "Pessoa de contato", Tipo::Texto, 2),
        campo("cnh", "CNH", Tipo::Texto, 2),
        campo("cnh_categoria", "Categoria", Tipo::Texto, 1),
        campo("cnh_vencimento", "Vencimento da CNH", Tipo::Data, 1),
        campo("obs", "Observações", Tipo::Area, 6),
    ],
};
static ENDERECO: Entidade = Entidade {
    tabela: "enderecos",
    nome: "endereço",
    campos: &[
        campo("rotulo", "Descrição (casa, trabalho…)", Tipo::Texto, 2),
        campo("cep", "CEP", Tipo::Cep, 1),
        exigido("logradouro", "Rua / avenida", Tipo::Texto, 3),
        campo("numero", "Número", Tipo::Texto, 1),
        campo("complemento", "Complemento", Tipo::Texto, 2),
        campo("bairro", "Bairro", Tipo::Texto, 3),
        campo("cidade", "Cidade", Tipo::Texto, 4),
        campo("uf", "Estado", Tipo::Opcoes(UF), 1),
        campo("atual", "Endereço atual", Tipo::SimNao, 1),
    ],
};
static TELEFONE: Entidade = Entidade {
    tabela: "telefones",
    nome: "telefone",
    campos: &[
        campo("ddd", "DDD", Tipo::Digitos, 1),
        exigido("numero", "Número", Tipo::Digitos, 2),
        campo("rotulo", "Descrição (celular, recado…)", Tipo::Texto, 2),
        campo("atual", "Em uso", Tipo::SimNao, 1),
    ],
};
static CONTA: Entidade = Entidade {
    tabela: "contas",
    nome: "conta bancária",
    campos: &[
        exigido("banco", "Banco", Tipo::Texto, 3),
        campo("agencia", "Agência", Tipo::Texto, 1),
        exigido("conta", "Conta", Tipo::Texto, 2),
    ],
};

fn filho(n: &str) -> Option<&'static Entidade> {
    match n {
        "enderecos" => Some(&ENDERECO),
        "telefones" => Some(&TELEFONE),
        "contas" => Some(&CONTA),
        _ => None,
    }
}

pub fn rota(a: &mut App, p: &Pedido, r: &[&str]) -> R {
    match r {
        [] => lista(a, p),
        ["novo"] => editar(a, p, None),
        [id, resto @ ..] => {
            let Ok(id) = id.parse::<i64>() else { return Ok(Saida::NaoAchei) };
            let Some(nome) = nome(a, id)? else { return Ok(Saida::NaoAchei) };
            match resto {
                [] => ver(a, id),
                ["editar"] => editar(a, p, Some(id)),
                ["excluir"] => excluir(a, p, id, &nome),
                ["unir", outro] => match outro.parse::<i64>() {
                    Ok(o) if o != id => unir(a, p, id, &nome, o),
                    _ => Ok(Saida::NaoAchei),
                },
                ["vinculos"] => vinculo(a, p, id, &nome),
                ["vinculos", v, "excluir"] if p.post => {
                    a.c.execute("DELETE FROM vinculos WHERE id=?1 AND (cliente_id=?2 OR parente_id=?2)", params![v, id])?;
                    ir("Vínculo removido.", format!("/clientes/{id}"))
                }
                [t, item] => match filho(t) {
                    Some(e) => item_filho(a, p, id, &nome, e, item),
                    None => Ok(Saida::NaoAchei),
                },
                [t, item, "excluir"] if p.post => match filho(t) {
                    Some(e) => {
                        a.c.execute(&format!("DELETE FROM {} WHERE id=?1 AND cliente_id=?2", e.tabela), params![item, id])?;
                        ir("Excluído.", format!("/clientes/{id}"))
                    }
                    None => Ok(Saida::NaoAchei),
                },
                _ => Ok(Saida::NaoAchei),
            }
        }
    }
}

pub fn nome(a: &App, id: i64) -> Res<Option<String>> {
    Ok(a.c.prepare_cached("SELECT nome FROM clientes WHERE id=?1")?.query_row([id], |r| r.get(0)).optional()?)
}

/// Condição e parâmetros da busca livre de clientes.
fn busca_clientes(q: &str) -> (String, Vec<Valor>) {
    let mut cond = vec!["1=1".to_string()];
    let mut v = Vec::new();
    let n = normalizar(q);
    if !n.is_empty() {
        let mut alt = Vec::new();
        // Todas as palavras, em qualquer ordem.
        let mut palavras = Vec::new();
        for w in n.split(' ') {
            v.push(Valor::Text(format!("%{w}%")));
            palavras.push(format!("c.nome_busca LIKE ?{}", v.len()));
        }
        alt.push(format!("({})", palavras.join(" AND ")));
        let d = digitos(q);
        if d.len() >= 3 {
            v.push(Valor::Text(format!("%{d}%")));
            let k = v.len();
            alt.push(format!("c.doc LIKE ?{k}"));
            alt.push(format!("EXISTS(SELECT 1 FROM telefones t WHERE t.cliente_id=c.id AND t.ddd||t.numero LIKE ?{k})"));
            alt.push(format!(
                "EXISTS(SELECT 1 FROM seguros s WHERE s.cliente_id=c.id AND (codigo(s.apolice) LIKE ?{k} OR codigo(s.proposta) LIKE ?{k}))"
            ));
        }
        let placa: String = q.to_uppercase().chars().filter(|c| c.is_alphanumeric()).collect();
        if (3..=17).contains(&placa.len()) {
            v.push(Valor::Text(format!("{placa}%")));
            let k = v.len();
            alt.push(format!(
                "EXISTS(SELECT 1 FROM veiculos x JOIN seguros s ON s.id=x.seguro_id WHERE s.cliente_id=c.id AND (x.placa LIKE ?{k} OR x.chassi LIKE ?{k}))"
            ));
        }
        v.push(Valor::Text(format!("%{}%", q.trim().to_lowercase())));
        alt.push(format!("c.email LIKE ?{}", v.len()));
        cond.push(format!("({})", alt.join(" OR ")));
    }
    (cond.join(" AND "), v)
}

struct Linha {
    id: i64,
    nome: String,
    doc: String,
    tel: String,
    cidade: String,
    apolices: i64,
    fim: String,
}

fn lista(a: &App, p: &Pedido) -> R {
    let q = p.q.get("q");
    let pag = p.q.i("p").unwrap_or(1).max(1);
    let (cond, mut v) = busca_clientes(q);
    let total: i64 =
        a.c.prepare_cached(&format!("SELECT count(*) FROM clientes c WHERE {cond}"))?
            .query_row(rusqlite::params_from_iter(&v), |r| r.get(0))?;
    v.push(Valor::Integer(PAGINA));
    v.push(Valor::Integer((pag - 1) * PAGINA));
    let (l, o) = (v.len() - 1, v.len());
    let mut st = a.c.prepare_cached(&format!(
        "SELECT c.id,c.nome,c.doc,
          coalesce((SELECT ddd||'|'||numero FROM telefones WHERE cliente_id=c.id ORDER BY atual DESC,id LIMIT 1),''),
          coalesce((SELECT bairro||CASE WHEN bairro<>'' AND cidade<>'' THEN ', ' ELSE '' END||cidade FROM enderecos WHERE cliente_id=c.id ORDER BY atual DESC,id LIMIT 1),''),
          (SELECT count(*) FROM seguros WHERE cliente_id=c.id),
          coalesce((SELECT max(termino) FROM seguros WHERE cliente_id=c.id AND cancelado=0),'')
         FROM clientes c WHERE {cond} ORDER BY c.nome_busca LIMIT ?{l} OFFSET ?{o}"
    ))?;
    let linhas: Vec<Linha> = st
        .query_map(rusqlite::params_from_iter(&v), |r| {
            Ok(Linha {
                id: r.get(0)?,
                nome: r.get(1)?,
                doc: r.get(2)?,
                tel: r.get(3)?,
                cidade: r.get(4)?,
                apolices: r.get(5)?,
                fim: r.get(6)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    let tabela = Tabela::new(
        vec![
            col("Nome"),
            col_fixa("CPF/CNPJ"),
            col_fixa("Telefone"),
            col("Bairro / cidade"),
            col_num("Apólices"),
            col_fixa("Última vigência"),
        ],
        linhas
            .iter()
            .map(|l| {
                let tel = l.tel.split_once('|').map(|(d, n)| fmt_telefone(d, n)).unwrap_or_default();
                let vigente = if !l.fim.is_empty() && l.fim >= a.hoje { selo("vigente", Cor::Ok) } else { t("") };
                vec![
                    link(&l.nome, format!("/clientes/{}", l.id)).into(),
                    fmt_doc(&l.doc).into(),
                    tel.into(),
                    (&l.cidade).into(),
                    l.apolices.to_string().into(),
                    Celula::de(vec![vec![t(fmt_data(&l.fim)), vigente]]),
                ]
            })
            .collect(),
    );
    let mut busca = filtros(vec![entrada("q", "Nome, CPF/CNPJ, telefone, placa, apólice ou e-mail", q).largura(4).foco(true)], "Procurar");
    if !q.is_empty() {
        busca.botoes = vec![botao("Limpar", "/clientes")];
    }
    let m = vec![
        titulo_com("Clientes", vec![botao("Novo cliente", "/clientes/novo").principal().tecla('n')]),
        busca.into(),
        tabela_ou(tabela, "Nenhum cliente encontrado."),
        paginas("/clientes", &p.q, pag, total),
    ];
    tela("Clientes", "/clientes", m)
}

fn editar(a: &mut App, p: &Pedido, id: Option<i64>) -> R {
    let mut erros = Vec::new();
    let mut f = p.f.clone();
    if p.post {
        match cadastro::validar(&CLIENTE, &f) {
            Ok(v) => {
                let doc = digitos(f.get("doc"));
                let repetido: Option<String> = if doc.is_empty() {
                    None
                } else {
                    a.c.query_row("SELECT nome FROM clientes WHERE doc=?1 AND id<>?2 LIMIT 1", params![doc, id.unwrap_or(0)], |r| r.get(0))
                        .optional()?
                };
                // Documento já repetido no SICS pode continuar; novo repetido, não.
                let antes: String = match id {
                    Some(i) => a.c.query_row("SELECT doc FROM clientes WHERE id=?1", [i], |r| r.get(0))?,
                    None => String::new(),
                };
                match repetido.filter(|_| antes != doc) {
                    Some(n) => erros.push(("doc", format!("Este documento já é de {n}."))),
                    None => {
                        let agora: String = a.c.query_row("SELECT datetime('now','localtime')", [], |r| r.get(0))?;
                        let fixos = [("nome_busca", Valor::Text(normalizar(f.get("nome")))), ("alterado_em", Valor::Text(agora))];
                        let id = cadastro::gravar(&a.c, &CLIENTE, id, v, &fixos)?;
                        return ir("Cliente salvo.", format!("/clientes/{id}"));
                    }
                }
            }
            Err(e) => erros = e,
        }
    } else if let Some(id) = id {
        f = cadastro::carregar(&a.c, &CLIENTE, id)?.unwrap_or_default();
    } else {
        f.definir("pessoa", "F");
    }
    let (t, voltar) = match id {
        Some(i) => ("Editar cliente", format!("/clientes/{i}")),
        None => ("Novo cliente", "/clientes".into()),
    };
    let mut m = vec![titulo(t)];
    m.extend(cadastro::formulario(&a.c, &CLIENTE, &f, &erros, &voltar)?);
    tela(t, "/clientes", m)
}

fn item_filho(a: &mut App, p: &Pedido, cli: i64, nome: &str, e: &'static Entidade, item: &str) -> R {
    let id = match item {
        "novo" => None,
        x => match x.parse::<i64>() {
            Ok(i) => Some(i),
            Err(_) => return Ok(Saida::NaoAchei),
        },
    };
    if let Some(i) = id {
        let dele: bool =
            a.c.query_row(&format!("SELECT EXISTS(SELECT 1 FROM {} WHERE id=?1 AND cliente_id=?2)", e.tabela), params![i, cli], |r| {
                r.get(0)
            })?;
        if !dele {
            return Ok(Saida::NaoAchei);
        }
    }
    let voltar = format!("/clientes/{cli}");
    let mut erros = Vec::new();
    let mut f = p.f.clone();
    if p.post {
        match cadastro::validar(e, &f) {
            Ok(v) => {
                cadastro::gravar(&a.c, e, id, v, &[("cliente_id", Valor::Integer(cli))])?;
                return ir("Salvo.", voltar);
            }
            Err(x) => erros = x,
        }
    } else if let Some(i) = id {
        f = cadastro::carregar(&a.c, e, i)?.unwrap_or_default();
    } else {
        f.definir("atual", "1");
    }
    let mut m = vec![
        titulo(format!("{}{}", if id.is_some() { "Editar " } else { "Adicionar " }, e.nome)),
        paragrafo(vec![t("Cliente:"), t(nome).forte()]),
    ];
    m.extend(cadastro::formulario(&a.c, e, &f, &erros, &voltar)?);
    if let Some(i) = id {
        m.push(Bloco::Botoes(vec![vista::acao("Excluir", format!("/clientes/{cli}/{}/{i}/excluir", e.tabela)).perigo()]));
    }
    tela(e.nome, "/clientes", m)
}

fn excluir(a: &mut App, p: &Pedido, id: i64, nome: &str) -> R {
    let n: i64 = a.c.query_row("SELECT count(*) FROM seguros WHERE cliente_id=?1", [id], |r| r.get(0))?;
    if n > 0 {
        a.avisar(false, format!("{nome} tem {n} apólice(s) no histórico e não pode ser excluído(a)."));
        return ver(a, id);
    }
    if p.post {
        a.c.execute("DELETE FROM divergencias WHERE entidade='cliente' AND registro_id=?1", [id])?;
        a.c.execute("DELETE FROM clientes WHERE id=?1", [id])?;
        return ir(format!("{nome} foi excluído(a)."), "/clientes");
    }
    let m = confirmar(
        &format!("Excluir {nome}?"),
        "O cadastro, os endereços e os telefones serão apagados.",
        &format!("/clientes/{id}/excluir"),
        &format!("/clientes/{id}"),
    );
    tela("Excluir cliente", "/clientes", m)
}

/// Junta o cadastro repetido `outro` neste: move tudo, completa campos vazios e
/// apaga o repetido. Nada das apólices se perde.
fn unir(a: &mut App, p: &Pedido, id: i64, nome_dele: &str, outro: i64) -> R {
    let Some(nome_outro) = nome(a, outro)? else { return Ok(Saida::NaoAchei) };
    if !p.post {
        let m = vec![Bloco::Quadro(vec![
            titulo("Unir cadastros repetidos?"),
            paragrafo(vec![
                t("Apólices, telefones e endereços de"),
                t(nome_outro.as_str()).forte(),
                t(format!("(cadastro {outro}) passarão para")),
                t(nome_dele).forte(),
                t(format!("(cadastro {id}), e o cadastro {outro} deixará de existir.")),
            ]),
            paragrafo(vec![t("Só faça isso se tiver certeza de que é a mesma pessoa.")]),
            Bloco::Botoes(vec![
                vista::acao("Sim, é a mesma pessoa", format!("/clientes/{id}/unir/{outro}")).perigo(),
                botao("Não, voltar", format!("/clientes/{id}")),
            ]),
        ])];
        return tela("Unir cadastros", "/clientes", m);
    }
    let tx = a.c.unchecked_transaction()?;
    let par = [id, outro];
    for c in CLIENTE.campos.iter().filter(|c| !matches!(c.col, "nome" | "pessoa" | "obs")) {
        tx.execute(&format!("UPDATE clientes SET {0}=(SELECT {0} FROM clientes WHERE id=?2) WHERE id=?1 AND {0}=''", c.col), par)?;
    }
    tx.execute(
        "UPDATE clientes SET obs=trim(obs||char(10)||(SELECT obs FROM clientes WHERE id=?2),char(10)) WHERE id=?1
         AND instr(obs,(SELECT obs FROM clientes WHERE id=?2))=0",
        par,
    )?;
    tx.execute("DELETE FROM telefones WHERE cliente_id=?2 AND EXISTS(
         SELECT 1 FROM telefones t WHERE t.cliente_id=?1 AND t.numero=telefones.numero AND (t.ddd=telefones.ddd OR t.ddd='' OR telefones.ddd=''))", par)?;
    tx.execute("DELETE FROM vinculos WHERE (cliente_id=?1 AND parente_id=?2) OR (cliente_id=?2 AND parente_id=?1)", par)?;
    for t in ["seguros", "telefones", "enderecos", "contas", "vinculos", "cotacoes"] {
        tx.execute(&format!("UPDATE OR IGNORE {t} SET cliente_id=?1 WHERE cliente_id=?2"), par)?;
    }
    tx.execute("UPDATE OR IGNORE vinculos SET parente_id=?1 WHERE parente_id=?2", par)?;
    tx.execute("UPDATE divergencias SET registro_id=?1 WHERE entidade='cliente' AND registro_id=?2", par)?;
    tx.execute("DELETE FROM clientes WHERE id=?1", [outro])?;
    tx.commit()?;
    ir("Cadastros unidos.", format!("/clientes/{id}"))
}

/// Primeiro procura a outra pessoa, depois escolhe: o cadastro inteiro não cabe
/// numa lista.
/// Cotações trazidas dos programas das seguradoras.
fn cotacoes(a: &App, id: i64) -> Res<Vec<Bloco>> {
    let mut st =
        a.c.prepare_cached("SELECT origem,data,inicio,veiculo,placa,total_c FROM cotacoes WHERE cliente_id=?1 ORDER BY data DESC,id")?;
    let linhas: Vec<Vec<Celula>> = st
        .query_map([id], |r| {
            Ok(vec![
                fmt_data(&r.get::<_, String>(1)?).into(),
                r.get::<_, String>(0)?.into(),
                fmt_data(&r.get::<_, String>(2)?).into(),
                r.get::<_, String>(3)?.into(),
                r.get::<_, String>(4)?.into(),
                reais(r.get(5)?).into(),
            ])
        })?
        .collect::<Result<_, _>>()?;
    if linhas.is_empty() {
        return Ok(Vec::new());
    }
    let colunas = vec![col_fixa("Data"), col("Programa"), col_fixa("Início"), col("Veículo"), col_fixa("Placa"), col_num("Total")];
    Ok(vec![secao("Cotações antigas"), Tabela::new(colunas, linhas).into()])
}

fn vinculo(a: &mut App, p: &Pedido, id: i64, nome: &str) -> R {
    if p.post {
        if let Some(outro) = p.f.i("parente").filter(|x| *x != id) {
            a.c.execute(
                "INSERT INTO vinculos(cliente_id,parente_id,tipo) VALUES(?1,?2,?3) ON CONFLICT(cliente_id,parente_id) DO UPDATE SET tipo=excluded.tipo",
                params![id, outro, p.f.get("tipo")],
            )?;
            return ir("Vínculo salvo.", format!("/clientes/{id}"));
        }
        a.avisar(false, "Escolha a outra pessoa.");
    }
    let q = p.q.get("q");
    let mut busca = filtros(vec![entrada("q", "Nome, CPF ou telefone da outra pessoa", q).largura(4).foco(q.is_empty())], "Procurar");
    busca.acao = format!("/clientes/{id}/vinculos");
    let mut m = vec![titulo("Vincular a outro cliente"), paragrafo(vec![t("Cliente:"), t(nome).forte()]), busca.into()];
    if !q.is_empty() {
        let (cond, mut v) = busca_clientes(q);
        v.push(Valor::Integer(id));
        let k = v.len();
        let sql = format!("SELECT c.id,c.nome FROM clientes c WHERE {cond} AND c.id<>?{k} ORDER BY c.nome_busca LIMIT {MAXIMO_VINCULO}");
        let mut st = a.c.prepare_cached(&sql)?;
        let achados: Vec<(String, String)> = st
            .query_map(rusqlite::params_from_iter(&v), |r| Ok((r.get::<_, i64>(0)?.to_string(), r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        if achados.is_empty() {
            m.push(vazio("Nenhum cliente encontrado."));
        } else {
            let cortado = achados.len() as i64 == MAXIMO_VINCULO;
            let campos = vec![
                entrada("parente", "Outra pessoa", "").opcoes(std::iter::once((String::new(), "—".into())).chain(achados)).largura(3),
                entrada("tipo", "Ela é… (cônjuge, filho, sócio)", p.f.get("tipo")).largura(3).foco(true),
            ];
            let mut form = vista::formulario(format!("/clientes/{id}/vinculos?q={}", codificar(q)), campos, "Salvar");
            form.botoes = vec![botao("Cancelar", format!("/clientes/{id}"))];
            m.push(Bloco::Quadro(vec![form.into()]));
            if cortado {
                m.push(vista::nota("Há mais resultados. Digite mais letras para encontrar."));
            }
        }
    }
    tela("Vínculo", "/clientes", m)
}

/// Bloco com valores que outras versões do SICS tinham para o registro.
pub fn divergencias(a: &App, ent: &str, id: i64) -> Res<Option<Bloco>> {
    let mut st = a.c.prepare_cached(
        "SELECT d.campo,d.valor,f.nome FROM divergencias d JOIN fontes f ON f.id=d.fonte WHERE entidade=?1 AND registro_id=?2 ORDER BY d.campo,d.id",
    )?;
    let v: Vec<(String, String, String)> =
        st.query_map(params![ent, id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
    Ok((!v.is_empty()).then(|| {
        let linhas = v
            .iter()
            .map(|(c, x, f)| {
                let data = matches!(c.as_str(), "nascimento" | "inicio" | "termino" | "cnh_vencimento");
                vec![c.replace('_', " ").into(), if data { fmt_data(x).into() } else { x.into() }, t(f).fraco().into()]
            })
            .collect();
        Bloco::SoNaTela(vec![Bloco::Recolhivel {
            titulo: format!("Informações diferentes em versões antigas do SICS ({})", v.len()),
            aberto: false,
            blocos: vec![Tabela::new(vec![col_fixa(""), col(""), col_fixa("")], linhas).into()],
        }])
    }))
}

fn ver(a: &mut App, id: i64) -> R {
    let f = cadastro::carregar(&a.c, &CLIENTE, id)?.unwrap_or_default();
    let nome = f.get("nome").to_string();
    let u = format!("/clientes/{id}");
    type T5 = (i64, String, String, String, bool);
    let mut st = a.c.prepare_cached("SELECT id,ddd,numero,rotulo,atual FROM telefones WHERE cliente_id=?1 ORDER BY atual DESC,id")?;
    let tel: Vec<T5> = st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<Result<_, _>>()?;
    let mut st = a.c.prepare_cached(
        "SELECT id,rotulo,ltrim(logradouro||CASE WHEN numero<>'' THEN ', '||numero ELSE '' END||CASE WHEN complemento<>'' THEN ' — '||complemento ELSE '' END,', '),
         bairro||CASE WHEN bairro<>'' AND cidade<>'' THEN ', ' ELSE '' END||cidade||CASE WHEN uf<>'' THEN '/'||uf ELSE '' END||'|'||cep,atual
         FROM enderecos WHERE cliente_id=?1 ORDER BY atual DESC,id",
    )?;
    let end: Vec<T5> = st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<Result<_, _>>()?;
    let mut st = a.c.prepare_cached("SELECT id,banco,agencia,conta FROM contas WHERE cliente_id=?1")?;
    let contas: Vec<(i64, String, String, String)> =
        st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
    let mut st = a.c.prepare_cached(
        "SELECT v.id,c.id,c.nome,v.tipo FROM vinculos v JOIN clientes c ON c.id=v.parente_id WHERE v.cliente_id=?1
         UNION ALL SELECT v.id,c.id,c.nome,CASE WHEN v.tipo='' THEN '' ELSE 'vínculo de: '||v.tipo END FROM vinculos v JOIN clientes c ON c.id=v.cliente_id
         WHERE v.parente_id=?1 AND NOT EXISTS(SELECT 1 FROM vinculos w WHERE w.cliente_id=?1 AND w.parente_id=v.cliente_id)",
    )?;
    let vin: Vec<(i64, i64, String, String)> =
        st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
    let origem: Option<String> =
        a.c.query_row("SELECT f.nome FROM clientes c JOIN fontes f ON f.id=c.fonte WHERE c.id=?1", [id], |r| r.get(0)).optional()?;
    let rotulo = |o: &'static [(&str, &str)], v: &str| o.iter().find(|x| x.0 == v).map_or("", |x| x.1);
    let apolices = super::seguros::tabela(a, "s.cliente_id=?1", &[Valor::Integer(id)], "s.termino DESC,s.id DESC", 200, 0, false)?;
    let mut st = a.c.prepare_cached(
        "SELECT o.id,o.nome,(SELECT count(*) FROM seguros WHERE cliente_id=o.id) FROM clientes c JOIN clientes o ON o.id<>c.id
         AND ((c.doc<>'' AND o.doc=c.doc) OR (o.nome_busca=c.nome_busca AND (c.doc='' OR o.doc=''))) WHERE c.id=?1",
    )?;
    let repetidos: Vec<(i64, String, i64)> = st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
    let mut m: Vec<Bloco> = repetidos
        .iter()
        .map(|(i, n, k)| {
            Bloco::SoNaTela(vec![Bloco::Aviso {
                cor: Cor::Ruim,
                trechos: vec![
                    t("Possível cadastro repetido:"),
                    link(n, format!("/clientes/{i}")),
                    t(format!("({k} apólices).")),
                    link("Unir a este", format!("{u}/unir/{i}")).forte(),
                ],
            }])
        })
        .collect();
    m.push(titulo_com(
        nome.as_str(),
        vec![
            botao("Nova apólice", format!("/seguros/novo?cliente={id}")).principal(),
            botao("Editar", format!("{u}/editar")).tecla('e'),
            botao_imprimir(),
            botao("Excluir", format!("{u}/excluir")).perigo(),
        ],
    ));
    let empresa = f.get("pessoa") == "J";
    let junto = |c: &[&str]| c.iter().map(|x| f.get(x)).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
    let dados = [
        dado(if empresa { "CNPJ" } else { "CPF" }, f.get("doc")),
        dado(if empresa { "Fundação" } else { "Nascimento" }, f.get("nascimento")),
        dado("Sexo", rotulo(&[("F", "Feminino"), ("M", "Masculino")], f.get("sexo"))),
        dado("Estado civil", rotulo(CIVIL, f.get("estado_civil"))),
        dado("Profissão / atividade", f.get("profissao")),
        dado("E-mail", f.get("email")),
        dado("Contato", f.get("contato")),
        dado("RG", &junto(&["rg", "rg_orgao", "rg_data"])),
        dado("CNH", &junto(&["cnh", "cnh_categoria"])),
        dado("Vencimento da CNH", f.get("cnh_vencimento")),
        dado("Origem", origem.as_deref().unwrap_or("")),
    ];
    let mut ficha = vec![Bloco::Dados(dados.into_iter().flatten().collect())];
    if !f.get("obs").is_empty() {
        ficha.push(secao("Observações"));
        ficha.push(paragrafo(vec![t(f.get("obs"))]));
    }
    m.push(Bloco::Quadro(ficha));

    let adicionar = |nome: &str, url: String| secao_com(nome, vec![botao("Adicionar", url)]);
    let antigo = |atual: bool| if atual { t("") } else { selo("antigo", Cor::Neutra) };
    let linha = |l: Vec<Trecho>| paragrafo(l.into_iter().filter(|x| !x.texto.is_empty()).collect());
    let mut contatos = vec![adicionar("Telefones", format!("{u}/telefones/novo"))];
    contatos.extend(
        tel.iter()
            .map(|(i, d, n, r, atual)| linha(vec![link(fmt_telefone(d, n), format!("{u}/telefones/{i}")), t(r).fraco(), antigo(*atual)])),
    );
    if tel.is_empty() {
        contatos.push(vista::nota("Nenhum telefone."));
    }
    contatos.push(adicionar("Contas bancárias", format!("{u}/contas/novo")));
    contatos
        .extend(contas.iter().map(|(i, b, ag, c)| linha(vec![link(b, format!("{u}/contas/{i}")), t(format!("· ag. {ag} · conta {c}"))])));
    contatos.push(adicionar("Família e vínculos", format!("{u}/vinculos")));
    contatos.extend(vin.iter().map(|(i, c, n, tipo)| {
        linha(vec![
            link(n, format!("/clientes/{c}")),
            t(tipo.to_lowercase()).fraco(),
            botao_linha("remover", format!("{u}/vinculos/{i}/excluir")),
        ])
    }));

    let mut enderecos = vec![adicionar("Endereços", format!("{u}/enderecos/novo"))];
    for (i, r, l, b, atual) in &end {
        let nome = if r.is_empty() { "Endereço" } else { r };
        enderecos.push(linha(vec![link(nome, format!("{u}/enderecos/{i}")), antigo(*atual)]));
        let cidade = b.rsplit_once('|').map(|(b, c)| {
            let cep = if c.is_empty() { String::new() } else { format!(" · CEP {}", fmt_cep(c)) };
            format!("{b}{cep}")
        });
        enderecos.push(linha(vec![t(format!("{l}\n{}", cidade.unwrap_or_default()))]));
    }
    if end.is_empty() {
        enderecos.push(vista::nota("Nenhum endereço."));
    }
    m.push(Bloco::Colunas(vec![vec![Bloco::Quadro(contatos)], vec![Bloco::Quadro(enderecos)]]));
    m.push(secao("Apólices"));
    m.push(apolices);
    m.extend(cotacoes(a, id)?);
    m.extend(divergencias(a, "cliente", id)?);
    tela(nome, "/clientes", m)
}
