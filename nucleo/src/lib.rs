//! Núcleo do SicsOpen: tudo que não é janela.

pub mod app;
pub mod auth;
pub mod banco;
pub mod importar;
pub mod legado;
pub mod pastas;
pub mod pdf;
pub mod pedido;
pub mod telas;
pub mod texto;
pub mod vista;

/// Erro já em português, pronto para mostrar ao usuário.
#[derive(Debug)]
pub struct Erro(pub String);

impl std::fmt::Display for Erro {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Erro {}

impl From<String> for Erro {
    fn from(s: String) -> Self {
        Erro(s)
    }
}

impl From<&str> for Erro {
    fn from(s: &str) -> Self {
        Erro(s.into())
    }
}

impl From<rusqlite::Error> for Erro {
    fn from(e: rusqlite::Error) -> Self {
        Erro(format!("Erro no banco de dados: {e}"))
    }
}

impl From<std::io::Error> for Erro {
    fn from(e: std::io::Error) -> Self {
        Erro(format!("Erro de arquivo: {e}"))
    }
}

pub type Res<T> = Result<T, Erro>;
