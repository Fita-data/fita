//! Conflicts: pairs a merge rule matched and a `never_merge` rule kept
//! apart go to review, unless the rule says `on_conflict: keep_apart`.

mod common;

use common::*;
use fita_core::ReviewItem;
use fita_match::cluster;

#[test]
fn a_merge_rule_blocked_by_never_merge_is_a_conflict_to_review() {
    // Same name, so same_name merges them; different refs, so different_ref
    // keeps them apart. never_merge wins for now, and a person decides.
    let records = vec![
        record("A", &[("name", "ACME"), ("ref", "R1")]),
        record("B", &[("name", "ACME"), ("ref", "R2")]),
    ];
    let rules = [
        merge_with("same_name", &["equal(name)"], 0.9),
        never("different_ref", &["different(ref)"]),
    ];
    let matching = cluster(&records, &rules);
    assert_eq!(members(&matching.clusters), vec![vec![0], vec![1]]);
    assert_eq!(matching.blocked.len(), 1);
    assert_eq!(
        matching.review,
        vec![ReviewItem {
            pair: pair(&records, 0, 1),
            rule: "same_name".into(),
            confidence: 0.9,
            never_merge: Some("different_ref".into()),
        }]
    );
}

#[test]
fn a_conflict_blocked_through_a_chain_queues_the_pair_the_rule_matched() {
    // 1~2 by email joins first; 2~3 by phone is blocked because 1 and 3
    // have different tax ids. The pair the phone rule matched is queued.
    let records = vec![
        record("1", &[("tax_id", "A"), ("email", "x@example.com")]),
        record("2", &[("email", "x@example.com"), ("phone", "1")]),
        record("3", &[("tax_id", "B"), ("phone", "1")]),
    ];
    let rules = [
        merge_with("same_email", &["equal(email)"], 0.9),
        merge_with("same_phone", &["equal(phone)"], 0.8),
        never("different_tax_id", &["different(tax_id)"]),
    ];
    let matching = cluster(&records, &rules);
    assert_eq!(members(&matching.clusters), vec![vec![0, 1], vec![2]]);
    assert_eq!(matching.review.len(), 1);
    assert_eq!(matching.review[0].pair, pair(&records, 1, 2));
    assert_eq!(matching.review[0].rule, "same_phone");
    assert_eq!(
        matching.review[0].never_merge.as_deref(),
        Some("different_tax_id")
    );
}

#[test]
fn a_keep_apart_rule_keeps_a_conflict_out_of_the_queue() {
    let records = vec![
        record("A", &[("name", "ACME"), ("tax_id", "X")]),
        record("B", &[("name", "ACME"), ("tax_id", "Y")]),
    ];
    let rules = [
        merge("same_name", &["equal(name)"]),
        never_keep_apart("different_tax_id", &["different(tax_id)"]),
    ];
    let matching = cluster(&records, &rules);
    assert_eq!(members(&matching.clusters), vec![vec![0], vec![1]]);
    // Still counted as kept apart, but nobody is asked.
    assert_eq!(matching.blocked.len(), 1);
    assert!(matching.review.is_empty(), "{:#?}", matching.review);
}

#[test]
fn a_keep_apart_rule_keeps_a_review_pair_out_of_the_queue() {
    let records = vec![
        record("1", &[("postcode", "28001"), ("tax_id", "X")]),
        record("2", &[("postcode", "28001"), ("tax_id", "Y")]),
    ];
    let rules = [
        review("same_postcode", &["equal(postcode)"]),
        never_keep_apart("different_tax_id", &["different(tax_id)"]),
    ];
    assert!(cluster(&records, &rules).review.is_empty());
}

#[test]
fn keep_apart_wins_when_never_merge_rules_disagree() {
    // different_ref alone would send A+B to review, but different_tax_id
    // also holds and says keep them apart: it wins, in either order.
    let records = vec![
        record("A", &[("name", "ACME"), ("ref", "R1"), ("tax_id", "X")]),
        record("B", &[("name", "ACME"), ("ref", "R2"), ("tax_id", "Y")]),
    ];
    let review_first = [
        merge("same_name", &["equal(name)"]),
        never("different_ref", &["different(ref)"]),
        never_keep_apart("different_tax_id", &["different(tax_id)"]),
    ];
    let keep_apart_first = [
        merge("same_name", &["equal(name)"]),
        never_keep_apart("different_tax_id", &["different(tax_id)"]),
        never("different_ref", &["different(ref)"]),
    ];
    for rules in [review_first, keep_apart_first] {
        let matching = cluster(&records, &rules);
        assert_eq!(members(&matching.clusters), vec![vec![0], vec![1]]);
        assert!(matching.review.is_empty(), "{:#?}", matching.review);
    }
}

#[test]
fn keep_apart_through_a_chain_keeps_the_conflict_out_of_the_queue() {
    // 2~3 is blocked by different_ref (review) between 2 and 3, but 1, in
    // 2's group, has a tax id different from 3's: keep_apart holds between
    // the two groups, so nobody is asked.
    let records = vec![
        record("1", &[("email", "x@example.com"), ("tax_id", "X")]),
        record(
            "2",
            &[("email", "x@example.com"), ("phone", "1"), ("ref", "R1")],
        ),
        record("3", &[("phone", "1"), ("ref", "R2"), ("tax_id", "Y")]),
    ];
    let rules = [
        merge_with("same_email", &["equal(email)"], 0.9),
        merge_with("same_phone", &["equal(phone)"], 0.8),
        never("different_ref", &["different(ref)"]),
        never_keep_apart("different_tax_id", &["different(tax_id)"]),
    ];
    let matching = cluster(&records, &rules);
    assert_eq!(members(&matching.clusters), vec![vec![0, 1], vec![2]]);
    assert!(matching.review.is_empty(), "{:#?}", matching.review);
}
