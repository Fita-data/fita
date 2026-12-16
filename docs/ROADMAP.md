# Roadmap

fita 0.1 is a command-line tool: one binary that reads files and PostgreSQL tables, finds the records that are the same company or person, and builds golden records you can explain, review and export. This page says what works today and what comes next. There are no dates: a version is out when it is ready. Tell us what you need in [Discussions](https://github.com/Fita-data/fita/discussions).

## What works today (0.1)

**Sources**
- CSV and other delimited files, with the encoding (UTF-8, Windows-1252, Latin-1) and the separator detected.
- Excel and OpenDocument sheets (`.xlsx`, `.xlsm`, `.xls`, `.ods`), with the sheet and header row chosen.
- PostgreSQL tables, views and queries, read only, with TLS. `fita sources grant` prints the SQL for a read-only role.
- `fita init --from` and `fita sources add` suggest the mapping of each column and starter rules.

**Normalization**
- Attribute types `tax_id`, `company_name`, `person_name`, `address`, `phone`, `email`, `iban`, `bic`, `amount`, `date`, `code` and `text`.
- Country packs for Spain (`es`: NIF, NIE and CIF check digits, legal forms, street types in Spanish, Catalan, Galician and Basque, postcodes and provinces, phones, IBAN) and the United States (`us`: phones, amounts and dates).
- Derived parts such as `legal_name.core`, `legal_name.legal_form`, `address.postcode` and `email.domain`, usable in rules.

**Matching and golden records**
- Rules in YAML with 12 functions (`equal`, `different`, `empty`, `valid`, `prefix`, `suffix`, `contains`, `in_list`, `similarity`, `jaro_winkler`, `token_set`, `levenshtein`), confidence, `review` and `never_merge`.
- Constrained clustering: two records with different valid tax ids are never in the same golden record, even through a chain of links.
- Survivorship per attribute (`source`, `valid`, `most_recent`, `most_frequent`, `longest`, `first_non_empty`), with the source of every value.
- Stable golden record ids across runs, with redirections when two are joined.
- 1 million records in about 14 s and 1.5 GB on a laptop.

**Working with the result**
- `fita explain`: why a golden record has each value, why two records are (or are not) the same.
- `fita review`: a terminal screen to accept or reject uncertain pairs; decisions are YAML in git and always win.
- `fita diagnose`: a one-file HTML report on duplicates, invalid and placeholder tax ids, shared bank accounts and empty fields, and the same as JSON.
- `fita export`: CSV, JSON, JSON Lines, Parquet, Excel and the tables of [fita-dbt](https://github.com/Fita-data/fita-dbt).
- `fita mcp`: a read-only MCP server over stdio for Claude and other agents, with personal values masked.
- `fita validate`, `fita sources test`, `fita completions` and JSON output with `schema_version` for scripts.

**Quality**
- [fita-bench](https://github.com/Fita-data/fita-bench): synthetic data, a scorer and a comparison with Splink. Every pull request is checked against it.
- Binaries for macOS, Linux and Windows, Homebrew, shell and PowerShell installers, a Docker image and crates.io.

## 0.2: a server

- An HTTP API to look up, match and explain records from other applications.
- PostgreSQL as the working store, so several people and processes share one state.
- Incremental runs that only read what changed.
- History of every golden record over time.

## 0.3: smarter matching, more sources

- A probabilistic model (Fellegi-Sunter) trained on your review decisions, next to the rules.
- Configurable blocking, `any: [...]` in rules, phonetic and distance comparisons.
- Connectors for MySQL, SQL Server and Oracle.
- More country packs. Portugal, France and Germany are the first candidates; see [fita-packs](https://github.com/Fita-data/fita-packs) to help.

## Later

- A web interface for review and data quality, with login and roles.
- Tax id checks against public registries (AEAT, VIES).
- Webhooks and a Python SDK.
- Change capture from databases and any source of the Airbyte catalog.

What is listed under a version can move. What is not in "What works today" does not exist yet, whatever an older document says.
