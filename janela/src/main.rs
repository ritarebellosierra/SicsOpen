//! Casca do SicsOpen: a janela nativa e os comandos de terminal.
//!
//! Não há navegador, HTML nem JavaScript. O núcleo devolve a tela descrita em
//! blocos e a janela a desenha com FLTK, direto no X11, sem usar a GPU.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod folha;
mod pagina;
mod ui;

use sicsopen_nucleo::app::App;
use sicsopen_nucleo::{importar, pastas};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const AJUDA: &str = "SicsOpen — gestão de corretora de seguros

  sicsopen                                abre o programa
  sicsopen importar [--substituir] PASTA…  traz os bancos do SICS/Azul dessas pastas
  sicsopen redefinir-senha                apaga os usuários; o próximo acesso cria um novo
  sicsopen --versao";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = pastas::dados();
    let r = match args.first().map(String::as_str) {
        None => trancar(&dir).and_then(|t| janela(&dir).map(|_| drop(t))).inspect_err(|e| avisar(e)),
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

/// Quem abre pelo menu não vê o terminal.
fn avisar(e: &str) {
    if std::env::var_os("DISPLAY").is_some() {
        fltk::dialog::alert_default(&pagina::literal(e));
    }
}

/// Impede dois SicsOpen ao mesmo tempo sobre o mesmo banco.
fn trancar(dir: &Path) -> Result<std::fs::File, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let f = std::fs::File::create(dir.join("sicsopen.lock")).map_err(|e| e.to_string())?;
    f.try_lock().map_err(|_| "O SicsOpen já está aberto.".to_string())?;
    Ok(f)
}

/// Acentos por tecla morta (´ + a) dependem de o X saber o idioma do sistema.
/// A composição é a do próprio X: não depende do ibus estar de pé.
#[cfg(target_os = "linux")]
fn preparar_teclado() {
    use std::ffi::{c_char, c_int, CStr};
    extern "C" {
        fn setlocale(categoria: c_int, local: *const c_char) -> *const c_char;
    }
    const LC_CTYPE: c_int = 0;
    std::env::set_var("XMODIFIERS", "@im=none");
    // SAFETY: antes de existir qualquer outra linha de execução; textos constantes.
    unsafe {
        let atual = setlocale(LC_CTYPE, c"".as_ptr());
        if atual.is_null() || matches!(CStr::from_ptr(atual).to_bytes(), b"C" | b"POSIX") {
            setlocale(LC_CTYPE, c"pt_BR.UTF-8".as_ptr());
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn preparar_teclado() {}

fn janela(dir: &Path) -> Result<(), String> {
    if std::env::var_os("DISPLAY").is_none() {
        return Err("Não há ambiente gráfico (DISPLAY) para abrir a janela.".into());
    }
    preparar_teclado();
    ui::abrir(App::abrir(dir, &pastas::documentos()).map_err(|e| e.0)?)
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
