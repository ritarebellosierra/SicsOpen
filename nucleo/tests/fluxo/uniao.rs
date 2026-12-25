//! Do banco antigo ao modelo novo: mapeamento de cada tabela e união das versões.

use crate::comum::{foto, lista, um, unir, Falsa};
use rusqlite::Connection;
use sicsopen_nucleo::importar::Especie;

const CPF_A: &str = "52998224725";
const CPF_B: &str = "11144477735";
const CNPJ: &str = "11222333000181";
const CARTAO: &str = "4111111111111111";

fn linha(c: &Connection, q: &str) -> String {
    c.query_row(q, [], |r| {
        (0..r.as_ref().column_count())
            .map(|i| r.get::<_, rusqlite::types::Value>(i))
            .map(|v| {
                v.map(|v| match v {
                    rusqlite::types::Value::Null => "∅".to_string(),
                    rusqlite::types::Value::Integer(i) => i.to_string(),
                    rusqlite::types::Value::Real(f) => f.to_string(),
                    rusqlite::types::Value::Text(s) => s,
                    rusqlite::types::Value::Blob(b) => format!("{b:?}"),
                })
            })
            .collect::<Result<Vec<_>, _>>()
            .map(|v| v.join("|"))
    })
    .unwrap_or_else(|e| panic!("{q}: {e}"))
}

fn todas(c: &Connection, q: &str) -> Vec<String> {
    lista(c, q)
}

