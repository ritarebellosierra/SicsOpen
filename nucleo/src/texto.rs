//! Normalização, validação e formatação de textos, documentos, dinheiro e datas.

/// Remove acentos, passa para minúsculas e colapsa tudo que não é letra/dígito
/// em um único espaço. É a forma usada nas colunas `*_busca`.
pub fn normalizar(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut espaco = false;
    for c in s.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c => c,
        };
        if c.is_alphanumeric() {
            if espaco && !out.is_empty() {
                out.push(' ');
            }
            espaco = false;
            out.push(c);
        } else {
            espaco = true;
        }
    }
    out
}

/// Só letras e números, em maiúsculas: para comparar códigos digitados com ou
/// sem pontuação (apólice, placa, chassi).
pub fn codigo(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_uppercase).collect()
}

pub fn digitos(s: &str) -> String {
    s.chars().filter(char::is_ascii_digit).collect()
}

/// Semelhança entre dois textos já normalizados (coeficiente de Dice sobre
/// bigramas), de 0.0 a 1.0.
pub fn semelhanca(a: &str, b: &str) -> f64 {
    if a == b {
        return 1.0;
    }
    let bigramas = |s: &str| -> Vec<(char, char)> {
        let c: Vec<char> = s.chars().collect();
        let mut v: Vec<_> = c.windows(2).map(|w| (w[0], w[1])).collect();
        v.sort_unstable();
        v
    };
    let (x, y) = (bigramas(a), bigramas(b));
    if x.is_empty() || y.is_empty() {
        return 0.0;
    }
    let (mut i, mut j, mut iguais) = (0, 0, 0);
    while i < x.len() && j < y.len() {
        match x[i].cmp(&y[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                iguais += 1;
                i += 1;
                j += 1;
            }
        }
    }
    2.0 * iguais as f64 / (x.len() + y.len()) as f64
}

fn digito_verificador(d: &[u32], pesos: impl Iterator<Item = u32>) -> u32 {
    let r = d.iter().zip(pesos).map(|(a, b)| a * b).sum::<u32>() % 11;
    if r < 2 {
        0
    } else {
        11 - r
    }
}

pub fn cpf_valido(s: &str) -> bool {
    let d: Vec<u32> = s.chars().filter_map(|c| c.to_digit(10)).collect();
    d.len() == 11
        && d.iter().any(|x| *x != d[0])
        && digito_verificador(&d[..9], (2..=10).rev()) == d[9]
        && digito_verificador(&d[..10], (2..=11).rev()) == d[10]
}

pub fn cnpj_valido(s: &str) -> bool {
    const P: [u32; 13] = [6, 5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2];
    let d: Vec<u32> = s.chars().filter_map(|c| c.to_digit(10)).collect();
    d.len() == 14
        && d.iter().any(|x| *x != d[0])
        && digito_verificador(&d[..12], P[1..].iter().copied()) == d[12]
        && digito_verificador(&d[..13], P.iter().copied()) == d[13]
}

/// O legado guarda CPF/CNPJ como número, sem zeros à esquerda. Reconstitui o
/// documento usando o tipo de pessoa e os dígitos verificadores.
pub fn documento_legado(s: &str, pessoa: &str) -> String {
    let d = digitos(s);
    let d = d.trim_start_matches('0');
    if d.is_empty() {
        return String::new();
    }
    let (cpf, cnpj) = (format!("{d:0>11}"), format!("{d:0>14}"));
    let juridica = match (cpf_valido(&cpf), cnpj_valido(&cnpj)) {
        (true, false) => false,
        (false, true) => true,
        _ => pessoa == "J" || d.len() > 11,
    };
    if juridica {
        cnpj
    } else {
        cpf
    }
}

pub fn fmt_doc(d: &str) -> String {
    if !d.is_ascii() {
        return d.to_string();
    }
    match d.len() {
        11 => format!("{}.{}.{}-{}", &d[..3], &d[3..6], &d[6..9], &d[9..]),
        14 => format!("{}.{}.{}/{}-{}", &d[..2], &d[2..5], &d[5..8], &d[8..12], &d[12..]),
        _ => d.to_string(),
    }
}

pub fn fmt_cep(d: &str) -> String {
    if d.len() == 8 && d.is_ascii() {
        format!("{}-{}", &d[..5], &d[5..])
    } else {
        d.to_string()
    }
}

