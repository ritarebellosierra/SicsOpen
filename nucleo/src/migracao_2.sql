-- Cotações feitas nos programas das seguradoras (hoje, Azul Seguros).
CREATE TABLE cotacoes(
  id INTEGER PRIMARY KEY, cliente_id INTEGER NOT NULL REFERENCES clientes(id) ON DELETE CASCADE,
  origem TEXT NOT NULL, data TEXT NOT NULL DEFAULT '', inicio TEXT NOT NULL DEFAULT '', veiculo TEXT NOT NULL DEFAULT '',
  placa TEXT NOT NULL DEFAULT '', chassi TEXT NOT NULL DEFAULT '', total_c INTEGER NOT NULL DEFAULT 0, fonte INTEGER);
CREATE INDEX cotacoes_cliente ON cotacoes(cliente_id);
