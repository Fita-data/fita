//! `MemoryStore`: everything in memory, per domain.

mod common;

use common::{master_record, normalized_record, source_record};
use fita_core::Store;
use fita_store::MemoryStore;
#[test]
fn starts_empty() {
    let store = MemoryStore::new();
    assert!(store.source_records("customers").unwrap().is_empty());
    assert!(store.normalized_records("customers").unwrap().is_empty());
    assert!(store.master_records("customers").unwrap().is_empty());
}

#[test]
fn replaces_per_domain() {
    let mut store = MemoryStore::new();
    store
        .replace_source_records("customers", &[source_record("1"), source_record("2")])
        .unwrap();
    store
        .replace_source_records("customers", &[source_record("3")])
        .unwrap();
    store
        .replace_normalized_records("customers", &[normalized_record("3")])
        .unwrap();
    store
        .replace_master_records("customers", &[master_record(1)])
        .unwrap();

    assert_eq!(
        store.source_records("customers").unwrap(),
        vec![source_record("3")]
    );
    assert_eq!(
        store.normalized_records("customers").unwrap(),
        vec![normalized_record("3")]
    );
    assert_eq!(
        store.master_records("customers").unwrap(),
        vec![master_record(1)]
    );
    assert!(store.master_records("suppliers").unwrap().is_empty());
}
