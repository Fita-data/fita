//! Counts for the run summary: what the rules kept apart, skipped or could
//! not compare (here), and what manual decisions did and the review queue
//! holds (`review`).

mod review;

pub(crate) use review::{decision_summary, review_summary};

use std::collections::BTreeMap;

use fita_config::{MatchRule, RuleAction};
use fita_core::RecordView;
use fita_match::{BlockedLink, OversizedBlock};

use crate::NotValid;

/// Groups too large to compare, counted by the rule whose key they share.
pub(crate) fn oversized_blocks(blocks: &[OversizedBlock]) -> BTreeMap<String, u64> {
    let mut counts: BTreeMap<String, u64> = BTreeMap::new();
    for block in blocks {
        *counts.entry(block.rule.clone()).or_default() += 1;
    }
    counts
}

/// Joins prevented, counted by the `never_merge` rule that prevented them.
pub(crate) fn blocked_links(blocked: &[BlockedLink]) -> BTreeMap<String, u64> {
    let mut counts = BTreeMap::new();
    for link in blocked {
        *counts.entry(link.never_merge.clone()).or_default() += 1;
    }
    counts
}

/// For every rule with `valid(x)`, the values of `x` that are not valid, by
/// warning code. `codes` holds the warning codes of each record by attribute.
pub(crate) fn not_valid_by_rule<R: RecordView>(
    rules: &[MatchRule],
    records: &[R],
    codes: &[BTreeMap<String, Vec<String>>],
) -> BTreeMap<String, NotValid> {
    let mut result: BTreeMap<String, NotValid> = BTreeMap::new();
    for rule in rules {
        for attribute in rule.condition.valid_attributes() {
            for (record, record_codes) in records.iter().zip(codes) {
                if record.value(attribute).is_none() || record.is_valid(attribute) {
                    continue;
                }
                let counts = result
                    .entry(rule.name.clone())
                    .or_insert_with(|| NotValid {
                        never_merge: rule.action == RuleAction::NeverMerge,
                        values: BTreeMap::new(),
                    })
                    .values
                    .entry(attribute.to_string())
                    .or_default();
                match record_codes.get(attribute) {
                    Some(found) if !found.is_empty() => {
                        for code in found {
                            *counts.entry(code.clone()).or_default() += 1;
                        }
                    }
                    _ => {
                        *counts
                            .entry(fita_core::WarningCode::NotChecked.code().to_string())
                            .or_default() += 1
                    }
                }
            }
        }
    }
    result
}
