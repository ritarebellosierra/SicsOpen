//! A janela: cabeçalho, área rolável e linha de situação. O banco fica numa
//! outra linha de execução, para a janela nunca travar esperando.

use crate::pagina::{largura, literal, Desenho, Leitura, AZUL, AZUL_ESCURO, FRACO, FUNDO, TEXTO};
use fltk::app::{self, Sender};
use fltk::button::Button;
use fltk::enums::{Align, Color, Cursor, Event, Font, FrameType, Key, Shortcut};
use fltk::frame::Frame;
use fltk::group::{Group, Scroll};
use fltk::prelude::*;
use fltk::widget::Widget;
use fltk::window::Window;
use fltk::{dialog, draw, image::RgbImage};
use sicsopen_nucleo::app::{App, Resposta};
use sicsopen_nucleo::pedido::{codificar, Pedido};
use sicsopen_nucleo::telas::MENU;
use sicsopen_nucleo::vista::{Bloco, Cor, Destino, Tela};
use std::cell::Cell;
use std::panic::AssertUnwindSafe;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc;

pub enum Msg {
    Acionar(Destino),
    /// Envia o formulário de número dado.
    Enviar(usize),
    Voltar,
    /// Abre ou fecha um bloco recolhível.
    Alternar(usize),
    /// Rola até mostrar a faixa (posição na janela, altura).
    Mostrar(i32, i32),
    Redimensionou,
    Redesenhar(u32),
    Resposta(Box<Resposta>),
    Pdf(Result<PathBuf, String>),
    Progresso(String),
}

enum Tarefa {
    Pedido(Pedido),
    Imprimir(String),
}

const LINHA_TOPO: i32 = 40;
const SITUACAO: i32 = 22;
const BARRA: i32 = 16;

struct Topo {
    grupo: Group,
    voltar: Button,
    marca: Frame,
    /// Itens do menu e, por último, Configurações e Sair.
    itens: Vec<(&'static str, Button)>,
}

fn botao_topo(rotulo: &str) -> Button {
    let mut b = Button::new(0, 0, 10, LINHA_TOPO, None);
    b.set_label(&literal(rotulo));
    b.set_label_color(Color::White);
    b.set_label_size(14);
    b.set_frame(FrameType::FlatBox);
    b.set_down_frame(FrameType::FlatBox);
    b.set_color(AZUL);
    b.set_selection_color(AZUL_ESCURO);
    b.clear_visible_focus();
    b.draw(|b| {
        // O item atual é o de fundo escuro; ganha também um traço amarelo.
        if b.color() == AZUL_ESCURO {
            draw::set_draw_color(Color::from_hex(0xffd166));
            draw::draw_rectf(b.x(), b.y() + b.h() - 4, b.w(), 4);
        }
    });
    b
}

impl Topo {
    fn new(tx: Sender<Msg>, largura_: i32) -> Self {
        let mut grupo = Group::new(0, 0, largura_, LINHA_TOPO, None);
        grupo.set_frame(FrameType::FlatBox);
        grupo.set_color(AZUL);
        let mut voltar = botao_topo("‹");
        voltar.set_label_size(22);
        voltar.set_tooltip("Voltar (Alt+seta para a esquerda)");
        voltar.set_callback(move |_| tx.send(Msg::Voltar));
        let mut marca = Frame::new(0, 0, 90, LINHA_TOPO, "SicsOpen");
        marca.set_label_color(Color::White);
        marca.set_label_font(Font::HelveticaBold);
        marca.set_label_size(17);
        let mut itens = Vec::new();
        let extras = [("/config", "Configurações", '0'), ("/sair", "Sair", 'q')];
        for (url, nome, tecla) in MENU.into_iter().chain(extras) {
            let mut b = botao_topo(nome);
            b.set_shortcut(Shortcut::Alt | tecla);
            b.set_tooltip(&format!("Alt+{}", tecla.to_ascii_uppercase()));
            b.set_callback(move |_| tx.send(Msg::Acionar(Destino::Abrir(url.into()))));
            itens.push((url, b));
        }
        grupo.end();
        grupo.make_resizable(false);
        Topo { grupo, voltar, marca, itens }
    }

