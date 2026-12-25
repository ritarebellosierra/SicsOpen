//! Telas em HTML geradas no Rust. Sem JavaScript.

pub mod agenda;
pub mod cadastro;
pub mod cadastros;
pub mod clientes;
pub mod config;
pub mod financeiro;
pub mod legado;
pub mod painel;
pub mod relatorios;
pub mod seguros;
pub mod sinistros;

use crate::http::Campos;
use crate::texto;
use maud::{html, Markup, DOCTYPE};

pub const ESTILO: &str = include_str!("estilo.css");
/// Registros por página.
pub const PAGINA: i64 = 40;

const MENU: [(&str, &str, &str); 9] = [
    ("/", "Início", "1"),
    ("/clientes", "Clientes", "2"),
    ("/seguros", "Apólices", "3"),
    ("/parcelas", "Financeiro", "4"),
    ("/sinistros", "Sinistros", "5"),
    ("/agenda", "Agenda", "6"),
    ("/relatorios", "Relatórios", "7"),
    ("/cadastros", "Cadastros", "8"),
    ("/legado", "SICS antigo", "9"),
];

pub fn pagina(titulo: &str, usuario: Option<&str>, atual: &str, aviso: Option<(bool, String)>, corpo: Markup) -> Markup {
    html! {
        (DOCTYPE)
        html lang="pt-BR" {
            head {
                meta charset="utf-8";
                title { (titulo) " — SicsOpen" }
                link rel="stylesheet" href="/estilo.css";
            }
            body {
                @if let Some(u) = usuario {
                    header {
                        b { "SicsOpen" }
                        @for (url, nome, tecla) in MENU {
                            a href=(url) accesskey=(tecla) class=[(url == atual).then_some("aqui")] { (nome) }
                        }
                        span class="fim" {
                            a href="/config" class=[(atual == "/config").then_some("aqui")] { "Configurações" }
                            a href="/sair" title=(format!("Usuário: {u}")) { "Sair" }
                        }
                    }
                }
                main {
                    @if let Some((bom, m)) = aviso { p class={ "aviso " (if bom { "ok" } else { "ruim" }) } { (m) } }
                    (corpo)
                }
            }
        }
    }
}

/// Página que leva imediatamente a outra (após gravar).
pub fn ir(url: &str) -> Markup {
    html! {
        (DOCTYPE)
        html { head { meta charset="utf-8"; meta http-equiv="refresh" content=(format!("0;url={url}")); title { "SicsOpen" } }
        body { a href=(url) { "Continuar" } } }
    }
}

pub fn dado(rotulo: &str, valor: &str) -> Markup {
    html! { @if !valor.is_empty() { div { dt { (rotulo) } dd { (valor) } } } }
}

/// Dinheiro só quando diferente de zero.
pub fn reais(c: i64) -> String {
    if c == 0 {
        String::new()
    } else {
        texto::fmt_reais(c)
    }
}

pub fn paginas(q: &Campos, p: i64, total: i64) -> Markup {
    let n = (total + PAGINA - 1) / PAGINA;
    html! {
        div class="paginas" {
            @if p > 1 { a class="botao pequeno" href=(q.com("p", p - 1)) { "◀ Anterior" } }
            span class="fraco" { (texto::fmt_int(total)) @if total == 1 { " registro" } @else { " registros" } @if n > 1 { " · página " (p) " de " (n) } }
            @if p < n { a class="botao pequeno" href=(q.com("p", p + 1)) { "Próxima ▶" } }
        }
    }
}

/// Botão que envia um POST sem campos.
pub fn acao(url: &str, nome: &str, classe: &str) -> Markup {
    html! { form method="post" action=(url) class="linha" { button class=(classe) { (nome) } } }
}

/// Tela de confirmação antes de excluir.
pub fn confirmar(pergunta: &str, detalhe: &str, url: &str, voltar: &str) -> Markup {
    html! {
        div class="cartao" {
            h1 { (pergunta) }
            p { (detalhe) }
            div class="botoes" { (acao(url, "Sim, excluir", "perigo")) a class="botao" href=(voltar) { "Não, voltar" } }
        }
    }
}

pub fn botao_imprimir() -> Markup {
    html! { a class="botao" href="/imprimir" accesskey="p" { "Imprimir" } }
}
