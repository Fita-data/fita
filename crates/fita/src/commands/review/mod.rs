//! `fita review list|accept|reject`. The work is done by
//! [`fita_engine::ReviewService`]; these modules read arguments and print:
//! `list` the queue, `decide` accept and reject, and `table` the values of
//! a pair side by side.

mod decide;
mod list;
mod screen;
mod table;

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use fita_config::Project;
use fita_core::Verdict;
use fita_store::FileStore;

use crate::cli::{ReviewArgs, ReviewCommand};
use crate::ui::Ui;

pub fn run(args: &ReviewArgs, ui: &Ui) -> Result<ExitCode> {
    match &args.command {
        Some(ReviewCommand::List(args)) => list::run(args, ui),
        Some(ReviewCommand::Accept(args)) => decide::run(args, Verdict::Accept, ui),
        Some(ReviewCommand::Reject(args)) => decide::run(args, Verdict::Reject, ui),
        None => screen::run(args, ui),
    }
}

/// The project folder, the project and its store, once `domain` exists and
/// has run.
fn open(ui: &Ui, domain: &str) -> Result<(PathBuf, Project, FileStore)> {
    let dir = ui.project()?;
    let project = fita_config::load(&dir)?;
    super::domain(&project, domain)?;
    let store = FileStore::new(&dir);
    super::ensure_run(ui, &store, &dir, domain, "review queue")?;
    Ok((dir, project, store))
}
