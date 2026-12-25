//! O que sai do programa: planilhas, relatórios e etiquetas.

use crate::comum::Sistema;
use sicsopen_nucleo::texto::{fmt_reais, fmt_valor, ler_valor};
use sicsopen_nucleo::vista::Destino;

fn relatorios(s: &mut Sistema) -> Vec<String> {
    let v: Vec<String> = s
        .abrir("/relatorios")
        .tela
        .destinos()
        .into_iter()
        .filter_map(|d| match d {
            Destino::Abrir(u) => u.strip_prefix("/relatorios/").filter(|x| *x != "etiquetas").map(str::to_string),
            _ => None,
        })
        .collect();
    assert!(v.len() >= 24, "{v:?}");
    v
}

/// Lê CSV com `;`, aspas duplicadas e quebras de linha dentro de campos.
fn ler_csv(s: &str) -> Vec<Vec<String>> {
    let mut linhas = vec![vec![String::new()]];
    let mut aspas = false;
    let mut c = s.strip_prefix('\u{feff}').expect("BOM").chars().peekable();
    while let Some(x) = c.next() {
        let linha = linhas.last_mut().unwrap();
        let campo = linha.last_mut().unwrap();
        match x {
            '"' if aspas && c.peek() == Some(&'"') => {
                campo.push('"');
                c.next();
            }
            '"' => aspas = !aspas,
            ';' if !aspas => linha.push(String::new()),
            '\r' if !aspas && c.peek() == Some(&'\n') => {}
            '\n' if !aspas => linhas.push(vec![String::new()]),
            x => campo.push(x),
        }
    }
    assert!(!aspas, "aspas sem fechar");
    linhas.pop_if(|l| l.len() == 1 && l[0].is_empty());
    linhas
}

fn planilha(s: &mut Sistema, id: &str, consulta: &str) -> Vec<Vec<String>> {
    let _ = std::fs::remove_dir_all(s.docs());
    let p = s.enviar(&format!("/relatorios/{id}/planilha{consulta}"), &[]);
    assert!(p.texto.contains("Planilha salva"), "{id}: {}", p.texto);
    let arq = std::fs::read_dir(s.docs()).unwrap().next().unwrap().unwrap().path();
    ler_csv(&std::fs::read_to_string(arq).unwrap())
}

#[test]
fn toda_planilha_tem_as_mesmas_colunas_em_todas_as_linhas() {
    let mut s = Sistema::povoado();
    s.sql("UPDATE clientes SET nome='A;B \"C\"'||char(10)||'D', email='x;y' WHERE id=1; UPDATE seguros SET cancelado=0");
    for id in relatorios(&mut s) {
        let v = planilha(&mut s, &id, "?de=01/01/1900&ate=31/12/9999");
        assert!(v.iter().all(|l| l.len() == v[0].len()), "{id}: {v:?}");
        s.ver(&format!("/relatorios/{id}"));
    }
    let v = planilha(&mut s, "clientes", "");
    assert!(v.iter().any(|l| l[0] == "A;B \"C\"\nD" && l[3] == "x;y" && l[1] == "529.982.247-25"), "{v:?}");
}

#[test]
fn formula_em_nome_de_cliente_vira_texto_na_planilha() {
    let mut s = Sistema::logado();
    for nome in ["=1+1", "@SUM(A1)", "+55 cliente", "=HYPERLINK(\"http://x\";\"clique\")"] {
        s.cliente(nome);
    }
    let v = planilha(&mut s, "clientes", "");
    assert_eq!(v.len(), 5);
    assert!(v[1..].iter().all(|l| l[0].starts_with('\'')), "{v:?}");
}

#[test]
fn totais_dos_relatorios_batem_com_o_banco() {
    let mut s = Sistema::logado();
    let mut soma = 0;
    for i in 1..=60 {
        let c = s.cliente(&format!("Cliente {i:02}"));
        let a = s.apolice(c, -10, 30);
        let premio = i * 1_234_567;
        s.sql(&format!("UPDATE seguros SET premio_total_c={premio} WHERE id={a}"));
        soma += premio;
    }
    let v = planilha(&mut s, "renovacoes", "");
    assert_eq!(v.len(), 61, "sem paginação: vem tudo");
    assert_eq!(v[1..].iter().map(|l| ler_valor(&l[6]).unwrap()).sum::<i64>(), soma);
    for id in ["renovacoes", "producao-ano", "producao-seguradora", "producao-ramo"] {
        let t = s.ver(&format!("/relatorios/{id}"));
        assert!(t.contains(&fmt_valor(soma)), "{id}: rodapé {}", fmt_reais(soma));
    }
    assert!(s.ver("/seguros").contains(&format!("Soma dos prêmios: {}", fmt_reais(soma))));
}

