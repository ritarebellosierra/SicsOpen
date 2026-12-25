use super::cadastro::{self, campo, exigido, Entidade, Tipo};
use super::*;
use crate::app::{ir, tela, App, Saida, R};
use crate::http::Pedido;
use crate::texto::{digitos, fmt_cep, fmt_data, fmt_doc, fmt_telefone, normalizar};
use crate::Res;
use rusqlite::{params, types::Value as Valor, OptionalExtension};

pub const UF: &[(&str, &str)] = &[
    ("AC", "AC"),
    ("AL", "AL"),
    ("AM", "AM"),
    ("AP", "AP"),
    ("BA", "BA"),
    ("CE", "CE"),
    ("DF", "DF"),
    ("ES", "ES"),
    ("GO", "GO"),
    ("MA", "MA"),
    ("MG", "MG"),
    ("MS", "MS"),
    ("MT", "MT"),
    ("PA", "PA"),
    ("PB", "PB"),
    ("PE", "PE"),
    ("PI", "PI"),
    ("PR", "PR"),
    ("RJ", "RJ"),
    ("RN", "RN"),
    ("RO", "RO"),
    ("RR", "RR"),
    ("RS", "RS"),
    ("SC", "SC"),
    ("SE", "SE"),
    ("SP", "SP"),
    ("TO", "TO"),
];
const CIVIL: &[(&str, &str)] =
    &[("S", "Solteiro(a)"), ("C", "Casado(a)"), ("D", "Divorciado(a)/Separado(a)"), ("V", "Viúvo(a)"), ("U", "União estável")];

static CLIENTE: Entidade = Entidade {
    tabela: "clientes",
    nome: "cliente",
    campos: &[
        exigido("nome", "Nome completo ou razão social", Tipo::Texto, 4),
        exigido("pessoa", "Tipo", Tipo::Opcoes(&[("F", "Pessoa física"), ("J", "Empresa")]), 2),
        campo("doc", "CPF ou CNPJ", Tipo::Documento, 2),
        campo("nascimento", "Nascimento / fundação", Tipo::Data, 2),
        campo("sexo", "Sexo", Tipo::Opcoes(&[("F", "Feminino"), ("M", "Masculino")]), 1),
        campo("estado_civil", "Estado civil", Tipo::Opcoes(CIVIL), 1),
        campo("email", "E-mail", Tipo::Email, 3),
        campo("profissao", "Profissão / atividade", Tipo::Texto, 3),
        campo("rg", "RG", Tipo::Texto, 2),
        campo("rg_orgao", "Órgão emissor", Tipo::Texto, 1),
        campo("rg_data", "Emissão do RG", Tipo::Data, 1),
        campo("contato", "Pessoa de contato", Tipo::Texto, 2),
        campo("cnh", "CNH", Tipo::Texto, 2),
        campo("cnh_categoria", "Categoria", Tipo::Texto, 1),
        campo("cnh_vencimento", "Vencimento da CNH", Tipo::Data, 1),
        campo("obs", "Observações", Tipo::Area, 6),
    ],
};
static ENDERECO: Entidade = Entidade {
    tabela: "enderecos",
    nome: "endereço",
    campos: &[
        campo("rotulo", "Descrição (casa, trabalho…)", Tipo::Texto, 2),
        campo("cep", "CEP", Tipo::Cep, 1),
        exigido("logradouro", "Rua / avenida", Tipo::Texto, 3),
        campo("numero", "Número", Tipo::Texto, 1),
        campo("complemento", "Complemento", Tipo::Texto, 2),
        campo("bairro", "Bairro", Tipo::Texto, 3),
        campo("cidade", "Cidade", Tipo::Texto, 4),
        campo("uf", "Estado", Tipo::Opcoes(UF), 1),
        campo("atual", "Endereço atual", Tipo::SimNao, 1),
    ],
};
static TELEFONE: Entidade = Entidade {
    tabela: "telefones",
    nome: "telefone",
    campos: &[
        campo("ddd", "DDD", Tipo::Digitos, 1),
        exigido("numero", "Número", Tipo::Digitos, 2),
        campo("rotulo", "Descrição (celular, recado…)", Tipo::Texto, 2),
        campo("atual", "Em uso", Tipo::SimNao, 1),
    ],
};
static CONTA: Entidade = Entidade {
    tabela: "contas",
    nome: "conta bancária",
    campos: &[
        exigido("banco", "Banco", Tipo::Texto, 3),
        campo("agencia", "Agência", Tipo::Texto, 1),
        exigido("conta", "Conta", Tipo::Texto, 2),
    ],
};

