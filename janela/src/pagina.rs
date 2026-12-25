//! Desenha os blocos de uma tela com widgets nativos, de cima para baixo.

use crate::folha::{Alvo, Folha, Item};
use crate::ui::Msg;
use fltk::app;
use fltk::app::Sender;
use fltk::button::{Button, CheckButton};
use fltk::dialog::{FileDialogType, NativeFileChooser};
use fltk::enums::{Align, CallbackTrigger, Color, Event, Font, FrameType, Shortcut};
use fltk::frame::Frame;
use fltk::input::{Input, MultilineInput, SecretInput};
use fltk::menu::Choice;
use fltk::prelude::*;
use fltk::{draw, widget::Widget};
use sicsopen_nucleo::texto::normalizar;
use sicsopen_nucleo::vista::{distribuir, quebrar, Bloco, Botao, Campo, Cartao, Cor, Destino, Entrada, Estilo, Formulario, Tabela, Trecho};

pub const AZUL: Color = Color::from_hex(0x1f5f8b);
pub const AZUL_ESCURO: Color = Color::from_hex(0x174a6d);
pub const BORDA: Color = Color::from_hex(0xc9d1d8);
pub const FUNDO: Color = Color::from_hex(0xf3f5f7);
pub const TEXTO: Color = Color::from_hex(0x1c2329);
pub const FRACO: Color = Color::from_hex(0x55626d);
const RUIM: Color = Color::from_hex(0xa32020);
const CABECALHO: Color = Color::from_hex(0xe8edf1);
const DIVISA: Color = Color::from_hex(0xe4e8ec);
const DESTAQUE: Color = Color::from_hex(0xe0a100);
const CONTORNO: Color = Color::from_hex(0x8d99a4);

pub const CORPO: i32 = 15;
const MIUDO: i32 = 13;
/// Entre um bloco e o seguinte.
const VAO: i32 = 12;
/// Coordenadas do X11 têm 16 bits.
const LIMITE: i32 = 30_000;

/// (fundo, texto) de cada cor de aviso e selo.
fn cores(c: Cor) -> (Color, Color) {
    match c {
        Cor::Ok => (Color::from_hex(0xe7f5ec), Color::from_hex(0x1d6b3a)),
        Cor::Ruim => (Color::from_hex(0xfbeaea), RUIM),
        Cor::Alerta => (Color::from_hex(0xfdf4e0), Color::from_hex(0x8a5a00)),
        Cor::Neutra => (Color::from_hex(0xeef1f4), FRACO),
    }
}

/// Rótulos de botão tratam `@` como desenho e `&` como atalho.
pub fn literal(s: &str) -> String {
    s.replace('@', "@@").replace('&', "&&")
}

/// Itens de menu também tratam `/` como submenu e `|` como separador.
fn item_menu(s: &str) -> String {
    let mut o = literal(&s.replace('\\', "\\\\").replace('/', "\\/").replace('|', "¦"));
    if o.starts_with('_') {
        o.insert(0, '\\');
    }
    if o.is_empty() {
        o.push(' ');
    }
    o
}

fn fonte(forte: bool) -> Font {
    if forte {
        Font::HelveticaBold
    } else {
        Font::Helvetica
    }
}

pub fn largura(s: &str, forte: bool, corpo: i32) -> f64 {
    draw::set_font(fonte(forte), corpo);
    draw::width(s)
}

fn linha_de(corpo: i32) -> i32 {
    corpo + 7
}

/// Linha de base centrada numa linha de altura `linha_de(corpo)`.
fn base(topo: i32, corpo: i32) -> i32 {
    draw::set_font(Font::Helvetica, corpo);
    topo + (linha_de(corpo) - draw::height()) / 2 + draw::height() - draw::descent()
}

/// Folga interna de selos e botões dentro do texto.
const ENCHE: f64 = 14.0;

fn medir(corpo: i32) -> impl Fn(&str, &Trecho) -> f64 {
    move |s, t| {
        let extra = if (t.selo.is_some() || t.botao) && s != " " { ENCHE } else { 0.0 };
        largura(s, t.forte, corpo) + extra
    }
}