    /// Posiciona em uma ou mais linhas; devolve a altura (0 se escondido).
    fn posicionar(&mut self, w: i32, visivel: bool, atual: &str) -> i32 {
        if !visivel {
            self.grupo.hide();
            self.grupo.resize(0, 0, w, 0);
            return 0;
        }
        self.grupo.show();
        let larguras: Vec<i32> = self.itens.iter().map(|(_, b)| largura(&b.label(), false, 14) as i32 + 20).collect();
        let fixos = 36 + 96;
        let sobra = w - larguras.iter().sum::<i32>() - fixos;
        // Numa janela estreita o nome do programa cede o lugar.
        let com_marca = sobra >= 0;
        let mut x = if com_marca { fixos } else { 36 };
        let mut y = 0;
        let n = self.itens.len();
        let direita: i32 = larguras[n - 2..].iter().sum();
        let mut lugares = Vec::with_capacity(n);
        for (i, bw) in larguras.iter().enumerate() {
            if i == n - 2 {
                if x + direita > w {
                    y += LINHA_TOPO;
                }
                x = w - direita;
            } else if i < n - 2 && x + bw > w {
                x = 0;
                y += LINHA_TOPO;
            }
            lugares.push((x, y, *bw));
            x += bw;
        }
        let altura = y + LINHA_TOPO;
        self.grupo.resize(0, 0, w, altura);
        self.voltar.resize(0, 0, 36, LINHA_TOPO);
        if com_marca {
            self.marca.show();
        } else {
            self.marca.hide();
        }
        self.marca.resize(36, 0, 96, LINHA_TOPO);
        for ((url, b), (x, y, bw)) in self.itens.iter_mut().zip(lugares) {
            b.resize(x, y, bw, LINHA_TOPO);
            b.set_color(if *url == atual { AZUL_ESCURO } else { AZUL });
        }
        self.grupo.redraw();
        altura
    }
}

struct Ui {
    tx: Sender<Msg>,
    tarefas: mpsc::Sender<Tarefa>,
    janela: Window,
    topo: Topo,
    rolagem: Scroll,
    situacao: Frame,
    pagina: Option<Group>,
    altura_conteudo: Rc<Cell<i32>>,
    tela: Tela,
    leituras: Vec<Leitura>,
    /// Endereço da última tela que se pode pedir de novo.
    url: String,
    historico: Vec<String>,
    navegavel: bool,
    ocupado: bool,
    enviou: bool,
    largura_desenhada: i32,
    geracao: u32,
}

impl Ui {
    fn informar(&mut self, s: &str) {
        self.situacao.set_label(&literal(s));
        self.situacao.redraw();
    }

    fn pedir(&mut self, t: Tarefa) {
        self.ocupado = true;
        self.enviou = matches!(&t, Tarefa::Pedido(p) if p.post);
        self.janela.set_cursor(Cursor::Wait);
        self.informar("Trabalhando…");
        // A linha do banco só morre junto com o programa.
        let _ = self.tarefas.send(t);
    }

    fn livre(&mut self) {
        self.ocupado = false;
        self.janela.set_cursor(Cursor::Default);
    }

    fn arrumar(&mut self) {
        let (w, h) = (self.janela.w(), self.janela.h());
        let topo = self.topo.posicionar(w, self.tela.usuario.is_some(), self.tela.menu);
        self.rolagem.resize(0, topo, w, h - topo - SITUACAO);
        self.situacao.resize(0, h - SITUACAO, w, SITUACAO);
    }

