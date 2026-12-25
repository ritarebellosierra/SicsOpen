# Arquitetura

Alvo: **Intel Atom de 2 núcleos, 4 GB de RAM, Linux Mint**. Tudo é decidido para
gastar pouca memória e pouca CPU.

```
┌────────────────────┐  sics://localhost/clientes?q=…  ┌──────────────────────────┐
│ Janela (src-tauri) │ ──────────────────────────────► │ Núcleo (nucleo)          │
│ WebView do sistema │                                 │ rota → SQL → HTML (maud) │
│ JavaScript OFF     │ ◄────────── HTML pronto ─────── │ SQLite (rusqlite)        │
└────────────────────┘                                 └──────────────────────────┘
```

## Decisões

| Decisão | Motivo |
|---|---|
| HTML gerado no Rust, sem JavaScript | Só uma linguagem; não há motor JS nem estado duplicado na tela |
| Protocolo próprio, sem porta de rede | Nenhum outro programa ou máquina alcança os dados |
| Uma linha de execução dona do banco | Sem travas; a janela não congela durante consultas |
| `legado.db` separado de `sicsopen.db` | O banco do dia a dia fica com poucos MB; as 205 tabelas antigas só abrem quando consultadas |
| Formulários descritos por tabelas de campos | Validação, exibição e gravação num só lugar (`telas/cadastro.rs`) |
| Paginação e filtros no SQL | A tela recebe no máximo 40 linhas por vez |

O protocolo próprio do WebKit não segue redirecionamentos HTTP; após gravar, a
resposta é uma página mínima com `meta refresh`. `/imprimir` é interceptado pela
casca, que chama a impressão nativa.

## Segurança

- CSP `default-src 'none'`; navegação para fora de `sics:` é bloqueada.
- Senhas com Argon2id; sessão expira após uma hora parada.
- Pasta de dados `0700`, bancos `0600`. Os arquivos **não** são criptografados.
- Exclusões e gravações só por POST; todo texto é escapado pelo `maud`.

## Medidas (Atom Z37xx, dados reais)

- Importação completa (4 bancos do SICS + Azul + CEP): cerca de 14 s.
- Página mais lenta entre 24.490 visitadas: 56 ms (sem contar o desenho na tela).