/// Parágrafo com quebra de linha; devolve a altura usada.
fn escrever(f: &mut Folha, trechos: &[Trecho], x: i32, y: i32, w: i32, corpo: i32, direita: bool) -> i32 {
    let lh = linha_de(corpo);
    let base0 = base(0, corpo);
    let linhas = quebrar(trechos, f64::from(w), &medir(corpo));
    for (n, linha) in linhas.iter().enumerate() {
        let topo = y + lh * n as i32;
        let total = linha.last().map_or(0.0, |p| p.x + p.largura);
        let recuo = if direita { (f64::from(w) - total).max(0.0) as i32 } else { 0 };
        for p in linha {
            let t = &trechos[p.trecho];
            let (px, pw) = (x + recuo + p.x as i32, p.largura.ceil() as i32);
            let mut cor = if t.fraco { FRACO } else { TEXTO };
            let mut tx = px;
            if let Some(s) = t.selo {
                let (fundo, frente) = cores(s);
                f.itens.push(Item::Caixa { x: px, y: topo + 1, w: pw, h: lh - 2, fundo: Some(fundo), borda: Some(frente) });
                cor = frente;
                tx += 7;
            } else if t.botao {
                f.itens.push(Item::Caixa { x: px, y: topo + 1, w: pw, h: lh - 2, fundo: Some(Color::White), borda: Some(AZUL) });
                cor = AZUL;
                tx += 7;
            } else if t.destino.is_some() {
                cor = AZUL;
                f.itens.push(Item::Traco { x: px, y: topo + base0 + 2, w: pw, cor });
            }
            if let Some(d) = &t.destino {
                f.alvos.push(Alvo { x: px, y: topo, w: pw, h: lh, destino: d.clone() });
            }
            f.itens.push(Item::Texto { x: tx, y: topo + base0, texto: p.texto.clone(), fonte: fonte(t.forte), corpo, cor });
        }
    }
    lh * linhas.len() as i32
}

/// Largura natural (sem quebrar) de uma linha de trechos.
fn natural(l: &[Trecho], corpo: i32) -> f64 {
    let m = medir(corpo);
    l.iter().map(|t| m(&t.texto, t) + largura(" ", t.forte, corpo)).sum::<f64>()
}

fn tabela(t: &Tabela, largura_util: i32) -> (Folha, i32, i32) {
    const LADO: i32 = 9;
    const ALTO: i32 = 5;
    let n = t.colunas.len();
    let mut f = Folha::default();
    if n == 0 {
        return (f, largura_util, 0);
    }
    let (mut nat, mut min) = (vec![0.0f64; n], vec![0.0f64; n]);
    let enche = f64::from(2 * LADO + 2);
    let mut ver = |i: usize, l: &[Trecho]| {
        let linha = natural(l, CORPO);
        let mut palavra: f64 = 0.0;
        let m = medir(CORPO);
        for x in l {
            palavra = x.texto.split_whitespace().map(|p| m(p, x)).fold(palavra, f64::max);
        }
        nat[i] = nat[i].max(linha + enche);
        let pouco = if t.colunas[i].quebra { palavra.min(160.0) } else { linha };
        min[i] = min[i].max(pouco + enche);
    };
    for (i, c) in t.colunas.iter().enumerate() {
        ver(i, &[Trecho { texto: c.titulo.clone(), forte: true, ..Trecho::default() }]);
    }
    for linha in &t.linhas {
        for (i, c) in linha.iter().take(n).enumerate() {
            c.linhas.iter().for_each(|l| ver(i, l));
        }
    }
    for (i, s) in t.rodape.iter().take(n).enumerate() {
        ver(i, &[Trecho { texto: s.clone(), forte: true, ..Trecho::default() }]);
    }
    for linha in &t.linhas {
        for (i, _) in linha.iter().take(n).enumerate().filter(|(_, c)| c.barra.is_some()) {
            nat[i] = nat[i].max(120.0);
            min[i] = min[i].max(60.0);
        }
    }
    // Uma coluna muito comprida não pode empurrar as outras para fora.
    let teto = f64::from((LIMITE / n as i32).min(640));
    nat.iter_mut().chain(min.iter_mut()).for_each(|v| *v = v.min(teto));
    let flexivel: Vec<bool> = t.colunas.iter().map(|c| c.quebra && !c.direita).collect();
    let ws: Vec<i32> = distribuir(&nat, &min, &flexivel, f64::from(largura_util)).iter().map(|w| w.floor() as i32).collect();
    let total: i32 = ws.iter().sum();
    let xs: Vec<i32> = ws.iter().scan(0, |x, w| Some(std::mem::replace(x, *x + w))).collect();

    // Os fundos vão antes dos textos; as alturas só se sabem depois de escrever.
    let linha = |f: &mut Folha, celulas: Vec<(usize, Vec<Vec<Trecho>>, Option<f64>)>, y: i32, fundo: Color| -> i32 {
        let pos = f.itens.len();
        f.itens.push(Item::Caixa { x: 0, y, w: total, h: 0, fundo: Some(fundo), borda: None });
        let mut alto = linha_de(CORPO);
        for (i, linhas, barra) in celulas {
            let w = (ws[i] - 2 * LADO).max(1);
            let mut dy = 0;
            for l in &linhas {
                dy += escrever(f, l, xs[i] + LADO, y + ALTO + dy, w, CORPO, t.colunas[i].direita);
            }
            if let Some(b) = barra {
                let h = 12;
                f.itens.push(Item::Caixa { x: xs[i] + LADO, y: y + ALTO + 5, w, h, fundo: Some(DIVISA), borda: None });
                let cheio = (f64::from(w) * b) as i32;
                f.itens.push(Item::Caixa { x: xs[i] + LADO, y: y + ALTO + 5, w: cheio, h, fundo: Some(AZUL), borda: None });
            }
            alto = alto.max(dy);
        }
        let h = alto + 2 * ALTO;
        if let Item::Caixa { h: x, .. } = &mut f.itens[pos] {
            *x = h;
        }
        f.itens.push(Item::Traco { x: 0, y: y + h - 1, w: total, cor: DIVISA });
        h
    };
    let simples = |s: &str| vec![vec![Trecho { texto: s.into(), forte: true, ..Trecho::default() }]];
    let mut y = 1;
    if t.tem_cabecalho() {
        let c = t.colunas.iter().enumerate().map(|(i, c)| (i, simples(&c.titulo), None)).collect();
        y += linha(&mut f, c, y, CABECALHO);
    }
    for l in &t.linhas {
        if y > LIMITE {
            break;
        }
        let c = l.iter().take(n).enumerate().map(|(i, c)| (i, c.linhas.clone(), c.barra)).collect();
        y += linha(&mut f, c, y, Color::White);
    }
    if !t.rodape.is_empty() {
        let c = t.rodape.iter().take(n).enumerate().map(|(i, s)| (i, simples(s), None)).collect();
        y += linha(&mut f, c, y, CABECALHO);
    }
    f.itens.push(Item::Caixa { x: 0, y: 0, w: total, h: y + 1, fundo: None, borda: Some(BORDA) });
    (f, total, y + 1)
}

