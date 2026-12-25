-- Esquema do SicsOpen. Dinheiro em centavos (INTEGER, sufixo _c); datas em
-- texto ISO (AAAA-MM-DD). `fonte` aponta o banco legado de origem (NULL = criado aqui).

CREATE TABLE fontes(
  id INTEGER PRIMARY KEY, nome TEXT NOT NULL, caminho TEXT NOT NULL, importado_em TEXT NOT NULL,
  clientes INTEGER NOT NULL DEFAULT 0, seguros INTEGER NOT NULL DEFAULT 0,
  clientes_novos INTEGER NOT NULL DEFAULT 0, seguros_novos INTEGER NOT NULL DEFAULT 0);

CREATE TABLE usuarios(
  id INTEGER PRIMARY KEY, nome TEXT NOT NULL UNIQUE COLLATE NOCASE, senha TEXT NOT NULL,
  criado_em TEXT NOT NULL DEFAULT (datetime('now','localtime')));

CREATE TABLE clientes(
  id INTEGER PRIMARY KEY, nome TEXT NOT NULL, nome_busca TEXT NOT NULL, doc TEXT NOT NULL DEFAULT '',
  pessoa TEXT NOT NULL DEFAULT 'F', nascimento TEXT NOT NULL DEFAULT '', sexo TEXT NOT NULL DEFAULT '',
  estado_civil TEXT NOT NULL DEFAULT '', profissao TEXT NOT NULL DEFAULT '', email TEXT NOT NULL DEFAULT '',
  contato TEXT NOT NULL DEFAULT '', rg TEXT NOT NULL DEFAULT '', rg_orgao TEXT NOT NULL DEFAULT '',
  rg_data TEXT NOT NULL DEFAULT '', cnh TEXT NOT NULL DEFAULT '', cnh_categoria TEXT NOT NULL DEFAULT '',
  cnh_vencimento TEXT NOT NULL DEFAULT '', obs TEXT NOT NULL DEFAULT '',
  criado_em TEXT NOT NULL DEFAULT (datetime('now','localtime')), alterado_em TEXT NOT NULL DEFAULT '',
  fonte INTEGER REFERENCES fontes(id), cod_legado TEXT NOT NULL DEFAULT '');
CREATE INDEX clientes_nome ON clientes(nome_busca);
CREATE INDEX clientes_doc ON clientes(doc);

CREATE TABLE enderecos(
  id INTEGER PRIMARY KEY, cliente_id INTEGER NOT NULL REFERENCES clientes(id) ON DELETE CASCADE,
  rotulo TEXT NOT NULL DEFAULT '', logradouro TEXT NOT NULL DEFAULT '', numero TEXT NOT NULL DEFAULT '',
  complemento TEXT NOT NULL DEFAULT '', bairro TEXT NOT NULL DEFAULT '', cidade TEXT NOT NULL DEFAULT '',
  uf TEXT NOT NULL DEFAULT '', cep TEXT NOT NULL DEFAULT '', atual INTEGER NOT NULL DEFAULT 1, fonte INTEGER);
CREATE INDEX enderecos_cliente ON enderecos(cliente_id);

CREATE TABLE telefones(
  id INTEGER PRIMARY KEY, cliente_id INTEGER NOT NULL REFERENCES clientes(id) ON DELETE CASCADE,
  ddd TEXT NOT NULL DEFAULT '', numero TEXT NOT NULL, rotulo TEXT NOT NULL DEFAULT '',
  atual INTEGER NOT NULL DEFAULT 1, fonte INTEGER);
CREATE INDEX telefones_cliente ON telefones(cliente_id);

CREATE TABLE contas(
  id INTEGER PRIMARY KEY, cliente_id INTEGER NOT NULL REFERENCES clientes(id) ON DELETE CASCADE,
  banco TEXT NOT NULL DEFAULT '', agencia TEXT NOT NULL DEFAULT '', conta TEXT NOT NULL DEFAULT '', fonte INTEGER);
CREATE INDEX contas_cliente ON contas(cliente_id);

