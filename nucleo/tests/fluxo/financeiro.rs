//! Dinheiro: prêmio, parcelas, baixas, totais e renovações.

use crate::comum::{diferencas, foto, invariantes, lista, Sistema, Sorte};
use sicsopen_nucleo::telas::seguros::{gerar_parcelas, total};
use sicsopen_nucleo::texto::{fmt_data, fmt_reais, somar_meses};

#[test]
fn premio_total_segue_a_conta_do_sics() {
    assert_eq!(total(100_000, 0, 0, 7.38), 107_380);
    assert_eq!(total(100_000, 500, 1_000, 0.0), 101_500);
    assert_eq!(total(1, 0, 0, 50.0), 2, "meio centavo arredonda para cima");
    assert_eq!(total(-10_000, 0, 0, 7.38), -10_738, "endosso de restituição");
}

#[test]
fn parcelas_sempre_fecham_com_o_premio_e_a_comissao() {
    let s = Sistema::logado();
    let cli = s.cliente("A");
    let mut sorte = Sorte(0x5EED);
    for caso in 0..150 {
        let qt = 1 + sorte.n(24) as i64;
        let liquido = 1 + sorte.n(10_000_000) as i64;
        let premio = total(liquido, sorte.n(5_000) as i64, sorte.n(10_000) as i64, *sorte.um(&[0.0, 2.38, 7.38]));
        let comissao: f64 = *sorte.um(&[0.0, 10.0, 12.5, 15.0, 22.75]);
        let inicio = *sorte.um(&["2025-01-31", "2024-02-29", "2025-08-15", "2025-12-30"]);
        let id = s.inserir(
            "INSERT INTO seguros(cliente_id,inicio,termino,qt_parcelas,premio_liquido_c,premio_total_c,comissao_pc) VALUES(?1,?2,?2,?3,?4,?5,?6)",
            rusqlite::params![cli, inicio, qt, liquido, premio, comissao],
        );
        assert_eq!(gerar_parcelas(&s.a, id).unwrap(), qt, "caso {caso}");
        let de = |col: &str| lista::<i64>(&s.a.c, &format!("SELECT {col} FROM parcelas WHERE seguro_id={id} ORDER BY numero"));
        let (valores, comissoes) = (de("valor_c"), de("comissao_prevista_c"));
        assert_eq!(valores.iter().sum::<i64>(), premio, "caso {caso}: {valores:?}");
        assert_eq!(comissoes.iter().sum::<i64>(), (liquido as f64 * comissao / 100.0).round() as i64, "caso {caso}");
        assert_eq!(de("numero"), (1..=qt).collect::<Vec<_>>());
        // Só a primeira leva a sobra dos centavos.
        assert!(valores[0] >= valores[valores.len() - 1] && valores[0] - valores[valores.len() - 1] < qt, "{valores:?}");
        assert!(valores[1..].windows(2).all(|w| w[0] == w[1]), "{valores:?}");
        let vencimentos: Vec<String> = lista(&s.a.c, &format!("SELECT vencimento FROM parcelas WHERE seguro_id={id} ORDER BY numero"));
        let esperado: Vec<String> = (0..qt).map(|i| somar_meses(inicio, i).unwrap()).collect();
        assert_eq!(vencimentos, esperado);
        assert_eq!(gerar_parcelas(&s.a, id).unwrap(), 0, "gerar de novo não duplica");
    }
    assert_eq!(invariantes(&s.a.c), Vec::<String>::new());
}

#[test]
fn vencimento_no_fim_do_mes_nao_escorrega() {
    let s = Sistema::logado();
    let cli = s.cliente("A");
    let id = s.inserir(
        "INSERT INTO seguros(cliente_id,inicio,termino,qt_parcelas,premio_total_c) VALUES(?1,'2024-01-31','2025-01-31',4,400)",
        [cli],
    );
    gerar_parcelas(&s.a, id).unwrap();
    assert_eq!(
        lista::<String>(&s.a.c, "SELECT vencimento FROM parcelas ORDER BY numero"),
        ["2024-01-31", "2024-02-29", "2024-03-31", "2024-04-30"]
    );
}

