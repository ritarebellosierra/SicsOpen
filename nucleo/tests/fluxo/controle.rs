//! Quem pode ver e gravar, e o que entradas maliciosas conseguem fazer.

use crate::comum::{diferencas, foto, invariantes, um, unir, Falsa, Sistema, Sorte};
use crate::formularios::EDICOES;
use sicsopen_nucleo::pedido::codificar;

/// Todo endereço que grava alguma coisa.
const GRAVAM: [&str; 34] = [
    "/clientes/novo",
    "/clientes/1/editar",
    "/clientes/1/excluir",
    "/clientes/2/excluir",
    "/clientes/1/unir/2",
    "/clientes/1/vinculos",
    "/clientes/1/vinculos/1/excluir",
    "/clientes/1/telefones/novo",
    "/clientes/1/telefones/1/excluir",
    "/clientes/1/enderecos/1/excluir",
    "/clientes/1/contas/1/excluir",
    "/seguros/novo?cliente=1",
    "/seguros/1/editar",
    "/seguros/1/renovar",
    "/seguros/1/parcelar",
    "/seguros/1/excluir",
    "/seguros/1/parcelas/1",
    "/seguros/1/veiculos/1/excluir",
    "/parcelas/1/pagar",
    "/sinistros/novo?seguro=1",
    "/sinistros/1/excluir",
    "/agenda/novo",
    "/agenda/1/feito",
    "/agenda/1/excluir",
    "/cadastros/ramos/novo",
    "/cadastros/contatos/1/excluir",
    "/config/senha",
    "/config/usuarios",
    "/config/usuarios/1/excluir",
    "/config/copia",
    "/config/restaurar",
    "/config/importar",
    "/relatorios/clientes/planilha",
    "/sair",
];

const CONSULTAS: [&str; 17] = [
    "/",
    "/clientes",
    "/clientes/1",
    "/clientes?q=jose",
    "/seguros",
    "/seguros/1",
    "/parcelas",
    "/comissoes",
    "/comissoes/lotes",
    "/sinistros",
    "/agenda",
    "/cadastros/contatos",
    "/cadastros/cep?q=sao",
    "/relatorios/clientes",
    "/relatorios/etiquetas?quem=todos",
    "/legado",
    "/config",
];

#[test]
fn sem_sessao_nada_aparece_nem_e_gravado() {
    let mut s = Sistema::povoado();
    s.a.usuario = None;
    let antes = foto(&s.a.c);
    let campos = [("nome", "Intruso"), ("pessoa", "F"), ("titulo", "x"), ("data", "01/01/2026"), ("senha", "intrusa1"), ("certeza", "1")];
    for url in GRAVAM.iter().chain(&CONSULTAS).chain(&EDICOES) {
        for p in [s.abrir(url), s.gravar(url, &campos)] {
            for segredo in ["Conceição", "Maria Parente", "52998224725", "529.982", "Guincho", "99999"] {
                assert!(!p.texto.contains(segredo), "{url} mostrou {segredo} sem senha");
            }
        }
    }
    assert_eq!(diferencas(&antes, &foto(&s.a.c), &[]), Vec::<String>::new());
    assert!(!s.docs().exists() || std::fs::read_dir(s.docs()).unwrap().next().is_none(), "nenhum arquivo exportado");
}

#[test]
fn olhar_nunca_grava() {
    let mut s = Sistema::povoado();
    let antes = foto(&s.a.c);
    for url in GRAVAM.iter().chain(&CONSULTAS).chain(&EDICOES).filter(|u| **u != "/sair") {
        let p = s.abrir(url);
        assert!(matches!(p.status, 200 | 404), "{url}: {}", p.texto);
    }
    assert_eq!(diferencas(&antes, &foto(&s.a.c), &[]), Vec::<String>::new());
}

