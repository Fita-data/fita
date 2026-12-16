//! `ids.jsonl`: the id history goes to disk and comes back the same,
//! including the run each member joined in.

use std::collections::BTreeMap;

use fita_core::{IdEntry, IdHistory, IdStatus, MasterId, RecordKey, RunMark, Store};
use fita_store::FileStore;
use tempfile::TempDir;

#[test]
fn the_history_comes_back_as_written() {
    let dir = TempDir::new().unwrap();
    let mut store = FileStore::new(dir.path());
    let first = MasterId::new("cus", 1).unwrap();
    let second = MasterId::new("cus", 2).unwrap();
    let mut history = IdHistory {
        next_sequence: 3,
        masters: BTreeMap::new(),
        runs: (1..=2)
            .map(|run| RunMark {
                run,
                at: "2026-12-15T09:30:00Z".parse().unwrap(),
                config_hash: "sha256:prueba".into(),
            })
            .collect(),
    };
    history.masters.insert(
        first.clone(),
        IdEntry {
            members: vec![RecordKey::new("crm", "C-1"), RecordKey::new("erp", "7")],
            created_run: 1,
            joined: BTreeMap::from([(RecordKey::new("erp", "7"), 2)]),
            status: IdStatus::Active,
            redirect_to: None,
            retired_run: None,
        },
    );
    history.masters.insert(
        second,
        IdEntry {
            members: Vec::new(),
            created_run: 1,
            joined: BTreeMap::new(),
            status: IdStatus::Retired,
            redirect_to: Some(first),
            retired_run: Some(2),
        },
    );
    store.replace_id_history("customers", &history).unwrap();
    assert_eq!(store.id_history("customers").unwrap(), Some(history));
    assert_eq!(store.last_run("customers").unwrap(), 2);
}
