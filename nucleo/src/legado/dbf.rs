//! Leitor mínimo de dBase/FoxPro (`.dbf`), usado pelo programa da Azul Seguros.

use super::Tabela;
use crate::Res;
use rusqlite::types::Value as Valor;
use std::path::Path;

pub fn ler(p: &Path) -> Res<Tabela> {
    let b = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
    decodificar(&b).ok_or_else(|| format!("{}: DBF inválido", p.display()).into())
}

fn decodificar(b: &[u8]) -> Option<Tabela> {
    let n = u32::from_le_bytes(b.get(4..8)?.try_into().ok()?) as usize;
    let cab = u16::from_le_bytes(b.get(8..10)?.try_into().ok()?) as usize;
    let tam = u16::from_le_bytes(b.get(10..12)?.try_into().ok()?) as usize;
    if tam == 0 {
        return None;
    }
    let mut campos: Vec<(String, u8, usize)> = Vec::new();
    let mut p = 32;
    while *b.get(p)? != 0x0D {
        let d = b.get(p..p + 32)?;
        let nome: String = d[..11].iter().take_while(|c| **c != 0).map(|c| *c as char).collect();
        campos.push((nome, d[11], d[16] as usize));
        p += 32;
    }
    let mut linhas = Vec::new();
    for i in 0..n {
        // Contador maior que o arquivo: registro truncado, fica com o que existe.
        let Some(r) = b.get(cab + i * tam..cab + (i + 1) * tam) else { break };
        if r[0] == b'*' {
            continue; // apagado
        }
        let mut o = 1;
        let mut l = Vec::with_capacity(campos.len());
        for (_, tipo, t) in &campos {
            let bruto = r.get(o..o + t)?;
            o += t;
            let s: String = bruto.iter().map(|c| cp850(*c)).collect();
            l.push(valor(*tipo, s.trim_matches(|c: char| c.is_whitespace() || c == '\0')));
        }
        linhas.push(l);
    }
    Some(Tabela::nova(campos.into_iter().map(|c| c.0).collect(), linhas))
}

fn valor(tipo: u8, s: &str) -> Valor {
    if s.is_empty() {
        return Valor::Null;
    }
    match tipo {
        b'D' if s.len() == 8 && s.is_ascii() => Valor::Text(format!("{}-{}-{}", &s[..4], &s[4..6], &s[6..])),
        b'N' | b'F' => {
            s.parse::<i64>().map(Valor::Integer).or_else(|_| s.parse::<f64>().map(Valor::Real)).unwrap_or_else(|_| Valor::Text(s.into()))
        }
        _ => Valor::Text(s.into()),
    }
}

/// Página de código 850 (DOS português), posições 0x80–0xFF.
fn cp850(b: u8) -> char {
    const ALTA: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜø£Ø×ƒáíóúñÑªº¿®¬½¼¡«»░▒▓│┤ÁÂÀ©╣║╗╝¢¥┐└┴┬├─┼ãÃ╚╔╩╦╠═╬¤ðÐÊËÈıÍÎÏ┘┌█▄¦Ì▀ÓßÔÒõÕµþÞÚÛÙýÝ¯´\u{ad}±‗¾¶§÷¸°¨·¹³²■\u{a0}";
    if b < 0x80 {
        b as char
    } else {
        ALTA.chars().nth(b as usize - 0x80).unwrap_or('?')
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Monta um DBF em memória com campos (nome, tipo, tamanho).
    pub fn montar(campos: &[(&str, u8, u8)], regs: &[(&[u8], bool)]) -> Vec<u8> {
        let tam = 1 + campos.iter().map(|c| c.2 as usize).sum::<usize>();
        let cab = 32 + campos.len() * 32 + 1;
        let mut b = vec![3, 0, 0, 0];
        b.extend((regs.len() as u32).to_le_bytes());
        b.extend((cab as u16).to_le_bytes());
        b.extend((tam as u16).to_le_bytes());
        b.resize(32, 0);
        for (n, t, l) in campos {
            let mut d = [0u8; 32];
            d[..n.len()].copy_from_slice(n.as_bytes());
            d[11] = *t;
            d[16] = *l;
            b.extend(d);
        }
        b.push(0x0D);
        for (r, apagado) in regs {
            b.push(if *apagado { b'*' } else { b' ' });
            b.extend(*r);
        }
        b
    }

    #[test]
    fn le_registros() {
        let b = montar(
            &[("NOME", b'C', 6), ("DT", b'D', 8), ("N", b'N', 5)],
            &[(b"JO\x8EO  20120503  1.5", false), (b"XXXXXX20120503    1", true), (b"ANA           \0\0\0\0 ", false)],
        );
        let t = decodificar(&b).unwrap();
        assert_eq!(t.linhas.len(), 2);
        let l: Vec<_> = t.iter().collect();
        assert_eq!(l[0].s("nome"), "JOÄO");
        assert_eq!(l[0].data("dt"), "2012-05-03");
        assert_eq!(l[0].f("n"), 1.5);
        assert_eq!(l[1].s("dt"), "");
        assert_eq!(cp850(0xC6), 'ã');
        assert_eq!(cp850(0xFF), '\u{a0}');
        assert!(decodificar(&b[..20]).is_none());
    }
}
