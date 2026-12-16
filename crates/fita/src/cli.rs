//! Command line arguments.

use std::path::PathBuf;

use clap::{ArgGroup, Args, Parser, Subcommand, ValueEnum};
use fita_core::{PairId, RecordKey};

/// `0.1.0 (<commit> <date>)`, as `fita --version` prints it after the name.
pub const VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    " (",
    env!("FITA_COMMIT"),
    " ",
    env!("FITA_DATE"),
    ")"
);

/// Master data management engine.
#[derive(Debug, Parser)]
#[command(
    name = "fita",
    version = VERSION,
    about = "Master data management engine",
    after_help = "\
Examples:
  fita init my-project --demo
  fita validate --project my-project
  fita run customers --project my-project
  fita review customers --project my-project
  fita diagnose customers --project my-project --open
  fita export customers --project my-project --format csv

Without --project, the current folder is the project if it has a fita.yaml.

Exit status:
  0  success
  1  error while running, such as an unreadable file
  2  invalid use: wrong arguments or an invalid project
  3  finished, but found what --fail-on asked to fail on"
)]
pub struct Cli {
    /// Project folder. Without it, the current folder if it has a fita.yaml.
    #[arg(long, global = true, env = "FITA_PROJECT", value_name = "DIR")]
    pub project: Option<PathBuf>,

    /// Format of the messages printed by the command.
    #[arg(long, global = true, value_enum, default_value_t = Output::Text)]
    pub output: Output,

    /// No progress or informative messages on stderr. Errors still show.
    #[arg(long, short, global = true)]
    pub quiet: bool,

    /// When to use color. NO_COLOR and CLICOLOR_FORCE are respected in auto.
    #[arg(long, global = true, value_enum, default_value_t = ColorChoice::Auto, value_name = "WHEN")]
    pub color: ColorChoice,

    #[command(subcommand)]
    pub command: Command,
}

/// Format of the messages printed by a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Output {
    /// Plain text for people.
    Text,
    /// One JSON document for scripts.
    Json,
}

/// When to use color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ColorChoice {
    /// When the output is a terminal.
    Auto,
    /// Always.
    Always,
    /// Never.
    Never,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Create a new project folder.
    #[command(after_help = "\
Examples:
  fita init my-project            empty project with a customers domain
  fita init my-project --demo     demo project with synthetic data
  fita init my-project --pack es  project with the Spain pack")]
    Init(InitArgs),

    /// Check that a project is valid without running it.
    #[command(after_help = "\
Examples:
  fita validate --project my-project
  fita validate --project my-project --output json
  fita validate --project my-project --offline

Checks every file of the project, then that each source opens and has the
columns it maps: a file is opened and its header read, a database runs the
query with limit 0. Nothing is read whole. --offline skips the sources.")]
    Validate(ValidateArgs),

    /// Read, normalize, match and build golden records for one domain.
    #[command(after_help = "\
Examples:
  fita run customers --project my-project
  fita run customers --project my-project --output json

Results are saved under <project>/.fita/.")]
    Run(RunArgs),

    /// Review the pairs the rules left for a person, one at a time, or
    /// list, accept and reject them.
    #[command(after_help = "\
Examples:
  fita review customers
  fita review customers --order rule --rerun
  fita review list customers --project my-project
  fita review accept customers 8f13805256f7 --project my-project
  fita review reject customers 8f13805256f7 --project my-project --note \"different branches\"
  fita review accept customers --left billing/7 --right crm/C-12 --project my-project

A pair waits for review when a review rule matched it, or when a merge rule
matched it and a never_merge rule kept it apart. Any two records of the last
run can also be decided by naming them. Decisions are written to
<project>/decisions/<domain>.yaml and win over every rule on the next fita run.

fita review <domain> opens the review screen in a terminal: a for same, r for
different, s to skip, ? for every key. Outside a terminal it lists the queue.")]
    Review(ReviewArgs),

    /// Write the golden records of a domain as CSV, JSON, Parquet, Excel or
    /// tables for dbt.
    #[command(after_help = "\
