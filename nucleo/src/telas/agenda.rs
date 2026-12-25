use super::cadastro::{self, campo, exigido, Entidade, Tipo};
use super::*;
use crate::app::{ir, tela, App, Saida, R};
use crate::pedido::Pedido;
use crate::texto::fmt_data;
use crate::vista::{acao, botao, botao_linha, col, col_fixa, link, selo, t, tabela_ou, titulo, titulo_com, Bloco, Celula, Cor, Tabela};

static COMPROMISSO: Entidade = Entidade {
    tabela: "agenda",
    nome: "compromisso",
    campos: &[
        exigido("titulo", "Compromisso", Tipo::Texto, 6),
        exigido("data", "Data", Tipo::Data, 2),
        campo("hora", "Hora", Tipo::Hora, 1),
        campo("feito", "Já feito", Tipo::SimNao, 1),
        campo("descricao", "Anotações", Tipo::Area, 6),
    ],
};

pub fn rota(a: &mut App, p: &Pedido, r: &[&str]) -> R {
    match r {
        [] => lista(a, p),
        ["novo"] => editar(a, p, None),
        [id] => match id.parse() {
            Ok(i) => editar(a, p, Some(i)),
            Err(_) => Ok(Saida::NaoAchei),
        },
        [id, "feito"] if p.post => {
            a.c.execute("UPDATE agenda SET feito=1-feito WHERE id=?1", [id])?;
            ir("", "/agenda")
        }
        [id, "excluir"] if p.post => {
            a.c.execute("DELETE FROM agenda WHERE id=?1", [id])?;
            ir("Compromisso excluído.", "/agenda")
        }
        _ => Ok(Saida::NaoAchei),
    }
}

fn lista(a: &App, p: &Pedido) -> R {
    let feitos = p.q.get("ver") == "feitos";
    let pag = p.q.i("p").unwrap_or(1).max(1);
    let total: i64 = a.c.query_row("SELECT count(*) FROM agenda WHERE feito=?1", [feitos], |r| r.get(0))?;
    let mut st = a.c.prepare_cached(&format!(
        "SELECT id,data,hora,titulo,descricao FROM agenda WHERE feito=?1 ORDER BY data {0},hora {0} LIMIT ?2 OFFSET ?3",
        if feitos { "DESC" } else { "" }
    ))?;
    let l: Vec<(i64, String, String, String, String)> = st
        .query_map(rusqlite::params![feitos, PAGINA, (pag - 1) * PAGINA], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
        .collect::<Result<_, _>>()?;
    let linhas = l
        .iter()
        .map(|(i, d, h, titulo_, o)| {
            let atrasado = if !feitos && *d < a.hoje { selo("atrasado", Cor::Alerta) } else { t("") };
            vec![
                Celula::de(vec![vec![t(format!("{} {h}", fmt_data(d))), atrasado]]),
                Celula::de(vec![vec![link(titulo_, format!("/agenda/{i}"))], vec![t(o).fraco()]]),
                botao_linha(if feitos { "Reabrir" } else { "Concluir" }, format!("/agenda/{i}/feito")).into(),
            ]
        })
        .collect();
    let m = vec![
        titulo_com("Agenda", vec![botao("Novo compromisso", "/agenda/novo").principal().tecla('n')]),
        abas(
            if feitos { "/agenda?ver=feitos" } else { "/agenda" },
            &[("Pendentes", "/agenda"), ("Concluídos e antigos", "/agenda?ver=feitos")],
        ),
        tabela_ou(Tabela::new(vec![col_fixa(""), col(""), col_fixa("")], linhas), "Nenhum compromisso."),
        paginas("/agenda", &p.q, pag, total),
    ];
    tela("Agenda", "/agenda", m)
}

fn editar(a: &mut App, p: &Pedido, id: Option<i64>) -> R {
    let mut erros = Vec::new();
    let mut f = p.f.clone();
    if p.post {
        match cadastro::validar(&COMPROMISSO, &f) {
            Ok(v) => {
                cadastro::gravar(&a.c, &COMPROMISSO, id, v, &[])?;
                return ir("Compromisso salvo.", "/agenda");
            }
            Err(e) => erros = e,
        }
    } else if let Some(i) = id {
        match cadastro::carregar(&a.c, &COMPROMISSO, i)? {
            Some(x) => f = x,
            None => return Ok(Saida::NaoAchei),
        }
    } else {
        f.definir("data", fmt_data(&a.hoje));
    }
    let mut m = vec![titulo("Compromisso")];
    m.extend(cadastro::formulario(&a.c, &COMPROMISSO, &f, &erros, "/agenda")?);
    if let Some(i) = id {
        m.push(Bloco::Botoes(vec![acao("Excluir", format!("/agenda/{i}/excluir")).perigo()]));
    }
    tela("Compromisso", "/agenda", m)
}
