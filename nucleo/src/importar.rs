//! Importação dos bancos legados.
//!
//! O SICS **renumerou** clientes e propostas ao longo dos anos: o código 170 de
//! 2012 não é a mesma pessoa do 170 de 2026. Por isso a união das versões usa
//! identidade real, nunca o código:
//!
//! * cliente  → CPF/CNPJ; na falta, nome (com nascimento quando há conflito);
//! * apólice  → cliente + instante de criação da proposta (`dh_inclusao`) +
//!   sequência — combinação sem nenhuma repetição dentro de cada versão.
//!
//! A versão mais nova manda. As antigas acrescentam o que foi apagado e preenchem
//! campos vazios; valores conflitantes ficam registrados em `divergencias`.
//!
//! São gerados dois arquivos: `sicsopen.db` (modelo limpo, usado no dia a dia) e
//! `legado.db` (todas as tabelas de todas as versões, linha por linha).

use crate::legado::{dbf, Linha, Mdb, Tabela};
use crate::texto::{digitos, documento_legado, normalizar, semelhanca};
use crate::{banco, Res};
use rusqlite::{params, params_from_iter, types::Value as Valor, Connection};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

/// Origem das tabelas de uma versão do SICS (Access de verdade ou dados de teste).
pub trait Fonte {
    fn tabelas(&self) -> Vec<String>;
    fn ler(&mut self, nome: &str) -> Res<Tabela>;
}

impl Fonte for Mdb {
    fn tabelas(&self) -> Vec<String> {
        self.tabelas.clone()
    }
    fn ler(&mut self, nome: &str) -> Res<Tabela> {
        self.tabela(nome)
    }
}

/// Conjunto de arquivos `.dbf` de uma instalação da Azul Seguros.
struct PastaDbf(BTreeMap<String, PathBuf>);

impl Fonte for PastaDbf {
    fn tabelas(&self) -> Vec<String> {
        self.0.keys().cloned().collect()
    }
    fn ler(&mut self, nome: &str) -> Res<Tabela> {
        self.0.get(nome).map_or(Ok(Tabela::default()), |p| dbf::ler(p))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Especie {
    Sics,
    Azul,
    Cep,
}

pub struct Origem {
    pub nome: String,
    pub caminho: String,
    pub especie: Especie,
    /// Data do registro mais recente; define qual versão prevalece.
    pub recente: String,
    pub fonte: Box<dyn Fonte>,
}

/// Tabelas da Azul com dados de clientes (as demais são tarifas e corretores).
const DBF_AZUL: [&str; 6] = ["cliente", "proposta", "itemauto", "garantia", "anexo", "corretor"];

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct Resumo {
    pub fontes: Vec<(String, i64, i64, i64, i64)>,
    pub linhas_legado: i64,
    pub tabelas_legado: i64,
    pub clientes: i64,
    pub seguros: i64,
}

// ------------------------------------------------------------ localização

fn varrer(d: &Path, prof: u8, achados: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(d) else { return };
    for e in rd.flatten() {
        let Ok(t) = e.file_type() else { continue };
        let p = e.path();
        if t.is_dir() && prof > 0 {
            varrer(&p, prof - 1, achados);
        } else if t.is_file() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            if n == "sicsw03.mdb" || n == "sicscep.mdb" || n == "cliente.dbf" {
                achados.push(p);
            }
        }
    }
}

fn dbfs_azul(pasta: &Path) -> Res<BTreeMap<String, PathBuf>> {
    let mut m = BTreeMap::new();
    for e in std::fs::read_dir(pasta)?.flatten() {
        let n = e.file_name().to_string_lossy().to_lowercase();
        if let Some(t) = n.strip_suffix(".dbf").filter(|t| DBF_AZUL.contains(t)) {
            m.insert(t.to_string(), e.path());
        }
    }
    Ok(m)
}

fn mais_recente(f: &mut dyn Fonte, tabelas: &[(&str, &str)]) -> Res<String> {
    let mut m = String::new();
    for (t, c) in tabelas {
        for l in f.ler(t)?.iter() {
            m = m.max(l.data(c));
        }
    }
    Ok(m)
}

/// Procura bancos legados nas pastas, ignora cópias idênticas e bancos-modelo
/// vazios, e devolve da versão mais nova para a mais antiga.
pub fn localizar(pastas: &[PathBuf], log: &mut dyn FnMut(&str)) -> Res<Vec<Origem>> {
    let mut achados = Vec::new();
    for p in pastas {
        if !p.is_dir() {
            return Err(format!("Pasta não encontrada: {}", p.display()).into());
        }
        varrer(p, 6, &mut achados);
    }
    achados.sort();
    let mut vistos = HashSet::new();
    let mut origens = Vec::new();
    for p in achados {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("cliente.dbf")) {
            for q in dbfs_azul(p.parent().unwrap_or(Path::new(".")))?.values() {
                std::fs::read(q)?.hash(&mut h);
            }
        } else {
            std::fs::read(&p)?.hash(&mut h);
        }
        if !vistos.insert(h.finish()) {
            log(&format!("cópia idêntica, ignorada: {}", p.display()));
            continue;
        }
        let nome = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        let caminho = p.display().to_string();
        if nome == "cliente.dbf" {
            let pasta = p.parent().unwrap_or(Path::new("."));
            let mut fonte = PastaDbf(dbfs_azul(pasta)?);
            let recente = mais_recente(&mut fonte, &[("proposta", "dtemiss")])?;
            let rot = pasta.file_name().unwrap_or_default().to_string_lossy().to_string();
            origens.push(Origem { nome: format!("Azul Seguros {rot}"), caminho, especie: Especie::Azul, recente, fonte: Box::new(fonte) });
            continue;
        }
        let mut mdb = Mdb::abrir(&p)?;
        if nome == "sicscep.mdb" {
            origens.push(Origem {
                nome: "Base de CEP".into(),
                caminho,
                especie: Especie::Cep,
                recente: String::new(),
                fonte: Box::new(mdb),
            });
            continue;
        }
        if mdb.tabela("clientes")?.linhas.is_empty() {
            log(&format!("banco-modelo sem clientes, ignorado: {}", p.display()));
            continue;
        }
        let recente = mais_recente(&mut mdb, &[("seguros", "dh_inclusao"), ("clientes", "dh_inclusao"), ("clientes", "dh_alteracao")])?;
        origens.push(Origem {
            nome: format!("SICS até {}", crate::texto::fmt_data(&recente)),
            caminho,
            especie: Especie::Sics,
            recente,
            fonte: Box::new(mdb),
        });
    }
    // Só a base de CEP mais completa interessa: a primeira por ordem de tamanho.
    origens.sort_by(|a, b| (a.especie as u8).cmp(&(b.especie as u8)).then(b.recente.cmp(&a.recente)).then(b.caminho.cmp(&a.caminho)));
    Ok(origens)
}

// ------------------------------------------------------------ importação

/// Há algo digitado ou importado que uma nova importação substituiria?
pub fn tem_dados(c: &Connection) -> Res<bool> {
    let t = ["clientes", "agenda", "contatos", "seguradoras", "ramos", "formas_pagamento"];
    let q = t.map(|t| format!("EXISTS(SELECT 1 FROM {t})")).join(" OR ");
    Ok(c.query_row(&format!("SELECT {q}"), [], |r| r.get(0))?)
}

/// Importa tudo para `dir`, criando `sicsopen.db` e `legado.db`. Se já houver um
/// banco com clientes, só prossegue com `substituir`, guardando cópia do antigo.
pub fn importar(pastas: &[PathBuf], dir: &Path, substituir: bool, log: &mut dyn FnMut(&str)) -> Res<Resumo> {
    let final_ = dir.join("sicsopen.db");
    let mut usuarios: Vec<(String, String, String)> = Vec::new();
    std::fs::create_dir_all(dir)?;
    banco::restringir(dir, 0o700);
    if final_.exists() {
        let c = banco::abrir(&final_)?;
        let tem = tem_dados(&c)?;
        if tem && !substituir {
            return Err("Já existem dados no SicsOpen. A importação os substituiria; confirme a substituição.".into());
        }
        let mut st = c.prepare("SELECT nome,senha,criado_em FROM usuarios")?;
        usuarios = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
        if tem {
            let q: String = c.query_row("SELECT strftime('%Y%m%d-%H%M%S','now','localtime')", [], |r| r.get(0))?;
            let copia = dir.join(format!("antes-da-importacao-{q}.db"));
            banco::copiar(&c, &copia)?;
            log(&format!("cópia do banco anterior: {}", copia.display()));
        }
    }
    let mut origens = localizar(pastas, log)?;
    if !origens.iter().any(|o| o.especie == Especie::Sics) {
        return Err("Nenhum banco do SICS (sicsw03.mdb) com clientes foi encontrado nessa pasta.".into());
    }
    let (novo, novo_leg) = (dir.join("importando.db"), dir.join("importando-legado.db"));
    for p in [&novo, &novo_leg] {
        remover_banco(p)?;
    }
    let resumo = (|| -> Res<Resumo> {
        let c = banco::abrir(&novo)?;
        let l = Connection::open(&novo_leg)?;
        banco::restringir(&novo_leg, 0o600);
        let r = carregar(&c, &l, &mut origens, log)?;
        for (n, s, q) in &usuarios {
            c.execute("INSERT INTO usuarios(nome,senha,criado_em) VALUES(?1,?2,?3)", [n, s, q])?;
        }
        c.execute_batch("PRAGMA optimize; PRAGMA wal_checkpoint(TRUNCATE); PRAGMA journal_mode=DELETE;")?;
        Ok(r)
    })();
    let resumo = match resumo {
        Ok(r) => r,
        Err(e) => {
            // Falhou no meio: o banco em uso continua intocado.
            let _ = remover_banco(&novo);
            let _ = remover_banco(&novo_leg);
            return Err(e);
        }
    };
    remover_banco(&final_)?;
    remover_banco(&dir.join("legado.db"))?;
    std::fs::rename(&novo, &final_)?;
    std::fs::rename(&novo_leg, dir.join("legado.db"))?;
    Ok(resumo)
}