#[test]
fn apolice_nova_calcula_o_total_e_gera_as_parcelas() {
    let mut s = Sistema::logado();
    let cli = s.cliente("A");
    s.sql("INSERT INTO ramos(id,nome) VALUES(1,'R'); INSERT INTO seguradoras(id,codigo,nome) VALUES(1,'1','S')");
    let base = [
        ("tipo", "N"),
        ("ramo_id", "1"),
        ("seguradora_id", "1"),
        ("inicio", "10/01/2026"),
        ("termino", "10/01/2027"),
        ("premio_liquido_c", "1.000,00"),
        ("iof_pc", "7,38"),
        ("comissao_pc", "15"),
        ("qt_parcelas", "3"),
    ];
    let url = format!("/seguros/novo?cliente={cli}");
    for (campo, valor, aviso) in
        [("termino", "09/01/2026", "antes do início"), ("qt_parcelas", "121", "Entre 1 e 120"), ("qt_parcelas", "-1", "Entre 1 e 120")]
    {
        let mut f = base.to_vec();
        f.iter_mut().find(|c| c.0 == campo).unwrap().1 = valor;
        assert!(s.gravar(&url, &f).texto.contains(aviso), "{campo}={valor}");
    }
    assert_eq!(s.n("SELECT count(*) FROM seguros"), 0);
    let p = s.enviar(&url, &base);
    assert!(p.destino.starts_with("/seguros/"), "{}", p.texto);
    assert_eq!(s.n("SELECT premio_total_c FROM seguros"), 107_380);
    assert_eq!(s.n("SELECT sum(valor_c) FROM parcelas"), 107_380);
    assert_eq!(s.n("SELECT sum(comissao_prevista_c) FROM parcelas"), 15_000);
    // Total informado vale mais que o calculado.
    let mut f = base.to_vec();
    f.push(("premio_total_c", "999,99"));
    s.enviar(&url, &f);
    assert_eq!(s.n("SELECT premio_total_c FROM seguros ORDER BY id DESC LIMIT 1"), 99_999);
    assert_eq!(invariantes(&s.a.c), Vec::<String>::new());
}

#[test]
fn baixa_e_unica_e_guarda_a_primeira_data() {
    let mut s = Sistema::povoado();
    s.sql("UPDATE parcelas SET pago_em='',comissao_recebida_c=0 WHERE id=1");
    let antes = foto(&s.a.c);
    assert!(s.acionar("/parcelas/1/pagar").texto.contains("baixada"));
    let d = diferencas(&antes, &foto(&s.a.c), &[]);
    assert_eq!(d, [format!("parcelas#1.pago_em: \"\" → {:?}", s.a.hoje)], "a baixa só mexe na data de pagamento");
    s.sql("UPDATE parcelas SET pago_em='2020-01-01' WHERE id=1");
    assert!(s.acionar("/parcelas/1/pagar").texto.contains("já estava paga"));
    assert_eq!(s.um::<String>("SELECT pago_em FROM parcelas WHERE id=1"), "2020-01-01");
    assert_eq!(s.acionar("/parcelas/999/pagar").status, 200);
}

/// Uma parcela de cada situação, cada uma de um cliente com nome próprio.
fn situacoes() -> Sistema {
    let s = Sistema::logado();
    let cria = |nome: &str, venc: i64, extra: &str| {
        let c = s.cliente(nome);
        let a = s.apolice(c, -100, 265);
        s.inserir("INSERT INTO parcelas(seguro_id,numero,vencimento,valor_c) VALUES(?1,1,?2,100)", rusqlite::params![a, s.dia(venc)]);
        if !extra.is_empty() {
            s.sql(&extra.replace("$A", &a.to_string()));
        }
    };
    cria("VENCEU ONTEM", -1, "");
    cria("VENCE HOJE", 0, "");
    cria("VENCE AMANHA", 1, "");
    cria("JA PAGA", -5, "UPDATE parcelas SET pago_em='2020-01-01' WHERE seguro_id=$A");
    cria("APOLICE CANCELADA", -5, "UPDATE seguros SET cancelado=1 WHERE id=$A");
    cria(
        "DO SICS ANTIGO",
        -5,
        "INSERT INTO fontes(id,nome,caminho,importado_em) VALUES(1,'x','x','x');
         UPDATE seguros SET fonte=1 WHERE id=$A; UPDATE parcelas SET situacao_legado='' WHERE seguro_id=$A",
    );
    s
}

#[test]
fn filtros_de_situacao_das_parcelas() {
    let mut s = situacoes();
    let todos = ["VENCEU ONTEM", "VENCE HOJE", "VENCE AMANHA", "JA PAGA", "APOLICE CANCELADA", "DO SICS ANTIGO"];
    for (filtro, esperado) in [("", &todos[..]), ("atrasadas", &todos[..1]), ("abertas", &todos[..3]), ("pagas", &todos[3..4])] {
        let t = s.ver(&format!("/parcelas?situacao={filtro}"));
        let vistos: Vec<&str> = todos.iter().copied().filter(|n| t.contains(n)).collect();
        assert_eq!(vistos, esperado, "situacao={filtro}");
    }
}

#[test]
fn totais_somam_todas_as_paginas() {
    let mut s = Sistema::logado();
    let c = s.cliente("A");
    let a = s.apolice(c, -10, 355);
    for i in 1..=95 {
        s.inserir(
            "INSERT INTO parcelas(seguro_id,numero,vencimento,valor_c,comissao_prevista_c) VALUES(?1,?2,?3,?4,1)",
            rusqlite::params![a, i, s.dia(i), i * 101],
        );
    }
    let soma: i64 = (1..=95).map(|i| i * 101).sum();
    for pagina in [1, 3] {
        let t = s.ver(&format!("/parcelas?p={pagina}"));
        assert!(t.contains(&format!("Total das parcelas: {}", fmt_reais(soma))), "{t}");
        assert!(t.contains("comissão prevista: R$ 0,95") && t.contains("95 registros"));
    }
}

