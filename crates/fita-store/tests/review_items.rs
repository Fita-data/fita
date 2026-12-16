//! The review queue in both stores: replaced by each run, per domain, and
//! empty until a run writes it.

use fita_core::{RecordKey, RecordPair, ReviewItem, Store};
use fita_store::{FileStore, MemoryStore};
use tempfile::TempDir;

fn item(left: &str, right: &str, never_merge: Option<&str>) -> ReviewItem {
    ReviewItem {
        pair: RecordPair::new(left.parse::<RecordKey>().unwrap(), right.parse().unwrap()).unwrap(),
        rule: "similar_name".into(),
        confidence: 0.8,
        never_merge: never_merge.map(str::to_string),
    }
}

/// What every store must do with the review queue.
fn check(store: &mut dyn Store) {
    assert!(store.review_items("customers").unwrap().is_empty());

    let first = vec![
        item("billing/1", "crm/C-1", None),
        item("billing/2", "crm/C-2", Some("different_tax_id")),
    ];
    store.replace_review_items("customers", &first).unwrap();
    assert_eq!(store.review_items("customers").unwrap(), first);
    assert!(store.review_items("suppliers").unwrap().is_empty());

    let second = vec![item("billing/3", "crm/C-3", None)];
    store.replace_review_items("customers", &second).unwrap();
    assert_eq!(store.review_items("customers").unwrap(), second);

    store.replace_review_items("customers", &[]).unwrap();
    assert!(store.review_items("customers").unwrap().is_empty());
}

#[test]
fn the_memory_store_keeps_the_review_queue() {
    check(&mut MemoryStore::new());
}

#[test]
fn the_file_store_keeps_the_review_queue() {
    let dir = TempDir::new().unwrap();
    check(&mut FileStore::new(dir.path()));
}

#[test]
fn the_file_store_review_queue_survives_reopening() {
    let dir = TempDir::new().unwrap();
    let items = vec![item("billing/1", "crm/C-1", Some("different_tax_id"))];
    FileStore::new(dir.path())
        .replace_review_items("customers", &items)
        .unwrap();
    assert!(dir
        .path()
        .join(".fita/customers/review_items.jsonl")
        .is_file());
    assert_eq!(
        FileStore::new(dir.path())
            .review_items("customers")
            .unwrap(),
        items
    );
}
