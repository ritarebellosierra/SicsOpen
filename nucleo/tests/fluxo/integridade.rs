//! Excluir, unir e uma longa sequência de operações sem quebrar o banco.

use crate::comum::{arquivo_integro, diferencas, foto, invariantes, lista, Sistema, Sorte};

#[test]
fn excluir_apolice_leva_os_dependentes_e_preserva_o_financeiro() {
    let mut s = Sistema::povoado();
    let outra = s.apolice(2, 0, 365);
    let antes = foto(&s.a.c);
    assert!(s.ver("/seguros/1/excluir").contains("Excluir esta apólice?"), "antes, pergunta");
    assert!(diferencas(&antes, &foto(&s.a.c), &[]).is_empty());
    s.acionar("/seguros/1/excluir");
    for t in ["veiculos", "riscos", "coberturas", "detalhes", "parcelas", "sinistros"] {
        assert_eq!(s.n(&format!("SELECT count(*) FROM {t}")), 0, "{t}");
    }
    assert_eq!(s.n("SELECT count(*) FROM comissoes WHERE seguro_id IS NULL AND valor_c=7750"), 1, "o dinheiro recebido fica registrado");
    assert_eq!(s.n("SELECT count(*) FROM divergencias WHERE entidade='seguro'"), 0);
    assert_eq!(lista::<i64>(&s.a.c, "SELECT id FROM seguros"), [outra]);
    assert_eq!(s.n("SELECT count(*) FROM clientes"), 2);
    assert_eq!(invariantes(&s.a.c), Vec::<String>::new());
}

#[test]
fn cliente_com_apolice_nao_pode_ser_excluido() {
    let mut s = Sistema::povoado();
    let antes = foto(&s.a.c);
    assert!(s.acionar("/clientes/1/excluir").texto.contains("não pode ser excluído"));
    assert_eq!(diferencas(&antes, &foto(&s.a.c), &[]), Vec::<String>::new());
    // O parente, sem apólice, sai e leva só o que é dele.
    s.sql("INSERT INTO telefones(cliente_id,numero) VALUES(2,'1'); INSERT INTO divergencias(entidade,registro_id,campo,valor,fonte) VALUES('cliente',2,'x','y',1)");
    s.acionar("/clientes/2/excluir");
    assert_eq!(s.n("SELECT count(*) FROM clientes"), 1);
    assert_eq!(s.n("SELECT count(*) FROM vinculos"), 0, "o vínculo some dos dois lados");
    assert_eq!(s.n("SELECT count(*) FROM telefones"), 1);
    assert_eq!(invariantes(&s.a.c), Vec::<String>::new());
}

#[test]
fn unir_move_tudo_e_completa_so_o_que_falta() {
    let mut s = Sistema::povoado();
    // 3 é o cadastro que fica; 1 (completo, com apólice) é o repetido.
    s.sql(
        "INSERT INTO clientes(id,nome,nome_busca,email,obs) VALUES(3,'Jose Repetido','jose repetido','fica@x.com','nota do que fica');
         INSERT INTO telefones(cliente_id,ddd,numero) VALUES(3,'21','999990000');
         INSERT INTO vinculos(cliente_id,parente_id,tipo) VALUES(3,2,'IRMÃO'),(1,3,'ELE MESMO');",
    );
    let dependentes =
        |s: &Sistema| (s.n("SELECT count(*) FROM seguros"), s.n("SELECT count(*) FROM parcelas"), s.n("SELECT count(*) FROM sinistros"));
    let antes = dependentes(&s);
    let fotografia = foto(&s.a.c);
    assert!(s.ver("/clientes/3/unir/1").contains("Unir cadastros repetidos?"));
    assert!(diferencas(&fotografia, &foto(&s.a.c), &[]).is_empty(), "a pergunta não grava");
    s.acionar("/clientes/3/unir/1");
    assert_eq!(dependentes(&s), antes, "nenhuma apólice, parcela ou sinistro se perde");
    assert_eq!(lista::<i64>(&s.a.c, "SELECT id FROM clientes ORDER BY id"), [2, 3]);
    assert_eq!(s.n("SELECT cliente_id FROM seguros WHERE id=1"), 3);
    for t in ["enderecos", "contas", "telefones"] {
        assert_eq!(s.n(&format!("SELECT count(*) FROM {t} WHERE cliente_id=3")), 1, "{t}");
    }
    assert_eq!(s.n("SELECT count(*) FROM vinculos"), 1, "sem vínculo repetido nem consigo mesmo");
    assert_eq!(s.n("SELECT count(*) FROM divergencias WHERE entidade='cliente' AND registro_id=3"), 1);
    assert_eq!(
        s.um::<String>("SELECT doc||'|'||rg||'|'||nascimento FROM clientes WHERE id=3"),
        "52998224725|12.345-X|1980-02-29",
        "vazios preenchidos"
    );
    // Em conflito vale o cadastro mantido; o outro valor não é guardado.
    assert_eq!(s.um::<String>("SELECT nome||'|'||email FROM clientes WHERE id=3"), "Jose Repetido|fica@x.com");
    let obs: String = s.um("SELECT obs FROM clientes WHERE id=3");
    assert!(obs.starts_with("nota do que fica\n1ª linha"), "{obs}");
    assert_eq!(invariantes(&s.a.c), Vec::<String>::new());
}

