//! `fita review list`: the pairs waiting for review, as text for people or
//! JSON for scripts.

use std::collections::BTreeMap;
use std::process::ExitCode;

use anyhow::Result;
use fita_config::Domain;
use fita_core::Store;
use fita_engine::{PendingReview, ReviewService};
use serde::Serialize;

use super::table::{self, DIFFERENT};
use crate::cli::{Output, ReviewListArgs};
use crate::out::outln;
use crate::ui::Ui;

#[derive(Serialize)]
struct Report<'a> {
    domain: &'a str,
    pending: Vec<PendingJson<'a>>,
    /// Pairs of the last run's queue decided since: the next run applies
    /// them.
    decided_since_last_run: usize,
}

#[derive(Serialize)]
struct PendingJson<'a> {
    id: String,
    left: String,
    right: String,
    rule: &'a str,
    confidence: f64,
    never_merge: Option<&'a str>,
    left_values: Option<&'a BTreeMap<String, String>>,
    right_values: Option<&'a BTreeMap<String, String>>,
}

impl<'a> From<&'a PendingReview> for PendingJson<'a> {
    fn from(pending: &'a PendingReview) -> Self {
        Self {
            id: pending.item.id().to_string(),
            left: pending.item.pair.left().to_string(),
            right: pending.item.pair.right().to_string(),
            rule: &pending.item.rule,
            confidence: pending.item.confidence,
            never_merge: pending.item.never_merge.as_deref(),
            left_values: pending.left.as_ref().map(|record| &record.values),
            right_values: pending.right.as_ref().map(|record| &record.values),
        }
    }
}

pub(super) fn run(args: &ReviewListArgs, ui: &Ui) -> Result<ExitCode> {
    let (dir, project, store) = super::open(ui, &args.domain)?;
    let pending = ReviewService::new(&project, &store).pending(&args.domain)?;
    let decided = store
        .review_items(&args.domain)?
        .len()
        .saturating_sub(pending.len());
    match (ui.output, project.domain(&args.domain)) {
        (Output::Json, _) => ui.print_json(&Report {
            domain: &args.domain,
            pending: pending.iter().map(PendingJson::from).collect(),
            decided_since_last_run: decided,
        })?,
        // `open` checked that the domain exists.
        (Output::Text, Some(domain)) => print(domain, &ui.project_flag(&dir), &pending, decided),
        (Output::Text, None) => {}
    }
    Ok(ExitCode::SUCCESS)
}

fn print(domain: &Domain, project: &str, pending: &[PendingReview], decided: usize) {
    let name = &domain.name;
    if pending.is_empty() {
        outln!("No pairs of {name} waiting for review");
    } else {
        outln!(
            "{} pair(s) of {name} waiting for review, highest confidence first:",
            pending.len()
        );
        for review in pending {
            outln!();
            print_pair(domain, review);
        }
        outln!();
        outln!("{DIFFERENT} marks values that differ. Decide with:");
        outln!("  fita review accept {name} <id>{project}");
        outln!("  fita review reject {name} <id>{project}");
    }
    if decided > 0 {
        outln!(
            "{decided} pair(s) decided since the last run; `fita run {name}{project}` applies them"
        );
    }
}

/// One pair: its id and records, why it is here, and both records' values.
fn print_pair(domain: &Domain, review: &PendingReview) {
    let item = &review.item;
    outln!("{}  {}", item.id(), item.pair);
    match &item.never_merge {
        Some(never_merge) => outln!(
            "  rule {:?} (confidence {}) merges them, but never_merge rule {never_merge:?} keeps them apart",
            item.rule, item.confidence
        ),
        None => outln!(
            "  rule {:?} (confidence {}) sent them to review",
            item.rule, item.confidence
        ),
    }
    match (&review.left, &review.right) {
        (Some(left), Some(right)) => {
            for line in table::lines(domain, left, right) {
                outln!("{line}");
            }
        }
        _ => outln!("  (a record of this pair was not in the last run)"),
    }
}
