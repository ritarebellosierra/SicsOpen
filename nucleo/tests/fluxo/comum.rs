//! Apoio aos testes. **Só este arquivo conhece a interface** (hoje, HTML): se as
//! telas mudarem de tecnologia, é aqui que se adapta.

use rusqlite::{types::Value, Connection, Params};
use sicsopen_nucleo::app::App;
use sicsopen_nucleo::importar::{carregar, Especie, Fonte, Origem};
use sicsopen_nucleo::pedido::Pedido;
use sicsopen_nucleo::vista::{Bloco, Destino, Entrada, Tela};
use sicsopen_nucleo::{banco, legado::Tabela, Res};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

// ------------------------------------------------------------ ambiente

/// Pasta temporária, apagada ao sair do escopo.
pub struct Pasta(pub PathBuf);

impl Pasta {
    pub fn nova(rotulo: &str) -> Pasta {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let p = std::env::temp_dir().join(format!("sicsopen-fluxo-{rotulo}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Pasta(p)
    }
}

impl Drop for Pasta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Sorteio reproduzível (xorshift): a mesma semente repete a mesma falha.
pub struct Sorte(pub u64);

impl Sorte {
    pub fn n(&mut self, ate: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % ate
    }
    pub fn um<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.n(v.len() as u64) as usize]
    }
}

pub fn um<T: rusqlite::types::FromSql>(c: &Connection, q: &str) -> T {
    c.query_row(q, [], |r| r.get(0)).unwrap_or_else(|e| panic!("{q}: {e}"))
}

pub fn lista<T: rusqlite::types::FromSql>(c: &Connection, q: &str) -> Vec<T> {
    let mut st = c.prepare(q).unwrap_or_else(|e| panic!("{q}: {e}"));
    let v = st.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
    v
}

// ------------------------------------------------------------ interface

pub struct Pagina {
    pub status: u16,
    /// Tudo que se lê na tela, numa linha só.
    pub texto: String,
    pub tela: Tela,
    /// Para onde o envio levou; vazio se a própria tela foi redesenhada.
    pub destino: String,
}

impl Pagina {
    /// Números dos links que começam com `prefixo`.
    pub fn ids(&self, prefixo: &str) -> Vec<i64> {
        self.tela
            .destinos()
            .iter()
            .filter_map(|d| match d {
                Destino::Abrir(u) => u.strip_prefix(prefixo)?.parse().ok(),
                _ => None,
            })
            .collect()
    }
}

pub struct Sistema {
    // A ordem importa: o banco fecha antes de a pasta ser apagada.
    pub a: App,
    pub pasta: Pasta,
}

impl Sistema {
    pub fn vazio() -> Sistema {
        let pasta = Pasta::nova("app");
        let a = App::abrir(&pasta.0.join("dados"), &pasta.0.join("docs")).unwrap();
        Sistema { a, pasta }
    }

    /// Já dentro do programa, sem pagar o custo da senha (testada à parte).
    pub fn logado() -> Sistema {
        let mut s = Sistema::vazio();
        s.sql("INSERT INTO usuarios(nome,senha) VALUES('teste','sem-senha')");
        s.a.usuario = Some("teste".into());
        s
    }

    /// Um exemplar de cada tipo de registro, todos com id 1 (o cliente 2 é o
    /// parente), com os valores que costumam quebrar formulários.
    pub fn povoado() -> Sistema {
        let s = Sistema::logado();
        s.sql(include_str!("povoar.sql"));
        assert_eq!(invariantes(&s.a.c), Vec::<String>::new(), "a própria massa de teste está íntegra");
        s
    }

