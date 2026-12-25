# SicsOpen

Reimplementação aberta e moderna do **SICS / SicsWin** — sistema de gestão para
corretora de seguros que foi descontinuado. O objetivo é recuperar os dados
históricos (clientes, apólices, comissões, sinistros) presos no banco legado em
Microsoft Access e oferecer um aplicativo desktop leve, que rode bem em
**computadores fracos** (alvo: Intel Atom, 4 GB de RAM, Linux Mint).

## Por que existe

O SICS original era um aplicativo Windows feito em **PowerBuilder + banco
Microsoft Access (`sicsw03.mdb`)**, hoje sem suporte. Os backups exportados pelo
programa (`Sicsbkp_*.zip`) vêm **protegidos por senha que não temos**, mas o
banco Access (`.mdb`) está acessível sem criptografia. O SicsOpen lê esse banco,
migra para um formato moderno e dá vida nova ao sistema.

## O que faz

- **Clientes** — busca por nome, CPF/CNPJ, telefone, placa, apólice ou e-mail;
  endereços, contas, vínculos familiares e união de cadastros repetidos.
- **Apólices** — auto, residência, empresa e demais ramos, com coberturas,
  parcelas, renovação em um clique e histórico de endossos.
- **Financeiro** — parcelas, comissões e lotes.
- **Sinistros**, **agenda**, **aniversariantes** e **consulta de CEP**.
- **Relatórios** com impressão, planilha (CSV) e etiquetas.
- **SICS antigo** — consulta às tabelas originais, linha por linha.
- Senha de acesso (Argon2) e cópias de segurança automáticas.

## Arquitetura

100% Rust, com janela nativa (**FLTK**): sem navegador embutido, sem HTML e sem usar
a GPU. O programa ocupa cerca de 15 MB de memória. Dados em **SQLite**, sem servidor
e sem internet. Para quem vem do SICS: [docs/GUIA.md](docs/GUIA.md).
Detalhes em [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

```
nucleo/      dados, regras, importação e a descrição das telas (testável sem janela)
janela/      desenha as telas com FLTK; comandos de terminal
scripts/     instalação, pacote .deb e ambiente de compilação sem sudo
docs/        sistema legado, modelagem e arquitetura
data/        bancos antigos — NÃO versionado
```

## Compilar e instalar

Precisa de [Rust](https://rustup.rs) e, no Debian/Ubuntu/Mint:

```bash
sudo apt install build-essential cmake libx11-dev libxext-dev libxft-dev libxinerama-dev libxcursor-dev libxrender-dev libxfixes-dev libfontconfig-dev
# sem sudo:  source scripts/ambiente-sem-sudo.sh
cargo build --release -p sicsopen
./scripts/instalar.sh       # só para o seu usuário, com atalho no menu
./scripts/pacote-deb.sh     # ou gere um pacote .deb
```

## Trazer os dados do SICS

Em *Configurações → Trazer dados do SICS*, ou no terminal:

```bash
sicsopen importar /pasta/do/SicsWin /outra/pasta
```

São lidos todos os `sicsw03.mdb` encontrados, os `.dbf` da Azul Seguros e o
`Sicscep.mdb`. As versões são **unidas**: apólices apagadas nas mais novas são
recuperadas das antigas. Senhas do programa antigo não são copiadas.

Esqueceu a senha do SicsOpen? `sicsopen redefinir-senha`.

## Testes

```bash
cargo test -p sicsopen-nucleo                         # dados fictícios
SICS_DATA=data cargo test -p sicsopen-nucleo --release # também com bancos reais
```

## Privacidade

Bancos legados e migrados contêm dados pessoais e **nunca** são versionados.
O programa grava em `~/.local/share/sicsopen`, legível só pelo dono. Os arquivos
não são criptografados: proteja o computador e os pendrives com as cópias.

## Licença

[MIT](LICENSE).
