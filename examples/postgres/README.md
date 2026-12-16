# PostgreSQL

fita reading a table of an invented ERP in PostgreSQL. `docker-compose.yml` starts PostgreSQL 17 on `127.0.0.1:55433` and `seed.sql` creates the table `erp.clientes` (10 customers, two of them typed twice) and `fita_reader`, a role that can only read it.

From this folder, with Docker running:

```sh
docker compose up -d --wait
fita init erp --pack es --from "postgres://fita_reader@127.0.0.1:55433/erp?table=erp.clientes"
cd erp
fita validate
fita run customers
fita explain customers --record clientes/5
cd .. && docker compose down
```

- `fita init --from` reads up to 1,000 rows of the table, suggests the mapping and writes `sources/clientes.yaml` with the URL. fita only reads: the role has `default_transaction_read_only` on, and fita never writes to a source anyway.
- `fita validate` connects, runs the query with `limit 0` and checks that the columns of the mapping exist.
- `fita run` finds 8 customers in 10 rows: `TALLERES BREZAL SL` with `B-34011270` is the same company as `Talleres Brezal, S.L.`, and the `Transportes Cierzo` without a tax id shares its email and phone with the one that has it. It also warns that this local server does not offer TLS, so the rows were read without encryption.

## On a real database

- Print the SQL of a read-only role with `fita sources grant --engine postgres --role fita_reader --schema <schema>`, set its password and run it as the owner of the tables. fita does not run it.
- Keep the password out of the project: write it as a variable in the URL, `postgres://fita_reader:${FITA_ERP_PASSWORD}@erp.internal/erp?table=ventas.clientes`, and set `FITA_ERP_PASSWORD` where fita runs.
- `?query=select …` reads a query instead of a table. TLS is used when the server offers it; add `sslmode=require` to insist on it.
