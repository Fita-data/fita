//! `review` rules: the pairs they send to the review queue instead of
//! merging, and the order of the queue.

mod common;

use common::*;
use fita_core::ReviewItem;
use fita_match::cluster;

#[test]
fn a_review_rule_sends_a_pair_to_review_instead_of_merging_it() {
    let records = vec![
        record("1", &[("name", "ACME"), ("postcode", "28001")]),
        record("2", &[("name", "ACME INC"), ("postcode", "28001")]),
    ];
    let rules = [review_with(
        "similar_name",
        &["equal(postcode)", "different(name)"],
        0.8,
    )];
    let matching = cluster(&records, &rules);
    assert_eq!(members(&matching.clusters), vec![vec![0], vec![1]]);
    assert_eq!(
        matching.review,
        vec![ReviewItem {
            pair: pair(&records, 0, 1),
            rule: "similar_name".into(),
            confidence: 0.8,
            never_merge: None,
        }]
    );
}

#[test]
fn a_review_rule_never_merges_even_at_full_confidence() {
    let records = vec![
        record("1", &[("tax_id", "A")]),
        record("2", &[("tax_id", "A")]),
    ];
    let rules = [review_with("same_tax_id", &["equal(tax_id)"], 1.0)];
    let matching = cluster(&records, &rules);
    assert_eq!(members(&matching.clusters), vec![vec![0], vec![1]]);
    assert_eq!(matching.review.len(), 1);
}

#[test]
fn a_pair_already_joined_through_a_chain_is_not_queued() {
    // 1 and 3 share a postcode, so a review rule matches them, but 1~2 and
    // 2~3 already put them in the same golden record.
    let records = vec![
        record("1", &[("name", "A"), ("postcode", "28001")]),
        record("2", &[("name", "A"), ("phone", "1")]),
        record("3", &[("phone", "1"), ("postcode", "28001")]),
    ];
    let rules = [
        merge("same_name", &["equal(name)"]),
        merge("same_phone", &["equal(phone)"]),
        review("same_postcode", &["equal(postcode)"]),
    ];
    let matching = cluster(&records, &rules);
    assert_eq!(members(&matching.clusters), vec![vec![0, 1, 2]]);
    assert!(matching.review.is_empty(), "{:#?}", matching.review);
}

#[test]
fn never_merge_does_not_keep_a_review_pair_out_of_the_queue() {
    let records = vec![
        record("1", &[("postcode", "28001"), ("tax_id", "A")]),
        record("2", &[("postcode", "28001"), ("tax_id", "B")]),
    ];
    let rules = [
        review("same_postcode", &["equal(postcode)"]),
        never("different_tax_id", &["different(tax_id)"]),
    ];
    let matching = cluster(&records, &rules);
    assert_eq!(members(&matching.clusters), vec![vec![0], vec![1]]);
    assert_eq!(matching.review.len(), 1);
    assert_eq!(matching.review[0].rule, "same_postcode");
    assert_eq!(matching.review[0].never_merge, None);
    // A review rule never tries to join, so never_merge blocked nothing.
    assert!(matching.blocked.is_empty());
}

#[test]
fn review_items_come_out_highest_confidence_first() {
    let records = vec![
        record("1", &[("postcode", "28001"), ("phone", "1")]),
        record("2", &[("postcode", "28001")]),
        record("3", &[("phone", "1")]),
    ];
    let rules = [
        review_with("same_postcode", &["equal(postcode)"], 0.6),
        review_with("same_phone", &["equal(phone)"], 0.9),
    ];
    let matching = cluster(&records, &rules);
    let confidences: Vec<f64> = matching.review.iter().map(|item| item.confidence).collect();
    assert_eq!(confidences, vec![0.9, 0.6]);
}
