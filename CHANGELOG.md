# Changelog

Formato baseado em [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/);
versões seguem o [Versionamento Semântico](https://semver.org/lang/pt-BR/).

## [0.2.0] - 2026-12-25

### Alterado
- Janela nativa em FLTK no lugar do Tauri: sem HTML, sem WebView e sem GPU. A
  memória caiu de cerca de 200 MB para cerca de 15 MB.
- Impressão por PDF gerado no próprio programa, aberto no leitor do sistema.
- Relatórios com os nomes do SICS; agora são 24, mais as etiquetas.
- Seguradoras, ramos e formas de pagamento mais usados aparecem primeiro.

### Adicionado
- Cotações do programa da Azul na ficha do cliente.
- Exemplo `varrer`, que procura dados de clientes em bancos Access e dBase.
- Guia para quem usava o SICS (`docs/GUIA.md`).

### Corrigido
- Importação: homônimos sem CPF e com nascimentos diferentes não viram uma só
  pessoa; CPF corrigido entre versões não duplica apólices; mesma rua em outra
  cidade e telefones com DDD no mesmo campo são preservados.
- Números de cartão escritos em observações também são mascarados.
- Busca de apólices aceita acento e pontuação.
- Início e lista contam as mesmas parcelas atrasadas.
- Editar uma apólice não arredonda percentuais.
- Excluir seguradora em uso avisa em vez de dar erro; unir cadastros preserva
  telefones de DDD diferente; planilhas não executam textos iniciados por `-`.

## [0.1.0] - 2026-12-25

Primeira versão do SicsOpen.

### Adicionado
- Importação em Rust dos bancos legados (Access `.mdb` e dBase `.dbf`), sem
  depender do `mdbtools`, unindo as versões por identidade e não por código.
- Telas geradas em Rust, sem JavaScript: clientes, apólices, financeiro,
  sinistros, agenda, relatórios, cadastros, consulta ao SICS antigo e
  configurações.
- Autenticação nova, com senhas em Argon2. As senhas legadas não são copiadas.
- Janela Tauri sobre protocolo próprio e comandos de terminal (`importar`,
  `redefinir-senha`, `--versao`).
- Instalador para o usuário e pacote `.deb`.
- Compilação sem sudo (`scripts/ambiente-sem-sudo.sh`).
- Documentação do sistema legado, da modelagem, das telas e da arquitetura.

### Corrigido
- Vários telefones digitados no mesmo campo do SICS são separados na importação.

[0.1.0]: https://github.com/ritarebellosierra/SicsOpen/releases/tag/v0.1.0
