//! Folga para o PC fraco: telas com muito mais dados que os de hoje.

use crate::comum::Sistema;
use std::time::{Duration, Instant};

/// Tempo de processador gasto por esta thread: o relógio de parede mentiria
/// numa máquina ocupada. Fora do Linux, sobra o relógio.
fn cpu(inicio: Instant) -> Duration {
    std::fs::read_to_string("/proc/thread-self/schedstat")
        .ok()
        .and_then(|t| t.split(' ').next()?.parse().ok())
        .map_or_else(|| inicio.elapsed(), Duration::from_nanos)
}

/// Cerca de dez vezes a base real: 3 mil clientes e 9 mil apólices, geradas
/// dentro do próprio SQLite para o teste ser rápido.
const MASSA: &str = "
BEGIN;
INSERT INTO ramos(id,nome) VALUES(1,'AUTO'),(2,'RESIDENCIAL');
INSERT INTO seguradoras(id,codigo,nome) VALUES(1,'1','UM'),(2,'2','DOIS');
WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<3000),
  x(i,nome) AS (SELECT i,
    CASE i%8 WHEN 0 THEN 'Ana' WHEN 1 THEN 'João' WHEN 2 THEN 'Maria' WHEN 3 THEN 'José' WHEN 4 THEN 'Antônio' WHEN 5 THEN 'Luíza' WHEN 6 THEN 'Sérgio' ELSE 'Cecília' END||' '||
    CASE (i/8)%8 WHEN 0 THEN 'Silva' WHEN 1 THEN 'Souza' WHEN 2 THEN 'Conceição' WHEN 3 THEN 'Araújo' WHEN 4 THEN 'Pereira' WHEN 5 THEN 'Lima' WHEN 6 THEN 'Gonçalves' ELSE 'Melo' END||' '||i FROM n)
INSERT INTO clientes(id,nome,nome_busca,doc,nascimento) SELECT i,nome,normalizar(nome),printf('%011d',i),printf('19%02d-%02d-15',40+i%50,1+i%12) FROM x;
INSERT INTO telefones(cliente_id,ddd,numero) SELECT id,'21',printf('9%08d',id) FROM clientes;
INSERT INTO enderecos(cliente_id,logradouro,cidade,cep) SELECT id,'Rua','Rio','20000000' FROM clientes;
WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<9000),
  x(i,ini) AS (SELECT i,date('now','localtime',-(i*7919%1500)||' days') FROM n)
INSERT INTO seguros(id,cliente_id,seguradora_id,ramo_id,cadeia,apolice,inicio,termino,premio_total_c)
  SELECT i,1+(i-1)%3000,1+i%2,1+i%2,'S'||i,printf('%08d',i),ini,date(ini,'+1 year'),i*10 FROM x;
INSERT INTO veiculos(seguro_id,descricao,placa) SELECT id,'Gol',printf('ABC%04d',id) FROM seguros;
INSERT INTO parcelas(seguro_id,numero,vencimento,valor_c,comissao_prevista_c)
  SELECT s.id,p.column1,date(s.inicio,(p.column1*30)||' days'),100,10 FROM seguros s,(VALUES(1),(2),(3),(4)) p;
INSERT INTO comissoes(seguradora_id,seguro_id,data,segurado,documento,valor_c) SELECT 1,id,inicio,'SEGURADO',id,10 FROM seguros;
COMMIT;
";

#[test]
fn telas_respondem_rapido_com_dez_vezes_a_base_real() {
    let mut s = Sistema::logado();
    s.sql(MASSA);
    assert_eq!(s.n("SELECT count(*) FROM parcelas"), 36_000);
    // Limite folgado (compilação de depuração): pega consulta sem índice ou quadrática.
    let limite = Duration::from_millis(1_500);
    let relogio = Instant::now();
    let mut tempos = Vec::new();
    for url in [
        "/",
        "/clientes",
        "/clientes?q=silva",
        "/clientes?q=999",
        "/clientes?q=abc0100",
        "/clientes?p=75",
        "/clientes/17",
        "/seguros",
        "/seguros?q=araujo",
        "/seguros?situacao=vigentes",
        "/seguros?situacao=renovar",
        "/seguros/4321",
        "/parcelas",
        "/parcelas?situacao=atrasadas",
        "/parcelas?p=500",
        "/comissoes",
        "/comissoes?q=segurado",
        "/sinistros",
        "/agenda",
        "/cadastros/seguradoras",
        "/relatorios/renovacoes",
        "/relatorios/producao-ano",
        "/relatorios/comissoes",
        "/relatorios/aniversariantes",
    ] {
        let t = cpu(relogio);
        s.ver(url);
        tempos.push((cpu(relogio) - t, url));
    }
    tempos.sort_unstable_by(|a, b| b.cmp(a));
    println!("CPU das telas mais lentas: {:?}", &tempos[..6]);
    assert!(tempos[0].0 < limite, "{:?}", &tempos[..4]);
}
