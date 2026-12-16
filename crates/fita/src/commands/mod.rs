//! One module per subcommand. Each `run` returns the exit code or an error
//! that `main` prints with its code.

pub mod completions;
pub mod diagnose;
pub mod docs_cli;
pub mod explain;
pub mod export;
pub mod init;
pub mod mcp;
mod new_source;
pub mod review;
pub mod run;
pub mod schema;
pub mod sources;
pub mod validate;
pub mod version;

use std::path::Path;

use anyhow::Result;
use fita_config::{Domain, Project};
use fita_store::FileStore;

use crate::failure;
use crate::ui::Ui;

/// The domain called `name`, or an error that lists the domains there are.
fn domain<'a>(project: &'a Project, name: &str) -> Result<&'a Domain> {
    project.domain(name).ok_or_else(|| {
        let names: Vec<&str> = project.domains.iter().map(|d| d.name.as_str()).collect();
        failure::usage(
            "unknown_domain",
            format!(
                "the project has no domain called {name:?}; its domains are: {}",
                names.join(", ")
            ),
        )
    })
}

/// Fails with `not_run_yet` if `domain` has no results yet. `what` is what
/// the command needed, such as "golden records".
fn ensure_run(ui: &Ui, store: &FileStore, dir: &Path, domain: &str, what: &str) -> Result<()> {
    if store.has_master_records(domain) {
        return Ok(());
    }
    Err(failure::runtime(
        "not_run_yet",
        format!(
            "no {what} for {domain} yet, run `fita run {domain}{}` first",
            ui.project_flag(dir)
        ),
    ))
}
