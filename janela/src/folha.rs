//! Uma folha desenhada de uma vez só: textos, caixas e áreas clicáveis. É um
//! widget por parágrafo ou tabela (e não um por célula), e só o que está à
//! vista é desenhado.

use crate::ui::Msg;
use fltk::app::{self, Sender};
use fltk::enums::{Color, Cursor, Event, Font, Key};
use fltk::prelude::*;
use fltk::{draw, widget::Widget};
use sicsopen_nucleo::vista::Destino;
use std::cell::Cell;
use std::rc::Rc;

pub enum Item {
    Caixa {
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        fundo: Option<Color>,
        borda: Option<Color>,
    },
    /// Traço horizontal.
    Traco {
        x: i32,
        y: i32,
        w: i32,
        cor: Color,
    },
    /// `y` é a linha de base.
    Texto {
        x: i32,
        y: i32,
        texto: String,
        fonte: Font,
        corpo: i32,
        cor: Color,
    },
}

pub struct Alvo {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub destino: Destino,
}

#[derive(Default)]
pub struct Folha {
    pub itens: Vec<Item>,
    pub alvos: Vec<Alvo>,
}

fn pintar(item: &Item, ox: i32, oy: i32) {
    match item {
        Item::Caixa { x, y, w, h, fundo, borda } => {
            let (x, y) = (ox + x, oy + y);
            if !draw::not_clipped(x, y, *w, *h) {
                return;
            }
            if let Some(c) = fundo {
                draw::set_draw_color(*c);
                draw::draw_rectf(x, y, *w, *h);
            }
            if let Some(c) = borda {
                draw::set_draw_color(*c);
                draw::draw_rect(x, y, *w, *h);
            }
        }
        Item::Traco { x, y, w, cor } => {
            let (x, y) = (ox + x, oy + y);
            if draw::not_clipped(x, y, *w, 1) {
                draw::set_draw_color(*cor);
                draw::draw_line(x, y, x + w - 1, y);
            }
        }
        Item::Texto { x, y, texto, fonte, corpo, cor } => {
            let (x, y) = (ox + x, oy + y);
            // A largura não importa para o recorte vertical, que é o que conta.
            if draw::not_clipped(x, y - *corpo, 4000, *corpo * 2) {
                draw::set_font(*fonte, *corpo);
                draw::set_draw_color(*cor);
                draw::draw_text(texto, x, y);
            }
        }
    }
}

impl Folha {
    pub fn criar(self, x: i32, y: i32, w: i32, h: i32, tx: Sender<Msg>) -> Widget {
        let mut wid = Widget::new(x, y, w, h, None);
        let Folha { itens, alvos } = self;
        let alvos = Rc::new(alvos);
        // Link escolhido pelo teclado e link onde o botão do mouse desceu.
        let escolhido: Rc<Cell<Option<usize>>> = Rc::default();
        let apertado: Rc<Cell<Option<usize>>> = Rc::default();

        let (a, e) = (alvos.clone(), escolhido.clone());
        wid.draw(move |w| {
            let (ox, oy) = (w.x(), w.y());
            draw::push_clip(ox, oy, w.w(), w.h());
            itens.iter().for_each(|i| pintar(i, ox, oy));
            if let Some(alvo) = e.get().and_then(|i| a.get(i)) {
                draw::set_draw_color(Color::from_hex(0xe0a100));
                draw::draw_rect(ox + alvo.x - 2, oy + alvo.y, alvo.w + 4, alvo.h);
                draw::draw_rect(ox + alvo.x - 1, oy + alvo.y + 1, alvo.w + 2, alvo.h - 2);
            }
            draw::pop_clip();
        });

        if alvos.is_empty() {
            return wid;
        }
        wid.handle(move |w, ev| {
            let sob = || {
                let (px, py) = (app::event_x() - w.x(), app::event_y() - w.y());
                alvos.iter().position(|a| px >= a.x && px < a.x + a.w && py >= a.y && py < a.y + a.h)
            };
            let acionar = |i: usize| tx.send(Msg::Acionar(alvos[i].destino.clone()));
            let cursor = |mao: bool| {
                if let Some(mut j) = w.window() {
                    j.set_cursor(if mao { Cursor::Hand } else { Cursor::Default });
                }
            };
            match ev {
                Event::Push => {
                    apertado.set(sob());
                    apertado.get().is_some()
                }
                Event::Released => {
                    if let Some(i) = apertado.take().filter(|i| sob() == Some(*i)) {
                        cursor(false);
                        acionar(i);
                    }
                    true
                }
                Event::Enter | Event::Move => {
                    cursor(sob().is_some());
                    true
                }
                Event::Leave => {
                    cursor(false);
                    true
                }
                Event::Focus => {
                    // Vindo por Shift+Tab ou seta para cima, começa do fim.
                    let fim = matches!(app::event_key(), Key::Up);
                    escolhido.set(Some(if fim { alvos.len() - 1 } else { 0 }));
                    let a = &alvos[escolhido.get().unwrap_or(0)];
                    tx.send(Msg::Mostrar(w.y() + a.y, a.h));
                    w.redraw();
                    true
                }
                Event::Unfocus => {
                    escolhido.set(None);
                    w.redraw();
                    true
                }
                Event::KeyDown => {
                    let Some(i) = escolhido.get() else { return false };
                    let novo = match app::event_key() {
                        Key::Down | Key::Right if i + 1 < alvos.len() => i + 1,
                        Key::Up | Key::Left if i > 0 => i - 1,
                        Key::Enter | Key::KPEnter => {
                            acionar(i);
                            return true;
                        }
                        k if k == Key::from_char(' ') => {
                            acionar(i);
                            return true;
                        }
                        _ => return false,
                    };
                    escolhido.set(Some(novo));
                    tx.send(Msg::Mostrar(w.y() + alvos[novo].y, alvos[novo].h));
                    w.redraw();
                    true
                }
                _ => false,
            }
        });
        wid
    }
}
