# Development guide

How to work in this repository. If you are new, read [ARCHITECTURE.md](ARCHITECTURE.md) first, then this file. [ROADMAP.md](ROADMAP.md) says what exists and what comes next.

## Setup

- Rust stable (see `rust-toolchain.toml`). The minimum supported version is the `rust-version` in `Cargo.toml`.
- Nothing else to build and test. The country packs come from crates.io as the `fita-pack` crate.

```sh
git clone https://github.com/Fita-data/fita
cd fita
cargo build
cargo test --workspace --all-features
```

### Working on fita and fita-packs together

To try a change in [fita-packs](https://github.com/Fita-data/fita-packs) before it is published, check it out next to this repository and point Cargo at it with a local `.cargo/config.toml`. The file is in `.gitignore`: never commit it.

```sh
git clone https://github.com/Fita-data/fita-packs ../fita-packs
mkdir -p .cargo
cat > .cargo/config.toml <<'TOML'
[patch.crates-io]
fita-pack = { path = "../fita-packs/crates/fita-pack" }
TOML
cargo build
```

Delete the file to go back to the published crate. The CI of fita-packs builds fita this way on every change.

## Before every commit

```sh
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo deny check
```

All four must pass. CI runs the same commands, and more: see [Generated files](#generated-files) and the jobs of `.github/workflows/ci.yml`.

## Where things go

| You are adding | Put it in |
| --- | --- |
| A new domain type, id or error | `fita-core` |
| A new config key | `fita-config`, plus a test with an invalid file; write the JSON Schemas again (see below) |
| A new rule function | a folder in `fita-expr/src/functions/`, following the steps in its `mod.rs`, plus docs in the rule reference |
| A new attribute type or normalizer | `fita-normalize` (generic) or a pack in `fita-packs` (country specific) |
| A new database connector | `fita-connect/src/db/`, and its reader in `fita-engine/src/sources/` |
| A new connector for an application | usually `fita-connectors`, not here |
| A change to matching or clustering | `fita-match`, with a benchmark run |
| A new way of finding candidate pairs | a `Blocking` strategy in `fita-match/src/blocking/` |
| A new MCP tool | `fita-mcp`, with the work in a service of `fita-engine` |
| A new CLI command | `fita`, with `--help` examples and `--output json` support; the work goes in a service of `fita-engine`, so the server can reuse it later |
| A decision that future contributors should know | a new ADR in `docs/adr/` |

## Code conventions

**Rust**

- Edition 2021. `rustfmt` defaults. Clippy with `-D warnings`.
- Errors with `thiserror` in libraries and `anyhow` only in `fita`. No `unwrap()` or `expect()` outside tests, except for invariants that are proven right above and commented.
- No `unsafe` unless an ADR explains why.
- Public items have a doc comment that says what they do and when to use them.
- Async only where there is I/O. Domain crates are synchronous and use rayon for parallel work.
- Keep functions small and names explicit. Prefer a clear loop to a clever iterator chain.
- New dependencies must be Apache-2.0, MIT, BSD or similar. No GPL, AGPL or LGPL. `cargo deny` enforces this.

**SQL** (for the PostgreSQL store, later)

- Lowercase keywords, snake_case names, everything in the `fita` schema.
- Every table that changes over time uses a `valid tstzrange` column and an exclusion constraint, not an `updated_at` overwrite.

**TypeScript (ui/, later)**

- React with function components, TanStack Query for data and TanStack Table for tables.
- The API client is generated from OpenAPI. Do not hand write fetch calls.
- ESLint and Prettier. Every screen works with the keyboard alone.

**Python (python/, later)**

- ruff for lint and format. Type hints on public functions.

## Tests

- Tests live in the `tests/` folder of each crate, one file per behaviour, and use only the public API. Helpers shared by several files go in `tests/common/mod.rs`. Source files hold no tests, not even `#[cfg(test)]` modules. A binary crate such as `fita` is tested through the binary it builds, its public API.
- Normalizers and validators need golden tests (input and expected output in a CSV under `tests/golden/`) and property tests with proptest, for example that normalizing twice equals normalizing once.
- Integration tests that need PostgreSQL are marked `#[ignore]` and run in the CI job `postgres` with a real database. PostgreSQL is needed only for them. To run them locally, load `crates/fita-connect/tests/fixtures/pg/seed.sql` as a superuser on any PostgreSQL 14 or later and point `FITA_TEST_PG_URL` at the reader it creates:

  ```sh
  psql "$ADMIN_URL" -f crates/fita-connect/tests/fixtures/pg/seed.sql
  export FITA_TEST_PG_URL=postgres://fita_reader:lector-de-prueba@127.0.0.1:5432/fita_test
  cargo test --release -p fita-connect --test postgres -- --ignored
  cargo test -p fita --test sources_postgres -- --ignored
  ```
- Speed checks (a million CSV rows, 200,000 `.xlsx` rows) are `#[ignore]` tests too: `cargo test --release -p fita-connect --test delimited --test sheet -- --ignored`.
- Normalization: a million records of ten attributes, the address included, on 8 threads in under 10 seconds, is `cargo test --release -p fita-normalize --test speed -- --ignored`. `cargo bench -p fita-normalize` measures one thread with criterion. Both use the made-up records of `crates/fita-normalize/tests/common/records.rs`.
- A whole run: `cargo bench -p fita-engine --bench run` runs 10,000 made-up records end to end. `crates/fita-engine/tests/threads.rs` checks that one thread and eight give the same files byte for byte. A million records, two sources and the demo rules must take under 60 seconds and 2 GB on an 8-core laptop; measure with `/usr/bin/time -l` (macOS) or `/usr/bin/time -v` (Linux) and `fita run --threads N`.
- Normalization functions have property tests in `crates/fita-normalize/tests/properties.rs` (proptest): normalizing twice changes nothing, any UTF-8 text is fine. `PROPTEST_CASES=20000` runs more cases.
- `cargo publish --workspace --dry-run` reuses the build of a crate it packaged before with the same version, so after changing a crate run it with a clean `CARGO_TARGET_DIR`.
- `fita-match`, `fita-survive` and `fita-expr` must stay above 90% coverage.
- A pull request that touches matching must include the benchmark result before and after. The CI job `bench` runs the `small` dataset of [fita-bench](https://github.com/Fita-data/fita-bench) with the starting rules and fails if pair F1 drops more than half a point from `bench/baseline.json` or if any trap pair (different companies made to look alike) is joined; the nightly `bench-medium` does the same on `medium`. To run it locally, with fita-bench cloned next to fita:

  ```sh
  cargo build --release -p fita
  cd ../fita-bench
  cargo run --release -p fita-bench-run -- run --dataset small --fita ../fita/target/release/fita
  cargo run --release -p fita-bench-run -- check --result results/0.1.0/small.json --baseline ../fita/bench/baseline.json
  ```

  Changing the baseline is a commit of its own, made with `fita-bench baseline --result <small.json> --result <medium.json> --out ../fita/bench/baseline.json`, with the new numbers and the reason in its message.
- `acceptance/perf.sh` runs `fita run` on the `large` dataset (a million records in four sources) and fails above 60 s or 2 GB (`PERF_PROFILE=laptop`) or 150 s or 2.5 GB (`PERF_PROFILE=ci`, the nightly `perf` job): `FITA=target/release/fita FITA_BENCH=../fita-bench acceptance/perf.sh`.

## Acceptance

`acceptance/` has scripts that run a release binary as a user would: the demo, awkward files of your own, PostgreSQL, the MCP server, dbt, determinism and a million records. [acceptance/README.md](../acceptance/README.md) says what each needs; CI runs them all.

## Generated files

Some files are written by a command and checked by a test or a CI job, so they never drift. After a change that affects one, write it again and commit it with the change.

| File | Written by | Checked by |
| --- | --- | --- |
| `crates/*/tests/snapshots/*.txt` (expected output of commands and screens) | `FITA_UPDATE_SNAPSHOTS=1 cargo test -p <crate>`; read the diff before committing | the test that uses it |
| `schemas/0.1/*.schema.json` | `cargo run -p fita -- schema --out schemas/0.1` | `crates/fita-config/tests/schema.rs` |
| `docs/reference/warnings.md` | `FITA_UPDATE_REFERENCE=1 cargo test -p fita-core --test warning_codes` | the same test |
| `completions/*` | `fita completions <shell> > completions/<file>`, as the failing test says | `crates/fita/tests/meta_commands.rs` |
| `THIRD_PARTY.md` | the `cargo about` command at its top | before each release ([RELEASING.md](RELEASING.md)) |
| `docs/assets/logo.svg`, `social-preview.*` | `docs/assets/brand.py` and `resvg`, see its header | by eye |
| `docs/assets/demo.gif` (the README GIF) | `vhs docs/demo.tape` with a release build on `PATH`, see its header | by eye, under 3 MB |

The reference of the documentation site is generated by `scripts/gen-reference.mjs` in [fita-docs](https://github.com/Fita-data/fita-docs) from a fita build and this repository: the commands from `fita docs-cli --out <dir>`, the configuration pages from `schemas/0.1/`, and `docs/reference/warnings.md` and `docs/reference/rule-functions.md` as they are. The table of `rule-functions.md` is written by hand; `cargo test -p fita-expr --test reference` fails when it and the functions of `fita-expr` differ.

What the README shows must work. The CI job `docs-snippets` runs every `sh` block of the README in order with the binary just built, skipping the lines that install fita and the ones with a `postgres://` URL:

```sh
cargo build --release -p fita
FITA=target/release/fita scripts/run-snippets.sh README.md
```

The demo of `fita init --demo` lives twice, in `examples/demo` and `crates/fita/demo`, and a test keeps them equal. Each folder in `examples/` has a README and the CI job `examples` runs it.

## Data rules

- Test data is synthetic. Never commit real company names, tax ids, emails, phones or addresses from any client or system.
- Fixtures that look real must be generated. Use made up names and valid but fictitious tax ids.
- No credentials anywhere. Use `${ENV_VAR}` references and `.env.example` with dummy values.

## Things not to do

- Do not edit a released migration.
- Do not add a dependency from a domain crate to `sqlx`, `axum`, `tokio-postgres` or `reqwest`.
- Do not let the MCP server or a webhook trigger a write to a source.
- Do not log the value of an attribute marked `personal`.
- Do not merge two records with a cannot-link constraint, even if the score is 1.0.
- Do not reuse a retired public id.
- Do not change behaviour and refactor in the same pull request.

## Working on a roadmap item

1. Pick an issue, such as a [good first issue](https://github.com/Fita-data/fita/labels/good%20first%20issue), or open one for an item of [ROADMAP.md](ROADMAP.md) to agree on the approach first.
2. Create a short branch from `main`, for example `nif-check-digit`.
3. Write the test first when the behaviour is clear (validators, parsers, clustering cases).
4. Keep the change focused on that item. If you find something else, open another issue.
5. Update the docs that describe the behaviour you changed.
6. Open a pull request using the template in [CONTRIBUTING.md](../CONTRIBUTING.md).