/// Uma versão do SICS com uma linha em cada tabela que a importação lê.
fn completa() -> Falsa {
    let p10: [(&str, &str); 2] = [("cd_controle_proposta", "10"), ("cd_sequencia_endosso", "0")];
    let p11: [(&str, &str); 2] = [("cd_controle_proposta", "11"), ("cd_sequencia_endosso", "0")];
    let p12: [(&str, &str); 2] = [("cd_controle_proposta", "12"), ("cd_sequencia_endosso", "0")];
    let com = |p: [(&'static str, &'static str); 2], mais: &[(&'static str, &'static str)]| -> Vec<(&'static str, &'static str)> {
        p.iter().chain(mais).copied().collect()
    };
    let geral =
        |f: Falsa, chave: &str, v: &str, s: &str| f.com("cadgerais", &[("cadgeraischv", chave), ("cadgeraisvlr", v), ("cadgeraisstr", s)]);
    let mut f = Falsa::default();
    f = geral(f, "PROFISSOES", "1", "ENGENHEIRA");
    f = geral(f, "CADBANCOS", "341", "ITAU");
    f = geral(f, "CADPARENTES", "1", "CONJUGE");
    f = geral(f, "REATIVIDADES", "7", "PADARIA");
    f.com(
        "seguradoras",
        &[
            ("cd_irb", "05886"),
            ("nm_companhia", "SEGURADORA ALFA"),
            ("cd_telefone_1", "22223333"),
            ("cd_telefone_2", "0"),
            ("ds_cidade", "Rio"),
            ("sg_estado", "RJ"),
        ],
    )
    .com("ramos", &[("cd_ramo", "31"), ("ds_ramo", "AUTOMOVEL")])
    .com("ramos", &[("cd_ramo", "14"), ("ds_ramo", "RESIDENCIAL")])
    .com("ramos", &[("cd_ramo", "93"), ("ds_ramo", "VIDA")])
    .com("forma_pagamento", &[("fl_forma_pagamento", "4"), ("ds_forma_pagamento", "CARNE")])
    .com(
        "clientes",
        &[
            ("cd_cliente", "1"),
            ("nm_cliente", "ANA PROVA"),
            ("cd_cgc_cpf", CPF_A),
            ("fl_pessoa", "F"),
            ("dt_nascimento", "1970-01-02"),
            ("sg_sexo", "F"),
            ("sg_estado_civil", "2"),
            ("codatvprof", "1"),
            ("email", "Ana@Exemplo.COM"),
            ("contato", "Rita"),
            ("cd_rg", "123"),
            ("orgexp", "DETRAN"),
            ("dtaexp", "2000-05-05"),
            ("cnhnum", "999"),
            ("cnhctg", "B"),
            ("dt_venc_cnh", "2030-01-01"),
            ("tx_observacao", "obs da ana"),
            ("dh_inclusao", "2010-01-01 10:00:00"),
            ("ds_endereco", "Rua Um, 10"),
            ("ds_bairro", "Centro"),
            ("ds_cidade", "Rio"),
            ("sg_estado", "RJ"),
            ("cd_cep", "20000000"),
        ],
    )
    .com("clientes", &[("cd_cliente", "2"), ("nm_cliente", "BENTO LTDA"), ("cd_cgc_cpf", CNPJ), ("fl_pessoa", "J"), ("sg_sexo", "M")])
    .com(
        "enderecos",
        &[
            ("cd_cliente", "1"),
            ("empresa", "Trabalho"),
            ("endlgdtip", "Av."),
            ("endlgd", "Brasil"),
            ("endnum", "100"),
            ("endcmp", "sala 2"),
            ("endbrr", "Centro"),
            ("endcid", "Rio"),
            ("endufd", "RJ"),
            ("endcep", "20040"),
            ("endcepcmp", "30"),
            ("telddd1", "21"),
            ("teltxt1", "2222-1111"),
            ("cd_faxddd", "21"),
            ("cd_fax", "22221112"),
        ],
    )
    .com("telefones", &[("cd_cliente", "1"), ("dddnum", "021"), ("teltxt", "99999-0001"), ("ramal", "12"), ("recado", "Maria")])
    .com("clientes_bancos", &[("cd_cliente", "1"), ("banco", "341"), ("agencia", "0001"), ("ccorrente", "12345-6")])
    .com("clientes_parentes", &[("cd_cliente", "1"), ("cd_cliente_parente", "2"), ("flgagregado", "1")])
    .com("aplnotrenov", &p11)
    .com(
        "seguros",
        &com(
            p10,
            &[
                ("cd_cliente", "1"),
                ("cd_seguradora_atual", "05886"),
                ("cd_ramo", "31"),
                ("fl_tipo_seguro", "N"),
                ("cd_apolice_atual", "1000"),
                ("cd_proposta", "555"),
                ("dt_emissao_apolice", "2019-12-22"),
                ("dt_inicio_vigencia", "2020-01-01"),
                ("dt_termino_vigencia", "2021-01-01"),
                ("dh_inclusao", "2019-12-20 10:00:00"),
                ("qt_parcelas", "2"),
                ("fl_forma_pagamento", "4"),
                ("cd_susep", "S1"),
                ("vl_custo_apolice", "10"),
                ("vl_adicional_fracionamento", "5,5"),
                ("pc_iof", "7.38"),
                ("obsrecibo", "recibo"),
            ],
        ),
    )
    .com(
        "seguros",
        &com(
            p11,
            &[
                ("cd_cliente", "2"),
                ("cd_seguradora_atual", "05886"),
                ("cd_ramo", "14"),
                ("fl_tipo_seguro", "N"),
                ("cd_apolice_atual", "2000"),
                ("dt_inicio_vigencia", "2020-02-01"),
                ("dt_termino_vigencia", "2021-02-01"),
                ("dh_inclusao", "2020-01-15 10:00:00"),
                ("qt_parcelas", "1"),
            ],
        ),
    )
    .com(
        "seguros",
        &com(
            p12,
            &[
                ("cd_cliente", "1"),
                ("cd_seguradora_atual", "05886"),
                ("cd_ramo", "93"),
                ("fl_tipo_seguro", "N"),
                ("cd_apolice_atual", "3000"),
                ("dt_inicio_vigencia", "2020-03-01"),
                ("dt_termino_vigencia", "2021-03-01"),
                ("dh_inclusao", "2020-02-15 10:00:00"),
            ],
        ),
    )
    .com(
        "seguro_auto",
        &com(
            p10,
            &[
                ("cd_item", "1"),
                ("vclcod", "50"),
                ("cd_chassi_veiculo", "9BWZZZ00000000001"),
                ("cd_placa_veiculo", "abc-1234"),
                ("dt_ano_fabricacao", "2019"),
                ("dt_ano_modelo", "2020"),
                ("vl_is_casco", "50000"),
                ("vl_premio_casco", "100.50"),
                ("vl_premio_rcfdm", "20"),
                ("vl_franquia_obrigatoria", "1500"),
                ("pc_comissao_casco", "15"),
            ],
        ),
    )
    .com("ciaveiculos", &[("vclcia", "05886"), ("vclcod", "50"), ("vcldes", "VOLKSWAGEN GOL")])
    .com("tipo_acessorio", &[("cd_tipo_acessorio", "1"), ("cd_acessorio", "2"), ("ds_acessorio", "SOM")])
    .com("acessorios_auto", &com(p10, &[("cd_item", "1"), ("cd_tipo_acessorio", "1"), ("cd_acessorio", "2"), ("vl_is_acessorio", "500")]))
    .com(
        "seguro_condutor",
        &com(p10, &[("cd_item", "1"), ("nome", "CONDUTOR UM"), ("cpfnum", "123"), ("rgnum", "0"), ("dt_nascimento", "1990-01-01")]),
    )
    .com("seguro_re", &com(p11, &[("cd_item", "1"), ("local_risco", "Rua do Risco, 1"), ("ramatvcod", "7"), ("obs", "galpao")]))
    .com("seguro_re_bens", &com(p11, &[("bemcod", "3")]))
    .com("seguro_re_bens", &com(p11, &[("bemcod", "4")]))
    .com("tipo_cobertura_re2", &[("cb_irb", "05886"), ("cd_ramo", "14"), ("cd_cob", "1"), ("cob_des", "INCENDIO")])
    .com(
        "seguro_re_coberturas",
        &com(p11, &[("cd_item", "1"), ("cd_ramo", "14"), ("cd_cob", "1"), ("cd_is", "100000"), ("cd_premio", "250.75"), ("cd_frq", "10%")]),
    )
    .com("seguro_re_clsbenef", &com(p11, &[("nome", "BANCO X")]))
    .com("seguro_vida", &com(p12, &[("imsvlr", "100000")]))
    .com("seguro_outros", &com(p12, &[("agendes", "observado")]))
    .com("tipo_clausula", &[("cd_irb", "05886"), ("cd_clausula", "7"), ("ds_clausula", "CARRO RESERVA")])
    .com("seguro_clausulas", &com(p10, &[("cd_clausula", "7"), ("clsvlr", "30"), ("clstxt", "15 dias")]))
    .com("clausulas", &com(p11, &[("cd_clausula", "9"), ("clstxt", "texto livre")]))
    .com("questao", &[("cia", "05886"), ("cd_ramo", "31"), ("cd_questao", "1"), ("ds_questao", "Usa garagem?")])
    .com("tipo_resp_questao", &[("cia", "05886"), ("cd_ramo", "31"), ("cd_questao", "1"), ("cd_resposta", "2"), ("ds_resposta", "Sim")])
    .com("seguro_questao", &com(p10, &[("cd_questao", "1"), ("flgtipresp", "C"), ("cd_resp", "2")]))
    .com(
        "cheques",
        &com(
            p10,
            &[("cd_sequencia_parcela", "1"), ("dt_cheque", "2020-01-10"), ("vl_cheque", "55.25"), ("flgpgt", "3"), ("cd_cartao", CARTAO)],
        ),
    )
    .com(
        "cheques",
        &com(
            p10,
            &[
                ("cd_sequencia_parcela", "2"),
                ("dt_cheque", "2020-02-10"),
                ("vl_cheque", "55.25"),
                ("flgpgt", "4"),
                ("cd_banco", "341"),
                ("cd_cheque", "9"),
            ],
        ),
    )
    .com(
        "parcelas",
        &com(
            p10,
            &[
                ("nr_parcela", "1"),
                ("vl_parcela", "99"),
                ("vl_comissao_a_receber", "8.28"),
                ("vl_comissao_recebido", "8.28"),
                ("dt_pagamento", "2020-02-01"),
            ],
        ),
    )
    .com("parcelas", &com(p11, &[("nr_parcela", "1"), ("vl_parcela", "250.75")]))
    .com(
        "comissoes_capa",
        &[
            ("cd_seguradora", "05886"),
            ("cd_numero_lote", "L1"),
            ("dt_baixa", "2020-02-01"),
            ("vlrcomissbruta", "100"),
            ("vlrirf", "1.5"),
            ("vlriss", "2"),
            ("vlrcomissliq", "96.5"),
        ],
    )
    .com(
        "comissoes",
        &[
            ("cd_seguradora", "05886"),
            ("cd_numero_lote", "L1"),
            ("cd_item_lote", "1"),
            ("fl_tipo_documento", "A"),
            ("cd_documento", "1000"),
            ("dt_baixa", "2020-02-01"),
            ("vl_comissao_credito", "8.28"),
        ],
    )
    .com(
        "comissoes",
        &[
            ("cd_seguradora", "05886"),
            ("cd_numero_lote", "L1"),
            ("cd_item_lote", "2"),
            ("fl_tipo_documento", "P"),
            ("cd_documento", "555"),
            ("dt_baixa", "2020-02-01"),
            ("vl_comissao_credito", "1"),
            ("vl_comissao_debito", "-3"),
        ],
    )
    .com(
        "comissoes",
        &[
            ("cd_seguradora", "05886"),
            ("cd_numero_lote", "L1"),
            ("cd_item_lote", "3"),
            ("fl_tipo_documento", "A"),
            ("cd_documento", "999999"),
            ("dt_baixa", "2020-02-01"),
            ("vl_comissao_credito", "2"),
        ],
    )
    .com(
        "sinistros_historico",
        &com(p10, &[("cd_item", "1"), ("cd_sinistro", "77"), ("dt_historico", "2020-06-02"), ("ds_historico", "vistoria")]),
    )
    .com(
        "sinistros",
        &com(
            p10,
            &[
                ("cd_item", "1"),
                ("cd_sinistro", "77"),
                ("ds_historico", "batida"),
                ("numaviso", "5"),
                ("anoaviso", "2020"),
                ("dt_aviso", "2020-06-01"),
                ("dt_ocorrencia", "2020-05-30"),
                ("dt_indenizacao", "2020-07-01"),
                ("vl_sinistro", "3000"),
                ("vl_indenizado", "2500"),
                ("vl_franquia", "1500"),
                ("fl_terceiros", "S"),
                ("ds_oficina", "Oficina"),
            ],
        ),
    )
    .com("agenda", &[("dtagenda", "2020-03-01"), ("titulo", "Ligar"), ("descom", "renovar"), ("hora", "930")])
    .com("agendatel", &[("nome", "Guincho"), ("teltxt", "0800"), ("email", "g@x.com")])
    .com("usuarios", &[("id_usuario", "X"), ("cd_senha", "SEGREDO-1")])
    .com("snh", &[("a", "SEGREDO-2")])
}

