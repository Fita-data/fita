//! The `fita` binary.

mod author;
mod cli;
mod commands;
mod demo;
mod failure;
mod out;
mod ui;

use std::process::ExitCode;

use crate::cli::{Cli, Command};
use crate::ui::Ui;

fn main() -> ExitCode {
    let cli = parse();
    let ui = Ui::new(&cli);
    let result = match &cli.command {
        Command::Init(args) => commands::init::run(args, &ui),
        Command::Validate(args) => commands::validate::run(args, &ui),
        Command::Run(args) => commands::run::run(args, &ui),
        Command::Review(args) => commands::review::run(args, &ui),
        Command::Export(args) => commands::export::run(args, &ui),
        Command::Explain(args) => commands::explain::run(args, &ui),
        Command::Diagnose(args) => commands::diagnose::run(args, &ui),
        Command::Mcp(args) => commands::mcp::run(args, &ui),
        Command::Sources(args) => commands::sources::run(args, &ui),
        Command::Schema(args) => commands::schema::run(args, &ui),
        Command::Completions(args) => commands::completions::run(args),
        Command::Version => commands::version::run(&ui),
        Command::DocsCli(args) => commands::docs_cli::run(args, &ui),
    };
    match result {
        Ok(code) => code,
        Err(error) if out::is_broken_pipe(&error) => ExitCode::SUCCESS,
        Err(error) => {
            let (code, exit) = failure::classify(&error);
            ui.error(code, &error);
            ExitCode::from(exit)
        }
    }
}

/// The arguments, with the color of clap's own messages following `--color`
/// and `NO_COLOR`. Clap exits with 2 on invalid arguments.
fn parse() -> Cli {
    let matches = <Cli as clap::CommandFactory>::command()
        .color(clap_color())
        .get_matches();
    match <Cli as clap::FromArgMatches>::from_arg_matches(&matches) {
        Ok(cli) => cli,
        Err(error) => error.exit(),
    }
}

/// `--color` read before parsing, as clap colors its own help and errors.
fn clap_color() -> clap::ColorChoice {
    let mut args = std::env::args().skip(1);
    let mut choice = None;
    while let Some(arg) = args.next() {
        if let Some(value) = arg.strip_prefix("--color=") {
            choice = Some(value.to_string());
        } else if arg == "--color" {
            choice = args.next();
        }
    }
    match choice.as_deref() {
        Some("always") => clap::ColorChoice::Always,
        Some("never") => clap::ColorChoice::Never,
        _ if std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty()) => {
            clap::ColorChoice::Never
        }
        _ => clap::ColorChoice::Auto,
    }
}