    fn desenhar(&mut self, manter_rolagem: bool, focar: bool) {
        let (px, py) = (self.rolagem.xposition(), self.rolagem.yposition());
        if let Some(velha) = self.pagina.take() {
            self.leituras.clear();
            self.rolagem.remove(&velha);
            app::delete_widget(velha);
        }
        self.arrumar();
        self.rolagem.scroll_to(0, 0);
        let (rx, ry, rw, rh) = (self.rolagem.x(), self.rolagem.y(), self.rolagem.w(), self.rolagem.h());
        let disponivel = rw - BARRA;
        let util = if self.tela.estreita { 420 } else { (disponivel - 36).min(1300) };
        let x = rx + (disponivel - util) / 2;
        let y = ry + if self.tela.estreita { rh / 10 } else { 14 };

        self.rolagem.begin();
        let mut grupo = Group::new(rx, ry, disponivel, 10, None);
        // Onde o cursor descansa quando não há campo a preencher: assim Enter ou
        // espaço nunca acionam um botão que a pessoa não escolheu.
        let mut descanso = Widget::new(rx, ry, 1, 1, None);
        descanso.handle(|_, ev| matches!(ev, Event::Focus | Event::Unfocus));
        let mut d = Desenho::new(self.tx);
        let mut h = 0;
        if let Some((bom, m)) = &self.tela.aviso {
            let trechos = [sicsopen_nucleo::vista::t(m.as_str())];
            h += d.aviso(if *bom { Cor::Ok } else { Cor::Ruim }, &trechos, x, y, util) + 12;
        }
        h += d.blocos(&self.tela.blocos, x, y + h, util);
        grupo.end();
        // Sem isto o grupo esticaria os filhos ao crescer.
        grupo.make_resizable(false);
        let altura = y - ry + h + 30;
        grupo.resize(rx, ry, disponivel, altura);
        self.altura_conteudo.set(altura);
        self.rolagem.end();
        self.pagina = Some(grupo);
        self.leituras = std::mem::take(&mut d.leituras);
        self.largura_desenhada = self.janela.w();

        if manter_rolagem {
            self.rolagem.scroll_to(px, py.min((altura - rh).max(0)));
        }
        let mut foco = d.foco.filter(|_| focar).unwrap_or(descanso);
        let _ = foco.take_focus();
        self.janela.redraw();
    }

    /// Passa para o modelo o que foi digitado, antes de redesenhar.
    fn guardar_digitado(&mut self) {
        let digitado: Vec<(usize, Vec<(String, String)>)> = self.leituras.iter().map(|l| (l.indice, l.valores())).collect();
        let mut i = 0;
        self.tela.mudar(&mut |b| {
            if let Bloco::Formulario(f) = b {
                if let Some((_, v)) = digitado.iter().find(|x| x.0 == i) {
                    for c in &mut f.campos {
                        if let Some((_, x)) = v.iter().find(|x| x.0 == c.nome) {
                            c.valor.clone_from(x);
                        }
                    }
                }
                i += 1;
            }
        });
    }

    /// Refaz a tela sem perder o que foi digitado nem onde estava o cursor.
    fn redesenhar(&mut self) {
        self.guardar_digitado();
        let foco = self.leituras.iter().find_map(|l| l.focado().map(|n| (l.indice, n.to_string())));
        self.desenhar(true, false);
        let Some((i, nome)) = foco else { return };
        let campo = self.leituras.iter().find(|l| l.indice == i).and_then(|l| l.campos.iter().find(|c| c.0 == nome));
        if let Some(mut w) = campo.map(|c| c.2.clone()) {
            let _ = w.take_focus();
        }
    }

    fn enviar(&mut self, i: usize) {
        let destino = self
            .tela
            .todos()
            .into_iter()
            .filter_map(|b| match b {
                Bloco::Formulario(f) => Some((f.acao.clone(), f.post)),
                _ => None,
            })
            .nth(i);
        let (Some((acao, post)), Some(l)) = (destino, self.leituras.iter().find(|l| l.indice == i)) else { return };
        let valores = l.valores();
        let p = if post {
            // O que foi digitado continua na tela se algo falhar no caminho.
            self.guardar_digitado();
            Pedido::enviar(&acao, valores)
        } else {
            let q: Vec<String> =
                valores.iter().filter(|x| !x.1.is_empty()).map(|(k, v)| format!("{}={}", codificar(k), codificar(v))).collect();
            Pedido::abrir(&format!("{acao}?{}", q.join("&")))
        };
        self.pedir(Tarefa::Pedido(p));
    }

    fn voltar(&mut self) {
        if self.tela.usuario.is_none() {
            return;
        }
        // De uma tela de erro volta-se à anterior que funcionou.
        if self.navegavel {
            self.historico.pop();
        }
        let url = self.historico.last().cloned().unwrap_or_else(|| "/".into());
        self.pedir(Tarefa::Pedido(Pedido::abrir(&url)));
    }