fn base_cep() -> Falsa {
    Falsa::default().com("cep_loc", &[("nome_local", "SÃO JOSÉ"), ("cep8_local", "12000000"), ("uf_local", "SP")])
}

#[test]
fn cliente_endereco_telefone_conta_e_parente() {
    let (c, _) = unir(vec![completa().sics("v")]);
    assert_eq!(
        linha(&c, "SELECT nome,doc,pessoa,nascimento,sexo,estado_civil,profissao,email,contato,rg,rg_orgao,rg_data,cnh,cnh_categoria,cnh_vencimento,obs,criado_em,cod_legado FROM clientes WHERE nome='ANA PROVA'"),
        format!("ANA PROVA|{CPF_A}|F|1970-01-02|F|S|ENGENHEIRA|ana@exemplo.com|Rita|123|DETRAN|2000-05-05|999|B|2030-01-01|obs da ana|2010-01-01 10:00:00|1")
    );
    // Empresa não tem sexo nem estado civil, mesmo que o SICS tenha gravado.
    assert_eq!(linha(&c, "SELECT doc,pessoa,sexo,estado_civil FROM clientes WHERE nome='BENTO LTDA'"), format!("{CNPJ}|J||"));
    assert_eq!(
        todas(&c, "SELECT rotulo||'|'||logradouro||'|'||numero||'|'||complemento||'|'||cidade||'|'||uf||'|'||cep||'|'||atual FROM enderecos ORDER BY id"),
        ["Cadastro|Rua Um, 10|||Rio|RJ|20000000|1", "Trabalho|Av. Brasil|100|sala 2|Rio|RJ|20040030|1"]
    );
    assert_eq!(
        todas(&c, "SELECT ddd||'|'||numero||'|'||rotulo FROM telefones ORDER BY id"),
        ["21|22221111|", "21|22221112|Fax", "21|999990001|ramal 12 Maria"]
    );
    assert_eq!(linha(&c, "SELECT banco,agencia,conta FROM contas"), "341 ITAU|0001|12345-6");
    assert_eq!(
        linha(&c, "SELECT a.nome,b.nome,v.tipo FROM vinculos v JOIN clientes a ON a.id=v.cliente_id JOIN clientes b ON b.id=v.parente_id"),
        "ANA PROVA|BENTO LTDA|CONJUGE"
    );
}

