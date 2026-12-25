//! Telas de gravação: o que se digita é o que fica, e salvar sem mexer não muda nada.

use crate::comum::{diferencas, foto, invariantes, Sistema};

/// Endereço do formulário de cada tipo de registro do cenário povoado.
pub const EDICOES: [&str; 16] = [
    "/clientes/1/editar",
    "/clientes/1/enderecos/1",
    "/clientes/1/telefones/1",
    "/clientes/1/contas/1",
    "/seguros/1/editar",
    "/seguros/1/veiculos/1",
    "/seguros/1/riscos/1",
    "/seguros/1/coberturas/1",
    "/seguros/1/detalhes/1",
    "/seguros/1/parcelas/1",
    "/sinistros/1",
    "/agenda/1",
    "/cadastros/seguradoras/1",
    "/cadastros/ramos/1",
    "/cadastros/formas/1",
    "/cadastros/contatos/1",
];

#[test]
fn abrir_e_salvar_sem_mexer_nao_altera_nenhum_dado() {
    let mut s = Sistema::povoado();
    for url in EDICOES {
        let campos = s.formulario(url);
        let antes = foto(&s.a.c);
        let p = s.gravar(url, &campos);
        assert!(!p.destino.is_empty(), "{url} recusou o que ele mesmo mostrou: {}", p.texto);
        assert_eq!(diferencas(&antes, &foto(&s.a.c), &["alterado_em"]), Vec::<String>::new(), "{url}");
    }
    assert_eq!(invariantes(&s.a.c), Vec::<String>::new());
}

/// Cria um registro pelo formulário e devolve as colunas gravadas.
fn criar(s: &mut Sistema, url: &str, tabela: &str, campos: &[(&str, &str)], colunas: &str) -> String {
    let p = s.gravar(url, campos);
    assert!(!p.destino.is_empty(), "{url}: {}", p.texto);
    let q = format!("SELECT {colunas} FROM {tabela} ORDER BY id DESC LIMIT 1");
    s.a.c
        .query_row(&q, [], |r| {
            (0..r.as_ref().column_count())
                .map(|i| r.get::<_, rusqlite::types::Value>(i).map(|v| sicsopen_nucleo::legado::texto_de(&v)))
                .collect::<Result<Vec<_>, _>>()
        })
        .unwrap_or_else(|e| panic!("{q}: {e}"))
        .join("|")
}

#[test]
fn o_que_se_digita_e_convertido_ao_gravar() {
    let mut s = Sistema::povoado();
    let c = criar(
        &mut s,
        "/clientes/novo",
        "clientes",
        &[
            ("nome", "  Ítalo  Araújo  "),
            ("pessoa", "J"),
            ("doc", "11.222.333/0001-81"),
            ("nascimento", "05031999"),
            ("email", "A@B.COM.BR"),
            ("obs", "a\r\nb"),
        ],
        "nome,nome_busca,pessoa,doc,nascimento,email,obs",
    );
    assert_eq!(c, "Ítalo  Araújo|italo araujo|J|11222333000181|1999-03-05|a@b.com.br|a\nb");
    let e = criar(
        &mut s,
        "/clientes/1/enderecos/novo",
        "enderecos",
        &[("logradouro", "Rua B"), ("cep", "20.000-123"), ("uf", "SP")],
        "cliente_id,logradouro,cep,uf,atual",
    );
    assert_eq!(e, "1|Rua B|20000123|SP|0");
    let t = criar(
        &mut s,
        "/clientes/1/telefones/novo",
        "telefones",
        &[("ddd", "(21)"), ("numero", "98888-7777"), ("atual", "1")],
        "ddd,numero,atual",
    );
    assert_eq!(t, "21|988887777|1");
    let v = criar(
        &mut s,
        "/seguros/1/veiculos/novo",
        "veiculos",
        &[
            ("descricao", "Gol"),
            ("placa", "abc-1d23"),
            ("chassi", "9bw zzz-1"),
            ("renavam", "12.345"),
            ("premio_c", "R$ 1.234,56"),
            ("franquia_c", "1500"),
            ("is_casco_c", "50.000"),
        ],
        "seguro_id,placa,chassi,renavam,premio_c,franquia_c,is_casco_c,ano_fab",
    );
    assert_eq!(v, "1|ABC1D23|9BWZZZ1|12345|123456|150000|5000000|0");
    let p = criar(
        &mut s,
        "/seguros/1/parcelas/novo",
        "parcelas",
        &[("numero", "2"), ("vencimento", "28/02/2025"), ("valor_c", "0,01")],
        "numero,vencimento,valor_c,pago_em,situacao_legado",
    );
    assert_eq!(p, "2|2025-02-28|1||");
    let a = criar(&mut s, "/agenda/novo", "agenda", &[("titulo", "x"), ("data", "1/2/26"), ("hora", "930")], "data,hora,feito");
    assert_eq!(a, "2026-02-01|09:30|0");
    let x = criar(
        &mut s,
        "/sinistros/novo?seguro=1",
        "sinistros",
        &[("ocorrencia", "10/10/2025"), ("terceiros", "1"), ("estimado_c", "2.000,5")],
        "seguro_id,ocorrencia,terceiros,estimado_c",
    );
    assert_eq!(x, "1|2025-10-10|1|200050");
    assert_eq!(invariantes(&s.a.c), Vec::<String>::new());
}