#[test]
fn senha_primeiro_acesso_troca_e_usuarios() {
    let mut s = Sistema::vazio();
    let criar =
        |s: &mut Sistema, nome: &str, senha: &str| s.enviar("/primeiro-acesso", &[("nome", nome), ("senha", senha), ("repetida", senha)]);
    assert!(criar(&mut s, "  ", "segredo1").texto.contains("Informe o nome"));
    assert!(criar(&mut s, "rita", "curta").texto.contains("pelo menos 6"));
    criar(&mut s, "rita", "segredo1");
    assert_eq!(s.a.usuario.as_deref(), Some("rita"));
    s.enviar("/config/usuarios", &[("nome", "bia"), ("senha", "segredo1"), ("repetida", "segredo1")]);
    assert!(s
        .enviar("/config/usuarios", &[("nome", "RITA"), ("senha", "segredo1"), ("repetida", "segredo1")])
        .texto
        .contains("Já existe um usuário"));
    let senhas: Vec<String> = crate::comum::lista(&s.a.c, "SELECT senha FROM usuarios ORDER BY id");
    assert!(senhas.iter().all(|h| h.starts_with("$argon2id$") && !h.contains("segredo1")));
    assert_ne!(senhas[0], senhas[1], "senhas iguais, sal diferente");

    // Ninguém apaga a si mesmo; apagar outro funciona.
    s.acionar("/config/usuarios/1/excluir");
    assert_eq!(s.n("SELECT count(*) FROM usuarios"), 2);
    s.acionar("/config/usuarios/2/excluir");
    assert_eq!(s.n("SELECT count(*) FROM usuarios"), 1);

    let trocar = |s: &mut Sistema, atual: &str, nova: &str, rep: &str| {
        s.enviar("/config/senha", &[("atual", atual), ("nova", nova), ("repetida", rep)]).texto
    };
    assert!(trocar(&mut s, "errada", "novasenha", "novasenha").contains("atual não confere"));
    assert!(trocar(&mut s, "segredo1", "novasenha", "outra123").contains("não são iguais"));
    assert!(trocar(&mut s, "segredo1", "novasenha", "novasenha").contains("Senha trocada"));

    s.abrir("/sair");
    assert!(s.a.usuario.is_none());
    assert!(s.enviar("/entrar", &[("nome", "rita"), ("senha", "segredo1")]).texto.contains("incorretos"), "a antiga não vale mais");
    assert!(s.enviar("/entrar", &[("nome", "x' OR '1'='1"), ("senha", "x' OR '1'='1")]).texto.contains("incorretos"));
    assert!(s.a.usuario.is_none());
    s.enviar("/entrar", &[("nome", " RITA "), ("senha", "novasenha")]);
    assert_eq!(s.a.usuario.as_deref(), Some("rita"));
}

#[test]
fn nao_se_mexe_em_item_de_outro_registro_pelo_endereco() {
    let mut s = Sistema::povoado();
    let outra = s.apolice(2, 0, 365);
    let antes = foto(&s.a.c);
    for t in ["veiculos", "riscos", "coberturas", "detalhes", "parcelas"] {
        assert_eq!(s.abrir(&format!("/seguros/{outra}/{t}/1")).status, 404, "{t}");
        assert_eq!(s.gravar(&format!("/seguros/{outra}/{t}/1"), &[("descricao", "invadido"), ("local", "invadido")]).status, 404, "{t}");
        s.acionar(&format!("/seguros/{outra}/{t}/1/excluir"));
    }
    for t in ["telefones", "enderecos", "contas"] {
        assert_eq!(s.gravar(&format!("/clientes/2/{t}/1"), &[("numero", "1")]).status, 404, "{t}");
        s.acionar(&format!("/clientes/2/{t}/1/excluir"));
    }
    s.sql("INSERT INTO clientes(id,nome,nome_busca) VALUES(9,'x','x')");
    s.acionar("/clientes/9/vinculos/1/excluir");
    s.sql("DELETE FROM clientes WHERE id=9");
    assert_eq!(diferencas(&antes, &foto(&s.a.c), &[]), Vec::<String>::new());
}

const HOSTIS: [&str; 10] = [
    "Robert'); DROP TABLE clientes;--",
    "\" OR \"\"=\"",
    "<script>alert(1)</script>",
    "\"><img src=x onerror=alert(1)>",
    "%%%___",
    "barra \\ e ; ponto",
    "=HYPERLINK(\"http://x\")",
    "emoji 🎉 e ção",
    "&amp;lt;",
    "a+b=c&d#e?f",
];

#[test]
fn texto_hostil_e_so_texto() {
    let mut s = Sistema::povoado();
    let longo = "ç".repeat(20_000);
    let tabelas = s.n("SELECT count(*) FROM sqlite_master");
    for nome in HOSTIS.iter().copied().chain([longo.as_str()]) {
        let p = s.enviar("/clientes/novo", &[("nome", nome), ("pessoa", "F"), ("obs", nome), ("contato", nome)]);
        assert!(p.destino.starts_with("/clientes/"), "{nome:.40}: {:.200}", p.texto);
        assert_eq!(s.um::<String>("SELECT nome FROM clientes ORDER BY id DESC LIMIT 1"), nome, "gravado como digitado");
        for url in ["/clientes", "/seguros", "/comissoes", "/cadastros/ramos", "/cadastros/cep", "/legado", "/relatorios/clientes"] {
            let q: String = nome.chars().take(60).collect();
            // O mesmo texto hostil na busca, na data e no filtro de situação.
            let p = s.abrir(&format!("{url}?q={c}&de={c}&situacao={c}", c = codificar(&q)));
            assert_eq!(p.status, 200, "{url} {nome:.40}: {:.200}", p.texto);
        }
    }
    assert_eq!(s.n("SELECT count(*) FROM sqlite_master"), tabelas);
    assert_eq!(invariantes(&s.a.c), Vec::<String>::new());
}

