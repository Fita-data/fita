//! What `fita validate` checks about the sources without reading them:
//! that the environment variables they name are set, and, unless offline,
//! that each one opens and has the columns it maps.

use fita_config::{Connector, Project, Source};
use fita_connect::db::var_names;
use fita_connect::RecordStream;

use super::{open, record_options};

/// A problem with a source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceProblem {
    /// The source.
    pub source: String,
    /// Whether it stops a run; a warning otherwise.
    pub error: bool,
    /// `missing_variable` or `source_unreadable`.
    pub code: &'static str,
    /// What is wrong.
    pub message: String,
}

/// The problems of every source of `project`. `env` gives the value of an
/// environment variable. `offline` neither opens files nor connects, and
/// makes a variable not set a warning, as it may be set where the project
/// runs.
pub fn check_sources(
    project: &Project,
    offline: bool,
    env: impl Fn(&str) -> Option<String>,
) -> Vec<SourceProblem> {
    let mut problems = Vec::new();
    for source in &project.sources {
        let missing: Vec<String> = variables(source)
            .into_iter()
            .filter(|name| env(name).is_none_or(|value| value.is_empty()))
            .collect();
        for name in &missing {
            problems.push(SourceProblem {
                source: source.name.clone(),
                error: !offline,
                code: "missing_variable",
                message: format!(
                    "the environment variable {name} is not set; set it before fita run"
                ),
            });
        }
        if offline || !missing.is_empty() {
            continue;
        }
        if let Err(message) = opens(source) {
            problems.push(SourceProblem {
                source: source.name.clone(),
                error: true,
                code: "source_unreadable",
                message,
            });
        }
    }
    problems
}

fn variables(source: &Source) -> Vec<String> {
    match &source.connector {
        Connector::Postgres { url, .. } => var_names(url),
        _ => Vec::new(),
    }
}

/// Opens `source` without reading its rows: a file is opened and its
/// header read, a database runs the query with `limit 0`. Then checks the
/// columns its key and mapping name.
fn opens(source: &Source) -> Result<(), String> {
    let mut reader = open(source, Some(0)).map_err(|error| error.to_string())?;
    RecordStream::new(
        &source.name,
        reader.as_mut(),
        &record_options(source, Some(0)),
    )
    .map(|_| ())
    .map_err(|error| error.to_string())
}