#[test]
fn aniversariantes_atravessam_a_virada_do_ano() {
    let mut s = Sistema::logado();
    for (nome, nasc) in [("DEZEMBRO", "1980-12-28"), ("JANEIRO", "1990-01-03"), ("JUNHO", "1970-06-15"), ("BISSEXTO", "1996-02-29")] {
        let c = s.cliente(nome);
        s.sql(&format!("UPDATE clientes SET nascimento='{nasc}' WHERE id={c}"));
    }
    let mut quem = |de: &str, ate: &str| -> Vec<String> {
        planilha(&mut s, "aniversariantes", &format!("?de={de}&ate={ate}"))[1..].iter().map(|l| l[1].clone()).collect()
    };
    assert_eq!(quem("20/12/2025", "10/01/2026"), ["JANEIRO", "DEZEMBRO"]);
    assert_eq!(quem("28/02/2025", "01/03/2025"), ["BISSEXTO"]);
    assert_eq!(quem("01/01/2025", "31/12/2025").len(), 4);
}

#[test]
fn etiqueta_so_com_endereco_completo_e_prefere_o_atual() {
    let mut s = Sistema::logado();
    let a = s.cliente("COM ENDERECO");
    s.sql(&format!(
        "INSERT INTO enderecos(cliente_id,logradouro,cep,atual) VALUES({a},'Rua Velha','11111111',0),({a},'Rua Atual','22222222',1),({a},'Rua Sem Cep','',1)"
    ));
    let b = s.cliente("SEM CEP");
    s.sql(&format!("INSERT INTO enderecos(cliente_id,logradouro) VALUES({b},'Rua X')"));
    let t = s.ver("/relatorios/etiquetas?quem=todos");
    assert!(t.contains("Rua Atual") && t.contains("CEP 22222-222") && t.contains("1 registro"), "{t}");
    assert!(!t.contains("Rua Velha") && !t.contains("SEM CEP"));
}

#[test]
fn relatorio_longo_pagina_na_tela_e_sai_inteiro_na_planilha() {
    let mut s = Sistema::logado();
    for i in 0..450 {
        s.cliente(&format!("Cliente {i:03}"));
    }
    let (p1, p3) = (s.ver("/relatorios/clientes"), s.ver("/relatorios/clientes?p=3"));
    assert!(p1.contains("Cliente 000") && p1.contains("Cliente 199") && !p1.contains("Cliente 200"));
    assert!(p3.contains("Cliente 449") && !p3.contains("Cliente 399") && p3.contains("450 linha(s)"));
    assert!(s.ver("/relatorios/clientes?p=99999").contains("Cliente 449"), "página além do fim mostra a última");
    assert_eq!(planilha(&mut s, "clientes", "?p=2").len(), 451);
}

#[test]
fn impressao_gera_pdf_privado_guarda_so_o_ultimo_e_exige_sessao() {
    let mut s = Sistema::povoado();
    s.sql("UPDATE clientes SET nome='Parênteses ) ( \\ (soltos' WHERE id=1");
    let mut ultimo = std::path::PathBuf::new();
    for url in ["/clientes/1", "/seguros/1", "/relatorios/clientes", "/relatorios/etiquetas?quem=todos"] {
        ultimo = s.a.imprimir(url).unwrap_or_else(|e| panic!("{url}: {e}"));
        let b = std::fs::read(&ultimo).unwrap();
        assert!(b.starts_with(b"%PDF-") && b.trim_ascii_end().ends_with(b"%%EOF"), "{url}");
        let pasta = ultimo.parent().unwrap();
        assert_eq!(std::fs::read_dir(pasta).unwrap().count(), 1, "{url}: PDF anterior ficou no disco");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&ultimo).unwrap().permissions().mode() & 0o077, 0);
            assert_eq!(std::fs::metadata(pasta).unwrap().permissions().mode() & 0o077, 0);
        }
    }
    assert!(s.a.imprimir("/clientes/999").is_err());
    s.a.usuario = None;
    assert!(s.a.imprimir("/clientes/1").is_err(), "sem senha não sai papel");
    assert!(ultimo.exists());
}

#[test]
fn formula_com_sinal_de_menos_tambem_vira_texto() {
    let mut s = Sistema::logado();
    s.cliente("-2+3+cmd|' /C calc'!A0");
    let v = planilha(&mut s, "clientes", "");
    assert!(v[1][0].starts_with('\''), "{}", v[1][0]);
}
