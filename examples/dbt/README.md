# dbt

The golden records of the demo in a dbt project with DuckDB. `fita export --format dbt` writes three tables as Parquet files, and this project reads them in place:

| Table | What it holds |
| --- | --- |
| `customers_master` | one row per golden record, one column per attribute and derived part, and `member_count` |
| `customers_crossref` | which golden record each source record belongs to (`source`, `source_id`, `master_id`, `valid_from`, `valid_to`) |
| `master_redirect` | retired golden record ids and the id that replaced each one |

It needs Python and dbt with the DuckDB adapter, at the versions of `requirements.txt`:

```text
python -m venv .venv && . .venv/bin/activate
pip install -r requirements.txt
```

Then, from this folder:

```sh
fita init demo --demo
cd demo && fita run customers && fita export customers --format dbt --out ../fita_export && cd ..
dbt build --profiles-dir .
```

`dbt build` creates two tables in `fita_example.duckdb` and tests them:

- `customers`: the golden records, with `found_in_several_records` for the customers that more than one record describe.
- `customer_source_ids`: every source id with the golden record it belongs to today, following `master_redirect`, so an id a later run retired still finds its customer. Join your facts on `source` and `source_id` to give them a stable customer.

After each `fita run`, export again and run `dbt build`. Golden record ids are stable between runs, so models keyed on `master_id` keep working.

For PostgreSQL, Snowflake or another warehouse, load the three tables into a schema and use the [fita-dbt](https://github.com/Fita-data/fita-dbt) package, which declares them as sources and has macros to look up the golden record of a source id.