#[test]
fn apolices_itens_e_detalhes() {
    let (c, _) = unir(vec![completa().sics("v")]);
    assert_eq!(
        linha(&c, "SELECT apolice,proposta,emissao,inicio,termino,qt_parcelas,forma_id,susep,custo_c,adicional_c,iof_pc,obs,cod_legado,nao_renovar,premio_liquido_c,premio_total_c,comissao_pc FROM seguros WHERE apolice='1000'"),
        "1000|555|2019-12-22|2020-01-01|2021-01-01|2|4|S1|1000|550|7.38|recibo|10/0|0|12050|11050|15"
    );
    assert_eq!(linha(&c, "SELECT nao_renovar,premio_liquido_c,premio_total_c FROM seguros WHERE apolice='2000'"), "1|25075|25075");
    assert_eq!(
        linha(&c, "SELECT descricao,placa,chassi,ano_fab,ano_mod,is_casco_c,premio_c,franquia_c FROM veiculos"),
        "VOLKSWAGEN GOL|ABC1234|9BWZZZ00000000001|2019|2020|5000000|12050|150000"
    );
    assert_eq!(linha(&c, "SELECT local,atividade,bens,obs FROM riscos"), "Rua do Risco, 1|PADARIA|3, 4|galpao");
    assert_eq!(linha(&c, "SELECT descricao,is_c,premio_c,franquia FROM coberturas"), "INCENDIO|10000000|25075|10%");
    let detalhes = todas(&c, "SELECT grupo||'|'||d.nome||'|'||valor FROM detalhes d ORDER BY grupo,d.id");
    for esperado in [
        "Acessórios|SOM|R$ 500,00",
        "Beneficiários|nome|BANCO X",
        "Cláusulas|9|texto livre",
        "Cláusulas particulares|7 — CARRO RESERVA|15 dias · R$ 30,00",
        "Condutores|CONDUTOR UM|CPF 123 · nasc. 01/01/1990",
        "Dados do seguro|Descrição|observado",
        "Questionário|Usa garagem?|Sim",
        "Vida|Importância segurada|100000",
    ] {
        assert!(detalhes.iter().any(|d| d == esperado), "{esperado} em {detalhes:#?}");
    }
    assert_eq!(detalhes.len(), 8, "{detalhes:#?}");
}

