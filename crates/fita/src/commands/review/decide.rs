//! `fita review accept` and `fita review reject`.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{bail, Result};

use crate::failure;
use crate::out::outln;
use crate::ui::Ui;
use fita_config::DecisionFiles;
use fita_core::{Decision, Verdict};
use fita_engine::{ReviewError, ReviewService, ReviewTarget};
use serde::Serialize;

use crate::cli::{Output, ReviewDecideArgs};

#[derive(Serialize)]
struct Report<'a> {
    domain: &'a str,
    id: String,
    left: String,
    right: String,
    verdict: Verdict,
    file: PathBuf,
}

pub(super) fn run(args: &ReviewDecideArgs, verdict: Verdict, ui: &Ui) -> Result<ExitCode> {
    let (dir, project, store) = super::open(ui, &args.domain)?;
    let mut log = DecisionFiles::new(&dir);
    let decided = ReviewService::new(&project, &store)
        .decided_by(crate::author::name(&dir))
        .decide(
            &mut log,
            &args.domain,
            target(args)?,
            verdict,
            args.note.clone(),
        );
    let decision = match decided {
        Ok(decision) => decision,
        Err(ReviewError::UnknownReviewItem { domain, id }) => {
            return Err(failure::usage(
                "unknown_review_item",
                format!(
                    "{domain} has no review item {id}, see `fita review list {domain}{}`",
                    ui.project_flag(&dir)
                ),
            ))
        }
        Err(error) => return Err(error.into()),
    };
    report(args, &decision, ui, &dir)
}

/// The pair the arguments name: an id, or two records. The parser makes
/// sure there is exactly one of the two.
fn target(args: &ReviewDecideArgs) -> Result<ReviewTarget> {
    match (args.id, &args.left, &args.right) {
        (Some(id), None, None) => Ok(ReviewTarget::Item(id)),
        (None, Some(left), Some(right)) => Ok(ReviewTarget::Records(left.clone(), right.clone())),
        _ => bail!("name the pair by its id, or by --left and --right"),
    }
}

fn report(args: &ReviewDecideArgs, decision: &Decision, ui: &Ui, dir: &Path) -> Result<ExitCode> {
    let file = dir.join(fita_config::decisions_file(&args.domain));
    let id = decision.pair.id();
    match ui.output {
        Output::Json => ui.print_json(&Report {
            domain: &args.domain,
            id: id.to_string(),
            left: decision.pair.left().to_string(),
            right: decision.pair.right().to_string(),
            verdict: decision.verdict,
            file,
        })?,
        Output::Text => {
            let done = match decision.verdict {
                Verdict::Accept => "Accepted",
                Verdict::Reject => "Rejected",
            };
            outln!("{done} {id}: {}", decision.pair);
            outln!(
                "Written to {}; run `fita run {}{}` to apply it",
                file.display(),
                args.domain,
                ui.project_flag(dir)
            );
        }
    }
    Ok(ExitCode::SUCCESS)
}
