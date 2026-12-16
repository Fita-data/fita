//! What a run keeps for `fita explain`: the links that hold each golden
//! record together and the pairs kept apart (spec 07 §2).

mod common;

use common::*;
use fita_core::{BlockedBy, LinkKind, RecordKey, RecordPair, Store};
use fita_store::MemoryStore;

const SAME_NAME: &str = "\
domain: suppliers
rules:
  - name: same_name
    when: [equal(name)]
    confidence: 0.9
";

#[test]
fn a_merge_rule_link_is_stored_once_per_join() {
    let dir = write_project(CSV, SAME_NAME);
    let mut store = MemoryStore::new();
    run(dir.path(), &mut store);
    let links = store.links("suppliers").unwrap();
    assert_eq!(links.len(), 1);
    let link = &links[0];
    assert_eq!(
        RecordPair::new(link.left.clone(), link.right.clone()).unwrap(),
        RecordPair::new(RecordKey::new("erp", "1"), RecordKey::new("erp", "2")).unwrap()
    );
    assert_eq!(link.rule, "same_name");
    assert_eq!(link.confidence, 0.9);
    assert_eq!(link.kind, LinkKind::Rule);
    assert_eq!(link.decision_id, None);
    assert!(store.blocked("suppliers").unwrap().is_empty());
}

#[test]
fn a_never_merge_rule_stores_the_pair_it_kept_apart() {
    let dir = write_project(CSV, CONFLICT_RULES);
    let mut store = MemoryStore::new();
    run(dir.path(), &mut store);
    assert!(store.links("suppliers").unwrap().is_empty());
    let blocked = store.blocked("suppliers").unwrap();
    assert_eq!(blocked.len(), 1);
    assert_eq!(blocked[0].rule, "same_name");
    assert_eq!(blocked[0].by, BlockedBy::Rule);
    assert_eq!(blocked[0].name, "different_tax_id");
}

#[test]
fn decisions_store_their_links_and_blocks_with_the_pair_id() {
    let dir = write_project(CSV, SAME_NAME);
    write(
        dir.path(),
        "decisions/suppliers.yaml",
        "\
domain: suppliers
decisions:
  - { left: erp/1, right: erp/3, verdict: accept }
  - { left: erp/1, right: erp/2, verdict: reject }
",
    );
    let mut store = MemoryStore::new();
    run(dir.path(), &mut store);

    let accepted = RecordPair::new(RecordKey::new("erp", "1"), RecordKey::new("erp", "3")).unwrap();
    let links = store.links("suppliers").unwrap();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].kind, LinkKind::Decision);
    assert_eq!(links[0].decision_id, Some(accepted.id()));

    let rejected = RecordPair::new(RecordKey::new("erp", "1"), RecordKey::new("erp", "2")).unwrap();
    let blocked = store.blocked("suppliers").unwrap();
    assert_eq!(blocked.len(), 1);
    assert_eq!(blocked[0].by, BlockedBy::Decision);
    assert_eq!(blocked[0].name, rejected.id().to_string());
}
