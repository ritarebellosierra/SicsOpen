use super::cadastro::{self, campo, exigido, Entidade, Tipo};
use super::*;
use crate::app::{ir, tela, App, Saida, R};
use crate::pedido::Pedido;
use crate::texto::fmt_data;
use crate::vista::{acao, col, col_fixa, col_num, link, nota, paragrafo, t, tabela_ou, titulo, Bloco, Tabela};
use rusqlite::{types::Value as Valor, OptionalExtension};

static SINISTRO: Entidade = Entidade {
    tabela: "sinistros",
    nome: "sinistro",
    campos: &[
        exigido("ocorrencia", "Data da ocorrência", Tipo::Data, 2),
        campo("aviso_em", "Avisado em", Tipo::Data, 2),
        campo("situacao", "Situação (em análise, indenizado…)", Tipo::Texto, 2),
        campo("numero", "Nº do sinistro", Tipo::Texto, 2),
        campo("aviso", "Nº do aviso", Tipo::Texto, 2),
        campo("terceiros", "Envolve terceiros", Tipo::SimNao, 2),
        campo("estimado_c", "Valor estimado (R$)", Tipo::Dinheiro, 1),
        campo("franquia_c", "Franquia (R$)", Tipo::Dinheiro, 1),
        campo("indenizado_c", "Indenizado (R$)", Tipo::Dinheiro, 2),
        campo("indenizacao", "Data da indenização", Tipo::Data, 2),
        campo("oficina", "Oficina", Tipo::Texto, 2),
        campo("oficina_telefone", "Telefone da oficina", Tipo::Texto, 1),
        campo("oficina_endereco", "Endereço da oficina", Tipo::Texto, 3),
        campo("historico", "Histórico e andamento", Tipo::Area, 6),
    ],
};

pub fn rota(a: &mut App, p: &Pedido, r: &[&str]) -> R {
    match r {
        [] => lista(a, p),
        ["novo"] => match p.q.i("seguro") {
            Some(s) => editar(a, p, None, s),
            None => ir("Abra a apólice e use “Avisar sinistro”.", "/seguros"),
        },
        [id, resto @ ..] => {
            let Ok(id) = id.parse::<i64>() else { return Ok(Saida::NaoAchei) };
            let seg: Option<i64> = a.c.query_row("SELECT seguro_id FROM sinistros WHERE id=?1", [id], |r| r.get(0)).optional()?;
            match (seg, resto) {
                (Some(s), []) => editar(a, p, Some(id), s),
                (Some(s), ["excluir"]) if p.post => {
                    a.c.execute("DELETE FROM sinistros WHERE id=?1", [id])?;
                    ir("Sinistro excluído.", format!("/seguros/{s}"))
                }
                _ => Ok(Saida::NaoAchei),
            }
        }
    }
}

fn lista(a: &App, p: &Pedido) -> R {
    let pag = p.q.i("p").unwrap_or(1).max(1);
    let total: i64 = a.c.query_row("SELECT count(*) FROM sinistros", [], |r| r.get(0))?;
    let mut st = a.c.prepare_cached(
        "SELECT x.id,x.ocorrencia,c.nome,coalesce((SELECT descricao FROM veiculos WHERE seguro_id=s.id LIMIT 1),(SELECT local FROM riscos WHERE seguro_id=s.id LIMIT 1),''),
           coalesce(g.nome,''),x.numero,x.indenizado_c,x.situacao FROM sinistros x JOIN seguros s ON s.id=x.seguro_id JOIN clientes c ON c.id=s.cliente_id
         LEFT JOIN seguradoras g ON g.id=s.seguradora_id ORDER BY x.ocorrencia DESC LIMIT ?1 OFFSET ?2",
    )?;
    type L = (i64, String, String, String, String, String, i64, String);
    let l: Vec<L> = st
        .query_map([PAGINA, (pag - 1) * PAGINA], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?))
        })?
        .collect::<Result<_, _>>()?;
    let linhas = l
        .iter()
        .map(|(i, d, c, o, g, n, v, s)| {
            vec![link(fmt_data(d), format!("/sinistros/{i}")).into(), c.into(), o.into(), g.into(), n.into(), reais(*v).into(), s.into()]
        })
        .collect();
    let colunas =
        vec![col_fixa("Ocorrência"), col("Segurado"), col("Objeto"), col("Seguradora"), col("Nº"), col_num("Indenizado"), col("Situação")];
    let m = vec![
        titulo("Sinistros"),
        nota("Para registrar um sinistro, abra a apólice e use “Avisar sinistro”."),
        tabela_ou(Tabela::new(colunas, linhas), "Nenhum sinistro."),
        paginas("/sinistros", &p.q, pag, total),
    ];
    tela("Sinistros", "/sinistros", m)
}

fn editar(a: &mut App, p: &Pedido, id: Option<i64>, seg: i64) -> R {
    let info: Option<(String, String)> = a.c
        .query_row(
            "SELECT c.nome,coalesce(r.nome,'')||' — apólice '||s.apolice FROM seguros s JOIN clientes c ON c.id=s.cliente_id LEFT JOIN ramos r ON r.id=s.ramo_id WHERE s.id=?1",
            [seg],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((nome, apolice)) = info else { return Ok(Saida::NaoAchei) };
    let voltar = format!("/seguros/{seg}");
    let mut erros = Vec::new();
    let mut f = p.f.clone();
    if p.post {
        match cadastro::validar(&SINISTRO, &f) {
            Ok(v) => {
                cadastro::gravar(&a.c, &SINISTRO, id, v, &[("seguro_id", Valor::Integer(seg))])?;
                return ir("Sinistro salvo.", voltar);
            }
            Err(e) => erros = e,
        }
    } else if let Some(i) = id {
        f = cadastro::carregar(&a.c, &SINISTRO, i)?.unwrap_or_default();
    } else {
        f.definir("aviso_em", fmt_data(&a.hoje));
    }
    let mut m = vec![titulo("Sinistro"), paragrafo(vec![t(nome).forte(), t("·"), link(apolice, voltar.as_str())])];
    m.extend(cadastro::formulario(&a.c, &SINISTRO, &f, &erros, &voltar)?);
    if let Some(i) = id {
        m.push(Bloco::Botoes(vec![acao("Excluir", format!("/sinistros/{i}/excluir")).perigo()]));
    }
    tela("Sinistro", "/sinistros", m)
}
