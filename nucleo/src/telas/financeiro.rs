use super::seguros::SEGURADORAS;
use super::*;
use crate::app::{ir, tela, App, Saida, R};
use crate::http::Pedido;
use crate::texto::{fmt_data, fmt_decimal, fmt_reais, ler_data, normalizar};
use crate::Res;
use rusqlite::{params, params_from_iter, types::Value as Valor};

fn abas(atual: &str) -> Markup {
    html! {
        div class="botoes nao-imprime" {
            a class=(if atual == "parcelas" { "botao principal" } else { "botao" }) href="/parcelas" { "Parcelas" }
            a class=(if atual == "comissoes" { "botao principal" } else { "botao" }) href="/comissoes" { "Comissões" }
            a class=(if atual == "lotes" { "botao principal" } else { "botao" }) href="/comissoes/lotes" { "Lotes de comissão" }
        }
    }
}

struct P {
    id: i64,
    seg: i64,
    cliente: String,
    numero: i64,
    venc: String,
    valor: i64,
    meio: String,
    pago: String,
    com_prev: i64,
    com_rec: i64,
    com_em: String,
    legado: Option<String>,
}

pub fn tabela_parcelas(a: &App, cond: &str, v: &[Valor], ordem: &str, limite: i64, salto: i64, com_cliente: bool) -> Res<Markup> {
    let mut st = a.c.prepare_cached(&format!(
        "SELECT p.id,s.id,c.nome,p.numero,p.vencimento,p.valor_c,p.meio||CASE WHEN p.meio<>'' AND p.documento<>'' THEN ' · ' ELSE '' END||p.documento,
           p.pago_em,p.comissao_prevista_c,p.comissao_recebida_c,p.comissao_em,p.situacao_legado
         FROM parcelas p JOIN seguros s ON s.id=p.seguro_id JOIN clientes c ON c.id=s.cliente_id WHERE {cond} ORDER BY {ordem} LIMIT {limite} OFFSET {salto}"
    ))?;
    let l: Vec<P> = st
        .query_map(params_from_iter(v), |r| {
            Ok(P {
                id: r.get(0)?,
                seg: r.get(1)?,
                cliente: r.get(2)?,
                numero: r.get(3)?,
                venc: r.get(4)?,
                valor: r.get(5)?,
                meio: r.get(6)?,
                pago: r.get(7)?,
                com_prev: r.get(8)?,
                com_rec: r.get(9)?,
                com_em: r.get(10)?,
                legado: r.get(11)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(html! {
        @if l.is_empty() { p class="cartao fraco" { "Nenhuma parcela." } }
        @else { div class="rolagem" { table {
            thead { tr { @if com_cliente { th { "Cliente" } } th class="n" { "Nº" } th { "Vencimento" } th class="n" { "Valor" } th { "Pagamento" } th { "Situação" } th class="n" { "Comissão prevista" } th class="n" { "Recebida" } } }
            tbody { @for x in &l { tr {
                @if com_cliente { td { a href=(format!("/seguros/{}", x.seg)) { (x.cliente) } } }
                td class="n" { a href=(format!("/seguros/{}/parcelas/{}", x.seg, x.id)) { (x.numero) } }
                td class="d" { (fmt_data(&x.venc)) }
                td class="n" { (fmt_reais(x.valor)) }
                td { (x.meio) }
                td class="d" {
                    @if !x.pago.is_empty() { span class="selo ok" { "paga " (fmt_data(&x.pago)) } }
                    @else if let Some(l) = &x.legado { span class="selo" title="O SICS não deixa claro se foi paga" { "histórico" @if !l.is_empty() && l != "0" { " (cód. " (l) ")" } } }
                    @else {
                        @if x.venc < a.hoje { span class="selo ruim" { "atrasada" } } @else { span class="selo alerta" { "a vencer" } }
                        " " span class="nao-imprime" { (acao(&format!("/parcelas/{}/pagar", x.id), "Dar baixa", "pequeno")) }
                    }
                }
                td class="n" { (reais(x.com_prev)) }
                td class="n" { (reais(x.com_rec)) @if !x.com_em.is_empty() { br; span class="fraco" { (fmt_data(&x.com_em)) } } }
            } } }
        } } }
    })
}

/// Datas `de`/`ate` do filtro em ISO; avisa se inválidas.
pub fn periodo(a: &mut App, p: &Pedido) -> (Option<String>, Option<String>) {
    let mut ler = |k: &str| {
        let t = p.q.get(k);
        let d = ler_data(t);
        if d.is_none() && !t.is_empty() {
            a.avisar(false, "Data inválida no filtro. Use dia/mês/ano.");
        }
        d
    };
    (ler("de"), ler("ate"))
}

pub fn filtro_periodo(p: &Pedido) -> Markup {
    html! {
        div { label for="de" { "De" } input id="de" name="de" size="10" placeholder="dd/mm/aaaa" value=(p.q.get("de")); }
        div { label for="ate" { "até" } input id="ate" name="ate" size="10" placeholder="dd/mm/aaaa" value=(p.q.get("ate")); }
    }
}

pub fn parcelas(a: &mut App, p: &Pedido, r: &[&str]) -> R {
    match r {
        [] => {}
        [id, "pagar"] if p.post => {
            let seg: Option<i64> = rusqlite::OptionalExtension::optional(a.c.query_row(
                "UPDATE parcelas SET pago_em=?2 WHERE id=?1 AND pago_em='' RETURNING seguro_id",
                params![id, a.hoje],
                |r| r.get(0),
            ))?;
            return match seg {
                Some(s) => ir("Parcela baixada com a data de hoje.", format!("/seguros/{s}")),
                None => ir("Esta parcela já estava paga.", "/parcelas"),
            };
        }
        _ => return Ok(Saida::NaoAchei),
    }
    let (de, ate) = periodo(a, p);
    let sit = p.q.get("situacao");
    let mut cond = vec!["1=1".to_string()];
    let mut v = Vec::new();
    // Situação de pagamento só é conhecida para o que foi lançado no SicsOpen.
    const ABERTA: &str = "p.pago_em='' AND p.situacao_legado IS NULL AND s.cancelado=0";
    match sit {
        "atrasadas" => {
            v.push(Valor::Text(a.hoje.clone()));
            cond.push(format!("{ABERTA} AND p.vencimento<?1"));
        }
        "abertas" => cond.push(ABERTA.into()),
        "pagas" => cond.push("p.pago_em<>''".into()),
        "comissao" => cond.push("p.comissao_prevista_c>0 AND p.comissao_recebida_c=0".into()),
        _ => {}
    }
    for (d, op) in [(de, ">="), (ate, "<=")] {
        if let Some(d) = d {
            v.push(Valor::Text(d));
            cond.push(format!("p.vencimento{op}?{}", v.len()));
        }
    }
    let cond = cond.join(" AND ");
    let (n, soma, com): (i64, i64, i64) = a.c.query_row(
        &format!("SELECT count(*),coalesce(sum(p.valor_c),0),coalesce(sum(p.comissao_prevista_c),0) FROM parcelas p JOIN seguros s ON s.id=p.seguro_id WHERE {cond}"),
        params_from_iter(&v),
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let pag = p.q.i("p").unwrap_or(1).max(1);
    let ordem = if matches!(sit, "abertas" | "atrasadas") { "p.vencimento,p.id" } else { "p.vencimento DESC,p.id DESC" };
    let t = tabela_parcelas(a, &cond, &v, ordem, PAGINA, (pag - 1) * PAGINA, true)?;
    let m = html! {
        h1 { "Financeiro" } (abas("parcelas"))
        form class="filtros" {
            div { label for="situacao" { "Situação" } select id="situacao" name="situacao" {
                @for (i, n) in [("", "Todas"), ("abertas", "Em aberto"), ("atrasadas", "Atrasadas"), ("pagas", "Pagas"), ("comissao", "Comissão a receber")] { option value=(i) selected[sit == i] { (n) } } } }
            (filtro_periodo(p))
            button class="principal" { "Filtrar" }
        }
        p { "Total das parcelas: " strong { (fmt_reais(soma)) } " · comissão prevista: " strong { (fmt_reais(com)) } }
        (t) (paginas(&p.q, pag, n))
    };
    tela("Financeiro", "/parcelas", m)
}

pub fn comissoes(a: &mut App, p: &Pedido, r: &[&str]) -> R {
    let lotes = match r {
        [] => false,
        ["lotes"] => true,
        _ => return Ok(Saida::NaoAchei),
    };
    let (de, ate) = periodo(a, p);
    let mut cond = vec!["1=1".to_string()];
    let mut v = Vec::new();
    for (d, op) in [(de, ">="), (ate, "<=")] {
        if let Some(d) = d {
            v.push(Valor::Text(d));
            cond.push(format!("x.data{op}?{}", v.len()));
        }
    }
    if let Some(c) = p.q.i("cia") {
        v.push(Valor::Integer(c));
        cond.push(format!("x.seguradora_id=?{}", v.len()));
    }
    let q = p.q.get("q");
    if !q.is_empty() && !lotes {
        v.push(Valor::Text(format!("%{}%", normalizar(q))));
        cond.push(format!("(normalizar(x.segurado) LIKE ?{0} OR x.documento LIKE ?{0})", v.len()));
    }
    let cond = cond.join(" AND ");
    let pag = p.q.i("p").unwrap_or(1).max(1);
    let salto = (pag - 1) * PAGINA;
    let cias = super::cadastro::opcoes(&a.c, SEGURADORAS)?;
    let usadas: Vec<String> = {
        let mut st = a.c.prepare_cached("SELECT DISTINCT seguradora_id FROM lotes_comissao WHERE seguradora_id IS NOT NULL")?;
        let v = st.query_map([], |r| r.get::<_, i64>(0).map(|x| x.to_string()))?.collect::<Result<_, _>>()?;
        v
    };
    let filtros = html! {
        form class="filtros" {
            @if !lotes { div class="largo" { label for="q" { "Segurado ou documento" } input id="q" name="q" value=(q); } }
            div { label for="cia" { "Seguradora" } select id="cia" name="cia" { option value="" { "Todas" }
                @for (i, n) in cias.iter().filter(|x| usadas.contains(&x.0)) { option value=(i) selected[p.q.get("cia") == i] { (n) } } } }
            (filtro_periodo(p))
            button class="principal" { "Filtrar" }
        }
    };
    if lotes {
        let (n, bruto, liq): (i64, i64, i64) = a.c.query_row(
            &format!("SELECT count(*),coalesce(sum(bruto_c),0),coalesce(sum(liquido_c),0) FROM lotes_comissao x WHERE {cond}"),
            params_from_iter(&v),
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let mut st = a.c.prepare_cached(&format!(
            "SELECT x.data,x.lote,coalesce(g.nome,''),bruto_c,ir_c,liquido_c FROM lotes_comissao x LEFT JOIN seguradoras g ON g.id=x.seguradora_id
             WHERE {cond} ORDER BY x.data DESC,x.id DESC LIMIT {PAGINA} OFFSET {salto}"
        ))?;
        type L = (String, String, String, i64, i64, i64);
        let l: Vec<L> = st
            .query_map(params_from_iter(&v), |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?
            .collect::<Result<_, _>>()?;
        let m = html! {
            h1 { "Financeiro" } (abas("lotes")) (filtros)
            p { "Bruto: " strong { (fmt_reais(bruto)) } " · líquido informado: " strong { (fmt_reais(liq)) } }
            table { thead { tr { th { "Data" } th { "Lote" } th { "Seguradora" } th class="n" { "Bruto" } th class="n" { "IR" } th class="n" { "Líquido" } } }
                tbody { @for (d, lt, g, b, i, li) in &l { tr { td class="d" { (fmt_data(d)) } td { (lt) } td { (g) } td class="n" { (reais(*b)) } td class="n" { (reais(*i)) } td class="n" { (reais(*li)) } } } } }
            (paginas(&p.q, pag, n))
        };
        return tela("Lotes de comissão", "/parcelas", m);
    }
    let (n, soma): (i64, i64) =
        a.c.query_row(&format!("SELECT count(*),coalesce(sum(valor_c),0) FROM comissoes x WHERE {cond}"), params_from_iter(&v), |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    let mut st = a.c.prepare_cached(&format!(
        "SELECT x.data,x.segurado,coalesce(g.nome,''),x.documento,x.parcela,x.premio_c,x.percentual,x.valor_c,x.seguro_id FROM comissoes x
         LEFT JOIN seguradoras g ON g.id=x.seguradora_id WHERE {cond} ORDER BY x.data DESC,x.id DESC LIMIT {PAGINA} OFFSET {salto}"
    ))?;
    type L = (String, String, String, String, i64, i64, f64, i64, Option<i64>);
    let l: Vec<L> = st
        .query_map(params_from_iter(&v), |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?))
        })?
        .collect::<Result<_, _>>()?;
    let m = html! {
        h1 { "Financeiro" } (abas("comissoes")) (filtros)
        p { "Total de comissões: " strong { (fmt_reais(soma)) } }
        div class="rolagem" { table {
            thead { tr { th { "Data" } th { "Segurado" } th { "Seguradora" } th { "Documento" } th class="n" { "Parc." } th class="n" { "Prêmio" } th class="n" { "%" } th class="n" { "Comissão" } } }
            tbody { @for (d, s, g, doc, pa, pr, pc, va, seg) in &l { tr {
                td class="d" { (fmt_data(d)) }
                td { @if let Some(i) = seg { a href=(format!("/seguros/{i}")) { (s) } } @else { (s) } }
                td { (g) } td class="d" { (doc) } td class="n" { (pa) } td class="n" { (reais(*pr)) } td class="n" { (fmt_decimal(*pc)) } td class="n" { (fmt_reais(*va)) }
            } } }
        } }
        (paginas(&p.q, pag, n))
    };
    tela("Comissões", "/parcelas", m)
}
