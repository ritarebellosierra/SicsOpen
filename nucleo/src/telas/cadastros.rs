use super::cadastro::{self, campo, exigido, Entidade, Tipo};
use super::*;
use crate::app::{ir, tela, App, Saida, R};
use crate::http::Pedido;
use crate::texto::{digitos, fmt_cep, normalizar};
use rusqlite::{params, types::Value as Valor};

static SEGURADORA: Entidade = Entidade {
    tabela: "seguradoras",
    nome: "seguradora",
    campos: &[
        exigido("nome", "Nome", Tipo::Texto, 4),
        exigido("codigo", "Código SUSEP/IRB", Tipo::Texto, 2),
        campo("telefone", "Telefones", Tipo::Texto, 3),
        campo("endereco", "Endereço", Tipo::Texto, 3),
        campo("obs", "Observações", Tipo::Area, 6),
    ],
};
static RAMO: Entidade = Entidade { tabela: "ramos", nome: "ramo", campos: &[exigido("nome", "Nome do ramo", Tipo::Texto, 4)] };
static FORMA: Entidade =
    Entidade { tabela: "formas_pagamento", nome: "forma de pagamento", campos: &[exigido("nome", "Descrição", Tipo::Texto, 4)] };
static CONTATO: Entidade = Entidade {
    tabela: "contatos",
    nome: "contato",
    campos: &[
        exigido("nome", "Nome", Tipo::Texto, 3),
        campo("telefone", "Telefone", Tipo::Texto, 2),
        campo("fax", "Outro telefone", Tipo::Texto, 1),
        campo("email", "E-mail", Tipo::Email, 3),
        campo("obs", "Observações", Tipo::Area, 6),
    ],
};