fn remover_banco(p: &Path) -> Res<()> {
    for suf in ["", "-wal", "-shm", "-journal"] {
        let mut s = p.as_os_str().to_owned();
        s.push(suf);
        match std::fs::remove_file(PathBuf::from(s)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    Ok(())
}

/// Carrega as origens (da mais nova para a mais antiga) nos dois bancos.
pub fn carregar(c: &Connection, legado: &Connection, origens: &mut [Origem], log: &mut dyn FnMut(&str)) -> Res<Resumo> {
    let mut r = Resumo::default();
    for o in origens.iter_mut() {
        let crua = std::mem::replace(&mut o.fonte, Box::new(PastaDbf(BTreeMap::new())));
        o.fonte = Box::new(SemCartao(crua));
    }
    let agora: String = c.query_row("SELECT datetime('now','localtime')", [], |r| r.get(0))?;
    for (i, o) in origens.iter().enumerate() {
        c.execute("INSERT INTO fontes(id,nome,caminho,importado_em) VALUES(?1,?2,?3,?4)", params![i as i64 + 1, o.nome, o.caminho, agora])?;
    }
    (r.tabelas_legado, r.linhas_legado) = camada_bruta(legado, origens, log)?;

    let tx = c.unchecked_transaction()?;
    let mut u = Uniao::nova(&tx);
    for o in origens.iter_mut() {
        if o.especie == Especie::Sics {
            u.registrar_nomes(&o.fonte.ler("clientes")?);
        }
    }
    for (i, o) in origens.iter_mut().enumerate() {
        log(&format!("unindo {}", o.nome));
        let id = i as i64 + 1;
        match o.especie {
            Especie::Sics => u.sics(id, o.fonte.as_mut())?,
            Especie::Azul => u.azul(id, o.fonte.as_mut())?,
            Especie::Cep => u.cep(o.fonte.as_mut())?,
        }
    }
    u.acabamento()?;
    drop(u);
    tx.commit()?;
    let mut st = c.prepare("SELECT nome,clientes,seguros,clientes_novos,seguros_novos FROM fontes ORDER BY id")?;
    r.fontes = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<Result<_, _>>()?;
    r.clientes = c.query_row("SELECT count(*) FROM clientes", [], |r| r.get(0))?;
    r.seguros = c.query_row("SELECT count(*) FROM seguros", [], |r| r.get(0))?;
    Ok(r)
}

// ------------------------------------------------------------ camada bruta

/// Senhas do programa antigo não são copiadas para lugar nenhum.
fn sensivel(coluna: &str) -> bool {
    coluna.contains("senha") || coluna.contains("snh")
}

fn aspas(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

/// Número de cartão inteiro não tem uso aqui: ficam só os quatro últimos
/// dígitos, nas colunas próprias e no meio das observações.
struct SemCartao(Box<dyn Fonte>);

impl Fonte for SemCartao {
    fn tabelas(&self) -> Vec<String> {
        self.0.tabelas()
    }
    fn ler(&mut self, nome: &str) -> Res<Tabela> {
        let mut t = self.0.ler(nome)?;
        for (i, col) in t.colunas.iter().enumerate() {
            let (proprio, livre) =
                (col.contains("cartao"), ["obs", "historico", "descom", "titulo", "recado"].iter().any(|x| col.contains(x)));
            if !proprio && !livre {
                continue;
            }
            for l in &mut t.linhas {
                let Some(v) = l.get_mut(i) else { continue };
                let s = crate::legado::texto_de(v);
                let d = digitos(&s);
                if proprio && d.len() >= 12 {
                    *v = Valor::Text(format!("****{}", &d[d.len() - 4..]));
                } else if livre && d.len() >= 14 {
                    let limpo = crate::texto::sem_cartoes(&s);
                    if limpo != s {
                        *v = Valor::Text(limpo);
                    }
                }
            }
        }
        Ok(t)
    }
}

struct HashValor<'a>(&'a Valor);
impl Hash for HashValor<'_> {
    fn hash<H: Hasher>(&self, h: &mut H) {
        match self.0 {
            Valor::Null => 0u8.hash(h),
            Valor::Integer(i) => (1u8, i).hash(h),
            Valor::Real(r) => (2u8, r.to_bits()).hash(h),
            Valor::Text(s) => (3u8, s).hash(h),
            Valor::Blob(b) => (4u8, b).hash(h),
        }
    }
}

/// Copia todas as tabelas de todas as origens. Linhas idênticas em várias
/// versões são gravadas uma vez, com a máscara de origens em `_fontes`.
fn camada_bruta(l: &Connection, origens: &mut [Origem], log: &mut dyn FnMut(&str)) -> Res<(i64, i64)> {
    l.execute_batch(
        "PRAGMA journal_mode=OFF; PRAGMA synchronous=OFF; PRAGMA cache_size=-8192;
         CREATE TABLE _fontes(bit INTEGER PRIMARY KEY, nome TEXT, caminho TEXT);
         CREATE TABLE _tabelas(nome TEXT PRIMARY KEY, linhas INTEGER, colunas INTEGER);",
    )?;
    let mut nomes: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, o) in origens.iter().enumerate() {
        l.execute("INSERT INTO _fontes VALUES(?1,?2,?3)", params![i as i64, o.nome, o.caminho])?;
        for t in o.fonte.tabelas() {
            let t = t.to_lowercase();
            if !sensivel(&t) && !t.starts_with('_') {
                let t = if o.especie == Especie::Azul { format!("azul_{t}") } else { t };
                nomes.entry(t).or_default().push(i);
            }
        }
    }
    log(&format!("copiando {} tabelas legadas", nomes.len()));
    let tx = l.unchecked_transaction()?;
    let mut total = 0;
    for (nome, quais) in &nomes {
        let mut tabs = Vec::new();
        let mut cols: Vec<String> = Vec::new();
        for &i in quais {
            let o = &mut origens[i];
            let t = o.fonte.ler(if o.especie == Especie::Azul { &nome[5..] } else { nome })?;
            for c in &t.colunas {
                if !sensivel(c) && !cols.contains(c) {
                    cols.push(c.clone());
                }
            }
            tabs.push((i, t));
        }
        let mut linhas: Vec<(Vec<Valor>, i64)> = Vec::new();
        let mut indice: HashMap<(u64, u32), usize> = HashMap::new();
        for (i, t) in tabs {
            let pos: Vec<Option<usize>> = cols.iter().map(|c| t.colunas.iter().position(|x| x == c)).collect();
            let mut vezes: HashMap<u64, u32> = HashMap::new();
            for mut linha in t.linhas {
                let v: Vec<Valor> = pos.iter().map(|p| p.map_or(Valor::Null, |p| std::mem::replace(&mut linha[p], Valor::Null))).collect();
                let mut h = std::collections::hash_map::DefaultHasher::new();
                v.iter().for_each(|x| HashValor(x).hash(&mut h));
                let h = h.finish();
                let n = vezes.entry(h).or_default();
                *n += 1;
                match indice.entry((h, *n)) {
                    std::collections::hash_map::Entry::Occupied(e) => linhas[*e.get()].1 |= 1 << i,
                    std::collections::hash_map::Entry::Vacant(e) => {
                        e.insert(linhas.len());
                        linhas.push((v, 1 << i));
                    }
                }
            }
        }
        let defs: Vec<String> = cols.iter().map(|c| aspas(c)).collect();
        tx.execute_batch(&format!("CREATE TABLE {}({}, _fontes INTEGER)", aspas(nome), defs.join(",")))?;
        let marcas = vec!["?"; cols.len() + 1].join(",");
        let mut st = tx.prepare(&format!("INSERT INTO {} VALUES({marcas})", aspas(nome)))?;
        for (v, m) in &linhas {
            st.execute(params_from_iter(v.iter().chain([&Valor::Integer(*m)])))?;
        }
        tx.execute("INSERT INTO _tabelas VALUES(?1,?2,?3)", params![nome, linhas.len() as i64, cols.len() as i64])?;
        total += linhas.len() as i64;
    }
    tx.commit()?;
    Ok((nomes.len() as i64, total))
}

// ------------------------------------------------------------ união

const CAMPOS_CLIENTE: [&str; 18] = [
    "nome",
    "doc",
    "pessoa",
    "nascimento",
    "sexo",
    "estado_civil",
    "profissao",
    "email",
    "contato",
    "rg",
    "rg_orgao",
    "rg_data",
    "cnh",
    "cnh_categoria",
    "cnh_vencimento",
    "obs",
    "criado_em",
    "alterado_em",
];
/// Campos cuja diferença entre versões vale a pena mostrar.
const HISTORICO_CLIENTE: [&str; 11] =
    ["nome", "doc", "nascimento", "estado_civil", "profissao", "email", "contato", "rg", "cnh", "cnh_vencimento", "obs"];

struct ClienteUnido {
    id: i64,
    ident: String,
    valores: Vec<String>,
}

/// Localizações dentro de uma versão: código legado → registro unido.
#[derive(Default)]
struct Mapa {
    clientes: HashMap<String, (i64, String)>,
    seguros: HashMap<(String, i64), (i64, bool)>,
}

struct Uniao<'c> {
    c: &'c Connection,
    clientes: Vec<ClienteUnido>,
    docs_do_nome: HashMap<String, HashSet<String>>,
    seguros: HashMap<(String, String, i64), (i64, Vec<String>)>,
    cadeias: HashMap<(String, String), usize>,
    seguradoras: HashMap<String, i64>,
    lotes: HashSet<(String, String, String)>,
    comissoes: HashSet<(String, String, i64)>,
    agenda: HashSet<(String, String, String)>,
}

fn sem_zeros(s: &str) -> &str {
    s.trim_start_matches('0')
}

fn juntar(partes: &[String], sep: &str) -> String {
    partes.iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(sep)
}

