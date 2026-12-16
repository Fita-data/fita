//! `FileStore`: compressed JSON Lines per domain under `<project>/.fita/`,
//! a run written all at once, and the state of older versions still read.

mod common;

use std::collections::BTreeMap;
use std::fs;

use common::{master_record, normalized_record, source_record};
use fita_core::{
    BlockedBy, BlockedPair, IdHistory, LinkKind, RecordKey, RecordPair, RunState, Store,
    StoreError, StoredLink,
};
use fita_store::{FileStore, FORMAT_VERSION};
use tempfile::TempDir;

static NO_IDS: IdHistory = IdHistory {
    next_sequence: 1,
    masters: BTreeMap::new(),
    runs: Vec::new(),
};

fn run<'a>(
    number: u64,
    sources: &'a [fita_core::SourceRecord],
    normalized: &'a [fita_core::NormalizedRecord],
    masters: &'a [fita_core::MasterRecord],
    summary: Option<&'a str>,
) -> RunState<'a> {
    RunState {
        source_records: sources,
        normalized_records: normalized,
        master_records: masters,
        review_items: &[],
        summary,
        config_hash: "sha256:abc",
        run: number,
        ids: &NO_IDS,
        links: &[],
        blocked: &[],
    }
}

#[test]
fn missing_files_read_as_empty() {
    let dir = TempDir::new().unwrap();
    let store = FileStore::new(dir.path());
    assert!(store.source_records("customers").unwrap().is_empty());
    assert!(store.master_records("customers").unwrap().is_empty());
    assert!(!store.has_master_records("customers"));
    assert_eq!(store.state("customers").unwrap(), None);
    assert!(!store.root().exists());
}

#[test]
fn a_run_is_written_as_compressed_lines_with_its_state() {
    let dir = TempDir::new().unwrap();
    let mut store = FileStore::new(dir.path());
    let sources = [source_record("1"), source_record("2")];
    let normalized = [normalized_record("1"), normalized_record("2")];
    let masters = [master_record(1), master_record(2)];
    store
        .replace_run(
            "customers",
            &run(
                1,
                &sources,
                &normalized,
                &masters,
                Some("{\"domain\":\"customers\"}"),
            ),
        )
        .unwrap();

    let base = dir.path().join(".fita/customers");
    let mut names: Vec<String> = fs::read_dir(&base)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "blocked.jsonl.zst",
            "ids.jsonl",
            "links.jsonl.zst",
            "master_records.jsonl.zst",
            "normalized_records.jsonl.zst",
            "review_items.jsonl",
            "source_records.jsonl.zst",
            "state.json",
            "summary.json",
        ]
    );
    // One compact line per record, as zstd.
    let compressed = fs::read(base.join("source_records.jsonl.zst")).unwrap();
    assert_eq!(&compressed[..4], &[0x28, 0xb5, 0x2f, 0xfd]);

    let state = store.state("customers").unwrap().unwrap();
    assert_eq!(state.format_version, FORMAT_VERSION);
    assert_eq!(state.run, 1);
    assert_eq!(state.config_hash, "sha256:abc");
    assert_eq!(state.counts["source_records"], 2);
    assert_eq!(state.counts["master_records"], 2);
    assert_eq!(
        store.summary("customers").unwrap().as_deref(),
        Some("{\"domain\":\"customers\"}")
    );

    let reopened = FileStore::new(dir.path());
    assert!(reopened.has_master_records("customers"));
    assert!(!reopened.has_master_records("suppliers"));
    assert_eq!(reopened.source_records("customers").unwrap(), sources);
    assert_eq!(
        reopened.normalized_records("customers").unwrap(),
        normalized
    );
    assert_eq!(reopened.master_records("customers").unwrap(), masters);
}

#[test]
fn each_run_replaces_the_last_and_counts() {
    let dir = TempDir::new().unwrap();
    let mut store = FileStore::new(dir.path());
    let first = [master_record(1), master_record(2)];
    store
        .replace_run("customers", &run(1, &[], &[], &first, Some("{}")))
        .unwrap();
    let second = [master_record(3)];
    store
        .replace_run("customers", &run(2, &[], &[], &second, None))
        .unwrap();
    assert_eq!(store.master_records("customers").unwrap(), second);
    assert_eq!(store.state("customers").unwrap().unwrap().run, 2);
    // A run without a summary leaves none from the run before.
    assert_eq!(store.summary("customers").unwrap(), None);
}

