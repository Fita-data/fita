<p align="center">
  <img src="docs/assets/logo.svg" alt="fita" height="64">
</p>

<h3 align="center">Explainable entity resolution and golden records for messy customer and supplier data.<br>One binary, rules in git.</h3>

<p align="center">
  <a href="https://github.com/Fita-data/fita/actions"><img alt="CI" src="https://github.com/Fita-data/fita/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://crates.io/crates/fita"><img alt="crates.io" src="https://img.shields.io/crates/v/fita"></a>
  <a href="LICENSE"><img alt="License" src="https://img.shields.io/badge/license-Apache--2.0-blue"></a>
  <a href="https://fita-data.github.io/fita-docs/"><img alt="Docs" src="https://img.shields.io/badge/docs-fita-243554"></a>
</p>

![fita finding duplicates, reviewing a pair and explaining a golden record](docs/assets/demo.gif)

Your CRM, ERP and billing system each have their own copy of every customer, typed by different people, with different spellings. fita reads them, works out which records are the same company, and builds one **golden record** per company with the source of every value. Every merge comes with a reason. Nothing is merged on a guess you can't see.

```sh
brew install fita-data/tap/fita        # or: curl -LsSf https://github.com/Fita-data/fita/releases/latest/download/fita-installer.sh | sh
fita init demo --demo && cd demo
fita run customers
fita explain customers cus_00001
fita diagnose customers --open
```

## Why fita

- **Explainable.** `fita explain` shows the rule and every condition that joined two records, or exactly why two records were kept apart.
- **Rules in git.** Matching rules, survivorship and manual decisions are YAML files you review in pull requests. Manual decisions always win.
- **Never merges two different tax ids.** Constrained clustering: if A looks like B and B looks like C, but A and C have different valid tax ids, A and C stay apart.
- **Country packs.** Validates and normalizes Spanish NIF/CIF/NIE, IBAN, phones, legal forms (S.L., S.A., S.Coop.) and addresses (Calle, Carrer, Rúa, Kalea). US pack included. More to come.
- **Fast and small.** 1 million records in about 14 s on a laptop. One static binary. No database, no JVM, no Spark, no Python.
- **Read-only.** fita never writes to your sources.
- **Private.** No telemetry. Your data stays on your machine.

## Use your own data

With an Excel export of the ERP and a CSV of the CRM (these two are in [examples/excel-and-csv](examples/excel-and-csv)):

```sh
fita init customers --pack es --from clientes.xlsx   # suggests the mapping and starter rules
cd customers
fita sources add ../crm_export.csv                  # Latin-1, semicolons, Excel: detected
fita sources add "postgres://reader@db/erp?table=public.clientes"
fita run customers
fita review customers                               # review uncertain pairs in the terminal
fita export customers --format xlsx --out golden.xlsx
```

## What you get

| Command | What it does |
|---|---|
| `fita run` | Reads sources, normalizes, matches, clusters and builds golden records. Stable ids across runs. |
| `fita explain` | Why a golden record looks the way it does, or why two records are (not) the same. |
| `fita diagnose` | A one-file HTML data quality report: duplicates, invalid and placeholder tax ids, bank accounts shared by different companies. |
| `fita review` | A terminal UI to accept or reject uncertain pairs. Decisions are saved to git-friendly YAML. |
| `fita export` | CSV, JSON, JSON Lines, Parquet, Excel, and tables for the [fita-dbt](https://github.com/Fita-data/fita-dbt) package. |
| `fita mcp` | A read-only MCP server so Claude and other agents can look up and explain master data. |

## Accuracy

On the public [fita-bench](https://github.com/Fita-data/fita-bench) small dataset (10,000 synthetic Spanish company records, 4 sources, realistic errors), with the starter rules and no manual review:

| | Precision | Recall | F1 | Wrong merges of different companies |
|---|---|---|---|---|
| fita 0.1 | 0.973 | 0.948 | 0.961 | 0 |

Comparison with Splink on the medium dataset and how to reproduce: [fita-bench results](https://github.com/Fita-data/fita-bench/blob/main/docs/RESULTS.md).

## How it works

```
sources ─► normalize (country packs) ─► block ─► rules ─► constrained clusters ─► survivorship ─► golden records
                                                            ▲
                                          never_merge rules + your decisions
```

A rule looks like this:

```yaml
- name: same_tax_id
  when: [equal(tax_id), valid(tax_id)]
  confidence: 1.0
- name: different_tax_id
  when: [different(tax_id), valid(tax_id)]
  action: never_merge
  on_conflict: keep_apart
```

Read more in the [documentation](https://fita-data.github.io/fita-docs/).

## Install

| | |
|---|---|
| Homebrew | `brew install fita-data/tap/fita` |
| macOS / Linux | `curl -LsSf https://github.com/Fita-data/fita/releases/latest/download/fita-installer.sh \| sh` |
| Windows | `powershell -ExecutionPolicy Bypass -c "irm https://github.com/Fita-data/fita/releases/latest/download/fita-installer.ps1 \| iex"` |
| Cargo | `cargo install fita` |
| Docker | `docker run --rm -v "$PWD:/project" ghcr.io/fita-data/fita --help` |

## Roadmap

fita 0.1 is a command-line tool for files and PostgreSQL. Next: an HTTP API and a PostgreSQL working store (0.2), a probabilistic model trained on your decisions, more connectors and country packs (0.3). See [ROADMAP.md](docs/ROADMAP.md) and tell us what you need in [Discussions](https://github.com/Fita-data/fita/discussions).

## Contributing

Issues and pull requests are welcome. Start with a [good first issue](https://github.com/Fita-data/fita/labels/good%20first%20issue) and read [CONTRIBUTING.md](CONTRIBUTING.md). Country packs are a great place to start: see [fita-packs](https://github.com/Fita-data/fita-packs).

## License

Apache License 2.0. fita is built by Gathered.
