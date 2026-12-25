use crate::app::{ir, tela, App, Saida, R};
use crate::pedido::Pedido;
use crate::vista::{botao, botao_linha, entrada, formulario, nota, paragrafo, secao, t, titulo, Bloco, Entrada, Estilo};
use crate::{auth, banco, importar, texto, Res};
use std::path::PathBuf;

pub fn rota(a: &mut App, p: &Pedido, r: &[&str], usuario: &str) -> R {
    match r {
        [] => inicio(a, usuario),
        ["senha"] if p.post => {
            match auth::trocar(&a.c, usuario, p.f.get("atual"), p.f.get("nova"), p.f.get("repetida")) {
                Ok(()) => a.avisar(true, "Senha trocada."),
                Err(e) => a.avisar(false, e.0),
            }
            ir("", "/config")
        }
        ["usuarios"] if p.post => {
            match auth::criar(&a.c, p.f.get("nome"), p.f.get("senha"), p.f.get("repetida")) {
                Ok(()) => a.avisar(true, "Usuário criado."),
                Err(e) => a.avisar(false, e.0),
            }
            ir("", "/config")
        }
        ["usuarios", id, "excluir"] if p.post => {
            // Nunca o próprio: sempre sobra alguém que consegue entrar.
            let n = a.c.execute("DELETE FROM usuarios WHERE id=?1 AND nome<>?2", [id, &usuario])?;
            ir(if n > 0 { "Usuário excluído." } else { "" }, "/config")
        }
        ["copia"] if p.post => {
            let destino = PathBuf::from(p.f.get("destino"));
            if !destinos(a).contains(&destino) {
                a.avisar(false, "Destino indisponível. O pendrive ainda está conectado?");
                return ir("", "/config");
            }
            std::fs::create_dir_all(&destino)?;
            let hora: String = a.c.query_row("SELECT strftime('%Y-%m-%d_%H%M%S','now','localtime')", [], |r| r.get(0))?;
            let arq = destino.join(format!("SicsOpen_{hora}.db"));
            banco::copiar(&a.c, &arq)?;
            ir(format!("Cópia salva em {}", arq.display()), "/config")
        }
        ["restaurar"] if p.post => restaurar(a, p),
        ["importar"] => trazer(a, p),
        _ => Ok(Saida::NaoAchei),
    }
}

/// Pasta de documentos e pendrives montados.
fn destinos(a: &App) -> Vec<PathBuf> {
    let mut v = vec![a.docs.clone()];
    if let Some(u) = std::env::var_os("USER") {
        if let Ok(d) = std::fs::read_dir(PathBuf::from("/media").join(u)) {
            v.extend(
                d.flatten().map(|e| e.path()).filter(|p| std::fs::metadata(p).is_ok_and(|m| m.is_dir() && !m.permissions().readonly())),
            );
        }
    }
    v
}

fn copias(a: &App) -> Vec<PathBuf> {
    let mut pastas = destinos(a);
    pastas.push(a.dir.join("copias"));
    pastas.push(a.dir.clone());
    let mut v: Vec<PathBuf> = pastas
        .iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flat_map(|d| d.flatten().map(|e| e.path()))
        .filter(|p| {
            let n = p.file_name().unwrap_or_default().to_string_lossy().to_string();
            n.ends_with(".db") && ["SicsOpen_", "auto-", "antes-"].iter().any(|x| n.starts_with(x))
        })
        .collect();
    v.sort_by_key(|p| std::cmp::Reverse(std::fs::metadata(p).and_then(|m| m.modified()).ok()));
    v.truncate(30);
    v
}