CREATE TABLE vinculos(
  id INTEGER PRIMARY KEY, cliente_id INTEGER NOT NULL REFERENCES clientes(id) ON DELETE CASCADE,
  parente_id INTEGER NOT NULL REFERENCES clientes(id) ON DELETE CASCADE, tipo TEXT NOT NULL DEFAULT '', fonte INTEGER,
  UNIQUE(cliente_id, parente_id));
CREATE INDEX vinculos_parente ON vinculos(parente_id);

CREATE TABLE seguradoras(
  id INTEGER PRIMARY KEY, codigo TEXT NOT NULL UNIQUE, nome TEXT NOT NULL, telefone TEXT NOT NULL DEFAULT '',
  endereco TEXT NOT NULL DEFAULT '', obs TEXT NOT NULL DEFAULT '', fonte INTEGER);
CREATE TABLE ramos(id INTEGER PRIMARY KEY, nome TEXT NOT NULL);
CREATE TABLE formas_pagamento(id INTEGER PRIMARY KEY, nome TEXT NOT NULL);

CREATE TABLE seguros(
  id INTEGER PRIMARY KEY, cliente_id INTEGER NOT NULL REFERENCES clientes(id),
  seguradora_id INTEGER REFERENCES seguradoras(id), ramo_id INTEGER REFERENCES ramos(id),
  tipo TEXT NOT NULL DEFAULT 'N', cadeia TEXT NOT NULL DEFAULT '', sequencia INTEGER NOT NULL DEFAULT 0,
  apolice TEXT NOT NULL DEFAULT '', apolice_anterior TEXT NOT NULL DEFAULT '',
  seguradora_anterior_id INTEGER REFERENCES seguradoras(id),
  proposta TEXT NOT NULL DEFAULT '', endosso TEXT NOT NULL DEFAULT '', movimento TEXT NOT NULL DEFAULT '',
  emissao TEXT NOT NULL DEFAULT '', inicio TEXT NOT NULL, termino TEXT NOT NULL,
  susep TEXT NOT NULL DEFAULT '', forma_id INTEGER REFERENCES formas_pagamento(id),
  qt_parcelas INTEGER NOT NULL DEFAULT 1, premio_liquido_c INTEGER NOT NULL DEFAULT 0,
  premio_total_c INTEGER NOT NULL DEFAULT 0, custo_c INTEGER NOT NULL DEFAULT 0,
  adicional_c INTEGER NOT NULL DEFAULT 0, iof_pc REAL NOT NULL DEFAULT 0, comissao_pc REAL NOT NULL DEFAULT 0,
  desconto_pc REAL NOT NULL DEFAULT 0, cancelado INTEGER NOT NULL DEFAULT 0,
  nao_renovar INTEGER NOT NULL DEFAULT 0, obs TEXT NOT NULL DEFAULT '',
  criado_em TEXT NOT NULL DEFAULT (datetime('now','localtime')), alterado_em TEXT NOT NULL DEFAULT '',
  fonte INTEGER REFERENCES fontes(id), cod_legado TEXT NOT NULL DEFAULT '');
CREATE INDEX seguros_cliente ON seguros(cliente_id, termino);
CREATE INDEX seguros_termino ON seguros(termino);
CREATE INDEX seguros_apolice ON seguros(apolice);
CREATE INDEX seguros_cadeia ON seguros(cadeia, sequencia);

CREATE TABLE veiculos(
  id INTEGER PRIMARY KEY, seguro_id INTEGER NOT NULL REFERENCES seguros(id) ON DELETE CASCADE,
  item INTEGER NOT NULL DEFAULT 1, descricao TEXT NOT NULL DEFAULT '', placa TEXT NOT NULL DEFAULT '',
  chassi TEXT NOT NULL DEFAULT '', renavam TEXT NOT NULL DEFAULT '', ano_fab INTEGER NOT NULL DEFAULT 0,
  ano_mod INTEGER NOT NULL DEFAULT 0, cor TEXT NOT NULL DEFAULT '', cidade TEXT NOT NULL DEFAULT '',
  bonus INTEGER NOT NULL DEFAULT 0, is_casco_c INTEGER NOT NULL DEFAULT 0, is_dm_c INTEGER NOT NULL DEFAULT 0,
  is_dp_c INTEGER NOT NULL DEFAULT 0, is_dmo_c INTEGER NOT NULL DEFAULT 0, is_app_morte_c INTEGER NOT NULL DEFAULT 0,
  is_app_inv_c INTEGER NOT NULL DEFAULT 0, premio_c INTEGER NOT NULL DEFAULT 0, franquia_c INTEGER NOT NULL DEFAULT 0,
  comissao_pc REAL NOT NULL DEFAULT 0, obs TEXT NOT NULL DEFAULT '');
