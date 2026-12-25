//! Usuários do SicsOpen. As senhas do programa antigo não são reaproveitadas.

use crate::Res;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use rusqlite::{Connection, OptionalExtension};

pub const MINIMO: usize = 6;

fn cifrar(senha: &str) -> Res<String> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).map_err(|e| format!("Gerador aleatório indisponível: {e}"))?;
    let sal = SaltString::encode_b64(&b).map_err(|e| e.to_string())?;
    Ok(Argon2::default().hash_password(senha.as_bytes(), &sal).map_err(|e| e.to_string())?.to_string())
}

fn confere(senha: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|h| Argon2::default().verify_password(senha.as_bytes(), &h).is_ok())
}

pub fn existe_usuario(c: &Connection) -> Res<bool> {
    Ok(c.query_row("SELECT EXISTS(SELECT 1 FROM usuarios)", [], |r| r.get(0))?)
}

fn validar(senha: &str, repetida: &str) -> Res<()> {
    if senha.chars().count() < MINIMO {
        return Err(format!("A senha precisa ter pelo menos {MINIMO} caracteres.").into());
    }
    if senha != repetida {
        return Err("As duas senhas não são iguais.".into());
    }
    Ok(())
}

pub fn criar(c: &Connection, nome: &str, senha: &str, repetida: &str) -> Res<()> {
    let nome = nome.trim();
    if nome.is_empty() {
        return Err("Informe o nome do usuário.".into());
    }
    validar(senha, repetida)?;
    if c.query_row("SELECT EXISTS(SELECT 1 FROM usuarios WHERE nome=?1)", [nome], |r| r.get(0))? {
        return Err(format!("Já existe um usuário chamado {nome}.").into());
    }
    c.execute("INSERT INTO usuarios(nome,senha) VALUES(?1,?2)", [nome, &cifrar(senha)?])?;
    Ok(())
}

pub fn entrar(c: &Connection, nome: &str, senha: &str) -> Res<Option<String>> {
    let achado: Option<(String, String)> =
        c.query_row("SELECT nome,senha FROM usuarios WHERE nome=?1", [nome.trim()], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    Ok(achado.filter(|(_, h)| confere(senha, h)).map(|x| x.0))
}

pub fn trocar(c: &Connection, nome: &str, atual: &str, nova: &str, repetida: &str) -> Res<()> {
    if entrar(c, nome, atual)?.is_none() {
        return Err("A senha atual não confere.".into());
    }
    validar(nova, repetida)?;
    c.execute("UPDATE usuarios SET senha=?2 WHERE nome=?1", [nome, &cifrar(nova)?])?;
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn ciclo_de_senha() {
        let c = crate::banco::em_memoria().unwrap();
        assert!(!existe_usuario(&c).unwrap());
        assert!(criar(&c, "rita", "123", "123").is_err());
        assert!(criar(&c, "rita", "segredo1", "outra123").is_err());
        criar(&c, "rita", "segredo1", "segredo1").unwrap();
        assert!(criar(&c, "RITA", "segredo1", "segredo1").is_err());
        assert_eq!(entrar(&c, "Rita ", "segredo1").unwrap().as_deref(), Some("rita"));
        assert!(entrar(&c, "rita", "errada").unwrap().is_none());
        assert!(trocar(&c, "rita", "errada", "novasenha", "novasenha").is_err());
        trocar(&c, "rita", "segredo1", "novasenha", "novasenha").unwrap();
        assert!(entrar(&c, "rita", "novasenha").unwrap().is_some());
        let h: String = c.query_row("SELECT senha FROM usuarios", [], |r| r.get(0)).unwrap();
        assert!(h.starts_with("$argon2id$"));
    }
}