#[test]
fn unir_consigo_mesmo_ou_com_inexistente_nao_faz_nada() {
    let mut s = Sistema::povoado();
    let antes = foto(&s.a.c);
    for url in ["/clientes/1/unir/1", "/clientes/1/unir/999", "/clientes/999/unir/1", "/clientes/1/unir/abc"] {
        assert_eq!(s.gravar(url, &[] as &[(&str, &str)]).status, 404, "{url}");
    }
    assert_eq!(diferencas(&antes, &foto(&s.a.c), &[]), Vec::<String>::new());
}

#[test]
fn vinculo_nao_aceita_a_propria_pessoa_nem_quem_nao_existe() {
    let mut s = Sistema::povoado();
    let antes = foto(&s.a.c);
    s.enviar("/clientes/1/vinculos", &[("parente", "1")]);
    assert_eq!(s.gravar("/clientes/1/vinculos", &[("parente", "999")]).status, 500);
    assert_eq!(diferencas(&antes, &foto(&s.a.c), &[]), Vec::<String>::new());
    s.enviar("/clientes/1/vinculos", &[("parente", "2"), ("tipo", "sócio")]);
    assert_eq!(s.um::<String>("SELECT group_concat(tipo) FROM vinculos"), "sócio", "repetir só atualiza");
}

#[test]
fn cadastro_em_uso_nao_pode_ser_excluido() {
    let mut s = Sistema::povoado();
    for url in ["/cadastros/seguradoras/1", "/cadastros/ramos/1", "/cadastros/formas/1"] {
        assert!(s.acionar(&format!("{url}/excluir")).texto.contains("não pode ser excluído"), "{url}");
    }
    assert_eq!(s.n("SELECT (SELECT count(*) FROM seguradoras)+(SELECT count(*) FROM ramos)+(SELECT count(*) FROM formas_pagamento)"), 3);
}

/// Usa o programa às cegas por centenas de passos e confere as regras a cada um.
#[test]
fn centenas_de_operacoes_sorteadas_mantem_o_banco_integro() {
    for semente in [7, 1234] {
        let mut s = Sistema::povoado();
        s.sql("UPDATE seguros SET cancelado=0,nao_renovar=0");
        let mut sorte = Sorte(semente);
        let mut feitas = std::collections::BTreeSet::new();
        let mut gravaram = 0;
        for passo in 0..250 {
            let algum = |s: &Sistema, sorte: &mut Sorte, t: &str| -> i64 {
                let v: Vec<i64> = lista(&s.a.c, &format!("SELECT id FROM {t} ORDER BY id"));
                if v.is_empty() {
                    999
                } else {
                    *sorte.um(&v)
                }
            };
            let (c, c2, a) = (algum(&s, &mut sorte, "clientes"), algum(&s, &mut sorte, "clientes"), algum(&s, &mut sorte, "seguros"));
            let nome = format!("Sorteado {semente} {passo} ção");
            let op = sorte.n(14);
            let antes = s.escritas();
            let p = match op {
                0 => s.gravar("/clientes/novo", &[("nome", nome.as_str()), ("pessoa", "F")]),
                1 => s.gravar(
                    &format!("/seguros/novo?cliente={c}"),
                    &[
                        ("tipo", "N"),
                        ("ramo_id", "1"),
                        ("seguradora_id", "1"),
                        ("inicio", "31/01/2026"),
                        ("termino", "31/01/2027"),
                        ("premio_liquido_c", "123,45"),
                        ("qt_parcelas", "7"),
                    ],
                ),
                2 => s.gravar(&format!("/seguros/{a}/renovar"), &[("", "")]),
                3 => s.gravar(&format!("/seguros/{a}/parcelar"), &[("", "")]),
                4 => {
                    let x = algum(&s, &mut sorte, "parcelas");
                    s.gravar(&format!("/parcelas/{x}/pagar"), &[("", "")])
                }
                5 => s.gravar(&format!("/seguros/{a}/excluir"), &[("", "")]),
                6 => s.gravar(&format!("/clientes/{c}/excluir"), &[("", "")]),
                7 => s.gravar(&format!("/clientes/{c}/unir/{c2}"), &[("", "")]),
                8 => s.gravar(&format!("/clientes/{c}/vinculos"), &[("parente", c2.to_string().as_str()), ("tipo", "primo")]),
                9 => s.gravar(&format!("/clientes/{c}/telefones/novo"), &[("numero", "22223333"), ("atual", "1")]),
                10 => s.gravar(&format!("/sinistros/novo?seguro={a}"), &[("ocorrencia", "01/01/2026")]),
                11 => s.gravar(&format!("/seguros/{a}/detalhes/novo"), &[("grupo", "G"), ("nome", nome.as_str())]),
                12 => {
                    let campos = if s.n(&format!("SELECT count(*) FROM clientes WHERE id={c}")) == 1 {
                        s.formulario(&format!("/clientes/{c}/editar"))
                    } else {
                        Vec::new()
                    };
                    s.gravar(&format!("/clientes/{c}/editar"), &campos)
                }
                _ => {
                    let x = algum(&s, &mut sorte, "enderecos");
                    s.gravar(&format!("/clientes/{c}/enderecos/{x}/excluir"), &[("", "")])
                }
            };
            feitas.insert(op);
            // Excluir ou unir o que sumiu devolve 404; nada pode dar erro interno.
            assert!(matches!(p.status, 200 | 404), "semente {semente} passo {passo} op {op}: {}", p.texto);
            if s.escritas() != antes {
                gravaram += 1;
                assert_eq!(invariantes(&s.a.c), Vec::<String>::new(), "semente {semente} passo {passo} op {op}");
            }
        }
        assert_eq!(feitas.len(), 14, "todas as operações sorteadas");
        assert!(gravaram > 100, "o sorteio precisa exercitar gravações, não só recusas: {gravaram}");
        assert!(arquivo_integro(&s.a.c));
        assert!(s.n("SELECT count(*) FROM seguros") > 0);
        s.ver("/");
    }
}