#[test]
fn entrada_invalida_nao_grava_e_devolve_o_que_foi_digitado() {
    let mut s = Sistema::povoado();
    let casos: &[(&str, &[(&str, &str)], &str)] = &[
        ("/clientes/novo", &[("pessoa", "F")], "Preencha este campo"),
        ("/clientes/novo", &[("nome", "digitado"), ("pessoa", "X")], "Escolha uma opção"),
        ("/clientes/novo", &[("nome", "digitado"), ("pessoa", "F"), ("doc", "111.111.111-11")], "CPF/CNPJ inválido"),
        ("/clientes/novo", &[("nome", "digitado"), ("pessoa", "F"), ("doc", "529.982.247-25")], "Este documento já é de"),
        ("/clientes/1/enderecos/novo", &[("logradouro", "digitado"), ("cep", "123")], "O CEP tem 8 números"),
        ("/clientes/1/telefones/novo", &[("numero", "digitado")], "Digite só números"),
        ("/seguros/1/parcelas/novo", &[("numero", "1"), ("vencimento", "01/01/2026"), ("meio", "digitado")], "Já existe esta parcela"),
        ("/seguros/1/parcelas/novo", &[("numero", "9"), ("vencimento", "31/04/2026"), ("meio", "digitado")], "Data inválida"),
        ("/seguros/1/coberturas/novo", &[("descricao", "digitado"), ("is_c", "1,2,3")], "Valor inválido"),
        ("/cadastros/seguradoras/novo", &[("nome", "digitado"), ("codigo", "00001")], "Já existe uma seguradora"),
        ("/agenda/novo", &[("titulo", "digitado"), ("data", "01/01/2026"), ("hora", "25:00")], "Hora inválida"),
    ];
    let antes = foto(&s.a.c);
    for (url, campos, aviso) in casos {
        let p = s.gravar(url, campos);
        assert_eq!(p.status, 200, "{url}");
        assert!(p.destino.is_empty() && p.texto.contains(aviso), "{url} {campos:?}: esperava “{aviso}”, veio {}", p.texto);
        for (_, v) in *campos {
            if *v == "digitado" {
                assert!(p.texto.contains("digitado"), "{url} perdeu o que foi digitado");
            }
        }
    }
    assert_eq!(diferencas(&antes, &foto(&s.a.c), &[]), Vec::<String>::new());
}

#[test]
fn referencia_inexistente_e_barrada_pelo_banco() {
    let mut s = Sistema::povoado();
    let mut campos = s.formulario("/seguros/1/editar");
    campos.iter_mut().find(|c| c.0 == "seguradora_id").unwrap().1 = "999".into();
    let antes = foto(&s.a.c);
    let p = s.gravar("/seguros/1/editar", &campos);
    assert!(p.destino.is_empty() && p.status == 500, "{}", p.texto);
    assert_eq!(diferencas(&antes, &foto(&s.a.c), &[]), Vec::<String>::new());
}

#[test]
fn documento_repetido_herdado_do_sics_pode_ser_salvo() {
    let mut s = Sistema::povoado();
    s.sql("UPDATE clientes SET doc='52998224725' WHERE id=2");
    let campos = s.formulario("/clientes/2/editar");
    assert!(!s.gravar("/clientes/2/editar", &campos).destino.is_empty());
}

#[test]
fn renomear_atualiza_a_busca() {
    let mut s = Sistema::povoado();
    let mut campos = s.formulario("/clientes/2/editar");
    campos.iter_mut().find(|c| c.0 == "nome").unwrap().1 = "Márcia Nova".into();
    s.gravar("/clientes/2/editar", &campos);
    assert!(s.ver("/clientes?q=marcia").contains("Márcia Nova"));
    assert!(!s.ver("/clientes?q=maria+parente").contains("Márcia Nova"));
    assert_eq!(invariantes(&s.a.c), Vec::<String>::new());
}

#[test]
fn salvar_nao_arredonda_percentual() {
    let mut s = Sistema::povoado();
    s.sql("UPDATE seguros SET comissao_pc=17.1234 WHERE id=1");
    let campos = s.formulario("/seguros/1/editar");
    s.gravar("/seguros/1/editar", &campos);
    assert_eq!(s.um::<f64>("SELECT comissao_pc FROM seguros WHERE id=1"), 17.1234);
}