pub fn fmt_telefone(ddd: &str, num: &str) -> String {
    // Número guardado junto com o DDD.
    if ddd.is_empty() && num.bytes().all(|b| b.is_ascii_digit()) && matches!(num.len(), 10 | 11) && !num.starts_with('0') {
        return fmt_telefone(&num[..2], &num[2..]);
    }
    let n = if num.is_ascii() && num.bytes().all(|b| b.is_ascii_digit()) && (8..=9).contains(&num.len()) {
        let p = num.len() - 4;
        format!("{}-{}", &num[..p], &num[p..])
    } else {
        num.to_string()
    };
    if ddd.is_empty() {
        n
    } else {
        format!("({ddd}) {n}")
    }
}

fn milhares(n: u64) -> String {
    let s = n.to_string();
    let mut o = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            o.push('.');
        }
        o.push(c);
    }
    o
}

pub fn fmt_int(n: i64) -> String {
    format!("{}{}", if n < 0 { "-" } else { "" }, milhares(n.unsigned_abs()))
}

/// Centavos → `1.234,56`.
pub fn fmt_valor(c: i64) -> String {
    let a = c.unsigned_abs();
    format!("{}{},{:02}", if c < 0 { "-" } else { "" }, milhares(a / 100), a % 100)
}

pub fn fmt_reais(c: i64) -> String {
    format!("R$ {}", fmt_valor(c))
}

/// Aceita `1.234,56`, `1234.56`, `R$ 10` … e devolve centavos.
pub fn ler_valor(s: &str) -> Option<i64> {
    let s = s.trim().trim_start_matches("R$").trim();
    let (neg, s) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s),
    };
    let s: String = if s.contains(',') {
        s.replace('.', "").replace(',', ".")
    } else if s.matches('.').count() > 1 || s.rsplit_once('.').is_some_and(|(a, b)| b.len() == 3 && a != "0" && !a.is_empty()) {
        s.replace('.', "")
    } else {
        s.to_string()
    };
    let (int, dec) = s.split_once('.').unwrap_or((&s, ""));
    if (int.is_empty() && dec.is_empty()) || !int.bytes().chain(dec.bytes()).all(|b| b.is_ascii_digit()) {
        return None;
    }
    let int: i64 = if int.is_empty() { 0 } else { int.parse().ok()? };
    let mut cents: i64 = format!("{:0<2}", dec).get(..2)?.parse().ok()?;
    if dec.as_bytes().get(2).is_some_and(|b| *b >= b'5') {
        cents += 1;
    }
    let v = int.checked_mul(100)?.checked_add(cents)?;
    Some(if neg { -v } else { v })
}

pub fn ler_decimal(s: &str) -> Option<f64> {
    let s = s.trim().trim_end_matches('%').trim();
    let v: f64 = if s.contains(',') { s.replace('.', "").replace(',', ".") } else { s.to_string() }.parse().ok()?;
    v.is_finite().then_some(v)
}

/// Todas as casas, para o formulário não arredondar o que já estava gravado.
pub fn fmt_decimal_exato(v: f64) -> String {
    v.to_string().replace('.', ",")
}

/// Troca números de cartão no meio de um texto por `****1234`. Exige bandeira
/// conhecida, tamanho certo e dígito verificador, para não atingir outros códigos.
pub fn sem_cartoes(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let (mut o, mut i) = (String::with_capacity(s.len()), 0);
    while i < c.len() {
        if c[i].is_ascii_digit() && (i == 0 || !c[i - 1].is_ascii_digit()) {
            let (mut d, mut j, mut fim) = (String::new(), i, i);
            while j < c.len()
                && (c[j].is_ascii_digit() || (matches!(c[j], ' ' | '-' | '.') && c.get(j + 1).is_some_and(char::is_ascii_digit)))
            {
                if c[j].is_ascii_digit() {
                    d.push(c[j]);
                    let borda = !c.get(j + 1).is_some_and(char::is_ascii_digit);
                    if borda && cartao_valido(&d) {
                        fim = j + 1;
                        break;
                    }
                }
                j += 1;
            }
            if fim > i {
                o.push_str("****");
                o.push_str(&d[d.len() - 4..]);
                i = fim;
                continue;
            }
        }
        o.push(c[i]);
        i += 1;
    }
    o
}

