use super::*;
use crate::app::{ir, tela, App, Saida, R};
use crate::http::Pedido;
use crate::{auth, banco, importar, Res};
use std::path::PathBuf;

pub fn rota(a: &mut App, p: &Pedido, r: &[&str], usuario: &str) -> R {
    match r {
        [] => inicio(a, usuario),
        ["senha"] if p.post => {
            match auth::trocar(&a.c, usuario, p.f.get("atual"), p.f.get("nova"), p.f.get("repetida")) {
                Ok(()) => a.avisar(true, "Senha trocada."),
                Err(e) => a.avisar(false, e.0),
            }
            ir("", "/config")
        }
        ["usuarios"] if p.post => {
            match auth::criar(&a.c, p.f.get("nome"), p.f.get("senha"), p.f.get("repetida")) {
                Ok(()) => a.avisar(true, "Usuário criado."),
                Err(e) => a.avisar(false, e.0),
            }
            ir("", "/config")
        }
        ["usuarios", id, "excluir"] if p.post => {
            // Nunca o próprio: sempre sobra alguém que consegue entrar.
            let n = a.c.execute("DELETE FROM usuarios WHERE id=?1 AND nome<>?2", [id, &usuario])?;
            ir(if n > 0 { "Usuário excluído." } else { "" }, "/config")
        }
        ["copia"] if p.post => {
            let destino = PathBuf::from(p.f.get("destino"));
            if !destinos(a).contains(&destino) {
                a.avisar(false, "Destino indisponível. O pendrive ainda está conectado?");
                return ir("", "/config");
            }
            std::fs::create_dir_all(&destino)?;
            let hora: String = a.c.query_row("SELECT strftime('%Y-%m-%d_%H%M%S','now','localtime')", [], |r| r.get(0))?;
            let arq = destino.join(format!("SicsOpen_{hora}.db"));
            banco::copiar(&a.c, &arq)?;
            ir(format!("Cópia salva em {}", arq.display()), "/config")
        }
        ["restaurar"] if p.post => restaurar(a, p),
        ["importar"] => trazer(a, p),
        _ => Ok(Saida::NaoAchei),
    }
}

/// Pasta de documentos e pendrives montados.
fn destinos(a: &App) -> Vec<PathBuf> {
    let mut v = vec![a.docs.clone()];
    if let Some(u) = std::env::var_os("USER") {
        if let Ok(d) = std::fs::read_dir(PathBuf::from("/media").join(u)) {
            v.extend(
                d.flatten().map(|e| e.path()).filter(|p| std::fs::metadata(p).is_ok_and(|m| m.is_dir() && !m.permissions().readonly())),
            );
        }
    }
    v
}

fn copias(a: &App) -> Vec<PathBuf> {
    let mut pastas = destinos(a);
    pastas.push(a.dir.join("copias"));
    pastas.push(a.dir.clone());
    let mut v: Vec<PathBuf> = pastas
        .iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flat_map(|d| d.flatten().map(|e| e.path()))
        .filter(|p| {
            let n = p.file_name().unwrap_or_default().to_string_lossy().to_string();
            n.ends_with(".db") && ["SicsOpen_", "auto-", "antes-"].iter().any(|x| n.starts_with(x))
        })
        .collect();
    v.sort_by_key(|p| std::cmp::Reverse(std::fs::metadata(p).and_then(|m| m.modified()).ok()));
    v.truncate(30);
    v
}

