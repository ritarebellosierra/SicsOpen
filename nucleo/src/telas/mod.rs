//! As telas do programa: consultam o banco e descrevem o que mostrar.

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

use crate::pedido::Campos;
use crate::texto;
use crate::vista::{acao, botao, nota, Bloco, Botao, Destino, Estilo};

/// Registros por página.
pub const PAGINA: i64 = 40;
/// Linhas por página nos relatórios (a impressão traz tudo).
pub const PAGINA_RELATORIO: usize = 200;

pub const MENU: [(&str, &str, char); 9] = [
    ("/", "Início", '1'),
    ("/clientes", "Clientes", '2'),
    ("/seguros", "Apólices", '3'),
    ("/parcelas", "Financeiro", '4'),
    ("/sinistros", "Sinistros", '5'),
    ("/agenda", "Agenda", '6'),
    ("/relatorios", "Relatórios", '7'),
    ("/cadastros", "Cadastros", '8'),
    ("/legado", "SICS antigo", '9'),
];

/// Par rótulo/valor, só quando há valor.
pub fn dado(rotulo: &str, valor: &str) -> Option<(String, String)> {
    (!valor.is_empty()).then(|| (rotulo.to_string(), valor.to_string()))
}

/// Dinheiro só quando diferente de zero.
pub fn reais(c: i64) -> String {
    if c == 0 {
        String::new()
    } else {
        texto::fmt_reais(c)
    }
}

/// Total de registros e, se passar de uma página, anterior e próxima.
pub fn paginas(caminho: &str, q: &Campos, p: i64, total: i64) -> Bloco {
    paginas_de(caminho, q, p, total, PAGINA)
}

pub fn paginas_de(caminho: &str, q: &Campos, p: i64, total: i64, por_pagina: i64) -> Bloco {
    let n = (total + por_pagina - 1) / por_pagina;
    let mut texto = format!("{} {}", texto::fmt_int(total), if total == 1 { "registro" } else { "registros" });
    if n > 1 {
        texto.push_str(&format!(" · página {p} de {n}"));
    }
    let vai = |x: i64| format!("{caminho}{}", q.com("p", x));
    Bloco::Paginas { anterior: (p > 1).then(|| vai(p - 1)), proxima: (p < n).then(|| vai(p + 1)), texto }
}

/// Tela de confirmação antes de excluir.
pub fn confirmar(pergunta: &str, detalhe: &str, url: &str, voltar: &str) -> Vec<Bloco> {
    vec![Bloco::Quadro(vec![
        crate::vista::titulo(pergunta),
        crate::vista::paragrafo(vec![crate::vista::t(detalhe)]),
        Bloco::Botoes(vec![acao("Sim, excluir", url).perigo(), botao("Não, voltar", voltar)]),
    ])]
}

pub fn botao_imprimir() -> Botao {
    Botao { rotulo: "Imprimir".into(), destino: Destino::Imprimir, estilo: Estilo::Normal, tecla: Some('p') }
}

/// Botões que alternam entre visões da mesma tela; a atual fica destacada.
pub fn abas(atual: &str, itens: &[(&str, &str)]) -> Bloco {
    let b = itens.iter().map(|(r, u)| if *u == atual { botao(*r, *u).principal() } else { botao(*r, *u) }).collect();
    Bloco::SoNaTela(vec![Bloco::Botoes(b)])
}

/// Frase sozinha dentro de um quadro.
pub fn vazio(s: &str) -> Bloco {
    Bloco::Quadro(vec![nota(s)])
}
