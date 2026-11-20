//! Groups of records sharing a rule's key, and the size limit.

mod common;

use common::*;
use fita_match::{cluster, OversizedBlock, MAX_BLOCK_SIZE};

fn same_code(count: usize) -> Vec<fita_core::NormalizedRecord> {
    (0..count)
        .map(|i| record(&i.to_string(), &[("code", "same")]))
        .collect()
}

#[test]
fn a_group_at_the_limit_is_compared() {
    let records = same_code(MAX_BLOCK_SIZE);
    let matching = cluster(&records, &[merge("same_code", &["equal(code)"])]);
    assert_eq!(matching.clusters.len(), 1);
    assert_eq!(matching.clusters[0].links.len(), MAX_BLOCK_SIZE - 1);
    assert!(matching.oversized_blocks.is_empty());
}

#[test]
fn a_larger_group_is_reported_and_not_compared() {
    let records = same_code(MAX_BLOCK_SIZE + 1);
    let matching = cluster(&records, &[merge("same_code", &["equal(code)"])]);
    assert_eq!(matching.clusters.len(), MAX_BLOCK_SIZE + 1);
    assert_eq!(
        matching.oversized_blocks,
        vec![OversizedBlock {
            rule: "same_code".into(),
            size: MAX_BLOCK_SIZE + 1
        }]
    );
}

#[test]
fn another_rule_can_still_compare_records_of_an_oversized_group() {
    let mut records = same_code(MAX_BLOCK_SIZE + 1);
    records[0]
        .values
        .insert("email".into(), "x@example.com".into());
    records[1]
        .values
        .insert("email".into(), "x@example.com".into());
    let rules = [
        merge("same_code", &["equal(code)"]),
        merge("same_email", &["equal(email)"]),
    ];
    let matching = cluster(&records, &rules);
    assert_eq!(matching.clusters[0].members, vec![0, 1]);
    // same_code comes first and holds for the pair, so it gets the credit.
    assert_eq!(reasons(&matching.clusters[0]), ["same_code"]);
    assert_eq!(matching.oversized_blocks.len(), 1);
}

#[test]
fn records_that_cannot_be_valid_make_no_group() {
    // Many records share a placeholder tax id that is not valid. With
    // valid(tax_id) in the rule they are left out before grouping, so there
    // is no oversized group to report and the two valid ones still match.
    let mut records: Vec<_> = (0..MAX_BLOCK_SIZE + 10)
        .map(|i| record(&i.to_string(), &[("tax_id", "00000000T")]))
        .collect();
    records.push(checked("a", &[("tax_id", "B82135765")], &["tax_id"]));
    records.push(checked("b", &[("tax_id", "B82135765")], &["tax_id"]));
    let with_valid = [merge("same_tax_id", &["equal(tax_id)", "valid(tax_id)"])];
    let matching = cluster(&records, &with_valid);
    assert!(matching.oversized_blocks.is_empty());
    let last = matching.clusters.last().unwrap();
    assert_eq!(last.members, vec![MAX_BLOCK_SIZE + 10, MAX_BLOCK_SIZE + 11]);

    // Without valid(tax_id) the placeholder group is too large to compare.
    let without = [merge("same_tax_id", &["equal(tax_id)"])];
    assert_eq!(cluster(&records, &without).oversized_blocks.len(), 1);
}