fn inicio(a: &App, usuario: &str) -> R {
    let mut st = a.c.prepare_cached("SELECT id,nome FROM usuarios ORDER BY nome")?;
    let us: Vec<(i64, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let senha = |id: &str, r: &str| html! { p { label for=(id) { (r) } input id=(id) name=(id) type="password"; } };
    let c = copias(a);
    let m = html! {
        h1 { "Configurações" }
        div class="duas" {
            section class="cartao" {
                h2 { "Cópia de segurança" }
                p { "O SicsOpen guarda uma cópia por dia de uso, das últimas sete. Faça também uma cópia num pendrive: ela contém dados dos clientes, guarde com cuidado." }
                form method="post" action="/config/copia" {
                    label for="destino" { "Salvar em" }
                    select id="destino" name="destino" { @for d in destinos(a) { option value=(d.display()) { (d.display()) } } }
                    div class="botoes" { button class="principal" { "Fazer cópia agora" } }
                }
                @if !c.is_empty() {
                    h2 { "Voltar a uma cópia" }
                    form method="post" action="/config/restaurar" {
                        label for="arquivo" { "Cópia" }
                        select id="arquivo" name="arquivo" { @for d in &c { option value=(d.display()) { (d.display()) } } }
                        p { label for="certeza" { "Os dados atuais serão trocados pelos da cópia (e guardados antes). Marque para confirmar:" } input id="certeza" name="certeza" type="checkbox" value="1"; }
                        button class="perigo" { "Restaurar" }
                    }
                }
                h2 { "Dados do SICS antigo" }
                a class="botao" href="/config/importar" { "Trazer dados do SICS" }
            }
            section class="cartao" {
                h2 { "Trocar minha senha (" (usuario) ")" }
                form method="post" action="/config/senha" { (senha("atual", "Senha atual")) (senha("nova", "Nova senha")) (senha("repetida", "Repita a nova senha")) button class="principal" { "Trocar senha" } }
                h2 { "Usuários" }
                @for (i, n) in &us { p { (n) " " @if n != usuario { (acao(&format!("/config/usuarios/{i}/excluir"), "excluir", "pequeno perigo")) } @else { span class="fraco" { "(você)" } } } }
                details { summary { "Adicionar usuário" }
                    form method="post" action="/config/usuarios" {
                        p { label for="nome" { "Nome" } input id="nome" name="nome"; }
                        p { label for="s1" { "Senha" } input id="s1" name="senha" type="password"; }
                        p { label for="s2" { "Repita a senha" } input id="s2" name="repetida" type="password"; }
                        button { "Adicionar" } } }
            }
        }
        p class="fraco" { "SicsOpen " (env!("CARGO_PKG_VERSION")) " · programa livre (MIT) · dados em " (a.dir.display()) }
    };
    tela("Configurações", "/config", m)
}

fn restaurar(a: &mut App, p: &Pedido) -> R {
    let arq = PathBuf::from(p.f.get("arquivo"));
    if p.f.get("certeza") != "1" {
        a.avisar(false, "Marque a confirmação para restaurar.");
        return ir("", "/config");
    }
    if !copias(a).contains(&arq) {
        a.avisar(false, "Cópia não encontrada.");
        return ir("", "/config");
    }
    if let Err(e) = banco::conferir(&arq) {
        a.avisar(false, e.0);
        return ir("", "/config");
    }
    let hora: String = a.c.query_row("SELECT strftime('%Y%m%d-%H%M%S','now','localtime')", [], |r| r.get(0))?;
    banco::copiar(&a.c, &a.dir.join(format!("antes-de-restaurar-{hora}.db")))?;
    trocar_banco(a, |alvo| {
        let tmp = alvo.with_extension("tmp");
        std::fs::copy(&arq, &tmp)?;
        for s in ["-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{s}", alvo.display()));
        }
        std::fs::rename(&tmp, alvo)?;
        Ok(())
    })?;
    if !auth::existe_usuario(&a.c)? {
        a.usuario = None;
    }
    ir("Cópia restaurada.", "/")
}

/// Fecha o banco, executa a troca e reabre — mesmo se a troca falhar.
fn trocar_banco<T>(a: &mut App, f: impl FnOnce(&std::path::Path) -> Res<T>) -> Res<T> {
    let alvo = a.dir.join("sicsopen.db");
    a.c = banco::em_memoria()?;
    let r = f(&alvo);
    a.c = banco::abrir(&alvo)?;
    r
}

fn trazer(a: &mut App, p: &Pedido) -> R {
    let tem: bool = a.c.query_row("SELECT EXISTS(SELECT 1 FROM clientes)", [], |r| r.get(0))?;
    if p.post {
        let pasta = p.f.get("pasta").to_string();
        if pasta.is_empty() {
            a.avisar(false, "Informe a pasta.");
        } else if tem && p.f.get("certeza") != "1" {
            a.avisar(false, "Marque a confirmação: os dados atuais serão substituídos.");
        } else {
            let dir = a.dir.clone();
            match trocar_banco(a, |_| importar::importar(&[PathBuf::from(&pasta)], &dir, true, &mut |_| {})) {
                Ok(r) => return ir(format!("Pronto: {} clientes e {} apólices de {} bancos.", r.clientes, r.seguros, r.fontes.len()), "/"),
                Err(e) => a.avisar(false, e.0),
            }
        }
    }
    let m = html! {
        form method="post" class="cartao" {
            h1 { "Trazer dados do SICS antigo" }
            p { "O SicsOpen procura nessa pasta (e dentro dela) todos os bancos do SICS (sicsw03.mdb), da Azul Seguros e a base de CEP. As versões são unidas: nada que foi apagado com o tempo se perde." }
            p { label for="pasta" { "Pasta" } input id="pasta" name="pasta" value=(p.f.get("pasta")) placeholder="/home/usuario/Documentos/SicsWin" autofocus; }
            @if tem { p { label for="certeza" { "Já existem dados. Eles serão guardados numa cópia e SUBSTITUÍDOS. Marque para confirmar:" } input id="certeza" name="certeza" type="checkbox" value="1"; } }
            p class="fraco" { "Pode levar um minuto. Aguarde a próxima tela." }
            div class="botoes" { button class="principal" { "Trazer dados" } a class="botao" href="/config" { "Cancelar" } }
        }
    };
    tela("Trazer dados do SICS", "/config", m)
}