CREATE INDEX veiculos_seguro ON veiculos(seguro_id);
CREATE INDEX veiculos_placa ON veiculos(placa);

CREATE TABLE riscos(
  id INTEGER PRIMARY KEY, seguro_id INTEGER NOT NULL REFERENCES seguros(id) ON DELETE CASCADE,
  item INTEGER NOT NULL DEFAULT 1, local TEXT NOT NULL DEFAULT '', atividade TEXT NOT NULL DEFAULT '',
  bens TEXT NOT NULL DEFAULT '', obs TEXT NOT NULL DEFAULT '');
CREATE INDEX riscos_seguro ON riscos(seguro_id);

CREATE TABLE coberturas(
  id INTEGER PRIMARY KEY, seguro_id INTEGER NOT NULL REFERENCES seguros(id) ON DELETE CASCADE,
  item INTEGER NOT NULL DEFAULT 1, descricao TEXT NOT NULL, is_c INTEGER NOT NULL DEFAULT 0,
  premio_c INTEGER NOT NULL DEFAULT 0, franquia TEXT NOT NULL DEFAULT '');
CREATE INDEX coberturas_seguro ON coberturas(seguro_id);

-- Acessórios, condutores, cláusulas, questionário e demais detalhes textuais.
CREATE TABLE detalhes(
  id INTEGER PRIMARY KEY, seguro_id INTEGER NOT NULL REFERENCES seguros(id) ON DELETE CASCADE,
  item INTEGER NOT NULL DEFAULT 1, grupo TEXT NOT NULL, nome TEXT NOT NULL DEFAULT '', valor TEXT NOT NULL DEFAULT '');
CREATE INDEX detalhes_seguro ON detalhes(seguro_id);

CREATE TABLE parcelas(
  id INTEGER PRIMARY KEY, seguro_id INTEGER NOT NULL REFERENCES seguros(id) ON DELETE CASCADE,
  numero INTEGER NOT NULL, vencimento TEXT NOT NULL, valor_c INTEGER NOT NULL DEFAULT 0,
  meio TEXT NOT NULL DEFAULT '', documento TEXT NOT NULL DEFAULT '', pago_em TEXT NOT NULL DEFAULT '',
  comissao_prevista_c INTEGER NOT NULL DEFAULT 0, comissao_recebida_c INTEGER NOT NULL DEFAULT 0,
  comissao_em TEXT NOT NULL DEFAULT '', situacao_legado TEXT, UNIQUE(seguro_id, numero));
CREATE INDEX parcelas_vencimento ON parcelas(vencimento);

CREATE TABLE comissoes(
  id INTEGER PRIMARY KEY, seguradora_id INTEGER REFERENCES seguradoras(id), seguro_id INTEGER REFERENCES seguros(id) ON DELETE SET NULL,
  data TEXT NOT NULL, lote TEXT NOT NULL DEFAULT '', item INTEGER NOT NULL DEFAULT 0, documento TEXT NOT NULL DEFAULT '',
  tipo_documento TEXT NOT NULL DEFAULT '', parcela INTEGER NOT NULL DEFAULT 0, segurado TEXT NOT NULL DEFAULT '',
  historico TEXT NOT NULL DEFAULT '', premio_c INTEGER NOT NULL DEFAULT 0, percentual REAL NOT NULL DEFAULT 0,
  valor_c INTEGER NOT NULL DEFAULT 0, fonte INTEGER);
CREATE INDEX comissoes_data ON comissoes(data);
CREATE INDEX comissoes_seguro ON comissoes(seguro_id);

