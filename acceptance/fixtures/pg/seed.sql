-- 5,000 made-up customers for acceptance/postgres.sh: 4,000 companies, 1,000
-- of them written twice with another legal form and email case. Every CIF has
-- a valid check digit; every name and email is invented.
drop view if exists public.clientes_activos;
drop table if exists public.clientes;

create table public.clientes (
    id integer primary key,
    razon_social text not null,
    nif text,
    codigo_postal text,
    email text,
    actualizado timestamp not null
);

insert into public.clientes
select
    i,
    'Empresa Inventada ' || n || case when i > 4000 then ' S.L.' else ' SL' end,
    'B' || d || (10 - (
        substr(d, 2, 1)::int + substr(d, 4, 1)::int + substr(d, 6, 1)::int
        + (2 * substr(d, 1, 1)::int) / 10 + (2 * substr(d, 1, 1)::int) % 10
        + (2 * substr(d, 3, 1)::int) / 10 + (2 * substr(d, 3, 1)::int) % 10
        + (2 * substr(d, 5, 1)::int) / 10 + (2 * substr(d, 5, 1)::int) % 10
        + (2 * substr(d, 7, 1)::int) / 10 + (2 * substr(d, 7, 1)::int) % 10
    ) % 10) % 10,
    lpad((28001 + n % 50)::text, 5, '0'),
    case when i > 4000 then upper('cliente' || n || '@inventada.example') else 'cliente' || n || '@inventada.example' end,
    timestamp '2026-01-01' + n * interval '1 hour'
from generate_series(1, 5000) as i,
    lateral (select case when i > 4000 then i - 4000 else i end as n) as company,
    lateral (select lpad((1000000 + n)::text, 7, '0') as d) as digits;

create view public.clientes_activos as
select * from public.clientes where actualizado >= timestamp '2026-03-01';
