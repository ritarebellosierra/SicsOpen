use super::*;
use crate::app::{tela, App, R};
use crate::texto::{fmt_data, fmt_int, fmt_reais, somar_dias};

/// Apólices que pedem renovação: última da sua sequência, não canceladas nem
/// marcadas como "não renovar".
pub const RENOVAVEL: &str = "s.cancelado=0 AND s.nao_renovar=0 AND s.tipo<>'E' AND NOT EXISTS(
  SELECT 1 FROM seguros n WHERE n.cadeia=s.cadeia AND n.cadeia<>'' AND n.termino>s.termino)";

pub fn inicio(a: &mut App) -> R {
    let n = |q: &str| a.c.query_row(q, [&a.hoje], |r| r.get::<_, i64>(0));
    let clientes = n("SELECT count(*) FROM clientes WHERE ?1<>''")?;
    if clientes == 0 {
        let m = html! {
            div class="cartao" {
                h1 { "Bem-vindo(a) ao SicsOpen" }
                p { "Ainda não há clientes cadastrados." }
                div class="botoes" {
                    a class="botao principal" href="/config/importar" { "Trazer os dados do SICS antigo" }
                    a class="botao" href="/clientes/novo" { "Cadastrar o primeiro cliente" }
                }
            }
        };
        return tela("Início", "/", m);
    }
    let vigentes = n("SELECT count(*) FROM seguros WHERE cancelado=0 AND tipo<>'E' AND ?1 BETWEEN inicio AND termino")?;
    let total = n("SELECT count(*) FROM seguros WHERE ?1<>''")?;
    let abertas = n("SELECT count(*) FROM parcelas p JOIN seguros s ON s.id=p.seguro_id WHERE p.pago_em='' AND s.fonte IS NULL AND s.cancelado=0 AND p.vencimento<=?1")?;
    let (de, ate) = (somar_dias(&a.hoje, -30).unwrap_or_default(), somar_dias(&a.hoje, 60).unwrap_or_default());

    let mut st = a.c.prepare_cached(&format!(
        "SELECT s.id,c.nome,coalesce(r.nome,''),coalesce(g.nome,''),s.termino FROM seguros s JOIN clientes c ON c.id=s.cliente_id
         LEFT JOIN ramos r ON r.id=s.ramo_id LEFT JOIN seguradoras g ON g.id=s.seguradora_id
         WHERE s.termino BETWEEN ?1 AND ?2 AND {RENOVAVEL} ORDER BY s.termino LIMIT 15"
    ))?;
    type Ren = (i64, String, String, String, String);
    let ren: Vec<Ren> =
        st.query_map([&de, &ate], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<Result<_, _>>()?;

    let mut st = a.c.prepare_cached(
        "SELECT id,nome,substr(nascimento,9,2)||'/'||substr(nascimento,6,2), CAST(substr(?1,1,4) AS INTEGER)-CAST(substr(nascimento,1,4) AS INTEGER)
         FROM clientes WHERE pessoa='F' AND nascimento<>'' AND substr(nascimento,6,2)=substr(?1,6,2) ORDER BY substr(nascimento,9,2),nome LIMIT 40",
    )?;
    let ani: Vec<(i64, String, String, i64)> =
        st.query_map([&a.hoje], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
    let dia = format!("{}/{}", &a.hoje[8..10], &a.hoje[5..7]);

    let mut st = a.c.prepare_cached("SELECT id,data,hora,titulo FROM agenda WHERE feito=0 ORDER BY data,hora LIMIT 10")?;
    let age: Vec<(i64, String, String, String)> =
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;

    let mut st =
        a.c.prepare_cached("SELECT substr(data,1,4),sum(valor_c) FROM comissoes WHERE data<>'' GROUP BY 1 ORDER BY 1 DESC LIMIT 8")?;
    let com: Vec<(String, i64)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let maior = com.iter().map(|x| x.1).max().unwrap_or(1).max(1);

    let m = html! {
        form action="/clientes" class="filtros" {
            div class="largo" { label for="q" { "Procurar cliente, CPF, telefone, placa ou apólice" } input id="q" name="q" autofocus; }
            button class="principal" { "Procurar" }
            a class="botao" href="/clientes/novo" { "Novo cliente" }
        }
        div class="cartoes" {
            a class="cartao" href="/clientes" { "Clientes" strong { (fmt_int(clientes)) } }
            a class="cartao" href="/seguros?situacao=vigentes" { "Apólices vigentes" strong { (fmt_int(vigentes)) } }
            a class="cartao" href="/seguros" { "Apólices no histórico" strong { (fmt_int(total)) } }
            a class="cartao" href="/parcelas?situacao=atrasadas" { "Parcelas atrasadas" strong { (fmt_int(abertas)) } }
        }
        div class="duas" {
            section {
                h2 { "Renovações (últimos 30 e próximos 60 dias)" }
                @if ren.is_empty() { p class="cartao fraco" { "Nenhuma apólice vencendo neste período." } }
                @else { table { tbody { @for (id, nome, ramo, cia, fim) in &ren { tr {
                    td class="d" { (fmt_data(fim)) @if *fim < a.hoje { " " span class="selo ruim" { "vencida" } } }
                    td { a href=(format!("/seguros/{id}")) { (nome) } br; span class="fraco" { (ramo) " · " (cia) } }
                } } } } }
                h2 { "Agenda" }
                @if age.is_empty() { p class="cartao fraco" { "Nenhum compromisso pendente. " a href="/agenda/novo" { "Marcar um" } } }
                @else { table { tbody { @for (id, data, hora, t) in &age { tr {
                    td class="d" { (fmt_data(data)) " " (hora) @if *data < a.hoje { " " span class="selo alerta" { "atrasado" } } }
                    td { a href=(format!("/agenda/{id}")) { (t) } }
                } } } } }
            }
            section {
                h2 { "Aniversariantes do mês" }
                @if ani.is_empty() { p class="cartao fraco" { "Nenhum aniversariante este mês." } }
                @else { table { tbody { @for (id, nome, d, anos) in &ani { tr {
                    td class="d" { (d) @if *d == dia { " " span class="selo ok" { "hoje" } } }
                    td { a href=(format!("/clientes/{id}")) { (nome) } }
                    td class="n" { (anos) " anos" }
                } } } } }
                @if !com.is_empty() {
                    h2 { "Comissões por ano" }
                    table { tbody { @for (ano, v) in &com { tr {
                        td class="d" { a href=(format!("/comissoes?de=01/01/{ano}&ate=31/12/{ano}")) { (ano) } }
                        td { progress max=(maior) value=((*v).max(0)) { } }
                        td class="n" { (fmt_reais(*v)) }
                    } } } }
                }
            }
        }
    };
    tela("Início", "/", m)
}
