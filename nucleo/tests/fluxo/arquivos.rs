//! Leitura de arquivos do disco: falhas não podem tocar nos dados em uso.

use crate::comum::{foto, um, unir, Falsa, Pasta, Sistema, Sorte};
use sicsopen_nucleo::importar::{importar, localizar, Especie};
use sicsopen_nucleo::legado::dbf;
use std::path::{Path, PathBuf};

/// Monta um `.dbf` com campos de texto (nome, tamanho).
fn montar(campos: &[(&str, u8)], regs: &[&[&str]]) -> Vec<u8> {
    let tam = 1 + campos.iter().map(|c| c.1 as usize).sum::<usize>();
    let mut b = vec![3, 0, 0, 0];
    b.extend((regs.len() as u32).to_le_bytes());
    b.extend(((32 + campos.len() * 32 + 1) as u16).to_le_bytes());
    b.extend((tam as u16).to_le_bytes());
    b.resize(32, 0);
    for (n, l) in campos {
        let mut d = [0u8; 32];
        d[..n.len()].copy_from_slice(n.as_bytes());
        d[11] = b'C';
        d[16] = *l;
        b.extend(d);
    }
    b.push(0x0D);
    for r in regs {
        b.push(b' ');
        for (v, (_, l)) in r.iter().zip(campos) {
            b.extend(format!("{v:<0$}", *l as usize).bytes());
        }
    }
    b
}

fn pasta_azul(raiz: &Path, nome: &str, cliente: &str) -> PathBuf {
    let d = raiz.join(nome);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("CLIENTE.DBF"), montar(&[("NMCLIEN", 20), ("PESSOA", 1)], &[&[cliente, "F"]])).unwrap();
    d
}

#[test]
fn importacao_que_falha_nao_toca_os_dados() {
    let s = Sistema::povoado();
    let dados = s.dados();
    let antes = foto(&s.a.c);
    let origem = Pasta::nova("origem");
    std::fs::create_dir_all(origem.0.join("sem-nada")).unwrap();
    let mut casos: Vec<(PathBuf, &str)> =
        vec![(origem.0.join("nao-existe"), "Pasta não encontrada"), (origem.0.join("sem-nada"), "Nenhum banco do SICS")];
    pasta_azul(&origem.0.join("so-azul"), "AZUL", "ANA");
    casos.push((origem.0.join("so-azul"), "Nenhum banco do SICS"));
    let mut sorte = Sorte(3);
    let mut jet = b"\x00\x01\x00\x00Standard Jet DB\x00".to_vec();
    jet.resize(8192, 0);
    for (nome, conteudo) in [("vazio", Vec::new()), ("lixo", (0..8192).map(|_| sorte.n(256) as u8).collect()), ("cabecalho", jet)] {
        let d = origem.0.join(nome);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("sicsw03.mdb"), conteudo).unwrap();
        casos.push((d, ""));
    }
    for (pasta, aviso) in casos {
        let e = importar(std::slice::from_ref(&pasta), &dados, true, &mut |_| {}).expect_err(&pasta.display().to_string());
        assert!(e.0.contains(aviso), "{}: {e}", pasta.display());
        assert_eq!(foto(&s.a.c), antes, "{}", pasta.display());
        for resto in ["importando.db", "importando-legado.db"] {
            assert!(!dados.join(resto).exists(), "{resto} ficou para trás");
        }
        // Cada tentativa deixa uma cópia prévia, com o segundo no nome: duas no
        // mesmo segundo colidem e a segunda nem chega a olhar a pasta.
        for f in std::fs::read_dir(&dados).unwrap().flatten() {
            if f.file_name().to_string_lossy().starts_with("antes-da-importacao") {
                std::fs::remove_file(f.path()).unwrap();
            }
        }
    }
}

#[test]
fn importar_por_cima_exige_confirmacao() {
    let s = Sistema::povoado();
    let origem = Pasta::nova("origem");
    let e = importar(std::slice::from_ref(&origem.0), &s.dados(), false, &mut |_| {}).unwrap_err();
    assert!(e.0.contains("Já existem dados"), "{e}");
    assert!(!std::fs::read_dir(s.dados()).unwrap().flatten().any(|f| f.file_name().to_string_lossy().starts_with("antes-")));
}

#[test]
fn acha_os_bancos_em_subpastas_e_ignora_copias_identicas() {
    let origem = Pasta::nova("origem");
    pasta_azul(&origem.0, "AZUL-1", "ANA AZUL");
    pasta_azul(&origem.0.join("fundo/mais"), "AZUL-2", "BIA AZUL");
    pasta_azul(&origem.0, "copia-da-1", "ANA AZUL");
    let mut avisos = Vec::new();
    let achadas = localizar(std::slice::from_ref(&origem.0), &mut |m| avisos.push(m.to_string())).unwrap();
    assert_eq!(achadas.len(), 2);
    assert!(achadas.iter().all(|o| o.especie == Especie::Azul));
    assert_eq!(avisos.iter().filter(|a| a.starts_with("cópia idêntica")).count(), 1, "{avisos:?}");
    // Do arquivo em disco até o banco limpo.
    let sics = Falsa::default().com("clientes", &[("cd_cliente", "1"), ("nm_cliente", "ANA AZUL")]);
    let (c, _) = unir(std::iter::once(sics.sics("sics")).chain(achadas).collect());
    assert_eq!(um::<i64>(&c, "SELECT count(*) FROM clientes"), 2);
}

/// Disco com defeito entrega bytes trocados: o leitor recusa ou lê, nunca trava.
#[test]
fn dbf_corrompido_nunca_derruba_o_programa() {
    let pasta = Pasta::nova("dbf");
    let arq = pasta.0.join("x.dbf");
    let bom = montar(&[("NOME", 12), ("CIDADE", 8)], &[&["ANA", "RIO"], &["BIA", "NITEROI"], &["CAIO", "MACAE"]]);
    std::fs::write(&arq, &bom).unwrap();
    assert_eq!(dbf::ler(&arq).unwrap().linhas.len(), 3);
    let mut sorte = Sorte(0xDBF);
    for i in 0..800 {
        let mut b = bom.clone();
        for _ in 0..=sorte.n(6) {
            let onde = sorte.n(b.len() as u64) as usize;
            b[onde] = *sorte.um(&[0x00, 0x0D, 0x2A, 0x7F, 0x80, 0xFF, sorte.0 as u8]);
        }
        if i % 3 == 0 {
            b.truncate(sorte.n(b.len() as u64 + 1) as usize);
        }
        std::fs::write(&arq, &b).unwrap();
        if let Ok(t) = dbf::ler(&arq) {
            assert!(t.linhas.len() <= b.len(), "caso {i}");
        }
    }
    assert!(dbf::ler(&pasta.0.join("nao-existe.dbf")).is_err());
}

#[test]
fn importar_nao_descarta_cadastros_digitados() {
    let s = Sistema::logado();
    s.sql("INSERT INTO contatos(nome) VALUES('Guincho'); INSERT INTO seguradoras(codigo,nome) VALUES('1','Minha')");
    let origem = Pasta::nova("origem");
    let e = importar(std::slice::from_ref(&origem.0), &s.dados(), false, &mut |_| {}).unwrap_err();
    assert!(e.0.contains("Já existem dados"), "a importação seguiria sem pedir confirmação nem copiar: {e}");
}