/// `chave → descrição`, com a chave já normalizada pelo chamador.
fn dominio(t: &Tabela, chave: impl Fn(&Linha) -> String, valor: &str) -> HashMap<String, String> {
    t.iter().map(|l| (chave(&l), l.s(valor))).filter(|(_, v)| !v.is_empty()).collect()
}

/// Fabricantes identificáveis pelo início do chassi, para conferir descrições.
fn fabricante(chassi: &str) -> &'static [&'static str] {
    match chassi.get(..3).unwrap_or("") {
        "9BW" | "3VW" | "8AW" => &["volks", "vw"],
        "9BG" | "8AG" | "93C" => &["chev", "gm"],
        "9BD" | "8AP" => &["fiat"],
        "9BF" | "8AF" | "3FA" => &["ford"],
        "93H" => &["honda"],
        "9BR" | "8AJ" => &["toyota"],
        "935" | "8BC" => &["citr"],
        "936" | "8AD" => &["peug"],
        "93Y" | "8A1" => &["renault"],
        "9BH" => &["hyundai"],
        _ => &[],
    }
}

impl<'c> Uniao<'c> {
    fn nova(c: &'c Connection) -> Self {
        Uniao {
            c,
            clientes: Vec::new(),
            docs_do_nome: HashMap::new(),
            seguros: HashMap::new(),
            cadeias: HashMap::new(),
            seguradoras: HashMap::new(),
            lotes: HashSet::new(),
            comissoes: HashSet::new(),
            agenda: HashSet::new(),
        }
    }

    fn registrar_nomes(&mut self, t: &Tabela) {
        for l in t.iter() {
            let d = documento_legado(&l.s("cd_cgc_cpf"), &l.s("fl_pessoa"));
            if !d.is_empty() {
                self.docs_do_nome.entry(normalizar(&l.s("nm_cliente"))).or_default().insert(d);
            }
        }
    }

    /// Identidade estável da pessoa entre versões.
    fn ident(&self, doc: &str, nome: &str) -> String {
        if !doc.is_empty() {
            return format!("d{doc}");
        }
        let n = normalizar(nome);
        match self.docs_do_nome.get(&n) {
            Some(d) if d.len() == 1 => format!("d{}", d.iter().next().unwrap()),
            _ => format!("n{n}"),
        }
    }

    /// Procura o cliente já unido que corresponde a este, se houver.
    fn casar(&self, ident: &str, v: &[String], usados: &HashSet<i64>) -> Option<usize> {
        let nome = normalizar(&v[0]);
        let mut melhor: Option<(f64, usize)> = None;
        for (i, u) in self.clientes.iter().enumerate() {
            if usados.contains(&u.id) {
                continue;
            }
            let s = semelhanca(&normalizar(&u.valores[0]), &nome);
            let mesmo_nasc = !v[3].is_empty() && u.valores[3] == v[3];
            // Sem documento dos dois lados, nascimentos diferentes são homônimos.
            let sem_prova = v[1].is_empty() || u.valores[1].is_empty();
            if sem_prova && !mesmo_nasc && !v[3].is_empty() && !u.valores[3].is_empty() {
                continue;
            }
            let aceita = if u.ident == ident {
                s >= 0.5 || mesmo_nasc
            } else {
                // Documento corrigido entre versões: exige nome e nascimento iguais.
                s == 1.0 && mesmo_nasc
            };
            if aceita && melhor.is_none_or(|(m, _)| s > m) {
                melhor = Some((s, i));
            }
        }
        melhor.map(|x| x.1)
    }

    fn divergencia(&self, ent: &str, id: i64, campo: &str, valor: &str, fonte: i64) -> Res<()> {
        self.c
            .prepare_cached(
                "INSERT INTO divergencias(entidade,registro_id,campo,valor,fonte) SELECT ?1,?2,?3,?4,?5
                 WHERE NOT EXISTS(SELECT 1 FROM divergencias WHERE entidade=?1 AND registro_id=?2 AND campo=?3 AND valor=?4)",
            )?
            .execute(params![ent, id, campo, valor, fonte])?;
        Ok(())
    }

    /// Insere ou completa um cliente; devolve (id, é novo).
    fn cliente(&mut self, fonte: i64, cod: &str, ident: String, v: Vec<String>, usados: &mut HashSet<i64>) -> Res<(i64, bool)> {
        if let Some(i) = self.casar(&ident, &v, usados) {
            let id = self.clientes[i].id;
            for (k, campo) in CAMPOS_CLIENTE.iter().enumerate() {
                let (novo, atual) = (&v[k], self.clientes[i].valores[k].clone());
                if novo.is_empty() || normalizar(novo) == normalizar(&atual) {
                    continue;
                }
                if atual.is_empty() {
                    self.c.prepare_cached(&format!("UPDATE clientes SET {campo}=?1 WHERE id=?2"))?.execute(params![novo, id])?;
                    self.clientes[i].valores[k] = novo.clone();
                } else if HISTORICO_CLIENTE.contains(campo) {
                    self.divergencia("cliente", id, campo, novo, fonte)?;
                }
            }
            usados.insert(id);
            return Ok((id, false));
        }
        let marcas = vec!["?"; CAMPOS_CLIENTE.len() + 3].join(",");
        self.c
            .prepare_cached(&format!("INSERT INTO clientes({},nome_busca,fonte,cod_legado) VALUES({marcas})", CAMPOS_CLIENTE.join(",")))?
            .execute(params_from_iter(v.iter().map(|s| Valor::Text(s.clone())).chain([
                Valor::Text(normalizar(&v[0])),
                Valor::Integer(fonte),
                Valor::Text(cod.into()),
            ])))?;
        let id = self.c.last_insert_rowid();
        self.clientes.push(ClienteUnido { id, ident, valores: v });
        usados.insert(id);
        Ok((id, true))
    }

