//! empty() and valid() in merge and never_merge rules.

mod common;

use common::*;
use fita_match::cluster;

#[test]
fn never_merge_on_valid_and_different_tax_ids() {
    // 1 and 2 have valid, different tax ids: kept apart. 3 has a tax id that
    // failed its check digit, so it cannot prove anything and may join.
    let records = vec![
        checked("1", &[("name", "ACME"), ("tax_id", "A")], &["tax_id"]),
        checked("2", &[("name", "ACME"), ("tax_id", "B")], &["tax_id"]),
        record("3", &[("name", "ACME"), ("tax_id", "C")]),
    ];
    let rules = [
        merge("same_name", &["equal(name)"]),
        never("different_tax_id", &["different(tax_id)", "valid(tax_id)"]),
    ];
    let matching = cluster(&records, &rules);
    assert_eq!(members(&matching.clusters), vec![vec![0, 2], vec![1]]);
    assert_eq!(matching.blocked.len(), 2);
}

#[test]
fn without_valid_an_invalid_tax_id_blocks_too() {
    let records = vec![
        checked("1", &[("name", "ACME"), ("tax_id", "A")], &["tax_id"]),
        record("2", &[("name", "ACME"), ("tax_id", "C")]),
    ];
    let rules = [
        merge("same_name", &["equal(name)"]),
        never("different_tax_id", &["different(tax_id)"]),
    ];
    let matching = cluster(&records, &rules);
    assert_eq!(members(&matching.clusters), vec![vec![0], vec![1]]);
}

#[test]
fn merge_when_the_tax_id_cannot_be_compared() {
    // Same name and postcode merge only when at least one has no tax id.
    let records = vec![
        record(
            "1",
            &[("name", "ACME"), ("postcode", "28001"), ("tax_id", "A")],
        ),
        record("2", &[("name", "ACME"), ("postcode", "28001")]),
        record(
            "3",
            &[("name", "ACME"), ("postcode", "28001"), ("tax_id", "B")],
        ),
    ];
    let rules = [merge(
        "same_name_no_tax_id",
        &["equal(name)", "equal(postcode)", "empty(tax_id)"],
    )];
    let matching = cluster(&records, &rules);
    // 1-2 and 2-3 hold, 1-3 does not, but the chain joins them: empty() in a
    // merge rule filters pairs, only never_merge keeps records apart.
    assert_eq!(members(&matching.clusters), vec![vec![0, 1, 2]]);
    assert_eq!(matching.clusters[0].links.len(), 2);
}

#[test]
fn empty_in_a_merge_rule_with_never_merge_keeps_the_chain_apart() {
    let records = vec![
        checked(
            "1",
            &[("name", "ACME"), ("postcode", "28001"), ("tax_id", "A")],
            &["tax_id"],
        ),
        record("2", &[("name", "ACME"), ("postcode", "28001")]),
        checked(
            "3",
            &[("name", "ACME"), ("postcode", "28001"), ("tax_id", "B")],
            &["tax_id"],
        ),
    ];
    let rules = [
        merge(
            "same_name_no_tax_id",
            &["equal(name)", "equal(postcode)", "empty(tax_id)"],
        ),
        never("different_tax_id", &["different(tax_id)", "valid(tax_id)"]),
    ];
    let matching = cluster(&records, &rules);
    assert_eq!(members(&matching.clusters), vec![vec![0, 1], vec![2]]);
}
