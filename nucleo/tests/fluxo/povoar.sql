-- Um registro de cada tipo, com acentos, aspas, sinais de HTML, várias linhas,
-- valores negativos e todas as caixas marcadas. Nada aqui é real.
INSERT INTO fontes(id,nome,caminho,importado_em) VALUES(1,'SICS de teste','/x','2020-01-01');
INSERT INTO ramos(id,nome) VALUES(1,'AUTOMÓVEL');
INSERT INTO seguradoras(id,codigo,nome,telefone,endereco,obs) VALUES(1,'00001','Seguradora "Á" & Cia','0800 000','Rua <1>','linha 1'||char(10)||'linha 2');
INSERT INTO formas_pagamento(id,nome) VALUES(1,'Carnê');
INSERT INTO clientes(id,nome,nome_busca,doc,pessoa,nascimento,sexo,estado_civil,profissao,email,contato,rg,rg_orgao,rg_data,cnh,cnh_categoria,cnh_vencimento,obs)
 VALUES(1,'José "Zé" da Conceição <teste> & filhos',normalizar('José "Zé" da Conceição <teste> & filhos'),'52998224725','F','1980-02-29','M','C','Açougueiro','ze@exemplo.com','Dona Ana','12.345-X','SSP/RJ','2001-12-31','000123','AB','2030-01-31','1ª linha'||char(10)||'2ª linha com "aspas" & <b>');
INSERT INTO clientes(id,nome,nome_busca,doc) VALUES(2,'Maria Parente','maria parente','11144477735');
INSERT INTO enderecos(id,cliente_id,rotulo,logradouro,numero,complemento,bairro,cidade,uf,cep,atual) VALUES(1,1,'Casa','Rua São João','S/N','fundos','Centro','Niterói','RJ','24000000',1);
INSERT INTO telefones(id,cliente_id,ddd,numero,rotulo,atual) VALUES(1,1,'21','999990000','recado',1);
INSERT INTO contas(id,cliente_id,banco,agencia,conta) VALUES(1,1,'341 Banco','0001','12345-6');
INSERT INTO vinculos(id,cliente_id,parente_id,tipo) VALUES(1,1,2,'CÔNJUGE');
INSERT INTO seguros(id,cliente_id,seguradora_id,ramo_id,tipo,cadeia,sequencia,apolice,apolice_anterior,proposta,endosso,movimento,emissao,inicio,termino,susep,forma_id,qt_parcelas,premio_liquido_c,premio_total_c,custo_c,adicional_c,iof_pc,comissao_pc,desconto_pc,cancelado,nao_renovar,obs)
 VALUES(1,1,1,1,'R','S1',1,'A-100','A-99','P-1','E-1','Renovação','2024-12-20',date('now','localtime','-30 days'),date('now','localtime','+335 days'),'SUSEP 1',1,2,100000,110000,1000,-500,7.38,15.5,2.5,1,1,'observação'||char(10)||'em duas linhas');
INSERT INTO veiculos(id,seguro_id,descricao,placa,chassi,renavam,ano_fab,ano_mod,cor,cidade,bonus,is_casco_c,is_dm_c,is_dp_c,is_dmo_c,is_app_morte_c,is_app_inv_c,premio_c,franquia_c,obs)
 VALUES(1,1,'Fusca 1.300 "relíquia"','ABC1D23','9BWZZZ00000000001','00123456789',1970,1971,'Azul-céu','São Gonçalo',7,5000000,10000000,20000000,500000,100000,200000,-12345,150000,'obs do veículo');
INSERT INTO riscos(id,seguro_id,local,atividade,bens,obs) VALUES(1,1,'Galpão nº 2','Padaria','1, 2','obs'||char(10)||'do risco');
INSERT INTO coberturas(id,seguro_id,descricao,is_c,premio_c,franquia) VALUES(1,1,'Incêndio & raio',10000000,25075,'10% mín.');
INSERT INTO detalhes(id,seguro_id,grupo,nome,valor) VALUES(1,1,'Condutores','Zé <motorista>','CPF 1'||char(10)||'RG 2');
INSERT INTO parcelas(id,seguro_id,numero,vencimento,valor_c,meio,documento,pago_em,comissao_prevista_c,comissao_recebida_c,comissao_em)
 VALUES(1,1,1,'2025-01-31',55000,'Carnê','banco 341, ag. 1','2025-02-01',7750,7750,'2025-02-15');
INSERT INTO lotes_comissao(id,seguradora_id,lote,data,bruto_c,liquido_c) VALUES(1,1,'L-1','2025-02-15',7750,7500);
INSERT INTO comissoes(id,seguradora_id,seguro_id,data,lote,documento,parcela,segurado,premio_c,percentual,valor_c) VALUES(1,1,1,'2025-02-15','L-1','A-100',1,'JOSE DA CONCEICAO',50000,15.5,7750);
INSERT INTO sinistros(id,seguro_id,numero,aviso,aviso_em,ocorrencia,indenizacao,estimado_c,indenizado_c,franquia_c,terceiros,oficina,oficina_telefone,oficina_endereco,situacao,historico)
 VALUES(1,1,'S-1','5/2025','2025-03-02','2025-03-01','2025-04-01',300000,250000,150000,1,'Oficina do "João"','2222-0000','Rua das Oficinas','Indenizado','bateu'||char(10)||'consertou');
INSERT INTO agenda(id,data,hora,titulo,descricao,feito) VALUES(1,'2025-05-05','09:30','Ligar p/ Zé','sobre a <renovação>'||char(10)||'sem falta',1);
INSERT INTO contatos(id,nome,telefone,fax,email,obs) VALUES(1,'Guincho 24h','0800 111','0800 222','guincho@exemplo.com','só à noite');
INSERT INTO divergencias(id,entidade,registro_id,campo,valor,fonte) VALUES(1,'cliente',1,'email','velho@exemplo.com',1);
INSERT INTO divergencias(id,entidade,registro_id,campo,valor,fonte) VALUES(2,'seguro',1,'apolice','A-000',1);
