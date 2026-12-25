//! Leitura dos bancos legados (Access e dBase) em Rust puro.

pub mod dbf;

use crate::{texto, Res};
use rusqlite::types::Value as Valor;
use std::collections::HashMap;
use std::path::Path;

/// Uma tabela legada inteira em memória, com nomes de coluna em minúsculas.
#[derive(Default, Clone)]
pub struct Tabela {
    pub colunas: Vec<String>,
    pub linhas: Vec<Vec<Valor>>,
    indice: HashMap<String, usize>,
}

/// Texto de um valor; números inteiros saem sem casas decimais.
pub fn texto_de(v: &Valor) -> String {
    match v {
        Valor::Null | Valor::Blob(_) => String::new(),
        Valor::Integer(i) => i.to_string(),
        Valor::Real(r) => r.to_string(),
        Valor::Text(s) => s.trim().to_string(),
    }
}

impl Tabela {
    pub fn nova(colunas: Vec<String>, linhas: Vec<Vec<Valor>>) -> Self {
        let colunas: Vec<String> = colunas.iter().map(|c| c.to_lowercase()).collect();
        let indice = colunas.iter().enumerate().map(|(i, c)| (c.clone(), i)).collect();
        Tabela { colunas, linhas, indice }
    }

    pub fn iter(&self) -> impl Iterator<Item = Linha<'_>> {
        self.linhas.iter().map(|v| Linha { t: self, v })
    }
}

#[derive(Clone, Copy)]
pub struct Linha<'a> {
    t: &'a Tabela,
    v: &'a [Valor],
}

impl Linha<'_> {
    fn valor(&self, c: &str) -> &Valor {
        self.t.indice.get(c).and_then(|i| self.v.get(*i)).unwrap_or(&Valor::Null)
    }

    /// Texto aparado (vazio quando nulo ou coluna inexistente).
    pub fn s(&self, c: &str) -> String {
        texto_de(self.valor(c))
    }

    /// Código/número em texto: `0` conta como ausente.
    pub fn cod(&self, c: &str) -> String {
        let s = self.s(c);
        if s.bytes().all(|b| b == b'0') {
            String::new()
        } else {
            s
        }
    }

    /// Todas as colunas com seus textos.
    pub fn pares(&self) -> Vec<(String, String)> {
        self.t.colunas.iter().map(|c| (c.clone(), self.s(c))).collect()
    }

    pub fn f(&self, c: &str) -> f64 {
        match self.valor(c) {
            Valor::Integer(i) => *i as f64,
            Valor::Real(r) => *r,
            Valor::Text(s) => s.trim().replace(',', ".").parse().unwrap_or(0.0),
            _ => 0.0,
        }
    }

    pub fn i(&self, c: &str) -> i64 {
        self.f(c) as i64
    }

    pub fn centavos(&self, c: &str) -> i64 {
        (self.f(c) * 100.0).round() as i64
    }

    /// Só a data (AAAA-MM-DD), ou vazio. Descarta o "zero" do Access.
    pub fn data(&self, c: &str) -> String {
        let s = self.s(c);
        match s.get(..10) {
            Some(d) if d > "1900-01-01" => d.to_string(),
            _ => String::new(),
        }
    }
}

/// Banco Access aberto para leitura.
pub struct Mdb {
    leitor: jetdb::PageReader,
    catalogo: Vec<jetdb::CatalogEntry>,
    pub tabelas: Vec<String>,
}

impl Mdb {
    pub fn abrir(p: &Path) -> Res<Self> {
        let erro = |e: jetdb::FileError| format!("{}: {e}", p.display());
        let mut leitor = jetdb::PageReader::open(p).map_err(erro)?;
        let catalogo = jetdb::read_catalog(&mut leitor).map_err(erro)?;
        let mut tabelas = jetdb::table_names(&mut leitor).map_err(erro)?;
        tabelas.sort();
        Ok(Mdb { leitor, catalogo, tabelas })
    }

