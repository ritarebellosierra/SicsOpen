//! Uso do programa de ponta a ponta, sem janela.

use sicsopen_nucleo::app::App;
use sicsopen_nucleo::http::{codificar, Pedido};
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;

struct Uso {
    a: App,
    dir: PathBuf,
}

impl Drop for Uso {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn texto(b: Vec<u8>) -> String {
    String::from_utf8(b).unwrap()
}

impl Uso {
    fn novo(nome: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sicsopen-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Uso { a: App::abrir(&dir.join("dados"), &dir.join("docs")).unwrap(), dir }
    }
    fn com_usuario(nome: &str) -> Self {
        let mut u = Self::novo(nome);
        u.post("/primeiro-acesso", &[("nome", "rita"), ("senha", "segredo"), ("repetida", "segredo")]);
        u
    }
    fn pedir(&mut self, metodo: &str, url: &str, corpo: &str) -> (u16, String) {
        let (c, q) = url.split_once('?').unwrap_or((url, ""));
        let r = self.a.atender(&Pedido::novo(metodo, c, &q.replace("&amp;", "&"), corpo.as_bytes()));
        (r.status, texto(r.corpo))
    }
    fn get(&mut self, url: &str) -> String {
        let (s, t) = self.pedir("GET", url, "");
        assert_eq!(s, 200, "GET {url}: {t}");
        t
    }
    /// Envia e segue o redirecionamento; devolve (destino, página).
    fn post(&mut self, url: &str, campos: &[(&str, &str)]) -> (String, String) {
        let corpo: Vec<String> = campos.iter().map(|(k, v)| format!("{k}={}", codificar(v))).collect();
        let (s, t) = self.pedir("POST", url, &corpo.join("&"));
        assert_eq!(s, 200, "POST {url}: {t}");
        match t.split_once("content=\"0;url=") {
            Some((_, r)) => {
                let d = r.split('"').next().unwrap().to_string();
                let p = self.get(&d);
                (d, p)
            }
            None => (String::new(), t),
        }
    }
    fn n(&self, sql: &str) -> i64 {
        self.a.c.query_row(sql, [], |r| r.get(0)).unwrap()
    }
}

#[test]
fn sem_senha_nada_aparece() {
    let mut u = Uso::novo("porta");
    assert!(u.get("/clientes").contains("Primeiro acesso"));
    assert!(u.post("/primeiro-acesso", &[("nome", "rita"), ("senha", "123"), ("repetida", "123")]).1.contains("pelo menos 6"));
    u.post("/primeiro-acesso", &[("nome", "rita"), ("senha", "segredo"), ("repetida", "segredo")]);
    assert!(u.get("/clientes").contains("Novo cliente"));
    u.get("/sair");
    assert!(!u.get("/clientes").contains("Novo cliente"));
    // Com usuário criado, o primeiro acesso não serve de atalho.
    u.post("/primeiro-acesso", &[("nome", "x"), ("senha", "segredo"), ("repetida", "segredo")]);
    assert_eq!(u.n("SELECT count(*) FROM usuarios"), 1);
    assert!(u.post("/entrar", &[("nome", "rita"), ("senha", "errada")]).1.contains("incorretos"));
    assert!(u.post("/entrar", &[("nome", "rita"), ("senha", "segredo")]).1.contains("Bem-vindo"));
}

#[test]
fn ciclo_completo() {
    let mut u = Uso::com_usuario("ciclo");
    // Validação devolve o que foi digitado, sem gravar.
    let (_, t) = u.post("/clientes/novo", &[("nome", "<b>Zé & Cia"), ("pessoa", "F"), ("doc", "123"), ("nascimento", "31/02/1980")]);
    assert!(t.contains("CPF/CNPJ inválido") && t.contains("Data inválida") && t.contains("&lt;b&gt;Zé &amp; Cia"));
    assert_eq!(u.n("SELECT count(*) FROM clientes"), 0);

    let cli = [("nome", "José Exemplo"), ("pessoa", "F"), ("doc", "529.982.247-25"), ("nascimento", "10/05/1980")];
    let (url, t) = u.post("/clientes/novo", &cli);
    assert!(t.contains("Cliente salvo") && t.contains("529.982.247-25"));
    assert!(u.post("/clientes/novo", &cli).1.contains("já é de José Exemplo"));
    u.post(&format!("{url}/telefones/novo"), &[("ddd", "21"), ("numero", "99999-1234"), ("atual", "1")]);
    u.post(&format!("{url}/enderecos/novo"), &[("logradouro", "Rua A"), ("numero", "10"), ("cep", "20000-000"), ("atual", "1")]);
    for q in ["jose", "exemplo jose", "52998224725", "99999-1234", "999991234"] {
        assert!(u.get(&format!("/clientes?q={}", codificar(q))).contains("José Exemplo"), "{q}");
    }
    assert!(!u.get("/clientes?q=maria").contains("José"));

    u.post("/cadastros/ramos/novo", &[("nome", "AUTOMÓVEL")]);
    u.post("/cadastros/seguradoras/novo", &[("nome", "Seguradora X"), ("codigo", "00001")]);
    let hoje = sicsopen_nucleo::texto::fmt_data(&u.a.hoje);
    let fim = sicsopen_nucleo::texto::fmt_data(&sicsopen_nucleo::texto::somar_dias(&u.a.hoje, 20).unwrap());
    let ini = sicsopen_nucleo::texto::fmt_data(&sicsopen_nucleo::texto::somar_dias(&u.a.hoje, -345).unwrap());
    let ap = [
        ("tipo", "N"),
        ("ramo_id", "1"),
        ("seguradora_id", "1"),
        ("apolice", "A-1"),
        ("inicio", &ini),
        ("termino", &fim),
        ("premio_liquido_c", "1.000,00"),
        ("iof_pc", "7,38"),
        ("comissao_pc", "15"),
        ("qt_parcelas", "3"),
    ];
    let mut ruim = ap.to_vec();
    ruim[5].1 = "01/01/2001";
    assert!(u.post("/seguros/novo?cliente=1", &ruim).1.contains("antes do início"));
    let (seg, t) = u.post("/seguros/novo?cliente=1", &ap);
    assert!(t.contains("1.073,80") && t.contains("vigente"), "{t}");
    assert_eq!(u.n("SELECT sum(valor_c) FROM parcelas"), 107380);
    assert_eq!(u.n("SELECT count(*) FROM parcelas"), 3);
    assert_eq!(u.n("SELECT sum(comissao_prevista_c) FROM parcelas"), 15000);
    u.post(&format!("{seg}/veiculos/novo"), &[("descricao", "Gol"), ("placa", "abc-1d23")]);
    assert!(u.get("/seguros?q=ABC1D23").contains("José"));
    assert!(u.get("/clientes?q=abc-1d23").contains("José"));

    assert!(u.get("/").contains("Seguradora X"), "a renovação aparece no início");
    assert!(u.get("/relatorios/renovacoes").contains("(21) 999991234"));
    assert_eq!(u.n("SELECT count(*) FROM parcelas WHERE pago_em=''"), 3);
    u.post("/parcelas/1/pagar", &[]);
    u.post("/parcelas/1/pagar", &[]);
    assert_eq!(u.n("SELECT count(*) FROM parcelas WHERE pago_em=''"), 2);
    assert!(u.get("/parcelas?situacao=atrasadas").contains("atrasada"));

    let (r, _) = u.post(&format!("{seg}/renovar"), &[]);
    assert_eq!(r, "/seguros/2/editar");
    let (r, _) = u.post(&format!("{seg}/renovar"), &[]);
    assert_eq!(r, "/seguros/2", "não duplica a renovação");
    assert_eq!(u.n("SELECT count(*) FROM veiculos WHERE seguro_id=2"), 1);
    assert!(u.get("/relatorios/renovacoes").contains("Nada neste período"), "já renovada sai da lista");
    assert!(u.post("/seguros/2/parcelar", &[]).1.contains("3 parcela(s)"));

    u.post("/sinistros/novo?seguro=1", &[("ocorrencia", &hoje), ("historico", "Batida leve")]);
    assert!(u.get("/sinistros").contains("José Exemplo"));
    assert!(u.post("/clientes/1/excluir", &[]).1.contains("não pode ser excluído"));
    assert!(u.post("/cadastros/ramos/1/excluir", &[]).1.contains("Em uso"));
    u.post("/agenda/novo", &[("titulo", "Ligar para José"), ("data", &hoje), ("hora", "930")]);
    assert!(u.get("/").contains("Ligar para José"));
    assert!(u.get("/agenda").contains("09:30"));

    // Planilha: fórmula embutida num nome não pode ser executada.
    u.post("/clientes/novo", &[("nome", "=1+1;x"), ("pessoa", "F")]);
    assert!(u.post("/relatorios/clientes/planilha", &[]).1.contains("Planilha salva"));
    let arq = std::fs::read_dir(u.dir.join("docs")).unwrap().next().unwrap().unwrap().path();
    let csv = std::fs::read_to_string(arq).unwrap();
    assert!(csv.starts_with('\u{feff}') && csv.contains("\"'=1+1;x\""), "{csv}");

    // Cópia, estrago e restauração.
    let docs = u.dir.join("docs").display().to_string();
    assert!(u.post("/config/copia", &[("destino", "/etc")]).1.contains("Destino indisponível"));
    assert!(u.post("/config/copia", &[("destino", &docs)]).1.contains("Cópia salva"));
    let copia = std::fs::read_dir(&docs).unwrap().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "db")).unwrap();
    u.post("/seguros/1/excluir", &[]);
    assert_eq!(u.n("SELECT count(*) FROM seguros"), 1);
    let copia = copia.display().to_string();
    assert!(u.post("/config/restaurar", &[("arquivo", &copia)]).1.contains("Marque a confirmação"));
    assert!(u.post("/config/restaurar", &[("arquivo", "/etc/passwd"), ("certeza", "1")]).1.contains("não encontrada"));
    u.post("/config/restaurar", &[("arquivo", &copia), ("certeza", "1")]);
    assert_eq!(u.n("SELECT count(*) FROM seguros"), 2);
    assert_eq!(u.n("SELECT count(*) FROM pragma_foreign_key_check"), 0);
}

