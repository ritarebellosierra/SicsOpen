//! Casca do SicsOpen: uma janela que mostra as telas geradas pelo núcleo.
//!
//! Não há front-end separado. A janela pede `sics://localhost/...`, o núcleo
//! responde HTML pronto e o JavaScript fica desligado.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use sicsopen_nucleo::app::App;
use sicsopen_nucleo::http::{Pedido, Resposta, CSP};
use sicsopen_nucleo::{importar, pastas};
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{mpsc, Mutex};
use tauri::http::Response;
use tauri::{Manager, UriSchemeResponder, WebviewUrl, WebviewWindowBuilder};

const AJUDA: &str = "SicsOpen — gestão de corretora de seguros

  sicsopen                                abre o programa
  sicsopen importar [--substituir] PASTA…  traz os bancos do SICS/Azul dessas pastas
  sicsopen redefinir-senha                apaga os usuários; o próximo acesso cria um novo
  sicsopen --versao";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = pastas::dados();
    let r = match args.first().map(String::as_str) {
        None => trancar(&dir).and_then(|t| janela(&dir).map(|_| drop(t))),
        Some("importar") => trancar(&dir).and_then(|_t| cmd_importar(&dir, &args[1..])),
        Some("redefinir-senha") => trancar(&dir).and_then(|_t| cmd_senha(&dir)),
        Some("--versao" | "--version") => {
            println!("SicsOpen {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some("--ajuda" | "--help" | "-h") => {
            println!("{AJUDA}");
            Ok(())
        }
        Some(x) => Err(format!("Comando desconhecido: {x}\n\n{AJUDA}")),
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// Impede dois SicsOpen ao mesmo tempo sobre o mesmo banco.
fn trancar(dir: &Path) -> Result<std::fs::File, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let f = std::fs::File::create(dir.join("sicsopen.lock")).map_err(|e| e.to_string())?;
    f.try_lock().map_err(|_| "O SicsOpen já está aberto.".to_string())?;
    Ok(f)
}

fn cmd_importar(dir: &Path, args: &[String]) -> Result<(), String> {
    let substituir = args.iter().any(|a| a == "--substituir");
    let p: Vec<PathBuf> = args.iter().filter(|a| !a.starts_with("--")).map(PathBuf::from).collect();
    if p.is_empty() {
        return Err(format!("Informe a pasta.\n\n{AJUDA}"));
    }
    let r = importar::importar(&p, dir, substituir, &mut |m| println!("{m}")).map_err(|e| e.0)?;
    println!("\n{:<28}{:>9}{:>8}{:>10}{:>8}", "Banco", "clientes", "novos", "apólices", "novas");
    for (n, c, s, cn, sn) in &r.fontes {
        println!("{n:<28}{c:>9}{cn:>8}{s:>10}{sn:>8}");
    }
    println!(
        "\nTotal: {} clientes, {} apólices; {} linhas de {} tabelas originais.",
        r.clientes, r.seguros, r.linhas_legado, r.tabelas_legado
    );
    Ok(())
}

fn cmd_senha(dir: &Path) -> Result<(), String> {
    let c = sicsopen_nucleo::banco::abrir(&dir.join("sicsopen.db")).map_err(|e| e.0)?;
    c.execute("DELETE FROM usuarios", []).map_err(|e| e.to_string())?;
    println!("Pronto. Ao abrir o SicsOpen, crie um novo usuário e senha.");
    Ok(())
}

fn responder(r: Resposta, para: UriSchemeResponder) {
    let resp = Response::builder()
        .status(r.status)
        .header("Content-Type", r.tipo)
        .header("Content-Security-Policy", CSP)
        .header("X-Content-Type-Options", "nosniff")
        .header("Cache-Control", if r.tipo.starts_with("text/css") { "max-age=3600" } else { "no-store" })
        .body(r.corpo)
        .expect("cabeçalhos fixos e válidos");
    para.respond(resp);
}

fn janela(dir: &Path) -> Result<(), String> {
    // Páginas simples: composição por GPU só gastaria memória num PC fraco.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_COMPOSITING_MODE").is_none() {
        std::env::set_var("WEBKIT_DISABLE_COMPOSITING_MODE", "1");
    }
    let mut app = App::abrir(dir, &pastas::documentos()).map_err(|e| e.0)?;

    // Um único trabalhador é dono do banco; a janela nunca trava esperando.
    let (tx, rx) = mpsc::channel::<(Pedido, UriSchemeResponder)>();
    std::thread::spawn(move || {
        for (p, para) in rx {
            let r = std::panic::catch_unwind(AssertUnwindSafe(|| app.atender(&p))).unwrap_or_else(|_| Resposta {
                status: 500,
                tipo: "text/html; charset=utf-8",
                corpo: "<h1>Erro inesperado</h1><p>Nada foi perdido. <a href=\"/\">Voltar ao início</a></p>".into(),
            });
            responder(r, para);
        }
    });
    let tx = Mutex::new(tx);

    tauri::Builder::default()
        .register_asynchronous_uri_scheme_protocol("sics", move |_, req, para| {
            let u = req.uri();
            let p = Pedido::novo(req.method().as_str(), u.path(), u.query().unwrap_or(""), req.body());
            let _ = tx.lock().unwrap_or_else(|e| e.into_inner()).send((p, para));
        })
        .setup(|app| {
            let h = app.handle().clone();
            WebviewWindowBuilder::new(app, "principal", WebviewUrl::CustomProtocol("sics://localhost/".parse()?))
                .title("SicsOpen")
                .inner_size(1180.0, 760.0)
                .min_inner_size(800.0, 500.0)
                .disable_javascript()
                .on_navigation(move |url| {
                    if url.scheme() != "sics" {
                        return false; // nada de internet dentro do programa
                    }
                    if url.path() == "/imprimir" {
                        let h = h.clone();
                        std::thread::spawn(move || h.get_webview_window("principal").map(|w| w.print()));
                        return false;
                    }
                    true
                })
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .map_err(|e| format!("Não foi possível abrir a janela: {e}"))
}
