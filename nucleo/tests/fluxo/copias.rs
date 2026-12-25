//! Cópias de segurança, restauração, persistência e privacidade dos arquivos.

use crate::comum::{diferencas, foto, invariantes, um, Pasta, Sistema};
use rusqlite::Connection;
use sicsopen_nucleo::app::App;
use sicsopen_nucleo::banco;
use std::path::{Path, PathBuf};

fn arquivos(d: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(d).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    v.sort();
    v
}

fn copiar_agora(s: &mut Sistema) -> PathBuf {
    let destino = s.docs().display().to_string();
    let p = s.enviar("/config/copia", &[("destino", &destino)]);
    assert!(p.texto.contains("Cópia salva"), "{}", p.texto);
    arquivos(&s.docs()).into_iter().find(|a| a.extension().is_some_and(|e| e == "db")).unwrap()
}

#[cfg(unix)]
fn modo(p: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).unwrap().permissions().mode() & 0o777
}

#[test]
fn copia_e_integra_e_completa() {
    let mut s = Sistema::povoado();
    let arq = copiar_agora(&mut s);
    banco::conferir(&arq).unwrap();
    let c = banco::abrir_leitura(&arq).unwrap();
    assert_eq!(foto(&c), foto(&s.a.c));
    assert!(c.execute("DELETE FROM clientes", []).is_err(), "aberta só para leitura");
    assert!(banco::copiar(&s.a.c, &arq).unwrap_err().0.contains("já existe"), "nunca sobrescreve");
}

#[test]
fn copia_so_vai_para_destino_oferecido() {
    let mut s = Sistema::povoado();
    let fora = s.pasta.0.join("fora");
    for destino in [fora.display().to_string(), "/tmp".into(), format!("{}/../fora", s.docs().display())] {
        assert!(s.enviar("/config/copia", &[("destino", &destino)]).texto.contains("Destino indisponível"), "{destino}");
    }
    assert!(!fora.exists());
}

#[test]
fn restaurar_volta_os_dados_e_guarda_o_estado_anterior() {
    let mut s = Sistema::povoado();
    let original = foto(&s.a.c);
    let arq = copiar_agora(&mut s).display().to_string();
    s.sql("DELETE FROM agenda; UPDATE clientes SET email='depois@x.com'");
    let alterado = foto(&s.a.c);

    assert!(s.enviar("/config/restaurar", &[("arquivo", &arq)]).texto.contains("Marque a confirmação"));
    assert_eq!(foto(&s.a.c), alterado);

    assert!(s.enviar("/config/restaurar", &[("arquivo", &arq), ("certeza", "1")]).texto.contains("Cópia restaurada"));
    assert_eq!(diferencas(&original, &foto(&s.a.c), &[]), Vec::<String>::new());
    let antes = arquivos(&s.dados()).into_iter().find(|a| a.to_string_lossy().contains("antes-de-restaurar")).unwrap();
    assert_eq!(foto(&banco::abrir_leitura(&antes).unwrap()), alterado, "dá para desfazer a restauração");
    assert_eq!(invariantes(&s.a.c), Vec::<String>::new());
    assert_eq!(s.a.usuario.as_deref(), Some("teste"));
}

#[test]
fn arquivo_ruim_ou_de_fora_nao_substitui_os_dados() {
    let mut s = Sistema::povoado();
    let boa = copiar_agora(&mut s);
    let bytes = std::fs::read(&boa).unwrap();
    let docs = s.docs();
    let criar = |nome: &str, conteudo: &[u8]| {
        let p = docs.join(format!("SicsOpen_{nome}.db"));
        std::fs::write(&p, conteudo).unwrap();
        p
    };
    let outro_sqlite = docs.join("SicsOpen_outro.db");
    Connection::open(&outro_sqlite).unwrap().execute_batch("CREATE TABLE clientes(x)").unwrap();
    let futura = criar("futura", &bytes);
    Connection::open(&futura).unwrap().execute_batch("PRAGMA user_version=99").unwrap();
    let mut furada = bytes.clone();
    for b in &mut furada[4096..8192] {
        *b = 0xA5;
    }
    let ruins = [
        criar("vazio", b""),
        criar("lixo", &[0x5A; 9000]),
        criar("cortado", &bytes[..bytes.len() / 2]),
        criar("furado", &furada),
        outro_sqlite,
        futura,
    ];
    let fora = s.pasta.0.join("SicsOpen_fora.db");
    std::fs::write(&fora, &bytes).unwrap();
    let antes = foto(&s.a.c);
    for p in ruins.iter().chain([&fora]) {
        let t = s.enviar("/config/restaurar", &[("arquivo", &p.display().to_string()), ("certeza", "1")]).texto;
        assert!(!t.contains("Cópia restaurada"), "{}: aceitou", p.display());
        assert_eq!(diferencas(&antes, &foto(&s.a.c), &[]), Vec::<String>::new(), "{}", p.display());
    }
    assert!(banco::conferir(&docs.join("nao-existe.db")).is_err());
    assert!(!arquivos(&s.dados()).iter().any(|a| a.to_string_lossy().contains("antes-de-restaurar")));
}

