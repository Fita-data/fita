# Changelog

All notable changes to Fita are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the crates follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.0] - Unreleased

First public release, on crates.io as `fita` and its library crates.

### Changed

- Warning codes now have a stable `W_` form, such as `W_INVALID_CHECK_DIGIT` for `invalid_check_digit`, in `fita run` and its JSON summary (`warnings_by_code`, `not_valid_by_rule`). The summary also gives up to three examples of each code, `warning_examples`, masked for `personal` attributes. The full list is in `docs/reference/warnings.md`.

- Groups of records sharing a rule's key are now compared up to 5000 records, not 500. A larger group is still reported and left out; set `max_block_size` in `fita.yaml` to change the limit.

- `person_name` values lose the titles that start them (`Sr.`, `Dña.`, `Dr.`, `Mr.`) and `SURNAMES, GIVEN` is written `GIVEN SURNAMES`. Before, they were normalized as plain names. Golden records of person names may change after the first run.
- `email` values keep only the address of `"Ana" <ana@example.com>` and drop a leading `mailto:`.
- The state under `.fita/<domain>/` is now JSON Lines compressed with zstd, with a `state.json` (format version, run number, configuration hash, counts) and the run summary, written all at once. A project run with an earlier version is still read, and the next `fita run` replaces its state. On a project of 150,000 records the folder goes from about 270 MB to 9 MB.
- **Breaking, in the JSON of `fita run --output json`:** `sources` was the number of sources read and is now the list of what was read from each one, `[{name, rows_read, rows_skipped, short_rows, cell_errors, encoding, separator, sheet, header_row, duration_ms}]`. The number is now `source_count`. This is the only incompatible change to a JSON document in this release; every JSON document now starts with `schema_version: 1`.
- The mapping `fita init --from` and `fita sources add` suggest looks a column name up again without words that only say which one it is (`billing`, `shipping`, `fiscal`, `facturacion`…), so `Billing Street`, `shipping_address` and `direccion_fiscal` are addresses. A column named for people (`full_name`) whose values carry a legal form in at least 20 % of rows maps to `legal_name`, as online shops keep companies and self-employed people in one column.
- The starter rules `same_email_and_name` and `same_phone_and_name` compare `legal_name.core` and ask for shared words (`token_set >= 0.6`): an agency that gives its email to its clients made names that only start alike (`HERMANOS …`) join. On the `fita-bench` datasets this keeps every trap pair apart.
- In the demo of `fita init --demo`, the first golden record, `cus_00001`, joins a billing record and a CRM record by tax id, so `fita explain customers cus_00001` shows a link and its conditions.
- CSV files: the encoding and the separator are detected when the source does not set them, values are trimmed, and `NULL`, `N/A` and `-` count as empty. A row with fewer values than columns is filled with empty values and counted; one with more non-empty values is an error.

### Added

- `fita validate` opens each source without reading it (a file and its header, a database with the query and `limit 0`) and checks the columns its key and mapping name; `--offline` skips that. An environment variable a source names that is not set is an error (`missing_variable`), a warning with `--offline`. `${secret:name}` is an error: not supported in 0.1. With `--output json`, errors and warnings are `{file, line, column, code, message}` with a stable code (`unknown_key`, `unsupported_key`, `row_order_ids`, `source_unreadable`…).

- `fita completions bash|zsh|fish|powershell|elvish` prints the shell completion script.
- `fita version` prints the version, commit, build date, target and bundled packs; with `--output json` as `{version, commit, date, target, packs}`.
- `fita docs-cli --out <dir>` (hidden) writes the CLI reference as Markdown for the documentation site: an index with the global options and exit status, one page per command and the error codes.

- `fita mcp` serves the golden records of a project to AI agents over MCP (stdio, read only): `list_domains`, `search_records` (by name, or exactly by tax id, email, phone or IBAN), `get_record`, `get_source_ids`, `find_by_source_id`, `explain`, `list_review_items`, `check_tax_id` (offline, with the pack) and `stats`. `--domain` limits the domains, `--allow-personal` sends personal values unmasked. It loads the project again after each run.

- `fita review <domain>` opens a review screen in the terminal: the pending pairs one at a time, side by side, with the conditions of their rule and the golden records they would join; `a` accepts, `r` rejects, `s` skips, `n` adds a note, `u` undoes, `e` explains, `/` filters, `v` shows normalized values, `m` shows personal values (masked by default), `?` lists the keys. `--order confidence|rule|source`, `--mask-personal=false` and `--rerun`. Outside a terminal it lists the queue.
- Decisions record who took them (`by`), from `git config user.name` or the system user.

- `fita diagnose <domain>` writes a data quality report of the last run: one HTML file with no remote resources (`.fita/<domain>/report.html` or `--out`), in English or Spanish (`--lang`), with findings by severity (`D_DUPLICATES`, `D_PLACEHOLDER_TAX_ID`, `D_SHARED_IDENTIFIER`, `D_CONFLICTS` and others), the overlap between sources, golden record sizes and quality by attribute; `--json` or `--output json` gives the diagnosis as JSON, `--fail-on critical|warning` exits with 3, `--mask-personal` masks personal values and `--open` opens it.