    fn endereco(&self, cli: i64, fonte: i64, novo: bool, e: [String; 8]) -> Res<()> {
        let [rotulo, log, num, comp, bairro, cidade, uf, cep] = e;
        let cep = if cep.starts_with("00000") { String::new() } else { cep };
        if log.is_empty() && cidade.is_empty() && cep.is_empty() {
            return Ok(());
        }
        // Já existe o mesmo endereço (mesmo CEP/rua e número)?
        let chave = |l: &str, n: &str, c: &str| (normalizar(l), normalizar(n), normalizar(c));
        let mesma_cidade = |a: &str, b: &str| a.is_empty() || b.is_empty() || normalizar(a) == normalizar(b);
        let mut st = self.c.prepare_cached("SELECT logradouro,numero,complemento,cidade FROM enderecos WHERE cliente_id=?1")?;
        let ja = st
            .query_map([cli], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))?
            .flatten()
            .any(|(l, n, c, cid)| chave(&l, &n, &c) == chave(&log, &num, &comp) && mesma_cidade(&cid, &cidade));
        if !ja {
            self.c
                .prepare_cached("INSERT INTO enderecos(cliente_id,rotulo,logradouro,numero,complemento,bairro,cidade,uf,cep,atual,fonte) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)")?
                .execute(params![cli, rotulo, log, num, comp, bairro, cidade, uf, cep, novo, fonte])?;
        }
        Ok(())
    }

    /// O SICS deixava digitar vários números num campo só.
    fn telefone(&self, cli: i64, fonte: i64, novo: bool, ddd: &str, num: &str, rotulo: &str) -> Res<()> {
        let (nums, sobra) = separar_telefones(num);
        let rot = if sobra { juntar(&[rotulo.to_string(), num.trim().to_string()], " · ") } else { rotulo.to_string() };
        nums.iter().try_for_each(|n| self.um_telefone(cli, fonte, novo, ddd, n, &rot))
    }

    fn um_telefone(&self, cli: i64, fonte: i64, novo: bool, ddd: &str, num: &str, rotulo: &str) -> Res<()> {
        let (mut ddd, mut d) = (sem_zeros(&digitos(ddd)).to_string(), digitos(num));
        // Número inteiro digitado por engano a partir do campo do DDD.
        if ddd.len() > 2 && (8..=9).contains(&(ddd.len() + d.len())) {
            d.insert_str(0, &ddd);
            ddd.clear();
        }
        if d.len() < 3 || d.bytes().all(|b| b == b'0') {
            return Ok(());
        }
        // Compara pelos 8 últimos dígitos: o nono dígito do celular veio depois.
        let fim = &d[d.len().saturating_sub(8)..];
        let ja: bool = self
            .c
            .prepare_cached("SELECT EXISTS(SELECT 1 FROM telefones WHERE cliente_id=?1 AND numero LIKE '%'||?2)")?
            .query_row(params![cli, fim], |r| r.get(0))?;
        if !ja {
            self.c
                .prepare_cached("INSERT INTO telefones(cliente_id,ddd,numero,rotulo,atual,fonte) VALUES(?1,?2,?3,?4,?5,?6)")?
                .execute(params![cli, ddd, d, rotulo, novo, fonte])?;
        }
        Ok(())
    }

    fn seguradora(&mut self, cod: &str, nome: Option<&str>, fonte: i64) -> Res<Option<i64>> {
        let k = sem_zeros(cod).to_string();
        if k.is_empty() {
            return Ok(None);
        }
        if let Some(id) = self.seguradoras.get(&k) {
            return Ok(Some(*id));
        }
        let nome = nome.filter(|n| !n.is_empty()).map_or_else(|| format!("Seguradora {k}"), String::from);
        self.c.execute("INSERT INTO seguradoras(codigo,nome,fonte) VALUES(?1,?2,?3)", params![format!("{k:0>5}"), nome, fonte])?;
        let id = self.c.last_insert_rowid();
        self.seguradoras.insert(k, id);
        Ok(Some(id))
    }

    fn sics(&mut self, fonte: i64, f: &mut dyn Fonte) -> Res<()> {
        let mut m = Mapa::default();
        let gerais = f.ler("cadgerais")?;
        let geral = |grupo: &str| -> HashMap<String, String> {
            gerais
                .iter()
                .filter(|l| l.s("cadgeraischv") == grupo)
                .map(|l| (l.s("cadgeraisvlr"), l.s("cadgeraisstr")))
                .filter(|x| !x.1.is_empty())
                .collect()
        };
        self.dominios(fonte, f)?;
        self.sics_clientes(fonte, f, &mut m, &geral("PROFISSOES"), &geral("CADBANCOS"), &geral("CADPARENTES"))?;
        self.sics_seguros(fonte, f, &mut m)?;
        self.sics_itens(f, &m, &geral("REATIVIDADES"))?;
        self.sics_financeiro(fonte, f, &m)?;
        self.sics_diversos(fonte, f, &m)
    }

    fn dominios(&mut self, fonte: i64, f: &mut dyn Fonte) -> Res<()> {
        for l in f.ler("seguradoras")?.iter() {
            let antes = self.seguradoras.len();
            let Some(id) = self.seguradora(&l.s("cd_irb"), Some(&l.s("nm_companhia")), fonte)? else { continue };
            if self.seguradoras.len() > antes {
                let tel = juntar(&[l.cod("cd_telefone_1"), l.cod("cd_telefone_2"), l.cod("cd_telefone_3")], " / ");
                let end = juntar(&[l.s("ds_endereco"), l.s("ds_bairro"), l.s("ds_cidade"), l.s("sg_estado")], ", ");
                self.c.execute(
                    "UPDATE seguradoras SET telefone=?1,endereco=?2,obs=?3 WHERE id=?4",
                    params![tel, end, l.s("tx_observacao"), id],
                )?;
            }
        }
        for l in f.ler("ramos")?.iter() {
            self.c.execute("INSERT OR IGNORE INTO ramos(id,nome) VALUES(?1,?2)", params![l.i("cd_ramo"), l.s("ds_ramo")])?;
        }
        for l in f.ler("forma_pagamento")?.iter() {
            self.c.execute(
                "INSERT OR IGNORE INTO formas_pagamento(id,nome) VALUES(?1,?2)",
                params![l.i("fl_forma_pagamento"), l.s("ds_forma_pagamento")],
            )?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn sics_clientes(
        &mut self,
        fonte: i64,
        f: &mut dyn Fonte,
        m: &mut Mapa,
        profissoes: &HashMap<String, String>,
        bancos: &HashMap<String, String>,
        parentes: &HashMap<String, String>,
    ) -> Res<()> {
        let t = f.ler("clientes")?;
        let mut usados = HashSet::new();
        let (mut novos, mut marca_novo) = (0, HashMap::new());
        // Primeiro quem tem documento: evita que um homônimo sem CPF tome o lugar.
        let mut ordem: Vec<Linha> = t.iter().collect();
        ordem.sort_by_key(|l| l.cod("cd_cgc_cpf").is_empty());
        for l in ordem {
            let pessoa = if l.s("fl_pessoa") == "J" { "J" } else { "F" };
            let doc = documento_legado(&l.s("cd_cgc_cpf"), pessoa);
            let pessoa = if doc.len() == 14 { "J" } else { pessoa };
            let fisica = pessoa == "F";
            let civil = match l.s("sg_estado_civil").as_str() {
                "1" | "C" => "C",
                "2" | "S" => "S",
                "3" | "V" => "V",
                "4" | "D" => "D",
                _ => "",
            };
            let cnh = l.cod("cnhnum");
            let v: Vec<String> = vec![
                l.s("nm_cliente"),
                doc.clone(),
                pessoa.into(),
                l.data("dt_nascimento"),
                if fisica { l.s("sg_sexo") } else { String::new() },
                if fisica { civil.into() } else { String::new() },
                profissoes.get(&l.cod("codatvprof")).cloned().unwrap_or_else(|| l.s("ds_profissao")),
                l.s("email").to_lowercase(),
                l.s("contato"),
                l.cod("cd_rg"),
                l.s("orgexp"),
                l.data("dtaexp"),
                cnh.clone(),
                if cnh.is_empty() { String::new() } else { l.cod("cnhctg") },
                l.data("dt_venc_cnh"),
                l.s("tx_observacao"),
                l.s("dh_inclusao"),
                l.s("dh_alteracao"),
            ];
            let cod = l.s("cd_cliente");
            let ident = self.ident(&doc, &v[0]);
            let (id, novo) = self.cliente(fonte, &cod, ident.clone(), v, &mut usados)?;
            novos += i64::from(novo);
            marca_novo.insert(id, novo);
            m.clientes.insert(cod, (id, ident));
            let e = [
                "Cadastro".into(),
                l.s("ds_endereco"),
                String::new(),
                String::new(),
                l.s("ds_bairro"),
                l.s("ds_cidade"),
                l.s("sg_estado"),
                cep(&l, "cd_cep", ""),
            ];
            self.endereco(id, fonte, novo, e)?;
        }
        let e = f.ler("enderecos")?;
        for l in e.iter() {
            let Some((id, _)) = m.clientes.get(&l.s("cd_cliente")) else { continue };
            let novo = marca_novo[id];
            let rot = match l.s("empresa") {
                x if x.is_empty() => format!("Endereço {}", l.s("endfld")),
                x => x,
            };
            let log = juntar(&[l.s("endlgdtip"), l.s("endlgd")], " ");
            self.endereco(
                *id,
                fonte,
                novo,
                [rot, log, l.cod("endnum"), l.s("endcmp"), l.s("endbrr"), l.s("endcid"), l.s("endufd"), cep(&l, "endcep", "endcepcmp")],
            )?;
            for n in 1..=5 {
                self.telefone(*id, fonte, novo, &l.s(&format!("telddd{n}")), &l.s(&format!("teltxt{n}")), "")?;
            }
            self.telefone(*id, fonte, novo, &l.s("cd_faxddd"), &l.s("cd_fax"), "Fax")?;
        }
        for l in f.ler("telefones")?.iter() {
            let Some((id, _)) = m.clientes.get(&l.s("cd_cliente")) else { continue };
            let ramal = l.cod("ramal");
            let rot = juntar(&[if ramal.is_empty() { String::new() } else { format!("ramal {ramal}") }, l.s("recado")], " ");
            self.telefone(*id, fonte, marca_novo[id], &l.s("dddnum"), &l.s("teltxt"), &rot)?;
        }
        for l in f.ler("clientes_bancos")?.iter() {
            let Some((id, _)) = m.clientes.get(&l.s("cd_cliente")) else { continue };
            let b = l.cod("banco");
            let nome = bancos.get(&b).map_or(b.clone(), |n| format!("{b} {n}"));
            self.c.execute(
                "INSERT INTO contas(cliente_id,banco,agencia,conta,fonte) SELECT ?1,?2,?3,?4,?5
                 WHERE NOT EXISTS(SELECT 1 FROM contas WHERE cliente_id=?1 AND agencia=?3 AND conta=?4)",
                params![id, nome, l.s("agencia"), l.s("ccorrente"), fonte],
            )?;
        }
        for l in f.ler("clientes_parentes")?.iter() {
            let (Some((a, _)), Some((b, _))) = (m.clientes.get(&l.s("cd_cliente")), m.clientes.get(&l.s("cd_cliente_parente"))) else {
                continue;
            };
            if a != b {
                let tipo = parentes.get(&l.cod("flgagregado")).cloned().unwrap_or_default();
                self.c.execute(
                    "INSERT OR IGNORE INTO vinculos(cliente_id,parente_id,tipo,fonte) VALUES(?1,?2,?3,?4)",
                    params![a, b, tipo, fonte],
                )?;
            }
        }
        self.c.execute("UPDATE fontes SET clientes=?1,clientes_novos=?2 WHERE id=?3", params![t.linhas.len() as i64, novos, fonte])?;
        Ok(())
    }

    fn sics_seguros(&mut self, fonte: i64, f: &mut dyn Fonte, m: &mut Mapa) -> Res<()> {
        const HIST: [&str; 8] = ["apolice", "inicio", "termino", "proposta", "endosso", "qt_parcelas", "seguradora", "forma"];
        let te = f.ler("tipo_endosso")?;
        let por_cia = dominio(&te, |l| format!("{}|{}", l.s("cd_tipo_endosso"), sem_zeros(&l.s("cd_irb"))), "ds_tipo_endosso");
        let geral = dominio(&te, |l| l.s("cd_tipo_endosso"), "ds_tipo_endosso");
        let nao_renovar: HashSet<(String, i64)> =
            f.ler("aplnotrenov")?.iter().map(|l| (l.s("cd_controle_proposta"), l.i("cd_sequencia_endosso"))).collect();
        let t = f.ler("seguros")?;
        let mut novos = 0;
        let mut usados: HashSet<i64> = HashSet::new();
        for l in t.iter() {
            let cod = l.s("cd_cliente");
            let (cli, ident) = match m.clientes.get(&cod) {
                Some(x) => x.clone(),
                None => {
                    // Cliente apagado do cadastro, mas com apólice: não perder.
                    let nome = "CLIENTE NÃO LOCALIZADO NO SICS".to_string();
                    let mut v = vec![String::new(); CAMPOS_CLIENTE.len()];
                    v[0] = nome;
                    v[2] = "F".into();
                    v[15] = format!("O cadastro deste cliente (código {cod}) foi apagado no SICS, mas a apólice permaneceu.");
                    let ident = "orfao".to_string();
                    let (id, _) = self.cliente(fonte, &cod, ident.clone(), v, &mut HashSet::new())?;
                    m.clientes.insert(cod.clone(), (id, ident.clone()));
                    (id, ident)
                }
            };
            let prop = l.s("cd_controle_proposta");
            let seq = l.i("cd_sequencia_endosso");
            let cia = self.seguradora(&l.s("cd_seguradora_atual"), None, fonte)?;
            let cia_ant = self.seguradora(&l.s("cd_seguradora_anterior"), None, fonte)?;
            let (inicio, termino, aviso) = vigencia(&l);
            let emissao = Some(l.data("dt_emissao_apolice")).filter(|d| ano_plausivel(d)).unwrap_or_default();
            let hist = vec![
                l.cod("cd_apolice_atual"),
                inicio.clone(),
                termino.clone(),
                l.cod("cd_proposta"),
                l.cod("cd_endosso"),
                l.s("qt_parcelas"),
                cia.map_or(String::new(), |x| x.to_string()),
                l.s("fl_forma_pagamento"),
            ];
            // Procura também pelo cliente já unido: o CPF pode ter sido corrigido.
            let criado = l.s("dh_inclusao");
            let donos = [ident, format!("#{cli}")];
            let conhecido =
                donos.iter().find_map(|d| self.seguros.get(&(d.clone(), criado.clone(), seq)).filter(|x| !usados.contains(&x.0))).cloned();
            if let Some((id, antigo)) = &conhecido {
                for (k, campo) in HIST.iter().enumerate() {
                    if !hist[k].is_empty() && hist[k] != antigo[k] {
                        let v = match *campo {
                            "seguradora" => self.c.query_row("SELECT nome FROM seguradoras WHERE id=?1", [&hist[k]], |r| r.get(0))?,
                            "forma" => self.c.query_row(
                                "SELECT coalesce((SELECT nome FROM formas_pagamento WHERE id=?1),?1)",
                                [&hist[k]],
                                |r| r.get(0),
                            )?,
                            _ => hist[k].clone(),
                        };
                        self.divergencia("seguro", *id, campo, &v, fonte)?;
                    }
                }
                usados.insert(*id);
                m.seguros.insert((prop, seq), (*id, false));
                continue;
            }
            let achada = donos.iter().find_map(|d| self.cadeias.get(&(d.clone(), criado.clone()))).copied();
            let cadeia = achada.unwrap_or(self.cadeias.len() + 1);
            for d in &donos {
                self.cadeias.entry((d.clone(), criado.clone())).or_insert(cadeia);
            }
            let te = l.cod("cd_tipo_endosso");
            let mov = por_cia
                .get(&format!("{te}|{}", sem_zeros(&l.s("cd_seguradora_atual"))))
                .or_else(|| geral.get(&te))
                .cloned()
                .unwrap_or_default();
            self.c
                .prepare_cached(
                    "INSERT INTO seguros(cliente_id,seguradora_id,ramo_id,tipo,cadeia,sequencia,apolice,apolice_anterior,seguradora_anterior_id,
                     proposta,endosso,movimento,emissao,inicio,termino,susep,forma_id,qt_parcelas,custo_c,adicional_c,iof_pc,desconto_pc,
                     nao_renovar,obs,criado_em,alterado_em,fonte,cod_legado)
                     VALUES(?1,?2,(SELECT id FROM ramos WHERE id=?3),?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,
                     (SELECT id FROM formas_pagamento WHERE id=?17),?18,?19,?20,?21,?22,?23,?24,?25,?26,?27,?28)",
                )?
                .execute(params![
                    cli, cia, l.i("cd_ramo"), l.s("fl_tipo_seguro"), format!("L{cadeia}"), seq, hist[0], l.cod("cd_apolice_anterior"), cia_ant,
                    hist[3], hist[4], mov, emissao, inicio, termino, l.s("cd_susep"), l.i("fl_forma_pagamento"),
                    l.i("qt_parcelas").max(1), l.centavos("vl_custo_apolice"), l.centavos("vl_adicional_fracionamento"), l.f("pc_iof"),
                    l.f("pc_desconto_corretora"), nao_renovar.contains(&(prop.clone(), seq)), juntar(&[l.s("obsrecibo"), aviso], "\n"), criado, l.s("dh_alteracao"),
                    fonte, format!("{prop}/{seq}")
                ])?;
            let id = self.c.last_insert_rowid();
            novos += 1;
            usados.insert(id);
            for d in donos {
                self.seguros.insert((d, criado.clone(), seq), (id, hist.clone()));
            }
            m.seguros.insert((prop, seq), (id, true));
        }
        self.c.execute("UPDATE fontes SET seguros=?1,seguros_novos=?2 WHERE id=?3", params![t.linhas.len() as i64, novos, fonte])?;
        Ok(())
    }

    /// Detalhes pertencem à versão que trouxe a apólice; versões antigas só
    /// completam quando a nova não tem nada daquele tipo.
    fn aceita(&self, m: &Mapa, l: &Linha, tabela: &str, filtro: &str, vazios: &mut HashMap<i64, bool>) -> Res<Option<i64>> {
        let Some((id, novo)) = m.seguros.get(&(l.s("cd_controle_proposta"), l.i("cd_sequencia_endosso"))) else { return Ok(None) };
        if *novo {
            return Ok(Some(*id));
        }
        let vazio = match vazios.get(id) {
            Some(v) => *v,
            None => {
                let tem: bool = self
                    .c
                    .prepare_cached(&format!("SELECT EXISTS(SELECT 1 FROM {tabela} WHERE seguro_id=?1 AND {filtro})"))?
                    .query_row([id], |r| r.get(0))?;
                vazios.insert(*id, !tem);
                !tem
            }
        };
        Ok(vazio.then_some(*id))
    }

    fn detalhe(&self, seg: i64, item: i64, grupo: &str, nome: &str, valor: &str) -> Res<()> {
        self.c.prepare_cached("INSERT INTO detalhes(seguro_id,item,grupo,nome,valor) VALUES(?1,?2,?3,?4,?5)")?.execute(params![
            seg,
            item.max(1),
            grupo,
            nome,
            valor
        ])?;
        Ok(())
    }

    fn sics_itens(&mut self, f: &mut dyn Fonte, m: &Mapa, atividades: &HashMap<String, String>) -> Res<()> {
        // Seguradora e ramo de cada apólice desta versão, para resolver descrições.
        let mut cias: HashMap<(String, i64), (String, String)> = HashMap::new();
        for l in f.ler("seguros")?.iter() {
            cias.insert(
                (l.s("cd_controle_proposta"), l.i("cd_sequencia_endosso")),
                (sem_zeros(&l.s("cd_seguradora_atual")).to_string(), l.s("cd_ramo")),
            );
        }
        let da = |l: &Linha| cias.get(&(l.s("cd_controle_proposta"), l.i("cd_sequencia_endosso"))).cloned().unwrap_or_default();

        // --- automóvel ---
        let autos = f.ler("seguro_auto")?;
        let em_uso: HashSet<String> = autos.iter().map(|l| l.s("vclcod")).collect();
        let mut modelos: HashMap<String, Vec<(String, String)>> = HashMap::new();
        for l in f.ler("ciaveiculos")?.iter() {
            let c = l.s("vclcod");
            if em_uso.contains(&c) {
                modelos.entry(c).or_default().push((sem_zeros(&l.s("vclcia")).to_string(), l.s("vcldes")));
            }
        }
        // O código do veículo é próprio de cada seguradora: só a tabela dela é certa.
        let certo = |l: &Linha| -> Option<&String> {
            let (cia, _) = da(l);
            modelos.get(&l.s("vclcod"))?.iter().find(|x| x.0 == cia).map(|x| &x.1)
        };
        let por_chassi: HashMap<String, String> = autos
            .iter()
            .filter(|l| l.s("cd_chassi_veiculo").len() > 6)
            .filter_map(|l| Some((l.s("cd_chassi_veiculo"), certo(&l)?.clone())))
            .collect();
        let mut vz = HashMap::new();
        for l in autos.iter() {
            let Some(seg) = self.aceita(m, &l, "veiculos", "1", &mut vz)? else { continue };
            let chassi = l.s("cd_chassi_veiculo").to_uppercase();
            let descricao = certo(&l).or_else(|| por_chassi.get(&l.s("cd_chassi_veiculo"))).cloned().unwrap_or_else(|| {
                let fab = fabricante(&chassi);
                let cand = modelos.get(&l.s("vclcod")).map(Vec::as_slice).unwrap_or_default();
                let bate = |d: &str| fab.iter().any(|x| normalizar(d).starts_with(x));
                if let Some(x) = cand.iter().find(|x| bate(&x.1)) {
                    x.1.clone()
                } else if let Some(x) = cand.iter().find(|x| x.0 == "5886").filter(|_| fab.is_empty()) {
                    format!("{} (a confirmar)", x.1)
                } else {
                    "Veículo sem descrição no SICS".into()
                }
            });
            let premio: i64 = ["casco", "acessorios", "rcfdm", "rcfdp", "app", "ass24hs", "vidros", "rcfdmo", "cls"]
                .iter()
                .map(|x| l.centavos(&format!("vl_premio_{x}")))
                .sum();
            self.c
                .prepare_cached(
                    "INSERT INTO veiculos(seguro_id,item,descricao,placa,chassi,renavam,ano_fab,ano_mod,cor,cidade,bonus,is_casco_c,is_dm_c,is_dp_c,
                     is_dmo_c,is_app_morte_c,is_app_inv_c,premio_c,franquia_c,comissao_pc,obs)
                     VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21)",
                )?
                .execute(params![
                    seg, l.i("cd_item").max(1), descricao, l.s("cd_placa_veiculo").to_uppercase().replace(['-', ' '], ""), chassi, l.cod("renavam"),
                    l.i("dt_ano_fabricacao"), l.i("dt_ano_modelo"), l.s("ds_cor_veiculo"), l.s("ds_cidade_habitual"), l.i("classe_bonus"),
                    l.centavos("vl_is_casco"), l.centavos("vl_is_rcfdm"), l.centavos("vl_is_rcfdp"), l.centavos("vl_is_rcfdmo"),
                    l.centavos("vl_is_app_mor"), l.centavos("vl_is_app_inv"), premio, l.centavos("vl_franquia_obrigatoria"),
                    l.f("pc_comissao_casco"), l.s("tx_observacao")
                ])?;
        }
        let ta = dominio(&f.ler("tipo_acessorio")?, |l| format!("{}|{}", l.s("cd_tipo_acessorio"), l.s("cd_acessorio")), "ds_acessorio");
        vz.clear();
        for l in f.ler("acessorios_auto")?.iter() {
            let Some(seg) = self.aceita(m, &l, "detalhes", "grupo='Acessórios'", &mut vz)? else { continue };
            let nome = match l.s("asstxt") {
                x if x.is_empty() => {
                    ta.get(&format!("{}|{}", l.s("cd_tipo_acessorio"), l.s("cd_acessorio"))).cloned().unwrap_or_else(|| "Acessório".into())
                }
                x => x,
            };
            self.detalhe(seg, l.i("cd_item"), "Acessórios", &nome, &crate::texto::fmt_reais(l.centavos("vl_is_acessorio")))?;
        }
        vz.clear();
        for l in f.ler("seguro_condutor")?.iter() {
            let Some(seg) = self.aceita(m, &l, "detalhes", "grupo='Condutores'", &mut vz)? else { continue };
            let nasc = l.data("dt_nascimento");
            let info = juntar(
                &[
                    if l.cod("cpfnum").is_empty() { String::new() } else { format!("CPF {}", l.s("cpfnum")) },
                    if l.cod("rgnum").is_empty() { String::new() } else { format!("RG {}", l.s("rgnum")) },
                    if nasc.is_empty() { String::new() } else { format!("nasc. {}", crate::texto::fmt_data(&nasc)) },
                ],
                " · ",
            );
            self.detalhe(seg, l.i("cd_item"), "Condutores", &l.s("nome"), &info)?;
        }

        // --- ramos elementares ---
        let mut bens: HashMap<(String, i64), Vec<String>> = HashMap::new();
        for l in f.ler("seguro_re_bens")?.iter() {
            let c = l.s("bemcod");
            bens.entry((l.s("cd_controle_proposta"), l.i("cd_sequencia_endosso"))).or_default().push(c);
        }
        vz.clear();
        for l in f.ler("seguro_re")?.iter() {
            let Some(seg) = self.aceita(m, &l, "riscos", "1", &mut vz)? else { continue };
            let b = bens.get(&(l.s("cd_controle_proposta"), l.i("cd_sequencia_endosso"))).map(|v| v.join(", ")).unwrap_or_default();
            self.c.execute(
                "INSERT INTO riscos(seguro_id,item,local,atividade,bens,obs) VALUES(?1,?2,?3,?4,?5,?6)",
                params![
                    seg,
                    l.i("cd_item").max(1),
                    l.s("local_risco"),
                    atividades.get(&l.cod("ramatvcod")).cloned().unwrap_or_default(),
                    b,
                    l.s("obs")
                ],
            )?;
        }
        let mut cob: HashMap<String, String> = HashMap::new();
        for l in f.ler("tipo_cobertura_re")?.iter() {
            cob.entry(format!("|{}|{}|", l.s("cd_ramo"), l.s("cd_cob"))).or_insert_with(|| l.s("cob_des"));
        }
        for l in f.ler("tipo_cobertura_re2")?.iter() {
            let k = format!("{}|{}|{}|", sem_zeros(&l.s("cb_irb")), l.s("cd_ramo"), l.s("cd_cob"));
            cob.insert(format!("{k}{}", l.s("tipo_cad")), l.s("cob_des"));
            cob.entry(k).or_insert_with(|| l.s("cob_des"));
        }
        vz.clear();
        for l in f.ler("seguro_re_coberturas")?.iter() {
            let Some(seg) = self.aceita(m, &l, "coberturas", "1", &mut vz)? else { continue };
            let (cia, _) = da(&l);
            let k = format!("|{}|{}|", l.s("cd_ramo"), l.s("cd_cob"));
            let d = cob
                .get(&format!("{cia}{k}{}", l.s("tipo_cad")))
                .or_else(|| cob.get(&format!("{cia}{k}")))
                .or_else(|| cob.get(&k))
                .cloned()
                .unwrap_or_else(|| format!("Cobertura {}", l.s("cd_cob")));
            self.c
                .prepare_cached("INSERT INTO coberturas(seguro_id,item,descricao,is_c,premio_c,franquia) VALUES(?1,?2,?3,?4,?5,?6)")?
                .execute(params![seg, l.i("cd_item").max(1), d, l.centavos("cd_is"), l.centavos("cd_premio"), l.cod("cd_frq")])?;
        }

        // --- demais ramos: poucos registros, guardados como pares nome/valor ---
        for (t, grupo) in [
            ("seguro_re_clsbenef", "Beneficiários"),
            ("seguro_re_clspartdecla", "Declarações"),
            ("seguro_outros", "Dados do seguro"),
            ("seguro_vida", "Vida"),
        ] {
            vz.clear();
            for l in f.ler(t)?.iter() {
                let Some(seg) = self.aceita(m, &l, "detalhes", &format!("grupo='{grupo}'"), &mut vz)? else { continue };
                for (c, v) in l.pares() {
                    if !c.starts_with("cd_") && !v.is_empty() && v != "0" {
                        self.detalhe(seg, l.i("cd_item"), grupo, rotulo_legado(&c), &v)?;
                    }
                }
            }
        }
        let tc = f.ler("tipo_clausula")?;
        let cls = dominio(&tc, |l| format!("{}|{}", sem_zeros(&l.s("cd_irb")), l.s("cd_clausula")), "ds_clausula");
        for t in ["seguro_clausulas", "clausulas"] {
            vz.clear();
            for l in f.ler(t)?.iter() {
                let grupo = if t == "clausulas" { "Cláusulas" } else { "Cláusulas particulares" };
                let Some(seg) = self.aceita(m, &l, "detalhes", &format!("grupo='{grupo}'"), &mut vz)? else { continue };
                let c = l.s("cd_clausula");
                let nome = match cls.get(&format!("{}|{c}", da(&l).0)) {
                    Some(d) => format!("{c} — {d}"),
                    None => c,
                };
                let v = l.centavos("clsvlr");
                let txt = juntar(&[l.s("clstxt"), if v == 0 { String::new() } else { crate::texto::fmt_reais(v) }], " · ");
                self.detalhe(seg, l.i("cd_item"), grupo, &nome, &txt)?;
            }
        }

        // --- questionário de risco ---
        let quest =
            dominio(&f.ler("questao")?, |l| format!("{}|{}|{}", sem_zeros(&l.s("cia")), l.s("cd_ramo"), l.s("cd_questao")), "ds_questao");
        let resp = dominio(
            &f.ler("tipo_resp_questao")?,
            |l| format!("{}|{}|{}|{}", sem_zeros(&l.s("cia")), l.s("cd_ramo"), l.s("cd_questao"), l.s("cd_resposta")),
            "ds_resposta",
        );
        vz.clear();
        for l in f.ler("seguro_questao")?.iter() {
            let Some(seg) = self.aceita(m, &l, "detalhes", "grupo='Questionário'", &mut vz)? else { continue };
            let (cia, ramo) = da(&l);
            let k = format!("{cia}|{ramo}|{}", l.s("cd_questao"));
            let pergunta = quest.get(&k).cloned().unwrap_or_else(|| format!("Questão {}", l.s("cd_questao")));
            let bruta = l.s("ds_resposta");
            let resposta = if l.s("flgtipresp") == "T" {
                bruta
            } else {
                let cods: Vec<&str> = bruta.split(';').map(str::trim).filter(|x| !x.is_empty()).collect();
                if cods.is_empty() {
                    resp.get(&format!("{k}|{}", l.s("cd_resp"))).cloned().unwrap_or_default()
                } else {
                    cods.iter().map(|c| resp.get(&format!("{k}|{c}")).map_or(*c, String::as_str)).collect::<Vec<_>>().join("; ")
                }
            };
            if !resposta.is_empty() {
                self.detalhe(seg, l.i("cd_item"), "Questionário", &pergunta, &resposta)?;
            }
        }
        Ok(())
    }

    fn sics_financeiro(&mut self, fonte: i64, f: &mut dyn Fonte, m: &Mapa) -> Res<()> {
        // `cheques` são as parcelas do segurado; `parcelas`, as comissões previstas
        // e recebidas. Ambas se encontram pelo número da parcela.
        let mut vz = HashMap::new();
        for l in f.ler("cheques")?.iter() {
            let Some(seg) = self.aceita(m, &l, "parcelas", "1", &mut vz)? else { continue };
            let meio = match l.i("flgpgt") {
                1 => "À vista/cheque",
                2 => "Débito em conta",
                3 => "Cartão",
                4 => "Carnê",
                6 => "Boleto",
                7 => "Restituição",
                _ => "",
            };
            let rot = |t: &str, v: String| if v.is_empty() { v } else { format!("{t} {v}") };
            let cartao = l.cod("cd_cartao");
            let fim = cartao.get(cartao.len().saturating_sub(4)..).unwrap_or("").to_string();
            let doc = juntar(
                &[
                    rot("banco", l.cod("cd_banco")),
                    rot("ag.", l.cod("cd_agencia")),
                    rot("conta", l.cod("cd_conta")),
                    rot("cheque", l.cod("cd_cheque")),
                    rot("cartão final", fim),
                ],
                ", ",
            );
            self.c
                .prepare_cached("INSERT OR IGNORE INTO parcelas(seguro_id,numero,vencimento,valor_c,meio,documento,situacao_legado) VALUES(?1,?2,?3,?4,?5,?6,?7)")?
                .execute(params![seg, l.i("cd_sequencia_parcela"), l.data("dt_cheque"), l.centavos("vl_cheque"), meio, doc, l.s("parstatus")])?;
        }
        for l in f.ler("parcelas")?.iter() {
            let Some(seg) = self.aceita(m, &l, "parcelas", "1", &mut vz)? else { continue };
            self.c
                .prepare_cached(
                    "INSERT INTO parcelas(seguro_id,numero,vencimento,valor_c,comissao_prevista_c,comissao_recebida_c,comissao_em,situacao_legado)
                     VALUES(?1,?2,?3,?4,?5,?6,?7,'')
                     ON CONFLICT(seguro_id,numero) DO UPDATE SET
                       comissao_prevista_c=CASE WHEN comissao_prevista_c=0 THEN excluded.comissao_prevista_c ELSE comissao_prevista_c END,
                       comissao_recebida_c=CASE WHEN comissao_recebida_c=0 THEN excluded.comissao_recebida_c ELSE comissao_recebida_c END,
                       comissao_em=CASE WHEN comissao_em='' THEN excluded.comissao_em ELSE comissao_em END,
                       valor_c=CASE WHEN valor_c=0 THEN excluded.valor_c ELSE valor_c END",
                )?
                .execute(params![
                    seg, l.i("nr_parcela"), l.data("dt_vencimento"), l.centavos("vl_parcela"), l.centavos("vl_comissao_a_receber"),
                    l.centavos("vl_comissao_recebido"), l.data("dt_pagamento")
                ])?;
        }
        for l in f.ler("comissoes_capa")?.iter() {
            let k = (sem_zeros(&l.s("cd_seguradora")).to_string(), l.s("cd_numero_lote"), l.data("dt_baixa"));
            if !self.lotes.insert(k.clone()) {
                continue;
            }
            let cia = self.seguradora(&k.0, None, fonte)?;
            self.c.execute(
                "INSERT INTO lotes_comissao(seguradora_id,lote,data,bruto_c,ir_c,iss_c,liquido_c,ajuste_c,fonte) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                params![cia, k.1, k.2, l.centavos("vlrcomissbruta"), l.centavos("vlrirf"), l.centavos("vlriss"), l.centavos("vlrcomissliq"), l.centavos("vlrdebcred"), fonte],
            )?;
        }
        for l in f.ler("comissoes")?.iter() {
            let k = (sem_zeros(&l.s("cd_seguradora")).to_string(), l.s("cd_numero_lote"), l.i("cd_item_lote"));
            if !self.comissoes.insert(k.clone()) {
                continue;
            }
            let cia = self.seguradora(&k.0, None, fonte)?;
            self.c
                .prepare_cached(
                    "INSERT INTO comissoes(seguradora_id,data,lote,item,documento,tipo_documento,parcela,segurado,historico,premio_c,percentual,valor_c,fonte)
                     VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
                )?
                .execute(params![
                    cia, l.data("dt_baixa"), k.1, k.2, l.cod("cd_documento"), l.s("fl_tipo_documento"), l.i("nr_parcela"), l.s("segnom"), l.s("historico"),
                    l.centavos("vlprmcomiss"), l.f("percomiss"), l.centavos("vl_comissao_credito") - l.centavos("vl_comissao_debito").abs(), fonte
                ])?;
        }
        Ok(())
    }

    fn sics_diversos(&mut self, fonte: i64, f: &mut dyn Fonte, m: &Mapa) -> Res<()> {
        let mut hist: HashMap<(String, i64, i64, String), Vec<String>> = HashMap::new();
        for l in f.ler("sinistros_historico")?.iter() {
            let d = crate::texto::fmt_data(&l.data("dt_historico"));
            hist.entry((l.s("cd_controle_proposta"), l.i("cd_sequencia_endosso"), l.i("cd_item"), l.s("cd_sinistro")))
                .or_default()
                .push(format!("{d}: {}", l.s("ds_historico")));
        }
        for l in f.ler("sinistros")?.iter() {
            let (p, s) = (l.s("cd_controle_proposta"), l.i("cd_sequencia_endosso"));
            let Some((seg, _)) = m.seguros.get(&(p.clone(), s)) else { continue };
            let num = l.s("cd_sinistro");
            let mut h = vec![l.s("ds_historico")];
            h.extend(hist.remove(&(p, s, l.i("cd_item"), num.clone())).unwrap_or_default());
            let aviso = juntar(&[l.cod("numaviso"), l.cod("anoaviso")], "/");
            self.c.execute(
                "INSERT INTO sinistros(seguro_id,item,numero,aviso,aviso_em,ocorrencia,indenizacao,estimado_c,indenizado_c,franquia_c,terceiros,
                 oficina,oficina_telefone,oficina_endereco,situacao,historico,fonte)
                 SELECT ?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17
                 WHERE NOT EXISTS(SELECT 1 FROM sinistros WHERE seguro_id=?1 AND numero=?3 AND ocorrencia=?6)",
                params![
                    seg, l.i("cd_item").max(1), num, aviso, l.data("dt_aviso"), l.data("dt_ocorrencia"), l.data("dt_indenizacao"),
                    l.centavos("vl_sinistro"), l.centavos("vl_indenizado"), l.centavos("vl_franquia"), !l.cod("fl_terceiros").is_empty() && l.s("fl_terceiros") != "N",
                    l.s("ds_oficina"), l.cod("cd_telefone_oficina"), l.s("ds_endereco_oficina"),
                    if l.data("dt_indenizacao").is_empty() { "" } else { "Indenizado" }, juntar(&h, "\n"), fonte
                ],
            )?;
        }
        for l in f.ler("agenda")?.iter() {
            let (data, titulo, desc) = (l.data("dtagenda"), l.s("titulo"), l.s("descom"));
            if data.is_empty() || !self.agenda.insert((data.clone(), titulo.clone(), desc.clone())) {
                continue;
            }
            let h = format!("{:0>4}", l.s("hora"));
            let hora = if h.len() == 4 && h.is_ascii() && h != "0000" { format!("{}:{}", &h[..2], &h[2..]) } else { String::new() };
            let compl = juntar(&[desc, l.s("ds_endereco"), l.s("ds_comple"), l.s("ds_bairro")], "\n");
            // Compromissos do sistema antigo são histórico: entram como concluídos.
            self.c.execute(
                "INSERT INTO agenda(data,hora,titulo,descricao,feito,fonte) VALUES(?1,?2,?3,?4,1,?5)",
                params![data, hora, titulo, compl, fonte],
            )?;
        }
        for l in f.ler("agendatel")?.iter() {
            self.c.execute(
                "INSERT INTO contatos(nome,telefone,fax,email,fonte) SELECT ?1,?2,?3,?4,?5
                 WHERE NOT EXISTS(SELECT 1 FROM contatos WHERE nome=?1 AND telefone=?2)",
                params![l.s("nome"), l.s("teltxt"), l.s("faxtxt"), l.s("email"), fonte],
            )?;
        }
        Ok(())
    }

    /// Clientes do programa de cálculo da Azul Seguros (dBase).
    fn azul(&mut self, fonte: i64, f: &mut dyn Fonte) -> Res<()> {
        let t = f.ler("cliente")?;
        let mut usados = HashSet::new();
        let mut novos = 0;
        let mut por_doc: HashMap<String, i64> = HashMap::new();
        for l in t.iter() {
            let pj = l.s("pessoa") == "J";
            let doc = documento_azul(&l, "cpfcgc", "filial", "digito", pj);
            let nome = l.s("nmclien");
            if nome.is_empty() {
                continue;
            }
            let civil = match l.s("estado").as_str() {
                x @ ("C" | "S" | "V" | "D") => x.to_string(),
                _ => String::new(),
            };
            let mut v = vec![String::new(); CAMPOS_CLIENTE.len()];
            v[0] = nome;
            v[1] = doc.clone();
            v[2] = if pj { "J" } else { "F" }.into();
            v[3] = l.data("dtnasci");
            v[4] = l.s("sexo").chars().filter(|c| "MF".contains(*c)).collect();
            v[5] = civil;
            v[7] = l.s("email").to_lowercase();
            v[9] = l.cod("identidade");
            v[10] = l.s("orgaoid");
            v[11] = l.data("emissaoid");
            v[16] = self.c.query_row("SELECT datetime('now','localtime')", [], |r| r.get(0))?;
            let ident = self.ident(&doc, &v[0]);
            let (id, novo) = self.cliente(fonte, "", ident, v, &mut usados)?;
            novos += i64::from(novo);
            por_doc.insert(doc, id);
            for (p, rot) in [("r", "Residencial"), ("c", "Comercial")] {
                let g = |c: &str| l.s(&format!("{p}{c}"));
                let cep = juntar(&[l.cod(&format!("{p}cep")), l.s(&format!("{p}compcep"))], "");
                let cep = if cep.is_empty() { cep } else { format!("{:0>5}{:0>3}", l.i(&format!("{p}cep")), l.i(&format!("{p}compcep"))) };
                let num = l.cod(&format!("{p}numero"));
                self.endereco(id, fonte, novo, [rot.into(), g("lograd"), num, g("comple"), g("bairro"), g("cidade"), g("estado"), cep])?;
                self.telefone(id, fonte, novo, &g("ddd"), &g("estac"), rot)?;
            }
            self.telefone(id, fonte, novo, &l.s("ddcelclie"), &l.s("celclient"), "Celular")?;
        }
        self.azul_cotacoes(fonte, f, &por_doc)?;
        self.c.execute(
            "UPDATE fontes SET clientes=?1,clientes_novos=?2,seguros=?3 WHERE id=?4",
            params![t.linhas.len() as i64, novos, 0, fonte],
        )?;
        Ok(())
    }

    /// Cotações guardadas no programa da Azul. A mesma se repete em vários meses.
    fn azul_cotacoes(&self, fonte: i64, f: &mut dyn Fonte, por_doc: &HashMap<String, i64>) -> Res<()> {
        let mut carros: HashMap<String, (String, String, String)> = HashMap::new();
        for l in f.ler("itemauto")?.iter() {
            let placa = l.s("nuplaca").to_uppercase().replace(['-', ' '], "");
            carros.entry(l.s("nupropo")).or_insert((l.s("nmmarca"), placa, l.s("nuchass").to_uppercase()));
        }
        for l in f.ler("proposta")?.iter() {
            let doc = documento_azul(&l, "clcpfcgc", "clfilial", "cldigito", l.s("clpessoa") == "J");
            if doc.is_empty() {
                continue;
            }
            // O cliente pode constar só de outro mês ou do próprio SICS.
            let cli = match por_doc.get(&doc) {
                Some(id) => Some(*id),
                None => self.clientes.iter().find(|u| u.valores[1] == doc).map(|u| u.id),
            };
            let Some(cli) = cli else { continue };
            let (veiculo, placa, chassi) = carros.get(&l.s("nupropo")).cloned().unwrap_or_default();
            self.c.execute(
                "INSERT INTO cotacoes(cliente_id,origem,data,inicio,veiculo,placa,chassi,total_c,fonte) SELECT ?1,'Azul Seguros',?2,?3,?4,?5,?6,?7,?8
                 WHERE NOT EXISTS(SELECT 1 FROM cotacoes WHERE cliente_id=?1 AND data=?2 AND inicio=?3 AND veiculo=?4 AND placa=?5 AND total_c=?7)",
                params![cli, l.data("dtemiss"), l.data("dtinvga"), veiculo, placa, chassi, l.centavos("vltotal"), fonte],
            )?;
        }
        Ok(())
    }

    fn cep(&mut self, f: &mut dyn Fonte) -> Res<()> {
        let n: i64 = self.c.query_row("SELECT count(*) FROM localidades", [], |r| r.get(0))?;
        if n > 0 {
            return Ok(());
        }
        let mut st = self.c.prepare("INSERT INTO localidades(nome,busca,uf,cep,tipo) VALUES(?1,?2,?3,?4,?5)")?;
        for (t, nome, cep, uf, tipo) in [
            ("cep_loc", "nome_local", "cep8_local", "uf_local", "Localidade"),
            ("cep_agp", "nome_agp", "cep8_agp", "uf_agp", "Agência postal"),
            ("cep_esp", "nome_esp", "cep8_esp", "uf_esp", "CEP especial"),
        ] {
            for l in f.ler(t)?.iter() {
                let n = l.s(nome);
                if !n.is_empty() {
                    st.execute(params![n, normalizar(&n), l.s(uf), l.s(cep), tipo])?;
                }
            }
        }
        Ok(())
    }

    /// Totais, cancelamentos e ligação das comissões às apólices.
    fn acabamento(&mut self) -> Res<()> {
        self.c.execute_batch(
            "UPDATE parcelas SET vencimento=(SELECT inicio FROM seguros WHERE id=seguro_id) WHERE vencimento='';
             UPDATE seguros SET
               premio_liquido_c=coalesce((SELECT sum(premio_c) FROM veiculos WHERE seguro_id=seguros.id),0)
                               +coalesce((SELECT sum(premio_c) FROM coberturas WHERE seguro_id=seguros.id),0),
               premio_total_c=coalesce((SELECT sum(valor_c) FROM parcelas WHERE seguro_id=seguros.id),0),
               comissao_pc=coalesce((SELECT max(comissao_pc) FROM veiculos WHERE seguro_id=seguros.id),0);
             UPDATE seguros SET cancelado=1 WHERE movimento LIKE 'CANCELAMENTO DE APOLICE%' OR movimento LIKE 'ENDOSSO DE CANCELAMENTO%';
             UPDATE seguros SET cancelado=1 WHERE cancelado=0 AND apolice<>'' AND EXISTS(
               SELECT 1 FROM seguros c WHERE c.cadeia=seguros.cadeia AND c.apolice=seguros.apolice AND c.sequencia>seguros.sequencia AND c.cancelado=1
               AND NOT EXISTS(SELECT 1 FROM seguros r WHERE r.cadeia=c.cadeia AND r.sequencia>c.sequencia AND r.movimento LIKE 'CANCELAMENTO DE ENDOSSO DE CANC%'));",
        )?;
        // Cada comissão vai para a apólice de mesmo número com vigência mais próxima.
        let mut candidatos: HashMap<(i64, char, String), Vec<(String, i64)>> = HashMap::new();
        let mut st =
            self.c.prepare("SELECT id,seguradora_id,inicio,apolice,endosso,proposta FROM seguros WHERE seguradora_id IS NOT NULL")?;
        let mut rs = st.query([])?;
        while let Some(r) = rs.next()? {
            for (k, tipo) in [(3, 'A'), (4, 'E'), (5, 'P')] {
                let doc: String = r.get(k)?;
                if !doc.is_empty() {
                    candidatos.entry((r.get(1)?, tipo, doc)).or_default().push((r.get(2)?, r.get(0)?));
                }
            }
        }
        let mut st =
            self.c.prepare("SELECT id,coalesce(seguradora_id,0),tipo_documento,documento,data FROM comissoes WHERE documento<>''")?;
        let mut grava = self.c.prepare("UPDATE comissoes SET seguro_id=?2 WHERE id=?1")?;
        let mut rs = st.query([])?;
        while let Some(r) = rs.next()? {
            let tipo = r.get::<_, String>(2)?.chars().next().unwrap_or('A');
            let data: String = r.get(4)?;
            if let Some(v) = candidatos.get(&(r.get(1)?, tipo, r.get(3)?)) {
                // Última vigência já iniciada na data da baixa; senão, a primeira futura.
                let melhor = v.iter().filter(|x| x.0 <= data).max().or_else(|| v.iter().min());
                if let Some((_, seg)) = melhor {
                    grava.execute(params![r.get::<_, i64>(0)?, seg])?;
                }
            }
        }
        Ok(())
    }
}

