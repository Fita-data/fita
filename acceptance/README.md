# Acceptance

Scripts that use a fita binary as a person would, from install to every output. CI runs them on every pull request (`acceptance`, `acceptance-services` and `determinism` in `.github/workflows/ci.yml`), and `perf.sh` every night.

| Script | What it checks | Needs |
| --- | --- | --- |
| `demo.sh` | the demo from `init` to every export, in under 60 s; the report works offline; a second run keeps the ids | `jq` |
| `own-data.sh` | three awkward files of `fixtures/` (Windows-1252, header in row 3, BOM, postcodes without their zero): mapping, run, report, placeholder NIF found | `jq` |
| `postgres.sh` | the role from `fita sources grant`, a source with its URL in a variable, 5,000 rows read, a writing query refused, the role cannot write | `psql`, a server in `PG*` variables |
| `mcp.sh` | the MCP server over stdio: handshake, the nine tools, search, record, explanation, emails masked | `jq` |
| `dbt.sh` | the dbt export read by the integration tests of fita-dbt | dbt (`requirements.txt`), `FITA_DBT` |
| `determinism.sh` | the same exports with one thread or many; their hashes, compared between systems in CI | — |
| `perf.sh` | 1 million records of fita-bench under the time and memory of `PERF_PROFILE` | `FITA_BENCH` |

Every script takes the binary in `FITA` (`fita` on the `PATH` by default):

```sh
cargo build --release -p fita
FITA=$PWD/target/release/fita acceptance/demo.sh
```

Every value in `fixtures/` is made up; the CIFs have valid check digits so the pack accepts them.
