//! Merge rules: candidate pairs from equal() keys, first rule decides,
//! union-find joins.

mod common;

use common::*;
use fita_core::{MatchLink, NormalizedRecord, RecordKey};
use fita_match::cluster;

#[test]
fn groups_records_with_equal_values() {
    let records = vec![
        record("1", &[("tax_id", "B00000001")]),
        record("2", &[("tax_id", "B00000002")]),
        record("3", &[("tax_id", "B00000001")]),
    ];
    let matching = cluster(&records, &[merge("same_tax_id", &["equal(tax_id)"])]);
    assert_eq!(members(&matching.clusters), vec![vec![0, 2], vec![1]]);
    assert_eq!(
        matching.clusters[0].links,
        vec![MatchLink {
            left: RecordKey::new("test", "1"),
            right: RecordKey::new("test", "3"),
            rule: "same_tax_id".into(),
            confidence: 0.9,
        }]
    );
    assert!(matching.clusters[1].links.is_empty());
    assert!(matching.blocked.is_empty());
    assert!(matching.oversized_blocks.is_empty());
}

#[test]
fn empty_values_never_match() {
    let records = vec![
        record("1", &[]),
        record("2", &[]),
        record("3", &[("tax_id", "")]),
    ];
    let matching = cluster(&records, &[merge("same_tax_id", &["equal(tax_id)"])]);
    assert_eq!(members(&matching.clusters), vec![vec![0], vec![1], vec![2]]);
}

#[test]
fn every_condition_of_a_rule_must_hold() {
    let records = vec![
        record("1", &[("tax_id", "A"), ("postcode", "28001")]),
        record("2", &[("tax_id", "A"), ("postcode", "08001")]),
        record("3", &[("tax_id", "A"), ("postcode", "28001")]),
        record("4", &[("tax_id", "A")]),
    ];
    let rules = [merge("r", &["equal(tax_id)", "equal(postcode)"])];
    let matching = cluster(&records, &rules);
    assert_eq!(
        members(&matching.clusters),
        vec![vec![0, 2], vec![1], vec![3]]
    );
}

#[test]
fn rules_chain_transitively() {
    // 1~2 by tax id, 2~3 by email: all three end up together.
    let records = vec![
        record("1", &[("tax_id", "A")]),
        record("2", &[("tax_id", "A"), ("email", "x@example.com")]),
        record("3", &[("email", "x@example.com")]),
        record("4", &[("email", "y@example.com")]),
    ];
    let rules = [
        merge("same_tax_id", &["equal(tax_id)"]),
        merge("same_email", &["equal(email)"]),
    ];
    let matching = cluster(&records, &rules);
    assert_eq!(members(&matching.clusters), vec![vec![0, 1, 2], vec![3]]);
    assert_eq!(
        reasons(&matching.clusters[0]),
        ["same_tax_id", "same_email"]
    );
}

#[test]
fn first_rule_gets_the_credit() {
    let records = vec![
        record("1", &[("tax_id", "A"), ("email", "x@example.com")]),
        record("2", &[("tax_id", "A"), ("email", "x@example.com")]),
    ];
    let rules = [
        merge("same_email", &["equal(email)"]),
        merge("same_tax_id", &["equal(tax_id)"]),
    ];
    let matching = cluster(&records, &rules);
    assert_eq!(reasons(&matching.clusters[0]), ["same_email"]);
}

#[test]
fn a_rule_that_does_not_hold_leaves_the_pair_to_the_next() {
    // Both rules group the pair by name. The first also needs different
    // tax ids, and the records have none, so it does not hold and the
    // second rule decides.
    let records = vec![
        record("1", &[("name", "ACME"), ("email", "x@example.com")]),
        record("2", &[("name", "ACME"), ("email", "x@example.com")]),
    ];
    let rules = [
        merge("same_name", &["equal(name)", "different(tax_id)"]),
        merge("same_name_and_email", &["equal(name)", "equal(email)"]),
    ];
    let matching = cluster(&records, &rules);
    assert_eq!(reasons(&matching.clusters[0]), ["same_name_and_email"]);
}

#[test]
fn different_is_checked_on_every_pair_of_a_group() {
    // All share the tax id. The rule wants different postcodes: 1-3 and 2-3
    // hold, 1-2 does not. Every pair is compared, not only against the first
    // record, so all three end up together through 3.
    let records = vec![
        record("1", &[("tax_id", "A"), ("postcode", "28001")]),
        record("2", &[("tax_id", "A"), ("postcode", "28001")]),
        record("3", &[("tax_id", "A"), ("postcode", "08001")]),
    ];
    let rules = [merge("moved", &["equal(tax_id)", "different(postcode)"])];
    let matching = cluster(&records, &rules);
    assert_eq!(members(&matching.clusters), vec![vec![0, 1, 2]]);
    let pairs: Vec<(&str, &str)> = matching.clusters[0]
        .links
        .iter()
        .map(|l| (l.left.id.as_str(), l.right.id.as_str()))
        .collect();
    assert_eq!(pairs, [("1", "3"), ("2", "3")]);
}

#[test]
fn different_alone_in_a_group_joins_nothing_when_values_are_equal() {
    let records = vec![
        record("1", &[("tax_id", "A"), ("postcode", "28001")]),
        record("2", &[("tax_id", "A"), ("postcode", "28001")]),
    ];
    let rules = [merge("moved", &["equal(tax_id)", "different(postcode)"])];
    let matching = cluster(&records, &rules);
    assert_eq!(members(&matching.clusters), vec![vec![0], vec![1]]);
}

#[test]
fn higher_confidence_links_come_first() {
    let records = vec![
        record("1", &[("email", "x@example.com")]),
        record("2", &[("email", "x@example.com"), ("tax_id", "A")]),
        record("3", &[("tax_id", "A")]),
    ];
    let rules = [
        merge_with("same_email", &["equal(email)"], 0.7),
        merge_with("same_tax_id", &["equal(tax_id)"], 1.0),
    ];
    let matching = cluster(&records, &rules);
    assert_eq!(
        reasons(&matching.clusters[0]),
        ["same_tax_id", "same_email"]
    );
}

#[test]
fn no_rules_means_one_cluster_per_record() {
    let records = vec![
        record("1", &[("tax_id", "A")]),
        record("2", &[("tax_id", "A")]),
    ];
    let matching = cluster(&records, &[]);
    assert_eq!(members(&matching.clusters), vec![vec![0], vec![1]]);
    assert!(
        cluster::<NormalizedRecord>(&[], &[merge("r", &["equal(tax_id)"])])
            .clusters
            .is_empty()
    );
}

#[test]
fn links_are_one_less_than_members() {
    let records: Vec<_> = (0..6)
        .map(|i| record(&i.to_string(), &[("code", "same")]))
        .collect();
    let matching = cluster(&records, &[merge("r", &["equal(code)"])]);
    assert_eq!(matching.clusters.len(), 1);
    assert_eq!(matching.clusters[0].links.len(), 5);
}

#[test]
fn results_do_not_depend_on_hashing() {
    let records: Vec<_> = (0..40)
        .map(|i| {
            record(
                &i.to_string(),
                &[
                    ("code", if i % 3 == 0 { "a" } else { "b" }),
                    ("n", &(i % 5).to_string()),
                ],
            )
        })
        .collect();
    let rules = [
        merge("code_and_n", &["equal(code)", "equal(n)"]),
        merge("n", &["equal(n)", "different(code)"]),
    ];
    let first = cluster(&records, &rules);
    for _ in 0..5 {
        assert_eq!(cluster(&records, &rules), first);
    }
}