    pub fn dados(&self) -> PathBuf {
        self.pasta.0.join("dados")
    }
    pub fn docs(&self) -> PathBuf {
        self.pasta.0.join("docs")
    }
    pub fn sql(&self, q: &str) {
        self.a.c.execute_batch(q).unwrap_or_else(|e| panic!("{q}: {e}"));
    }
    pub fn inserir(&self, q: &str, p: impl Params) -> i64 {
        self.a.c.execute(q, p).unwrap_or_else(|e| panic!("{q}: {e}"));
        self.a.c.last_insert_rowid()
    }
    pub fn cliente(&self, nome: &str) -> i64 {
        self.inserir("INSERT INTO clientes(nome,nome_busca) VALUES(?1,normalizar(?1))", [nome])
    }
    /// Apólice criada no SicsOpen, vigente de `de` a `ate` dias a partir de hoje.
    pub fn apolice(&self, cliente: i64, de: i64, ate: i64) -> i64 {
        let id = self.inserir(
            "INSERT INTO seguros(cliente_id,inicio,termino) VALUES(?1,date(?2,?3||' days'),date(?2,?4||' days'))",
            rusqlite::params![cliente, self.a.hoje, de, ate],
        );
        self.sql(&format!("UPDATE seguros SET cadeia='S'||id WHERE id={id}"));
        id
    }
    /// Linhas gravadas até agora: se não mudou, não há o que conferir.
    pub fn escritas(&self) -> i64 {
        self.n("SELECT total_changes()")
    }
    pub fn um<T: rusqlite::types::FromSql>(&self, q: &str) -> T {
        um(&self.a.c, q)
    }
    pub fn n(&self, q: &str) -> i64 {
        self.um(q)
    }
    /// Data de hoje mais `dias`, em ISO.
    pub fn dia(&self, dias: i64) -> String {
        sicsopen_nucleo::texto::somar_dias(&self.a.hoje, dias).unwrap()
    }

    fn pedir(&mut self, p: Pedido) -> Pagina {
        let r = self.a.atender(&p);
        let texto = r.tela.texto().split_whitespace().collect::<Vec<_>>().join(" ");
        // Depois de gravar, o programa já segue para a tela de destino.
        let destino = if p.post && r.status == 200 && !r.url.is_empty() && !p.url.eq(&r.url) { r.url } else { String::new() };
        Pagina { status: r.status, texto, tela: r.tela, destino }
    }

    /// Mostra uma tela.
    pub fn abrir(&mut self, url: &str) -> Pagina {
        self.pedir(Pedido::abrir(url))
    }

    /// Texto de uma tela que tem de abrir.
    pub fn ver(&mut self, url: &str) -> String {
        let p = self.abrir(url);
        assert_eq!(p.status, 200, "{url}: {}", p.texto);
        p.texto
    }

    /// Envia um formulário, como a janela faz.
    pub fn gravar<K: AsRef<str>, V: AsRef<str>>(&mut self, url: &str, campos: &[(K, V)]) -> Pagina {
        let campos = campos.iter().map(|(k, v)| (k.as_ref().to_string(), v.as_ref().to_string())).collect();
        self.pedir(Pedido::enviar(url, campos))
    }

    pub fn enviar(&mut self, url: &str, campos: &[(&str, &str)]) -> Pagina {
        self.gravar(url, campos)
    }

    /// Aciona um botão (envio sem campos).
    pub fn acionar(&mut self, url: &str) -> Pagina {
        self.enviar(url, &[])
    }

    /// O que a janela enviaria se a pessoa abrisse o formulário e apenas
    /// clicasse em Salvar: caixa marcada só quando vale "1", e opção ausente da
    /// lista vira a primeira (é o que `janela/src/pagina.rs` faz).
    pub fn formulario(&mut self, url: &str) -> Vec<(String, String)> {
        let p = self.abrir(url);
        assert_eq!(p.status, 200, "{url}: {}", p.texto);
        let form = p
            .tela
            .todos()
            .into_iter()
            .find_map(|b| match b {
                Bloco::Formulario(f) if f.post && f.enviar == "Salvar" => Some(f),
                _ => None,
            })
            .unwrap_or_else(|| panic!("sem formulário em {url}"));
        form.campos
            .iter()
            .map(|c| {
                let v = match &c.tipo {
                    Entrada::Marca => (c.valor == "1").then(|| "1".to_string()).unwrap_or_default(),
                    Entrada::Opcoes(o) => o.iter().find(|x| x.0 == c.valor).or(o.first()).map(|x| x.0.clone()).unwrap_or_default(),
                    _ => c.valor.clone(),
                };
                (c.nome.clone(), v)
            })
            .collect()
    }
}