/// Números contidos num campo de telefone e se há algo além deles (ramal, nome).
fn separar_telefones(s: &str) -> (Vec<String>, bool) {
    let todos = digitos(s);
    if todos.len() <= 9 {
        return (vec![todos], s.chars().any(char::is_alphabetic));
    }
    let grupos: Vec<&str> = s.split(|c: char| !c.is_ascii_digit()).filter(|g| !g.is_empty()).collect();
    let (mut nums, mut i, mut sobra) = (Vec::new(), 0, s.chars().any(char::is_alphabetic));
    while i < grupos.len() {
        let tam = |k: usize| grupos.get(i + k).map_or(0, |g| g.len());
        let usar = match (tam(0), tam(1), tam(2)) {
            (8..=11, _, _) => 1,
            (4 | 5, 4, _) => 2,
            (1, 4, 4) => 3,
            _ => 0,
        };
        if usar > 0 {
            nums.push(grupos[i..i + usar].concat());
        } else {
            sobra = true;
        }
        i += usar.max(1);
    }
    if nums.is_empty() {
        return (vec![todos], s.chars().any(char::is_alphabetic));
    }
    (nums, sobra)
}

/// A Azul guarda o documento em três números: base, filial e dígito.
fn documento_azul(l: &Linha, base: &str, filial: &str, digito: &str, pj: bool) -> String {
    match (l.i(base), pj) {
        (0, _) => String::new(),
        (b, true) => format!("{b:0>8}{:0>4}{:0>2}", l.i(filial), l.i(digito)),
        (b, false) => format!("{b:0>9}{:0>2}", l.i(digito)),
    }
}