fn filho(n: &str) -> Option<&'static Entidade> {
    match n {
        "enderecos" => Some(&ENDERECO),
        "telefones" => Some(&TELEFONE),
        "contas" => Some(&CONTA),
        _ => None,
    }
}

pub fn rota(a: &mut App, p: &Pedido, r: &[&str]) -> R {
    match r {
        [] => lista(a, p),
        ["novo"] => editar(a, p, None),
        [id, resto @ ..] => {
            let Ok(id) = id.parse::<i64>() else { return Ok(Saida::NaoAchei) };
            let Some(nome) = nome(a, id)? else { return Ok(Saida::NaoAchei) };
            match resto {
                [] => ver(a, id),
                ["editar"] => editar(a, p, Some(id)),
                ["excluir"] => excluir(a, p, id, &nome),
                ["unir", outro] => match outro.parse::<i64>() {
                    Ok(o) if o != id => unir(a, p, id, &nome, o),
                    _ => Ok(Saida::NaoAchei),
                },
                ["vinculos"] => vinculo(a, p, id, &nome),
                ["vinculos", v, "excluir"] if p.post => {
                    a.c.execute("DELETE FROM vinculos WHERE id=?1 AND (cliente_id=?2 OR parente_id=?2)", params![v, id])?;
                    ir("Vínculo removido.", format!("/clientes/{id}"))
                }
                [t, item] => match filho(t) {
                    Some(e) => item_filho(a, p, id, &nome, e, item),
                    None => Ok(Saida::NaoAchei),
                },
                [t, item, "excluir"] if p.post => match filho(t) {
                    Some(e) => {
                        a.c.execute(&format!("DELETE FROM {} WHERE id=?1 AND cliente_id=?2", e.tabela), params![item, id])?;
                        ir("Excluído.", format!("/clientes/{id}"))
                    }
                    None => Ok(Saida::NaoAchei),
                },
                _ => Ok(Saida::NaoAchei),
            }
        }
    }
}

pub fn nome(a: &App, id: i64) -> Res<Option<String>> {
    Ok(a.c.prepare_cached("SELECT nome FROM clientes WHERE id=?1")?.query_row([id], |r| r.get(0)).optional()?)
}

/// Condição e parâmetros da busca livre de clientes.
fn busca(q: &str) -> (String, Vec<Valor>) {
    let mut cond = vec!["1=1".to_string()];
    let mut v = Vec::new();
    let n = normalizar(q);
    if !n.is_empty() {
        let mut alt = Vec::new();
        // Todas as palavras, em qualquer ordem.
        let mut palavras = Vec::new();
        for w in n.split(' ') {
            v.push(Valor::Text(format!("%{w}%")));
            palavras.push(format!("c.nome_busca LIKE ?{}", v.len()));
        }
        alt.push(format!("({})", palavras.join(" AND ")));
        let d = digitos(q);
        if d.len() >= 3 {
            v.push(Valor::Text(format!("%{d}%")));
            let k = v.len();
            alt.push(format!("c.doc LIKE ?{k}"));
            alt.push(format!("EXISTS(SELECT 1 FROM telefones t WHERE t.cliente_id=c.id AND t.ddd||t.numero LIKE ?{k})"));
            alt.push(format!("EXISTS(SELECT 1 FROM seguros s WHERE s.cliente_id=c.id AND (s.apolice LIKE ?{k} OR s.proposta LIKE ?{k}))"));
        }
        let placa: String = q.to_uppercase().chars().filter(|c| c.is_alphanumeric()).collect();
        if (3..=17).contains(&placa.len()) {
            v.push(Valor::Text(format!("{placa}%")));
            let k = v.len();
            alt.push(format!(
                "EXISTS(SELECT 1 FROM veiculos x JOIN seguros s ON s.id=x.seguro_id WHERE s.cliente_id=c.id AND (x.placa LIKE ?{k} OR x.chassi LIKE ?{k}))"
            ));
        }
        v.push(Valor::Text(format!("%{}%", q.trim().to_lowercase())));
        alt.push(format!("c.email LIKE ?{}", v.len()));
        cond.push(format!("({})", alt.join(" OR ")));
    }
    (cond.join(" AND "), v)
}

