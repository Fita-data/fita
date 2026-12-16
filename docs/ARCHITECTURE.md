# Architecture

This describes where fita is going. Sections marked (0.1) describe what exists today; those marked (later) are the design for versions to come, see [ROADMAP.md](ROADMAP.md). Read it before changing anything that crosses a crate boundary.

## Principles (0.1)

1. **One binary.** In 0.1 the `fita` binary is the whole tool. Later the same binary is also the server and the worker, and a small install is one binary plus PostgreSQL.
2. **Nothing irreversible.** Every automatic decision is stored with its reason and can be undone. History is never deleted.
3. **Configuration is code.** Projects are YAML files in git. The UI is just another editor for those files.
4. **Read only by default.** Fita reads sources and never writes to them without an explicit, audited approval.
5. **Measured accuracy.** Matching quality is tested like code. A change that lowers precision on the benchmark does not merge.
6. **Domain code is pure.** Domain crates do not know about HTTP or PostgreSQL. Persistence is injected through traits.

## Crates (0.1)

```
crates/
  fita-core        domain types, ids, errors and the storage traits
  fita-config      loads and validates projects and rules (YAML + JSON Schema)
  fita-expr        the rule expression language, parser and evaluator
  fita-connect     file (CSV, Excel, OpenDocument) and PostgreSQL connectors, read only
  fita-normalize   attribute types, normalizers, validators and pack loading
  fita-match       blocking, deterministic rules, constrained clustering
  fita-survive     survivorship, provenance and golden record assembly
  fita-store       the run state under .fita/, in-memory store for tests
  fita-engine      orchestrates runs, explain, diagnose, lookup and suggestions
  fita-export      writes golden records as Parquet, Excel and the tables dbt reads
  fita-report      the HTML report of fita diagnose
  fita-tui         the review screen of fita review <domain>
  fita-mcp         MCP server for AI agents
  fita             the fita binary and its subcommands
  fita-architecture  tests of the rules below, not published
```

Later versions add `fita-api` (REST API, webhooks, OpenAPI), `fita-auth` (users, sessions, API keys, roles, SSO), `fita-issues` (issue detectors and impact), `fita-fiscal` (tax id checks against AEAT and VIES), `fita-migrate` (migration projects and crossref tables), `fita-relations` (hierarchies), `fita-refdata` (reference data), `fita-writeback` (approved writes to sources) and `fita-notify` (email, Teams, Slack). `fita-connect` will also run connectors that speak the Airbyte protocol, `fita-match` will add Fellegi-Sunter, and `fita-store` will hold PostgreSQL access, migrations and the job queue.

### Dependency rules (0.1)

- `fita-core` depends on nothing else in the workspace.
- Domain crates (`fita-config`, `fita-expr`, `fita-normalize`, `fita-match`, `fita-survive`, `fita-issues`) depend only on `fita-core` and each other. They never import `sqlx`, `axum` or `tokio-postgres`.
- `fita-store` implements the traits from `fita-core`.
- `fita-report` depends only on `fita-core`: it renders the `Diagnosis` of `fita_core::diagnosis`, which `fita-engine` fills.
- `fita-export` depends only on `fita-core` and `fita-config`: it writes tables it is given and reads nothing from the project state.
- `fita-engine` wires domain crates and storage together.
- `fita-tui` is a screen over the engine: it uses `fita-core`, `fita-config`, `fita-expr` and `fita-engine`, and only the top layer uses it.
- `fita-api`, `fita-mcp` and `fita` sit on top. The API and MCP call the same services and share the same permission layer.

If a change needs a domain crate to import a database or HTTP type, the design is wrong. Add a trait to `fita-core` instead.

These rules are tested by `crates/fita-architecture`, which reads the workspace with `cargo metadata` and fails `cargo test` when a crate breaks them. A new crate must be added to a layer in that test and in this list.

## Process roles (later)

`fita serve` starts every role in one process. Large installs start the same binary several times with `--role api`, `--role worker` or `--role scheduler`. All coordination goes through PostgreSQL. There is no external queue.