    fn receber(&mut self, r: Resposta) {
        self.livre();
        self.informar("");
        let foi_envio = std::mem::take(&mut self.enviou);
        if r.tela.usuario.is_none() {
            self.historico.clear();
        }
        // Quem acabou de entrar começa no campo de busca, mesmo sem mudar de endereço.
        let entrou = self.tela.usuario.is_none() && r.tela.usuario.is_some();
        let mesma = r.navegavel && r.url == self.url && !entrou && self.pagina.is_some();
        self.navegavel = r.navegavel;
        if r.navegavel {
            // Depois de gravar, “voltar” não deve cair no formulário já enviado.
            if foi_envio && self.historico.last() == Some(&self.url) {
                self.historico.pop();
            }
            if let Some(i) = self.historico.iter().position(|u| *u == r.url) {
                self.historico.truncate(i);
            }
            self.historico.push(r.url.clone());
            self.url = r.url;
        }
        self.tela = r.tela;
        self.janela.set_label(&format!("{} — SicsOpen", self.tela.titulo));
        self.desenhar(mesma, !mesma);
    }

    fn abrir_pdf(&mut self, r: Result<PathBuf, String>) {
        self.livre();
        match r {
            Ok(p) => match std::process::Command::new("xdg-open").arg(&p).spawn() {
                Ok(mut filho) => {
                    std::thread::spawn(move || filho.wait());
                    self.informar(&format!("PDF aberto no leitor; imprima por lá. Arquivo: {}", p.display()));
                }
                Err(_) => self.informar(&format!("Abra para imprimir: {}", p.display())),
            },
            Err(e) => {
                self.informar("");
                dialog::alert_default(&literal(&e));
            }
        }
    }

    fn mostrar(&mut self, y: i32, h: i32) {
        let (topo, alto) = (self.rolagem.y(), self.rolagem.h() - BARRA);
        let (px, py) = (self.rolagem.xposition(), self.rolagem.yposition());
        if y < topo {
            self.rolagem.scroll_to(px, (py - (topo - y) - 10).max(0));
        } else if y + h > topo + alto && h < alto {
            self.rolagem.scroll_to(px, py + (y + h - topo - alto) + 10);
        } else {
            return;
        }
        self.rolagem.redraw();
    }

