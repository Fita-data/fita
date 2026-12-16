//! `fita sources`: the sources of a project.

mod add;
mod list;
mod test;

use std::process::ExitCode;

use anyhow::Result;
use fita_connect::db::grant::{grant_sql, grant_statements, GrantOptions};

use crate::cli::{Engine, SourcesArgs, SourcesCommand, SourcesGrantArgs};
use crate::failure;
use crate::out::outln;
use crate::ui::Ui;

pub fn run(args: &SourcesArgs, ui: &Ui) -> Result<ExitCode> {
    match &args.command {
        SourcesCommand::Grant(args) => grant(args, ui),
        SourcesCommand::Add(args) => add::run(args, ui),
        SourcesCommand::List(_) => list::run(ui),
        SourcesCommand::Test(args) => test::run(args, ui),
    }
}

/// Prints the SQL of a read-only role. Runs nothing.
fn grant(args: &SourcesGrantArgs, ui: &Ui) -> Result<ExitCode> {
    let Engine::Postgres = args.engine;
    let names = std::iter::once(&args.role)
        .chain(&args.database)
        .chain(&args.schemas)
        .chain(&args.tables);
    for name in names {
        if name.trim().is_empty() || name.split('.').any(|part| part.is_empty()) {
            return Err(failure::usage(
                "invalid_argument",
                format!("{name:?} is not a name; write table or schema.table"),
            ));
        }
    }
    let options = GrantOptions {
        role: args.role.clone(),
        database: args.database.clone(),
        schemas: args.schemas.clone(),
        tables: args.tables.clone(),
    };
    if ui.json() {
        ui.print_json(&serde_json::json!({
            "engine": "postgres",
            "statements": grant_statements(&options),
            "sql": grant_sql(&options),
        }))?;
    } else {
        outln!("{}", grant_sql(&options).trim_end());
    }
    Ok(ExitCode::SUCCESS)
}
