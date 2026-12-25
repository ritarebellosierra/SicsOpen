//! Fluxo e controle dos dados, do banco antigo até as saídas.
//!
//! ```text
//! cargo test --test fluxo                  a suíte toda (segundos)
//! SICS_DATA=data cargo test --release --test fluxo reais -- --nocapture    bancos reais
//! ```
//!
//! É um binário só (ligar é caro num PC fraco) e sem dependências novas. As
//! conferências são feitas no banco; o que depende da interface fica em `comum`.

mod comum;

mod arquivos;
mod buscas;
mod controle;
mod copias;
mod financeiro;
mod formularios;
mod integridade;
mod propriedades;
mod reais;
mod saidas;
mod uniao;
mod volume;
