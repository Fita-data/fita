-- Data for the PostgreSQL tests of fita-connect (tests/postgres.rs). Every
-- name and tax id is made up. Run as a superuser on an empty server:
--
--   psql "$ADMIN_URL" -f tests/fixtures/pg/seed.sql
--
-- and point the tests at the reader it creates:
--
--   FITA_TEST_PG_URL=postgres://fita_reader:lector-de-prueba@127.0.0.1:5432/fita_test

drop database if exists fita_test;
drop role if exists fita_reader;
create role fita_reader login password 'lector-de-prueba';
create database fita_test;
\connect fita_test

create schema ventas;

create table ventas.clientes (
  id integer primary key,
  nif char(12),
  razon_social text,
  cp varchar(5),
  alta date,
  creado timestamp,
  actualizado timestamptz,
  importe numeric(12, 2),
  ratio double precision,
  puntos smallint,
  visitas bigint,
  peso real,
  activo boolean,
  ref uuid,
  extra jsonb,
  notas json
);

insert into ventas.clientes values
  (1, 'B00001008', 'Ferretería Lunaverde SL', '08001', '2024-03-12', '2024-03-12 10:30:00',
   '2024-03-12 10:30:00+01', 1234.50, 0.1, 7, 9000000000, 0.1, true,
   '00010203-0405-0607-0809-0a0b0c0d0e0f', '{"canal": "web", "n": 2}', '{ "a" : 1 }'),
  (2, 'A00002014', 'Panadería Peñalisa SA', '28001', '2025-01-02', null,
   '2025-01-02 00:00:00+00', -0.05, 1e-7, -1, 0, 2.5, false,
   null, null, null),
  (3, null, '  NULL  ', null, null, null, null, null, null, null, null, null, null, null, null, null);

create table public.clientes_simples (id integer, nombre text);
insert into public.clientes_simples values (1, 'Transportes Tejarín SLU'), (2, 'Lunaverde SA');

create table ventas.raros (id integer, datos bytea);
insert into ventas.raros values (1, '\x00ff');

-- A million rows without storing them.
create view ventas.muchos as
  select n as id,
         'Empresa Inventada ' || n || ' SL' as razon_social,
         'B' || lpad(n::text, 8, '0') as nif,
         lpad((n % 52000)::text, 5, '0') as cp,
         'x' || n || '@example.com' as email,
         date '2024-01-01' + (n % 365) as alta
  from generate_series(1, 1000000) n;

grant connect on database fita_test to fita_reader;
grant usage on schema public, ventas to fita_reader;
grant select on all tables in schema public, ventas to fita_reader;
alter role fita_reader set default_transaction_read_only = on;