- **api** serves the REST API, the embedded UI and MCP over HTTP. It never runs heavy jobs. It keeps an in-memory index of blocking keys for the "does this already exist" endpoint and refreshes it with PostgreSQL notifications.
- **worker** takes jobs with `SELECT ... FOR UPDATE SKIP LOCKED`, sends a heartbeat every 15 seconds and saves progress per batch. Jobs are idempotent, so a retry continues where the last attempt stopped.
- **scheduler** creates scheduled jobs. Only one is active at a time, through a PostgreSQL advisory lock.

## Where data lives (0.1)

A project runs locally: `fita run` keeps its results, the review queue included, under `<project>/.fita/<domain>/`: JSON Lines compressed with zstd, a `state.json` with the run number, the configuration hash and the counts, and the run summary. A run writes everything to a `.tmp-<run>/` folder first and renames it into place, `state.json` last; the state of older versions is still read, in `fita-store/src/legacy.rs`, and removed only once the new one is written. A run streams: each source is read a chunk at a time, normalized in parallel, written to the temporary folder and let go, and only a compact copy of each normalized record stays in memory (`fita-engine/src/compact.rs`: the values of a record in one string, attributes as numbers, read through the `RecordView` trait of `fita-core` like a `NormalizedRecord`). Golden records are built a chunk at a time and written as they come. Every parallel step keeps the order of its input, so one thread or many give the same files. `ids.jsonl` keeps every golden record id the domain has given; `fita-engine/src/ids.rs` assigns them, purely, from that history and the clusters of the run, so ids stay the same between runs. Manual decisions are project files, `decisions/<domain>.yaml`, kept in git with the rules. The engine writes decisions through the `DecisionLog` trait of `fita-core`, so the `decision` table will be another implementation of it.

### With a server (later)

PostgreSQL is the system of record. It holds published configuration, source records, normalized records, golden records with history, decisions, issues, the job queue and the audit log.

Heavy matching does not run in PostgreSQL. A run exports the normalized records of a domain to Parquet in a working store (a local folder or an S3 compatible bucket) and processes them with Arrow and DataFusion in memory. Working files are disposable and can always be rebuilt from PostgreSQL.

## A run on the server, step by step (later)

1. Read each source and store raw records in `source_record`.
2. Normalize them into `normalized_record`, including blocking keys.
3. Export the domain to Parquet.
4. Generate candidate pairs with blocking.
5. Score pairs and cluster them.
6. Compute survivorship and write the golden records that changed.
7. Detect issues, refresh the index and notify consumers.

Each step is a job that enqueues the next. An incremental run does the same for changed records and their block neighbours, and only re-clusters the affected components.

## Data model (later)

Everything lives in the `fita` schema. Internal ids are UUID v7. Golden records also have a readable public id made of the domain prefix and a number, such as `cus_00412`.

Membership and values are temporal tables. A change closes the current row and opens a new one, so any golden record can be seen as it was at any date. Two exclusion constraints guarantee in the database that a source record belongs to one golden record at a time and that an attribute has one current value.

```sql
create table fita.master_member (
  master_id        uuid not null references fita.master_record,
  source_record_id uuid not null references fita.source_record,
  rule             text,
  confidence       real,
  decided_by       text not null,          -- engine or a decision id
  valid            tstzrange not null,
  exclude using gist (source_record_id with =, valid with &&)
);
```

This needs the `btree_gist` extension. The full schema lives in `migrations/`. Migrations are plain SQL, applied with sqlx at startup and never edited after a release. The binary refuses to start if the database schema is ahead of it.

Main tables: `domain`, `source`, `source_record`, `normalized_record`, `master_record`, `master_member`, `master_value`, `master_redirect`, `link_constraint`, `review_item`, `decision`, `run`, `source_sync`, `issue`, `fiscal_check`, `crossref`, `job`, `config_revision`, `audit_event`, plus the access tables (`app_user`, `role_binding`, `session`, `consumer`, `api_key`, `webhook_endpoint`, `webhook_delivery`, `consumer_call`).

## Project format (0.1)

```
my-project/
  fita.yaml                 general settings, packs, working store
  domains/customers.yaml    attributes of a domain
  sources/billing.yaml      connector, mapping, schedule and pack of a source
  rules/customers.yaml      blocking, matching and survivorship
  decisions/customers.yaml  manual accept and reject decisions, written by fita review
  packs/es/pack.yaml        the country packs the project was tested with
```