fn ano_plausivel(d: &str) -> bool {
    ("1980".."2100").contains(&d.get(..4).unwrap_or(""))
}

/// Vigência da apólice. Datas ausentes ou impossíveis (há uma no ano 6017) são
/// trocadas pela emissão/cadastro + 1 ano, com aviso visível na apólice.
fn vigencia(l: &Linha) -> (String, String, String) {
    let (i, t) = (l.data("dt_inicio_vigencia"), l.data("dt_termino_vigencia"));
    if ano_plausivel(&i) && ano_plausivel(&t) {
        return (i, t, String::new());
    }
    let base = [i.clone(), l.data("dt_emissao_apolice"), l.data("dh_inclusao")]
        .into_iter()
        .find(|d| ano_plausivel(d))
        .unwrap_or_else(|| "1980-01-01".into());
    let fim = if ano_plausivel(&t) { t.clone() } else { crate::texto::somar_meses(&base, 12).unwrap_or_else(|| base.clone()) };
    let o_que = if i.is_empty() && t.is_empty() { "não informada".to_string() } else { format!("inválida ({i} a {t})") };
    (base, fim, format!("Atenção: vigência {o_que} no SICS; datas estimadas pela emissão/cadastro."))
}

fn cep(l: &Linha, a: &str, compl: &str) -> String {
    let x = digitos(&l.s(a));
    if x.bytes().all(|b| b == b'0') {
        return String::new();
    }
    if compl.is_empty() || x.len() > 5 {
        format!("{x:0>8}")
    } else {
        format!("{x:0>5}{:0>3}", digitos(&l.s(compl)))
    }
}