/// Como ler de volta o que foi digitado num formulário.
pub struct Leitura {
    pub indice: usize,
    pub campos: Vec<(String, Box<dyn Fn() -> String>, Widget)>,
}

impl Leitura {
    pub fn valores(&self) -> Vec<(String, String)> {
        self.campos.iter().map(|(n, ler, _)| (n.clone(), ler())).collect()
    }
    /// Nome do campo onde está o cursor.
    pub fn focado(&self) -> Option<&str> {
        self.campos.iter().find(|c| c.2.has_focus()).map(|c| c.0.as_str())
    }
}

/// Quantos formulários e recolhíveis há dentro de blocos não desenhados.
fn contar(blocos: &[Bloco]) -> (usize, usize) {
    blocos.iter().fold((0, 0), |(f, r), b| {
        let (df, dr) = match b {
            Bloco::Formulario(_) => (1, 0),
            Bloco::Quadro(x) | Bloco::SoNaTela(x) => contar(x),
            Bloco::Recolhivel { blocos, .. } => {
                let (f, r) = contar(blocos);
                (f, r + 1)
            }
            Bloco::Colunas(c) => c.iter().map(|x| contar(x)).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1)),
            _ => (0, 0),
        };
        (f + df, r + dr)
    })
}

pub struct Desenho {
    tx: Sender<Msg>,
    pub leituras: Vec<Leitura>,
    n_form: usize,
    n_recolhivel: usize,
    /// Widget que deve receber o cursor.
    pub foco: Option<Widget>,
}

pub fn botao_nativo(x: i32, y: i32, w: i32, h: i32, rotulo: &str, estilo: Estilo, corpo: i32) -> Button {
    let mut b = Button::new(x, y, w, h, None);
    b.set_label(&literal(rotulo));
    b.set_label_size(corpo);
    b.set_frame(FrameType::FlatBox);
    b.set_down_frame(FrameType::FlatBox);
    let (fundo, frente, borda) = match estilo {
        Estilo::Normal => (Color::White, AZUL, AZUL),
        Estilo::Principal => (AZUL, Color::White, AZUL_ESCURO),
        Estilo::Perigo => (Color::White, RUIM, RUIM),
    };
    b.set_color(fundo);
    b.set_selection_color(if estilo == Estilo::Principal { AZUL_ESCURO } else { CABECALHO });
    b.set_label_color(frente);
    b.draw(move |b| {
        draw::set_draw_color(if b.has_focus() { DESTAQUE } else { borda });
        draw::draw_rect(b.x(), b.y(), b.w(), b.h());
        if b.has_focus() {
            draw::draw_rect(b.x() + 1, b.y() + 1, b.w() - 2, b.h() - 2);
        }
    });
    b
}

/// Borda fina e igual nos quatro lados; amarela em volta de onde se digita.
fn contornar<W: WidgetExt + WidgetBase>(w: &mut W) {
    w.set_frame(FrameType::FlatBox);
    w.draw(|w| {
        let foco = w.has_focus();
        draw::set_draw_color(if foco { DESTAQUE } else { CONTORNO });
        draw::draw_rect(w.x(), w.y(), w.w(), w.h());
        if foco {
            draw::draw_rect(w.x() + 1, w.y() + 1, w.w() - 2, w.h() - 2);
        }
    });
    w.handle(|w, ev| {
        if matches!(ev, Event::Focus | Event::Unfocus) {
            w.redraw();
        }
        false
    });
}

