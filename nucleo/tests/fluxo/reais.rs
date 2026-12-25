//! Conferências sobre os bancos reais. Rodam só com `SICS_DATA` e imprimem
//! apenas contagens: nenhum dado pessoal sai daqui.

use crate::comum::{diferencas, foto, invariantes, um, Foto, Sistema};
use sicsopen_nucleo::importar::importar;
use std::collections::BTreeMap;

/// Diferença que o formulário introduz por desenho, sem perder informação.
fn so_formatacao(antes: &str, depois: &str) -> bool {
    antes.replace("\r\n", "\n").trim() == depois.replace("\r\n", "\n").trim()
}

/// Perda conhecida: percentual com mais de 2 casas (há teste próprio).
fn arredondamento_conhecido(coluna: &str, antes: &str, depois: &str) -> bool {
    coluna.ends_with("_pc") && matches!((antes.parse::<f64>(), depois.parse::<f64>()), (Ok(a), Ok(b)) if (a - b).abs() < 0.005)
}

/// Abre e salva cada registro. Conta o que mudou sozinho e o que foi recusado.
fn reabrir_e_salvar(s: &mut Sistema) -> (BTreeMap<String, usize>, BTreeMap<String, usize>) {
    let (mut mudou, mut recusou) = (BTreeMap::new(), BTreeMap::new());
    let telas: [(&str, &str); 6] = [
        ("clientes", "SELECT '/clientes/'||id||'/editar' FROM clientes"),
        ("enderecos", "SELECT '/clientes/'||cliente_id||'/enderecos/'||id FROM enderecos"),
        ("telefones", "SELECT '/clientes/'||cliente_id||'/telefones/'||id FROM telefones"),
        ("seguros", "SELECT '/seguros/'||id||'/editar' FROM seguros"),
        ("veiculos", "SELECT '/seguros/'||seguro_id||'/veiculos/'||id FROM veiculos"),
        ("sinistros", "SELECT '/sinistros/'||id FROM sinistros"),
    ];
    for (tabela, q) in telas {
        for url in crate::comum::lista::<String>(&s.a.c, q) {
            let campos = s.formulario(&url);
            let id: i64 = url.trim_end_matches("/editar").rsplit('/').next().unwrap().parse().unwrap();
            let linha = |s: &Sistema| -> Foto {
                let mut f = Foto::new();
                let mut st = s.a.c.prepare_cached(&format!("SELECT * FROM {tabela} WHERE id=?1")).unwrap();
                let nomes: Vec<String> = st.column_names().iter().map(|x| x.to_string()).collect();
                let m = st
                    .query_row([id], |r| {
                        nomes
                            .iter()
                            .enumerate()
                            .map(|(i, n)| Ok((n.clone(), sicsopen_nucleo::legado::texto_de(&r.get(i)?))))
                            .collect::<Result<BTreeMap<_, _>, rusqlite::Error>>()
                    })
                    .unwrap();
                f.insert(tabela.to_string(), BTreeMap::from([(id, m)]));
                f
            };
            let antes = linha(s);
            let p = s.gravar(&url, &campos);
            if p.destino.is_empty() {
                let motivo = p.tela.todos().into_iter().find_map(|b| match b {
                    sicsopen_nucleo::vista::Bloco::Formulario(f) => f.campos.iter().find_map(|c| c.erro.clone()),
                    _ => None,
                });
                let motivo = motivo.unwrap_or_else(|| "?".into());
                // A mensagem de documento repetido traz um nome: corta antes.
                let motivo = motivo.split(" é de ").next().unwrap();
                *recusou.entry(format!("{tabela}: {motivo}")).or_insert(0) += 1;
                continue;
            }
            let depois = linha(s);
            for (coluna, a) in &antes[tabela][&id] {
                let d = &depois[tabela][&id][coluna];
                if coluna != "alterado_em" && !so_formatacao(a, d) && !arredondamento_conhecido(coluna, a, d) {
                    let tipo = if coluna == "premio_total_c" && a == "0" { " (total calculado)" } else { "" };
                    *mudou.entry(format!("{tabela}.{coluna}{tipo}")).or_insert(0) += 1;
                }
            }
        }
    }
    (mudou, recusou)
}

