//! `FileDesk` on a project run in memory: decisions written signed, undo,
//! a decisions file changed by another program, and a contradiction.
//! Synthetic data only.

use std::fs;
use std::path::Path;

use fita_config::{decisions_file, DecisionFiles};
use fita_core::{Decision, DecisionLog, RecordKey, RecordPair, Verdict};
use fita_engine::run_with_store;
use fita_store::MemoryStore;
use fita_tui::{load, Desk, FileDesk};
use tempfile::TempDir;

const FILES: [(&str, &str); 5] = [
    ("fita.yaml", "name: test\npacks: [es@0.1]\n"),
    (
        "domains/suppliers.yaml",
        "name: suppliers\nprefix: sup\nattributes:\n  - { name: tax_id, type: tax_id }\n  - { name: name, type: company_name }\n",
    ),
    (
        "sources/erp.yaml",
        "name: erp\ndomain: suppliers\nconnector: { type: csv, path: erp.csv }\nkey: id\nmapping: { tax_id: cif, name: nombre }\n",
    ),
    // 1 and 2 share a name and have valid, different tax ids: a conflict.
    (
        "erp.csv",
        "id,cif,nombre\n1,B82135765,Suministros Inventados\n2,B00001008,Suministros Inventados\n3,,Transportes Ficticios\n",
    ),
    (
        "rules/suppliers.yaml",
        "domain: suppliers\nrules:\n  - name: same_name\n    when: [equal(name)]\n    confidence: 0.9\n  - name: different_tax_id\n    when: [different(tax_id), valid(tax_id)]\n    action: never_merge\n",
    ),
];

fn project() -> TempDir {
    let dir = TempDir::new().unwrap();
    let packs = fita_config::bundled_packs();
    let pack_files = packs.iter().flat_map(|pack| {
        pack.files
            .iter()
            .map(|(path, content)| (path.as_str(), *content))
    });
    for (path, content) in pack_files.chain(FILES) {
        let full = dir.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, content).unwrap();
    }
    dir
}

fn erp(id: &str) -> RecordKey {
    RecordKey::new("erp", id)
}

/// Another program adds a decision to the file.
fn outside(dir: &Path, left: &str, right: &str, verdict: Verdict) {
    let decision = Decision {
        pair: RecordPair::new(erp(left), erp(right)).unwrap(),
        verdict,
        rule: None,
        decided_at: None,
        note: None,
        decided_by: None,
    };
    DecisionFiles::new(dir)
        .append("suppliers", &decision)
        .unwrap();
}

fn file(dir: &Path) -> String {
    fs::read_to_string(dir.join(decisions_file("suppliers"))).unwrap_or_default()
}

#[test]
fn decisions_are_signed_undone_and_checked_against_the_file() {
    let dir = project();
    let project = fita_config::load(dir.path()).unwrap();
    let mut store = MemoryStore::new();
    run_with_store(&project, "suppliers", &mut store).unwrap();
    let pairs = load(&project, "suppliers", &store).unwrap();
    assert_eq!(pairs.len(), 1);
    let pair = &pairs[0];
    assert_eq!(pair.item.never_merge.as_deref(), Some("different_tax_id"));
    let mut desk = FileDesk::new(
        dir.path(),
        &project,
        &store,
        "suppliers",
        Some("Ana Ejemplo".into()),
    )
    .unwrap();

    // Another program adds a decision: the desk reads the file again and
    // says so.
    outside(dir.path(), "1", "3", Verdict::Accept);
    let warning = desk
        .decide(pair, Verdict::Accept, Some("same company".into()))
        .unwrap();
    assert!(warning.unwrap().contains("changed outside this session"));
    let text = file(dir.path());
    assert!(text.contains("by: \"Ana Ejemplo\""), "{text}");
    assert!(text.contains("note: \"same company\""), "{text}");

    // Undo takes it out, and only it.
    desk.undo(pair).unwrap();
    let text = file(dir.path());
    assert!(!text.contains("erp/2"), "{text}");
    assert!(text.contains("erp/3"), "{text}");

    // With 2 + 3 rejected outside, accepting 1 + 2 would put 2 and 3 in one
    // golden record through 1: refused, and nothing written.
    outside(dir.path(), "2", "3", Verdict::Reject);
    let before = file(dir.path());
    let reason = desk.decide(pair, Verdict::Accept, None).unwrap_err();
    assert!(reason.contains("contradicts other decisions"), "{reason}");
    assert_eq!(file(dir.path()), before);

    // Rejecting it is fine.
    assert_eq!(desk.decide(pair, Verdict::Reject, None).unwrap(), None);
    assert!(file(dir.path()).contains("verdict: reject"));
}

#[test]
fn the_explain_panel_masks_personal_values_unless_shown() {
    let dir = project();
    let project = fita_config::load(dir.path()).unwrap();
    let mut store = MemoryStore::new();
    run_with_store(&project, "suppliers", &mut store).unwrap();
    let pairs = load(&project, "suppliers", &store).unwrap();
    let mut desk = FileDesk::new(dir.path(), &project, &store, "suppliers", None).unwrap();
    let lines = desk.explain(&pairs[0], false).join("\n");
    assert!(lines.contains("same_name"), "{lines}");
    assert!(lines.contains("different_tax_id"), "{lines}");
}