/// Endereços e formulários inventados: podem ser recusados, nunca quebrar.
#[test]
fn enderecos_sorteados_nao_quebram_nada() {
    const RAIZ: [&str; 11] =
        ["clientes", "seguros", "parcelas", "comissoes", "sinistros", "agenda", "relatorios", "cadastros", "legado", "config", ""];
    const PARTES: [&str; 34] = [
        "1",
        "2",
        "999",
        "-1",
        "0",
        "abc",
        "novo",
        "editar",
        "excluir",
        "unir",
        "renovar",
        "parcelar",
        "pagar",
        "feito",
        "vinculos",
        "telefones",
        "enderecos",
        "contas",
        "veiculos",
        "riscos",
        "coberturas",
        "detalhes",
        "planilha",
        "etiquetas",
        "lotes",
        "cep",
        "seguradoras",
        "ramos",
        "formas",
        "contatos",
        "senha",
        "usuarios",
        "%00",
        "'",
    ];
    const CONSULTA: [&str; 9] =
        ["", "q=a", "p=2", "p=-1", "cliente=1", "seguro=1", "situacao=renovar", "de=xx", "de=01/01/2020&ate=31/12/2030"];
    const CAMPOS: [&str; 14] = [
        "nome",
        "pessoa",
        "tipo",
        "numero",
        "data",
        "titulo",
        "inicio",
        "termino",
        "parente",
        "ramo_id",
        "seguradora_id",
        "qt_parcelas",
        "destino",
        "vencimento",
    ];
    const VALORES: [&str; 10] = ["", "1", "-1", "999999999999", "01/01/2026", "F", "N", "abc", "'\"<>", "1.234,56"];
    let mut s = Sistema::povoado();
    let mut sorte = Sorte(99);
    let sortear = |sorte: &mut Sorte| {
        let mut u = format!("/{}", sorte.um(&RAIZ));
        for _ in 0..sorte.n(4) {
            u = format!("{u}/{}", sorte.um(&PARTES));
        }
        format!("{u}?{}", sorte.um(&CONSULTA))
    };
    for i in 0..600 {
        let url = sortear(&mut sorte);
        let antes = if i % 6 == 0 { Some(foto(&s.a.c)) } else { None };
        let p = s.abrir(&url);
        assert!(matches!(p.status, 200 | 404), "GET {url}: {}", p.texto);
        if let Some(antes) = antes {
            assert_eq!(diferencas(&antes, &foto(&s.a.c), &[]), Vec::<String>::new(), "GET {url} gravou");
        }
    }
    for _ in 0..600 {
        let url = sortear(&mut sorte);
        // Estes trocam o banco inteiro ou encerram a sessão; têm testes próprios.
        if url.starts_with("/config/importar") || url.starts_with("/config/restaurar") {
            continue;
        }
        let campos: Vec<(&str, &str)> = (0..sorte.n(8)).map(|_| (*sorte.um(&CAMPOS), *sorte.um(&VALORES))).collect();
        let antes = s.escritas();
        let p = s.gravar(&url, &campos);
        let barrado_pelo_banco = p.status == 500 && p.texto.contains("constraint failed");
        assert!(matches!(p.status, 200 | 404) || barrado_pelo_banco, "POST {url} {campos:?}: {}", p.texto);
        if s.escritas() != antes {
            assert_eq!(invariantes(&s.a.c), Vec::<String>::new(), "POST {url} {campos:?}");
        }
    }
    assert_eq!(s.a.usuario.as_deref(), Some("teste"));
}

#[test]
fn consulta_ao_sics_antigo_so_le() {
    let mut s = Sistema::povoado();
    let f = Falsa::default()
        .com("clientes", &[("cd_cliente", "1"), ("nm_cliente", "ANA PROVA"), ("x\"y", "coluna esquisita")])
        .com("tabela\"estranha", &[("a", "1")]);
    let arq = s.dados().join("legado.db");
    let (_, l) = unir(vec![f.sics("v")]);
    sicsopen_nucleo::banco::copiar(&l, &arq).unwrap();
    let antes = std::fs::read(&arq).unwrap();

    assert!(s.ver("/legado").contains("clientes"));
    assert!(s.ver("/legado/clientes").contains("ANA PROVA"));
    assert!(s.ver("/legado/clientes?q=ana").contains("ANA PROVA"));
    assert!(!s.ver("/legado/clientes?q=nada").contains("ANA PROVA"));
    for hostil in ["'; DELETE FROM clientes;--", "%", "\"", "a'b"] {
        s.ver(&format!("/legado?q={}", codificar(hostil)));
        s.ver(&format!("/legado/clientes?q={}&fonte={0}", codificar(hostil)));
    }
    assert!(s.ver(&format!("/legado/{}", codificar("tabela\"estranha"))).contains("1"));
    for tabela in ["sqlite_master", "_fontes", "usuarios", "clientes;DROP TABLE clientes"] {
        assert_eq!(s.abrir(&format!("/legado/{}", codificar(tabela))).status, 404, "{tabela}");
    }
    assert_eq!(std::fs::read(&arq).unwrap(), antes, "nem um byte mudou");
    assert_eq!(um::<i64>(&l, "SELECT count(*) FROM clientes"), 1);
}