#[test]
fn importacao_real_nao_perde_nem_altera_dados() {
    let Some(pasta) = std::env::var_os("SICS_DATA") else { return };
    let pasta = std::path::PathBuf::from(pasta);
    let pasta = if pasta.is_relative() { std::path::Path::new("..").join(pasta) } else { pasta };

    let mut s = Sistema::logado();
    let dir = s.dados();
    // A conexão do programa sai do caminho enquanto a importação troca o arquivo.
    s.a.c = sicsopen_nucleo::banco::em_memoria().unwrap();
    let resumo = importar(std::slice::from_ref(&pasta), &dir, true, &mut |_| {}).unwrap();
    s.a.c = sicsopen_nucleo::banco::abrir(&dir.join("sicsopen.db")).unwrap();
    assert_eq!(invariantes(&s.a.c), Vec::<String>::new());
    assert_eq!(s.n("SELECT count(*) FROM usuarios"), 1, "o usuário sobrevive à importação");
    s.a.c.execute("ATTACH ?1 AS bruto", [dir.join("legado.db").display().to_string()]).unwrap();

    // Toda apólice da versão mais nova está lá, uma vez.
    assert_eq!(
        s.n("SELECT count(*) FROM (SELECT DISTINCT cd_controle_proposta,cd_sequencia_endosso FROM bruto.seguros WHERE _fontes&1)"),
        s.n("SELECT count(*) FROM seguros WHERE fonte=1")
    );
    // Cada cheque da versão mais nova virou parcela, com o mesmo valor. Só o
    // cheque zerado no SICS recebe o valor da tabela de comissões.
    let cheques =
        "FROM bruto.cheques q JOIN seguros s ON s.fonte=1 AND s.cod_legado=q.cd_controle_proposta||'/'||coalesce(q.cd_sequencia_endosso,0)";
    let parcelas =
        format!("{cheques} JOIN parcelas p ON p.seguro_id=s.id AND p.numero=coalesce(q.cd_sequencia_parcela,0) WHERE q._fontes&1");
    let valor = "CAST(round(coalesce(q.vl_cheque,0)*100) AS INTEGER)";
    assert_eq!(s.n(&format!("SELECT count(*) {cheques} WHERE q._fontes&1")), s.n(&format!("SELECT count(*) {parcelas}")));
    assert_eq!(s.n(&format!("SELECT count(*) {parcelas} AND {valor}<>0 AND p.valor_c<>{valor}")), 0, "valor de cheque alterado");
    println!(
        "cheques zerados no SICS, preenchidos pela comissão: {}",
        s.n(&format!("SELECT count(*) {parcelas} AND {valor}=0 AND p.valor_c<>0"))
    );
    // Comissões: a soma é a da versão mais nova que tem cada lançamento.
    assert_eq!(
        s.n("SELECT sum(CAST(round(coalesce(vl_comissao_credito,0)*100) AS INTEGER)-abs(CAST(round(coalesce(vl_comissao_debito,0)*100) AS INTEGER)))
             FROM (SELECT *,row_number() OVER (PARTITION BY ltrim(cd_seguradora,'0'),cd_numero_lote,cd_item_lote ORDER BY _fontes&-_fontes) n FROM bruto.comissoes) WHERE n=1"),
        s.n("SELECT sum(valor_c) FROM comissoes")
    );
    // Comissão ligada a uma apólice: o segurado confere com o cliente.
    let pares: Vec<(String, String)> = {
        let mut st = s.a.c.prepare("SELECT x.segurado,c.nome FROM comissoes x JOIN seguros s ON s.id=x.seguro_id JOIN clientes c ON c.id=s.cliente_id WHERE x.segurado<>''").unwrap();
        let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect();
        v
    };
    let estranhas = pares
        .iter()
        .filter(|(a, b)| {
            use sicsopen_nucleo::texto::{normalizar, semelhanca};
            let (a, b) = (normalizar(a), normalizar(b));
            a.split(' ').next() != b.split(' ').next() && semelhanca(&a, &b) < 0.4
        })
        .count();
    println!("comissões ligadas: {}; com segurado que não confere: {estranhas}", pares.len());
    assert!(estranhas * 100 <= pares.len(), "mais de 1% das comissões na apólice errada");
    s.sql("DETACH bruto");

    // Informativo: os defeitos conhecidos que aparecem nestes dados.
    println!(
        "apólices duplicadas pela união: {}",
        um::<i64>(
            &s.a.c,
            "SELECT coalesce(sum(n-1),0) FROM (SELECT count(*) n FROM seguros WHERE criado_em<>'' GROUP BY cliente_id,criado_em,sequencia)"
        )
    );
    println!("apólices com término antes do início (erro que veio do SICS): {}", s.n("SELECT count(*) FROM seguros WHERE termino<inicio"));

    let antes = foto(&s.a.c);
    let (mudou, recusou) = reabrir_e_salvar(&mut s);
    println!("{} clientes, {} apólices reabertos e salvos", resumo.clientes, resumo.seguros);
    println!("salvar recusaria até corrigir: {recusou:#?}");
    println!("salvar alteraria sozinho: {mudou:#?}");
    let d = diferencas(&antes, &foto(&s.a.c), &["alterado_em"]);
    println!("colunas tocadas, contando formatação: {}", d.len());
    // Por desenho: total vazio é calculado; placa e chassi perdem só símbolos.
    let por_desenho = |k: &str| k.ends_with("(total calculado)") || k == "veiculos.chassi" || k == "veiculos.placa";
    let inesperadas: Vec<&String> = mudou.keys().filter(|k| !por_desenho(k)).collect();
    assert_eq!(
        s.n("SELECT count(*) FROM veiculos WHERE placa GLOB '*[^A-Z0-9]*' OR chassi GLOB '*[^A-Z0-9]*'"),
        0,
        "depois de salvar, só letras e números"
    );
    assert!(inesperadas.is_empty(), "salvar sem mexer muda dados: {mudou:#?}");
    assert_eq!(invariantes(&s.a.c), Vec::<String>::new());
}