- `fita export --format jsonl|parquet|xlsx|dbt`: jsonl has one golden record per line; parquet one row per golden record and one column per attribute, with `--include members|links|provenance` as files beside it; xlsx the sheets golden, members, review and about; dbt a folder with `<domain>_master`, `<domain>_crossref` and `master_redirect` in Parquet (and CSV with `--csv`) and a README on declaring them. `--mask-personal` masks personal values in every format.
- `ids.jsonl` keeps the run in which each record joined its golden record (`joined`), which the dbt crossref uses as `valid_from`.

- `fita explain <domain> <id>`, `--left/--right` and `--record` explain a golden record, a pair or a record of the last run: where each value comes from, every condition of the rules on the two records of each link, decisions with their note, retired ids, review pairs and `never_merge` rules; `--mask-personal` masks personal values, `--output json` gives the same structured.

- `fita run --fail-on review|warnings|conflicts` exits with status 3 when the run finishes with what was named, for CI; the result is saved all the same.
- `fita run --source NAME` reads only those sources of the domain; the summary lists them in `only_sources` and warns about the ones left out.
- The run summary has `timings_ms` with the time of each phase, and the text output says how long the run took.

- `fita sources add <file|url>` adds a source to a project with the suggested mapping, `--name`, `--domain` (a new name creates the domain with starter rules), `--key`, `--sheet`, `--no-copy` and `--yes`. New attributes are added at the end of the domain's list, keeping its comments and order.
- `fita sources list` shows each source with its domain, kind, origin (without credentials) and what its last run read.
- `fita sources test <name> [--rows N]` reads the first rows of a source and shows its columns, mapping, values, valid values, warnings and examples per attribute, masked for `personal` attributes unless `--show-personal`. It writes nothing.

- `fita init --from <file|url>` makes a source of each file (`.csv`, `.tsv`, `.txt`, `.xlsx`, `.xlsm`, `.xls`, `.ods`) or `postgres://` URL with `?table=` or `?query=`, with the mapping suggested from its column names in six languages and its values. Files are copied into `data/` unless `--no-copy`; a URL with a password is written as `${FITA_<SOURCE>_URL}`. It asks before using the mapping in a terminal, unless `--yes`. `--domain` names the domain and `--name` the project.
- `fita init` writes starter rules in `rules/<domain>.yaml` for the attributes the domain has.

- Survivorship strategies `valid`, the first value a pack validated without warnings, and `longest`, the value with the most characters. `first_non_empty`, always the last resort, can now be written too, and a misspelled strategy gets a suggestion.

- `fita run --threads N` sets the threads a run uses, one per core by default; any number gives the same files. Normalization, comparison and survivorship run in parallel, and a run streams its records instead of holding them all: a million records take about 9 seconds and 1.4 GB with 8 threads, where they took 15 seconds and 4.3 GB.
- `max_block_size` in `fita.yaml` sets the largest group of records sharing a rule's key that is compared pair by pair.

- Golden record ids are stable between runs: each cluster keeps the id of the old golden record it shares most members with, new clusters take the next number, and an id that is no longer used is retired, pointing to the golden record that holds most of its records. The history is in `.fita/<domain>/ids.jsonl` and the run summary counts `ids: {kept, changed, new, merged, split, retired}`. The first run on a project run with an earlier version keeps the ids it had. `fita run --reset-ids` numbers them again from 1 (it asks first in a terminal; `--yes` in scripts).
- Each run keeps the links that joined every golden record and the pairs a `never_merge` rule or a `reject` decision kept apart, in `.fita/<domain>/links.jsonl.zst` and `blocked.jsonl.zst`, for `fita explain`. `fita-expr` gains `Condition::explain`, which tells the value of each side, the measured score and whether a condition holds.

- Sources in spreadsheets (`connector.type: xlsx`, for `.xlsx`, `.xlsm`, `.xls` and `.ods`) and in PostgreSQL, read only (`connector.type: postgres`).
- `fita sources grant` prints the SQL of a read-only PostgreSQL role.
- `mapping` can join columns with `concat`, `key: _row` numbers the rows, and a `country` attribute picks the pack of each record.
- `pad` on `code` attributes restores the leading zeros a spreadsheet dropped.
- Derived attributes, written `<attribute>.<part>` such as `tax_id.kind`: rules, survivorship and export can use them without declaring them. `fita export --include derived` adds them to CSV and JSON.
- `company_name.core` and `company_name.legal_form`, from the legal forms, stopwords and abbreviations of the record's pack: `Ferretería Lunaverde, S.L.` has core `FERRETERIA LUNAVERDE` and legal form `SL`.
- `person_name.given`, `.family` and `.initials`; `email.local`, `.domain` and `.is_free`, from a shared list of free email providers.
- Spanish addresses split into `address.street_type`, `.street`, `.number`, `.rest`, `.postcode` (with the leading zero a spreadsheet dropped), `.city` and `.province`. The value of `address` itself does not change.

### Fixed

- A PostgreSQL source with the default `sslmode=prefer` is read without TLS, with a warning, when the server does not offer TLS. Before, the connection failed.
- When `fita init --from` or `fita sources add` cannot read a PostgreSQL URL, the error names it without its user and password.
- A column named as a postcode, such as `C.P.`, is suggested as `postcode` also when its values lost their leading zero (`8001`), as spreadsheets and ERPs that keep postcodes as numbers write them.
- For a PostgreSQL URL with a password, `fita sources add` shows the URL to export with `<user>:<password>` where they go and its parameters, such as `sslmode`. Before, it showed the URL without them, which did not connect.