fn cartao_valido(d: &str) -> bool {
    let p2: u32 = d.get(..2).and_then(|x| x.parse().ok()).unwrap_or(0);
    let p4: u32 = d.get(..4).and_then(|x| x.parse().ok()).unwrap_or(0);
    let bandeira = match d.len() {
        16 => {
            (40..=49).contains(&p2) || (51..=55).contains(&p2) || (2221..=2720).contains(&p4) || matches!(p2, 50 | 60 | 62 | 63 | 64 | 65)
        }
        15 => matches!(p2, 34 | 37),
        14 => matches!(p2, 30 | 36 | 38),
        _ => false,
    };
    let soma: u32 = d
        .bytes()
        .rev()
        .enumerate()
        .map(|(i, b)| {
            let n = u32::from(b - b'0');
            match (i % 2, n * 2) {
                (0, _) => n,
                (_, x) if x > 9 => x - 9,
                (_, x) => x,
            }
        })
        .sum();
    bandeira && soma.is_multiple_of(10)
}

pub fn fmt_decimal(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').replace('.', ",")
}

// ---------------------------------------------------------------- datas

/// Dias desde 1970-01-01 → (ano, mês, dia). Algoritmo de Howard Hinnant.
pub fn civil(dias: i64) -> (i64, u32, u32) {
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// (ano, mês, dia) → dias desde 1970-01-01.
pub fn dias(a: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { a - 1 } else { a };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (i64::from(m) + 9) % 12;
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// Data serial do Access (dias desde 1899-12-30) → ISO. Sem hora quando meia-noite.
pub fn data_serial(v: f64) -> Option<String> {
    if !v.is_finite() || v.abs() > 3_000_000.0 {
        return None;
    }
    // No Access a parte fracionária é sempre a hora, mesmo em seriais negativos.
    let dia = v.trunc() as i64;
    let mut seg = (v.fract().abs() * 86_400.0).round() as i64;
    let mut dia = dia;
    if seg >= 86_400 {
        seg -= 86_400;
        dia += 1;
    }
    let (a, m, d) = civil(dia - 25_569);
    Some(if seg == 0 {
        format!("{a:04}-{m:02}-{d:02}")
    } else {
        format!("{a:04}-{m:02}-{d:02} {:02}:{:02}:{:02}", seg / 3600, seg / 60 % 60, seg % 60)
    })
}

fn partes_iso(s: &str) -> Option<(i64, u32, u32)> {
    let s = s.get(..10)?;
    let mut p = s.split('-');
    let t = (p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?.parse().ok()?);
    data_existe(t.0, t.1, t.2).then_some(t)
}

fn data_existe(a: i64, m: u32, d: u32) -> bool {
    (1..=9999).contains(&a) && (1..=12).contains(&m) && (1..=31).contains(&d) && civil(dias(a, m, d)) == (a, m, d)
}

/// `2026-12-25…` → `25/12/2026`.
pub fn fmt_data(iso: &str) -> String {
    match partes_iso(iso) {
        Some((a, m, d)) => format!("{d:02}/{m:02}/{a:04}"),
        None => iso.to_string(),
    }
}

/// Aceita `dd/mm/aaaa`, `dd/mm/aa`, `ddmmaaaa` e ISO; devolve ISO.
pub fn ler_data(s: &str) -> Option<String> {
    let s = s.trim();
    if let Some((a, m, d)) = partes_iso(s).filter(|_| s.len() == 10) {
        return Some(format!("{a:04}-{m:02}-{d:02}"));
    }
    let limpo: String = if s.len() == 8 && s.bytes().all(|b| b.is_ascii_digit()) {
        format!("{}/{}/{}", &s[..2], &s[2..4], &s[4..])
    } else {
        s.replace(['-', '.'], "/")
    };
    let mut p = limpo.split('/');
    let d: u32 = p.next()?.trim().parse().ok()?;
    let m: u32 = p.next()?.trim().parse().ok()?;
    let ano = p.next()?.trim();
    if p.next().is_some() {
        return None;
    }
    let mut a: i64 = ano.parse().ok()?;
    if ano.len() == 2 {
        a += if a < 50 { 2000 } else { 1900 };
    } else if ano.len() != 4 {
        return None;
    }
    data_existe(a, m, d).then(|| format!("{a:04}-{m:02}-{d:02}"))
}

/// Soma meses mantendo o dia (limitado ao fim do mês).
pub fn somar_meses(iso: &str, n: i64) -> Option<String> {
    let (a, m, d) = partes_iso(iso)?;
    let t = a * 12 + i64::from(m) - 1 + n;
    let (a, m) = (t.div_euclid(12), t.rem_euclid(12) as u32 + 1);
    let d = (28..=d).rev().find(|x| data_existe(a, m, *x)).unwrap_or(d);
    Some(format!("{a:04}-{m:02}-{d:02}"))
}

pub fn somar_dias(iso: &str, n: i64) -> Option<String> {
    let (a, m, d) = partes_iso(iso)?;
    let (a, m, d) = civil(dias(a, m, d) + n);
    Some(format!("{a:04}-{m:02}-{d:02}"))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn normaliza() {
        assert_eq!(normalizar("  JOSÉ  da Conceição-Ñ "), "jose da conceicao n");
        assert_eq!(normalizar("---"), "");
    }

    #[test]
    fn documentos() {
        assert!(cpf_valido("529.982.247-25"));
        assert!(!cpf_valido("529.982.247-24"));
        assert!(!cpf_valido("11111111111"));
        assert!(cnpj_valido("11.222.333/0001-81"));
        assert!(!cnpj_valido("11.222.333/0001-80"));
        assert_eq!(documento_legado("52998224725", "F"), "52998224725");
        assert_eq!(documento_legado("191", "F"), "00000000191"); // zeros perdidos
        assert_eq!(documento_legado("11222333000181", "F"), "11222333000181");
        assert_eq!(documento_legado("0", "F"), "");
        assert_eq!(fmt_doc("52998224725"), "529.982.247-25");
        assert_eq!(fmt_doc("11222333000181"), "11.222.333/0001-81");
    }

    #[test]
    fn cartoes_no_texto() {
        assert_eq!(sem_cartoes("Visa 4111 1111 1111 1111 val 12/25"), "Visa ****1111 val 12/25");
        assert_eq!(sem_cartoes("a5555-5555-5555-4444;"), "a****4444;");
        assert_eq!(sem_cartoes("pago em 10/01 4111111111111111."), "pago em 10/01 ****1111.");
        for t in ["4111111111111112", "tel 2222-3333 4444-5555", "apólice 1110531127225000", "é 12", ""] {
            assert_eq!(sem_cartoes(t), t);
        }
    }

    #[test]
    fn dinheiro() {
        for (t, v) in [
            ("1.234,56", 123456),
            ("1234.56", 123456),
            ("R$ 10", 1000),
            ("0,5", 50),
            ("1.500", 150000),
            ("-3,10", -310),
            ("1.234.567,89", 123456789),
            ("0.125", 13),
            (",99", 99),
        ] {
            assert_eq!(ler_valor(t), Some(v), "{t}");
        }
        for t in ["", "abc", "1,2,3", "-", "é"] {
            assert_eq!(ler_valor(t), None, "{t}");
        }
        assert_eq!(fmt_valor(123456789), "1.234.567,89");
        assert_eq!(fmt_valor(-5), "-0,05");
    }

    #[test]
    fn datas() {
        assert_eq!(civil(0), (1970, 1, 1));
        for d in (-800_000..800_000).step_by(97) {
            let (a, m, dd) = civil(d);
            assert_eq!(dias(a, m, dd), d);
        }
        assert_eq!(data_serial(0.0).unwrap(), "1899-12-30");
        assert_eq!(data_serial(36526.5).unwrap(), "2000-01-01 12:00:00");
        assert_eq!(ler_data("25/12/2026").unwrap(), "2026-12-25");
        assert_eq!(ler_data("25122026").unwrap(), "2026-12-25");
        assert_eq!(ler_data("1/2/99").unwrap(), "1999-02-01");
        assert_eq!(ler_data("31/02/2020"), None);
        assert_eq!(ler_data("ação"), None);
        assert_eq!(somar_meses("2024-01-31", 1).unwrap(), "2024-02-29");
        assert_eq!(somar_meses("2024-02-29", 12).unwrap(), "2025-02-28");
        assert_eq!(somar_meses("2024-01-15", -1).unwrap(), "2023-12-15");
        assert_eq!(somar_dias("2024-12-31", 1).unwrap(), "2025-01-01");
        assert_eq!(fmt_data("2024-12-31 10:00:00"), "31/12/2024");
    }

    #[test]
    fn nomes_parecidos() {
        assert!(semelhanca("maria da silva", "maria silva") > 0.7);
        assert!(semelhanca("maria da silva", "pedro gomes") < 0.3);
    }
}