/// Com o campo escolhido, digitar o começo de um item seleciona esse item.
/// (Substitui o `handle` de [`contornar`], por isso também redesenha no foco.)
fn digitar_para_escolher(e: &mut Choice, itens: Vec<String>) {
    let mut digitado = String::new();
    let mut ultima = std::time::Instant::now();
    e.handle(move |e, ev| match ev {
        Event::Focus | Event::Unfocus => {
            e.redraw();
            false
        }
        Event::KeyDown if !app::event_state().intersects(Shortcut::Alt | Shortcut::Ctrl) => {
            let letra = app::event_text();
            if !letra.chars().all(char::is_alphanumeric) || letra.is_empty() {
                return false;
            }
            if ultima.elapsed().as_millis() > 1200 {
                digitado.clear();
            }
            ultima = std::time::Instant::now();
            digitado.push_str(&normalizar(&letra));
            if let Some(i) = itens.iter().position(|x| x.starts_with(&digitado)) {
                e.set_value(i as i32);
                e.redraw();
            }
            true
        }
        _ => false,
    });
}

fn largura_botao(rotulo: &str, corpo: i32) -> i32 {
    largura(rotulo, false, corpo) as i32 + 30
}

impl Desenho {
    pub fn new(tx: Sender<Msg>) -> Self {
        Desenho { tx, leituras: Vec::new(), n_form: 0, n_recolhivel: 0, foco: None }
    }

    fn folha(&self, f: Folha, x: i32, y: i32, w: i32, h: i32) {
        f.criar(x, y, w, h.max(1), self.tx);
    }

    fn texto(&self, trechos: &[Trecho], x: i32, y: i32, w: i32, corpo: i32) -> i32 {
        let mut f = Folha::default();
        let h = escrever(&mut f, trechos, 0, 0, w, corpo, false);
        self.folha(f, x, y, w, h);
        h
    }

    fn botao(&self, b: &Botao, x: i32, y: i32, w: i32, h: i32, corpo: i32) {
        let mut w_ = botao_nativo(x, y, w, h, &b.rotulo, b.estilo, corpo);
        if let Some(t) = b.tecla {
            w_.set_shortcut(Shortcut::Alt | t);
            w_.set_tooltip(&format!("Alt+{}", t.to_ascii_uppercase()));
        }
        let (tx, d) = (self.tx, b.destino.clone());
        w_.set_callback(move |_| tx.send(Msg::Acionar(d.clone())));
    }

