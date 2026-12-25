//! Estado do aplicativo e roteamento dos pedidos para as telas.

use crate::http::{Pedido, Resposta};
use crate::telas::{self, *};
use crate::{auth, banco, Erro, Res};
use maud::{html, Markup};
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Sessão parada por mais que isto pede a senha de novo.
const INATIVIDADE: Duration = Duration::from_secs(60 * 60);

pub struct App {
    pub c: Connection,
    /// Pasta dos bancos do aplicativo.
    pub dir: PathBuf,
    /// Pasta visível ao usuário para planilhas e cópias.
    pub docs: PathBuf,
    pub usuario: Option<String>,
    ultimo: Instant,
    aviso: Option<(bool, String)>,
    pub hoje: String,
}

/// O que uma tela devolve.
pub enum Saida {
    /// Título, item do menu e conteúdo.
    Tela(String, &'static str, Markup),
    /// Mensagem de sucesso e destino.
    Ir(String, String),
    NaoAchei,
}

pub type R = Res<Saida>;

pub fn tela(titulo: impl Into<String>, menu: &'static str, m: Markup) -> R {
    Ok(Saida::Tela(titulo.into(), menu, m))
}

pub fn ir(msg: impl Into<String>, url: impl Into<String>) -> R {
    Ok(Saida::Ir(msg.into(), url.into()))
}

impl App {
    pub fn abrir(dir: &Path, docs: &Path) -> Res<Self> {
        let c = banco::abrir(&dir.join("sicsopen.db"))?;
        let mut a = App { c, dir: dir.into(), docs: docs.into(), usuario: None, ultimo: Instant::now(), aviso: None, hoje: String::new() };
        a.atualizar_data()?;
        if let Err(e) = a.copia_automatica() {
            a.aviso = Some((false, format!("A cópia de segurança automática falhou. {e}")));
        }
        Ok(a)
    }

    fn atualizar_data(&mut self) -> Res<()> {
        self.hoje = self.c.query_row("SELECT date('now','localtime')", [], |r| r.get(0))?;
        Ok(())
    }