#[test]
fn renovacao_copia_os_itens_sem_tocar_na_original() {
    let mut s = Sistema::povoado();
    s.sql("UPDATE seguros SET cancelado=0,nao_renovar=0 WHERE id=1");
    let antes = foto(&s.a.c);
    let p = s.acionar("/seguros/1/renovar");
    assert_eq!(p.destino, "/seguros/2/editar", "{}", p.texto);
    let d = diferencas(&antes, &foto(&s.a.c), &[]);
    assert!(d.iter().all(|x| x.ends_with("#2 surgiu")), "nada existente muda: {d:#?}");
    assert_eq!(
        s.um::<String>("SELECT tipo||'|'||cadeia||'|'||sequencia||'|'||apolice||'|'||apolice_anterior FROM seguros WHERE id=2"),
        "R|S1|2||A-100"
    );
    let (termino, inicio): (String, String) =
        (s.um("SELECT termino FROM seguros WHERE id=1"), s.um("SELECT inicio FROM seguros WHERE id=2"));
    assert_eq!(inicio, termino);
    assert_eq!(s.um::<String>("SELECT termino FROM seguros WHERE id=2"), somar_meses(&termino, 12).unwrap());
    for t in ["veiculos", "riscos", "coberturas", "detalhes"] {
        let colunas: Vec<String> =
            lista(&s.a.c, &format!("SELECT name FROM pragma_table_info('{t}') WHERE name NOT IN ('id','seguro_id')"));
        let diferentes = s.n(&format!(
            "SELECT count(*) FROM (SELECT {0} FROM {t} WHERE seguro_id=1 EXCEPT SELECT {0} FROM {t} WHERE seguro_id=2)",
            colunas.join(",")
        ));
        assert_eq!(diferentes, 0, "{t} copiado por inteiro");
        assert_eq!(s.n(&format!("SELECT count(*) FROM {t} WHERE seguro_id=2")), 1);
    }
    assert_eq!(s.n("SELECT count(*) FROM parcelas WHERE seguro_id=2"), 0, "as parcelas esperam o prêmio novo");
    // Renovar de novo leva à que já existe.
    assert_eq!(s.acionar("/seguros/1/renovar").destino, "/seguros/2");
    assert_eq!(s.n("SELECT count(*) FROM seguros"), 2);
    assert_eq!(invariantes(&s.a.c), Vec::<String>::new());
}

#[test]
fn so_pede_renovacao_quem_deve() {
    let mut s = Sistema::logado();
    let cria = |s: &Sistema, nome: &str| {
        let c = s.cliente(nome);
        (c, s.apolice(c, -355, 10))
    };
    cria(&s, "DEVE RENOVAR");
    let (_, a) = cria(&s, "FOI CANCELADA");
    s.sql(&format!("UPDATE seguros SET cancelado=1 WHERE id={a}"));
    let (_, a) = cria(&s, "NAO QUER");
    s.sql(&format!("UPDATE seguros SET nao_renovar=1 WHERE id={a}"));
    let (_, a) = cria(&s, "JA RENOVOU");
    s.acionar(&format!("/seguros/{a}/renovar"));
    for url in ["/", "/relatorios/renovacoes"] {
        let t = s.ver(url);
        assert!(t.contains("DEVE RENOVAR"), "{url}: {t}");
        for fora in ["FOI CANCELADA", "NAO QUER", "JA RENOVOU"] {
            assert!(!t.contains(fora), "{url} não devia listar {fora}");
        }
    }
    assert!(s.ver("/relatorios/renovacoes").contains(&fmt_data(&s.dia(10))));
}

// ------------------------------------------------------------ regressões

/// (número no cartão da tela inicial, número na lista que o cartão abre)
fn atrasadas(s: &mut Sistema) -> (usize, usize) {
    let inicio = s.ver("/");
    let cartao = inicio.split_once("Parcelas atrasadas ").unwrap().1.split(' ').next().unwrap().parse().unwrap();
    let lista = s.ver("/parcelas?situacao=atrasadas");
    let n = lista.split(" registro").next().unwrap().rsplit(' ').next().unwrap().parse().unwrap();
    (cartao, n)
}

#[test]
fn cartao_de_atrasadas_bate_com_a_lista_no_dia_do_vencimento() {
    let mut s = situacoes();
    let (cartao, lista) = atrasadas(&mut s);
    assert_eq!(cartao, lista);
}

#[test]
fn cartao_de_atrasadas_inclui_apolice_vinda_do_sics() {
    let mut s = Sistema::povoado();
    s.sql("UPDATE seguros SET fonte=1,cancelado=0 WHERE id=1; UPDATE parcelas SET pago_em='' WHERE id=1");
    let (cartao, lista) = atrasadas(&mut s);
    assert_eq!(cartao, lista);
}
