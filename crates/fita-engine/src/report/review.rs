//! The decisions and review sections of the run summary.

use std::collections::{BTreeMap, HashSet};

use fita_core::{Decision, NormalizedRecord, RecordKey, ReviewItem};
use fita_match::Matching;

use crate::{DecisionSummary, ReviewSummary};

/// What `decisions` did in a run that read `records` and matched them into
/// `matching`. A decision about a record the run did not read is stale.
pub(crate) fn decision_summary(
    decisions: &[Decision],
    records: &[NormalizedRecord],
    matching: &Matching,
) -> DecisionSummary {
    let read: HashSet<&RecordKey> = records.iter().map(|record| &record.key).collect();
    let stale = decisions
        .iter()
        .filter(|decision| {
            !read.contains(decision.pair.left()) || !read.contains(decision.pair.right())
        })
        .count();
    DecisionSummary {
        applied: decisions.len() - stale,
        stale,
        blocked_links: matching.blocked_by_decisions.len(),
    }
}

/// The review queue `items`, counted by rule and by conflict.
pub(crate) fn review_summary(items: &[ReviewItem]) -> ReviewSummary {
    let mut by_rule: BTreeMap<String, u64> = BTreeMap::new();
    let mut conflicts: BTreeMap<String, BTreeMap<String, u64>> = BTreeMap::new();
    for item in items {
        *by_rule.entry(item.rule.clone()).or_default() += 1;
        if let Some(never_merge) = &item.never_merge {
            *conflicts
                .entry(item.rule.clone())
                .or_default()
                .entry(never_merge.clone())
                .or_default() += 1;
        }
    }
    ReviewSummary {
        items: items.len(),
        by_rule,
        conflicts,
    }
}
