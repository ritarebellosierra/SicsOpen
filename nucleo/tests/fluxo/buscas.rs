//! Achar o que foi gravado, do jeito que a pessoa digita.

use crate::comum::Sistema;
use sicsopen_nucleo::pedido::codificar;

fn acha(s: &mut Sistema, tela: &str, q: &str) -> bool {
    s.ver(&format!("{tela}?q={}", codificar(q))).contains("Conceição")
}

#[test]
fn cliente_por_nome_documento_telefone_placa_apolice_e_email() {
    let mut s = Sistema::povoado();
    for q in [
        "jose",
        "JOSÉ CONCEIÇÃO",
        "conceicao jose",
        "529.982.247-25",
        "529982",
        "(21) 99999-0000",
        "abc-1d23",
        "abc1d",
        "9BWZZZ",
        "ze@exemplo",
        "a-100",
    ] {
        assert!(acha(&mut s, "/clientes", q), "clientes: {q}");
    }
    // Os dígitos de qualquer busca também valem para telefone e documento (a placa
    // "ZZZ9999" acharia quem tem 9999 no telefone), daí os números que não existem.
    for q in ["maria joao", "000000000", "zzz7531"] {
        assert!(!acha(&mut s, "/clientes", q), "clientes: {q} não devia achar");
    }
}

#[test]
fn apolice_por_cliente_placa_e_chassi() {
    let mut s = Sistema::povoado();
    for q in ["conceicao", "abc-1d23", "ABC1D23", "9bwzzz000"] {
        assert!(acha(&mut s, "/seguros", q), "apólices: {q}");
    }
    assert!(!acha(&mut s, "/seguros", "inexistente"));
}

#[test]
fn filtros_de_apolice_por_situacao_ramo_seguradora_e_periodo() {
    let mut s = Sistema::povoado();
    s.sql("UPDATE seguros SET cancelado=0");
    let termino: String = s.um("SELECT termino FROM seguros WHERE id=1");
    let data = sicsopen_nucleo::texto::fmt_data(&termino);
    for (filtro, esperado) in [
        ("situacao=vigentes".to_string(), true),
        ("situacao=encerradas".into(), false),
        ("situacao=canceladas".into(), false),
        ("ramo=1&cia=1".into(), true),
        ("ramo=2".into(), false),
        (format!("de={data}&ate={data}"), true),
        (format!("de={}", codificar("01/01/2999")), false),
        ("de=31/02/2026".into(), true),
    ] {
        assert_eq!(s.abrir(&format!("/seguros?{filtro}")).ids("/seguros/").contains(&1), esperado, "{filtro}");
    }
    assert!(s.ver("/seguros?de=31/02/2026").contains("Data inválida"), "avisa em vez de filtrar errado");
}

#[test]
fn comissao_por_segurado_e_periodo() {
    let mut s = Sistema::povoado();
    assert!(s.ver("/comissoes?q=conceição").contains("JOSE DA CONCEICAO"));
    assert!(!s.ver("/comissoes?q=maria").contains("JOSE DA CONCEICAO"));
    assert!(s.ver("/comissoes?de=15/02/2025&ate=15/02/2025").contains("R$ 77,50"));
    assert!(s.ver("/comissoes?de=16/02/2025").contains("Total de comissões: R$ 0,00"));
}

#[test]
fn apolice_por_nome_com_acento() {
    let mut s = Sistema::povoado();
    assert!(acha(&mut s, "/seguros", "conceição"));
}

#[test]
fn numero_com_pontuacao_e_encontrado() {
    let mut s = Sistema::povoado();
    s.sql("UPDATE seguros SET apolice='31.000123/7'; UPDATE comissoes SET documento='31.000123/7'");
    let achou: Vec<bool> = ["/seguros", "/clientes", "/comissoes"]
        .iter()
        .map(|tela| {
            let t = s.ver(&format!("{tela}?q={}", codificar("31.000123/7")));
            t.contains("Conceição") || t.contains("JOSE DA CONCEICAO")
        })
        .collect();
    assert_eq!(achou, [true, true, true], "apólices, clientes, comissões");
}
