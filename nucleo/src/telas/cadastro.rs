//! Formulários gerados a partir da descrição dos campos: exibir, validar e gravar.

use crate::http::Campos;
use crate::{texto, Res};
use maud::{html, Markup};
use rusqlite::{params_from_iter, types::Value as Valor, Connection, OptionalExtension};

#[derive(Clone, Copy)]
pub enum Tipo {
    Texto,
    Area,
    Email,
    Data,
    Hora,
    Dinheiro,
    Decimal,
    Inteiro,
    /// CPF ou CNPJ com dígito verificador.
    Documento,
    Cep,
    /// Só os dígitos são gravados.
    Digitos,
    /// Maiúsculas sem hífen nem espaço (placa, chassi).
    Codigo,
    Opcoes(&'static [(&'static str, &'static str)]),
    /// `SELECT id, nome` para montar a lista.
    Ref(&'static str),
    SimNao,
}

pub struct Campo {
    pub col: &'static str,
    pub rotulo: &'static str,
    pub tipo: Tipo,
    pub obrigatorio: bool,
    /// Largura em colunas de uma grade de 6.
    pub larg: u8,
}

pub const fn campo(col: &'static str, rotulo: &'static str, tipo: Tipo, larg: u8) -> Campo {
    Campo { col, rotulo, tipo, obrigatorio: false, larg }
}

pub const fn exigido(col: &'static str, rotulo: &'static str, tipo: Tipo, larg: u8) -> Campo {
    Campo { col, rotulo, tipo, obrigatorio: true, larg }
}

pub struct Entidade {
    pub tabela: &'static str,
    pub nome: &'static str,
    pub campos: &'static [Campo],
}

pub type Erros = Vec<(&'static str, String)>;

/// Texto digitado → valor do banco.
fn interpretar(c: &Campo, s: &str) -> Result<Valor, String> {
    let s = s.trim();
    if s.is_empty() {
        if c.obrigatorio {
            return Err("Preencha este campo.".into());
        }
        return Ok(match c.tipo {
            Tipo::Dinheiro | Tipo::Decimal | Tipo::Inteiro | Tipo::SimNao => Valor::Integer(0),
            Tipo::Ref(_) => Valor::Null,
            _ => Valor::Text(String::new()),
        });
    }
    let txt = |s: String| Ok(Valor::Text(s));
    match c.tipo {
        Tipo::Texto | Tipo::Area => txt(s.into()),
        Tipo::Email => {
            if s.split([';', ',', ' '])
                .filter(|x| !x.is_empty())
                .all(|e| e.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.')))
            {
                txt(s.to_lowercase())
            } else {
                Err("E-mail inválido.".into())
            }
        }
        Tipo::Data => texto::ler_data(s).map(Valor::Text).ok_or_else(|| "Data inválida. Use dia/mês/ano.".into()),
        Tipo::Hora => {
            let d = texto::digitos(s);
            let h = if d.len() <= 2 { format!("{d:0>2}00") } else { format!("{d:0>4}") };
            if h.len() == 4 && h[..2] < *"24" && h[2..] < *"60" && d.len() <= 4 && !d.is_empty() {
                txt(format!("{}:{}", &h[..2], &h[2..]))
            } else {
                Err("Hora inválida. Exemplo: 14:30.".into())
            }
        }
        Tipo::Dinheiro => texto::ler_valor(s).map(Valor::Integer).ok_or_else(|| "Valor inválido. Exemplo: 1.234,56.".into()),
        Tipo::Decimal => texto::ler_decimal(s).map(Valor::Real).ok_or_else(|| "Número inválido.".into()),
        Tipo::Inteiro => s.parse().map(Valor::Integer).map_err(|_| "Número inválido.".into()),
        Tipo::Documento => {
            let d = texto::digitos(s);
            if texto::cpf_valido(&d) || texto::cnpj_valido(&d) {
                txt(d)
            } else {
                Err("CPF/CNPJ inválido. Confira os números.".into())
            }
        }
        Tipo::Cep => match texto::digitos(s) {
            d if d.len() == 8 => txt(d),
            _ => Err("O CEP tem 8 números.".into()),
        },
        Tipo::Digitos => match texto::digitos(s) {
            d if !d.is_empty() => txt(d),
            _ => Err("Digite só números.".into()),
        },
        Tipo::Codigo => txt(s.to_uppercase().chars().filter(|c| c.is_alphanumeric()).collect()),
        Tipo::Opcoes(o) => {
            if o.iter().any(|x| x.0 == s) {
                txt(s.into())
            } else {
                Err("Escolha uma opção.".into())
            }
        }
        Tipo::Ref(_) => s.parse().map(Valor::Integer).map_err(|_| "Escolha uma opção.".into()),
        Tipo::SimNao => Ok(Valor::Integer(1)),
    }
}

/// Valor do banco → texto do formulário.
fn apresentar(t: Tipo, v: &Valor) -> String {
    let s = crate::legado::texto_de(v);
    match (t, v) {
        (Tipo::Data, _) => texto::fmt_data(&s),
        (Tipo::Dinheiro, Valor::Integer(0)) | (Tipo::Decimal | Tipo::Inteiro | Tipo::SimNao, Valor::Integer(0)) => String::new(),
        (Tipo::Dinheiro, Valor::Integer(i)) => texto::fmt_valor(*i),
        (Tipo::Decimal, Valor::Integer(i)) => i.to_string(),
        (Tipo::Decimal, Valor::Real(r)) if *r == 0.0 => String::new(),
        (Tipo::Decimal, Valor::Real(r)) => texto::fmt_decimal(*r),
        (Tipo::Documento, _) => texto::fmt_doc(&s),
        (Tipo::Cep, _) => texto::fmt_cep(&s),
        _ => s,
    }
}

pub fn validar(e: &Entidade, f: &Campos) -> Result<Vec<Valor>, Erros> {
    let mut erros = Vec::new();
    let mut v = Vec::with_capacity(e.campos.len());
    for c in e.campos {
        match interpretar(c, f.get(c.col)) {
            Ok(x) => v.push(x),
            Err(m) => erros.push((c.col, m)),
        }
    }
    if erros.is_empty() {
        Ok(v)
    } else {
        Err(erros)
    }
}

/// Lê o registro já no formato do formulário.
pub fn carregar(c: &Connection, e: &Entidade, id: i64) -> Res<Option<Campos>> {
    let cols: Vec<&str> = e.campos.iter().map(|x| x.col).collect();
    Ok(c.prepare_cached(&format!("SELECT {} FROM {} WHERE id=?1", cols.join(","), e.tabela))?
        .query_row([id], |r| {
            let mut f = Campos::default();
            for (i, x) in e.campos.iter().enumerate() {
                f.definir(x.col, apresentar(x.tipo, &r.get::<_, Valor>(i)?));
            }
            Ok(f)
        })
        .optional()?)
}

/// Insere (id ausente) ou altera. `fixos` são colunas que não vêm do formulário.
pub fn gravar(c: &Connection, e: &Entidade, id: Option<i64>, v: Vec<Valor>, fixos: &[(&str, Valor)]) -> Res<i64> {
    let cols: Vec<&str> = e.campos.iter().map(|x| x.col).chain(fixos.iter().map(|x| x.0)).collect();
    let mut vals = v;
    vals.extend(fixos.iter().map(|x| x.1.clone()));
    match id {
        Some(id) => {
            let sets: Vec<String> = cols.iter().map(|x| format!("{x}=?")).collect();
            vals.push(Valor::Integer(id));
            let n = c.prepare_cached(&format!("UPDATE {} SET {} WHERE id=?", e.tabela, sets.join(",")))?.execute(params_from_iter(vals))?;
            if n == 0 {
                return Err("Este registro não existe mais.".into());
            }
            Ok(id)
        }
        None => {
            let m = vec!["?"; cols.len()].join(",");
            c.prepare_cached(&format!("INSERT INTO {}({}) VALUES({m})", e.tabela, cols.join(",")))?.execute(params_from_iter(vals))?;
            Ok(c.last_insert_rowid())
        }
    }
}

pub fn opcoes(c: &Connection, sql: &str) -> Res<Vec<(String, String)>> {
    let mut st = c.prepare_cached(sql)?;
    let v = st.query_map([], |r| Ok((r.get::<_, i64>(0)?.to_string(), r.get(1)?)))?.collect::<Result<_, _>>()?;
    Ok(v)
}

fn seletor(id: &str, nome: &str, atual: &str, op: &[(&str, &str)], vazio: bool) -> Markup {
    html! {
        select id=(id) name=(nome) {
            @if vazio { option value="" { "—" } }
            @for (v, t) in op { option value=(v) selected[*v == atual] { (t) } }
        }
    }
}

pub fn campos_html(c: &Connection, e: &Entidade, f: &Campos, erros: &Erros) -> Res<Markup> {
    let mut partes = Vec::new();
    for (i, x) in e.campos.iter().enumerate() {
        let v = f.get(x.col);
        let erro = erros.iter().find(|y| y.0 == x.col).map(|y| &y.1);
        let foco = if erros.is_empty() { i == 0 } else { erros[0].0 == x.col };
        let entrada = match x.tipo {
            Tipo::Area => html! { textarea id=(x.col) name=(x.col) rows="4" { (v) } },
            Tipo::Opcoes(o) => seletor(x.col, x.col, v, o, !x.obrigatorio && o.iter().all(|y| !y.0.is_empty())),
            Tipo::Ref(sql) => {
                let o = opcoes(c, sql)?;
                let o: Vec<(&str, &str)> = o.iter().map(|y| (y.0.as_str(), y.1.as_str())).collect();
                seletor(x.col, x.col, v, &o, true)
            }
            Tipo::SimNao => html! { input id=(x.col) name=(x.col) type="checkbox" value="1" checked[!v.is_empty() && v != "0"]; },
            t => {
                let dica = match t {
                    Tipo::Data => Some("dd/mm/aaaa"),
                    Tipo::Hora => Some("hh:mm"),
                    Tipo::Dinheiro => Some("0,00"),
                    _ => None,
                };
                let modo = matches!(
                    t,
                    Tipo::Data | Tipo::Hora | Tipo::Dinheiro | Tipo::Decimal | Tipo::Inteiro | Tipo::Documento | Tipo::Cep | Tipo::Digitos
                )
                .then_some("num");
                html! { input id=(x.col) name=(x.col) type="text" value=(v) placeholder=[dica] class=[modo] autofocus[foco] autocomplete="off"; }
            }
        };
        partes.push(html! {
            div class=(format!("campo l{}{}", x.larg, if erro.is_some() { " erro" } else { "" })) {
                label for=(x.col) { (x.rotulo) @if x.obrigatorio { " *" } }
                (entrada)
                @if let Some(m) = erro { span class="msg" { (m) } }
            }
        });
    }
    Ok(html! { div class="grade" { @for p in &partes { (p) } } })
}

/// Formulário completo com botões.
pub fn formulario(c: &Connection, e: &Entidade, f: &Campos, erros: &Erros, voltar: &str) -> Res<Markup> {
    Ok(html! {
        form method="post" class="cartao" {
            @if !erros.is_empty() { p class="aviso ruim" { "Confira os campos marcados em vermelho." } }
            (campos_html(c, e, f, erros)?)
            div class="botoes" {
                button class="principal" accesskey="s" { "Salvar" }
                a class="botao" href=(voltar) { "Cancelar" }
            }
        }
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn interpreta_campos() {
        let ler = |t, s: &str| interpretar(&campo("x", "X", t, 1), s);
        assert_eq!(ler(Tipo::Hora, "9").unwrap(), Valor::Text("09:00".into()));
        assert_eq!(ler(Tipo::Hora, "1430").unwrap(), Valor::Text("14:30".into()));
        assert!(ler(Tipo::Hora, "25:00").is_err());
        assert!(ler(Tipo::Hora, "ab").is_err());
        assert_eq!(ler(Tipo::Codigo, "abc-1d23").unwrap(), Valor::Text("ABC1D23".into()));
        assert!(ler(Tipo::Documento, "123").is_err());
        assert!(ler(Tipo::Email, "a@b").is_err());
        assert!(ler(Tipo::Email, "a@b.com; c@d.com.br").is_ok());
        assert_eq!(ler(Tipo::Dinheiro, "").unwrap(), Valor::Integer(0));
        assert!(interpretar(&exigido("x", "X", Tipo::Texto, 1), "  ").is_err());
        assert!(ler(Tipo::Opcoes(&[("A", "a")]), "B").is_err());
    }
}
