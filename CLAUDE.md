# SicsOpen — instruções do projeto

Reimplementação aberta do SICS/SicsWin (gestão de corretora de seguros legado).
Leia `README.md` e `docs/` antes de mexer.

## Stack (obrigatória)
- **Rust, sem HTML e sem JavaScript** — decisão do usuário (dez/2026), pelo
  desempenho em máquina modesta. Nada de WebView, Tauri ou motor de navegador.
- `nucleo/`: dados, regras, importação e telas. Cada tela é descrita em blocos
  (`src/vista.rs`), sem saber quem desenha. Impressão em PDF (`src/pdf.rs`).
- `janela/`: interface nativa **FLTK** (`fltk-rs`, Xlib/Xft, sem GPU). Só
  desenha blocos e repassa cliques; nenhuma regra de negócio.
- **SQLite** via `rusqlite`. Dinheiro em centavos, datas em texto ISO.
- Sem sudo na máquina: `source scripts/ambiente-sem-sudo.sh` antes de compilar.

## Restrição-mestra
Alvo é **PC lento (Atom, 4 GB RAM, Linux Mint)**. Otimize RAM/CPU/binário.
Pagine no SQL, indexe colunas de busca; a janela recebe só o que vai mostrar.
Meça antes de afirmar que ficou mais leve.

## Dados
- Bancos legados e dumps ficam em `data/` e **nunca** são commitados.
- O `.mdb` é a fonte; o núcleo o lê com `jetdb`. `mdbtools` só para conferência.
- **Nunca unir versões por código**: o SICS renumerou clientes e propostas.
  Ver o cabeçalho de `nucleo/src/importar.rs`.
- O backup `Sicsbkp_*.zip` tem senha desconhecida — ignorar; usar o `.mdb`.
- Contém dados pessoais e logins legados — tratar com cuidado; não reaproveitar
  senhas legadas, criar autenticação nova.

## Docs
- `docs/ARCHITECTURE.md` — stack e performance.
- `docs/DATA_MODEL.md` — mapa de tabelas do SICS.
- `docs/LEGACY_SICS.md` — sistema original e onde estão os arquivos.
- `docs/ROADMAP.md` — fases.
