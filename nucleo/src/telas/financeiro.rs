use super::seguros::SEGURADORAS;
use super::*;
use crate::app::{ir, tela, App, Saida, R};
use crate::pedido::Pedido;
use crate::texto::{fmt_data, fmt_decimal, fmt_reais, ler_data, normalizar};
use crate::vista::{
    botao_linha, col, col_fixa, col_num, entrada, filtros, link, paragrafo, selo, t, tabela_ou, titulo, Bloco, Campo, Celula, Cor, Tabela,
};
use crate::Res;
use rusqlite::{params, params_from_iter, types::Value as Valor};

fn abas_financeiro(atual: &str) -> Bloco {
    abas(atual, &[("Parcelas", "/parcelas"), ("Comissões", "/comissoes"), ("Lotes de comissão", "/comissoes/lotes")])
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

pub fn tabela_parcelas(a: &App, cond: &str, v: &[Valor], ordem: &str, limite: i64, salto: i64, com_cliente: bool) -> Res<Bloco> {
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
    let mut colunas = vec![
        col_num("Nº"),
        col_fixa("Vencimento"),
        col_num("Valor"),
        col("Pagamento"),
        col("Situação"),
        col_num("Comissão prevista"),
        col_num("Recebida"),
    ];
    if com_cliente {
        colunas.insert(0, col("Cliente"));
    }
    let linhas = l
        .iter()
        .map(|x| {
            let situacao = if !x.pago.is_empty() {
                vec![selo(format!("paga {}", fmt_data(&x.pago)), Cor::Ok)]
            } else if let Some(l) = &x.legado {
                // O SICS não deixa claro se foi paga.
                let cod = if l.is_empty() || l == "0" { String::new() } else { format!(" (cód. {l})") };
                vec![selo(format!("histórico{cod}"), Cor::Neutra)]
            } else {
                let prazo = if x.venc < a.hoje { selo("atrasada", Cor::Ruim) } else { selo("a vencer", Cor::Alerta) };
                vec![prazo, botao_linha("Dar baixa", format!("/parcelas/{}/pagar", x.id))]
            };
            let recebida = if x.com_em.is_empty() { t("") } else { t(fmt_data(&x.com_em)).fraco() };
            let mut c: Vec<Celula> = vec![
                link(x.numero.to_string(), format!("/seguros/{}/parcelas/{}", x.seg, x.id)).into(),
                fmt_data(&x.venc).into(),
                fmt_reais(x.valor).into(),
                (&x.meio).into(),
                Celula::de(vec![situacao]),
                reais(x.com_prev).into(),
                Celula::de(vec![vec![t(reais(x.com_rec))], vec![recebida]]),
            ];
            if com_cliente {
                c.insert(0, link(&x.cliente, format!("/seguros/{}", x.seg)).into());
            }
            c
        })
        .collect();
    Ok(tabela_ou(Tabela::new(colunas, linhas), "Nenhuma parcela."))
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

pub fn filtro_periodo(p: &Pedido) -> [Campo; 2] {
    [("de", "De"), ("ate", "até")].map(|(n, r)| entrada(n, r, p.q.get(n)).dica("dd/mm/aaaa").largura(1))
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
    let resultado = tabela_parcelas(a, &cond, &v, ordem, PAGINA, (pag - 1) * PAGINA, true)?;
    let situacoes =
        [("", "Todas"), ("abertas", "Em aberto"), ("atrasadas", "Atrasadas"), ("pagas", "Pagas"), ("comissao", "Comissão a receber")];
    let mut campos = vec![entrada("situacao", "Situação", sit).opcoes(situacoes)];
    campos.extend(filtro_periodo(p));
    let m = vec![
        titulo("Financeiro"),
        abas_financeiro("/parcelas"),
        filtros(campos, "Filtrar").into(),
        paragrafo(vec![t("Total das parcelas:"), t(fmt_reais(soma)).forte(), t("· comissão prevista:"), t(fmt_reais(com)).forte()]),
        resultado,
        paginas("/parcelas", &p.q, pag, n),
    ];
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
        let k = v.len();
        v.push(Valor::Text(format!("%{}%", crate::texto::codigo(q))));
        cond.push(format!("(normalizar(x.segurado) LIKE ?{k} OR (?{0}<>'%%' AND codigo(x.documento) LIKE ?{0}))", k + 1));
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
    let mut campos = Vec::new();
    if !lotes {
        campos.push(entrada("q", "Segurado ou documento", q).largura(3).foco(true));
    }
    let opcoes = cias.into_iter().filter(|x| usadas.contains(&x.0));
    campos.push(entrada("cia", "Seguradora", p.q.get("cia")).opcoes(std::iter::once((String::new(), "Todas".to_string())).chain(opcoes)));
    campos.extend(filtro_periodo(p));
    let form: Bloco = filtros(campos, "Filtrar").into();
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
        let linhas = l
            .iter()
            .map(|(d, lt, g, b, i, li)| {
                vec![fmt_data(d).into(), lt.into(), g.into(), reais(*b).into(), reais(*i).into(), reais(*li).into()]
            })
            .collect();
        let colunas = vec![col_fixa("Data"), col("Lote"), col("Seguradora"), col_num("Bruto"), col_num("IR"), col_num("Líquido")];
        let m = vec![
            titulo("Financeiro"),
            abas_financeiro("/comissoes/lotes"),
            form,
            paragrafo(vec![t("Bruto:"), t(fmt_reais(bruto)).forte(), t("· líquido informado:"), t(fmt_reais(liq)).forte()]),
            tabela_ou(Tabela::new(colunas, linhas), "Nenhum lote."),
            paginas("/comissoes/lotes", &p.q, pag, n),
        ];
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
    let linhas = l
        .iter()
        .map(|(d, s, g, doc, pa, pr, pc, va, seg)| {
            let segurado = match seg {
                Some(i) => link(s, format!("/seguros/{i}")),
                None => t(s),
            };
            vec![
                fmt_data(d).into(),
                segurado.into(),
                g.into(),
                doc.into(),
                pa.to_string().into(),
                reais(*pr).into(),
                fmt_decimal(*pc).into(),
                fmt_reais(*va).into(),
            ]
        })
        .collect();
    let colunas = vec![
        col_fixa("Data"),
        col("Segurado"),
        col("Seguradora"),
        col_fixa("Documento"),
        col_num("Parc."),
        col_num("Prêmio"),
        col_num("%"),
        col_num("Comissão"),
    ];
    let m = vec![
        titulo("Financeiro"),
        abas_financeiro("/comissoes"),
        form,
        paragrafo(vec![t("Total de comissões:"), t(fmt_reais(soma)).forte()]),
        tabela_ou(Tabela::new(colunas, linhas), "Nenhuma comissão."),
        paginas("/comissoes", &p.q, pag, n),
    ];
    tela("Comissões", "/parcelas", m)
}
