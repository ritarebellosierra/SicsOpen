//! União de versões do SICS com dados inteiramente fictícios.

use rusqlite::{types::Value, Connection};
use sicsopen_nucleo::importar::{carregar, Especie, Fonte, Origem};
use sicsopen_nucleo::{banco, legado::Tabela, Res};
use std::collections::HashMap;

#[derive(Default)]
struct Falsa(HashMap<&'static str, Tabela>);

impl Fonte for Falsa {
    fn tabelas(&self) -> Vec<String> {
        self.0.keys().map(|k| k.to_string()).collect()
    }
    fn ler(&mut self, n: &str) -> Res<Tabela> {
        Ok(self.0.get(n).cloned().unwrap_or_default())
    }
}

impl Falsa {
    /// `cols` separadas por espaço; linhas com campos separados por `|`.
    fn com(mut self, nome: &'static str, cols: &str, linhas: &[&str]) -> Self {
        let cols: Vec<String> = cols.split(' ').filter(|c| !c.is_empty()).map(String::from).collect();
        let l = linhas
            .iter()
            .map(|l| {
                let mut v: Vec<Value> = l.split('|').map(|v| if v.is_empty() { Value::Null } else { Value::Text(v.into()) }).collect();
                v.resize(cols.len(), Value::Null); // colunas finais omitidas
                v
            })
            .collect();
        self.0.insert(nome, Tabela::nova(cols, l));
        self
    }
    fn origem(self, nome: &str) -> Origem {
        Origem { nome: nome.into(), caminho: String::new(), especie: Especie::Sics, recente: String::new(), fonte: Box::new(self) }
    }
}

const CLI: &str = "cd_cliente nm_cliente cd_cgc_cpf fl_pessoa dt_nascimento email tx_observacao";
const SEG: &str = "cd_controle_proposta cd_sequencia_endosso cd_cliente cd_seguradora_atual cd_ramo fl_tipo_seguro cd_apolice_atual \
                   dt_inicio_vigencia dt_termino_vigencia dh_inclusao cd_tipo_endosso qt_parcelas dt_emissao_apolice";
const CHQ: &str = "cd_controle_proposta cd_sequencia_endosso cd_sequencia_parcela dt_cheque vl_cheque flgpgt cd_cartao";

fn cenario() -> (Connection, Connection) {
    let nova = Falsa::default()
        .com("clientes", CLI, &["1|ANA TESTE|52998224725|F|1970-01-02||nota nova", "2|BRUNO EXEMPLO||F|1980-05-05||"])
        .com("ramos", "cd_ramo ds_ramo", &["31|AUTOMOVEL"])
        .com("seguradoras", "cd_irb nm_companhia", &["05886|SEGURADORA A", "05118|SEGURADORA B"])
        .com("tipo_endosso", "cd_tipo_endosso cd_irb ds_tipo_endosso", &["9|05886|CANCELAMENTO DE APOLICE A PEDIDO"])
        .com(
            "seguros",
            SEG,
            &[
                "10|0|1|05886|31|N|1000|2020-01-01|2021-01-01|2020-01-01 10:00:00||2",
                "10|1|1|05886|31|E|1000|2020-06-01|2021-01-01|2020-01-01 10:00:00|9|1",
                "11|0|99|05886|31|N|7777|2020-01-01|2021-01-01|2020-03-03 10:00:00||1|6017-06-08",
            ],
        )
        .com(
            "seguro_auto",
            "cd_controle_proposta cd_sequencia_endosso cd_item vclcod cd_chassi_veiculo vl_premio_casco",
            &["10|0|1|50|9BWZZZ00000000001|100.50"],
        )
        .com("ciaveiculos", "vclcia vclcod vcldes", &["05118|50|TRATOR ERRADO", "05886|50|VOLKSWAGEN GOL"])
        .com("cheques", CHQ, &["10|0|1|2020-01-10|55.25|3|4111111111111111", "10|0|2|2020-02-10|55.25|4|"])
        .com(
            "comissoes",
            "cd_seguradora cd_numero_lote cd_item_lote fl_tipo_documento cd_documento dt_baixa vl_comissao_credito",
            &["05886|L1|1|A|1000|2020-02-01|12.34"],
        )
        .com("usuarios", "id_usuario cd_senha", &["X|SEGREDO"])
        .com("snh", "a", &["SEGREDO"]);
    // Na versão antiga o código 1 é OUTRA pessoa, e a Ana é o código 5.
    let antiga = Falsa::default()
        .com(
            "clientes",
            CLI,
            &[
                "1|CARLA SUMIDA|11144477735|F|1960-01-01||",
                "5|ANA TESTE|52998224725|F|1970-01-02|ANA@EXEMPLO.COM|nota velha",
                "6|BRUNO EXEMPLO||F|1980-05-05||",
            ],
        )
        .com(
            "seguros",
            SEG,
            &[
                "10|0|1|05118|31|N|2000|2011-01-01|2012-01-01|2011-01-01 09:00:00||1",
                "20|0|5|05886|31|N|1000|2020-01-02|2021-01-01|2020-01-01 10:00:00||2",
            ],
        )
        .com("cheques", CHQ, &["10|0|1|2011-01-10|80|2|", "20|0|3|2020-03-10|55.25|4|"])
        .com("usuarios", "id_usuario cd_senha", &["X|SEGREDO"]);
    let (c, l) = (banco::em_memoria().unwrap(), Connection::open_in_memory().unwrap());
    let r = carregar(&c, &l, &mut [nova.origem("nova"), antiga.origem("antiga")], &mut |_| {}).unwrap();
    assert_eq!((r.clientes, r.seguros), (4, 4));
    (c, l)
}

fn um<T: rusqlite::types::FromSql>(c: &Connection, q: &str) -> T {
    c.query_row(q, [], |r| r.get(0)).unwrap_or_else(|e| panic!("{q}: {e}"))
}

#[test]
fn codigo_reaproveitado_nao_mistura_pessoas() {
    let (c, _) = cenario();
    let dona: String = um(&c, "SELECT c.nome FROM seguros s JOIN clientes c ON c.id=s.cliente_id WHERE apolice='2000'");
    assert_eq!(dona, "CARLA SUMIDA");
    let n: i64 = um(&c, "SELECT count(*) FROM clientes WHERE nome='ANA TESTE'");
    assert_eq!(n, 1);
}

#[test]
fn versao_nova_manda_e_antiga_completa() {
    let (c, _) = cenario();
    let (email, obs): (String, String) =
        c.query_row("SELECT email,obs FROM clientes WHERE nome='ANA TESTE'", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!((email.as_str(), obs.as_str()), ("ana@exemplo.com", "nota nova"));
    assert_eq!(um::<String>(&c, "SELECT valor FROM divergencias WHERE campo='obs'"), "nota velha");
    // Mesma apólice nas duas versões: uma só, com o início antigo registrado.
    assert_eq!(um::<i64>(&c, "SELECT count(*) FROM seguros WHERE apolice='1000' AND sequencia=0"), 1);
    assert_eq!(um::<String>(&c, "SELECT valor FROM divergencias WHERE entidade='seguro' AND campo='inicio'"), "2020-01-02");
    // A parcela 3 só existia na versão antiga de uma apólice que já tem parcelas.
    assert_eq!(um::<i64>(&c, "SELECT count(*) FROM parcelas p JOIN seguros s ON s.id=p.seguro_id WHERE s.apolice='1000'"), 2);
    assert_eq!(um::<i64>(&c, "SELECT premio_total_c FROM seguros WHERE apolice='1000' AND sequencia=0"), 11050);
}

#[test]
fn detalhes_e_ligacoes() {
    let (c, _) = cenario();
    assert_eq!(um::<String>(&c, "SELECT descricao FROM veiculos"), "VOLKSWAGEN GOL");
    assert_eq!(um::<i64>(&c, "SELECT count(*) FROM comissoes WHERE seguro_id IS NOT NULL AND valor_c=1234"), 1);
    assert_eq!(um::<i64>(&c, "SELECT count(*) FROM seguros WHERE cancelado=1 AND apolice='1000'"), 2);
    let orfa: String = um(&c, "SELECT c.nome FROM seguros s JOIN clientes c ON c.id=s.cliente_id WHERE apolice='7777'");
    assert!(orfa.contains("NÃO LOCALIZADO"));
    assert_eq!(um::<String>(&c, "SELECT emissao FROM seguros WHERE apolice='7777'"), "", "ano impossível é descartado");
    assert_eq!(um::<i64>(&c, "SELECT count(*) FROM pragma_foreign_key_check"), 0);
}

#[test]
fn camada_bruta_guarda_tudo_menos_segredos() {
    let (c, l) = cenario();
    assert_eq!(um::<i64>(&l, "SELECT count(*) FROM clientes"), 5);
    assert_eq!(um::<i64>(&l, "SELECT _fontes FROM usuarios"), 3, "linha idêntica gravada uma vez, com as duas origens");
    assert_eq!(um::<i64>(&l, "SELECT count(*) FROM pragma_table_info('usuarios') WHERE name LIKE '%senha%'"), 0);
    assert_eq!(um::<i64>(&l, "SELECT count(*) FROM sqlite_master WHERE name='snh'"), 0);
    assert_eq!(um::<String>(&l, "SELECT cd_cartao FROM cheques WHERE cd_cartao IS NOT NULL"), "****1111");
    assert_eq!(um::<String>(&c, "SELECT documento FROM parcelas WHERE documento<>''"), "cartão final 1111");
}

#[test]
fn cotacoes_da_azul_vao_para_a_ficha() {
    let mes = |dono: &str| Origem {
        especie: Especie::Azul,
        ..Falsa::default()
            .com(
                "cliente",
                "cpfcgc filial digito pessoa nmclien rddd restac ccep ccompcep cnumero",
                &["529982247|0|25|F|ANA TESTE|2222|3333|0|0|10"],
            )
            .com(
                "proposta",
                "nupropo clcpfcgc cldigito clpessoa dtemiss dtinvga vltotal",
                &["7|529982247|25|F|2011-03-16|2011-03-20|989.50"],
            )
            .com("itemauto", "nupropo nmmarca nuplaca nuchass", &["7|GOL|abc-1234|x"])
            .origem(dono)
    };
    let (c, l) = (banco::em_memoria().unwrap(), Connection::open_in_memory().unwrap());
    let r = carregar(&c, &l, &mut [mes("fev"), mes("jan")], &mut |_| {}).unwrap();
    assert_eq!(r.clientes, 1);
    assert_eq!(um::<i64>(&c, "SELECT count(*) FROM cotacoes"), 1, "a mesma cotação em dois meses entra uma vez");
    assert_eq!(um::<String>(&c, "SELECT placa||total_c||inicio FROM cotacoes"), "ABC1234989502011-03-20");
    assert_eq!(um::<String>(&c, "SELECT ddd||'-'||numero FROM telefones"), "-22223333", "número partido entre DDD e telefone");
    assert_eq!(um::<i64>(&c, "SELECT count(*) FROM enderecos"), 0, "endereço sem rua, cidade nem CEP não entra");
}

#[test]
fn identidade_sem_enganos() {
    let v = |cli: &[&str], seg: &[&str]| Falsa::default().com("clientes", CLI, cli).com("seguros", SEG, seg);
    // CPF corrigido entre versões: a mesma pessoa e a mesma apólice.
    let nova = v(
        &["1|CARLOS TESTE|52998224725|F|1960-05-05||Visa 4111 1111 1111 1111", "2|JOSE SILVA||F|1950-01-01||"],
        &["1|0|1|05886|31|N|600|2019-01-01|2020-01-01|2019-01-01 10:00:00||1"],
    );
    let velha = v(
        &["1|CARLOS TESTE|11144477735|F|1960-05-05||", "9|JOSE SILVA||F|1980-01-01||"],
        &[
            "1|0|1|05886|31|N|600|2019-01-01|2020-01-01|2019-01-01 10:00:00||1",
            "2|0|9|05886|31|N|80|2015-01-01|2016-01-01|2015-01-01 10:00:00||1",
        ],
    );
    let (c, l) = (banco::em_memoria().unwrap(), Connection::open_in_memory().unwrap());
    let r = carregar(&c, &l, &mut [nova.origem("nova"), velha.origem("velha")], &mut |_| {}).unwrap();
    assert_eq!((r.clientes, r.seguros), (3, 2), "homônimos de nascimento diferente ficam separados");
    assert_eq!(um::<String>(&c, "SELECT nascimento FROM clientes c JOIN seguros s ON s.cliente_id=c.id WHERE apolice='80'"), "1980-01-01");
    assert_eq!(um::<String>(&c, "SELECT obs FROM clientes WHERE obs<>''"), "Visa ****1111");
    assert_eq!(um::<i64>(&l, "SELECT count(*) FROM clientes WHERE tx_observacao LIKE '%4111 1111%'"), 0);
}

/// Roda só quando há dados reais por perto: `SICS_DATA=data cargo test`.
#[test]
fn dados_reais_se_disponiveis() {
    let Some(pasta) = std::env::var_os("SICS_DATA") else { return };
    let dir = std::env::temp_dir().join(format!("sicsopen-teste-{}", std::process::id()));
    let pasta = std::path::PathBuf::from(pasta);
    let pasta = if pasta.is_relative() { std::path::Path::new("..").join(pasta) } else { pasta };
    let r = sicsopen_nucleo::importar::importar(std::slice::from_ref(&pasta), &dir, false, &mut |_| {}).unwrap();
    // Nenhuma apólice se perde: soma das novidades de cada versão = total.
    assert_eq!(r.fontes.iter().map(|f| f.4).sum::<i64>(), r.seguros);
    assert!(r.seguros >= r.fontes.iter().map(|f| f.2).max().unwrap());
    let c = banco::abrir(&dir.join("sicsopen.db")).unwrap();
    assert_eq!(um::<i64>(&c, "SELECT count(*) FROM pragma_foreign_key_check"), 0);
    assert_eq!(um::<i64>(&c, "SELECT count(*) FROM seguros WHERE inicio='' OR termino=''"), 0);
    drop(c);
    // Segunda importação sem confirmação é recusada.
    let e = sicsopen_nucleo::importar::importar(&[pasta], &dir, false, &mut |_| {}).unwrap_err();
    assert!(e.0.contains("Já existem dados"), "{e}");
    std::fs::remove_dir_all(dir).unwrap();
}
