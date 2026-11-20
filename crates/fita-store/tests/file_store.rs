//! `FileStore`: JSON files per domain under `<project>/.fita/`.

mod common;

use std::fs;

use common::{master_record, normalized_record, source_record};
use fita_core::{Store, StoreError};
use fita_store::FileStore;
use tempfile::TempDir;

#[test]
fn missing_files_read_as_empty() {
    let dir = TempDir::new().unwrap();
    let store = FileStore::new(dir.path());
    assert!(store.source_records("customers").unwrap().is_empty());
    assert!(store.master_records("customers").unwrap().is_empty());
    assert!(!store.has_master_records("customers"));
    assert!(!store.root().exists());
}

#[test]
fn round_trips_through_json_files() {
    let dir = TempDir::new().unwrap();
    let mut store = FileStore::new(dir.path());
    store
        .replace_source_records("customers", &[source_record("1")])
        .unwrap();
    store
        .replace_normalized_records("customers", &[normalized_record("1")])
        .unwrap();
    store
        .replace_master_records("customers", &[master_record(1), master_record(2)])
        .unwrap();

    let base = dir.path().join(".fita/customers");
    assert!(base.join("source_records.json").is_file());
    assert!(base.join("normalized_records.json").is_file());
    assert!(base.join("master_records.json").is_file());
    assert!(!base.join("master_records.json.tmp").exists());

    let reopened = FileStore::new(dir.path());
    assert!(reopened.has_master_records("customers"));
    assert!(!reopened.has_master_records("suppliers"));
    assert_eq!(
        reopened.source_records("customers").unwrap(),
        vec![source_record("1")]
    );
    assert_eq!(
        reopened.normalized_records("customers").unwrap(),
        vec![normalized_record("1")]
    );
    assert_eq!(
        reopened.master_records("customers").unwrap(),
        vec![master_record(1), master_record(2)]
    );
    let text = fs::read_to_string(base.join("master_records.json")).unwrap();
    assert!(text.contains("\"cus_00002\""), "{text}");
}

#[test]
fn replace_overwrites_previous_data() {
    let dir = TempDir::new().unwrap();
    let mut store = FileStore::new(dir.path());
    store
        .replace_master_records("customers", &[master_record(1), master_record(2)])
        .unwrap();
    store
        .replace_master_records("customers", &[master_record(3)])
        .unwrap();
    assert_eq!(
        store.master_records("customers").unwrap(),
        vec![master_record(3)]
    );
}

#[test]
fn reports_corrupt_files() {
    let dir = TempDir::new().unwrap();
    let base = dir.path().join(".fita/customers");
    fs::create_dir_all(&base).unwrap();
    fs::write(base.join("master_records.json"), "{not json").unwrap();
    let error = FileStore::new(dir.path())
        .master_records("customers")
        .unwrap_err();
    assert!(matches!(error, StoreError::Corrupt { .. }), "{error}");
}
