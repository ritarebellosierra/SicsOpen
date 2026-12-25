# O sistema legado (SICS / SicsWin)

Notas de engenharia reversa sobre o software original, para orientar a migração.

## O que é

SICS / **SicsWin** — sistema de gestão para corretora de seguros (clientes,
apólices, parcelas, comissões, sinistros, mala direta). Descontinuado.

## Tecnologia original

- **PowerBuilder** (Sybase). Indícios: muitos arquivos `.pbd` (PowerBuilder
  Dynamic libraries), `pbvm125.dll`, `pbodb125.dll`, runtime PB 12.5.
- **Banco Microsoft Access** — arquivo principal `sicsw03.mdb` (formato Jet/MDB,
  acessado via ODBC).
- Componentes Sybase SQL Anywhere também presentes (`dblib7.dll`, `dbodbc7.dll`,
  `dbserv7.dll`) — possível uso em algum módulo/versão.
- Executáveis: `sics_finanmx.exe`, `xmlmigradorsicswin.exe` (migrador XML do
  próprio sistema), entre outros.
- Configuração em `SICSWIN.INI` e `sicscampos.ini`.

## Onde estão os arquivos (backup do HD Windows antigo)

> Caminhos no HD atual (Linux). **Não** versionados — referência apenas.

```
~/Documentos/RITA/BACKUP VELHO/Backup Ricardo/SicsWin/
```

Bancos Access encontrados (cópias em datas diferentes):

| Arquivo | Tam. | Data | Observação |
|---|---:|---|---|
| `/media/rita/B04E3F304E3EEF2A/SICSWIN/sicsw03.mdb` | **87 MB** | **mai/2026** | **FONTE DE VERDADE** — instalação atual/viva (HD externo), 189 tabelas |
| `/media/.../SICSWIN/Suporte/sicsw03.mdb` | 58 MB | abr/2016 | cópia de suporte (HD externo) |
| `Backup Ricardo/SicsWin/sicsw03.mdb` | 54 MB | mai/2017 | cópia antiga |
| `Backup Ricardo/SicsWin/Salva/8-6-2012.../sicsw03.mdb` | 46 MB | ago/2012 | backup interno |
| `Backup Ricardo/SicsWin/Suporte/sicsw03.mdb` | 39 MB | jan/2011 | cópia de suporte |
| `Sicscep.mdb` | 4 MB | — | base de CEPs |

> A instalação **atual** está no HD externo montado em
> `/media/rita/B04E3F304E3EEF2A/SICSWIN/` (banco de mai/2026, 189 tabelas) — bem
> mais recente/completa que a cópia em "Backup Ricardo" (2017, 185 tabelas).
> Migrar a partir dela. Atenção: caminho de montagem do HD externo pode mudar.

### Comparação das versões (registros reais)

| Data do arquivo | Último registro | clientes | seguros | só nesta versão* |
|---|---|---:|---:|---|
| 2026-05-01 | fev/2022 | 178 | 690 | base da união |
| 2017-05-15 | abr/2017 | 148 | 721 | 11 clientes, 100 apólices |
| 2012-08-06 | jul/2012 | 208 | 730 | 86 clientes, 137 apólices |
| 2011-06-03 | jun/2011 | 196 | 623 | 4 clientes, 7 apólices |
| **União** | | **279** | **934** | |

\* em relação às versões mais novas. O SicsOpen mostra 280 clientes: um cadastro
extra guarda a apólice cujo cliente foi apagado no próprio SICS.

> Uma versão anterior deste documento dizia 665 clientes em 2026. Era a contagem
> de *linhas* do CSV: observações com quebra de linha contavam várias vezes.

> ⚠️ **Os códigos foram renumerados entre as versões.** O mesmo `cd_cliente` é de
> pessoas diferentes em anos diferentes. A união usa CPF/CNPJ (ou nome) para
> clientes e cliente + `dh_inclusao` + sequência para apólices.

### Outros programas no mesmo backup

| Origem | Conteúdo | Situação |
|---|---|---|
| Azul Seguros (`AZUL-*/`, 16 pastas) | clientes e cotações de 2011–2012 | importado; os clientes já existiam no SICS e as cotações aparecem na ficha |
| `Sicscep.mdb` | localidades e CEPs especiais | importado |
| Porto Seguro (`apw`, `re`, `ppw`, `vida`…) | tarifas; cadastro nacional de imobiliárias | sem clientes da corretora |
| Bradesco (`STM*.mdb`, `SMB.mdb`) | tarifas; empresas conveniadas; 1 linha da corretora | sem clientes da corretora |
| `EdiWeb`, `Sisupfor` | troca de arquivos; laudos de avaliação de imóveis | outro assunto |
| `Suporte/sicsw03.mdb` | banco-modelo sem clientes | ignorado |

A varredura (`cargo run --release -p sicsopen-nucleo --example varrer -- PASTA`)
cobriu 321 arquivos, 1.723 tabelas Access e 5,2 milhões de linhas.

### Códigos decifrados pelos dados

- `cheques` = parcelas do segurado; `parcelas` = comissão prevista/recebida.
- `flgpgt`: 1 à vista/cheque, 2 débito, 3 cartão, 4 carnê, 6 boleto, 7 restituição.
- Prêmio total = (líquido + custo + adicional) × (1 + IOF).
- `ciaveiculos.vclcod` é **por seguradora**; o mesmo código muda de carro.
- `parstatus`: significado **não confirmado**; o programa mostra "histórico (cód.)".

Backup exportado pelo programa (na Área de trabalho):

```
~/Área de trabalho/Sicsbkp_1111200113_001.zip   (export XML de 11/11/2020)
```

- **Protegido por senha desconhecida** → inutilizável diretamente.
- Porém o conteúdo (1 XML por tabela) já nos deu o **mapa completo de tabelas** —
  ver [DATA_MODEL.md](DATA_MODEL.md). A migração real usa o `.mdb`, que está
  **aberto, sem criptografia**.

Outros arquivos de apoio na Área de trabalho:
- `CARGAS SEGURADORAS WEBSICS.rtf`, `ConsistenciasWebSics.xls` — material do
  módulo WebSics (versão web do sistema).

## Estratégia de leitura

- O `.mdb` aberto é a fonte de verdade. Ferramenta: **mdbtools**
  (`mdb-tables`, `mdb-schema`, `mdb-export`).
- O `.zip` com senha **não** é necessário; ignorá-lo.
- A leitura do SicsOpen foi conferida contra o `mdb-export` em 740 tabelas
  (798 mil linhas) das quatro versões.

## Cuidados

- O `.mdb` contém **dados pessoais** (clientes, CPF, endereços, dados bancários)
  e provavelmente **logins/senhas** dos operadores (`usuarios`, `snh`). Tudo isso
  fica em `data/` e nunca é commitado.
- Senhas legadas, se em texto/hash fraco, **não** devem ser reaproveitadas: o
  SicsOpen define seu próprio esquema de autenticação.
