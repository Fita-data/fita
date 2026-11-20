//! Command line arguments.

use std::path::PathBuf;

use clap::{ArgGroup, Args, Parser, Subcommand, ValueEnum};
use fita_core::{PairId, RecordKey};

/// Master data management engine.
#[derive(Debug, Parser)]
#[command(
    name = "fita",
    version,
    about = "Master data management engine",
    after_help = "\
Examples:
  fita init my-project --demo
  fita validate --project my-project
  fita run customers --project my-project
  fita review list customers --project my-project
  fita export customers --project my-project --format csv"
)]
pub struct Cli {
    /// Format of the messages printed by the command.
    #[arg(long, global = true, value_enum, default_value_t = Output::Text)]
    pub output: Output,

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
  fita validate --project my-project --output json")]
    Validate(ValidateArgs),

    /// Read, normalize, match and build golden records for one domain.
    #[command(after_help = "\
Examples:
  fita run customers --project my-project
  fita run customers --project my-project --output json

Results are saved under <project>/.fita/.")]
    Run(RunArgs),

    /// List the pairs the rules left for a person, and accept or reject them.
    #[command(after_help = "\
Examples:
  fita review list customers --project my-project
  fita review accept customers 8f13805256f7 --project my-project
  fita review reject customers 8f13805256f7 --project my-project --note \"different branches\"
  fita review accept customers --left billing/7 --right crm/C-12 --project my-project

A pair waits for review when a review rule matched it, or when a merge rule
matched it and a never_merge rule kept it apart. Any two records of the last
run can also be decided by naming them. Decisions are written to
<project>/decisions/<domain>.yaml and win over every rule on the next fita run.")]
    Review(ReviewArgs),

    /// Write the golden records of a domain as CSV or JSON.
    #[command(after_help = "\
Examples:
  fita export customers --project my-project --format csv
  fita export customers --project my-project --format json --out customers.json

Run the domain first with fita run. Without --out the data goes to stdout.")]
    Export(ExportArgs),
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
}

#[derive(Debug, Args)]
pub struct ValidateArgs {
    /// Project folder.
    #[arg(long)]
    pub project: PathBuf,
}

#[derive(Debug, Args)]
pub struct RunArgs {
    /// Domain to run, such as customers.
    pub domain: String,

    /// Project folder.
    #[arg(long)]
    pub project: PathBuf,
}

#[derive(Debug, Args)]
pub struct ReviewArgs {
    #[command(subcommand)]
    pub command: ReviewCommand,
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

    /// Project folder.
    #[arg(long)]
    pub project: PathBuf,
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

    /// Project folder.
    #[arg(long)]
    pub project: PathBuf,

    /// Why, kept with the decision in the decisions file of the domain.
    #[arg(long)]
    pub note: Option<String>,
}

#[derive(Debug, Args)]
pub struct ExportArgs {
    /// Domain to export, such as customers.
    pub domain: String,

    /// Project folder.
    #[arg(long)]
    pub project: PathBuf,

    /// Data format.
    #[arg(long, value_enum)]
    pub format: ExportFormat,

    /// File to write. Without it the data goes to stdout.
    #[arg(long)]
    pub out: Option<PathBuf>,
}

/// Format of exported data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ExportFormat {
    /// One row per golden record, one column per attribute.
    Csv,
    /// Every golden record with members, links and provenance of each value.
    Json,
}