// ------------------------------------------------------------ banco

/// Tabela → id → coluna → valor.
pub type Foto = BTreeMap<String, BTreeMap<i64, BTreeMap<String, String>>>;

fn mostrar(v: Value) -> String {
    match v {
        Value::Null => "∅".into(),
        Value::Integer(i) => i.to_string(),
        Value::Real(r) => format!("{r:?}"),
        Value::Text(s) => s,
        Value::Blob(b) => format!("{b:?}"),
    }
}

/// O banco inteiro, para comparar antes e depois de uma operação.
pub fn foto(c: &Connection) -> Foto {
    lista::<String>(c, "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite%'")
        .into_iter()
        .map(|t| {
            let mut st = c.prepare(&format!("SELECT rowid,* FROM \"{t}\"")).unwrap();
            let nomes: Vec<String> = st.column_names().iter().map(|s| s.to_string()).collect();
            let linhas = st
                .query_map([], |r| {
                    let mut m = BTreeMap::new();
                    for (i, n) in nomes.iter().enumerate().skip(1) {
                        m.insert(n.clone(), mostrar(r.get(i)?));
                    }
                    Ok((r.get::<_, i64>(0)?, m))
                })
                .unwrap()
                .map(Result::unwrap)
                .collect();
            (t, linhas)
        })
        .collect()
}

/// O que mudou entre duas fotos, ignorando as colunas citadas.
pub fn diferencas(antes: &Foto, depois: &Foto, ignorar: &[&str]) -> Vec<String> {
    let mut d = Vec::new();
    for (t, a) in antes {
        let b = &depois[t];
        for (id, linha) in a {
            match b.get(id) {
                None => d.push(format!("{t}#{id} sumiu")),
                Some(n) => {
                    for (c, v) in linha {
                        if n[c] != *v && !ignorar.contains(&c.as_str()) {
                            d.push(format!("{t}#{id}.{c}: {v:?} → {:?}", n[c]));
                        }
                    }
                }
            }
        }
        d.extend(b.keys().filter(|id| !a.contains_key(id)).map(|id| format!("{t}#{id} surgiu")));
    }
    d
}

/// Regras que valem depois de qualquer operação. Devolve as quebradas.
/// É uma consulta só, preparada uma vez: roda centenas de vezes nos sorteios.
pub fn invariantes(c: &Connection) -> Vec<String> {
    static CONSULTA: OnceLock<String> = OnceLock::new();
    let q = CONSULTA.get_or_init(|| montar_invariantes(c));
    let mut st = c.prepare_cached(q).unwrap();
    let v = st
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .filter(|x| x.1 != 0)
        .map(|x| format!("{}: {}", x.0, x.1))
        .collect();
    v
}

