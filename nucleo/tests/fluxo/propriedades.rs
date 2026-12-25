//! Conversões de texto, dinheiro, datas e documentos sobre milhares de casos.

use crate::comum::Sorte;
use sicsopen_nucleo::pedido::{codificar, Campos};
use sicsopen_nucleo::texto::*;

fn palavra(s: &mut Sorte) -> String {
    const L: [char; 30] = [
        'a', 'Z', 'ç', 'Ã', 'é', 'ñ', 'İ', 'ß', '0', '9', ' ', ' ', '-', '.', ',', '/', '&', '=', '%', '+', '#', '?', '"', '\'', '<', '\n',
        '\r', '\t', '🎉', '中',
    ];
    (0..s.n(14)).map(|_| *s.um(&L)).collect()
}

#[test]
fn dinheiro_mostrado_e_lido_de_volta_igual() {
    let mut s = Sorte(1);
    for i in 0..6_000u64 {
        let c = match i % 3 {
            0 => s.n(2_000) as i64 - 1_000,
            1 => s.n(10_000_000_000) as i64,
            _ => -(s.n(1_000_000_000_000_000) as i64),
        };
        assert_eq!(ler_valor(&fmt_valor(c)), Some(c), "{c}");
        assert_eq!(ler_valor(&fmt_reais(c)), Some(c), "{c}");
    }
    assert_eq!(ler_valor("999999999999999999999"), None, "grande demais é recusado, não truncado");
}

#[test]
fn datas_de_1900_a_2100_vao_e_voltam() {
    let (ini, fim) = (dias(1900, 1, 1), dias(2100, 12, 31));
    let mut anterior = String::new();
    // Todo começo e fim de mês (onde o erro mora) e uma amostra do meio.
    let borda = |d: i64| civil(d).2 == 1 || civil(d + 1).2 == 1;
    for d in (ini..=fim).filter(|d| d % 11 == 0 || borda(*d)) {
        let (a, m, dd) = civil(d);
        let iso = format!("{a:04}-{m:02}-{dd:02}");
        assert_eq!(ler_data(&fmt_data(&iso)).as_deref(), Some(iso.as_str()));
        assert!(iso > anterior, "ISO ordena como data");
        anterior = iso;
    }
}

#[test]
fn somar_meses_cai_no_mes_certo() {
    let mut s = Sorte(2);
    for _ in 0..3_000 {
        let (a, m, d) = civil(dias(2000, 1, 1) + s.n(20_000) as i64);
        let n = s.n(241) as i64 - 120;
        let r = somar_meses(&format!("{a:04}-{m:02}-{d:02}"), n).unwrap();
        let (ra, rm, rd): (i64, i64, u32) = (r[..4].parse().unwrap(), r[5..7].parse().unwrap(), r[8..].parse().unwrap());
        assert_eq!(ra * 12 + rm, a * 12 + i64::from(m) + n, "{a}-{m}-{d} + {n}");
        assert!(rd == d || (rd < d && rd >= 28 && ler_data(&format!("{}/{rm}/{ra}", rd + 1)).is_none()), "{a}-{m}-{d} + {n} = {r}");
    }
}

#[test]
fn normalizar_e_formularios_aguentam_qualquer_texto() {
    let mut s = Sorte(3);
    for _ in 0..5_000 {
        let (a, b) = (palavra(&mut s), palavra(&mut s));
        let n = normalizar(&a);
        assert_eq!(normalizar(&n), n, "{a:?}");
        assert!(!n.starts_with(' ') && !n.ends_with(' ') && !n.contains("  "), "{n:?}");
        let (x, y) = (semelhanca(&a, &b), semelhanca(&b, &a));
        assert!((x - y).abs() < 1e-12 && (0.0..=1.0).contains(&x), "{a:?} {b:?} {x} {y}");
        assert_eq!(semelhanca(&a, &a), 1.0);
        let c = Campos::ler(&format!("x={}&y={}", codificar(&a), codificar(&b)));
        assert_eq!(c.get("x"), a.replace("\r\n", "\n").trim(), "{a:?}");
        assert_eq!(c.get("y"), b.replace("\r\n", "\n").trim(), "{b:?}");
    }
    // Lixo na entrada não derruba nada.
    for _ in 0..5_000 {
        let t = palavra(&mut s);
        let _ = (
            ler_data(&t),
            ler_valor(&t),
            ler_decimal(&t),
            fmt_data(&t),
            fmt_doc(&t),
            fmt_cep(&t),
            fmt_telefone(&t, &t),
            Campos::ler(&t),
            somar_meses(&t, 1),
            documento_legado(&t, &t),
        );
    }
}

/// O SICS guardava CPF/CNPJ como número, sem os zeros da frente.
#[test]
fn documento_sem_zeros_a_esquerda_e_reconstituido() {
    fn verificador(d: &[u64], pesos: &[u64]) -> u64 {
        let r = d.iter().zip(pesos).map(|(a, b)| a * b).sum::<u64>() % 11;
        if r < 2 {
            0
        } else {
            11 - r
        }
    }
    let mut s = Sorte(4);
    let junta = |d: &[u64]| d.iter().map(u64::to_string).collect::<String>();
    for i in 0..4_000 {
        // Muitos zeros na frente, que é o caso difícil.
        let zeros = (i % 6) as usize;
        let mut d: Vec<u64> = (0..9).map(|k| if k < zeros { 0 } else { s.n(10) }).collect();
        d.push(verificador(&d, &[10, 9, 8, 7, 6, 5, 4, 3, 2]));
        d.push(verificador(&d, &[11, 10, 9, 8, 7, 6, 5, 4, 3, 2]));
        let cpf = junta(&d);
        if cpf_valido(&cpf) {
            assert_eq!(documento_legado(cpf.trim_start_matches('0'), "F"), cpf);
        }
        let mut d: Vec<u64> = (0..12).map(|k| if k < zeros { 0 } else { s.n(10) }).collect();
        d.push(verificador(&d, &[5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2]));
        d.push(verificador(&d, &[6, 5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2]));
        let cnpj = junta(&d);
        if cnpj_valido(&cnpj) {
            assert_eq!(documento_legado(cnpj.trim_start_matches('0'), "J"), cnpj);
        }
    }
}
