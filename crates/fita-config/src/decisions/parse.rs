//! One entry of a decisions file, as written, into a decision.

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use fita_core::{Decision, PairError, RecordKey, RecordPair, Verdict};

use crate::raw::RawDecision;

/// Folder of the decisions files in a project.
pub(crate) const DECISIONS_DIR: &str = "decisions";

/// Path of the decisions file of `domain`, relative to the project folder:
/// `decisions/<domain>.yaml`.
pub fn decisions_file(domain: &str) -> PathBuf {
    PathBuf::from(DECISIONS_DIR).join(format!("{domain}.yaml"))
}

/// The decision an entry describes, or every problem found in it.
pub(crate) fn parse_decision(raw: &RawDecision) -> Result<Decision, Vec<String>> {
    let mut problems = Vec::new();
    let left = keep(record("left", &raw.left), &mut problems);
    let right = keep(record("right", &raw.right), &mut problems);
    let verdict = keep(verdict(&raw.verdict), &mut problems);
    let decided_at = match raw.at.as_deref().map(at) {
        Some(parsed) => keep(parsed, &mut problems),
        None => None,
    };
    let (Some(left), Some(right), Some(verdict)) = (left, right, verdict) else {
        return Err(problems);
    };
    if !problems.is_empty() {
        return Err(problems);
    }
    let pair = RecordPair::new(left, right)
        .map_err(|PairError::SameRecord(key)| vec![format!("left and right are both {key}")])?;
    Ok(Decision {
        pair,
        verdict,
        rule: raw.rule.clone(),
        decided_at,
        note: raw.note.clone(),
    })
}

/// The value, or `None` after adding its problem to `problems`.
fn keep<T>(parsed: Result<T, String>, problems: &mut Vec<String>) -> Option<T> {
    parsed.map_err(|problem| problems.push(problem)).ok()
}

fn record(field: &str, text: &str) -> Result<RecordKey, String> {
    text.parse()
        .map_err(|_| format!("{field} {text:?} must be written source/id, such as crm/C-1"))
}

fn verdict(text: &str) -> Result<Verdict, String> {
    match text {
        "accept" => Ok(Verdict::Accept),
        "reject" => Ok(Verdict::Reject),
        other => Err(format!("unknown verdict {other:?}, use accept or reject")),
    }
}

fn at(text: &str) -> Result<DateTime<Utc>, String> {
    DateTime::parse_from_rfc3339(text)
        .map(|at| at.with_timezone(&Utc))
        .map_err(|error| format!("at {text:?} is not a valid date and time: {error}"))
}
