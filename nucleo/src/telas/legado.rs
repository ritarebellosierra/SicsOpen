//! Consulta às tabelas originais do SICS e da Azul, exatamente como estavam.

use super::*;
use crate::app::{tela, App, Saida, R};
use crate::pedido::{codificar, Pedido};
use crate::texto::fmt_int;
use crate::vista::{
    botao, col, col_num, entrada, filtros, link, nota, paragrafo, t, tabela_ou, titulo, titulo_com, Bloco, Entrada, Tabela,
};
use rusqlite::types::Value as Valor;

fn aspas(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

pub fn rota(a: &mut App, p: &Pedido, r: &[&str]) -> R {
    let arq = a.dir.join("legado.db");
    if !arq.exists() {
        let m = vec![
            titulo("SICS antigo"),
            Bloco::Quadro(vec![
                paragrafo(vec![t("Os dados do SICS ainda não foram trazidos para este computador.")]),
                Bloco::Botoes(vec![botao("Trazer os dados do SICS antigo", "/config/importar").principal()]),
            ]),
        ];
        return tela("SICS antigo", "/legado", m);
    }
    let c = crate::banco::abrir_leitura(&arq)?;
    let mut st = c.prepare("SELECT bit,nome FROM _fontes ORDER BY bit")?;
    let fontes: Vec<(i64, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    match r {
        [] => {
            let q = p.q.get("q").to_lowercase();
            let mut st = c.prepare("SELECT nome,linhas,colunas FROM _tabelas WHERE instr(nome,?1)>0 AND (?2 OR linhas>0) ORDER BY nome")?;
            let vazias = p.q.get("vazias") == "1";
            let t_: Vec<(String, i64, i64)> =
                st.query_map(rusqlite::params![q, vazias], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
            let mut st = a.c.prepare_cached("SELECT nome,caminho,clientes,seguros,clientes_novos,seguros_novos FROM fontes ORDER BY id")?;
            type O = (String, String, i64, i64, i64, i64);
            let o: Vec<O> =
                st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?.collect::<Result<_, _>>()?;
            let bancos = o
                .iter()
                .map(|(n, _, cl, s, cn, sn)| {
                    vec![n.into(), cl.to_string().into(), cn.to_string().into(), s.to_string().into(), sn.to_string().into()]
                })
                .collect();
            let colunas = vec![col("Banco"), col_num("Clientes"), col_num("só aqui*"), col_num("Apólices"), col_num("só aqui*")];
            let tabelas = t_
                .iter()
                .map(|(n, l, k)| vec![link(n, format!("/legado/{}", codificar(n))).into(), fmt_int(*l).into(), k.to_string().into()])
                .collect();
            let campos = vec![
                entrada("q", "Nome da tabela", q.as_str()).largura(4).foco(true),
                entrada("vazias", "Mostrar vazias", if vazias { "1" } else { "" }).tipo(Entrada::Marca).largura(1),
            ];
            let m = vec![
                titulo("SICS antigo"),
                paragrafo(vec![t("Tabelas originais, só para consulta. Nada aqui é alterado pelo SicsOpen.")]),
                Bloco::Recolhivel {
                    titulo: format!("Bancos encontrados neste computador ({})", o.len()),
                    aberto: false,
                    blocos: vec![
                        Tabela::new(colunas, bancos).into(),
                        nota("* Registros que não existiam nas versões mais novas e foram recuperados deste banco."),
                    ],
                },
                filtros(campos, "Procurar").into(),
                tabela_ou(Tabela::new(vec![col("Tabela"), col_num("Linhas"), col_num("Colunas")], tabelas), "Nenhuma tabela."),
            ];
            tela("SICS antigo", "/legado", m)
        }
        [nome] => {
            // O nome só é usado se constar do catálogo.
            let existe: bool = c.query_row("SELECT EXISTS(SELECT 1 FROM _tabelas WHERE nome=?1)", [nome], |r| r.get(0))?;
            if !existe {
                return Ok(Saida::NaoAchei);
            }
            let mut st = c.prepare("SELECT name FROM pragma_table_info(?1) WHERE name<>'_fontes'")?;
            let cols: Vec<String> = st.query_map([nome], |r| r.get(0))?.collect::<Result<_, _>>()?;
            let t = aspas(nome);
            let q = p.q.get("q");
            let mut cond = vec!["1=1".to_string()];
            let mut v: Vec<Valor> = Vec::new();
            if !q.is_empty() {
                v.push(Valor::Text(format!("%{q}%")));
                cond.push(format!(
                    "({})",
                    cols.iter().map(|c| format!("CAST({} AS TEXT) LIKE ?1", aspas(c))).collect::<Vec<_>>().join(" OR ")
                ));
            }
            let fonte = p.q.i("fonte").filter(|f| fontes.iter().any(|x| x.0 == *f));
            if let Some(f) = fonte {
                cond.push(format!("_fontes & {}", 1i64 << f));
            }
            let cond = cond.join(" AND ");
            let total: i64 =
                c.query_row(&format!("SELECT count(*) FROM {t} WHERE {cond}"), rusqlite::params_from_iter(&v), |r| r.get(0))?;
            let pag = p.q.i("p").unwrap_or(1).max(1);
            let sel = cols.iter().map(|c| aspas(c)).collect::<Vec<_>>().join(",");
            let mut st = c.prepare(&format!("SELECT {sel} FROM {t} WHERE {cond} LIMIT {PAGINA} OFFSET {}", (pag - 1) * PAGINA))?;
            let linhas: Vec<Vec<String>> = st
                .query_map(rusqlite::params_from_iter(&v), |r| {
                    (0..cols.len())
                        .map(|i| {
                            r.get::<_, Valor>(i).map(|v| match v {
                                Valor::Blob(b) => format!("[{} bytes]", b.len()),
                                v => crate::legado::texto_de(&v),
                            })
                        })
                        .collect()
                })?
                .collect::<Result<_, _>>()?;
            // Colunas sem nada nesta página só atrapalham a leitura.
            let uteis: Vec<usize> = (0..cols.len()).filter(|i| linhas.iter().any(|l| !l[*i].is_empty())).collect();
            let presentes: i64 = c.query_row(&format!("SELECT coalesce((SELECT max(_fontes) FROM {t}),0)"), [], |r| r.get(0))?;
            let endereco = format!("/legado/{}", codificar(nome));
            let bancos = fontes.iter().filter(|x| (1i64 << x.0) <= presentes).map(|(b, n)| (b.to_string(), n.clone()));
            let campos = vec![
                entrada("q", "Procurar em qualquer coluna", q).largura(3).foco(true),
                entrada("fonte", "Banco", fonte.map(|f| f.to_string()).unwrap_or_default())
                    .opcoes(std::iter::once((String::new(), "Todos".to_string())).chain(bancos)),
            ];
            let tabela = Tabela::new(
                uteis.iter().map(|i| col(cols[*i].as_str())).collect(),
                linhas.iter().map(|l| uteis.iter().map(|i| (&l[*i]).into()).collect()).collect(),
            );
            let mut form = filtros(campos, "Procurar");
            form.acao = endereco.clone();
            let mut m = vec![
                titulo_com(format!("Tabela {nome}"), vec![botao("Todas as tabelas", "/legado")]),
                form.into(),
                tabela_ou(tabela, "Nenhuma linha."),
                paginas(&endereco, &p.q, pag, total),
            ];
            if uteis.len() < cols.len() {
                m.push(nota(format!("{} colunas vazias nesta página foram omitidas.", cols.len() - uteis.len())));
            }
            tela(format!("Tabela {nome}"), "/legado", m)
        }
        _ => Ok(Saida::NaoAchei),
    }
}