Examples:
  fita export customers --project my-project --format csv
  fita export customers --format json --out customers.json
  fita export customers --format parquet --out customers.parquet --include members
  fita export customers --format xlsx --out customers.xlsx --mask-personal
  fita export customers --format dbt --out fita-tables --csv

Run the domain first with fita run. Without --out, csv, json and jsonl go to
stdout; parquet and xlsx need --out, and for dbt --out is a folder.")]
    Export(ExportArgs),

    /// Explain a golden record, a pair of records or one record, from the
    /// last run.
    #[command(after_help = "\
Examples:
  fita explain customers cus_00012
  fita explain customers --left billing/1000 --right crm/C-1
  fita explain customers --record crm/C-1 --mask-personal

It reads the result of the last run and runs nothing. Each link shows every
condition of its rule on the two records, such as
equal(tax_id): B00001008 = B00001008 ✓.")]
    Explain(ExplainArgs),

    /// Write a data quality report of the last run: duplicates, shared
    /// bank accounts, filler tax ids, empty fields and more.
    #[command(after_help = "\
Examples:
  fita diagnose customers
  fita diagnose customers --open
  fita diagnose customers --mask-personal --out report.html
  fita diagnose customers --fail-on critical --output json

The report is one HTML file that opens without a server or internet. By
default it goes to <project>/.fita/<domain>/report.html. With --output json
the diagnosis goes to stdout instead, as JSON.")]
    Diagnose(DiagnoseArgs),

    /// Serve the golden records of the project to AI agents over MCP
    /// (stdio, read only).
    #[command(after_help = "\
Examples:
  fita mcp --project /path/to/project
  fita mcp --project /path/to/project --domain customers
  claude mcp add fita -- fita mcp --project /path/to/project

The server speaks the Model Context Protocol on stdin and stdout, for clients
such as Claude Desktop, Claude Code or Cursor. Its tools search, read and
explain the last run; none writes. Personal attributes are masked unless
--allow-personal. Logs go to stderr and never hold values.")]
    Mcp(McpArgs),

    /// Work with the sources of a project.
    #[command(after_help = "\
Examples:
  fita sources add crm.xlsx --project my-project
  fita sources list --project my-project
  fita sources test crm --project my-project")]
    Sources(SourcesArgs),

    /// Write the JSON Schema of every kind of project file.
    #[command(
        hide = true,
        after_help = "\
Examples:
  fita schema --out schemas/0.1
  fita schema > schemas.json

Without --out, prints one JSON object with the five schemas."
    )]
    Schema(SchemaArgs),

    /// Print the shell completion script of fita.
    #[command(after_help = "\
Examples:
  fita completions bash > ~/.local/share/bash-completion/completions/fita
  fita completions zsh > \"${fpath[1]}/_fita\"
  fita completions fish > ~/.config/fish/completions/fita.fish
  fita completions powershell >> $PROFILE

Homebrew and the release packages install them already.")]
    Completions(CompletionsArgs),

    /// Print the version of fita, its build and its bundled packs.
    #[command(after_help = "\
Examples:
  fita version
  fita version --output json

The same as fita --version, with the target and the bundled packs.")]
    Version,

    /// Write the reference of every command as Markdown, one file each.
    #[command(
        name = "docs-cli",
        hide = true,
        after_help = "\
Examples:
  fita docs-cli --out ../fita-docs/docs/cli

Writes index.md and one file per command, such as review-list.md."
    )]
    DocsCli(DocsCliArgs),
}

#[derive(Debug, Args)]
pub struct SourcesArgs {
    #[command(subcommand)]
    pub command: SourcesCommand,
}