#[test]
fn unir_cadastros_repetidos() {
    let mut u = Uso::com_usuario("unir");
    u.post("/clientes/novo", &[("nome", "Hélio Teste"), ("pessoa", "F"), ("doc", "52998224725"), ("obs", "a")]);
    u.post("/clientes/novo", &[("nome", "HELIO TESTE"), ("pessoa", "F"), ("email", "h@x.com"), ("obs", "b")]);
    u.post("/clientes/novo", &[("nome", "Filha"), ("pessoa", "F")]);
    u.post("/clientes/1/telefones/novo", &[("numero", "22223333")]);
    u.post("/clientes/2/telefones/novo", &[("numero", "22223333")]);
    u.post("/clientes/2/telefones/novo", &[("numero", "44445555")]);
    u.post("/clientes/2/vinculos", &[("parente", "3"), ("tipo", "filha")]);
    u.post("/clientes/2/vinculos", &[("parente", "1"), ("tipo", "?")]);
    u.post("/cadastros/ramos/novo", &[("nome", "R")]);
    u.post("/cadastros/seguradoras/novo", &[("nome", "S"), ("codigo", "1")]);
    let s = [("tipo", "N"), ("ramo_id", "1"), ("seguradora_id", "1"), ("inicio", "01/01/2020"), ("termino", "01/01/2021")];
    u.post("/seguros/novo?cliente=2", &s);
    assert!(u.get("/clientes/1").contains("Possível cadastro repetido"));
    u.get("/clientes/1/unir/2");
    assert_eq!(u.n("SELECT count(*) FROM clientes"), 3, "abrir a pergunta não une");
    let t = u.post("/clientes/1/unir/2", &[]).1;
    assert!(t.contains("h@x.com") && t.contains("529.982.247-25") && t.contains("4444-5555") && t.contains("Filha"));
    assert_eq!(u.n("SELECT count(*) FROM clientes"), 2);
    assert_eq!(u.n("SELECT count(*) FROM telefones WHERE cliente_id=1"), 2);
    assert_eq!(u.n("SELECT count(*) FROM seguros WHERE cliente_id=1"), 1);
    assert_eq!(u.n("SELECT count(*) FROM vinculos WHERE cliente_id=parente_id"), 0);
    assert_eq!(u.n("SELECT count(*) FROM pragma_foreign_key_check"), 0);
}