/// (endereço, título, entidade, coluna extra na lista, onde é usado)
type Cad = (&'static str, &'static str, &'static Entidade, &'static str, Option<&'static str>);
static LISTA: [Cad; 4] = [
    ("seguradoras", "Seguradoras", &SEGURADORA, "telefone", Some("seguradora_id")),
    ("ramos", "Ramos", &RAMO, "id", Some("ramo_id")),
    ("formas", "Formas de pagamento", &FORMA, "id", Some("forma_id")),
    ("contatos", "Contatos úteis", &CONTATO, "telefone", None),
];

pub fn rota(a: &mut App, p: &Pedido, r: &[&str]) -> R {
    if r.is_empty() {
        let m = html! {
            h1 { "Cadastros" }
            div class="cartoes" {
                @for (u, t, ..) in &LISTA { a class="cartao" href=(format!("/cadastros/{u}")) { h2 { (t) } } }
                a class="cartao" href="/cadastros/cep" { h2 { "Consulta de CEP" } }
            }
        };
        return tela("Cadastros", "/cadastros", m);
    }
    if r == ["cep"] {
        return cep(a, p);
    }
    let Some(cad) = LISTA.iter().find(|x| x.0 == r[0]) else { return Ok(Saida::NaoAchei) };
    match &r[1..] {
        [] => lista(a, p, cad),
        ["novo"] => editar(a, p, cad, None),
        [id] => match id.parse() {
            Ok(i) => editar(a, p, cad, Some(i)),
            Err(_) => Ok(Saida::NaoAchei),
        },
        [id, "excluir"] if p.post => {
            if let Some(col) = cad.4 {
                let n: i64 = a.c.query_row(&format!("SELECT count(*) FROM seguros WHERE {col}=?1"), [id], |r| r.get(0))?;
                if n > 0 {
                    a.avisar(false, format!("Em uso por {n} apólice(s); não pode ser excluído."));
                    return ir("", format!("/cadastros/{}", cad.0));
                }
            }
            a.c.execute(&format!("DELETE FROM {} WHERE id=?1", cad.2.tabela), [id])?;
            ir("Excluído.", format!("/cadastros/{}", cad.0))
        }
        _ => Ok(Saida::NaoAchei),
    }
}

fn lista(a: &App, p: &Pedido, cad: &Cad) -> R {
    let (u, titulo, e, extra, uso) = cad;
    let q = p.q.get("q");
    let pag = p.q.i("p").unwrap_or(1).max(1);
    let f = format!("%{}%", normalizar(q));
    let total: i64 = a.c.query_row(&format!("SELECT count(*) FROM {} WHERE normalizar(nome) LIKE ?1", e.tabela), [&f], |r| r.get(0))?;
    let n = match uso {
        Some(c) => format!("(SELECT count(*) FROM seguros WHERE {c}=t.id)"),
        None => "0".into(),
    };
    let mut st = a.c.prepare_cached(&format!(
        "SELECT id,nome,CAST({extra} AS TEXT),{n} n FROM {} t WHERE normalizar(nome) LIKE ?1 ORDER BY n DESC,nome COLLATE NOCASE LIMIT ?2 OFFSET ?3",
        e.tabela
    ))?;
    let l: Vec<(i64, String, String, i64)> = st
        .query_map(params![f, PAGINA, (pag - 1) * PAGINA], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<_, _>>()?;
    let m = html! {
        div class="topo" { h1 { (titulo) } a class="botao principal" href=(format!("/cadastros/{u}/novo")) accesskey="n" { "Adicionar" } }
        form class="filtros" { div class="largo" { label for="q" { "Procurar" } input id="q" name="q" value=(q) autofocus; } button class="principal" { "Procurar" } }
        table {
            thead { tr { th { "Nome" } th { (if *extra == "id" { "Código" } else { "Telefone" }) } @if uso.is_some() { th class="n" { "Apólices" } } } }
            tbody { @for (i, n, x, k) in &l { tr { td { a href=(format!("/cadastros/{u}/{i}")) { (n) } } td { (x) } @if uso.is_some() { td class="n" { (k) } } } } }
        }
        (paginas(&p.q, pag, total))
    };
    tela(*titulo, "/cadastros", m)
}

fn editar(a: &mut App, p: &Pedido, cad: &Cad, id: Option<i64>) -> R {
    let (u, _, e, ..) = cad;
    let voltar = format!("/cadastros/{u}");
    let mut erros = Vec::new();
    let mut f = p.f.clone();
    if p.post {
        match cadastro::validar(e, &f) {
            Ok(v) => {
                let repetido = e.tabela == "seguradoras"
                    && a.c.query_row(
                        "SELECT EXISTS(SELECT 1 FROM seguradoras WHERE codigo=?1 AND id<>?2)",
                        params![f.get("codigo"), id.unwrap_or(0)],
                        |r| r.get(0),
                    )?;
                if repetido {
                    erros.push(("codigo", "Já existe uma seguradora com este código.".into()));
                } else {
                    let fixos: &[(&str, Valor)] = &[];
                    cadastro::gravar(&a.c, e, id, v, fixos)?;
                    return ir("Salvo.", voltar);
                }
            }
            Err(x) => erros = x,
        }
    } else if let Some(i) = id {
        match cadastro::carregar(&a.c, e, i)? {
            Some(x) => f = x,
            None => return Ok(Saida::NaoAchei),
        }
    }
    let m = html! {
        h1 { (if id.is_some() { "Editar " } else { "Adicionar " }) (e.nome) }
        (cadastro::formulario(&a.c, e, &f, &erros, &voltar)?)
        @if let Some(i) = id { (acao(&format!("/cadastros/{u}/{i}/excluir"), "Excluir", "perigo")) }
    };
    tela(e.nome, "/cadastros", m)
}

fn cep(a: &App, p: &Pedido) -> R {
    let q = p.q.get("q");
    let (d, n) = (digitos(q), normalizar(q));
    let mut l: Vec<(String, String, String, String)> = Vec::new();
    if n.len() >= 2 {
        let (cond, v) = if d.len() >= 3 && d.len() == q.chars().filter(|c| c.is_alphanumeric()).count() {
            ("cep LIKE ?1", format!("{d}%"))
        } else {
            ("busca LIKE ?1", format!("{n}%"))
        };
        let mut st = a.c.prepare_cached(&format!(
            "SELECT nome,uf,cep,tipo FROM localidades WHERE {cond} ORDER BY tipo<>'Localidade',length(nome),nome,uf LIMIT 100"
        ))?;
        l = st.query_map([v], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
    }
    let m = html! {
        h1 { "Consulta de CEP" }
        p class="fraco" { "Base que acompanhava o SICS (2012): cidades, agências e grandes usuários. Ela não traz ruas." }
        form class="filtros" { div class="largo" { label for="q" { "Cidade, órgão ou começo do CEP" } input id="q" name="q" value=(q) autofocus; } button class="principal" { "Procurar" } }
        @if !q.is_empty() && l.is_empty() { p class="cartao" { "Nada encontrado." } }
        @if !l.is_empty() { table { thead { tr { th { "Nome" } th { "Estado" } th { "CEP" } th { "Tipo" } } }
            tbody { @for (n, u, c, t) in &l { tr { td { (n) } td { (u) } td class="d" { (if c.is_empty() { "CEP por rua".to_string() } else { fmt_cep(c) }) } td { (t) } } } } } }
    };
    tela("Consulta de CEP", "/cadastros", m)
}