#[derive(Debug, Subcommand)]
pub enum SourcesCommand {
    /// Print the SQL that creates a read-only database role for fita. fita
    /// does not run it.
    #[command(after_help = "\
Examples:
  fita sources grant --engine postgres --role fita_reader
  fita sources grant --engine postgres --role fita_reader --database erp --table ventas.clientes
  fita sources grant --engine postgres --role fita_reader --schema ventas > grant.sql

Read the SQL, change the password, and run it as a superuser or as the owner
of the tables, such as with psql -f grant.sql. Then give fita the role in the
connection URL of the source, with the password in an environment variable:
url: postgres://fita_reader:${FITA_ERP_PASSWORD}@host/erp")]
    Grant(SourcesGrantArgs),

    /// Add a source from a file or a PostgreSQL URL, with a suggested
    /// mapping.
    #[command(after_help = "\
Examples:
  fita sources add data/clientes_crm.xlsx
  fita sources add exports/proveedores.csv --domain suppliers --key codigo
  fita sources add 'postgres://reader:${FITA_ERP_PASSWORD}@erp.internal/erp?table=ventas.clientes'

The suggestion comes from the column names and the first 1,000 rows. It is
shown and, in a terminal, asked about before anything is written.")]
    Add(SourcesAddArgs),

    /// List the sources of the project, with what their last run read.
    #[command(after_help = "\
Examples:
  fita sources list --project my-project
  fita sources list --project my-project --output json

Origins are shown without credentials.")]
    List(SourcesListArgs),

    /// Read the first rows of a source and show what normalization makes of
    /// them, without writing anything.
    #[command(after_help = "\
Examples:
  fita sources test billing
  fita sources test crm --rows 50 --show-personal")]
    Test(SourcesTestArgs),
}

#[derive(Debug, Args)]
#[command(group(clap::ArgGroup::new("what").required(true).args(["master_id", "left", "record"])))]
pub struct ExplainArgs {
    /// Domain, such as customers.
    pub domain: String,

    /// Golden record id, such as cus_00012.
    pub master_id: Option<String>,

    /// One record of a pair, as source/id.
    #[arg(long, value_name = "SOURCE/ID", requires = "right")]
    pub left: Option<String>,

    /// The other record of the pair, as source/id.
    #[arg(long, value_name = "SOURCE/ID", requires = "left")]
    pub right: Option<String>,

    /// One record, as source/id.
    #[arg(long, value_name = "SOURCE/ID")]
    pub record: Option<String>,

    /// Mask the values of personal attributes, to share the explanation.
    #[arg(long)]
    pub mask_personal: bool,
}

#[derive(Debug, Args)]
pub struct DiagnoseArgs {
    /// Domain, such as customers.
    pub domain: String,

    /// HTML file to write. By default .fita/<domain>/report.html.
    #[arg(long, value_name = "FILE.html")]
    pub out: Option<PathBuf>,

    /// Also write the diagnosis as JSON to this file.
    #[arg(long, value_name = "FILE.json")]
    pub json: Option<PathBuf>,

    /// Open the report in the browser.
    #[arg(long)]
    pub open: bool,

    /// Mask personal values everywhere in the report, to share it.
    #[arg(long)]
    pub mask_personal: bool,

    /// Exit with status 3 when there is a finding of this severity or a
    /// worse one. For data checks in CI.
    #[arg(long, value_enum, value_name = "SEVERITY")]
    pub fail_on: Option<DiagnoseFailOn>,

    /// Language of the report. By default Spanish when LANG starts with
    /// es, else English.
    #[arg(long, value_enum)]
    pub lang: Option<ReportLang>,

    /// Examples kept per finding.
    #[arg(long, value_name = "N", default_value_t = 20, value_parser = clap::value_parser!(u16).range(1..))]
    pub top: u16,
}

/// What `fita diagnose --fail-on` fails on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DiagnoseFailOn {
    /// Critical findings.
    Critical,
    /// Critical findings and warnings.
    Warning,
}

/// Language of the report of `fita diagnose`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ReportLang {
    /// English.
    En,
    /// Spanish.
    Es,
}

