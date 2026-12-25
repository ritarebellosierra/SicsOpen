//! Uso do programa de ponta a ponta, sem janela.

use sicsopen_nucleo::app::{App, Resposta};
use sicsopen_nucleo::pedido::{codificar, Pedido};
use sicsopen_nucleo::telas::MENU;
use sicsopen_nucleo::vista::{Bloco, Destino, Entrada, Tela};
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
    fn pedir(&mut self, url: &str) -> Resposta {
        self.a.atender(&Pedido::abrir(url))
    }
    fn tela(&mut self, url: &str) -> Tela {
        let r = self.pedir(url);
        assert_eq!(r.status, 200, "{url}: {}", r.tela.texto());
        r.tela
    }
    fn get(&mut self, url: &str) -> String {
        self.tela(url).texto()
    }
    /// Envia um formulário; devolve (tela de destino, texto). O destino fica
    /// vazio quando o próprio envio mostra uma tela (erro ou pergunta).
    fn post(&mut self, url: &str, campos: &[(&str, &str)]) -> (String, String) {
        let campos = campos.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let r = self.a.atender(&Pedido::enviar(url, campos));
        let t = r.tela.texto();
        assert_eq!(r.status, 200, "POST {url}: {t}");
        (if r.navegavel { r.url } else { String::new() }, t)
    }
    fn n(&self, sql: &str) -> i64 {
        self.a.c.query_row(sql, [], |r| r.get(0)).unwrap()
    }
    /// Segue todos os links a partir do menu; devolve (telas, a mais lenta).
    fn rastrear(&mut self) -> (usize, std::time::Duration, String) {
        let mut fila: VecDeque<String> = MENU.iter().map(|m| m.0.to_string()).chain(["/config".into()]).collect();
        let mut vistos: HashSet<String> = fila.iter().cloned().collect();
        let (mut n, mut pior) = (0, (std::time::Duration::ZERO, String::new()));
        while let Some(url) = fila.pop_front() {
            let t0 = std::time::Instant::now();
            let tela = self.tela(&url);
            let dt = t0.elapsed();
            if dt > pior.0 {
                pior = (dt, url.clone());
            }
            n += 1;
            for b in tela.todos() {
                if let Bloco::Formulario(f) = b {
                    assert!(f.acao.starts_with('/'), "formulário sem destino em {url}");
                }
            }
            for d in tela.destinos() {
                let Destino::Abrir(alvo) = d else { continue };
                assert!(alvo.starts_with('/'), "link relativo {alvo} em {url}");
                // Paginação: as primeiras páginas bastam nas tabelas enormes.
                let pag = alvo.split("p=").nth(1).and_then(|x| x.parse::<i64>().ok()).unwrap_or(1);
                if alvo != "/sair" && pag <= 30 && vistos.insert(alvo.clone()) {
                    fila.push_back(alvo);
                }
            }
        }
        (n, pior.0, pior.1)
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
    assert!(t.contains("CPF/CNPJ inválido") && t.contains("Data inválida") && t.contains("<b>Zé & Cia"), "{t}");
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

    // Todos os links levam a alguma tela.
    let (n, ..) = u.rastrear();
    assert!(n > 40, "{n}");
}

#[test]
fn impressao_em_pdf() {
    let mut u = Uso::com_usuario("imprimir");
    for i in 0..230 {
        u.post("/clientes/novo", &[("nome", &format!("Cliente {i:03}")), ("pessoa", "F")]);
    }
    // Na tela o relatório vem em partes; o papel traz tudo.
    let t = u.get("/relatorios/clientes");
    assert!(t.contains("Cliente 000") && !t.contains("Cliente 229") && t.contains("página 1 de 2"), "{t}");
    assert!(u.get("/relatorios/clientes?p=2").contains("Cliente 229"));
    let arq = u.a.imprimir("/relatorios/clientes?p=2").unwrap();
    let pdf = std::fs::read(&arq).unwrap();
    let tem = |s: &str| pdf.windows(s.len()).any(|w| w == s.as_bytes());
    assert!(pdf.starts_with(b"%PDF") && tem("Cliente 000") && tem("Cliente 229"));
    // Só o último PDF fica no disco.
    let outro = u.a.imprimir("/clientes/1").unwrap();
    assert!(!arq.exists() && outro.exists());
    u.get("/sair");
    assert!(u.a.imprimir("/clientes/1").is_err());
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
    let achados = |t: &Tela| {
        t.todos()
            .into_iter()
            .filter_map(|b| match b {
                Bloco::Formulario(f) => f.campos.iter().find(|c| c.nome == "parente"),
                _ => None,
            })
            .flat_map(|c| match &c.tipo {
                Entrada::Opcoes(o) => o.iter().filter(|x| !x.0.is_empty()).map(|x| x.1.clone()).collect(),
                _ => Vec::new(),
            })
            .collect::<Vec<_>>()
    };
    assert!(achados(&u.tela("/clientes/2/vinculos")).is_empty());
    assert_eq!(achados(&u.tela("/clientes/2/vinculos?q=fil")), ["Filha"]);
    assert!(achados(&u.tela("/clientes/2/vinculos?q=helio+teste")).iter().all(|n| n == "Hélio Teste"), "nunca ele mesmo");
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
            u.get(&format!("{base}{q}"));
        }
    }
    for url in
        ["/clientes/99", "/clientes/x", "/seguros/-1", "/nada", "/clientes/1/usuarios/1", "/relatorios/xx", "/agenda/77", "/../etc/passwd"]
    {
        assert_eq!(u.pedir(url).status, 404, "{url}");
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
    let (n, tempo, url) = u.rastrear();
    println!("{n} telas visitadas; mais lenta: {tempo:?} em {url}");
    assert!(n > 5000, "{n}");
    assert!(tempo.as_millis() < 1500, "{tempo:?} em {url}");
}
