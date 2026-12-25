//! Procura dados de pessoas em bancos Access e dBase: lista as tabelas com
//! colunas de nome/documento e quantas linhas preenchidas têm. Não mostra dados.
use sicsopen_nucleo::legado::{dbf, Mdb, Tabela};
use std::path::{Path, PathBuf};

const PISTAS: [&str; 17] = [
    "cpf",
    "cgc",
    "cnpj",
    "segnom",
    "nomseg",
    "ppnnom",
    "nmclien",
    "nm_cliente",
    "nomecli",
    "segurado",
    "proponente",
    "nscdat",
    "nasc",
    "placa",
    "chassi",
    "email",
    "endlgd",
];

fn achar(d: &Path, v: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let (p, t) = (e.path(), e.file_type());
        let n = e.file_name().to_string_lossy().to_lowercase();
        match t {
            Ok(t) if t.is_dir() => achar(&p, v),
            Ok(t) if t.is_file() && (n.ends_with(".mdb") || n.ends_with(".dbf")) => v.push(p),
            _ => {}
        }
    }
}

fn relatar(arq: &Path, nome: &str, t: &Tabela) {
    let cols: Vec<&String> = t.colunas.iter().filter(|c| PISTAS.iter().any(|p| c.contains(p))).collect();
    let cheias = t.iter().filter(|l| cols.iter().any(|c| !l.cod(c).is_empty())).count();
    if cheias > 0 {
        println!("{}\t{nome}\t{cheias}\t{}", arq.display(), cols.iter().map(|c| c.as_str()).collect::<Vec<_>>().join(","));
    }
}

fn main() {
    let mut v = Vec::new();
    std::env::args().skip(1).for_each(|a| achar(Path::new(&a), &mut v));
    let (mut tabelas, mut linhas) = (0, 0);
    for p in &v {
        if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("dbf")) {
            match dbf::ler(p) {
                Ok(t) => relatar(p, "-", &t),
                Err(e) => println!("ERRO\t{e}"),
            }
            continue;
        }
        let mut m = match Mdb::abrir(p) {
            Ok(m) => m,
            Err(e) => {
                println!("ERRO\t{e}");
                continue;
            }
        };
        for n in m.tabelas.clone() {
            match m.tabela(&n) {
                Ok(t) => {
                    tabelas += 1;
                    linhas += t.linhas.len();
                    relatar(p, &n, &t);
                }
                Err(e) => println!("ERRO\t{}\t{e}", p.display()),
            }
        }
    }
    println!("{} arquivos, {tabelas} tabelas Access, {linhas} linhas lidas", v.len());
}
