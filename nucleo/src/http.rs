//! Pedidos e respostas das telas, independentes da janela que as exibe.

/// Pares nome/valor de uma query string ou formulário.
#[derive(Default, Clone, Debug)]
pub struct Campos(pub Vec<(String, String)>);

fn decodificar(s: &str) -> String {
    let b = s.as_bytes();
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |x: u8| (x as char).to_digit(16);
        match b[i] {
            b'+' => o.push(b' '),
            b'%' => match (b.get(i + 1).copied().and_then(hex), b.get(i + 2).copied().and_then(hex)) {
                (Some(a), Some(c)) => {
                    o.push((a * 16 + c) as u8);
                    i += 2;
                }
                _ => o.push(b'%'),
            },
            c => o.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&o).into_owned()
}

pub fn codificar(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

impl Campos {
    pub fn ler(s: &str) -> Self {
        Campos(
            s.split('&')
                .filter(|p| !p.is_empty())
                .map(|p| {
                    let (k, v) = p.split_once('=').unwrap_or((p, ""));
                    (decodificar(k), decodificar(v).replace("\r\n", "\n").trim().to_string())
                })
                .collect(),
        )
    }

    pub fn get(&self, k: &str) -> &str {
        self.0.iter().find(|x| x.0 == k).map_or("", |x| &x.1)
    }

    pub fn i(&self, k: &str) -> Option<i64> {
        self.get(k).parse().ok()
    }

    pub fn definir(&mut self, k: &str, v: impl Into<String>) {
        let v = v.into();
        match self.0.iter_mut().find(|x| x.0 == k) {
            Some(x) => x.1 = v,
            None => self.0.push((k.into(), v)),
        }
    }

    /// Mesma consulta com um campo trocado (paginação, ordenação).
    pub fn com(&self, k: &str, v: impl ToString) -> String {
        let mut c = self.clone();
        c.definir(k, v.to_string());
        let p: Vec<String> = c.0.iter().filter(|x| !x.1.is_empty()).map(|(k, v)| format!("{}={}", codificar(k), codificar(v))).collect();
        format!("?{}", p.join("&"))
    }
}

#[derive(Debug, Clone)]
pub struct Pedido {
    pub post: bool,
    pub caminho: String,
    pub q: Campos,
    pub f: Campos,
}

impl Pedido {
    pub fn novo(metodo: &str, caminho: &str, query: &str, corpo: &[u8]) -> Self {
        let post = metodo.eq_ignore_ascii_case("POST");
        let f = if post { Campos::ler(&String::from_utf8_lossy(corpo)) } else { Campos::default() };
        Pedido { post, caminho: decodificar(&caminho.replace('+', "%2B")), q: Campos::ler(query), f }
    }
}

pub struct Resposta {
    pub status: u16,
    pub tipo: &'static str,
    pub corpo: Vec<u8>,
}

/// Nada externo carrega, nenhum script roda: só o CSS embutido.
pub const CSP: &str = "default-src 'none'; style-src 'self'; img-src 'self' data:; form-action 'self'; base-uri 'none'";

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn formulario() {
        let c = Campos::ler("nome=Jos%C3%A9+da+Silva&x=100%25&y=%zz&vazio=&q=a%0D%0Ab");
        assert_eq!(c.get("nome"), "José da Silva");
        assert_eq!(c.get("x"), "100%");
        assert_eq!(c.get("y"), "%zz");
        assert_eq!(c.get("q"), "a\nb");
        assert_eq!(c.get("nada"), "");
        assert_eq!(Campos::ler("q=a b&p=2").com("p", 3), "?q=a%20b&p=3");
        assert_eq!(decodificar(&codificar("ação & 50%+")), "ação & 50%+");
    }
}