#[derive(Debug, Args)]
pub struct SourcesAddArgs {
    /// A file (.csv, .tsv, .txt, .xlsx, .xlsm, .xls, .ods) or a
    /// postgres:// URL with ?table=schema.table or ?query=….
    #[arg(value_name = "FILE|URL")]
    pub from: String,

    /// Name of the source. The file name or table in snake_case when left
    /// out.
    #[arg(long, value_name = "NAME")]
    pub name: Option<String>,

    /// Domain of the source. The only domain when left out; a new name
    /// creates the domain.
    #[arg(long, value_name = "DOMAIN")]
    pub domain: Option<String>,

    /// Column with the id of each record, instead of the suggested one.
    #[arg(long, value_name = "COLUMN")]
    pub key: Option<String>,

    /// Sheet of a workbook to read. The first sheet with data when left
    /// out.
    #[arg(long, value_name = "NAME")]
    pub sheet: Option<String>,

    /// Read the file where it is instead of copying it into data/.
    #[arg(long)]
    pub no_copy: bool,

    /// Use the suggested mapping without asking.
    #[arg(long)]
    pub yes: bool,
}

#[derive(Debug, Args)]
pub struct SourcesListArgs {}

#[derive(Debug, Args)]
pub struct SourcesTestArgs {
    /// Name of the source.
    pub name: String,

    /// Rows to read.
    #[arg(long, value_name = "N", default_value_t = 500, value_parser = clap::value_parser!(u64).range(1..))]
    pub rows: u64,

    /// Show personal values as they are, not masked.
    #[arg(long)]
    pub show_personal: bool,
}

/// Database engines `fita sources grant` writes SQL for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Engine {
    /// PostgreSQL.
    Postgres,
}

#[derive(Debug, Args)]
pub struct SourcesGrantArgs {
    /// Database engine.
    #[arg(long, value_enum)]
    pub engine: Engine,

    /// Name of the role to create, such as fita_reader.
    #[arg(long, value_name = "NAME")]
    pub role: String,

    /// Database the role connects to. Without it, the one the SQL runs in.
    #[arg(long, value_name = "NAME")]
    pub database: Option<String>,

    /// Schema whose tables the role reads, public by default. Repeat it for
    /// several.
    #[arg(long = "schema", value_name = "NAME")]
    pub schemas: Vec<String>,

    /// Table the role reads, as table or schema.table. Repeat it for
    /// several. Without it, every table of the schemas.
    #[arg(long = "table", value_name = "NAME")]
    pub tables: Vec<String>,
}

#[derive(Debug, Args)]
pub struct SchemaArgs {
    /// Folder to write the schemas to, one file per kind of project file.
    #[arg(long, value_name = "DIR")]
    pub out: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct InitArgs {
    /// Folder to create. It must not exist or be empty.
    pub dir: PathBuf,

    /// Fill the project with the demo: a customers domain and two CSV
    /// sources with synthetic data.
    #[arg(long)]
    pub demo: bool,

    /// Country pack to copy into the project and list in fita.yaml, such as
    /// `es`. Repeat it for several. Without it, the only bundled pack is used.
    #[arg(long = "pack", value_name = "NAME")]
    pub packs: Vec<String>,

    /// A file (.csv, .tsv, .txt, .xlsx, .xlsm, .xls, .ods) or a
    /// postgres:// URL with ?table=schema.table or ?query=… to make a
    /// source of, with a suggested mapping. Repeat it for several.
    #[arg(long, value_name = "FILE|URL", conflicts_with = "demo")]
    pub from: Vec<String>,

    /// Domain to create, such as customers or suppliers.
    #[arg(
        long,
        value_name = "NAME",
        default_value = "customers",
        conflicts_with = "demo"
    )]
    pub domain: String,

    /// Name of the project. The folder name when left out.
    #[arg(long, value_name = "PROJECT_NAME", conflicts_with = "demo")]
    pub name: Option<String>,

    /// Use the suggested mapping without asking.
    #[arg(long)]
    pub yes: bool,

    /// Read the files of --from where they are instead of copying them into
    /// data/.
    #[arg(long, requires = "from")]
    pub no_copy: bool,
}

