//! The first run on a state without an id history, as earlier versions left
//! it, keeps the ids its golden records had (spec 07 §1).

mod common;

use common::*;
use fita_core::{MasterId, Store};
use fita_store::MemoryStore;

#[test]
fn golden_records_of_an_older_state_keep_their_ids() {
    let dir = write_project(CSV, "domain: suppliers\nrules: []\n");
    let mut first = MemoryStore::new();
    run(dir.path(), &mut first);
    let mut masters = first.master_records("suppliers").unwrap();
    assert_eq!(masters.len(), 3);

    // An older state: other numbers than a first run would give, and no
    // id history.
    for (master, number) in masters.iter_mut().zip([7, 3, 12]) {
        master.id = MasterId::new("sup", number).unwrap();
    }
    let mut older = MemoryStore::new();
    older.replace_master_records("suppliers", &masters).unwrap();

    let summary = run(dir.path(), &mut older);
    assert_eq!(summary.ids.kept, 3);
    let after = older.master_records("suppliers").unwrap();
    let ids: Vec<(String, u64)> = after
        .iter()
        .map(|master| (master.members[0].id.clone(), master.id.number()))
        .collect();
    assert_eq!(
        ids,
        [
            ("1".to_string(), 7),
            ("2".to_string(), 3),
            ("3".to_string(), 12)
        ]
    );
    let history = older.id_history("suppliers").unwrap().unwrap();
    assert_eq!(history.next_sequence, 13);
    assert_eq!(history.last_run(), 1);
}