fn rotulo_legado(c: &str) -> &str {
    match c {
        "ds_ramo" => "Ramo",
        "premio_liq" => "Prêmio líquido",
        "iof" => "IOF (%)",
        "prm_tot" => "Prêmio total",
        "aplcst" => "Custo de apólice",
        "imsvlr" => "Importância segurada",
        "localrisco" => "Local do risco",
        "agendes" => "Descrição",
        "codopr" => "Código da operação",
        "estipulante" => "Estipulante",
        "nasdat" => "Nascimento",
        "endereco" => "Endereço",
        "cep" => "CEP",
        "cidade" => "Cidade",
        c => c,
    }
}

#[cfg(test)]
mod testes {
    use super::separar_telefones;

    #[test]
    fn varios_telefones_num_campo() {
        let sep = |s: &str| {
            let (n, x) = separar_telefones(s);
            (n.join(" "), x)
        };
        assert_eq!(sep("2222-3333"), ("22223333".into(), false));
        assert_eq!(sep("22223333/44445555"), ("22223333 44445555".into(), false));
        assert_eq!(sep("2222 - 3333 / 4444 - 5555"), ("22223333 44445555".into(), false));
        assert_eq!(sep("9 9999-8888 - 2222-3333"), ("999998888 22223333".into(), false));
        assert_eq!(sep("2222-3333 (ramal 1234)"), ("22223333".into(), true));
        assert_eq!(sep("2222-3333 4444-5555/ 66667777"), ("22223333 44445555 66667777".into(), false));
        assert_eq!(sep("02122223333"), ("02122223333".into(), false));
    }
}
