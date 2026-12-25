//! Impressão: a tela vira um PDF A4, que o leitor do sistema mostra e imprime.
//! Usa só as fontes Helvetica que todo leitor de PDF já tem.

use crate::vista::{distribuir, quebrar, Bloco, Tabela, Tela, Trecho};

// Larguras da Helvetica em milésimos, para os códigos 32 a 255.
#[rustfmt::skip]
const NORMAL: [u16; 224] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556,
    1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556,
    333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556,
    556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584, 0,
    556, 0, 222, 556, 333, 1000, 556, 556, 333, 1000, 667, 333, 1000, 0, 611, 0,
    0, 222, 222, 333, 333, 350, 556, 1000, 333, 1000, 500, 333, 944, 0, 500, 667,
    278, 333, 556, 556, 556, 556, 260, 556, 333, 737, 370, 556, 584, 333, 737, 333,
    400, 584, 333, 333, 333, 556, 537, 278, 333, 333, 365, 556, 834, 834, 834, 611,
    667, 667, 667, 667, 667, 667, 1000, 722, 667, 667, 667, 667, 278, 278, 278, 278,
    722, 722, 778, 778, 778, 778, 778, 584, 778, 722, 722, 722, 722, 667, 667, 611,
    556, 556, 556, 556, 556, 556, 889, 500, 556, 556, 556, 556, 278, 278, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 584, 611, 556, 556, 556, 556, 500, 556, 500,
];
#[rustfmt::skip]
const NEGRITO: [u16; 224] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611,
    975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584, 556,
    333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611,
    611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584, 0,
    556, 0, 278, 556, 500, 1000, 556, 556, 333, 1000, 667, 333, 1000, 0, 611, 0,
    0, 278, 278, 500, 500, 350, 556, 1000, 333, 1000, 556, 333, 944, 0, 500, 667,
    278, 333, 556, 556, 556, 556, 280, 556, 333, 737, 370, 556, 584, 333, 737, 333,
    400, 584, 333, 333, 333, 611, 556, 278, 333, 333, 365, 556, 834, 834, 834, 611,
    722, 722, 722, 722, 722, 722, 1000, 722, 667, 667, 667, 667, 278, 278, 278, 278,
    722, 722, 778, 778, 778, 778, 778, 584, 778, 722, 722, 722, 722, 667, 667, 611,
    556, 556, 556, 556, 556, 556, 889, 556, 556, 556, 556, 556, 278, 278, 278, 278,
    611, 611, 611, 611, 611, 611, 611, 584, 611, 611, 611, 611, 611, 556, 611, 556,
];

/// Unicode → WinAnsi, a codificação das fontes.
fn winansi(s: &str) -> Vec<u8> {
    let mut o = Vec::with_capacity(s.len());
    for c in s.chars() {
        match c {
            ' '..='~' | '\u{a0}'..='\u{ff}' => o.push(c as u8),
            '€' => o.push(0x80),
            '…' => o.push(0x85),
            '‘' => o.push(0x91),
            '’' => o.push(0x92),
            '“' => o.push(0x93),
            '”' => o.push(0x94),
            '•' => o.push(0x95),
            '–' => o.push(0x96),
            '—' => o.push(0x97),
            '‹' => o.push(0x8b),
            '›' => o.push(0x9b),
            '−' => o.push(b'-'),
            '→' => o.extend_from_slice(b"->"),
            '\t' | '\n' | '\r' => o.push(b' '),
            _ => o.push(b'?'),
        }
    }
    o
}

fn largura(s: &str, corpo: f64, negrito: bool) -> f64 {
    let t = if negrito { &NEGRITO } else { &NORMAL };
    winansi(s).iter().map(|&b| f64::from(t[usize::from(b.max(32)) - 32])).sum::<f64>() * corpo / 1000.0
}

const MARGEM: f64 = 34.0;
const RODAPE: f64 = 20.0;
const A4: (f64, f64) = (595.0, 842.0);

/// Texto de uma célula, já quebrado e posicionado.
#[derive(Default)]
struct Impressa {
    frases: Vec<Frase>,
    linhas: usize,
}

struct Frase {
    linha: usize,
    x: f64,
    texto: String,
    forte: bool,
    fraco: bool,
}

struct Doc {
    larg: f64,
    alt: f64,
    paginas: Vec<Vec<u8>>,
    /// Posição vertical, contada do alto da página.
    y: f64,
}