    fn tratar(&mut self, m: Msg) {
        match m {
            Msg::Resposta(r) => self.receber(*r),
            Msg::Pdf(r) => self.abrir_pdf(r),
            Msg::Progresso(s) => self.informar(&format!("Trabalhando… {s}")),
            Msg::Redimensionou => {
                self.arrumar();
                if self.janela.w() != self.largura_desenhada {
                    // Só redesenha quando a mão parar de arrastar a borda.
                    self.geracao += 1;
                    let (tx, g) = (self.tx, self.geracao);
                    app::add_timeout3(0.15, move |_| tx.send(Msg::Redesenhar(g)));
                }
            }
            Msg::Redesenhar(g) => {
                if g == self.geracao {
                    self.redesenhar();
                }
            }
            Msg::Mostrar(y, h) => self.mostrar(y, h),
            // Enquanto uma tarefa anda, outro clique não a repete.
            _ if self.ocupado => {}
            Msg::Acionar(Destino::Abrir(u)) => self.pedir(Tarefa::Pedido(Pedido::abrir(&u))),
            Msg::Acionar(Destino::Enviar(u)) => self.pedir(Tarefa::Pedido(Pedido::enviar(&u, Vec::new()))),
            Msg::Acionar(Destino::Imprimir) => {
                let u = self.url.clone();
                self.pedir(Tarefa::Imprimir(u));
            }
            Msg::Enviar(i) => self.enviar(i),
            Msg::Voltar => self.voltar(),
            Msg::Alternar(i) => {
                self.guardar_digitado();
                let mut n = 0;
                self.tela.mudar(&mut |b| {
                    if let Bloco::Recolhivel { aberto, .. } = b {
                        if n == i {
                            *aberto = !*aberto;
                        }
                        n += 1;
                    }
                });
                self.desenhar(true, false);
            }
        }
    }
}

/// Atende os pedidos, um de cada vez; é a única dona do banco.
fn trabalhar(mut app: App, tarefas: mpsc::Receiver<Tarefa>, tx: Sender<Msg>) {
    app.progresso = Box::new(move |m: &str| tx.send(Msg::Progresso(m.to_string())));
    for t in tarefas {
        let feito = std::panic::catch_unwind(AssertUnwindSafe(|| match &t {
            Tarefa::Pedido(p) => Msg::Resposta(Box::new(app.atender(p))),
            Tarefa::Imprimir(url) => Msg::Pdf(app.imprimir(url).map_err(|e| e.0)),
        }));
        tx.send(feito.unwrap_or_else(|_| {
            let blocos = vec![
                sicsopen_nucleo::vista::titulo("Erro inesperado"),
                sicsopen_nucleo::vista::paragrafo(vec![sicsopen_nucleo::vista::t("Nada foi perdido.")]),
                Bloco::Botoes(vec![sicsopen_nucleo::vista::botao("Voltar ao início", "/")]),
            ];
            let tela = Tela { titulo: "Erro".into(), usuario: app.usuario.clone(), blocos, ..Tela::default() };
            Msg::Resposta(Box::new(Resposta { status: 500, url: "/".into(), navegavel: false, tela }))
        }));
    }
}

/// Cores e fontes: chapado e sem efeitos, que é o mais barato de desenhar.
fn tema() {
    let (r, g, b) = FUNDO.to_rgb();
    app::background(r, g, b);
    app::background2(255, 255, 255);
    let (r, g, b) = TEXTO.to_rgb();
    app::foreground(r, g, b);
    app::set_font_size(15);
    app::set_scrollbar_size(BARRA);
    app::set_visible_focus(true);
}

pub fn abrir(app: App) -> Result<(), String> {
    let a = app::App::default();
    tema();
    let (tx, rx) = app::channel::<Msg>();
    let (tarefas, fila) = mpsc::channel();
    std::thread::spawn(move || trabalhar(app, fila, tx));

    let (_, _, sw, sh) = app::screen_work_area(0);
    // Cabe inteira mesmo nas telas pequenas de netbook.
    let (w, h) = (1180.min(sw - 16), 760.min(sh - 40));
    let mut janela = Window::default().with_size(w, h).with_label("SicsOpen");
    janela.set_xclass("sicsopen");
    janela.set_color(FUNDO);
    let icone = include_bytes!("../icone.rgba");
    janela.set_icon(RgbImage::new(icone, 64, 64, fltk::enums::ColorDepth::Rgba8).ok());
    let mut topo = Topo::new(tx, w);
    topo.grupo.hide();
    let mut rolagem = Scroll::new(0, 0, w, h - SITUACAO, None);
    rolagem.set_frame(FrameType::FlatBox);
    rolagem.set_color(FUNDO);
    // O passo de 16 px do FLTK é lento demais para a roda do mouse.
    let altura_conteudo: Rc<Cell<i32>> = Rc::default();
    let alto = altura_conteudo.clone();
    rolagem.super_handle_first(false);
    rolagem.handle(move |r, ev| {
        if ev != Event::MouseWheel || app::event_dy_value() == 0 {
            return false;
        }
        let fim = (alto.get() - r.h()).max(0);
        r.scroll_to(r.xposition(), (r.yposition() + 64 * app::event_dy_value()).clamp(0, fim));
        r.redraw();
        true
    });
    rolagem.end();
    let mut situacao = Frame::new(0, h - SITUACAO, w, SITUACAO, None);
    situacao.set_frame(FrameType::FlatBox);
    situacao.set_color(FUNDO);
    situacao.set_label_color(FRACO);
    situacao.set_label_size(13);
    situacao.set_align(Align::Left | Align::Inside | Align::Clip);
    janela.end();
    janela.make_resizable(true);
    janela.size_range(760, 480, 0, 0);
    janela = janela.center_screen();
    janela.resize_callback(move |_, _, _, _, _| tx.send(Msg::Redimensionou));
    // Esc volta uma tela; só o botão de fechar encerra o programa.
    janela.set_callback(move |_| {
        if app::event() == Event::Close {
            app::quit();
        } else if app::event_key() == Key::Escape {
            tx.send(Msg::Voltar);
        }
    });
    janela.handle(move |_, ev| {
        let voltar = ev == Event::Shortcut && app::event_key() == Key::Left && app::event_state().contains(Shortcut::Alt);
        if voltar {
            tx.send(Msg::Voltar);
        }
        voltar
    });
    janela.show();

    let mut ui = Ui {
        tx,
        tarefas,
        janela,
        topo,
        rolagem,
        situacao,
        pagina: None,
        altura_conteudo,
        tela: Tela::default(),
        leituras: Vec::new(),
        url: "/".into(),
        historico: Vec::new(),
        navegavel: true,
        ocupado: false,
        enviou: false,
        largura_desenhada: 0,
        geracao: 0,
    };
    ui.pedir(Tarefa::Pedido(Pedido::abrir("/")));

    while a.wait() {
        while let Some(m) = rx.recv() {
            ui.tratar(m);
        }
    }
    Ok(())
}
