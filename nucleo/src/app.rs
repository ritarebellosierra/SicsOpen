//! Estado do aplicativo e roteamento dos pedidos para as telas.

use crate::pedido::Pedido;
use crate::telas::{self, *};
use crate::vista::{botao, entrada, formulario, nota, titulo, Bloco, Cor, Entrada, Tela};
use crate::{auth, banco, pdf, Erro, Res};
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
    /// Recebe o andamento das tarefas demoradas.
    pub progresso: Box<dyn FnMut(&str) + Send>,
}

/// O que uma rota devolve.
pub enum Saida {
    /// Título, item do menu e conteúdo.
    Tela(String, &'static str, Vec<Bloco>),
    /// Mensagem de sucesso e destino.
    Ir(String, String),
    NaoAchei,
}

pub type R = Res<Saida>;

pub fn tela(titulo: impl Into<String>, menu: &'static str, blocos: Vec<Bloco>) -> R {
    Ok(Saida::Tela(titulo.into(), menu, blocos))
}

pub fn ir(msg: impl Into<String>, url: impl Into<String>) -> R {
    Ok(Saida::Ir(msg.into(), url.into()))
}

/// Tela pronta para ser desenhada.
pub struct Resposta {
    /// 200, 404 (não existe) ou 500 (falhou).
    pub status: u16,
    /// Endereço final, já seguidos os redirecionamentos.
    pub url: String,
    /// Pode ser pedida de novo sem gravar nada (entra no “voltar”).
    pub navegavel: bool,
    pub tela: Tela,
}

impl App {
    pub fn abrir(dir: &Path, docs: &Path) -> Res<Self> {
        let c = banco::abrir(&dir.join("sicsopen.db"))?;
        let mut a = App {
            c,
            dir: dir.into(),
            docs: docs.into(),
            usuario: None,
            ultimo: Instant::now(),
            aviso: None,
            hoje: String::new(),
            progresso: Box::new(|_: &str| {}),
        };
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
        let mut p = p.clone();
        // Gravar leva a outra tela; segue até chegar numa que se mostre.
        for _ in 0..4 {
            let saida = self.atualizar_data().and_then(|_| self.rotear(&p));
            let (status, titulo_, menu, blocos) = match saida {
                Ok(Saida::Ir(msg, url)) => {
                    if !msg.is_empty() {
                        self.avisar(true, msg);
                    }
                    p = Pedido::abrir(&url);
                    continue;
                }
                Ok(Saida::Tela(t, menu, blocos)) => (200, t, menu, blocos),
                Ok(Saida::NaoAchei) => {
                    let b = falha("Não encontrado", Cor::Neutra, "Este registro não existe mais ou o endereço mudou.");
                    (404, "Não encontrado".into(), "", b)
                }
                Err(Erro(e)) => (500, "Erro".into(), "", falha("Não foi possível concluir", Cor::Ruim, &e)),
            };
            let porta = self.usuario.is_none();
            let mut t = Tela { titulo: titulo_, menu, usuario: self.usuario.clone(), aviso: self.aviso.take(), blocos, estreita: porta };
            t.completar_acoes(&p.url, &p.caminho);
            return Resposta { status, url: p.url, navegavel: !p.post && status == 200, tela: t };
        }
        let blocos = falha("Não foi possível concluir", Cor::Ruim, "O programa ficou dando voltas entre telas.");
        let t = Tela { titulo: "Erro".into(), usuario: self.usuario.clone(), blocos, ..Tela::default() };
        Resposta { status: 500, url: "/".into(), navegavel: false, tela: t }
    }

    /// Gera o PDF da tela de `url`, por inteiro (sem paginação).
    pub fn imprimir(&mut self, url: &str) -> Res<PathBuf> {
        let mut p = Pedido::abrir(url);
        p.q.definir("imprimir", "1");
        let r = self.atender(&p);
        if r.status != 200 || self.usuario.is_none() {
            return Err("Não há o que imprimir. Entre novamente e repita.".into());
        }
        let d = self.dir.join("impressao");
        std::fs::create_dir_all(&d)?;
        banco::restringir(&d, 0o700);
        // O PDF tem dados pessoais: só o último fica guardado.
        for velho in std::fs::read_dir(&d)?.flatten() {
            let _ = std::fs::remove_file(velho.path());
        }
        let nome: String = crate::texto::normalizar(&r.tela.titulo).replace(' ', "-").chars().take(60).collect();
        let arq = d.join(format!("{}.pdf", if nome.is_empty() { "impressao" } else { &nome }));
        std::fs::write(&arq, pdf::gerar(&r.tela, &crate::texto::fmt_data(&self.hoje)))?;
        banco::restringir(&arq, 0o600);
        Ok(arq)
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
            let senha = format!("Senha (pelo menos {} caracteres)", auth::MINIMO);
            let campos = vec![
                entrada("nome", "Seu nome", p.f.get("nome")).largura(6).foco(true),
                entrada("senha", senha, "").tipo(Entrada::Senha).largura(6),
                entrada("repetida", "Repita a senha", "").tipo(Entrada::Senha).largura(6),
            ];
            let m = vec![
                titulo("Primeiro acesso"),
                nota("Crie seu usuário. A senha protege os dados dos clientes neste computador."),
                formulario("/primeiro-acesso", campos, "Criar e entrar").into(),
            ];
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
        let campos = vec![
            entrada("nome", "Usuário", nome.as_str()).largura(6).foco(nome.is_empty()),
            entrada("senha", "Senha", "").tipo(Entrada::Senha).largura(6).foco(!nome.is_empty()),
        ];
        tela("Entrar", "", vec![titulo("SicsOpen"), formulario("/entrar", campos, "Entrar").into()])
    }
}

fn falha(cabecalho: &str, cor: Cor, mensagem: &str) -> Vec<Bloco> {
    vec![
        titulo(cabecalho),
        Bloco::Aviso { cor, trechos: vec![crate::vista::t(mensagem)] },
        Bloco::Botoes(vec![botao("Voltar ao início", "/")]),
    ]
}