#[test]
fn entradas_hostis() {
    let mut u = Uso::com_usuario("hostil");
    u.post("/clientes/novo", &[("nome", "Ana"), ("pessoa", "F")]);
    for q in ["'", "\"", "%", "_", "é' OR 1=1--", "<script>", "0", "\0", "ação ç", &"x".repeat(5000)] {
        let q = codificar(q);
        for base in [
            "/clientes?q=",
            "/seguros?q=",
            "/comissoes?q=",
            "/cadastros/ramos?q=",
            "/cadastros/cep?q=",
            "/parcelas?de=",
            "/seguros?p=",
            "/legado?q=",
        ] {
            let t = u.get(&format!("{base}{q}"));
            assert!(!t.contains("<script"), "{base}{q}");
        }
    }
    for url in
        ["/clientes/99", "/clientes/x", "/seguros/-1", "/nada", "/clientes/1/usuarios/1", "/relatorios/xx", "/agenda/77", "/../etc/passwd"]
    {
        assert_eq!(u.pedir("GET", url, "").0, 404, "{url}");
    }
    u.get("/clientes?p=99999999");
    u.get("/clientes?p=-5");
    // GET nunca apaga.
    u.get("/clientes/1/excluir");
    assert_eq!(u.n("SELECT count(*) FROM clientes"), 1);
}

