//! Helpers shared by the test files of this crate. Synthetic data only.

#![allow(dead_code)]

use std::collections::BTreeMap;

use fita_config::{MatchRule, OnConflict, RuleAction};
use fita_core::{Decision, NormalizedRecord, RecordKey, RecordPair, Verdict};
use fita_expr::{CaseSensitive, Expr};
use fita_match::Cluster;

pub fn record(id: &str, values: &[(&str, &str)]) -> NormalizedRecord {
    checked(id, values, &[])
}

/// A record where the attributes in `valid` passed their validator.
pub fn checked(id: &str, values: &[(&str, &str)], valid: &[&str]) -> NormalizedRecord {
    NormalizedRecord {
        key: RecordKey::new("test", id),
        values: values
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect::<BTreeMap<_, _>>(),
        modified_at: None,
        valid: valid.iter().map(|a| a.to_string()).collect(),
    }
}

fn rule(name: &str, conditions: &[&str], confidence: f64, action: RuleAction) -> MatchRule {
    let conditions = conditions
        .iter()
        .map(|text| {
            let condition =
                fita_expr::parse(text, |_| true).unwrap_or_else(|error| panic!("{text}: {error}"));
            Expr::Condition(condition)
        })
        .collect();
    MatchRule {
        name: name.into(),
        condition: Expr::All(conditions),
        confidence,
        action,
        on_conflict: OnConflict::Review,
        case_sensitive: CaseSensitive::default(),
    }
}

/// A merge rule with confidence 0.9.
pub fn merge(name: &str, conditions: &[&str]) -> MatchRule {
    rule(name, conditions, 0.9, RuleAction::Merge)
}

/// A merge rule with the given confidence.
pub fn merge_with(name: &str, conditions: &[&str], confidence: f64) -> MatchRule {
    rule(name, conditions, confidence, RuleAction::Merge)
}

/// A never_merge rule whose conflicts go to review.
pub fn never(name: &str, conditions: &[&str]) -> MatchRule {
    rule(name, conditions, 1.0, RuleAction::NeverMerge)
}

/// A never_merge rule with `on_conflict: keep_apart`.
pub fn never_keep_apart(name: &str, conditions: &[&str]) -> MatchRule {
    MatchRule {
        on_conflict: OnConflict::KeepApart,
        ..never(name, conditions)
    }
}

/// A review rule with the given confidence.
pub fn review_with(name: &str, conditions: &[&str], confidence: f64) -> MatchRule {
    rule(name, conditions, confidence, RuleAction::Review)
}

/// A review rule with confidence 0.8.
pub fn review(name: &str, conditions: &[&str]) -> MatchRule {
    review_with(name, conditions, 0.8)
}

/// The pair of `left` and `right`, the two records at those positions.
pub fn pair(records: &[NormalizedRecord], left: usize, right: usize) -> RecordPair {
    RecordPair::new(records[left].key.clone(), records[right].key.clone()).unwrap()
}

/// A manual decision about the pair of `left` and `right`.
pub fn decide(
    records: &[NormalizedRecord],
    left: usize,
    right: usize,
    verdict: Verdict,
) -> Decision {
    Decision {
        pair: pair(records, left, right),
        verdict,
        rule: None,
        decided_at: None,
        note: None,
        decided_by: None,
    }
}

pub fn members(clusters: &[Cluster]) -> Vec<Vec<usize>> {
    clusters.iter().map(|c| c.members.clone()).collect()
}

pub fn reasons(cluster: &Cluster) -> Vec<&str> {
    cluster.links.iter().map(|l| l.rule.as_str()).collect()
}