fn inicio(a: &App, usuario: &str) -> R {
    let mut st = a.c.prepare_cached("SELECT id,nome FROM usuarios ORDER BY nome")?;
    let us: Vec<(i64, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let c = copias(a);
    let copias_legiveis = |v: &[PathBuf]| v.iter().map(|d| (d.display().to_string(), rotulo_copia(d))).collect::<Vec<_>>();
    let pastas = |v: &[PathBuf]| v.iter().map(|d| (d.display().to_string(), d.display().to_string())).collect::<Vec<_>>();
    let senha = |id: &str, r: &str| entrada(id, r, "").tipo(Entrada::Senha).largura(6);

    let mut copia = vec![
        secao("Cópia de segurança"),
        paragrafo(vec![t(
            "O SicsOpen guarda uma cópia por dia de uso, das últimas sete. Faça também uma cópia num pendrive: ela contém dados dos clientes, guarde com cuidado.",
        )]),
    ];
    let destinos = destinos(a);
    let destino = destinos.first().map(|d| d.display().to_string()).unwrap_or_default();
    copia.push(
        formulario(
            "/config/copia",
            vec![entrada("destino", "Salvar em", destino).opcoes(pastas(&destinos)).largura(6)],
            "Fazer cópia agora",
        )
        .into(),
    );
    if let Some(primeira) = c.first() {
        copia.push(secao("Voltar a uma cópia"));
        copia.push(nota("Os dados atuais serão trocados pelos da cópia (e guardados antes)."));
        let campos = vec![
            entrada("arquivo", "Cópia", primeira.display().to_string()).opcoes(copias_legiveis(&c)).largura(6),
            entrada("certeza", "Confirmo a troca", "").tipo(Entrada::Marca).largura(6),
        ];
        let mut form = formulario("/config/restaurar", campos, "Restaurar");
        form.estilo = Estilo::Perigo;
        copia.push(form.into());
    }
    copia.push(secao("Dados do SICS antigo"));
    copia.push(Bloco::Botoes(vec![botao("Trazer dados do SICS", "/config/importar")]));

    let trocar = vec![senha("atual", "Senha atual"), senha("nova", "Nova senha"), senha("repetida", "Repita a nova senha")];
    let mut contas = vec![
        secao(format!("Trocar minha senha ({usuario})")),
        formulario("/config/senha", trocar, "Trocar senha").into(),
        secao("Usuários"),
    ];
    contas.extend(us.iter().map(|(i, n)| {
        let fim = if n != usuario { botao_linha("excluir", format!("/config/usuarios/{i}/excluir")) } else { t("(você)").fraco() };
        paragrafo(vec![t(n), fim])
    }));
    let novo = vec![entrada("nome", "Nome", "").largura(6), senha("senha", "Senha"), senha("repetida", "Repita a senha")];
    contas.push(Bloco::Recolhivel {
        titulo: "Adicionar usuário".into(),
        aberto: false,
        blocos: vec![formulario("/config/usuarios", novo, "Adicionar").into()],
    });
    let m = vec![
        titulo("Configurações"),
        Bloco::Colunas(vec![vec![Bloco::Quadro(copia)], vec![Bloco::Quadro(contas)]]),
        nota(format!("SicsOpen {} · programa livre (MIT) · dados em {}", env!("CARGO_PKG_VERSION"), a.dir.display())),
    ];
    tela("Configurações", "/config", m)
}

/// `25/12/2026 14:30 — manual (pasta)`: o caminho inteiro não cabe na lista.
fn rotulo_copia(p: &std::path::Path) -> String {
    let nome = p.file_stem().unwrap_or_default().to_string_lossy();
    let pasta = p.parent().and_then(|d| d.file_name()).unwrap_or_default().to_string_lossy();
    let (tipo, resto) = [("auto-", "automática"), ("SicsOpen_", "manual"), ("antes-de-restaurar-", "antes de restaurar")]
        .iter()
        .find_map(|(prefixo, tipo)| nome.strip_prefix(prefixo).map(|r| (*tipo, r)))
        .unwrap_or(("cópia", &nome));
    let d: String = texto::digitos(resto);
    let quando = match (d.get(..4), d.get(4..6), d.get(6..8)) {
        (Some(a), Some(m), Some(dia)) => {
            let hora = d.get(8..12).map_or(String::new(), |h| format!(" {}:{}", &h[..2], &h[2..]));
            format!("{dia}/{m}/{a}{hora}")
        }
        _ => nome.to_string(),
    };
    format!("{quando} — {tipo} ({pasta})")
}

fn restaurar(a: &mut App, p: &Pedido) -> R {
    let arq = PathBuf::from(p.f.get("arquivo"));
    if p.f.get("certeza") != "1" {
        a.avisar(false, "Marque a confirmação para restaurar.");
        return ir("", "/config");
    }
    if !copias(a).contains(&arq) {
        a.avisar(false, "Cópia não encontrada.");
        return ir("", "/config");
    }
    if let Err(e) = banco::conferir(&arq) {
        a.avisar(false, e.0);
        return ir("", "/config");
    }
    let hora: String = a.c.query_row("SELECT strftime('%Y%m%d-%H%M%S','now','localtime')", [], |r| r.get(0))?;
    banco::copiar(&a.c, &a.dir.join(format!("antes-de-restaurar-{hora}.db")))?;
    trocar_banco(a, |alvo| {
        let tmp = alvo.with_extension("tmp");
        std::fs::copy(&arq, &tmp)?;
        for s in ["-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{s}", alvo.display()));
        }
        std::fs::rename(&tmp, alvo)?;
        Ok(())
    })?;
    if !auth::existe_usuario(&a.c)? {
        a.usuario = None;
    }
    ir("Cópia restaurada.", "/")
}

