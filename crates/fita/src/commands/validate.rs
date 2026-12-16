//! `fita validate`: every file of the project, and that each source opens,
//! without running anything.

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use fita_config::{Issue, LoadError, Project};
use fita_engine::check_sources;
use serde::Serialize;

use crate::cli::{Output, ValidateArgs};
use crate::failure::{self, CODES, EXIT_USAGE};
use crate::out::outln;
use crate::ui::Ui;

#[derive(Serialize)]
struct Report {
    valid: bool,
    domains: usize,
    sources: usize,
    errors: Vec<Problem>,
    warnings: Vec<Problem>,
}

/// One error or warning, where it is and what kind it is.
#[derive(Serialize)]
struct Problem {
    file: PathBuf,
    line: Option<usize>,
    column: Option<usize>,
    code: &'static str,
    message: String,
}

impl From<&Issue> for Problem {
    fn from(issue: &Issue) -> Self {
        Self {
            file: issue.path.clone(),
            line: issue.line,
            column: issue.column,
            code: issue.code,
            message: issue.message.clone(),
        }
    }
}

impl Problem {
    fn text(&self) -> String {
        let mut place = self.file.display().to_string();
        if let Some(line) = self.line {
            place.push_str(&format!(":{line}"));
            if let Some(column) = self.column {
                place.push_str(&format!(":{column}"));
            }
        }
        format!("{place}: {}", self.message)
    }
}

pub fn run(args: &ValidateArgs, ui: &Ui) -> Result<ExitCode> {
    let dir = ui.project()?;
    let loaded = fita_config::load(&dir);
    let (project, mut errors, mut warnings) = match loaded {
        Ok(project) => {
            let warnings: Vec<Problem> = project.warnings.iter().map(Problem::from).collect();
            (Some(project), Vec::new(), warnings)
        }
        // In text, an invalid project is the error of the command, with
        // every problem in it, as for any other command.
        Err(error @ LoadError::Invalid { .. }) if ui.output == Output::Text => {
            return Err(error.into())
        }
        Err(LoadError::Invalid { errors, warnings }) => (
            None,
            errors.iter().map(Problem::from).collect(),
            warnings.iter().map(Problem::from).collect(),
        ),
        Err(error) => return Err(error.into()),
    };
    if let Some(project) = &project {
        let (source_errors, source_warnings) = sources(project, args.offline);
        errors.extend(source_errors);
        warnings.extend(source_warnings);
    }
    let report = Report {
        valid: errors.is_empty(),
        domains: project.as_ref().map_or(0, |p| p.domains.len()),
        sources: project.as_ref().map_or(0, |p| p.sources.len()),
        errors,
        warnings,
    };
    // A project that does not load is a usage error; otherwise the code of
    // the first problem with a source says it.
    let exit = match (&project, report.errors.first()) {
        (_, None) => None,
        (None, Some(_)) => Some(("invalid_config", EXIT_USAGE)),
        (Some(_), Some(first)) => Some((
            first.code,
            CODES
                .iter()
                .find(|(code, _, _)| *code == first.code)
                .map_or(EXIT_USAGE, |(_, exit, _)| *exit),
        )),
    };
    if ui.output == Output::Json {
        ui.print_json(&report)?;
        return Ok(exit.map_or(ExitCode::SUCCESS, |(_, status)| ExitCode::from(status)));
    }
    for warning in &report.warnings {
        outln!("{}", ui.warning(warning.text()));
    }
    let Some(project) = project else {
        // Only JSON gets here without a project.
        return Ok(ExitCode::from(EXIT_USAGE));
    };
    if let Some((code, status)) = exit {
        let lines: Vec<String> = report.errors.iter().map(Problem::text).collect();
        let message = format!(
            "{} problem(s) with the sources of {}:\n{}",
            lines.len(),
            project.name,
            lines.join("\n")
        );
        return Err(if status == EXIT_USAGE {
            failure::usage(code, message)
        } else {
            failure::runtime(code, message)
        });
    }
    let checked = if args.offline {
        ", sources not opened (--offline)"
    } else {
        ", every source opens"
    };
    outln!(
        "Project {} is valid: {} domain(s), {} source(s){checked}",
        project.name,
        report.domains,
        report.sources
    );
    Ok(ExitCode::SUCCESS)
}

/// The problems of the sources, as errors and warnings.
fn sources(project: &Project, offline: bool) -> (Vec<Problem>, Vec<Problem>) {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    for problem in check_sources(project, offline, |name| std::env::var(name).ok()) {
        let file = project
            .sources
            .iter()
            .find(|source| source.name == problem.source)
            .map(|source| source.file.clone())
            .unwrap_or_else(|| PathBuf::from("sources"));
        let found = Problem {
            file,
            line: None,
            column: None,
            code: problem.code,
            message: format!("source {}: {}", problem.source, problem.message),
        };
        if problem.error {
            errors.push(found);
        } else {
            warnings.push(found);
        }
    }
    (errors, warnings)
}