#[test]
fn copia_automatica_uma_por_dia_e_so_as_sete_ultimas() {
    let pasta = Pasta::nova("auto");
    let (dados, docs) = (pasta.0.join("dados"), pasta.0.join("docs"));
    let copias = dados.join("copias");
    let a = App::abrir(&dados, &docs).unwrap();
    drop(a);
    assert!(!copias.exists(), "banco vazio não gera cópia");
    let a = App::abrir(&dados, &docs).unwrap();
    a.c.execute("INSERT INTO clientes(nome,nome_busca) VALUES('A','a')", []).unwrap();
    drop(a);
    std::fs::create_dir_all(&copias).unwrap();
    for d in 1..=9 {
        std::fs::write(copias.join(format!("auto-2000-01-0{d}.db")), b"velha").unwrap();
    }
    std::fs::write(copias.join("minha.db"), b"nao mexer").unwrap();
    let a = App::abrir(&dados, &docs).unwrap();
    let hoje = copias.join(format!("auto-{}.db", a.hoje));
    banco::conferir(&hoje).unwrap();
    let nomes: Vec<String> = arquivos(&copias).iter().map(|p| p.file_name().unwrap().to_string_lossy().into()).collect();
    assert_eq!(nomes.iter().filter(|n| n.starts_with("auto-")).count(), 7, "{nomes:?}");
    assert!(nomes.contains(&"auto-2000-01-09.db".to_string()) && !nomes.contains(&"auto-2000-01-03.db".to_string()));
    assert!(nomes.contains(&"minha.db".to_string()));
    a.c.execute("INSERT INTO clientes(nome,nome_busca) VALUES('B','b')", []).unwrap();
    drop(a);
    drop(App::abrir(&dados, &docs).unwrap());
    assert_eq!(um::<i64>(&banco::abrir_leitura(&hoje).unwrap(), "SELECT count(*) FROM clientes"), 1, "no mesmo dia não regrava");
}

#[test]
fn dados_sobrevivem_a_fechar_e_reabrir() {
    let s = Sistema::povoado();
    let antes = foto(&s.a.c);
    let Sistema { a, pasta } = s;
    let (dados, docs) = (pasta.0.join("dados"), pasta.0.join("docs"));
    drop(a);
    let a = App::abrir(&dados, &docs).unwrap();
    assert_eq!(foto(&a.c), antes);
    assert!(a.usuario.is_none(), "reabrir pede a senha de novo");
    assert_eq!(um::<String>(&a.c, "PRAGMA journal_mode"), "wal");
    assert_eq!(um::<i64>(&a.c, "PRAGMA foreign_keys"), 1);
}

#[test]
fn banco_de_versao_mais_nova_e_recusado_sem_perder_nada() {
    let pasta = Pasta::nova("versao");
    let arq = pasta.0.join("sicsopen.db");
    let c = banco::abrir(&arq).unwrap();
    c.execute_batch("INSERT INTO agenda(data,titulo) VALUES('2026-01-01','x'); PRAGMA user_version=99").unwrap();
    drop(c);
    assert!(banco::abrir(&arq).unwrap_err().0.contains("versão mais nova"));
    let c = Connection::open(&arq).unwrap();
    assert_eq!(um::<i64>(&c, "PRAGMA user_version"), 99);
    assert_eq!(um::<i64>(&c, "SELECT count(*) FROM agenda"), 1);
}

#[cfg(unix)]
#[test]
fn todo_arquivo_com_dado_pessoal_e_so_do_dono() {
    let mut s = Sistema::povoado();
    let dados = s.dados();
    drop(App::abrir(&dados, &s.docs()).unwrap()); // cópia automática do dia
    let copia = copiar_agora(&mut s);
    s.enviar("/config/restaurar", &[("arquivo", &copia.display().to_string()), ("certeza", "1")]);
    s.acionar("/relatorios/clientes/planilha");
    s.sql("INSERT INTO agenda(data,titulo) VALUES('2026-01-01','grava no WAL')");
    assert_eq!(modo(&dados), 0o700);
    let mut vistos = 0;
    for p in arquivos(&dados).into_iter().chain(arquivos(&dados.join("copias"))).chain(arquivos(&s.docs())) {
        if p.is_file() {
            assert_eq!(modo(&p) & 0o077, 0, "{} aberto a outros usuários", p.display());
            vistos += 1;
        }
    }
    assert!(vistos >= 5, "banco, cópia automática, cópia manual, antes-de-restaurar e planilha: {vistos}");
}