/// Visita todos os links com os dados reais: `SICS_DATA=data cargo test`.
#[test]
fn rastrear_dados_reais() {
    let Some(d) = std::env::var_os("SICS_DATA") else { return };
    let pasta = std::path::Path::new("..").join(d).display().to_string();
    let mut u = Uso::com_usuario("real");
    assert!(u.get("/").contains("Trazer os dados do SICS antigo"));
    let (_, t) = u.post("/config/importar", &[("pasta", &pasta)]);
    assert!(t.contains("Pronto:"), "{t}");
    assert_eq!(u.n("SELECT count(*) FROM usuarios"), 1, "o usuário criado sobrevive à importação");
    let mut fila = VecDeque::from(["/".to_string()]);
    let mut vistos: HashSet<String> = fila.iter().cloned().collect();
    let (mut n, mut pior) = (0, (std::time::Duration::ZERO, String::new()));
    while let Some(url) = fila.pop_front() {
        let t0 = std::time::Instant::now();
        let t = u.get(&url);
        let dt = t0.elapsed();
        if dt > pior.0 {
            pior = (dt, url.clone());
        }
        n += 1;
        for h in t.split("href=\"").skip(1).filter_map(|x| x.split('"').next()) {
            let h = h.replace("&amp;", "&");
            let alvo = if h.starts_with('?') { format!("{}{h}", url.split('?').next().unwrap()) } else { h };
            // Paginação: as primeiras páginas bastam nas tabelas enormes.
            let pag = alvo.split("p=").nth(1).and_then(|x| x.parse::<i64>().ok()).unwrap_or(1);
            if alvo.starts_with('/')
                && !["/sair", "/imprimir", "/estilo.css"].contains(&alvo.as_str())
                && pag <= 30
                && vistos.insert(alvo.clone())
            {
                fila.push_back(alvo);
            }
        }
    }
    println!("{n} páginas visitadas; mais lenta: {:?} em {}", pior.0, pior.1);
    assert!(n > 5000, "{n}");
    assert!(pior.0.as_millis() < 1500, "{pior:?}");
}