#[test]
fn parcelas_comissoes_sinistros_e_diversos() {
    let (c, _) = unir(vec![completa().sics("v"), base_cep().origem("cep", Especie::Cep)]);
    // Cheque manda no valor; a tabela de comissões completa o resto.
    assert_eq!(
        todas(&c, "SELECT s.apolice||'|'||numero||'|'||vencimento||'|'||valor_c||'|'||meio||'|'||documento||'|'||comissao_prevista_c||'|'||comissao_recebida_c||'|'||comissao_em FROM parcelas p JOIN seguros s ON s.id=seguro_id ORDER BY s.apolice,numero"),
        [
            "1000|1|2020-01-10|5525|Cartão|cartão final 1111|828|828|2020-02-01",
            "1000|2|2020-02-10|5525|Carnê|banco 341, cheque 9|0|0|",
            // Sem vencimento no SICS: fica o início da vigência.
            "2000|1|2020-02-01|25075|||0|0|",
        ]
    );
    assert_eq!(um::<i64>(&c, "SELECT count(*) FROM parcelas WHERE situacao_legado IS NULL"), 0, "histórico nunca aparece como em aberto");
    assert_eq!(linha(&c, "SELECT lote,data,bruto_c,ir_c,iss_c,liquido_c FROM lotes_comissao"), "L1|2020-02-01|10000|150|200|9650");
    assert_eq!(
        todas(&c, "SELECT item||'|'||valor_c||'|'||coalesce(s.apolice,'-') FROM comissoes x LEFT JOIN seguros s ON s.id=x.seguro_id ORDER BY item"),
        ["1|828|1000", "2|-200|1000", "3|200|-"]
    );
    assert_eq!(
        linha(&c, "SELECT numero,aviso,aviso_em,ocorrencia,indenizacao,estimado_c,indenizado_c,franquia_c,terceiros,oficina,situacao FROM sinistros"),
        "77|5/2020|2020-06-01|2020-05-30|2020-07-01|300000|250000|150000|1|Oficina|Indenizado"
    );
    assert_eq!(um::<String>(&c, "SELECT historico FROM sinistros"), "batida\n02/06/2020: vistoria");
    assert_eq!(linha(&c, "SELECT data,hora,titulo,descricao,feito FROM agenda"), "2020-03-01|09:30|Ligar|renovar|1");
    assert_eq!(linha(&c, "SELECT nome,telefone,email FROM contatos"), "Guincho|0800|g@x.com");
    assert_eq!(linha(&c, "SELECT nome,busca,uf,cep FROM localidades"), "SÃO JOSÉ|sao jose|SP|12000000");
    assert_eq!(linha(&c, "SELECT codigo,nome,telefone,endereco FROM seguradoras"), "05886|SEGURADORA ALFA|22223333|Rio, RJ");
}

/// Duas versões iguais têm de dar o mesmo resultado que uma só.
#[test]
fn versao_repetida_nao_duplica_nada() {
    let (uma, _) = unir(vec![completa().sics("v")]);
    let (tres, _) = unir(vec![completa().sics("v"), completa().sics("v2"), completa().sics("v3")]);
    let (a, b) = (foto(&uma), foto(&tres));
    for (tabela, linhas) in &a {
        if tabela != "fontes" {
            assert_eq!(linhas.len(), b[tabela].len(), "{tabela}");
        }
    }
    assert_eq!(um::<i64>(&tres, "SELECT count(*) FROM divergencias"), 0);
    assert_eq!(um::<i64>(&tres, "SELECT sum(clientes_novos+seguros_novos) FROM fontes WHERE id>1"), 0);
}

fn cli<'a>(cod: &'a str, nome: &'a str, doc: &'a str, nasc: &'a str, email: &'a str) -> [(&'a str, &'a str); 5] {
    [("cd_cliente", cod), ("nm_cliente", nome), ("cd_cgc_cpf", doc), ("dt_nascimento", nasc), ("email", email)]
}

fn seg<'a>(prop: &'a str, cliente: &'a str, apolice: &'a str, criada: &'a str) -> [(&'a str, &'a str); 7] {
    [
        ("cd_controle_proposta", prop),
        ("cd_cliente", cliente),
        ("cd_apolice_atual", apolice),
        ("dh_inclusao", criada),
        ("cd_seguradora_atual", "05886"),
        ("dt_inicio_vigencia", "2020-01-01"),
        ("dt_termino_vigencia", "2021-01-01"),
    ]
}