struct Linha {
    id: i64,
    nome: String,
    doc: String,
    tel: String,
    cidade: String,
    apolices: i64,
    fim: String,
}

fn lista(a: &App, p: &Pedido) -> R {
    let q = p.q.get("q");
    let pag = p.q.i("p").unwrap_or(1).max(1);
    let (cond, mut v) = busca(q);
    let total: i64 =
        a.c.prepare_cached(&format!("SELECT count(*) FROM clientes c WHERE {cond}"))?
            .query_row(rusqlite::params_from_iter(&v), |r| r.get(0))?;
    v.push(Valor::Integer(PAGINA));
    v.push(Valor::Integer((pag - 1) * PAGINA));
    let (l, o) = (v.len() - 1, v.len());
    let mut st = a.c.prepare_cached(&format!(
        "SELECT c.id,c.nome,c.doc,
          coalesce((SELECT ddd||'|'||numero FROM telefones WHERE cliente_id=c.id ORDER BY atual DESC,id LIMIT 1),''),
          coalesce((SELECT bairro||CASE WHEN bairro<>'' AND cidade<>'' THEN ', ' ELSE '' END||cidade FROM enderecos WHERE cliente_id=c.id ORDER BY atual DESC,id LIMIT 1),''),
          (SELECT count(*) FROM seguros WHERE cliente_id=c.id),
          coalesce((SELECT max(termino) FROM seguros WHERE cliente_id=c.id AND cancelado=0),'')
         FROM clientes c WHERE {cond} ORDER BY c.nome_busca LIMIT ?{l} OFFSET ?{o}"
    ))?;
    let linhas: Vec<Linha> = st
        .query_map(rusqlite::params_from_iter(&v), |r| {
            Ok(Linha {
                id: r.get(0)?,
                nome: r.get(1)?,
                doc: r.get(2)?,
                tel: r.get(3)?,
                cidade: r.get(4)?,
                apolices: r.get(5)?,
                fim: r.get(6)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    let m = html! {
        div class="topo" { h1 { "Clientes" } a class="botao principal" href="/clientes/novo" accesskey="n" { "Novo cliente" } }
        form class="filtros" {
            div class="largo" { label for="q" { "Nome, CPF/CNPJ, telefone, placa, apólice ou e-mail" } input id="q" name="q" value=(q) autofocus; }
            button class="principal" { "Procurar" }
            @if !q.is_empty() { a class="botao" href="/clientes" { "Limpar" } }
        }
        @if linhas.is_empty() { p class="cartao" { "Nenhum cliente encontrado." } }
        @else {
            table {
                thead { tr { th { "Nome" } th { "CPF/CNPJ" } th { "Telefone" } th { "Bairro / cidade" } th class="n" { "Apólices" } th { "Última vigência" } } }
                tbody { @for l in &linhas { tr {
                    td { a href=(format!("/clientes/{}", l.id)) { (l.nome) } }
                    td class="d" { (fmt_doc(&l.doc)) }
                    td class="d" { @if let Some((d, n)) = l.tel.split_once('|') { (fmt_telefone(d, n)) } }
                    td { (l.cidade) }
                    td class="n" { (l.apolices) }
                    td class="d" { (fmt_data(&l.fim)) @if !l.fim.is_empty() && l.fim >= a.hoje { " " span class="selo ok" { "vigente" } } }
                } } }
            }
        }
        (paginas(&p.q, pag, total))
    };
    tela("Clientes", "/clientes", m)
}

fn editar(a: &mut App, p: &Pedido, id: Option<i64>) -> R {
    let mut erros = Vec::new();
    let mut f = p.f.clone();
    if p.post {
        match cadastro::validar(&CLIENTE, &f) {
            Ok(v) => {
                let doc = digitos(f.get("doc"));
                let repetido: Option<String> = if doc.is_empty() {
                    None
                } else {
                    a.c.query_row("SELECT nome FROM clientes WHERE doc=?1 AND id<>?2 LIMIT 1", params![doc, id.unwrap_or(0)], |r| r.get(0))
                        .optional()?
                };
                // Documento já repetido no SICS pode continuar; novo repetido, não.
                let antes: String = match id {
                    Some(i) => a.c.query_row("SELECT doc FROM clientes WHERE id=?1", [i], |r| r.get(0))?,
                    None => String::new(),
                };
                match repetido.filter(|_| antes != doc) {
                    Some(n) => erros.push(("doc", format!("Este documento já é de {n}."))),
                    None => {
                        let agora: String = a.c.query_row("SELECT datetime('now','localtime')", [], |r| r.get(0))?;
                        let fixos = [("nome_busca", Valor::Text(normalizar(f.get("nome")))), ("alterado_em", Valor::Text(agora))];
                        let id = cadastro::gravar(&a.c, &CLIENTE, id, v, &fixos)?;
                        return ir("Cliente salvo.", format!("/clientes/{id}"));
                    }
                }
            }
            Err(e) => erros = e,
        }
    } else if let Some(id) = id {
        f = cadastro::carregar(&a.c, &CLIENTE, id)?.unwrap_or_default();
    } else {
        f.definir("pessoa", "F");
    }
    let (t, voltar) = match id {
        Some(i) => ("Editar cliente", format!("/clientes/{i}")),
        None => ("Novo cliente", "/clientes".into()),
    };
    let m = html! { h1 { (t) } (cadastro::formulario(&a.c, &CLIENTE, &f, &erros, &voltar)?) };
    tela(t, "/clientes", m)
}

fn item_filho(a: &mut App, p: &Pedido, cli: i64, nome: &str, e: &'static Entidade, item: &str) -> R {
    let id = match item {
        "novo" => None,
        x => match x.parse::<i64>() {
            Ok(i) => Some(i),
            Err(_) => return Ok(Saida::NaoAchei),
        },
    };
    if let Some(i) = id {
        let dele: bool =
            a.c.query_row(&format!("SELECT EXISTS(SELECT 1 FROM {} WHERE id=?1 AND cliente_id=?2)", e.tabela), params![i, cli], |r| {
                r.get(0)
            })?;
        if !dele {
            return Ok(Saida::NaoAchei);
        }
    }
    let voltar = format!("/clientes/{cli}");
    let mut erros = Vec::new();
    let mut f = p.f.clone();
    if p.post {
        match cadastro::validar(e, &f) {
            Ok(v) => {
                cadastro::gravar(&a.c, e, id, v, &[("cliente_id", Valor::Integer(cli))])?;
                return ir("Salvo.", voltar);
            }
            Err(x) => erros = x,
        }
    } else if let Some(i) = id {
        f = cadastro::carregar(&a.c, e, i)?.unwrap_or_default();
    } else {
        f.definir("atual", "1");
    }
    let m = html! {
        h1 { (if id.is_some() { "Editar " } else { "Adicionar " }) (e.nome) }
        p { "Cliente: " strong { (nome) } }
        (cadastro::formulario(&a.c, e, &f, &erros, &voltar)?)
        @if let Some(i) = id { (acao(&format!("/clientes/{cli}/{}/{i}/excluir", e.tabela), "Excluir", "perigo")) }
    };
    tela(e.nome, "/clientes", m)
}

fn excluir(a: &mut App, p: &Pedido, id: i64, nome: &str) -> R {
    let n: i64 = a.c.query_row("SELECT count(*) FROM seguros WHERE cliente_id=?1", [id], |r| r.get(0))?;
    if n > 0 {
        a.avisar(false, format!("{nome} tem {n} apólice(s) no histórico e não pode ser excluído(a)."));
        return ver(a, id);
    }
    if p.post {
        a.c.execute("DELETE FROM divergencias WHERE entidade='cliente' AND registro_id=?1", [id])?;
        a.c.execute("DELETE FROM clientes WHERE id=?1", [id])?;
        return ir(format!("{nome} foi excluído(a)."), "/clientes");
    }
    let m = confirmar(
        &format!("Excluir {nome}?"),
        "O cadastro, os endereços e os telefones serão apagados.",
        &format!("/clientes/{id}/excluir"),
        &format!("/clientes/{id}"),
    );
    tela("Excluir cliente", "/clientes", m)
}

/// Junta o cadastro repetido `outro` neste: move tudo, completa campos vazios e
/// apaga o repetido. Nada das apólices se perde.
fn unir(a: &mut App, p: &Pedido, id: i64, nome_dele: &str, outro: i64) -> R {
    let Some(nome_outro) = nome(a, outro)? else { return Ok(Saida::NaoAchei) };
    if !p.post {
        let m = html! {
            div class="cartao" {
                h1 { "Unir cadastros repetidos?" }
                p { "Apólices, telefones e endereços de " strong { (nome_outro) } " (cadastro " (outro) ") passarão para " strong { (nome_dele) } " (cadastro " (id) "), e o cadastro " (outro) " deixará de existir." }
                p { "Só faça isso se tiver certeza de que é a mesma pessoa." }
                div class="botoes" { (acao(&format!("/clientes/{id}/unir/{outro}"), "Sim, é a mesma pessoa", "perigo")) a class="botao" href=(format!("/clientes/{id}")) { "Não, voltar" } }
            }
        };
        return tela("Unir cadastros", "/clientes", m);
    }
    let tx = a.c.unchecked_transaction()?;
    let par = [id, outro];
    for c in CLIENTE.campos.iter().filter(|c| !matches!(c.col, "nome" | "pessoa" | "obs")) {
        tx.execute(&format!("UPDATE clientes SET {0}=(SELECT {0} FROM clientes WHERE id=?2) WHERE id=?1 AND {0}=''", c.col), par)?;
    }
    tx.execute(
        "UPDATE clientes SET obs=trim(obs||char(10)||(SELECT obs FROM clientes WHERE id=?2),char(10)) WHERE id=?1
         AND instr(obs,(SELECT obs FROM clientes WHERE id=?2))=0",
        par,
    )?;
    tx.execute("DELETE FROM telefones WHERE cliente_id=?2 AND numero IN (SELECT numero FROM telefones WHERE cliente_id=?1)", par)?;
    tx.execute("DELETE FROM vinculos WHERE (cliente_id=?1 AND parente_id=?2) OR (cliente_id=?2 AND parente_id=?1)", par)?;
    for t in ["seguros", "telefones", "enderecos", "contas", "vinculos"] {
        tx.execute(&format!("UPDATE OR IGNORE {t} SET cliente_id=?1 WHERE cliente_id=?2"), par)?;
    }
    tx.execute("UPDATE OR IGNORE vinculos SET parente_id=?1 WHERE parente_id=?2", par)?;
    tx.execute("UPDATE divergencias SET registro_id=?1 WHERE entidade='cliente' AND registro_id=?2", par)?;
    tx.execute("DELETE FROM clientes WHERE id=?1", [outro])?;
    tx.commit()?;
    ir("Cadastros unidos.", format!("/clientes/{id}"))
}

fn vinculo(a: &mut App, p: &Pedido, id: i64, nome: &str) -> R {
    if p.post {
        if let Some(outro) = p.f.i("parente").filter(|x| *x != id) {
            a.c.execute(
                "INSERT INTO vinculos(cliente_id,parente_id,tipo) VALUES(?1,?2,?3) ON CONFLICT(cliente_id,parente_id) DO UPDATE SET tipo=excluded.tipo",
                params![id, outro, p.f.get("tipo")],
            )?;
            return ir("Vínculo salvo.", format!("/clientes/{id}"));
        }
        a.avisar(false, "Escolha a outra pessoa.");
    }
    let todos = cadastro::opcoes(&a.c, "SELECT id,nome FROM clientes ORDER BY nome_busca")?;
    let m = html! {
        h1 { "Vincular a outro cliente" }
        form method="post" class="cartao" {
            div class="grade" {
                div class="campo l3" { label for="tipo" { "A outra pessoa é… (cônjuge, filho, sócio) de " (nome) } input id="tipo" name="tipo" autofocus; }
                div class="campo l3" { label for="parente" { "Outra pessoa" } select id="parente" name="parente" {
                    option value="" { "—" } @for (i, n) in &todos { option value=(i) { (n) } } } }
            }
            div class="botoes" { button class="principal" { "Salvar" } a class="botao" href=(format!("/clientes/{id}")) { "Cancelar" } }
        }
    };
    tela("Vínculo", "/clientes", m)
}

/// Bloco com valores que outras versões do SICS tinham para o registro.
pub fn divergencias(a: &App, ent: &str, id: i64) -> Res<Markup> {
    let mut st = a.c.prepare_cached(
        "SELECT d.campo,d.valor,f.nome FROM divergencias d JOIN fontes f ON f.id=d.fonte WHERE entidade=?1 AND registro_id=?2 ORDER BY d.campo,d.id",
    )?;
    let v: Vec<(String, String, String)> =
        st.query_map(params![ent, id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
    Ok(html! {
        @if !v.is_empty() {
            details class="cartao nao-imprime" {
                summary { "Informações diferentes em versões antigas do SICS (" (v.len()) ")" }
                table { tbody { @for (c, x, f) in &v { tr {
                    td class="d" { (c.replace('_', " ")) }
                    td class="texto" { @if matches!(c.as_str(), "nascimento" | "inicio" | "termino" | "cnh_vencimento") { (fmt_data(x)) } @else { (x) } }
                    td class="fraco d" { (f) }
                } } } }
            }
        }
    })
}

fn ver(a: &mut App, id: i64) -> R {
    let f = cadastro::carregar(&a.c, &CLIENTE, id)?.unwrap_or_default();
    let nome = f.get("nome").to_string();
    let u = format!("/clientes/{id}");
    type T5 = (i64, String, String, String, bool);
    let mut st = a.c.prepare_cached("SELECT id,ddd,numero,rotulo,atual FROM telefones WHERE cliente_id=?1 ORDER BY atual DESC,id")?;
    let tel: Vec<T5> = st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<Result<_, _>>()?;
    let mut st = a.c.prepare_cached(
        "SELECT id,rotulo,logradouro||CASE WHEN numero<>'' THEN ', '||numero ELSE '' END||CASE WHEN complemento<>'' THEN ' — '||complemento ELSE '' END,
         bairro||CASE WHEN bairro<>'' AND cidade<>'' THEN ', ' ELSE '' END||cidade||CASE WHEN uf<>'' THEN '/'||uf ELSE '' END||'|'||cep,atual
         FROM enderecos WHERE cliente_id=?1 ORDER BY atual DESC,id",
    )?;
    let end: Vec<T5> = st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<Result<_, _>>()?;
    let mut st = a.c.prepare_cached("SELECT id,banco,agencia,conta FROM contas WHERE cliente_id=?1")?;
    let contas: Vec<(i64, String, String, String)> =
        st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
    let mut st = a.c.prepare_cached(
        "SELECT v.id,c.id,c.nome,v.tipo FROM vinculos v JOIN clientes c ON c.id=v.parente_id WHERE v.cliente_id=?1
         UNION ALL SELECT v.id,c.id,c.nome,CASE WHEN v.tipo='' THEN '' ELSE 'vínculo de: '||v.tipo END FROM vinculos v JOIN clientes c ON c.id=v.cliente_id
         WHERE v.parente_id=?1 AND NOT EXISTS(SELECT 1 FROM vinculos w WHERE w.cliente_id=?1 AND w.parente_id=v.cliente_id)",
    )?;
    let vin: Vec<(i64, i64, String, String)> =
        st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
    let origem: Option<String> =
        a.c.query_row("SELECT f.nome FROM clientes c JOIN fontes f ON f.id=c.fonte WHERE c.id=?1", [id], |r| r.get(0)).optional()?;
    let rotulo = |o: &'static [(&str, &str)], v: &str| o.iter().find(|x| x.0 == v).map_or("", |x| x.1);
    let apolices = super::seguros::tabela(a, "s.cliente_id=?1", &[Valor::Integer(id)], "s.termino DESC,s.id DESC", 200, 0, false)?;
    let mut st = a.c.prepare_cached(
        "SELECT o.id,o.nome,(SELECT count(*) FROM seguros WHERE cliente_id=o.id) FROM clientes c JOIN clientes o ON o.id<>c.id
         AND ((c.doc<>'' AND o.doc=c.doc) OR (o.nome_busca=c.nome_busca AND (c.doc='' OR o.doc=''))) WHERE c.id=?1",
    )?;
    let repetidos: Vec<(i64, String, i64)> = st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
    let m = html! {
        @for (i, n, k) in &repetidos {
            div class="aviso ruim nao-imprime" {
                "Possível cadastro repetido: " a href=(format!("/clientes/{i}")) { (n) } " (" (k) " apólices). "
                a class="botao pequeno" href=(format!("{u}/unir/{i}")) { "Unir a este" }
            }
        }
        div class="topo" {
            h1 { (nome) }
            div class="botoes" {
                a class="botao principal" href=(format!("/seguros/novo?cliente={id}")) { "Nova apólice" }
                a class="botao" href=(format!("{u}/editar")) accesskey="e" { "Editar" }
                (botao_imprimir())
                a class="botao perigo" href=(format!("{u}/excluir")) { "Excluir" }
            }
        }
        div class="cartao" {
            dl {
                (dado(if f.get("pessoa") == "J" { "CNPJ" } else { "CPF" }, f.get("doc")))
                (dado(if f.get("pessoa") == "J" { "Fundação" } else { "Nascimento" }, f.get("nascimento")))
                (dado("Sexo", rotulo(&[("F", "Feminino"), ("M", "Masculino")], f.get("sexo"))))
                (dado("Estado civil", rotulo(CIVIL, f.get("estado_civil"))))
                (dado("Profissão / atividade", f.get("profissao")))
                (dado("E-mail", f.get("email")))
                (dado("Contato", f.get("contato")))
                (dado("RG", &[f.get("rg"), f.get("rg_orgao"), f.get("rg_data")].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" · ")))
                (dado("CNH", &[f.get("cnh"), f.get("cnh_categoria")].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" · ")))
                (dado("Vencimento da CNH", f.get("cnh_vencimento")))
                (dado("Origem", origem.as_deref().unwrap_or("")))
            }
            @if !f.get("obs").is_empty() { h2 { "Observações" } div class="texto" { (f.get("obs")) } }
        }
        div class="duas" {
            section class="cartao" {
                div class="topo" { h2 { "Telefones" } a class="botao pequeno nao-imprime" href=(format!("{u}/telefones/novo")) { "Adicionar" } }
                @for (i, d, n, r, at) in &tel { div {
                    a href=(format!("{u}/telefones/{i}")) { (fmt_telefone(d, n)) } " " span class="fraco" { (r) }
                    @if !at { " " span class="selo" { "antigo" } }
                } }
                @if tel.is_empty() { p class="fraco" { "Nenhum telefone." } }
                div class="topo" { h2 { "Contas bancárias" } a class="botao pequeno nao-imprime" href=(format!("{u}/contas/novo")) { "Adicionar" } }
                @for (i, b, ag, c) in &contas { div { a href=(format!("{u}/contas/{i}")) { (b) } " · ag. " (ag) " · conta " (c) } }
                div class="topo" { h2 { "Família e vínculos" } a class="botao pequeno nao-imprime" href=(format!("{u}/vinculos")) { "Adicionar" } }
                @for (i, c, n, t) in &vin { div {
                    a href=(format!("/clientes/{c}")) { (n) } " " span class="fraco" { (t.to_lowercase()) } " "
                    span class="nao-imprime" { (acao(&format!("{u}/vinculos/{i}/excluir"), "remover", "pequeno")) }
                } }
            }
            section class="cartao" {
                div class="topo" { h2 { "Endereços" } a class="botao pequeno nao-imprime" href=(format!("{u}/enderecos/novo")) { "Adicionar" } }
                @for (i, r, l, b, at) in &end { p {
                    a href=(format!("{u}/enderecos/{i}")) { (if r.is_empty() { "Endereço" } else { r }) }
                    @if !at { " " span class="selo" { "antigo" } }
                    br; (l) br;
                    @if let Some((b, c)) = b.rsplit_once('|') { (b) @if !c.is_empty() { " · CEP " (fmt_cep(c)) } }
                } }
                @if end.is_empty() { p class="fraco" { "Nenhum endereço." } }
            }
        }
        h2 { "Apólices" }
        (apolices)
        (divergencias(a, "cliente", id)?)
    };
    tela(nome, "/clientes", m)
}
