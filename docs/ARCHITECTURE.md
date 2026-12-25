# Arquitetura

Alvo: **Intel Atom de 2 núcleos, 4 GB de RAM, Linux Mint**. Tudo é decidido para
gastar pouca memória e pouca CPU.

```
 janela/ (FLTK)            nucleo/
┌──────────────┐ Pedido  ┌─────────────────────────────────────────┐
│ ui.rs        │ ──────► │ app.rs → telas/*.rs → SQL (rusqlite)     │
│ pagina.rs    │ ◄────── │ devolve uma Tela feita de blocos         │
└──────────────┘ Tela    │ (vista.rs): título, tabela, formulário…  │
                         │ pdf.rs desenha os mesmos blocos no papel │
                         └─────────────────────────────────────────┘
```

O núcleo **descreve** a tela; quem desenha é a janela. Os testes leem a mesma
descrição, por isso cobrem todas as telas sem abrir janela nenhuma.

## Decisões

| Decisão | Motivo |
|---|---|
| FLTK, sem WebView e sem GPU | Cerca de 15 MB de memória, contra cerca de 200 MB da versão com WebView |
| Uma linha de execução dona do banco | A janela não congela durante consultas |
| `legado.db` separado de `sicsopen.db` | O banco do dia a dia fica com poucos MB |
| Formulários descritos por listas de campos | Validação, exibição e gravação num só lugar (`telas/cadastro.rs`) |
| Paginação e filtros no SQL | A tela recebe poucas linhas por vez |

## Como acrescentar

**Um relatório:** um item na lista `RELATORIOS` de `telas/relatorios.rs` (nome,
colunas e SQL). Tela, soma, planilha e PDF saem prontos.

**Uma tela:** uma função em `nucleo/src/telas/` que devolve blocos de `vista.rs`,
uma linha no `match` de `app.rs` e, se for do menu, um item em `telas::MENU`.

**Outra interface (ex.: GPUI):** um crate novo que envia `Pedido` a `App::atender`
e desenha a `Tela` recebida. `janela/src/pagina.rs` serve de exemplo: trate cada
variante de `Bloco` e transforme cliques em `Destino`. O núcleo não muda.

## Segurança

- Senhas com Argon2id; sessão expira após uma hora parada.
- Pasta de dados `0700`, bancos `0600`. Os arquivos **não** são criptografados.
- Abrir uma tela nunca altera dados; só ações explícitas (`Pedido::enviar`).
- Nenhuma ação que altera dados recebe o foco inicial: um Enter a mais é inofensivo.