#[test]
fn codigos_renumerados_versao_nova_manda_e_antigas_completam() {
    let nova = Falsa::default().com("clientes", &cli("7", "ANA PROVA", CPF_A, "", "nova@x.com"));
    let meio = Falsa::default().com("clientes", &cli("3", "ANA PROVA", CPF_A, "1970-01-02", "velha@x.com"));
    let velha = Falsa::default()
        .com("clientes", &cli("7", "OUTRA PESSOA", CPF_B, "", ""))
        .com("clientes", &cli("9", "ANA PROVA", CPF_A, "1970-01-02", "velha@x.com"))
        .com("seguros", &seg("1", "7", "500", "2015-01-01 10:00:00"));
    let (c, _) = unir(vec![nova.sics("nova"), meio.sics("meio"), velha.sics("velha")]);
    assert_eq!(um::<i64>(&c, "SELECT count(*) FROM clientes"), 2);
    assert_eq!(linha(&c, "SELECT nascimento,email,fonte,cod_legado FROM clientes WHERE nome='ANA PROVA'"), "1970-01-02|nova@x.com|1|7");
    assert_eq!(todas(&c, "SELECT valor FROM divergencias"), ["velha@x.com"], "o mesmo conflito é registrado uma vez");
    // O código 7 é de outra pessoa na versão antiga: a apólice vai para a certa.
    assert_eq!(linha(&c, "SELECT c.nome,c.fonte FROM seguros s JOIN clientes c ON c.id=s.cliente_id"), "OUTRA PESSOA|3");
}

#[test]
fn item_de_versao_antiga_so_completa_o_que_falta() {
    let p: [(&str, &str); 2] = [("cd_controle_proposta", "1"), ("cd_sequencia_endosso", "")];
    let nova = Falsa::default()
        .com("clientes", &cli("1", "ANA PROVA", CPF_A, "", ""))
        .com("seguros", &seg("1", "1", "500", "2019-01-01 10:00:00"))
        .com("seguro_re", &[p[0], p[1], ("local_risco", "local novo")]);
    let velha = Falsa::default()
        .com("clientes", &cli("1", "ANA PROVA", CPF_A, "", ""))
        .com("seguros", &seg("1", "1", "500", "2019-01-01 10:00:00"))
        .com("seguro_re", &[p[0], p[1], ("local_risco", "local antigo")])
        .com("seguro_auto", &[p[0], p[1], ("vclcod", "1")]);
    let (c, _) = unir(vec![nova.sics("nova"), velha.sics("velha")]);
    assert_eq!(todas(&c, "SELECT local FROM riscos"), ["local novo"]);
    assert_eq!(um::<i64>(&c, "SELECT count(*) FROM veiculos"), 1);
}

#[test]
fn cancelamento_marca_a_apolice_e_o_estorno_desfaz() {
    let endosso = |prop: &str, seq: &str, tipo: &str, f: Falsa| {
        let mut l = seg(prop, "1", "700", "2019-05-05 10:00:00").to_vec();
        l.extend([("cd_sequencia_endosso", seq), ("cd_tipo_endosso", tipo), ("fl_tipo_seguro", if seq == "0" { "N" } else { "E" })]);
        f.com("seguros", &l)
    };
    let tipos = |f: Falsa| {
        f.com("clientes", &cli("1", "ANA PROVA", CPF_A, "", ""))
            .com("tipo_endosso", &[("cd_tipo_endosso", "8"), ("ds_tipo_endosso", "CANCELAMENTO DE APOLICE A PEDIDO")])
            .com("tipo_endosso", &[("cd_tipo_endosso", "9"), ("ds_tipo_endosso", "CANCELAMENTO DE ENDOSSO DE CANCELAMENTO")])
    };
    let cancelada = endosso("1", "1", "8", endosso("1", "0", "", tipos(Falsa::default())));
    let (c, _) = unir(vec![cancelada.clone().sics("v")]);
    assert_eq!(todas(&c, "SELECT sequencia||':'||cancelado FROM seguros ORDER BY sequencia"), ["0:1", "1:1"]);
    let (c, _) = unir(vec![endosso("1", "2", "9", cancelada).sics("v")]);
    assert_eq!(todas(&c, "SELECT sequencia||':'||cancelado FROM seguros ORDER BY sequencia"), ["0:0", "1:1", "2:0"]);
}