    /// Uma cópia por dia de uso, guardando as sete últimas.
    fn copia_automatica(&self) -> Res<()> {
        let vazio: bool = self.c.query_row("SELECT NOT EXISTS(SELECT 1 FROM clientes)", [], |r| r.get(0))?;
        let d = self.dir.join("copias");
        let p = d.join(format!("auto-{}.db", self.hoje));
        if vazio || p.exists() {
            return Ok(());
        }
        std::fs::create_dir_all(&d)?;
        banco::copiar(&self.c, &p)?;
        let mut v: Vec<PathBuf> = std::fs::read_dir(&d)?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("auto-")))
            .collect();
        v.sort();
        for velha in v.iter().rev().skip(7) {
            std::fs::remove_file(velha)?;
        }
        Ok(())
    }

    pub fn avisar(&mut self, bom: bool, m: impl Into<String>) {
        self.aviso = Some((bom, m.into()));
    }

    pub fn atender(&mut self, p: &Pedido) -> Resposta {
        if p.caminho == "/estilo.css" {
            return Resposta { status: 200, tipo: "text/css; charset=utf-8", corpo: telas::ESTILO.into() };
        }
        let saida = self.atualizar_data().and_then(|_| self.rotear(p));
        let (status, m) = match saida {
            Ok(Saida::Tela(t, menu, m)) => {
                let aviso = self.aviso.take();
                (200, telas::pagina(&t, self.usuario.as_deref(), menu, aviso, m))
            }
            Ok(Saida::Ir(msg, url)) => {
                if !msg.is_empty() {
                    self.avisar(true, msg);
                }
                (200, telas::ir(&url))
            }
            Ok(Saida::NaoAchei) => {
                let m = html! { div class="cartao" { h1 { "Não encontrado" } p { "Este registro não existe mais ou o endereço mudou." } a class="botao" href="/" { "Voltar ao início" } } };
                (404, telas::pagina("Não encontrado", self.usuario.as_deref(), "", None, m))
            }
            Err(Erro(e)) => {
                let m = html! { div class="cartao" { h1 { "Não foi possível concluir" } p class="aviso ruim" { (e) } a class="botao" href="/" { "Voltar ao início" } } };
                (500, telas::pagina("Erro", self.usuario.as_deref(), "", None, m))
            }
        };
        Resposta { status, tipo: "text/html; charset=utf-8", corpo: m.into_string().into_bytes() }
    }

    fn rotear(&mut self, p: &Pedido) -> R {
        if self.usuario.is_some() && self.ultimo.elapsed() > INATIVIDADE {
            self.usuario = None;
            self.avisar(false, "Sessão encerrada por inatividade. Entre novamente.");
        }
        self.ultimo = Instant::now();
        let partes: Vec<&str> = p.caminho.split('/').filter(|s| !s.is_empty()).collect();
        let Some(usuario) = self.usuario.clone() else {
            return self.porta(p, &partes);
        };
        match partes.as_slice() {
            [] => painel::inicio(self),
            ["sair"] => {
                self.usuario = None;
                ir("", "/")
            }
            ["clientes", r @ ..] => clientes::rota(self, p, r),
            ["seguros", r @ ..] => seguros::rota(self, p, r),
            ["parcelas", r @ ..] => financeiro::parcelas(self, p, r),
            ["comissoes", r @ ..] => financeiro::comissoes(self, p, r),
            ["sinistros", r @ ..] => sinistros::rota(self, p, r),
            ["agenda", r @ ..] => agenda::rota(self, p, r),
            ["relatorios", r @ ..] => relatorios::rota(self, p, r),
            ["cadastros", r @ ..] => cadastros::rota(self, p, r),
            ["legado", r @ ..] => telas::legado::rota(self, p, r),
            ["config", r @ ..] => config::rota(self, p, r, &usuario),
            _ => Ok(Saida::NaoAchei),
        }
    }

    /// Antes de entrar: primeiro acesso ou senha.
    fn porta(&mut self, p: &Pedido, partes: &[&str]) -> R {
        if !auth::existe_usuario(&self.c)? {
            if p.post && partes == ["primeiro-acesso"] {
                match auth::criar(&self.c, p.f.get("nome"), p.f.get("senha"), p.f.get("repetida")) {
                    Ok(()) => {
                        self.usuario = Some(p.f.get("nome").to_string());
                        return ir("Tudo pronto. Bem-vindo(a)!", "/");
                    }
                    Err(e) => self.avisar(false, e.0),
                }
            }
            let m = html! {
                form method="post" action="/primeiro-acesso" class="cartao porta" {
                    h1 { "Primeiro acesso" }
                    p { "Crie seu usuário. A senha protege os dados dos clientes neste computador." }
                    p { label for="nome" { "Seu nome" } input id="nome" name="nome" value=(p.f.get("nome")) autofocus; }
                    p { label for="senha" { (format!("Senha (pelo menos {} caracteres)", auth::MINIMO)) } input id="senha" name="senha" type="password"; }
                    p { label for="repetida" { "Repita a senha" } input id="repetida" name="repetida" type="password"; }
                    button class="principal" { "Criar e entrar" }
                }
            };
            return tela("Primeiro acesso", "", m);
        }
        if p.post && partes == ["entrar"] {
            match auth::entrar(&self.c, p.f.get("nome"), p.f.get("senha"))? {
                Some(u) => {
                    self.usuario = Some(u);
                    return ir("", "/");
                }
                None => {
                    std::thread::sleep(Duration::from_millis(500));
                    self.avisar(false, "Usuário ou senha incorretos.");
                }
            }
        }
        // Com um só usuário, o nome já vem preenchido, como no SICS.
        let unico: Option<String> = self.c.query_row("SELECT CASE count(*) WHEN 1 THEN max(nome) END FROM usuarios", [], |r| r.get(0))?;
        let nome = unico.unwrap_or_else(|| p.f.get("nome").to_string());
        let m = html! {
            form method="post" action="/entrar" class="cartao porta" {
                h1 { "SicsOpen" }
                p { label for="nome" { "Usuário" } input id="nome" name="nome" value=(nome) autofocus[nome.is_empty()]; }
                p { label for="senha" { "Senha" } input id="senha" name="senha" type="password" autofocus[!nome.is_empty()]; }
                button class="principal" { "Entrar" }
            }
        };
        tela("Entrar", "", m)
    }
}