impl Doc {
    fn util(&self) -> f64 {
        self.larg - 2.0 * MARGEM
    }
    fn fim(&self) -> f64 {
        self.alt - MARGEM - RODAPE
    }
    fn nova(&mut self) {
        self.paginas.push(Vec::new());
        self.y = MARGEM;
    }
    /// Muda de página se não couberem `h` pontos.
    fn garantir(&mut self, h: f64) -> bool {
        if self.y + h > self.fim() && self.y > MARGEM {
            self.nova();
            return true;
        }
        false
    }
    fn saida(&mut self) -> &mut Vec<u8> {
        self.paginas.last_mut().expect("há sempre uma página")
    }
    /// `y` é a linha de base.
    fn escrever(&mut self, x: f64, y: f64, corpo: f64, negrito: bool, cinza: f64, s: &str) {
        let y = self.alt - y;
        let fonte = if negrito { 2 } else { 1 };
        let mut o = format!("BT /F{fonte} {corpo} Tf {cinza} g {x:.1} {y:.1} Td (").into_bytes();
        for b in winansi(s) {
            if matches!(b, b'(' | b')' | b'\\') {
                o.push(b'\\');
            }
            o.push(b);
        }
        o.extend_from_slice(b") Tj ET\n");
        self.saida().extend(o);
    }
    fn fundo(&mut self, x: f64, y: f64, w: f64, h: f64, cinza: f64) {
        let y = self.alt - y - h;
        let o = format!("{cinza} g {x:.1} {y:.1} {w:.1} {h:.1} re f\n");
        self.saida().extend(o.into_bytes());
    }
    fn risco(&mut self, x1: f64, x2: f64, y: f64) {
        let y = self.alt - y;
        let o = format!("0.75 G 0.5 w {x1:.1} {y:.1} m {x2:.1} {y:.1} l S\n");
        self.saida().extend(o.into_bytes());
    }

    /// Parágrafo quebrado na largura pedida, a partir de `self.y`.
    fn paragrafo(&mut self, trechos: &[Trecho], corpo: f64) {
        let medir = |s: &str, t: &Trecho| largura(s, corpo, t.forte);
        for linha in quebrar(trechos, self.util(), &medir) {
            self.garantir(corpo * 1.35);
            self.y += corpo * 1.35;
            for p in linha {
                let t = &trechos[p.trecho];
                self.escrever(MARGEM + p.x, self.y - corpo * 0.3, corpo, t.forte, if t.fraco { 0.4 } else { 0.0 }, &p.texto);
            }
        }
    }

    fn cabecalho(&mut self, texto: &str, corpo: f64, antes: f64, junto: f64) {
        self.garantir(antes + corpo * 1.3 + junto);
        if self.y > MARGEM {
            self.y += antes;
        }
        self.paragrafo(&[Trecho { forte: true, ..crate::vista::t(texto) }], corpo);
        self.y += 3.0;
    }

    fn dados(&mut self, d: &[(String, String)]) {
        let col = self.util() / 3.0;
        for grupo in d.chunks(3) {
            let valores: Vec<Vec<String>> = grupo
                .iter()
                .map(|(_, v)| {
                    let tr = [crate::vista::t(v.as_str())];
                    quebrar(&tr, col - 8.0, &|s, _| largura(s, 10.0, false))
                        .into_iter()
                        .map(|l| l.into_iter().map(|p| p.texto).collect::<Vec<_>>().join(" "))
                        .collect()
                })
                .collect();
            let h = 11.0 + 13.0 * valores.iter().map(Vec::len).max().unwrap_or(1) as f64 + 4.0;
            self.garantir(h);
            for (i, ((rotulo, _), v)) in grupo.iter().zip(&valores).enumerate() {
                let x = MARGEM + col * i as f64;
                self.escrever(x, self.y + 8.0, 8.0, false, 0.4, rotulo);
                for (n, linha) in v.iter().enumerate() {
                    self.escrever(x, self.y + 21.0 + 13.0 * n as f64, 10.0, false, 0.0, linha);
                }
            }
            self.y += h;
        }
    }