#[derive(Debug, Args)]
pub struct ValidateArgs {
    /// Do not open the sources or connect to databases; a variable not set
    /// is then a warning.
    #[arg(long)]
    pub offline: bool,
}

#[derive(Debug, Args)]
pub struct RunArgs {
    /// Domain to run, such as customers.
    pub domain: String,

    /// Forget the golden record ids of earlier runs and number them again
    /// from 1. Ids kept in other systems stop matching. Asks first in a
    /// terminal.
    #[arg(long)]
    pub reset_ids: bool,

    /// Do not ask before --reset-ids. Needed for it outside a terminal.
    #[arg(long)]
    pub yes: bool,

    /// Threads to use. By default one per core. The result is the same
    /// with any number.
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u16).range(1..))]
    pub threads: Option<u16>,

    /// Exit with status 3 when the run finishes with pairs waiting for
    /// review, warnings, or conflicts between rules. Repeat it for several.
    /// For CI.
    #[arg(long, value_enum, value_name = "WHAT")]
    pub fail_on: Vec<FailOn>,

    /// Read only this source of the domain, to try something out. Repeat it
    /// for several. The result is saved as usual and says what it left out.
    #[arg(long = "source", value_name = "NAME")]
    pub sources: Vec<String>,
}

/// What `fita run --fail-on` fails on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum FailOn {
    /// Pairs waiting for a person in the review queue.
    Review,
    /// Warnings: about the project, the sources or their values.
    Warnings,
    /// Pairs a merge rule matched and a never_merge rule kept apart.
    Conflicts,
}

#[derive(Debug, Args)]
#[command(args_conflicts_with_subcommands = true, subcommand_negates_reqs = true)]
pub struct ReviewArgs {
    #[command(subcommand)]
    pub command: Option<ReviewCommand>,

    /// Domain to review on screen, such as customers.
    #[arg(required = true)]
    pub domain: Option<String>,

    /// Order of the pairs.
    #[arg(long, value_enum, default_value_t = ReviewOrder::Confidence)]
    pub order: ReviewOrder,

    /// Mask personal values; --mask-personal=false shows them from the
    /// start. m switches on screen.
    #[arg(long, default_value_t = true, action = clap::ArgAction::Set, value_name = "BOOL")]
    pub mask_personal: bool,

    /// Run the domain when the session ends, to apply the decisions.
    #[arg(long)]
    pub rerun: bool,
}

/// Order of the pairs in `fita review <domain>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ReviewOrder {
    /// Highest confidence first, then by rule.
    Confidence,
    /// By rule, then highest confidence.
    Rule,
    /// By the sources of the two records.
    Source,
}

#[derive(Debug, Subcommand)]
pub enum ReviewCommand {
    /// List the pairs waiting for review, with the values of both records.
    #[command(after_help = "\
Examples:
  fita review list customers --project my-project
  fita review list customers --project my-project --output json

The list is the review queue of the last fita run, without the pairs decided
since.")]
    List(ReviewListArgs),

    /// Accept a pair: its two records go in the same golden record on the
    /// next run, whatever the rules say.
    #[command(after_help = "\
Examples:
  fita review accept customers 8f13805256f7 --project my-project
  fita review accept customers 8f13805256f7 --project my-project --note \"same company, checked by phone\"
  fita review accept customers --left billing/7 --right crm/C-12 --project my-project

Take the id from fita review list, or name any two records of the last run
with --left and --right, such as a pair a keep_apart rule never sends to
review. The decision is written to <project>/decisions/<domain>.yaml; run the
domain again to apply it.")]
    Accept(ReviewDecideArgs),