Later, `issues/<domain>.yaml` will hold the active issue detectors and `consumers/*.yaml` the API and MCP consumers.

Config keys, commands and the API are in English. Domain, attribute and rule names are chosen by each user and can be in any language.

```yaml
# rules/customers.yaml
domain: customers
version: 8
rules:
  - name: same_tax_id_and_postcode
    when: [equal(tax_id), equal(postcode)]
    confidence: 1.0
  - name: name_and_street
    when:
      - similarity(legal_name) >= 0.85
      - equal(street)
    confidence: 0.81
    action: review
  - name: different_tax_id
    when: [different(tax_id), valid(tax_id)]
    action: never_merge
    on_conflict: keep_apart
survivorship:
  tax_id: [source(billing), valid]
  email: [source(crm, billing), most_recent]
```

Later, a `blocking:` list will choose the keys pairs are compared on, and a `model:` section will turn on the Fellegi-Sunter model with a merge and a review threshold; in 0.1 the keys come from the rules (see [Matching](#matching-01)) and there is no model.

Rules run in order and the first match decides: a merge rule joins the pair, a review rule sends it to the review queue. A `never_merge` rule wins over merge rules, even if it comes later; when the two disagree on a pair, the pair also goes to review, unless the `never_merge` rule says `on_conflict: keep_apart` (see [Review](#review-01)). Manual decisions win over every rule, `never_merge` included. The rule name `manual` is reserved for the links manual decisions make.

Secrets never appear in project files. Only references such as `${ENV_VAR}` or `${secret:name}`.

### Expression language (0.1)

`fita-expr` parses rule conditions and compiles them to a function over two normalized records. It is deliberately small. No loops, no variables, no access outside the two records, so a rule can never hang the engine or leak data.

Functions: `equal`, `different`, `empty`, `valid`, `similarity`, `jaro_winkler`, `levenshtein`, `token_set`, `prefix`, `suffix`, `contains`, `in_list`; `phonetic` and `distance_km` come later. A list means AND. Later, `any: [...]` will mean OR. Errors are reported with line and column.

Each function compares the two records on one attribute, without regard to upper and lower case, so `Madrid` and `MADRID` are the same city; stored values keep their case. A project that prefers otherwise sets `case_sensitive: true` in `fita.yaml`, and one attribute can choose for itself in its domain, as `{ name: product_code, type: code, case_sensitive: true }`. The choice only matters for types whose values keep their case (`text`, `code`, `address`); setting it on an attribute of another type, whose values are normalized to one case, gives a warning. `equal(x)` holds when both have a value and the values are the same, `different(x)` when both have a value and they are not, and `empty(x)` when at least one has no value, so exactly one of the three holds for any pair. `valid(x)` holds when both values were checked by a pack validator without any warning; a value with a warning, such as a wrong check digit or a placeholder, is not valid, and neither is a value no validator checks. `valid` on an attribute whose type no pack of the project validates is an error when the project loads.

Loading checks what a rule means, not only how it is written. It is an error when two conditions of a rule can never hold together (`equal(x)` with `different(x)`, or `empty(x)` with any other condition on `x`). It warns about a condition written twice or already required by another one (`equal(x)` with `prefix(x, 4)`), `equal`, `prefix` or `suffix` on an attribute a pack validates without `valid(x)` (placeholder ids would match), a merge rule with `different(x)` and `valid(x)` (the shape of a `never_merge` rule), a `never_merge` rule without `different` (it would keep apart records that agree), `confidence` on a `never_merge` rule (it is not used), and a merge rule listed after a less confident one (a pair both match takes the first rule's lower confidence). Misspelled functions and attributes get a suggestion. Warnings are shown with errors, as a warning can explain an error. `different` and `empty` in a merge rule only filter pairs: a chain of links can still join the records, and only a `never_merge` rule keeps records apart.

`prefix(x, n)` and `suffix(x, n)` hold when both values start, or end, with the same `n` characters, counted as characters, not bytes. A value shorter than `n` is used whole, so two identical short values still match, as they do when `prefix(x, n)` is a blocking key; `equal(x)` therefore implies them. Like `equal`, they give the matcher a key, so a merge rule needs an `equal`, `prefix` or `suffix` condition to find the pairs to compare.

`contains(x, 'text')` holds when both values contain the text as whole words, so `'SL'` is found in `INVENTADOS SL` but not in `SLOVAK`, and `in_list(x, a, b)` when both values are in the list, kept as written so `08001` keeps its leading zero. Functions that give a number are compared with one and, like every other function, are false when either value is missing: `jaro_winkler(x)` scores spellings from 0 to 1, `token_set(x)` is the share of the words of the value with fewer words that the other has (1 when all of them are there, in any order), `levenshtein(x)` counts single character edits (lower is closer), and `similarity(x)` uses the measure that fits the type: the higher of Jaro-Winkler and token set for names and addresses, Jaro-Winkler for text, codes and emails, and none for tax ids, phones, IBANs, BICs, amounts and dates, which are only compared exactly. Loading rejects a comparison that can never hold, such as `similarity(x) >= 85` (with the hint to write 0.85), and comparisons that contradict each other or `equal(x)`, and warns about one that always holds (`>= 0`) or compares a distance like a score (`levenshtein(x) >= 0.9`). A `never_merge` rule needs a condition that equal values fail: `different(x)` or a low score such as `similarity(x) < 0.5`. `phonetic` and `distance_km` are not supported yet; `distance_km` needs coordinates, which come with geocoding.

Inside a flow list a quote can only wrap a whole entry, so `[contains(name, 'X')]` is invalid YAML; the error says to write such a condition on its own `- ` line or to leave the text unquoted.

Decided for what is still to come: each branch of `any: [...]` brings its own candidate pairs.

Errors point at the file, line and column, and start with the condition they are about, as `rules/customers.yaml:4:18: rule "r": "equal(emial)": attribute "emial" does not exist, did you mean "email"?`. When the column in the file is not known, for example in a text with escapes, the message gives the column inside the condition instead. Messages about a whole rule point at its first line, and all messages are listed in file order.

Inside a flow list (`[...]`) YAML splits at every comma, so `[in_list(postcode, 08001, 28001)]` reaches Fita as three pieces, and YAML reads `08001` as the number 8001. Pieces that are all text are joined back silently, as in `[source(crm, billing)]`. A call with a piece YAML read as a number, a boolean or null is rebuilt from the file exactly as written, with a warning that shows the line quoted so YAML keeps it whole. A call with a list or map inside is an error. A condition on its own `- ` line, or in quotes, is never split.

## Ingestion (later)

In 0.1, `fita-connect` reads CSV and other delimited files, Excel and OpenDocument sheets and PostgreSQL, read only, a chunk at a time, and nothing is stored but the run state. The rest of this section is the design for the server.

Connectors speak the Airbyte protocol (`spec`, `check`, `discover`, `read`, with `RECORD` and `STATE` messages on stdout). Fita runs community connector images unchanged with Docker, Podman or a Kubernetes Job. Database and file connectors are compiled into the binary.

- The last `STATE` is committed only after every previous record is in PostgreSQL.
- Full loads compare a hash of each record and mark missing ones with `deleted_at`. Nothing is deleted.
- Incremental loads use a cursor column or the source change capture. A weekly full load reconciles deletes.
- Writes go in batches of 5,000 with `COPY` and `INSERT ... ON CONFLICT (source_id, external_id)`.
- A removed mapped column puts the source in `failing` instead of silently emptying an attribute.

| Database | Driver |
| --- | --- |
| PostgreSQL | `tokio-postgres` |
| Oracle | `oracle` (Instant Client) |
| SQL Server, Azure SQL | `tiberius` |
| MySQL, MariaDB | `mysql_async` |
| IBM Db2, IBM i, SAP HANA, others | `odbc-api` |

## Normalization (0.1)

Normalization is a pure function. Same input, same output, plus warnings per value (for example a tax id with a wrong check digit). Types in v0.1 are `tax_id`, `company_name`, `person_name`, `address`, `phone`, `email`, `iban`, `bic` (SWIFT code), `amount`, `date`, `code` and `text`. Some types produce derived attributes, for example `address` produces `street`, `number`, `postcode`, `city` and `province`.

A value that a pack validator checked without any warning is marked valid on its normalized record, which is what `valid(x)` in rules reads. A warning never changes the value and never stops a run. Values with warnings are stored as they are, so they still match and can be reviewed. A warning has a stable `code` and a message that never repeats the value, so it is safe for `personal` attributes. `fita run` reports how many values got each code (`warnings_by_code` in `--output json`). The codes come from the packs, see `fita-packs`. A warning about a value of another country, such as a German IBAN in a project with the Spain pack, also names the country, and `fita run` counts those values by country and attribute (`foreign_countries`), so it shows which packs a project is missing.

`fita-normalize` only holds generic rules: uppercase, accents, separators, whitespace, digits. Phones keep their digits and a `+` written before them, the international marker of E.164, so packs can tell `+34 600 000 001` from `600 000 001`. IBANs use the ISO 13616 electronic format (`IBAN es21 2100…` becomes `ES212100…`) and BICs ISO 9362 with `XXX` for a BIC that names no branch, so `CAIXESBB` equals `CAIXESBBXXX`. Everything specific to a country lives in packs (see the `fita-packs` repository): prefixes, dictionaries and functions such as check digit validators. Pack functions are Rust in `fita-packs`, linked into the binary through the `fita-pack` crate for now. Later they run as WebAssembly in wasmtime with no network, no disk and limits on memory and time.

### Packs (0.1)

`fita.yaml` lists the packs of a project as `name@version`, such as `es@0.1`. Each one is read from `<project>/packs/<name>/pack.yaml` with the `fita-pack` crate, so the project keeps the exact pack it was tested with in git. `fita init` writes that list and copies the packs bundled in `fita-pack` into the project: the only one by default, or the ones named with `--pack es`; it refuses packs that cannot be used together. Without `--demo` it also writes `rules/<domain>.yaml` with starter rules for the attributes the domain has, each with a comment that says what it does. With `--from <file|url>` it reads up to 1,000 rows of each source and `fita_engine::suggest` proposes the mapping: each column name is looked up in `crates/fita-engine/data/column_synonyms.csv` (Spanish, Catalan, English, Portuguese, French and German), and the values are checked with the packs, which confirm the name, correct it or rule the column out. The first source makes the domain; the next ones map to its attributes. If anything fails, or the user turns the mapping down, `init` takes back what it wrote. `fita sources add` does the same for one more source of an existing project; when the source brings attributes the domain lacks, it adds them by editing the lines of the domain file, so its comments and order stay. `fita sources test` reads the first rows of a source and normalizes them as a run would (`fita_engine::test_source`), writing nothing. `fita validate` loads the project, whose files are read into the same types their JSON Schema is generated from, with unknown keys refused, so a file that loads matches its schema; every problem has a stable code (`fita_config::Issue::CODES`). Then `fita_engine::check_sources` opens each source as a run would, with `limit 0` for a database, and builds its record stream, which checks the columns of the key and the mapping; `--offline` skips it. `fita explain` reads the result of the last run, never runs again, and checks each condition of the current rules on the records with `Condition::explain` of `fita-expr`, a separate path from evaluation so runs do not pay for it (`fita_engine::Explainer`). `fita export` writes csv, json and jsonl itself; parquet, xlsx and the dbt tables (`<domain>_master`, `<domain>_crossref`, `master_redirect`) go through `fita-export`, which builds typed tables from the golden records and the id history (`ids.jsonl` keeps the run each member joined in, for `valid_from`) and writes them with `parquet`/`arrow` and `rust_xlsxwriter`. `fita diagnose` reads the last run with `fita_engine::diagnose::load`, which normalizes the source records again because the warnings of each value are not stored, and `diagnose` checks them purely (duplicates within a source, filler and wrong tax ids, identifiers shared by different companies, conflicting tax ids, empty attributes used in rules, and more). `fita-report` renders the result with an `askama` template compiled into the binary: one HTML file with the CSS, the SVG charts and the Sora font inside, readable without JavaScript. A copy of a bundled pack gives no warning about the extensions the engine ignores, as the user did not write it; an edited copy does. `packs: []` means no packs.

A project without a `packs` key still loads while one pack is bundled, with a warning to list it. With several bundled packs it is an error that lists them, because each pack is a country and Fita does not guess one. The pack version pins its data (`pack.yaml` and dictionaries); its functions are compiled into the binary until packs run as WebAssembly, so a pack's version goes up whenever its functions change behaviour.

Loading checks that the pack matches the requested version, that its `fita` range includes this engine, that every function it names exists, and that no two packs extend the same attribute type. Each problem is reported against the file to fix, before any record is read. Extensions the engine cannot run yet (`company_name`, `address`, and `phone` without functions) give a warning and are ignored.

`fita-normalize` runs packs through `PackSet` and knows no function by name. `tax_id`, `phone`, `iban`, `bic`, `amount` and `date` can name a normalizer and a validator; the Spain pack writes phones in E.164 with `es_phone`, so the same phone matches in any format, and warns about numbers of other countries. It also checks Spanish IBANs and BICs against a register of Spanish banks compiled into the pack; accounts and banks of other countries only get a warning. Amounts are written as `1234.50 EUR` with a money pattern every pack shares; amounts in other currencies keep their currency and only get a warning, as they are never converted. Dates are written in ISO 8601 (`2024-03-12`) with a date pattern every pack shares; each pack says the order of its numeric dates and its month names, so `12/03/2024` is the 12th of March in a Spanish source and the 3rd of December in a US one, while `03/25/2024` or `March 12, 2024` say how they are written and reach the US pack from any source. `fita-config` passes it every function of `fita-packs` (`pack_functions`). For each value the order is: generic normalization, then the pack's prefixes, then its normalizer (for example restoring the leading zeros of an old id), then its validator.

#### Several countries

A project can list several packs that extend the same attribute type, such as `packs: [es@0.1, us@0.1]`. For each type, the first listed pack that extends it is the home pack: it normalizes every value first and keeps the values that do not say their country, such as `600 000 001` or `1.234,56`. A pack can name a `claim` for a type, a function that tells whether a value says it is of its country, such as a phone that starts with `+1` and a US area code, or an amount in `$` or `USD`. Claims see the value after the home pack's normalizer, so `001 212 555 0123` is already `+12125550123`. The first other pack whose claim takes a value normalizes and validates it; only values that no listed pack takes get `W_FOREIGN_COUNTRY` or `W_FOREIGN_CURRENCY`, so that warning keeps pointing at the packs a project is missing.

Packs give their warnings with the shared codes of `fita-pack-api`, such as `invalid_check_digit`. Fita shows every warning with its stable code in the `W_` form, from `WarningCode` in `fita-core`, which also holds what each one means; `docs/reference/warnings.md` is generated from it, and a test fails when the two differ. A pack code Fita does not know yet gets the same form, `W_` and the code in capitals. The run summary counts each code and keeps its first three values as examples, masked for `personal` attributes.

The home pack can also be chosen per source, for records that come from one country: `pack: us` in `sources/crm.yaml` makes the US pack the home of that source's values, while values that say their country still go to the pack that claims them. A pack that is not first, has no claim and is the pack of no source never runs for that type, which gives a warning. `fita run` reports how many values each pack checked (`values_by_pack`).

An attribute that requires kinds can name kinds of any of its packs; each pack is given the kinds it reports, so a value of a pack that knows none of them gets `unexpected_kind`.

A validator knows several kinds of value, one strategy each (the Spain pack stacks `dni`, `nie`, `klm` and `cif` for tax ids), and reports the kind it recognised. An attribute can accept only some kinds with `kinds`, so the same validator serves every domain:

```yaml
# domains/suppliers.yaml
attributes:
  - { name: tax_id, type: tax_id, kinds: [cif] }
```

The engine passes those kinds to the validator, which then checks only with those strategies: a value of another kind keeps its value and gets `unexpected_kind`, without the checks of its own kind. Without `kinds` every strategy is tried. Kinds are checked against the validator when the project loads, so a typo or a type no pack validates is an error in the domain file. The engine never interprets kind names.

## Matching (0.1)

1. **Blocking.** Only records sharing a blocking key are compared. Each block is expanded into its pairs, compared in parallel and let go, so the pairs are never all in memory; a pair that an earlier rule's block also holds is compared there only. Blocks over `max_block_size` records (5000 unless `fita.yaml` sets it) are not expanded, they are reported and left to the next blocking rule. Until blocking is configurable, the `equal`, `prefix` and `suffix` conditions of each merge or review rule are its blocking key, so such a rule needs at least one; `fita run` counts the blocks that were too large per rule (`oversized_blocks`).
2. **Comparison (later).** Each pair gets a comparison vector with a level per field (exact, very close, close, different, empty). Cut points depend on the attribute type. Tax ids and phones only allow exact, different or empty.
3. **Decision.** Deterministic rules decide. Later, the Fellegi-Sunter model decides the pairs no rule decides. `u` is estimated from random pairs, `m` with EM, and re-estimated from manual decisions once there are about 200. Parameters are stored with every run so any decision can be explained.
4. **Clustering.** Union-find over edges sorted by weight, skipping any union that would join two records with a cannot-link constraint (a `never_merge` rule, two valid and different tax ids, or a manual rejection). Manually accepted pairs go first as infinite weight edges, and no constraint stops them. A constraint is checked between every record of the two groups a union would join, so a chain of links never joins two records it keeps apart. Each kind of constraint is an implementation of one trait in `fita-match`, so adding one does not change clustering. Once every group is final, the pairs for a person go to the review queue, see [Review](#review-01). `fita run` counts the unions it prevented (`blocked_links`, and `decisions.blocked_links` for rejections) and the links each rule made (`links_by_rule`, with `manual` for accepted pairs), and the CSV export lists, for each golden record, which rule joined each pair of its members.

**Stable ids.** Each new cluster inherits the id of the previous golden record it shares most members with. On a split the largest part keeps the id. On a merge the oldest id survives and the other goes to `master_redirect`. Retired ids are never reused.

**Accuracy (later).** Each run holds out 20% of manual decisions, compares the engine against them and stores precision and recall in `run`. If precision drops more than two points, the run waits for confirmation before publishing.

## Review (0.1)

Some pairs need a person. A run puts two kinds of pairs in the review queue of the domain:

- pairs a rule with `action: review` matched. They are never merged by the rule, whatever its confidence, which only orders the queue.
- conflicts: pairs a merge rule matched that a `never_merge` rule kept apart. The `never_merge` rule wins until a person decides, and `fita run` warns about each conflict with both rule names.

A `never_merge` rule that states a fact, such as two valid and different tax ids, says `on_conflict: keep_apart`: it keeps its pairs apart without asking anyone, and when it holds between two golden records it also keeps out of the queue the pairs other rules disagree about, review rules included. `on_conflict: review` is the default, and `on_conflict` on any other rule is a warning.

A pair also stays out of the queue when its records end up in the same golden record through other links, or when a person rejected it. The queue has one item per pair of records, highest confidence first, and each item has a short id that never changes for the same two records, a hash of their keys such as `8f13805256f7`, as golden record ids change between runs. Each run rebuilds the queue.

```sh
fita review customers --project p                           # the review screen, one pair at a time
fita review list customers --project p                      # each pair, why it is there, and both records side by side
fita review accept customers 8f13805256f7 --project p --note "same company"
fita review reject customers --left billing/7 --right crm/C-12 --project p
```

`accept` and `reject` take the id of a queued pair, or any two records of the last run with `--left` and `--right`: a pair a `keep_apart` rule never queues, or two records a rule merged that must be split. A decision goes to `decisions/<domain>.yaml` at once, in git with the rules, and the next run applies it ahead of every rule:

```yaml
# decisions/customers.yaml
domain: customers
decisions:
  - left: "billing/7"
    right: "crm/C-12"
    verdict: accept          # or reject
    rule: "name_and_street"  # the rule that queued the pair, if any
    at: "2026-03-05T12:00:00Z"
    by: "Ana Ejemplo"        # git config user.name, else the system user
    note: "same company"
```

`fita review <domain>` in a terminal opens the review screen of `fita-tui`, built with `ratatui`: the pending pairs one at a time, highest confidence first (`--order rule|source` to change it), the two records side by side with equal values in green and different ones highlighted, the conditions of the rule on them, and the golden records accepting would join, with a warning when they are large. `a` accepts, `r` rejects, `s` skips, `n` adds a note, `u` undoes, `e` shows the whole `fita explain` of the pair, `/` filters, `v` switches between values as read and normalized, `m` shows personal values, which are masked by default, and `?` lists the keys. Each decision goes through `ReviewService` as `accept` and `reject` do, at once; one that would contradict others is refused with the reason, and nothing is written. If another program changed the decisions file during the session, it is read again before the next decision. `ReviewSession` holds the state and turns keys into actions with no terminal, so it is tested key by key, and the screens are tested as text with the `TestBackend` of `ratatui`. Outside a terminal, or with `--output json`, `fita review <domain>` is `fita review list`. `--rerun` runs the domain when the session ends.

An accepted pair is joined first, as an infinite weight edge, even against a `never_merge` rule. A rejected pair is a cannot-link constraint like a `never_merge` rule, checked between whole groups, so no chain of links joins its records again. Decisions are only added, never changed: a pair is decided once; only `u` on the review screen takes back a decision of the same session. Decisions must agree with each other: a rejected pair cannot end up in one golden record through accepted ones. Loading reports every decision that breaks these rules, at its line, and `fita review` refuses a decision that would. A decision about a record the run did not read, such as one deleted from its source, is kept and counted as stale (`decisions.stale`), and applies again if the record comes back.

`fita run` reports the queue in `review` (items, by rule, and conflicts by merge rule and `never_merge` rule) and what decisions did in `decisions` (applied, stale, links kept apart). Priority by impact, claims and recomputing at once after a decision are still to come.

## Survivorship (0.1)

Strategies per attribute, applied in order until one gives a value: `source(a, b, ...)` priority, `most_recent`, `most_frequent`, `valid` (the first member whose value a pack validated without warnings), `longest` (the most characters; ties go to the first member) and `first_non_empty`, which is also the last resort. `all` for multi value attributes and `pinned` for values fixed by a person are planned and skipped with a warning. Every value stores the source record it came from and the strategy that chose it.

## API (later)

All routes live under `/v1`. Bearer API keys for applications, secure session cookies for the UI. Cursor pagination, errors in RFC 9457 format, rate limits per key, OpenAPI generated with utoipa at `/v1/openapi.json`. The UI uses only the public API.

`POST /v1/{domain}/match` answers "does this already exist" in under 100 ms using the in-memory blocking index and the same rules and model as the engine.

Webhooks are signed with HMAC-SHA256 in a `Fita-Signature` header, delivered at least once with exponential retries for 24 hours.

## MCP (0.1)

The MCP server (`fita-mcp`, built on `rmcp`, the official Rust SDK) runs with `fita mcp --project <dir>` over stdio, for clients such as Claude Desktop, Claude Code or Cursor. Its tools only read the last run: `list_domains`, `search_records`, `get_record`, `get_source_ids`, `find_by_source_id`, `explain`, `list_review_items`, `check_tax_id` and `stats`. Each answers with a summary as text and the same as `structuredContent` (`schema_version: 1`), at most 100 results, 20 by default. `search_records` looks up a query that is a valid tax id, IBAN or phone, or an email, exactly by its normalized value, and compares anything else with the name cores by trigram similarity (`fita_engine::Lookup`, built in memory per domain on first use). The server loads the project at start and again when a `state.json` changes, checked on every call. Values of `personal` attributes are masked unless `--allow-personal`; stdout carries only the protocol, and stderr only the tool, its time and how many results it gave. `fita-mcp` keeps the tools apart from the protocol (`Tools`), so they are tested without it. Tools that write, such as `propose_correction`, which would always land in the review queue, come later.

## Security (later, except where marked 0.1)

- TLS required except in local development mode.
- Passwords with Argon2id. API keys are 256 random bits, shown once, stored as a hash.
- Four base roles per domain (admin, rule editor, reviewer, reader). Checks run in one shared layer used by API, MCP and UI.
- (0.1) Attributes marked `personal: true` never appear in logs, metrics or traces, and are masked in reports, exports that ask for it and MCP.
- `audit_event` is append only and hash chained. `fita audit verify` detects tampering.
- `fita erase` removes or anonymizes a person across every table and cache.
- (0.1) Dependencies checked with cargo-deny and cargo-audit on every pull request.
