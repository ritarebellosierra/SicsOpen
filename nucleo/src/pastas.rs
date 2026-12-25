//! Onde ficam os dados do programa e os arquivos que o usuário pede para salvar.

use std::path::PathBuf;

fn var(n: &str) -> Option<PathBuf> {
    std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn casa() -> PathBuf {
    var("HOME").or_else(|| var("USERPROFILE")).unwrap_or_else(|| PathBuf::from("."))
}

/// `SICSOPEN_DADOS`, ou `~/.local/share/sicsopen` (`%APPDATA%\sicsopen` no Windows).
pub fn dados() -> PathBuf {
    var("SICSOPEN_DADOS")
        .unwrap_or_else(|| var("XDG_DATA_HOME").or_else(|| var("APPDATA")).unwrap_or_else(|| casa().join(".local/share")).join("sicsopen"))
}

/// Pasta “Documentos/SicsOpen”, no nome que ela tiver no idioma do sistema.
pub fn documentos() -> PathBuf {
    if let Some(d) = var("SICSOPEN_DOCUMENTOS") {
        return d;
    }
    let casa = casa();
    let conf = var("XDG_CONFIG_HOME").unwrap_or_else(|| casa.join(".config")).join("user-dirs.dirs");
    let xdg = std::fs::read_to_string(conf).ok().and_then(|t| ler_xdg(&t, &casa));
    xdg.filter(|p| p.is_dir())
        .or_else(|| ["Documentos", "Documents"].iter().map(|n| casa.join(n)).find(|p| p.is_dir()))
        .unwrap_or(casa)
        .join("SicsOpen")
}

fn ler_xdg(conf: &str, casa: &std::path::Path) -> Option<PathBuf> {
    let v = conf.lines().find_map(|l| l.trim().strip_prefix("XDG_DOCUMENTS_DIR="))?.trim().trim_matches('"');
    Some(match v.strip_prefix("$HOME/") {
        Some(r) => casa.join(r),
        None => PathBuf::from(v),
    })
}

#[cfg(test)]
mod testes {
    #[test]
    fn le_user_dirs() {
        let c = "# x\nXDG_DESKTOP_DIR=\"$HOME/Mesa\"\nXDG_DOCUMENTS_DIR=\"$HOME/Meus Documentos\"\n";
        assert_eq!(super::ler_xdg(c, "/h".as_ref()).unwrap(), std::path::Path::new("/h/Meus Documentos"));
        assert_eq!(super::ler_xdg("", "/h".as_ref()), None);
    }
}
