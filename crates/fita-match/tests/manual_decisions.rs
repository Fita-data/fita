//! Manual decisions: an accept joins whatever the rules say, a reject
//! keeps apart whatever the rules say, and either settles a queued pair.

mod common;

use common::*;
use fita_core::{Decision, RecordKey, RecordPair, Verdict};
use fita_match::cluster_with;

#[test]
fn accept_joins_records_no_rule_matches() {
    let records = vec![record("1", &[("name", "A")]), record("2", &[("name", "B")])];
    let decisions = [decide(&records, 0, 1, Verdict::Accept)];
    let matching = cluster_with(&records, &[], &decisions);
    assert_eq!(members(&matching.clusters), vec![vec![0, 1]]);
    assert_eq!(matching.clusters[0].links[0].rule, "manual");
    assert_eq!(matching.clusters[0].links[0].confidence, 1.0);
}

#[test]
fn accept_wins_over_never_merge() {
    let records = vec![
        record("1", &[("tax_id", "A")]),
        record("2", &[("tax_id", "B")]),
    ];
    let rules = [never("different_tax_id", &["different(tax_id)"])];
    let decisions = [decide(&records, 0, 1, Verdict::Accept)];
    let matching = cluster_with(&records, &rules, &decisions);
    assert_eq!(members(&matching.clusters), vec![vec![0, 1]]);
    assert!(matching.blocked.is_empty());
}

#[test]
fn accepting_still_beats_a_keep_apart_rule() {
    let records = vec![
        record("A", &[("tax_id", "X")]),
        record("B", &[("tax_id", "Y")]),
    ];
    let rules = [never_keep_apart("different_tax_id", &["different(tax_id)"])];
    let decisions = [decide(&records, 0, 1, Verdict::Accept)];
    let matching = cluster_with(&records, &rules, &decisions);
    assert_eq!(members(&matching.clusters), vec![vec![0, 1]]);
}

#[test]
fn accepting_a_conflict_beats_never_merge_and_empties_the_queue() {
    let records = vec![
        record("A", &[("name", "ACME"), ("ref", "R1")]),
        record("B", &[("name", "ACME"), ("ref", "R2")]),
    ];
    let rules = [
        merge("same_name", &["equal(name)"]),
        never("different_ref", &["different(ref)"]),
    ];
    let decisions = [decide(&records, 0, 1, Verdict::Accept)];
    let matching = cluster_with(&records, &rules, &decisions);
    assert_eq!(members(&matching.clusters), vec![vec![0, 1]]);
    assert!(matching.review.is_empty());
}

#[test]
fn accept_does_not_appear_as_a_review_item() {
    // A review rule would match 1 and 2, but they were already accepted.
    let records = vec![
        record("1", &[("postcode", "28001")]),
        record("2", &[("postcode", "28001")]),
    ];
    let rules = [review("same_postcode", &["equal(postcode)"])];
    let decisions = [decide(&records, 0, 1, Verdict::Accept)];
    let matching = cluster_with(&records, &rules, &decisions);
    assert_eq!(members(&matching.clusters), vec![vec![0, 1]]);
    assert!(matching.review.is_empty());
}

#[test]
fn reject_blocks_a_rule_with_full_confidence() {
    let records = vec![
        record("1", &[("tax_id", "A")]),
        record("2", &[("tax_id", "A")]),
    ];
    let rules = [merge_with("same_tax_id", &["equal(tax_id)"], 1.0)];
    let decisions = [decide(&records, 0, 1, Verdict::Reject)];
    let matching = cluster_with(&records, &rules, &decisions);
    assert_eq!(members(&matching.clusters), vec![vec![0], vec![1]]);
    assert_eq!(matching.blocked_by_decisions.len(), 1);
    assert_eq!(matching.blocked_by_decisions[0].rule, "same_tax_id");
    assert_eq!(
        matching.blocked_by_decisions[0].rejected,
        pair(&records, 0, 1)
    );
}

#[test]
fn reject_blocks_a_chain_like_never_merge() {
    // 1~2 by name and 2~3 by phone would put 1 and 3 together, but they
    // were manually rejected.
    let records = vec![
        record("1", &[("name", "A"), ("tax_id", "X")]),
        record("2", &[("name", "A"), ("phone", "1")]),
        record("3", &[("phone", "1"), ("tax_id", "Y")]),
    ];
    let rules = [
        merge("same_name", &["equal(name)"]),
        merge("same_phone", &["equal(phone)"]),
    ];
    let decisions = [decide(&records, 0, 2, Verdict::Reject)];
    let matching = cluster_with(&records, &rules, &decisions);
    assert_eq!(members(&matching.clusters), vec![vec![0, 1], vec![2]]);
    assert_eq!(matching.blocked_by_decisions.len(), 1);
    assert_eq!(matching.blocked_by_decisions[0].rule, "same_phone");
    assert_eq!(
        matching.blocked_by_decisions[0].rejected,
        pair(&records, 0, 2)
    );
}

#[test]
fn rejecting_a_conflict_keeps_it_out_of_the_queue() {
    let records = vec![
        record("A", &[("name", "ACME"), ("ref", "R1")]),
        record("B", &[("name", "ACME"), ("ref", "R2")]),
    ];
    let rules = [
        merge("same_name", &["equal(name)"]),
        never("different_ref", &["different(ref)"]),
    ];
    let decisions = [decide(&records, 0, 1, Verdict::Reject)];
    let matching = cluster_with(&records, &rules, &decisions);
    assert_eq!(members(&matching.clusters), vec![vec![0], vec![1]]);
    assert!(matching.review.is_empty());
}

#[test]
fn a_rejection_keeps_a_review_pair_out_of_the_queue() {
    let records = vec![
        record("1", &[("postcode", "28001")]),
        record("2", &[("postcode", "28001")]),
    ];
    let rules = [review("same_postcode", &["equal(postcode)"])];
    let decisions = [decide(&records, 0, 1, Verdict::Reject)];
    let matching = cluster_with(&records, &rules, &decisions);
    assert!(matching.review.is_empty());
}

#[test]
fn stale_decisions_about_records_gone_from_this_run_are_ignored() {
    let records = vec![record("1", &[("name", "A")]), record("2", &[("name", "B")])];
    let ghost = Decision {
        pair: RecordPair::new(RecordKey::new("test", "9"), RecordKey::new("test", "10")).unwrap(),
        verdict: Verdict::Accept,
        rule: None,
        decided_at: None,
        note: None,
        decided_by: None,
    };
    let matching = cluster_with(&records, &[], std::slice::from_ref(&ghost));
    assert_eq!(members(&matching.clusters), vec![vec![0], vec![1]]);
}