    fn tabela(&mut self, t: &Tabela) {
        const CORPO: f64 = 9.0;
        const PASSO: f64 = 11.5;
        const FOLGA: f64 = 4.0;
        let n = t.colunas.len();
        if n == 0 {
            return;
        }
        let (natural, minimo) = medidas(t, CORPO, FOLGA);
        let flexivel: Vec<bool> = t.colunas.iter().map(|c| c.quebra && !c.direita).collect();
        let mut larguras = distribuir(&natural, &minimo, &flexivel, self.util());
        let soma: f64 = larguras.iter().sum();
        if soma > self.util() {
            let f = self.util() / soma;
            larguras.iter_mut().for_each(|w| *w *= f);
        }
        let xs: Vec<f64> = larguras.iter().scan(MARGEM, |x, w| Some(std::mem::replace(x, *x + w))).collect();
        let fim = xs[n - 1] + larguras[n - 1];

        let celula = |i: usize, linhas: &[Vec<Trecho>], negrito: bool| -> Impressa {
            let util = (larguras[i] - 2.0 * FOLGA).max(1.0);
            let mut o = Impressa::default();
            for l in linhas {
                let l: Vec<Trecho> = l.iter().filter(|x| !x.botao).map(|x| Trecho { forte: x.forte || negrito, ..x.clone() }).collect();
                if l.is_empty() {
                    continue;
                }
                for quebrada in quebrar(&l, util, &|s, t| largura(s, CORPO, t.forte)) {
                    let total = quebrada.last().map_or(0.0, |p| p.x + p.largura);
                    let recuo = if t.colunas[i].direita { (util - total).max(0.0) } else { 0.0 };
                    for p in quebrada {
                        let tr = &l[p.trecho];
                        o.frases.push(Frase { linha: o.linhas, x: recuo + p.x, texto: p.texto, forte: tr.forte, fraco: tr.fraco });
                    }
                    o.linhas += 1;
                }
            }
            o
        };
        let altura = |celulas: &[Impressa]| PASSO * celulas.iter().map(|c| c.linhas).max().unwrap_or(0).max(1) as f64 + 4.0;
        let desenhar = |doc: &mut Doc, celulas: &[Impressa]| {
            for (i, c) in celulas.iter().enumerate() {
                for f in &c.frases {
                    let y = doc.y + PASSO * (f.linha + 1) as f64 - 1.0;
                    doc.escrever(xs[i] + FOLGA + f.x, y, CORPO, f.forte, if f.fraco { 0.4 } else { 0.0 }, &f.texto);
                }
            }
        };
        let simples = |v: &[String], negrito: bool| -> Vec<Impressa> {
            v.iter().take(n).enumerate().map(|(i, s)| celula(i, &[vec![crate::vista::t(s.as_str())]], negrito)).collect()
        };
        let titulos: Vec<String> = t.colunas.iter().map(|c| c.titulo.clone()).collect();
        let cabecalho = simples(&titulos, true);
        let topo = |doc: &mut Doc| {
            if !t.tem_cabecalho() {
                return;
            }
            let h = altura(&cabecalho);
            doc.fundo(MARGEM, doc.y, fim - MARGEM, h, 0.9);
            desenhar(doc, &cabecalho);
            doc.y += h;
        };
        self.garantir(3.0 * PASSO);
        topo(self);
        let corpo = t.linhas.iter().map(|l| (l.iter().take(n).enumerate().map(|(i, c)| celula(i, &c.linhas, false)).collect(), false));
        let pe = (!t.rodape.is_empty()).then(|| (simples(&t.rodape, true), true));
        for (linha, total) in corpo.chain(pe) {
            let linha: Vec<Impressa> = linha;
            let h = altura(&linha);
            if self.garantir(h) {
                topo(self);
            }
            if total {
                self.fundo(MARGEM, self.y, fim - MARGEM, h, 0.94);
            }
            desenhar(self, &linha);
            self.y += h;
            self.risco(MARGEM, fim, self.y);
        }
        self.y += 6.0;
    }

    /// Folha de etiquetas: 3 colunas por 9 linhas.
    fn etiquetas(&mut self, e: &[Vec<String>]) {
        let (w, h) = (self.util() / 3.0, (self.alt - 2.0 * MARGEM) / 9.0);
        for (i, etiqueta) in e.iter().enumerate() {
            if i % 27 == 0 && (i > 0 || self.y > MARGEM) {
                self.nova();
            }
            let (x, y) = (MARGEM + w * (i % 3) as f64, MARGEM + h * (i % 27 / 3) as f64);
            for (n, linha) in etiqueta.iter().take(5).enumerate() {
                let negrito = n == 0;
                let mut s = linha.clone();
                while largura(&s, 9.0, negrito) > w - 10.0 && s.pop().is_some() {}
                self.escrever(x + 4.0, y + 14.0 + 11.5 * n as f64, 9.0, negrito, 0.0, &s);
            }
        }
    }