#[test]
fn comissao_vai_para_a_vigencia_do_periodo() {
    let ano = |prop: &str, a: &str, f: Falsa| {
        let (i, t) = (format!("{a}-01-01"), format!("{a}-12-31"));
        f.com(
            "seguros",
            &[
                ("cd_controle_proposta", prop),
                ("cd_cliente", "1"),
                ("cd_apolice_atual", "800"),
                ("dh_inclusao", &i),
                ("cd_seguradora_atual", "05886"),
                ("dt_inicio_vigencia", &i),
                ("dt_termino_vigencia", &t),
            ],
        )
    };
    let com = |item: &str, data: &str, cia: &str, f: Falsa| {
        f.com(
            "comissoes",
            &[("cd_seguradora", cia), ("cd_item_lote", item), ("fl_tipo_documento", "A"), ("cd_documento", "800"), ("dt_baixa", data)],
        )
    };
    let mut f = Falsa::default().com("clientes", &cli("1", "ANA PROVA", CPF_A, "", ""));
    f = ano("3", "2021", ano("1", "2019", ano("2", "2020", f)));
    f = com(
        "1",
        "2020-06-15",
        "05886",
        com("2", "2018-01-01", "05886", com("3", "2030-01-01", "05886", com("4", "2020-06-15", "05118", f))),
    );
    let (c, _) = unir(vec![f.sics("v")]);
    assert_eq!(
        todas(
            &c,
            "SELECT item||':'||coalesce(substr(s.inicio,1,4),'-') FROM comissoes x LEFT JOIN seguros s ON s.id=x.seguro_id ORDER BY item"
        ),
        ["1:2020", "2:2019", "3:2021", "4:-"],
        "baixa no período, antes dele, depois dele e de outra seguradora"
    );
}

#[test]
fn vigencia_impossivel_e_estimada_e_avisada() {
    let com = |prop: &str, i: &str, t: &str, f: Falsa| {
        f.com(
            "seguros",
            &[
                ("cd_controle_proposta", prop),
                ("cd_cliente", "1"),
                ("cd_apolice_atual", prop),
                ("dh_inclusao", "2019-03-10 10:00:00"),
                ("dt_inicio_vigencia", i),
                ("dt_termino_vigencia", t),
            ],
        )
    };
    let mut f = Falsa::default().com("clientes", &cli("1", "ANA PROVA", CPF_A, "", ""));
    f = com("1", "6017-01-01", "6018-01-01", com("2", "", "", f));
    let (c, _) = unir(vec![f.sics("v")]);
    for apolice in ["1", "2"] {
        assert_eq!(linha(&c, &format!("SELECT inicio,termino FROM seguros WHERE apolice='{apolice}'")), "2019-03-10|2020-03-10");
        assert!(um::<String>(&c, &format!("SELECT obs FROM seguros WHERE apolice='{apolice}'")).contains("datas estimadas"));
    }
}

#[test]
fn apolice_de_cliente_apagado_nao_se_perde() {
    let f = Falsa::default()
        .com("clientes", &cli("1", "ANA PROVA", CPF_A, "", ""))
        .com("seguros", &seg("1", "404", "900", "2019-01-01 10:00:00"));
    let (c, _) = unir(vec![f.sics("v")]);
    assert_eq!(um::<i64>(&c, "SELECT count(*) FROM seguros"), 1);
    assert!(um::<String>(&c, "SELECT c.obs FROM seguros s JOIN clientes c ON c.id=s.cliente_id").contains("404"));
}

#[test]
fn cliente_da_azul_completa_o_do_sics_sem_duplicar() {
    let sics = Falsa::default().com("clientes", &cli("1", "ANA PROVA", CPF_A, "1970-01-02", ""));
    let azul = Falsa::default()
        .com(
            "cliente",
            &[
                ("nmclien", "ANA PROVA"),
                ("pessoa", "F"),
                ("cpfcgc", "529982247"),
                ("digito", "25"),
                ("email", "ANA@AZUL.COM"),
                ("rlograd", "Rua Azul"),
                ("rnumero", "5"),
                ("rcep", "1310"),
                ("rcompcep", "100"),
                ("ddcelclie", "11"),
                ("celclient", "988887777"),
            ],
        )
        .com("cliente", &[("nmclien", "SO NA AZUL"), ("pessoa", "F")]);
    let (c, l) = unir(vec![sics.sics("sics"), azul.origem("azul", Especie::Azul)]);
    assert_eq!(um::<i64>(&c, "SELECT count(*) FROM clientes"), 2);
    assert_eq!(linha(&c, "SELECT email,doc FROM clientes WHERE nome='ANA PROVA'"), format!("ana@azul.com|{CPF_A}"));
    assert_eq!(linha(&c, "SELECT logradouro,cep FROM enderecos"), "Rua Azul|01310100");
    assert_eq!(linha(&c, "SELECT ddd,numero,rotulo FROM telefones"), "11|988887777|Celular");
    assert_eq!(um::<i64>(&l, "SELECT count(*) FROM azul_cliente"), 2);
}

