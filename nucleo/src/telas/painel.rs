use crate::app::{tela, App, R};
use crate::texto::{fmt_data, fmt_int, fmt_reais, somar_dias};
use crate::vista::{
    botao, cartao, col, col_fixa, col_num, entrada, filtros, link, secao, selo, t, tabela_ou, titulo, Bloco, Celula, Cor, Tabela,
};

/// Apólices que pedem renovação: última da sua sequência, não canceladas nem
/// marcadas como "não renovar".
pub const RENOVAVEL: &str = "s.cancelado=0 AND s.nao_renovar=0 AND s.tipo<>'E' AND NOT EXISTS(
  SELECT 1 FROM seguros n WHERE n.cadeia=s.cadeia AND n.cadeia<>'' AND n.termino>s.termino)";

pub fn inicio(a: &mut App) -> R {
    let n = |q: &str| a.c.query_row(q, [&a.hoje], |r| r.get::<_, i64>(0));
    let clientes = n("SELECT count(*) FROM clientes WHERE ?1<>''")?;
    if clientes == 0 {
        let m = vec![Bloco::Quadro(vec![
            titulo("Bem-vindo(a) ao SicsOpen"),
            crate::vista::paragrafo(vec![t("Ainda não há clientes cadastrados.")]),
            Bloco::Botoes(vec![
                botao("Trazer os dados do SICS antigo", "/config/importar").principal(),
                botao("Cadastrar o primeiro cliente", "/clientes/novo"),
            ]),
        ])];
        return tela("Início", "/", m);
    }
    let vigentes = n("SELECT count(*) FROM seguros WHERE cancelado=0 AND tipo<>'E' AND ?1 BETWEEN inicio AND termino")?;
    let total = n("SELECT count(*) FROM seguros WHERE ?1<>''")?;
    let abertas = n("SELECT count(*) FROM parcelas p JOIN seguros s ON s.id=p.seguro_id WHERE p.pago_em='' AND p.situacao_legado IS NULL AND s.cancelado=0 AND p.vencimento<?1")?;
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

    let mut busca = filtros(vec![entrada("q", "Procurar cliente, CPF, telefone, placa ou apólice", "").largura(4).foco(true)], "Procurar");
    busca.acao = "/clientes".into();
    busca.botoes = vec![botao("Novo cliente", "/clientes/novo").tecla('n')];
    let grande = |nome: &str, n: i64, url: &str| crate::vista::Cartao { numero: fmt_int(n), ..cartao(nome, url) };
    let cartoes = Bloco::Cartoes(vec![
        grande("Clientes", clientes, "/clientes"),
        grande("Apólices vigentes", vigentes, "/seguros?situacao=vigentes"),
        grande("Apólices no histórico", total, "/seguros"),
        grande("Parcelas atrasadas", abertas, "/parcelas?situacao=atrasadas"),
    ]);

    let atraso = |data: &str, texto: &str, cor| if data < a.hoje.as_str() { selo(texto, cor) } else { t("") };
    let renovacoes = Tabela::new(
        vec![col_fixa(""), col("")],
        ren.iter()
            .map(|(id, nome, ramo, cia, fim)| {
                vec![
                    Celula::de(vec![vec![t(fmt_data(fim)), atraso(fim, "vencida", Cor::Ruim)]]),
                    Celula::de(vec![vec![link(nome, format!("/seguros/{id}"))], vec![t(format!("{ramo} · {cia}")).fraco()]]),
                ]
            })
            .collect(),
    );
    let agenda = Tabela::new(
        vec![col_fixa(""), col("")],
        age.iter()
            .map(|(id, data, hora, titulo_)| {
                vec![
                    Celula::de(vec![vec![t(format!("{} {hora}", fmt_data(data))), atraso(data, "atrasado", Cor::Alerta)]]),
                    link(titulo_, format!("/agenda/{id}")).into(),
                ]
            })
            .collect(),
    );
    let aniversarios = Tabela::new(
        vec![col_fixa(""), col(""), col_num("")],
        ani.iter()
            .map(|(id, nome, d, anos)| {
                let hoje = if *d == dia { selo("hoje", Cor::Ok) } else { t("") };
                vec![Celula::de(vec![vec![t(d), hoje]]), link(nome, format!("/clientes/{id}")).into(), format!("{anos} anos").into()]
            })
            .collect(),
    );

    let esquerda = vec![
        secao("Renovações (últimos 30 e próximos 60 dias)"),
        tabela_ou(renovacoes, "Nenhuma apólice vencendo neste período."),
        secao("Agenda"),
        if age.is_empty() {
            Bloco::Quadro(vec![crate::vista::paragrafo(vec![t("Nenhum compromisso pendente.").fraco(), link("Marcar um", "/agenda/novo")])])
        } else {
            Bloco::Tabela(agenda)
        },
    ];
    let mut direita = vec![secao("Aniversariantes do mês"), tabela_ou(aniversarios, "Nenhum aniversariante este mês.")];
    if !com.is_empty() {
        let linhas = com
            .iter()
            .map(|(ano, v)| {
                vec![
                    link(ano, format!("/comissoes?de=01/01/{ano}&ate=31/12/{ano}")).into(),
                    Celula::barra((*v).max(0) as f64 / maior as f64),
                    fmt_reais(*v).into(),
                ]
            })
            .collect();
        direita.push(secao("Comissões por ano"));
        direita.push(Tabela::new(vec![col_fixa(""), col(""), col_num("")], linhas).into());
    }
    tela("Início", "/", vec![busca.into(), cartoes, Bloco::Colunas(vec![esquerda, direita])])
}