    /// Lê uma tabela (nome sem diferenciar maiúsculas); vazia se não existir.
    pub fn tabela(&mut self, nome: &str) -> Res<Tabela> {
        let Some(real) = self.tabelas.iter().find(|t| t.eq_ignore_ascii_case(nome)).cloned() else {
            return Ok(Tabela::default());
        };
        let erro = |e: jetdb::FileError| format!("tabela {real}: {e}");
        let ent = jetdb::find_table(&self.catalogo, &real).map_err(erro)?;
        let mut def = jetdb::read_table_def(&mut self.leitor, &ent.name, ent.table_page).map_err(erro)?;
        // O jetdb devolve Null para texto de largura fixa (CHAR). Declarado como
        // tipo desconhecido, ele entrega os bytes crus, decodificados aqui.
        let mut char_fixo = vec![false; def.columns.len()];
        for (c, fixo) in def.columns.iter_mut().zip(&mut char_fixo) {
            if c.is_fixed && matches!(c.col_type, jetdb::ColumnType::Text) {
                c.col_type = jetdb::ColumnType::Unknown(10);
                *fixo = true;
            }
        }
        let r = jetdb::read_table_rows(&mut self.leitor, &def).map_err(erro)?;
        if r.skipped_rows > 0 {
            return Err(format!("tabela {real}: {} linhas ilegíveis", r.skipped_rows).into());
        }
        let colunas = def.columns.iter().map(|c| c.name.clone()).collect();
        let jet3 = self.leitor.header().version.is_jet3();
        let linhas = r
            .rows
            .into_iter()
            .map(|l| {
                l.into_iter()
                    .zip(&char_fixo)
                    .map(|(v, fixo)| match v {
                        jetdb::Value::Binary(b) if *fixo => Valor::Text(texto_fixo(&b, jet3)),
                        v => converter(v),
                    })
                    .collect()
            })
            .collect();
        Ok(Tabela::nova(colunas, linhas))
    }
}

/// Texto de coluna CHAR: UTF-16LE, ou um byte por letra quando comprimido
/// (marcado por FF FE) ou no formato antigo do Access 97.
fn texto_fixo(b: &[u8], jet3: bool) -> String {
    let s: String = if let Some(r) = b.strip_prefix(&[0xFF, 0xFE]) {
        r.iter().map(|c| *c as char).collect()
    } else if jet3 {
        b.iter().map(|c| *c as char).collect()
    } else {
        char::decode_utf16(b.chunks_exact(2).map(|p| u16::from_le_bytes([p[0], p[1]]))).map(|r| r.unwrap_or('?')).collect()
    };
    s.trim_matches(|c: char| c == '\0' || c.is_whitespace()).to_string()
}

fn converter(v: jetdb::Value) -> Valor {
    use jetdb::Value as V;
    let real = |f: f64| {
        if f.fract() == 0.0 && f.abs() < 9e15 {
            Valor::Integer(f as i64)
        } else {
            Valor::Real(f)
        }
    };
    match v {
        V::Null => Valor::Null,
        V::Bool(b) => Valor::Integer(b.into()),
        V::Byte(n) => Valor::Integer(n.into()),
        V::Int(n) => Valor::Integer(n.into()),
        V::Long(n) => Valor::Integer(n.into()),
        V::BigInt(n) => Valor::Integer(n),
        // Arredonda a dízima que apareceria ao promover f32 para f64.
        V::Float(f) => real(f.to_string().parse().unwrap_or(f64::from(f))),
        V::Double(f) => real(f),
        V::Text(s) => Valor::Text(s),
        V::Binary(b) => Valor::Blob(b),
        V::Money(s) | V::Numeric(s) => s.parse::<f64>().map(real).unwrap_or(Valor::Text(s)),
        V::Timestamp(f) => texto::data_serial(f).map_or(Valor::Null, Valor::Text),
        V::Guid(s) | V::DateTimeExtended(s) => Valor::Text(s),
        _ => Valor::Null,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn char_de_largura_fixa() {
        assert_eq!(texto_fixo(&[0xFF, 0xFE, b'F', b' ', 0], false), "F");
        assert_eq!(texto_fixo(&[b'J', 0, 0xE3, 0, b' ', 0], false), "Jã");
        assert_eq!(texto_fixo(b"AB  ", true), "AB");
    }

    #[test]
    fn valores_da_linha() {
        let t = Tabela::nova(
            vec!["COD".into(), "Vl".into(), "dt".into()],
            vec![vec![Valor::Integer(0), Valor::Real(10.005), Valor::Text("1899-12-30".into())]],
        );
        let l = t.iter().next().unwrap();
        assert_eq!((l.s("cod").as_str(), l.cod("cod").as_str()), ("0", ""));
        assert_eq!(l.centavos("vl"), 1001);
        assert_eq!(l.data("dt"), "");
        assert_eq!(l.s("inexistente"), "");
    }
}
