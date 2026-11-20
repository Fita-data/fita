//! `fita review list|accept|reject`. The work is done by
//! [`fita_engine::ReviewService`]; these modules read arguments and print:
//! `list` the queue, `decide` accept and reject, and `table` the values of
//! a pair side by side.

mod decide;
mod list;
mod table;

use std::path::Path;
use std::process::ExitCode;

use anyhow::{bail, Result};
use fita_config::Project;
use fita_core::Verdict;
use fita_store::FileStore;

use crate::cli::{Output, ReviewArgs, ReviewCommand};

pub fn run(args: &ReviewArgs, output: Output) -> Result<ExitCode> {
    match &args.command {
        ReviewCommand::List(args) => list::run(args, output),
        ReviewCommand::Accept(args) => decide::run(args, Verdict::Accept, output),
        ReviewCommand::Reject(args) => decide::run(args, Verdict::Reject, output),
    }
}

/// The project and its store, once `domain` exists and has run.
fn open(project_dir: &Path, domain: &str) -> Result<(Project, FileStore)> {
    let project = fita_config::load(project_dir)?;
    if project.domain(domain).is_none() {
        bail!("the project has no domain called {domain:?}");
    }
    let store = FileStore::new(project_dir);
    if !store.has_master_records(domain) {
        bail!(
            "no review queue for {domain} yet, run `fita run {domain} --project {}` first",
            project_dir.display()
        );
    }
    Ok((project, store))
}