    fn blocos(&mut self, blocos: &[Bloco], sem_filtros: bool) {
        for b in blocos {
            match b {
                Bloco::Titulo { texto, selo, .. } => {
                    let s = selo.as_ref().map_or(String::new(), |s| format!("  ({})", s.texto));
                    self.cabecalho(&format!("{texto}{s}"), 16.0, 4.0, 30.0);
                }
                Bloco::Secao { texto, .. } => self.cabecalho(texto, 12.0, 10.0, 30.0),
                Bloco::Paragrafo(l) | Bloco::Aviso { trechos: l, .. } => {
                    let l: Vec<Trecho> = l.iter().filter(|x| !x.botao).cloned().collect();
                    self.paragrafo(&l, 10.0);
                }
                Bloco::Formulario(f) if !f.post && !sem_filtros => {
                    let v: Vec<String> =
                        f.campos.iter().filter(|c| !c.valor.is_empty()).map(|c| format!("{}: {}", c.rotulo, c.valor)).collect();
                    if !v.is_empty() {
                        self.paragrafo(&[crate::vista::t(v.join("  ·  ")).fraco()], 9.0);
                        self.y += 3.0;
                    }
                }
                Bloco::Tabela(t) => self.tabela(t),
                Bloco::Dados(d) => self.dados(d),
                Bloco::Quadro(x) => {
                    self.blocos(x, sem_filtros);
                    self.y += 4.0;
                }
                Bloco::Colunas(c) => c.iter().for_each(|x| self.blocos(x, sem_filtros)),
                Bloco::Recolhivel { titulo, blocos, .. } => {
                    self.cabecalho(titulo, 11.0, 8.0, 30.0);
                    self.blocos(blocos, sem_filtros);
                }
                Bloco::Etiquetas(e) => self.etiquetas(e),
                Bloco::SoNaTela(_) | Bloco::Formulario(_) | Bloco::Botoes(_) | Bloco::Cartoes(_) | Bloco::Paginas { .. } => {}
            }
        }
    }
}

/// Largura natural e mínima (maior palavra) de cada coluna.
fn medidas(t: &Tabela, corpo: f64, folga: f64) -> (Vec<f64>, Vec<f64>) {
    let n = t.colunas.len();
    let (mut natural, mut minimo) = (vec![0.0f64; n], vec![0.0f64; n]);
    let mut ver = |i: usize, l: &[Trecho], negrito: bool| {
        let (mut linha, mut palavra) = (0.0f64, 0.0f64);
        for x in l.iter().filter(|x| !x.botao) {
            let b = negrito || x.forte;
            linha += largura(&x.texto, corpo, b) + largura(" ", corpo, b);
            palavra = x.texto.split_whitespace().map(|p| largura(p, corpo, b)).fold(palavra, f64::max);
        }
        natural[i] = natural[i].max(linha + 2.0 * folga);
        let fixa = !t.colunas[i].quebra;
        minimo[i] = minimo[i].max(if fixa { linha } else { palavra.min(140.0) } + 2.0 * folga);
    };
    for (i, c) in t.colunas.iter().enumerate() {
        ver(i, &[crate::vista::t(c.titulo.as_str())], true);
    }
    for linha in &t.linhas {
        for (i, c) in linha.iter().take(n).enumerate() {
            c.linhas.iter().for_each(|l| ver(i, l, false));
        }
    }
    for (i, s) in t.rodape.iter().take(n).enumerate() {
        ver(i, &[crate::vista::t(s.as_str())], true);
    }
    (natural, minimo)
}

/// PDF completo da tela.
pub fn gerar(tela: &Tela, emitido: &str) -> Vec<u8> {
    let todos = tela.todos();
    let etiquetas = todos.iter().any(|b| matches!(b, Bloco::Etiquetas(_)));
    // Tabelas largas pedem a folha deitada.
    let deitada = todos
        .iter()
        .any(|b| matches!(b, Bloco::Tabela(t) if t.colunas.len() >= 6 && medidas(t, 9.0, 4.0).0.iter().sum::<f64>() > A4.0 - 2.0 * MARGEM));
    let (larg, alt) = if deitada { (A4.1, A4.0) } else { A4 };
    let mut d = Doc { larg, alt, paginas: vec![Vec::new()], y: MARGEM };
    if etiquetas {
        // Só as etiquetas vão para o papel adesivo.
        for b in &todos {
            if let Bloco::Etiquetas(e) = b {
                d.etiquetas(e);
            }
        }
    } else {
        d.blocos(&tela.blocos, false);
        let n = d.paginas.len();
        let paginas = std::mem::take(&mut d.paginas);
        for (i, mut p) in paginas.into_iter().enumerate() {
            d.paginas.push(std::mem::take(&mut p));
            let rodape = format!("SicsOpen · emitido em {emitido} · página {} de {n}", i + 1);
            d.escrever(MARGEM, alt - MARGEM + 6.0, 8.0, false, 0.4, &rodape);
        }
    }
    montar(&d)
}