    /// Botões em linha, quebrando quando não cabem; devolve a altura.
    fn botoes(&self, l: &[Botao], x: i32, y: i32, w: i32, h: i32, corpo: i32) -> i32 {
        let (mut px, mut py) = (x, y);
        for b in l {
            let bw = largura_botao(&b.rotulo, corpo);
            if px > x && px + bw > x + w {
                px = x;
                py += h + 8;
            }
            self.botao(b, px, py, bw, h, corpo);
            px += bw + 8;
        }
        if l.is_empty() {
            0
        } else {
            py + h - y
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn cabecalho(&self, texto: &str, selo: Option<&Trecho>, botoes: &[Botao], x: i32, y: i32, w: i32, corpo: i32) -> i32 {
        let trechos = vec![Trecho { texto: texto.into(), forte: true, ..Trecho::default() }];
        let (alto, corpo_botao) = if corpo >= 20 { (34, CORPO) } else { (26, MIUDO) };
        let dos_botoes: i32 = botoes.iter().map(|b| largura_botao(&b.rotulo, corpo_botao) + 8).sum::<i32>() - 8;
        let do_titulo = natural(&trechos, corpo) as i32;
        let do_selo = selo.map_or(0, |s| natural(std::slice::from_ref(s), MIUDO) as i32 + 12);
        let do_texto = do_titulo + do_selo;
        let por_selo = |d: &Self, topo: i32| {
            if let Some(s) = selo {
                let sx = x + do_titulo.min(w - do_selo) + 6;
                d.texto(std::slice::from_ref(s), sx, topo + (linha_de(corpo) - linha_de(MIUDO)) / 2 + 1, do_selo, MIUDO);
            }
        };
        if botoes.is_empty() {
            let h = self.texto(&trechos, x, y, w - do_selo, corpo);
            por_selo(self, y);
            return h;
        }
        if do_texto + dos_botoes + 24 <= w {
            let topo = y + (alto - linha_de(corpo)).max(0) / 2;
            let h = self.texto(&trechos, x, topo, w - dos_botoes - 16, corpo);
            por_selo(self, topo);
            self.botoes(botoes, x + w - dos_botoes, y, dos_botoes + 1, alto, corpo_botao);
            h.max(alto)
        } else {
            let h = self.texto(&trechos, x, y, w - do_selo, corpo);
            por_selo(self, y);
            h + 6 + self.botoes(botoes, x, y + h + 6, w, alto, corpo_botao)
        }
    }

    pub fn blocos(&mut self, blocos: &[Bloco], x: i32, y: i32, w: i32) -> i32 {
        let mut py = y;
        for b in blocos {
            let h = self.bloco(b, x, py, w);
            if h > 0 {
                py += h + VAO;
            }
            if py - y > LIMITE {
                break;
            }
        }
        (py - y - VAO).max(0)
    }

    fn bloco(&mut self, b: &Bloco, x: i32, y: i32, w: i32) -> i32 {
        match b {
            Bloco::Titulo { texto, selo, botoes } => self.cabecalho(texto, selo.as_ref(), botoes, x, y, w, 22),
            Bloco::Secao { texto, botoes } => 4 + self.cabecalho(texto, None, botoes, x, y + 4, w, 17),
            Bloco::Paragrafo(l) => self.texto(l, x, y, w, CORPO),
            Bloco::Aviso { cor, trechos } => self.aviso(*cor, trechos, x, y, w),
            Bloco::Botoes(l) => self.botoes(l, x, y, w, 34, CORPO),
            Bloco::Formulario(f) => {
                let i = self.n_form;
                self.n_form += 1;
                if f.post {
                    self.grade(f, i, x, y, w)
                } else {
                    self.filtros(f, i, x, y, w)
                }
            }
            Bloco::Tabela(t) => {
                let (f, tw, h) = tabela(t, w);
                self.folha(f, x, y, tw, h);
                h
            }
            Bloco::Dados(d) => self.dados(d, x, y, w),
            Bloco::Cartoes(c) => self.cartoes(c, x, y, w),
            Bloco::Quadro(dentro) => {
                let mut fundo = Frame::new(x, y, w, 1, None);
                fundo.set_frame(FrameType::BorderBox);
                fundo.set_color(Color::White);
                fundo.draw(move |f| {
                    draw::set_draw_color(BORDA);
                    draw::draw_rect(f.x(), f.y(), f.w(), f.h());
                });
                let h = self.blocos(dentro, x + 14, y + 12, w - 28) + 24;
                fundo.resize(x, y, w, h);
                h
            }
            Bloco::Colunas(c) => {
                let n = c.len().max(1) as i32;
                if w >= 440 * n {
                    let cw = (w - 14 * (n - 1)) / n;
                    c.iter().enumerate().map(|(i, col)| self.blocos(col, x + i as i32 * (cw + 14), y, cw)).max().unwrap_or(0)
                } else {
                    let mut py = y;
                    for col in c {
                        py += self.blocos(col, x, py, w) + VAO;
                    }
                    (py - y - VAO).max(0)
                }
            }
            Bloco::Recolhivel { titulo, aberto, blocos } => {
                let i = self.n_recolhivel;
                self.n_recolhivel += 1;
                let rotulo = format!("{}  {titulo}", if *aberto { "−" } else { "+" });
                let bw = largura_botao(&rotulo, CORPO).min(w);
                let mut botao = botao_nativo(x, y, bw, 30, &rotulo, Estilo::Normal, CORPO);
                botao.set_align(Align::Center | Align::Inside | Align::Clip);
                let tx = self.tx;
                botao.set_callback(move |_| tx.send(Msg::Alternar(i)));
                if *aberto {
                    30 + 8 + self.blocos(blocos, x, y + 38, w)
                } else {
                    let (f, r) = contar(blocos);
                    self.n_form += f;
                    self.n_recolhivel += r;
                    30
                }
            }
            Bloco::Etiquetas(e) => self.etiquetas(e, x, y, w),
            Bloco::Paginas { anterior, proxima, texto } => {
                let mut px = x;
                let mut navegar = |rotulo: &str, url: &str| {
                    let bw = largura_botao(rotulo, MIUDO);
                    let mut b = botao_nativo(px, y, bw, 28, rotulo, Estilo::Normal, MIUDO);
                    let (tx, url) = (self.tx, url.to_string());
                    b.set_callback(move |_| tx.send(Msg::Acionar(Destino::Abrir(url.clone()))));
                    px += bw + 10;
                };
                if let Some(u) = anterior {
                    navegar("‹ Anterior", u);
                }
                if let Some(u) = proxima {
                    navegar("Próxima ›", u);
                }
                let resto = (x + w - px).max(60);
                28.max(self.texto(&[Trecho { texto: texto.clone(), fraco: true, ..Trecho::default() }], px, y + 3, resto, CORPO))
            }
            Bloco::SoNaTela(x_) => self.blocos(x_, x, y, w),
        }
    }

    pub fn aviso(&self, cor: Cor, trechos: &[Trecho], x: i32, y: i32, w: i32) -> i32 {
        let (fundo, frente) = cores(cor);
        let mut f = Folha::default();
        f.itens.push(Item::Caixa { x: 0, y: 0, w, h: 0, fundo: Some(fundo), borda: Some(frente) });
        let h = escrever(&mut f, trechos, 12, 8, w - 24, CORPO, false) + 16;
        if let Item::Caixa { h: a, .. } = &mut f.itens[0] {
            *a = h;
        }
        self.folha(f, x, y, w, h);
        h
    }

    fn dados(&self, d: &[(String, String)], x: i32, y: i32, w: i32) -> i32 {
        let n = (w / 230).clamp(1, 5);
        let cw = w / n;
        let mut f = Folha::default();
        let mut py = 0;
        for grupo in d.chunks(n as usize) {
            let mut alto = 0;
            for (i, (rotulo, valor)) in grupo.iter().enumerate() {
                let px = i as i32 * cw;
                let r = [Trecho { texto: rotulo.clone(), fraco: true, ..Trecho::default() }];
                let h1 = escrever(&mut f, &r, px, py, cw - 14, MIUDO, false);
                let v = [Trecho { texto: valor.clone(), ..Trecho::default() }];
                alto = alto.max(h1 + escrever(&mut f, &v, px, py + h1, cw - 14, CORPO, false));
            }
            py += alto + 8;
        }
        let h = (py - 8).max(0);
        self.folha(f, x, y, w, h);
        h
    }

    fn cartoes(&self, c: &[Cartao], x: i32, y: i32, w: i32) -> i32 {
        let n = (w / 220).clamp(1, 5);
        let cw = (w - VAO * (n - 1)) / n;
        let mut f = Folha::default();
        let mut py = 0;
        for grupo in c.chunks(n as usize) {
            let caixas = f.itens.len();
            let mut alto = 0;
            for (i, _) in grupo.iter().enumerate() {
                let px = i as i32 * (cw + VAO);
                f.itens.push(Item::Caixa { x: px, y: py, w: cw, h: 0, fundo: Some(Color::White), borda: Some(BORDA) });
            }
            for (i, c) in grupo.iter().enumerate() {
                let px = i as i32 * (cw + VAO) + 14;
                let forte = c.numero.is_empty();
                let t = [Trecho { texto: c.titulo.clone(), forte, ..Trecho::default() }];
                let mut h = 12 + escrever(&mut f, &t, px, py + 12, cw - 28, CORPO, false);
                if !c.numero.is_empty() {
                    let t = [Trecho { texto: c.numero.clone(), forte: true, ..Trecho::default() }];
                    h += escrever(&mut f, &t, px, py + h, cw - 28, 26, false);
                }
                if !c.descricao.is_empty() {
                    let t = [Trecho { texto: c.descricao.clone(), fraco: true, ..Trecho::default() }];
                    h += escrever(&mut f, &t, px, py + h + 4, cw - 28, MIUDO, false) + 4;
                }
                alto = alto.max(h + 12);
            }
            for (i, c) in grupo.iter().enumerate() {
                if let Item::Caixa { h, .. } = &mut f.itens[caixas + i] {
                    *h = alto;
                }
                let px = i as i32 * (cw + VAO);
                f.alvos.push(Alvo { x: px, y: py, w: cw, h: alto, destino: Destino::Abrir(c.url.clone()) });
            }
            py += alto + VAO;
        }
        let h = (py - VAO).max(0);
        self.folha(f, x, y, w, h);
        h
    }

    fn etiquetas(&self, e: &[Vec<String>], x: i32, y: i32, w: i32) -> i32 {
        let (cw, ch) = ((w - 16) / 3, 5 * linha_de(MIUDO) + 16);
        let mut f = Folha::default();
        for (i, etiqueta) in e.iter().enumerate() {
            let (px, py) = ((i % 3) as i32 * (cw + 8), (i / 3) as i32 * (ch + 8));
            f.itens.push(Item::Caixa { x: px, y: py, w: cw, h: ch, fundo: Some(Color::White), borda: Some(BORDA) });
            for (n, linha) in etiqueta.iter().take(5).enumerate() {
                let forte = n == 0;
                let mut s = linha.clone();
                while largura(&s, forte, MIUDO) > f64::from(cw - 16) && s.pop().is_some() {}
                let topo = py + 8 + n as i32 * linha_de(MIUDO);
                let y = base(topo, MIUDO);
                f.itens.push(Item::Texto { x: px + 8, y, texto: s, fonte: fonte(forte), corpo: MIUDO, cor: TEXTO });
            }
        }
        let h = (e.len().div_ceil(3) as i32 * (ch + 8) - 8).clamp(0, LIMITE);
        self.folha(f, x, y, w, h);
        h
    }

    /// Cria o widget de um campo na posição dada; devolve como ler o valor.
    fn campo(&mut self, c: &Campo, i: usize, x: i32, y: i32, w: i32) -> (i32, Box<dyn Fn() -> String>, Widget) {
        let tx = self.tx;
        let cor_fundo = if c.erro.is_some() { cores(Cor::Ruim).0 } else { Color::White };
        macro_rules! caixa_de_texto {
            ($tipo:ty, $alto:expr, $enter:expr) => {{
                let mut e = <$tipo>::new(x, y, w, $alto, None);
                e.set_value(&c.valor);
                e.set_text_size(CORPO);
                e.set_color(cor_fundo);
                if $enter {
                    e.set_trigger(CallbackTrigger::EnterKeyAlways);
                    e.set_callback(move |_| tx.send(Msg::Enviar(i)));
                }
                contornar(&mut e);
                e.handle(move |e, ev| {
                    if ev == Event::Focus {
                        tx.send(Msg::Mostrar(e.y() - 20, e.h() + 40));
                    }
                    if matches!(ev, Event::Focus | Event::Unfocus) {
                        e.redraw();
                    }
                    false
                });
                if c.foco {
                    self.foco = Some(e.as_base_widget());
                }
                e
            }};
        }
        match &c.tipo {
            Entrada::Texto => {
                let e = caixa_de_texto!(Input, 32, true);
                let w = e.as_base_widget();
                (32, Box::new(move || e.value()), w)
            }
            Entrada::Senha => {
                let e = caixa_de_texto!(SecretInput, 32, true);
                let w = e.as_base_widget();
                (32, Box::new(move || e.value()), w)
            }
            Entrada::Area => {
                let mut e = caixa_de_texto!(MultilineInput, 96, false);
                e.set_wrap(true);
                // Tab passa ao próximo campo em vez de escrever um tab.
                e.set_tab_nav(true);
                let w = e.as_base_widget();
                (96, Box::new(move || e.value()), w)
            }
            Entrada::Pasta => {
                const BOTAO: i32 = 110;
                let mut e = caixa_de_texto!(Input, 32, true);
                e.resize(x, y, w - BOTAO - 8, 32);
                let mut b = botao_nativo(x + w - BOTAO, y, BOTAO, 32, "Escolher…", Estilo::Normal, CORPO);
                let mut alvo = e.clone();
                b.set_callback(move |_| {
                    let mut d = NativeFileChooser::new(FileDialogType::BrowseDir);
                    d.set_title("Pasta com os bancos do SICS");
                    d.show();
                    let p = d.filename();
                    if !p.as_os_str().is_empty() {
                        alvo.set_value(&p.to_string_lossy());
                    }
                });
                let w = e.as_base_widget();
                (32, Box::new(move || e.value()), w)
            }
            Entrada::Opcoes(op) => {
                let mut e = Choice::new(x, y, w, 32, None);
                let mut usados = std::collections::HashSet::new();
                for (_, rotulo) in op {
                    // Um rótulo repetido substituiria o anterior.
                    let mut r = item_menu(rotulo);
                    while !usados.insert(r.clone()) {
                        r.push(' ');
                    }
                    e.add_choice(&r);
                }
                e.set_value(op.iter().position(|o| o.0 == c.valor).unwrap_or(0) as i32);
                e.set_text_size(CORPO);
                e.set_color(cor_fundo);
                e.set_selection_color(AZUL);
                contornar(&mut e);
                digitar_para_escolher(&mut e, op.iter().map(|o| normalizar(&o.1)).collect());
                if c.foco {
                    self.foco = Some(e.as_base_widget());
                }
                let valores: Vec<String> = op.iter().map(|o| o.0.clone()).collect();
                let w = e.as_base_widget();
                (32, Box::new(move || usize::try_from(e.value()).ok().and_then(|i| valores.get(i).cloned()).unwrap_or_default()), w)
            }
            Entrada::Marca => {
                let mut e = CheckButton::new(x, y + 4, 26, 26, None);
                e.set_value(c.valor == "1");
                if c.foco {
                    self.foco = Some(e.as_base_widget());
                }
                let w = e.as_base_widget();
                (32, Box::new(move || if e.value() { "1".into() } else { String::new() }), w)
            }
        }
    }

    /// Rótulo, widget e mensagem de erro; devolve a altura toda.
    fn campo_completo(&mut self, c: &Campo, i: usize, x: i32, y: i32, w: i32, l: &mut Leitura) -> i32 {
        let mut rotulo = vec![Trecho { texto: c.rotulo.clone(), fraco: true, ..Trecho::default() }];
        let com_dica = format!("{} ({})", c.rotulo, c.dica);
        if !c.dica.is_empty() && c.dica.len() < 12 && largura(&com_dica, false, MIUDO) < f64::from(w) {
            rotulo.push(Trecho { texto: format!("({})", c.dica), fraco: true, ..Trecho::default() });
        }
        let hr = self.texto(&rotulo, x, y, w, MIUDO);
        let (h, ler, widget) = self.campo(c, i, x, y + hr, w);
        l.campos.push((c.nome.clone(), ler, widget));
        let mut total = hr + h;
        if let Some(e) = &c.erro {
            let t = [Trecho { texto: e.clone(), ..Trecho::default() }];
            let mut f = Folha::default();
            let he = escrever(&mut f, &t, 0, 0, w, MIUDO, false);
            f.itens.iter_mut().for_each(|item| {
                if let Item::Texto { cor, .. } = item {
                    *cor = RUIM;
                }
            });
            self.folha(f, x, y + total, w, he);
            total += he;
        }
        total
    }

    fn enviar(&self, f: &Formulario, i: usize, x: i32, y: i32, w: i32) {
        let mut b = botao_nativo(x, y, w, 32, &f.enviar, f.estilo, CORPO);
        if f.post {
            b.set_shortcut(Shortcut::Alt | 's');
        }
        let tx = self.tx;
        b.set_callback(move |_| tx.send(Msg::Enviar(i)));
    }

    /// Formulário que grava: grade de 6 colunas.
    fn grade(&mut self, f: &Formulario, i: usize, x: i32, y: i32, w: i32) -> i32 {
        const ENTRE: i32 = 12;
        let coluna = f64::from(w - 5 * ENTRE) / 6.0;
        let mut l = Leitura { indice: i, campos: Vec::new() };
        let (mut pos, mut py, mut alto) = (0, y, 0);
        for c in &f.campos {
            // Em janelas estreitas os campos pequenos ocupam mais colunas.
            let minimo = if w < 640 { 2 } else { 1 };
            let n = i32::from(c.largura).clamp(minimo, 6);
            if pos + n > 6 {
                py += alto + 10;
                (pos, alto) = (0, 0);
            }
            let px = x + (f64::from(pos) * (coluna + f64::from(ENTRE))) as i32;
            let cw = (f64::from(n) * coluna + f64::from((n - 1) * ENTRE)) as i32;
            alto = alto.max(self.campo_completo(c, i, px, py, cw, &mut l));
            pos += n;
        }
        py += alto + 14;
        let bw = largura_botao(&f.enviar, CORPO).max(110);
        self.enviar(f, i, x, py, bw);
        self.botoes(&f.botoes, x + bw + 10, py, (w - bw - 10).max(100), 32, CORPO);
        self.leituras.push(l);
        py + 32 - y
    }

    /// Barra de filtros: campos lado a lado, quebrando quando preciso.
    fn filtros(&mut self, f: &Formulario, i: usize, x: i32, y: i32, w: i32) -> i32 {
        const ENTRE: i32 = 10;
        let base_de = |c: &Campo| -> i32 {
            match (&c.tipo, c.largura) {
                (Entrada::Marca, _) => (largura(&c.rotulo, false, MIUDO) as i32 + 8).max(30),
                (_, 0 | 1) => 150,
                (_, 2) => 190,
                _ => 280.min(w),
            }
        };
        let bw = largura_botao(&f.enviar, CORPO).max(100);
        let dos_extras: i32 = f.botoes.iter().map(|b| largura_botao(&b.rotulo, CORPO) + 8).sum();
        let dos_botoes = bw + dos_extras;
        // Primeiro separa em linhas; a última guarda lugar para os botões.
        let mut linhas: Vec<Vec<&Campo>> = vec![Vec::new()];
        let mut usado = 0;
        for c in &f.campos {
            let cw = base_de(c);
            if usado > 0 && usado + cw > w {
                linhas.push(Vec::new());
                usado = 0;
            }
            linhas.last_mut().expect("há uma linha").push(c);
            usado += cw + ENTRE;
        }
        let botoes_embaixo = usado + dos_botoes > w;
        let mut l = Leitura { indice: i, campos: Vec::new() };
        let mut py = y;
        let ultima = linhas.len() - 1;
        for (n, linha) in linhas.iter().enumerate() {
            let ocupado: i32 = linha.iter().map(|c| base_de(c) + ENTRE).sum();
            let reserva = if n == ultima && !botoes_embaixo { dos_botoes } else { 0 };
            let elasticos = linha.iter().filter(|c| c.largura >= 3).count() as i32;
            let folga = if elasticos > 0 { (w - ocupado - reserva).max(0) / elasticos } else { 0 };
            let mut px = x;
            let mut alto = 0;
            for c in linha {
                let cw = base_de(c) + if c.largura >= 3 { folga } else { 0 };
                alto = alto.max(self.campo_completo(c, i, px, py, cw, &mut l));
                px += cw + ENTRE;
            }
            if n == ultima {
                let (bx, by) = if botoes_embaixo { (x, py + alto + 10) } else { (px, py + alto - 32) };
                self.enviar(f, i, bx, by, bw);
                self.botoes(&f.botoes, bx + bw + 8, by, dos_extras.max(1), 32, CORPO);
                alto = by + 32 - py;
            }
            py += alto + 10;
        }
        self.leituras.push(l);
        py - 10 - y
    }
}
