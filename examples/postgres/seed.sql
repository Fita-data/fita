-- An invented ERP: customers of the example, with one typed twice under
-- another spelling and one without a tax id. Run once when the container
-- starts for the first time.
create schema erp;

create table erp.clientes (
  id integer primary key,
  razon_social text not null,
  cif text,
  email text,
  telefono text,
  cp text,
  poblacion text,
  actualizado timestamp not null
);

insert into erp.clientes values
  (1, 'Talleres Brezal, S.L.', 'B34011270', 'pedidos@brezal.example', '910000101', '28013', 'Madrid', timestamp '2026-02-11 09:00'),
  (2, 'Conservas Ondarreta S.A.', 'A20177333', 'info@ondarreta.example', '943000102', '20008', 'Donostia', timestamp '2026-03-12 09:00'),
  (3, 'Ferreteria Almenara SL', 'B46100525', 'compras@almenara.example', '960000103', '46023', 'Valencia', timestamp '2026-04-13 09:00'),
  (4, 'Grafiques Puigverd S.L.', 'B82033911', 'hola@puigverd.example', '930000104', '08014', 'Barcelona', timestamp '2026-05-14 09:00'),
  (5, 'TALLERES BREZAL SL', 'B-34011270', '', '+34 910 000 101', '28013', 'MADRID', timestamp '2026-06-15 09:00'),
  (6, 'Vinos Pagoalto, S. Coop.', 'F26002311', 'bodega@pagoalto.example', '941000108', '26200', 'Haro', timestamp '2026-07-16 09:00'),
  (7, 'Transportes Cierzo SA', 'A50990183', 'trafico@cierzo.example', '976000106', '50016', 'Zaragoza', timestamp '2026-08-17 09:00'),
  (8, 'Transportes Cierzo', null, 'trafico@cierzo.example', '976 00 01 06', '50016', 'Zaragoza', timestamp '2026-09-18 09:00'),
  (9, 'Talleres Brezo SL', 'B34019844', 'taller@brezo.example', '910000199', '28045', 'Madrid', timestamp '2026-01-10 09:00'),
  (10, 'Libreria El Faro S.L.', 'B39022181', 'pedidos@elfaro.example', '942000112', '39008', 'Santander', timestamp '2026-02-11 09:00');

-- The read-only role fita uses, as `fita sources grant --engine postgres
-- --role fita_reader --schema erp` prints it. This example trusts local
-- connections, so the role has no password; on a real database give it one
-- and pass it in a ${VARIABLE} of the source URL.
create role fita_reader login;
do $$ begin execute format('grant connect on database %I to %I', current_database(), 'fita_reader'); end $$;
grant usage on schema erp to fita_reader;
grant select on all tables in schema erp to fita_reader;
alter role fita_reader set default_transaction_read_only = on;