#[test]
fn camada_bruta_guarda_cada_linha_sem_senhas_e_com_cartao_mascarado() {
    let (_, l) = unir(vec![completa().sics("v"), completa().sics("v2")]);
    assert_eq!(um::<i64>(&l, "SELECT count(*) FROM clientes"), 2, "linha idêntica nas duas versões: uma vez");
    assert_eq!(um::<i64>(&l, "SELECT count(*) FROM clientes WHERE _fontes=3"), 2);
    assert_eq!(um::<i64>(&l, "SELECT count(*) FROM sqlite_master WHERE name='snh'"), 0);
    assert_eq!(um::<i64>(&l, "SELECT count(*) FROM pragma_table_info('usuarios') WHERE name LIKE '%senha%'"), 0);
    let tudo = format!("{:?}", foto(&l));
    assert!(!tudo.contains("SEGREDO"), "senha antiga não vai para lugar nenhum");
    assert!(!tudo.contains(CARTAO));
    assert!(tudo.contains("****1111"));
    for t in todas(&l, "SELECT nome FROM _tabelas") {
        assert_eq!(
            um::<i64>(&l, &format!("SELECT count(*) FROM \"{t}\"")),
            um::<i64>(&l, &format!("SELECT linhas FROM _tabelas WHERE nome='{t}'")),
            "{t}"
        );
    }
}

// ------------------------------------------------------------ regressões

#[test]
fn cpf_corrigido_nao_duplica_apolices() {
    let versao = |cpf: &str| {
        Falsa::default()
            .com("clientes", &cli("1", "CARLOS TESTE", cpf, "1960-05-05", ""))
            .com("seguros", &seg("1", "1", "600", "2019-01-01 10:00:00"))
    };
    let (c, _) = unir(vec![versao(CPF_A).sics("nova"), versao(CPF_B).sics("antiga")]);
    assert_eq!(um::<i64>(&c, "SELECT count(*) FROM clientes"), 1);
    assert_eq!(um::<i64>(&c, "SELECT count(*) FROM seguros"), 1, "é a mesma apólice nas duas versões");
}

#[test]
fn cartao_em_observacao_e_mascarado() {
    let f = |obs: &str| {
        let mut l = cli("1", "ANA PROVA", CPF_A, "", "").to_vec();
        l.push(("tx_observacao", obs));
        Falsa::default().com("clientes", &l)
    };
    let (c, l) = unir(vec![f("Visa 4111 1111 1111 1111 val 12/25").sics("nova"), f("cartao 5555555555554444").sics("antiga")]);
    for (nome, banco) in [("limpo", &c), ("bruto", &l)] {
        let tudo = format!("{:?}", foto(banco)).replace([' ', '-', '.'], "");
        assert!(!tudo.contains(CARTAO) && !tudo.contains("5555555555554444"), "cartão inteiro no banco {nome}");
    }
}

#[test]
fn homonimos_sem_cpf_continuam_separados() {
    let nova = Falsa::default().com("clientes", &cli("1", "JOSE SILVA", "", "1950-01-01", ""));
    let velha = Falsa::default()
        .com("clientes", &cli("9", "JOSE SILVA", "", "1980-01-01", ""))
        .com("seguros", &seg("1", "9", "80", "2015-01-01 10:00:00"));
    let (c, _) = unir(vec![nova.sics("nova"), velha.sics("velha")]);
    assert_eq!(um::<i64>(&c, "SELECT count(*) FROM clientes"), 2);
    assert_eq!(um::<String>(&c, "SELECT c.nascimento FROM seguros s JOIN clientes c ON c.id=s.cliente_id"), "1980-01-01");
}

#[test]
fn dois_telefones_com_ddd_num_campo_sao_separados() {
    let f = Falsa::default()
        .com("clientes", &cli("1", "ANA PROVA", CPF_A, "", ""))
        .com("telefones", &[("cd_cliente", "1"), ("teltxt", "11999998888 2133334444")]);
    let (c, _) = unir(vec![f.sics("v")]);
    assert_eq!(um::<i64>(&c, "SELECT max(length(numero)) FROM telefones"), 11);
    assert_eq!(um::<i64>(&c, "SELECT count(*) FROM telefones"), 2);
}

#[test]
fn mesma_rua_em_outra_cidade_e_outro_endereco() {
    let end = |cidade: &'static str, cep: &'static str, f: Falsa| {
        f.com("enderecos", &[("cd_cliente", "1"), ("endlgd", "XV de Novembro"), ("endnum", "10"), ("endcid", cidade), ("endcep", cep)])
    };
    let f = end("Niteroi", "24000000", end("Rio", "20000000", Falsa::default().com("clientes", &cli("1", "ANA PROVA", CPF_A, "", ""))));
    let (c, _) = unir(vec![f.sics("v")]);
    assert_eq!(um::<i64>(&c, "SELECT count(*) FROM enderecos"), 2);
}