fn montar(d: &Doc) -> Vec<u8> {
    let mut o = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut posicoes = Vec::new();
    let mut objeto = |o: &mut Vec<u8>, corpo: &[u8]| {
        posicoes.push(o.len());
        o.extend(format!("{} 0 obj\n", posicoes.len()).into_bytes());
        o.extend_from_slice(corpo);
        o.extend_from_slice(b"\nendobj\n");
    };
    // 1 catálogo, 2 páginas, 3 e 4 fontes; depois, página e conteúdo aos pares.
    let n = d.paginas.len();
    let filhos: Vec<String> = (0..n).map(|i| format!("{} 0 R", 5 + 2 * i)).collect();
    objeto(&mut o, b"<< /Type /Catalog /Pages 2 0 R >>");
    objeto(&mut o, format!("<< /Type /Pages /Count {n} /Kids [{}] >>", filhos.join(" ")).as_bytes());
    for fonte in ["Helvetica", "Helvetica-Bold"] {
        objeto(&mut o, format!("<< /Type /Font /Subtype /Type1 /BaseFont /{fonte} /Encoding /WinAnsiEncoding >>").as_bytes());
    }
    for (i, p) in d.paginas.iter().enumerate() {
        let pagina = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>",
            d.larg,
            d.alt,
            6 + 2 * i
        );
        objeto(&mut o, pagina.as_bytes());
        let mut conteudo = format!("<< /Length {} >>\nstream\n", p.len()).into_bytes();
        conteudo.extend_from_slice(p);
        conteudo.extend_from_slice(b"\nendstream");
        objeto(&mut o, &conteudo);
    }
    let xref = o.len();
    o.extend(format!("xref\n0 {}\n0000000000 65535 f \n", posicoes.len() + 1).into_bytes());
    for p in &posicoes {
        o.extend(format!("{p:010} 00000 n \n").into_bytes());
    }
    o.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", posicoes.len() + 1).into_bytes());
    o
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::vista::{col, col_num, t, titulo, Celula};

    fn contem(pdf: &[u8], s: &str) -> bool {
        let alvo = winansi(s);
        pdf.windows(alvo.len()).any(|w| w == alvo)
    }

    #[test]
    fn documento_valido() {
        let linhas = (0..200).map(|i| vec![Celula::from(format!("José (nº {i})")), "1.234,56".into()]).collect();
        let mut tab = Tabela::new(vec![col("Cliente"), col_num("Valor")], linhas);
        tab.rodape = vec!["Total".into(), "246.912,00".into()];
        let tela = Tela {
            blocos: vec![
                titulo("Relatório — ação"),
                Bloco::Paragrafo(vec![t("uma linha")]),
                Bloco::SoNaTela(vec![Bloco::Paragrafo(vec![t("escondido")])]),
                tab.into(),
            ],
            ..Tela::default()
        };
        let p = gerar(&tela, "25/12/2026");
        assert!(p.starts_with(b"%PDF-1.4") && p.ends_with(b"%%EOF\n"));
        assert!(contem(&p, "Relatório — ação") && contem(&p, "José \\(nº 199\\)") && contem(&p, "246.912,00"));
        assert!(!contem(&p, "escondido"));
        assert!(contem(&p, "página 4 de "), "200 linhas passam de uma página");
        // Cada posição da tabela de referências aponta para o seu objeto.
        let s = String::from_utf8_lossy(&p);
        let ini: usize = s.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
        assert!(p[ini..].starts_with(b"xref"));
        let refs = std::str::from_utf8(&p[ini..]).unwrap();
        for (i, l) in refs.lines().skip(3).take_while(|l| l.ends_with("n ")).enumerate() {
            let pos: usize = l[..10].parse().unwrap();
            assert!(p[pos..].starts_with(format!("{} 0 obj", i + 1).as_bytes()), "objeto {}", i + 1);
        }
    }

    #[test]
    fn etiquetas_sem_titulo() {
        let e = (0..30).map(|i| vec![format!("Pessoa {i}"), "Rua A".into()]).collect();
        let tela = Tela { blocos: vec![titulo("Etiquetas"), Bloco::Etiquetas(e)], ..Tela::default() };
        let p = gerar(&tela, "x");
        assert!(contem(&p, "Pessoa 29") && !contem(&p, "Etiquetas") && !contem(&p, "emitido"));
        assert!(contem(&p, "/Count 2"));
    }
}