#[test]
fn the_state_of_older_versions_is_read_and_replaced_by_a_run() {
    let dir = TempDir::new().unwrap();
    let base = dir.path().join(".fita/customers");
    fs::create_dir_all(&base).unwrap();
    let old_sources = [source_record("1")];
    let old_masters = [master_record(7)];
    fs::write(
        base.join("source_records.json"),
        serde_json::to_string_pretty(&old_sources).unwrap(),
    )
    .unwrap();
    fs::write(
        base.join("master_records.json"),
        serde_json::to_string_pretty(&old_masters).unwrap(),
    )
    .unwrap();

    let mut store = FileStore::new(dir.path());
    assert!(store.has_master_records("customers"));
    assert_eq!(store.source_records("customers").unwrap(), old_sources);
    assert_eq!(store.master_records("customers").unwrap(), old_masters);
    assert!(store.normalized_records("customers").unwrap().is_empty());
    assert_eq!(store.state("customers").unwrap(), None);

    let masters = [master_record(1)];
    store
        .replace_run("customers", &run(1, &old_sources, &[], &masters, None))
        .unwrap();
    assert!(!base.join("source_records.json").exists());
    assert!(!base.join("master_records.json").exists());
    assert_eq!(store.master_records("customers").unwrap(), masters);
    assert_eq!(store.state("customers").unwrap().unwrap().run, 1);
}

#[test]
fn a_write_that_never_finished_is_cleared_by_the_next() {
    let dir = TempDir::new().unwrap();
    let base = dir.path().join(".fita/customers");
    fs::create_dir_all(base.join(".tmp-5")).unwrap();
    fs::write(base.join(".tmp-5/master_records.jsonl.zst"), "half").unwrap();
    let mut store = FileStore::new(dir.path());
    store
        .replace_run("customers", &run(1, &[], &[], &[master_record(1)], None))
        .unwrap();
    assert!(!base.join(".tmp-5").exists());
    assert!(!base.join(".tmp-1").exists());
}

#[test]
fn single_kinds_can_be_replaced_on_their_own() {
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
    assert_eq!(store.state("customers").unwrap().unwrap().run, 0);
}

#[test]
fn reports_corrupt_files() {
    let dir = TempDir::new().unwrap();
    let mut store = FileStore::new(dir.path());
    store
        .replace_run("customers", &run(1, &[], &[], &[master_record(1)], None))
        .unwrap();
    let base = dir.path().join(".fita/customers");
    fs::write(base.join("master_records.jsonl.zst"), "{not zstd").unwrap();
    let error = store.master_records("customers").unwrap_err();
    assert!(matches!(error, StoreError::Corrupt { .. }), "{error}");

    fs::write(base.join("review_items.jsonl"), "{not json\n").unwrap();
    let error = store.review_items("customers").unwrap_err();
    assert!(matches!(error, StoreError::Corrupt { .. }), "{error}");

    let old = TempDir::new().unwrap();
    let old_base = old.path().join(".fita/customers");
    fs::create_dir_all(&old_base).unwrap();
    fs::write(old_base.join("master_records.json"), "{not json").unwrap();
    let error = FileStore::new(old.path())
        .master_records("customers")
        .unwrap_err();
    assert!(matches!(error, StoreError::Corrupt { .. }), "{error}");
}

#[test]
fn links_and_blocked_pairs_round_trip() {
    let dir = TempDir::new().unwrap();
    let mut store = FileStore::new(dir.path());
    let billing = RecordKey::new("billing", "1");
    let crm = RecordKey::new("crm", "C-1");
    let links = [
        StoredLink {
            left: billing.clone(),
            right: crm.clone(),
            rule: "same_tax_id".into(),
            confidence: 0.95,
            kind: LinkKind::Rule,
            decision_id: None,
        },
        StoredLink {
            left: crm.clone(),
            right: RecordKey::new("crm", "C/2"),
            rule: "manual".into(),
            confidence: 1.0,
            kind: LinkKind::Decision,
            decision_id: Some(
                RecordPair::new(crm.clone(), RecordKey::new("crm", "C/2"))
                    .unwrap()
                    .id(),
            ),
        },
    ];
    let blocked = [BlockedPair {
        left: billing,
        right: RecordKey::new("crm", "C-9"),
        rule: "same_name".into(),
        by: BlockedBy::Rule,
        name: "different_tax_id".into(),
    }];
    let mut state = run(1, &[], &[], &[], None);
    state.links = &links;
    state.blocked = &blocked;
    store.replace_run("customers", &state).unwrap();

    assert_eq!(store.links("customers").unwrap(), links);
    assert_eq!(store.blocked("customers").unwrap(), blocked);
    assert!(store.links("suppliers").unwrap().is_empty());
}
