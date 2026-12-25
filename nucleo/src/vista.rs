//! O conteúdo de uma tela, sem dizer como desenhá-lo. A janela nativa e o PDF de
//! impressão leem a mesma estrutura; os testes também.

#[derive(Clone, Debug, PartialEq)]
pub enum Destino {
    /// Ir para outra tela.
    Abrir(String),
    /// Executar uma ação que altera dados.
    Enviar(String),
    /// Imprimir a tela atual.
    Imprimir,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Cor {
    #[default]
    Neutra,
    Ok,
    Ruim,
    Alerta,
}

/// Pedaço de texto com um só estilo; pode ser um link, um selo ou um botão.
#[derive(Clone, Debug, Default)]
pub struct Trecho {
    pub texto: String,
    pub destino: Option<Destino>,
    pub forte: bool,
    pub fraco: bool,
    pub selo: Option<Cor>,
    pub botao: bool,
}

pub fn t(s: impl Into<String>) -> Trecho {
    Trecho { texto: s.into(), ..Trecho::default() }
}

pub fn link(s: impl Into<String>, url: impl Into<String>) -> Trecho {
    Trecho { destino: Some(Destino::Abrir(url.into())), ..t(s) }
}

pub fn selo(s: impl Into<String>, cor: Cor) -> Trecho {
    Trecho { selo: Some(cor), ..t(s) }
}

/// Botão pequeno no meio do texto, que executa uma ação.
pub fn botao_linha(s: impl Into<String>, url: impl Into<String>) -> Trecho {
    Trecho { destino: Some(Destino::Enviar(url.into())), botao: true, ..t(s) }
}

impl Trecho {
    pub fn forte(mut self) -> Self {
        self.forte = true;
        self
    }
    pub fn fraco(mut self) -> Self {
        self.fraco = true;
        self
    }
}

/// Célula de tabela: uma ou mais linhas de trechos.
#[derive(Clone, Debug, Default)]
pub struct Celula {
    pub linhas: Vec<Vec<Trecho>>,
    /// Barra proporcional (0 a 1) para comparar valores.
    pub barra: Option<f64>,
}

impl Celula {
    /// Cada lista vira uma linha; trechos vazios e linhas vazias somem.
    pub fn de(linhas: Vec<Vec<Trecho>>) -> Self {
        let linhas = linhas
            .into_iter()
            .map(|l| l.into_iter().filter(|x| !x.texto.is_empty()).collect::<Vec<_>>())
            .filter(|l| !l.is_empty())
            .collect();
        Celula { linhas, barra: None }
    }
    pub fn barra(f: f64) -> Self {
        Celula { linhas: Vec::new(), barra: Some(f.clamp(0.0, 1.0)) }
    }
}

impl From<Trecho> for Celula {
    fn from(x: Trecho) -> Self {
        Celula::de(vec![vec![x]])
    }
}

impl From<String> for Celula {
    fn from(s: String) -> Self {
        t(s).into()
    }
}

impl From<&str> for Celula {
    fn from(s: &str) -> Self {
        t(s).into()
    }
}

impl From<&String> for Celula {
    fn from(s: &String) -> Self {
        t(s.as_str()).into()
    }
}

#[derive(Clone, Debug, Default)]
pub struct Coluna {
    pub titulo: String,
    pub direita: bool,
    /// Pode quebrar em várias linhas quando falta largura.
    pub quebra: bool,
}

pub fn col(titulo: impl Into<String>) -> Coluna {
    Coluna { titulo: titulo.into(), direita: false, quebra: true }
}

/// Datas, códigos e outros que não devem quebrar.
pub fn col_fixa(titulo: impl Into<String>) -> Coluna {
    Coluna { quebra: false, ..col(titulo) }
}

pub fn col_num(titulo: impl Into<String>) -> Coluna {
    Coluna { direita: true, ..col_fixa(titulo) }
}

#[derive(Clone, Debug, Default)]
pub struct Tabela {
    /// Sem nenhum título, a tabela não tem cabeçalho.
    pub colunas: Vec<Coluna>,
    pub linhas: Vec<Vec<Celula>>,
    pub rodape: Vec<String>,
}

impl Tabela {
    pub fn new(colunas: Vec<Coluna>, linhas: Vec<Vec<Celula>>) -> Self {
        Tabela { colunas, linhas, rodape: Vec::new() }
    }
    pub fn tem_cabecalho(&self) -> bool {
        self.colunas.iter().any(|c| !c.titulo.is_empty())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Estilo {
    #[default]
    Normal,
    Principal,
    Perigo,
}

#[derive(Clone, Debug)]
pub struct Botao {
    pub rotulo: String,
    pub destino: Destino,
    pub estilo: Estilo,
    /// Atalho Alt+tecla.
    pub tecla: Option<char>,
}

pub fn botao(rotulo: impl Into<String>, url: impl Into<String>) -> Botao {
    Botao { rotulo: rotulo.into(), destino: Destino::Abrir(url.into()), estilo: Estilo::Normal, tecla: None }
}

/// Botão que executa uma ação sem campos.
pub fn acao(rotulo: impl Into<String>, url: impl Into<String>) -> Botao {
    Botao { destino: Destino::Enviar(url.into()), ..botao(rotulo, "") }
}

impl Botao {
    pub fn principal(mut self) -> Self {
        self.estilo = Estilo::Principal;
        self
    }
    pub fn perigo(mut self) -> Self {
        self.estilo = Estilo::Perigo;
        self
    }
    pub fn tecla(mut self, c: char) -> Self {
        self.tecla = Some(c);
        self
    }
}

#[derive(Clone, Debug)]
pub struct Cartao {
    pub titulo: String,
    /// Número em destaque (painel).
    pub numero: String,
    pub descricao: String,
    pub url: String,
}

pub fn cartao(titulo: impl Into<String>, url: impl Into<String>) -> Cartao {
    Cartao { titulo: titulo.into(), url: url.into(), numero: String::new(), descricao: String::new() }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Entrada {
    Texto,
    Senha,
    Area,
    /// (valor, rótulo)
    Opcoes(Vec<(String, String)>),
    /// Caixa de marcar; vale "1" quando marcada.
    Marca,
    /// Texto com botão para escolher uma pasta.
    Pasta,
}

#[derive(Clone, Debug)]
pub struct Campo {
    pub nome: String,
    pub rotulo: String,
    pub valor: String,
    pub tipo: Entrada,
    pub dica: String,
    pub erro: Option<String>,
    /// Largura numa grade de 6 colunas; em filtros, 3 ou mais estica.
    pub largura: u8,
    pub foco: bool,
}

pub fn entrada(nome: impl Into<String>, rotulo: impl Into<String>, valor: impl Into<String>) -> Campo {
    Campo {
        nome: nome.into(),
        rotulo: rotulo.into(),
        valor: valor.into(),
        tipo: Entrada::Texto,
        dica: String::new(),
        erro: None,
        largura: 2,
        foco: false,
    }
}

impl Campo {
    pub fn tipo(mut self, t: Entrada) -> Self {
        self.tipo = t;
        self
    }
    pub fn opcoes<A: Into<String>, B: Into<String>>(mut self, o: impl IntoIterator<Item = (A, B)>) -> Self {
        self.tipo = Entrada::Opcoes(o.into_iter().map(|(a, b)| (a.into(), b.into())).collect());
        self
    }
    pub fn dica(mut self, d: impl Into<String>) -> Self {
        self.dica = d.into();
        self
    }
    pub fn largura(mut self, n: u8) -> Self {
        self.largura = n;
        self
    }
    pub fn foco(mut self, f: bool) -> Self {
        self.foco = f;
        self
    }
}

#[derive(Clone, Debug, Default)]
pub struct Formulario {
    /// Vazia = o próprio endereço da tela.
    pub acao: String,
    /// `false`: filtro, os campos vão no endereço.
    pub post: bool,
    pub campos: Vec<Campo>,
    pub enviar: String,
    pub estilo: Estilo,
    pub botoes: Vec<Botao>,
}

/// Barra de filtros ou busca.
pub fn filtros(campos: Vec<Campo>, enviar: &str) -> Formulario {
    Formulario { campos, enviar: enviar.into(), estilo: Estilo::Principal, ..Formulario::default() }
}

pub fn formulario(acao: impl Into<String>, campos: Vec<Campo>, enviar: &str) -> Formulario {
    Formulario { acao: acao.into(), post: true, campos, enviar: enviar.into(), estilo: Estilo::Principal, botoes: Vec::new() }
}

#[derive(Clone, Debug)]
pub enum Bloco {
    /// Título da tela, com um selo e botões opcionais.
    Titulo {
        texto: String,
        selo: Option<Trecho>,
        botoes: Vec<Botao>,
    },
    Secao {
        texto: String,
        botoes: Vec<Botao>,
    },
    Paragrafo(Vec<Trecho>),
    Aviso {
        cor: Cor,
        trechos: Vec<Trecho>,
    },
    Botoes(Vec<Botao>),
    Formulario(Formulario),
    Tabela(Tabela),
    /// Pares rótulo/valor.
    Dados(Vec<(String, String)>),
    Cartoes(Vec<Cartao>),
    Quadro(Vec<Bloco>),
    Colunas(Vec<Vec<Bloco>>),
    Recolhivel {
        titulo: String,
        aberto: bool,
        blocos: Vec<Bloco>,
    },
    Etiquetas(Vec<Vec<String>>),
    Paginas {
        anterior: Option<String>,
        proxima: Option<String>,
        texto: String,
    },
    /// Não vai para a impressão.
    SoNaTela(Vec<Bloco>),
}

pub fn titulo(s: impl Into<String>) -> Bloco {
    Bloco::Titulo { texto: s.into(), selo: None, botoes: Vec::new() }
}

pub fn titulo_com(s: impl Into<String>, botoes: Vec<Botao>) -> Bloco {
    Bloco::Titulo { texto: s.into(), selo: None, botoes }
}

pub fn secao(s: impl Into<String>) -> Bloco {
    Bloco::Secao { texto: s.into(), botoes: Vec::new() }
}

pub fn secao_com(s: impl Into<String>, botoes: Vec<Botao>) -> Bloco {
    Bloco::Secao { texto: s.into(), botoes }
}

pub fn paragrafo(trechos: Vec<Trecho>) -> Bloco {
    Bloco::Paragrafo(trechos)
}

pub fn nota(s: impl Into<String>) -> Bloco {
    Bloco::Paragrafo(vec![t(s).fraco()])
}

/// Tabela, ou uma frase quando não há linhas.
pub fn tabela_ou(tab: Tabela, vazio: &str) -> Bloco {
    if tab.linhas.is_empty() {
        Bloco::Quadro(vec![nota(vazio)])
    } else {
        Bloco::Tabela(tab)
    }
}

impl From<Tabela> for Bloco {
    fn from(x: Tabela) -> Self {
        Bloco::Tabela(x)
    }
}

impl From<Formulario> for Bloco {
    fn from(x: Formulario) -> Self {
        Bloco::Formulario(x)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Tela {
    pub titulo: String,
    /// Endereço do item de menu a destacar.
    pub menu: &'static str,
    pub usuario: Option<String>,
    pub aviso: Option<(bool, String)>,
    pub blocos: Vec<Bloco>,
    /// Coluna estreita no meio (entrada e primeiro acesso).
    pub estreita: bool,
}

fn visitar<'a>(blocos: &'a [Bloco], f: &mut dyn FnMut(&'a Bloco)) {
    for b in blocos {
        f(b);
        match b {
            Bloco::Quadro(x) | Bloco::SoNaTela(x) | Bloco::Recolhivel { blocos: x, .. } => visitar(x, f),
            Bloco::Colunas(c) => c.iter().for_each(|x| visitar(x, f)),
            _ => {}
        }
    }
}

fn visitar_mut(blocos: &mut [Bloco], f: &mut dyn FnMut(&mut Bloco)) {
    for b in blocos {
        f(b);
        match b {
            Bloco::Quadro(x) | Bloco::SoNaTela(x) | Bloco::Recolhivel { blocos: x, .. } => visitar_mut(x, f),
            Bloco::Colunas(c) => c.iter_mut().for_each(|x| visitar_mut(x, f)),
            _ => {}
        }
    }
}

impl Tela {
    /// Altera blocos, na mesma ordem em que [`Tela::todos`] os lista.
    pub fn mudar(&mut self, f: &mut dyn FnMut(&mut Bloco)) {
        visitar_mut(&mut self.blocos, f);
    }

    /// Todos os blocos, inclusive os de dentro de outros.
    pub fn todos(&self) -> Vec<&Bloco> {
        let mut v = Vec::new();
        visitar(&self.blocos, &mut |b| v.push(b));
        v
    }

    /// Formulários sem ação enviam para o próprio endereço: `completo` nos que
    /// gravam, só o `caminho` nos filtros.
    pub fn completar_acoes(&mut self, completo: &str, caminho: &str) {
        visitar_mut(&mut self.blocos, &mut |b| {
            if let Bloco::Formulario(f) = b {
                if f.acao.is_empty() {
                    f.acao = if f.post { completo } else { caminho }.to_string();
                }
            }
        });
    }

    /// Para onde a tela permite ir.
    pub fn destinos(&self) -> Vec<Destino> {
        let mut v = Vec::new();
        let trechos = |l: &[Trecho], v: &mut Vec<Destino>| v.extend(l.iter().filter_map(|x| x.destino.clone()));
        let botoes = |l: &[Botao], v: &mut Vec<Destino>| v.extend(l.iter().map(|x| x.destino.clone()));
        for b in self.todos() {
            match b {
                Bloco::Titulo { botoes: l, .. } | Bloco::Secao { botoes: l, .. } | Bloco::Botoes(l) => botoes(l, &mut v),
                Bloco::Paragrafo(l) | Bloco::Aviso { trechos: l, .. } => trechos(l, &mut v),
                Bloco::Formulario(f) => botoes(&f.botoes, &mut v),
                Bloco::Tabela(tb) => tb.linhas.iter().flatten().flat_map(|c| &c.linhas).for_each(|l| trechos(l, &mut v)),
                Bloco::Cartoes(c) => v.extend(c.iter().map(|x| Destino::Abrir(x.url.clone()))),
                Bloco::Paginas { anterior, proxima, .. } => {
                    v.extend([anterior, proxima].into_iter().flatten().cloned().map(Destino::Abrir))
                }
                _ => {}
            }
        }
        v
    }

    /// Tudo que se lê na tela, uma coisa por linha.
    pub fn texto(&self) -> String {
        let mut o: Vec<String> = Vec::new();
        let junta = |l: &[Trecho]| l.iter().map(|x| x.texto.as_str()).collect::<Vec<_>>().join(" ");
        o.push(self.titulo.clone());
        if let Some((_, m)) = &self.aviso {
            o.push(m.clone());
        }
        for b in self.todos() {
            match b {
                Bloco::Titulo { texto, selo, botoes } => {
                    o.push(texto.clone());
                    o.extend(selo.iter().map(|x| x.texto.clone()));
                    o.extend(botoes.iter().map(|x| x.rotulo.clone()));
                }
                Bloco::Secao { texto, botoes } => {
                    o.push(texto.clone());
                    o.extend(botoes.iter().map(|x| x.rotulo.clone()));
                }
                Bloco::Botoes(l) => o.extend(l.iter().map(|x| x.rotulo.clone())),
                Bloco::Paragrafo(l) | Bloco::Aviso { trechos: l, .. } => o.push(junta(l)),
                Bloco::Formulario(f) => {
                    for c in &f.campos {
                        o.push(c.rotulo.clone());
                        match &c.tipo {
                            Entrada::Senha => {}
                            Entrada::Opcoes(op) => o.extend(op.iter().filter(|x| x.0 == c.valor).map(|x| x.1.clone())),
                            _ => o.push(c.valor.clone()),
                        }
                        o.extend(c.erro.clone());
                    }
                    o.push(f.enviar.clone());
                    o.extend(f.botoes.iter().map(|x| x.rotulo.clone()));
                }
                Bloco::Tabela(tb) => {
                    o.push(tb.colunas.iter().map(|c| c.titulo.as_str()).collect::<Vec<_>>().join(" | "));
                    for l in &tb.linhas {
                        o.push(
                            l.iter()
                                .map(|c| c.linhas.iter().map(|x| junta(x)).collect::<Vec<_>>().join(" "))
                                .collect::<Vec<_>>()
                                .join(" | "),
                        );
                    }
                    o.push(tb.rodape.join(" | "));
                }
                Bloco::Dados(d) => o.extend(d.iter().map(|(a, b)| format!("{a}: {b}"))),
                Bloco::Cartoes(c) => o.extend(c.iter().map(|x| format!("{} {} {}", x.titulo, x.numero, x.descricao))),
                Bloco::Recolhivel { titulo, .. } => o.push(titulo.clone()),
                Bloco::Etiquetas(e) => o.extend(e.iter().map(|x| x.join(" / "))),
                Bloco::Paginas { texto, .. } => o.push(texto.clone()),
                Bloco::Quadro(_) | Bloco::Colunas(_) | Bloco::SoNaTela(_) => {}
            }
        }
        o.retain(|x| !x.is_empty());
        o.join("\n")
    }
}

/// Parte de um trecho já posicionada numa linha.
#[derive(Debug, PartialEq)]
pub struct Pedaco {
    pub trecho: usize,
    pub texto: String,
    pub x: f64,
    pub largura: f64,
}

/// Quebra trechos em linhas de no máximo `max`. Os trechos ficam separados por
/// um espaço; `\n` força linha nova. `medir` dá a largura no estilo do trecho.
pub fn quebrar(trechos: &[Trecho], max: f64, medir: &dyn Fn(&str, &Trecho) -> f64) -> Vec<Vec<Pedaco>> {
    let mut linhas: Vec<Vec<Pedaco>> = vec![Vec::new()];
    let mut x = 0.0;
    for (i, tr) in trechos.iter().enumerate() {
        for (n, par) in tr.texto.split('\n').enumerate() {
            if n > 0 {
                linhas.push(Vec::new());
                x = 0.0;
            }
            for palavra in par.split_whitespace() {
                let mut resto = palavra;
                while !resto.is_empty() {
                    let linha = linhas.last_mut().expect("sempre há uma linha");
                    let espaco = if linha.is_empty() { 0.0 } else { medir(" ", tr) };
                    let w = medir(resto, tr);
                    if x + espaco + w <= max {
                        match linha.last_mut().filter(|p| p.trecho == i) {
                            Some(p) => {
                                p.texto.push(' ');
                                p.texto.push_str(resto);
                                p.largura = medir(&p.texto, tr);
                                x = p.x + p.largura;
                            }
                            None => {
                                linha.push(Pedaco { trecho: i, texto: resto.into(), x: x + espaco, largura: w });
                                x += espaco + w;
                            }
                        }
                        break;
                    }
                    if !linha.is_empty() {
                        linhas.push(Vec::new());
                        x = 0.0;
                        continue;
                    }
                    // Palavra maior que a linha: corta onde couber.
                    let mut fim = resto.chars().next().map_or(0, char::len_utf8);
                    for (k, c) in resto.char_indices() {
                        if medir(&resto[..k + c.len_utf8()], tr) > max {
                            break;
                        }
                        fim = k + c.len_utf8();
                    }
                    let parte = &resto[..fim];
                    linha.push(Pedaco { trecho: i, texto: parte.into(), x: 0.0, largura: medir(parte, tr) });
                    resto = &resto[fim..];
                    if !resto.is_empty() {
                        linhas.push(Vec::new());
                        x = 0.0;
                    } else {
                        x = linha_fim(&linhas);
                    }
                }
            }
        }
    }
    linhas
}

fn linha_fim(l: &[Vec<Pedaco>]) -> f64 {
    l.last().and_then(|x| x.last()).map_or(0.0, |p| p.x + p.largura)
}

/// Divide a largura entre colunas. Com folga, ela vai para as `flexiveis`; sem
/// folga, cada coluna encolhe em direção ao mínimo (e a soma pode passar).
pub fn distribuir(natural: &[f64], minimo: &[f64], flexivel: &[bool], disponivel: f64) -> Vec<f64> {
    let total: f64 = natural.iter().sum();
    if total <= disponivel {
        let algum = flexivel.iter().any(|f| *f);
        let base: f64 = natural.iter().zip(flexivel).filter(|(_, f)| **f || !algum).map(|(n, _)| n).sum();
        let folga = disponivel - total;
        return natural.iter().zip(flexivel).map(|(n, f)| if (*f || !algum) && base > 0.0 { n + folga * n / base } else { *n }).collect();
    }
    let elastico: f64 = natural.iter().zip(minimo).map(|(n, m)| (n - m).max(0.0)).sum();
    let falta = total - disponivel;
    if elastico <= falta {
        return natural.iter().zip(minimo).map(|(n, m)| n.min(*m)).collect();
    }
    natural.iter().zip(minimo).map(|(n, m)| n - (n - m).max(0.0) * falta / elastico).collect()
}

#[cfg(test)]
mod testes {
    use super::*;

    fn um(s: &str, _: &Trecho) -> f64 {
        s.chars().count() as f64
    }

    fn linhas(l: &[Vec<Pedaco>]) -> Vec<String> {
        l.iter().map(|x| x.iter().map(|p| p.texto.as_str()).collect::<Vec<_>>().join("|")).collect()
    }

    #[test]
    fn quebra_de_linha() {
        let tr = [t("um dois três"), link("quatro", "/x")];
        assert_eq!(linhas(&quebrar(&tr, 100.0, &um)), ["um dois três|quatro"]);
        assert_eq!(linhas(&quebrar(&tr, 8.0, &um)), ["um dois", "três", "quatro"]);
        assert_eq!(linhas(&quebrar(&[t("a\n\nb")], 8.0, &um)), ["a", "", "b"]);
        assert_eq!(linhas(&quebrar(&[t("abcdefgh ij")], 3.0, &um)), ["abc", "def", "gh", "ij"]);
        // Uma letra mais larga que a linha não pode travar o laço.
        assert_eq!(linhas(&quebrar(&[t("çã")], 0.5, &um)), ["ç", "ã"]);
        let p = &quebrar(&tr, 100.0, &um)[0];
        assert_eq!((p[0].x, p[1].x), (0.0, 13.0));
    }

    #[test]
    fn largura_das_colunas() {
        let f = [true, false];
        assert_eq!(distribuir(&[10.0, 10.0], &[5.0, 10.0], &f, 30.0), [20.0, 10.0]);
        assert_eq!(distribuir(&[20.0, 10.0], &[5.0, 10.0], &f, 25.0), [15.0, 10.0]);
        assert_eq!(distribuir(&[20.0, 10.0], &[5.0, 10.0], &f, 8.0), [5.0, 10.0]);
        assert_eq!(distribuir(&[10.0, 30.0], &[10.0, 30.0], &[false, false], 80.0), [20.0, 60.0]);
        assert!(distribuir(&[], &[], &[], 10.0).is_empty());
    }
}
