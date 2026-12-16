//! `fita completions <shell>`: the completion script of a shell.

use std::process::ExitCode;

use anyhow::Result;
use clap::CommandFactory;

use crate::cli::{Cli, CompletionsArgs};
use crate::out::Stdout;

pub fn run(args: &CompletionsArgs) -> Result<ExitCode> {
    clap_complete::generate(args.shell, &mut Cli::command(), "fita", &mut Stdout);
    Ok(ExitCode::SUCCESS)
}