/// Fecha o banco, executa a troca e reabre — mesmo se a troca falhar.
fn trocar_banco<T>(a: &mut App, f: impl FnOnce(&std::path::Path) -> Res<T>) -> Res<T> {
    let alvo = a.dir.join("sicsopen.db");
    a.c = banco::em_memoria()?;
    let r = f(&alvo);
    a.c = banco::abrir(&alvo)?;
    r
}

fn trazer(a: &mut App, p: &Pedido) -> R {
    let tem: bool = a.c.query_row("SELECT EXISTS(SELECT 1 FROM clientes)", [], |r| r.get(0))?;
    if p.post {
        let pasta = p.f.get("pasta").to_string();
        if pasta.is_empty() {
            a.avisar(false, "Informe a pasta.");
        } else if tem && p.f.get("certeza") != "1" {
            a.avisar(false, "Marque a confirmação: os dados atuais serão substituídos.");
        } else {
            let dir = a.dir.clone();
            let mut andamento = std::mem::replace(&mut a.progresso, Box::new(|_: &str| {}));
            let feito = trocar_banco(a, |_| importar::importar(&[PathBuf::from(&pasta)], &dir, true, &mut |m: &str| andamento(m)));
            a.progresso = andamento;
            match feito {
                Ok(r) => return ir(format!("Pronto: {} clientes e {} apólices de {} bancos.", r.clientes, r.seguros, r.fontes.len()), "/"),
                Err(e) => a.avisar(false, e.0),
            }
        }
    }
    let mut campos = vec![entrada("pasta", "Pasta", p.f.get("pasta"))
        .tipo(Entrada::Pasta)
        .dica("/home/usuario/Documentos/SicsWin")
        .largura(6)
        .foco(true)];
    if tem {
        campos.push(entrada("certeza", "Confirmo: guardar uma cópia e SUBSTITUIR os dados atuais", "").tipo(Entrada::Marca).largura(6));
    }
    let mut form = formulario("/config/importar", campos, "Trazer dados");
    form.botoes = vec![botao("Cancelar", "/config")];
    let m = vec![Bloco::Quadro(vec![
        titulo("Trazer dados do SICS antigo"),
        paragrafo(vec![t(
            "O SicsOpen procura nessa pasta (e dentro dela) todos os bancos do SICS (sicsw03.mdb), da Azul Seguros e a base de CEP. As versões são unidas: nada que foi apagado com o tempo se perde.",
        )]),
        form.into(),
        nota("Pode levar um minuto. Aguarde a próxima tela."),
    ])];
    tela("Trazer dados do SICS", "/config", m)
}
