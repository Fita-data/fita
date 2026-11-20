//! What a run puts in the review queue, and what decisions did: conflicts,
//! `keep_apart` rules, review rules, and decisions about records gone.

mod common;

use common::*;
use fita_core::Store;
use fita_store::MemoryStore;

#[test]
fn a_conflict_is_kept_apart_warned_about_and_queued() {
    let dir = write_project(CSV, CONFLICT_RULES);
    let mut store = MemoryStore::new();
    let summary = run(dir.path(), &mut store);

    assert_eq!(members(&store), vec![erp(&["1"]), erp(&["2"]), erp(&["3"])]);
    assert_eq!(summary.blocked_links["different_tax_id"], 1);
    assert_eq!(summary.review.conflicts["same_name"]["different_tax_id"], 1);
    assert_eq!(summary.review.items, 1);
    assert_eq!(summary.review.by_rule["same_name"], 1);

    let queue = store.review_items("suppliers").unwrap();
    assert_eq!(queue.len(), 1);
    assert_eq!(queue[0].never_merge.as_deref(), Some("different_tax_id"));
}

#[test]
fn a_keep_apart_rule_settles_its_conflicts_without_asking() {
    let rules = format!("{CONFLICT_RULES}    on_conflict: keep_apart\n");
    let dir = write_project(CSV, &rules);
    let mut store = MemoryStore::new();
    let summary = run(dir.path(), &mut store);
    assert_eq!(members(&store), vec![erp(&["1"]), erp(&["2"]), erp(&["3"])]);
    assert_eq!(summary.blocked_links["different_tax_id"], 1);
    assert!(summary.review.conflicts.is_empty());
    assert_eq!(summary.review.items, 0);
}

#[test]
fn a_review_rule_queues_instead_of_merging() {
    let csv = "id,cif,nombre\n1,,Suministros Inventados SL\n2,,Suministros Inventadas SA\n";
    let rules = "\
domain: suppliers
rules:
  - name: similar_name
    when: [prefix(name, 11)]
    confidence: 0.7
    action: review
";
    let dir = write_project(csv, rules);
    let mut store = MemoryStore::new();
    let summary = run(dir.path(), &mut store);
    assert_eq!(members(&store), vec![erp(&["1"]), erp(&["2"])]);
    assert_eq!(summary.review.by_rule["similar_name"], 1);
    assert!(summary.review.conflicts.is_empty());
}

#[test]
fn decisions_about_records_no_longer_read_are_stale() {
    let dir = write_project(CSV, CONFLICT_RULES);
    write(
        dir.path(),
        "decisions/suppliers.yaml",
        "\
domain: suppliers
decisions:
  - { left: erp/1, right: erp/99, verdict: accept }
  - { left: erp/1, right: erp/2, verdict: reject }
",
    );
    let summary = run(dir.path(), &mut MemoryStore::new());
    assert_eq!(summary.decisions.applied, 1);
    assert_eq!(summary.decisions.stale, 1);
    // The rejection settles the conflict: nothing left to review.
    assert_eq!(summary.review.items, 0);
}

#[test]
fn a_rejection_blocking_a_merge_is_counted() {
    let rules = "domain: suppliers\nrules:\n  - name: same_name\n    when: [equal(name)]\n";
    let dir = write_project(CSV, rules);
    write(
        dir.path(),
        "decisions/suppliers.yaml",
        "domain: suppliers\ndecisions:\n  - { left: erp/1, right: erp/2, verdict: reject }\n",
    );
    let mut store = MemoryStore::new();
    let summary = run(dir.path(), &mut store);
    assert_eq!(summary.decisions.blocked_links, 1);
    assert_eq!(members(&store), vec![erp(&["1"]), erp(&["2"]), erp(&["3"])]);
}

#[test]
fn running_twice_gives_the_same_queue() {
    let dir = write_project(CSV, CONFLICT_RULES);
    let mut store = MemoryStore::new();
    run(dir.path(), &mut store);
    let first = store.review_items("suppliers").unwrap();
    run(dir.path(), &mut store);
    assert_eq!(store.review_items("suppliers").unwrap(), first);
}
