# SicsOpen — instruções do projeto

Reimplementação aberta do SICS/SicsWin (gestão de corretora de seguros legado).
Leia `README.md` e `docs/` antes de mexer.

## Stack (obrigatória)
- **100% Rust** — decisão do usuário (dez/2026); substitui o plano com React.
- `nucleo/`: dados, regras, importação e telas (HTML via `maud`). Sem JavaScript.
- `src-tauri/`: janela **Tauri 2.x** que serve o núcleo em `sics://localhost`.
- **SQLite** via `rusqlite`. Dinheiro em centavos, datas em texto ISO.
- Sem sudo na máquina: `source scripts/ambiente-sem-sudo.sh` antes de compilar.

## Restrição-mestra
Alvo é **PC lento (Atom, 4 GB RAM, Linux Mint)**. Otimize RAM/CPU/binário.
Pagine no SQL, indexe colunas de busca, envie DTOs enxutos ao front.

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
