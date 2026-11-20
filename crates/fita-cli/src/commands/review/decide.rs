//! `fita review accept` and `fita review reject`.

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{bail, Result};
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

pub(super) fn run(args: &ReviewDecideArgs, verdict: Verdict, output: Output) -> Result<ExitCode> {
    let (project, store) = super::open(&args.project, &args.domain)?;
    let mut log = DecisionFiles::new(&args.project);
    let decided = ReviewService::new(&project, &store).decide(
        &mut log,
        &args.domain,
        target(args)?,
        verdict,
        args.note.clone(),
    );
    let decision = match decided {
        Ok(decision) => decision,
        Err(ReviewError::UnknownReviewItem { domain, id }) => bail!(
            "{domain} has no review item {id}, see `fita review list {domain} --project {}`",
            args.project.display()
        ),
        Err(error) => return Err(error.into()),
    };
    report(args, &decision, output)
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

fn report(args: &ReviewDecideArgs, decision: &Decision, output: Output) -> Result<ExitCode> {
    let file = args.project.join(fita_config::decisions_file(&args.domain));
    let id = decision.pair.id();
    match output {
        Output::Json => super::super::print_json(&Report {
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
            println!("{done} {id}: {}", decision.pair);
            println!(
                "Written to {}; run `fita run {} --project {}` to apply it",
                file.display(),
                args.domain,
                args.project.display()
            );
        }
    }
    Ok(ExitCode::SUCCESS)
}
