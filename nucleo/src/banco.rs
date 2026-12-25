//! Abertura, criação e cópia de segurança do banco SQLite.

use crate::{texto, Res};
use rusqlite::{functions::FunctionFlags, Connection, OpenFlags};
use std::path::Path;

const VERSAO: i64 = 2;

/// Ajustes para PC fraco: WAL evita fsync a cada leitura/escrita; cache de 4 MB.
fn preparar(c: &Connection) -> Res<()> {
    c.execute_batch(
        "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON;
         PRAGMA cache_size=-4096; PRAGMA temp_store=MEMORY; PRAGMA busy_timeout=5000;",
    )?;
    c.set_prepared_statement_cache_capacity(64);
    c.create_scalar_function("normalizar", 1, FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC, |x| {
        Ok(texto::normalizar(x.get_raw(0).as_str().unwrap_or("")))
    })?;
    c.create_scalar_function("codigo", 1, FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC, |x| {
        Ok(texto::codigo(x.get_raw(0).as_str().unwrap_or("")))
    })?;
    Ok(())
}

/// Abre (criando se preciso) o banco do aplicativo.
pub fn abrir(p: &Path) -> Res<Connection> {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
        restringir(d, 0o700);
    }
    let c = Connection::open(p)?;
    restringir(p, 0o600);
    iniciar(&c)?;
    Ok(c)
}

pub fn em_memoria() -> Res<Connection> {
    let c = Connection::open_in_memory()?;
    iniciar(&c)?;
    Ok(c)
}

fn iniciar(c: &Connection) -> Res<()> {
    preparar(c)?;
    let v: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    match v {
        0 => c.execute_batch(&format!("BEGIN;{}PRAGMA user_version={VERSAO};COMMIT;", include_str!("esquema.sql")))?,
        1 => c.execute_batch(&format!("BEGIN;{}PRAGMA user_version=2;COMMIT;", include_str!("migracao_2.sql")))?,
        VERSAO => {}
        _ => return Err(format!("Banco de uma versão mais nova do SicsOpen ({v}). Atualize o programa.").into()),
    }
    Ok(())
}

pub fn abrir_leitura(p: &Path) -> Res<Connection> {
    let c = Connection::open_with_flags(p, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    c.execute_batch("PRAGMA cache_size=-2048;")?;
    Ok(c)
}

/// Dados pessoais: só o dono do computador lê.
pub fn restringir(p: &Path, modo: u32) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(modo));
    }
    #[cfg(not(unix))]
    let _ = (p, modo);
}

/// Cópia íntegra e compacta, mesmo com o banco em uso.
pub fn copiar(c: &Connection, destino: &Path) -> Res<()> {
    if destino.exists() {
        return Err(format!("{} já existe", destino.display()).into());
    }
    c.execute("VACUUM INTO ?1", [destino.to_string_lossy()])?;
    restringir(destino, 0o600);
    Ok(())
}

/// Confere se o arquivo é um backup íntegro do SicsOpen.
pub fn conferir(p: &Path) -> Res<()> {
    let c = Connection::open_with_flags(p, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let ruim = "Este arquivo não é uma cópia de segurança do SicsOpen.";
    let v: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(|_| ruim)?;
    let t: i64 = c
        .query_row("SELECT count(*) FROM sqlite_master WHERE name IN ('clientes','seguros','fontes')", [], |r| r.get(0))
        .map_err(|_| ruim)?;
    if !(1..=VERSAO).contains(&v) || t != 3 {
        return Err(ruim.into());
    }
    let ok: String = c.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if ok != "ok" {
        return Err("A cópia de segurança está corrompida.".into());
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn atualiza_banco_da_versao_1() {
        let c = Connection::open_in_memory().unwrap();
        let v1 = include_str!("esquema.sql").split("-- Cotações").next().unwrap();
        c.execute_batch(&format!("{v1}PRAGMA user_version=1;INSERT INTO clientes(nome,nome_busca) VALUES('Ana','ana');")).unwrap();
        iniciar(&c).unwrap();
        iniciar(&c).unwrap();
        let n: i64 = c.query_row("SELECT (SELECT count(*) FROM clientes)*10+(SELECT count(*) FROM cotacoes)", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 10);
    }
}