    /// Reject a pair: its two records never go in the same golden record,
    /// not even through other records, whatever the rules say.
    #[command(after_help = "\
Examples:
  fita review reject customers 8f13805256f7 --project my-project
  fita review reject customers 8f13805256f7 --project my-project --note \"different branches\"
  fita review reject customers --left billing/7 --right billing/9 --project my-project

Take the id from fita review list, or name any two records of the last run
with --left and --right, such as two records a rule merged that must be
split. The decision is written to <project>/decisions/<domain>.yaml; run the
domain again to apply it.")]
    Reject(ReviewDecideArgs),
}

#[derive(Debug, Args)]
pub struct ReviewListArgs {
    /// Domain whose queue to list, such as customers.
    pub domain: String,
}

/// The pair is named by its id or by its two records, never both.
#[derive(Debug, Args)]
#[command(group(ArgGroup::new("pair").required(true).args(["id", "left"])))]
pub struct ReviewDecideArgs {
    /// Domain of the pair, such as customers.
    pub domain: String,

    /// Id of the pair, as fita review list shows it, such as 8f13805256f7.
    pub id: Option<PairId>,

    /// One record of the pair, written source/id, such as billing/7.
    #[arg(long, requires = "right", value_name = "SOURCE/ID")]
    pub left: Option<RecordKey>,

    /// The other record of the pair, such as crm/C-12.
    #[arg(long, requires = "left", value_name = "SOURCE/ID")]
    pub right: Option<RecordKey>,

    /// Why, kept with the decision in the decisions file of the domain.
    #[arg(long)]
    pub note: Option<String>,
}

#[derive(Debug, Args)]
pub struct ExportArgs {
    /// Domain to export, such as customers.
    pub domain: String,

    /// Data format.
    #[arg(long, value_enum)]
    pub format: ExportFormat,

    /// File to write; a folder for dbt. Without it csv, json and jsonl go
    /// to stdout.
    #[arg(long)]
    pub out: Option<PathBuf>,

    /// Also write these. Repeat it for more. csv, json and jsonl always
    /// have members and links, and json and jsonl provenance; parquet and
    /// xlsx write each one as another file or sheet.
    #[arg(long, value_enum)]
    pub include: Vec<Include>,

    /// Mask the values of personal attributes, such as a***@e***.example,
    /// to share the file.
    #[arg(long)]
    pub mask_personal: bool,

    /// With --format dbt, also write each table as CSV, to load it into a
    /// database.
    #[arg(long)]
    pub csv: bool,
}

/// What `fita export --include` adds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Include {
    /// Derived attributes such as legal_name.core, after the declared ones,
    /// in csv, json and jsonl. parquet, xlsx and dbt always have them.
    Derived,
    /// The source records of each golden record.
    Members,
    /// The links that joined them, with their rule.
    Links,
    /// Where each value comes from and the strategy that chose it.
    Provenance,
}

/// Format of exported data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ExportFormat {
    /// One row per golden record, one column per attribute.
    Csv,
    /// Every golden record with members, links and provenance of each value.
    Json,
    /// Like json, one golden record per line.
    Jsonl,
    /// One row per golden record and one column per attribute, in Parquet.
    Parquet,
    /// An Excel workbook with golden records, members, review and about
    /// sheets.
    Xlsx,
    /// The tables the fita-dbt package reads, in a folder.
    Dbt,
}

#[derive(Debug, Args)]
pub struct McpArgs {
    /// Serve only this domain; repeat it for more. All by default.
    #[arg(long = "domain", value_name = "DOMAIN")]
    pub domains: Vec<String>,

    /// Send values of personal attributes as they are, not masked.
    #[arg(long)]
    pub allow_personal: bool,
}

#[derive(Debug, Args)]
pub struct CompletionsArgs {
    /// Shell to write the completions for.
    #[arg(value_enum)]
    pub shell: clap_complete::Shell,
}

#[derive(Debug, Args)]
pub struct DocsCliArgs {
    /// Folder to write the Markdown files to.
    #[arg(long)]
    pub out: PathBuf,
}
