//! never_merge rules: cannot-link constraints checked between whole groups.

mod common;

use common::*;
use fita_core::RecordKey;
use fita_match::{cluster, BlockedLink};

#[test]
fn keeps_a_pair_apart() {
    let records = vec![
        record("1", &[("name", "ACME"), ("tax_id", "A")]),
        record("2", &[("name", "ACME"), ("tax_id", "B")]),
    ];
    let rules = [
        merge("same_name", &["equal(name)"]),
        never("different_tax_id", &["different(tax_id)"]),
    ];
    let matching = cluster(&records, &rules);
    assert_eq!(members(&matching.clusters), vec![vec![0], vec![1]]);
    assert_eq!(
        matching.blocked,
        vec![BlockedLink {
            left: RecordKey::new("test", "1"),
            right: RecordKey::new("test", "2"),
            rule: "same_name".into(),
            never_merge: "different_tax_id".into(),
        }]
    );
}

#[test]
fn wins_even_when_written_after_the_merge_rule() {
    let records = vec![
        record("1", &[("name", "ACME"), ("tax_id", "A")]),
        record("2", &[("name", "ACME"), ("tax_id", "B")]),
    ];
    let before = [
        never("different_tax_id", &["different(tax_id)"]),
        merge("same_name", &["equal(name)"]),
    ];
    let after = [
        merge("same_name", &["equal(name)"]),
        never("different_tax_id", &["different(tax_id)"]),
    ];
    assert_eq!(cluster(&records, &before), cluster(&records, &after));
}

#[test]
fn a_chain_cannot_join_what_never_merge_keeps_apart() {
    // 1~2 by email and 2~3 by phone would put 1 and 3 together, but their
    // tax ids differ. 2 has no tax id, so it may join either side.
    let records = vec![
        record("1", &[("tax_id", "A"), ("email", "x@example.com")]),
        record(
            "2",
            &[("email", "x@example.com"), ("phone", "+34600000001")],
        ),
        record("3", &[("tax_id", "B"), ("phone", "+34600000001")]),
    ];
    let rules = [
        merge("same_email", &["equal(email)"]),
        merge("same_phone", &["equal(phone)"]),
        never("different_tax_id", &["different(tax_id)"]),
    ];
    let matching = cluster(&records, &rules);
    assert_eq!(members(&matching.clusters), vec![vec![0, 1], vec![2]]);
    assert_eq!(matching.blocked.len(), 1);
    assert_eq!(matching.blocked[0].rule, "same_phone");
    assert_eq!(matching.blocked[0].never_merge, "different_tax_id");
}

#[test]
fn the_stronger_link_wins_the_shared_record() {
    // Same as above, but the phone rule is more confident, so 2 joins 3.
    let records = vec![
        record("1", &[("tax_id", "A"), ("email", "x@example.com")]),
        record(
            "2",
            &[("email", "x@example.com"), ("phone", "+34600000001")],
        ),
        record("3", &[("tax_id", "B"), ("phone", "+34600000001")]),
    ];
    let rules = [
        merge_with("same_email", &["equal(email)"], 0.8),
        merge_with("same_phone", &["equal(phone)"], 0.95),
        never("different_tax_id", &["different(tax_id)"]),
    ];
    let matching = cluster(&records, &rules);
    assert_eq!(members(&matching.clusters), vec![vec![0], vec![1, 2]]);
    assert_eq!(matching.blocked[0].rule, "same_email");
}

#[test]
fn missing_values_do_not_block() {
    // different() needs a value on both sides.
    let records = vec![
        record("1", &[("name", "ACME"), ("tax_id", "A")]),
        record("2", &[("name", "ACME")]),
    ];
    let rules = [
        merge("same_name", &["equal(name)"]),
        never("different_tax_id", &["different(tax_id)"]),
    ];
    let matching = cluster(&records, &rules);
    assert_eq!(members(&matching.clusters), vec![vec![0, 1]]);
    assert!(matching.blocked.is_empty());
}

#[test]
fn never_merge_rules_never_join_records() {
    let records = vec![
        record("1", &[("tax_id", "A")]),
        record("2", &[("tax_id", "B")]),
    ];
    let rules = [never("different_tax_id", &["different(tax_id)"])];
    let matching = cluster(&records, &rules);
    assert_eq!(members(&matching.clusters), vec![vec![0], vec![1]]);
    assert!(matching.blocked.is_empty());
}