CREATE TABLE lotes_comissao(
  id INTEGER PRIMARY KEY, seguradora_id INTEGER REFERENCES seguradoras(id), lote TEXT NOT NULL, data TEXT NOT NULL,
  bruto_c INTEGER NOT NULL DEFAULT 0, ir_c INTEGER NOT NULL DEFAULT 0, iss_c INTEGER NOT NULL DEFAULT 0,
  liquido_c INTEGER NOT NULL DEFAULT 0, ajuste_c INTEGER NOT NULL DEFAULT 0, fonte INTEGER);
CREATE INDEX lotes_data ON lotes_comissao(data);

CREATE TABLE sinistros(
  id INTEGER PRIMARY KEY, seguro_id INTEGER NOT NULL REFERENCES seguros(id) ON DELETE CASCADE,
  item INTEGER NOT NULL DEFAULT 1, numero TEXT NOT NULL DEFAULT '', aviso TEXT NOT NULL DEFAULT '',
  aviso_em TEXT NOT NULL DEFAULT '', ocorrencia TEXT NOT NULL, indenizacao TEXT NOT NULL DEFAULT '',
  estimado_c INTEGER NOT NULL DEFAULT 0, indenizado_c INTEGER NOT NULL DEFAULT 0, franquia_c INTEGER NOT NULL DEFAULT 0,
  terceiros INTEGER NOT NULL DEFAULT 0, oficina TEXT NOT NULL DEFAULT '', oficina_telefone TEXT NOT NULL DEFAULT '',
  oficina_endereco TEXT NOT NULL DEFAULT '', situacao TEXT NOT NULL DEFAULT '', historico TEXT NOT NULL DEFAULT '', fonte INTEGER);
CREATE INDEX sinistros_seguro ON sinistros(seguro_id);

CREATE TABLE agenda(
  id INTEGER PRIMARY KEY, data TEXT NOT NULL, hora TEXT NOT NULL DEFAULT '', titulo TEXT NOT NULL,
  descricao TEXT NOT NULL DEFAULT '', feito INTEGER NOT NULL DEFAULT 0, fonte INTEGER);
CREATE INDEX agenda_data ON agenda(data);
CREATE TABLE contatos(
  id INTEGER PRIMARY KEY, nome TEXT NOT NULL, telefone TEXT NOT NULL DEFAULT '', fax TEXT NOT NULL DEFAULT '',
  email TEXT NOT NULL DEFAULT '', obs TEXT NOT NULL DEFAULT '', fonte INTEGER);

CREATE TABLE localidades(
  id INTEGER PRIMARY KEY, nome TEXT NOT NULL, busca TEXT NOT NULL, uf TEXT NOT NULL, cep TEXT NOT NULL, tipo TEXT NOT NULL);
CREATE INDEX localidades_busca ON localidades(busca);
CREATE INDEX localidades_cep ON localidades(cep);

-- Valores diferentes encontrados em versões mais antigas do mesmo registro.
CREATE TABLE divergencias(
  id INTEGER PRIMARY KEY, entidade TEXT NOT NULL, registro_id INTEGER NOT NULL, campo TEXT NOT NULL,
  valor TEXT NOT NULL, fonte INTEGER NOT NULL REFERENCES fontes(id));
CREATE INDEX divergencias_reg ON divergencias(entidade, registro_id);

-- Cotações feitas nos programas das seguradoras (hoje, Azul Seguros).
CREATE TABLE cotacoes(
  id INTEGER PRIMARY KEY, cliente_id INTEGER NOT NULL REFERENCES clientes(id) ON DELETE CASCADE,
  origem TEXT NOT NULL, data TEXT NOT NULL DEFAULT '', inicio TEXT NOT NULL DEFAULT '', veiculo TEXT NOT NULL DEFAULT '',
  placa TEXT NOT NULL DEFAULT '', chassi TEXT NOT NULL DEFAULT '', total_c INTEGER NOT NULL DEFAULT 0, fonte INTEGER);
CREATE INDEX cotacoes_cliente ON cotacoes(cliente_id);
