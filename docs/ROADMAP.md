# Roadmap

## Fase 0 — Levantamento e documentação
- [x] Localizar a instalação do SICS e os bancos `.mdb`
- [x] Reconstruir o mapa de tabelas (via export XML) → [DATA_MODEL.md](DATA_MODEL.md)
- [x] Documentar arquitetura e stack → [ARCHITECTURE.md](ARCHITECTURE.md)
- [x] Documentar o sistema legado → [LEGACY_SICS.md](LEGACY_SICS.md)
- [x] Instalar `mdbtools` e extrair esquema real + tabela `usuarios`
- [x] Iniciar repositório git e primeiro commit (docs) — repo público no GitHub
- [x] Extrair 100% dos dados (banco 2026 + backups 2017/2012/2011 + pasta SICSWIN)
- [x] Modelagem real por contexto em [modelagem/](modelagem/) (em uso + versão posterior)

## Fase 1 — Migração de dados
- [x] Leitura de `.mdb` e `.dbf` em Rust, sem `mdbtools`
- [x] Esquema SQLite com chaves e índices (`nucleo/src/esquema.sql`)
- [x] União das quatro versões por identidade real
- [x] Conferência tabela a tabela contra o legado
- [x] Interface nativa em FLTK, sem HTML (substituiu a primeira versão em Tauri)

## Fase 2 — Esqueleto do app
- [x] Janela nativa
- [x] Listagem paginada
- [x] Login novo (Argon2), troca de senha e vários usuários

## Fase 3 — Módulos
- [x] Clientes, endereços, telefones, contas, vínculos, união de repetidos
- [x] Apólices, itens, coberturas, parcelas e renovação
- [x] Financeiro: parcelas, comissões e lotes
- [x] Sinistros e agenda
- [x] Relatórios, planilhas e etiquetas

## Fase 4 — Polimento
- [x] Medição de tempo na máquina alvo
- [x] Instalador do usuário e pacote `.deb`
- [x] Cópia de segurança e restauração

## Possíveis próximos passos
- [ ] Interface opcional em GPUI, lendo a mesma `vista.rs`
- [ ] Cartas (renovação, aniversário) e gráficos do SICS
- [ ] Digitalização e anexos por cliente/apólice
- [ ] Repasse a prepostos (tabelas vazias no legado)
- [ ] Confirmar com quem usava o SICS o significado de `parstatus`