/// Cada registro aparece em uma página, e só em uma, mesmo com empates.
#[test]
fn paginacao_nao_repete_nem_perde_registros() {
    let mut s = Sistema::povoado();
    for i in 0..95 {
        let c = s.cliente("Empate Geral");
        let a = s.apolice(c, -10, 100);
        s.inserir("INSERT INTO sinistros(seguro_id,ocorrencia) VALUES(?1,'2026-01-01')", [a]);
        s.sql("INSERT INTO agenda(data,titulo) VALUES('2026-01-01','igual'); INSERT INTO ramos(nome) VALUES('empate')");
        s.inserir("INSERT INTO parcelas(seguro_id,numero,vencimento,valor_c) VALUES(?1,?2,'2026-01-01',1)", rusqlite::params![a, i + 1]);
    }
    for (url, prefixo, tabela) in [
        ("/clientes?q=empate", "/clientes/", "clientes WHERE nome='Empate Geral'"),
        ("/seguros?q=empate", "/seguros/", "seguros s WHERE s.id>1"),
        ("/sinistros", "/sinistros/", "sinistros"),
        ("/agenda", "/agenda/", "agenda WHERE feito=0"),
        ("/cadastros/ramos", "/cadastros/ramos/", "ramos"),
    ] {
        let total = s.n(&format!("SELECT count(*) FROM {tabela}"));
        let mut vistos = Vec::new();
        for pagina in 1..=(total + 39) / 40 {
            let sep = if url.contains('?') { '&' } else { '?' };
            vistos.extend(s.abrir(&format!("{url}{sep}p={pagina}")).ids(prefixo));
        }
        let repetidos = vistos.len();
        vistos.sort_unstable();
        vistos.dedup();
        assert_eq!((vistos.len() as i64, repetidos as i64), (total, total), "{url}");
    }
}

// ------------------------------------------------------------ regressões

#[test]
fn excluir_seguradora_usada_no_historico_avisa_sem_erro() {
    let mut s = Sistema::povoado();
    s.sql("INSERT INTO seguradoras(id,codigo,nome) VALUES(2,'2','Antiga'); UPDATE seguros SET seguradora_anterior_id=2");
    let p = s.acionar("/cadastros/seguradoras/2/excluir");
    assert_eq!(p.status, 200, "{}", p.texto);
    assert!(p.texto.contains("não pode ser excluído"));
}

#[test]
fn unir_preserva_telefones_de_ddd_diferente() {
    let mut s = Sistema::povoado();
    s.sql("INSERT INTO telefones(cliente_id,ddd,numero) VALUES(2,'11','999990000')");
    s.acionar("/clientes/1/unir/2");
    assert_eq!(s.n("SELECT count(*) FROM telefones WHERE cliente_id=1"), 2);
}