fn montar_invariantes(c: &Connection) -> String {
    let mut regras: Vec<(String, String)> = [
        ("chave estrangeira quebrada", "pragma_foreign_key_check"),
        ("nome_busca desatualizado", "clientes WHERE nome_busca<>normalizar(nome)"),
        ("vínculo consigo mesmo", "vinculos WHERE cliente_id=parente_id"),
        ("divergência de cliente apagado", "divergencias WHERE entidade='cliente' AND registro_id NOT IN (SELECT id FROM clientes)"),
        ("divergência de apólice apagada", "divergencias WHERE entidade='seguro' AND registro_id NOT IN (SELECT id FROM seguros)"),
    ]
    .map(|(n, q)| (n.to_string(), q.to_string()))
    .into();
    let datas: [(&str, &str); 6] = [
        ("clientes", "nascimento rg_data cnh_vencimento"),
        ("seguros", "inicio termino emissao"),
        ("parcelas", "vencimento pago_em comissao_em"),
        ("comissoes", "data"),
        ("sinistros", "ocorrencia aviso_em indenizacao"),
        ("agenda", "data"),
    ];
    for (t, cols) in datas {
        for k in cols.split(' ') {
            regras.push((format!("data fora do padrão em {t}.{k}"), format!("{t} WHERE {k}<>'' AND {k} NOT GLOB '????-??-??'")));
        }
    }
    // Dinheiro é sempre inteiro, em centavos.
    let dinheiro: Vec<String> = lista(
        c,
        "SELECT m.name||' '||p.name FROM sqlite_master m JOIN pragma_table_info(m.name) p WHERE m.type='table' AND p.name LIKE '%\\_c' ESCAPE '\\'",
    );
    assert!(dinheiro.len() > 20, "colunas de dinheiro encontradas: {dinheiro:?}");
    for x in &dinheiro {
        let (t, k) = x.split_once(' ').unwrap();
        regras.push((format!("dinheiro não inteiro em {t}.{k}"), format!("{t} WHERE typeof({k})<>'integer'")));
    }
    let partes: Vec<String> = regras.iter().map(|(n, q)| format!("SELECT '{n}',(SELECT count(*) FROM {q})")).collect();
    partes.join(" UNION ALL ")
}

/// Conferência do próprio arquivo (índices, restrições); mais cara.
pub fn arquivo_integro(c: &Connection) -> bool {
    um::<String>(c, "PRAGMA integrity_check") == "ok"
}

// ------------------------------------------------------------ banco antigo de mentira

/// Uma versão do SICS montada na memória, com dados fictícios.
#[derive(Default, Clone)]
pub struct Falsa(BTreeMap<String, Vec<Vec<(String, String)>>>);

impl Falsa {
    /// Acrescenta uma linha a uma tabela. Campo vazio vira nulo.
    pub fn com(mut self, tabela: &str, campos: &[(&str, &str)]) -> Falsa {
        self.0.entry(tabela.into()).or_default().push(campos.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect());
        self
    }
    pub fn origem(self, nome: &str, especie: Especie) -> Origem {
        Origem { nome: nome.into(), caminho: String::new(), especie, recente: String::new(), fonte: Box::new(self) }
    }
    pub fn sics(self, nome: &str) -> Origem {
        self.origem(nome, Especie::Sics)
    }
}

impl Fonte for Falsa {
    fn tabelas(&self) -> Vec<String> {
        self.0.keys().cloned().collect()
    }
    fn ler(&mut self, nome: &str) -> Res<Tabela> {
        let Some(linhas) = self.0.get(nome) else { return Ok(Tabela::default()) };
        let mut cols: Vec<String> = Vec::new();
        for (c, _) in linhas.iter().flatten() {
            if !cols.contains(c) {
                cols.push(c.clone());
            }
        }
        let v = linhas
            .iter()
            .map(|l| {
                cols.iter()
                    .map(|c| l.iter().find(|x| &x.0 == c && !x.1.is_empty()).map_or(Value::Null, |x| Value::Text(x.1.clone())))
                    .collect()
            })
            .collect();
        Ok(Tabela::nova(cols, v))
    }
}

/// Une as versões (da mais nova para a mais antiga) em memória: (limpo, bruto).
pub fn unir(mut origens: Vec<Origem>) -> (Connection, Connection) {
    let (c, l) = (banco::em_memoria().unwrap(), Connection::open_in_memory().unwrap());
    carregar(&c, &l, &mut origens, &mut |_| {}).unwrap();
    assert_eq!(invariantes(&c), Vec::<String>::new(), "a união entrega um banco íntegro");
    (c, l)
}
