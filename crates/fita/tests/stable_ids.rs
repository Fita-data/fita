//! Golden record ids stay the same between runs of the demo, a new record
//! does not rename the others, and `--reset-ids` numbers them again only
//! when confirmed (spec 07 §1). The demo data is synthetic.

mod common;

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use common::*;
use serde_json::Value;
use tempfile::TempDir;

fn demo() -> TempDir {
    let dir = TempDir::new().unwrap();
    ok(&["init", "demo", "--demo"], dir.path());
    dir
}

/// Golden record id by sorted members, from `fita export --format json`.
fn ids_by_members(project: &Path) -> BTreeMap<String, String> {
    let exported: Value =
        serde_json::from_str(&ok(&["export", "customers", "--format", "json"], project)).unwrap();
    exported
        .as_array()
        .unwrap()
        .iter()
        .map(|record| {
            let mut members: Vec<String> = record["members"]
                .as_array()
                .unwrap()
                .iter()
                .map(|member| {
                    format!(
                        "{}/{}",
                        member["source"].as_str().unwrap(),
                        member["id"].as_str().unwrap()
                    )
                })
                .collect();
            members.sort();
            (
                members.join(" "),
                record["id"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

#[test]
fn a_second_run_keeps_every_id() {
    let dir = demo();
    let project = dir.path().join("demo");
    let first = json(&["run", "customers"], &project);
    assert_eq!(first["ids"]["new"], first["master_records"]);
    let before = ids_by_members(&project);

    let second = json(&["run", "customers"], &project);
    assert_eq!(second["ids"]["kept"], second["master_records"]);
    assert_eq!(second["ids"]["new"], 0);
    assert_eq!(ids_by_members(&project), before);

    let state: Value = serde_json::from_str(
        &fs::read_to_string(project.join(".fita/customers/state.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(state["run"], 2);
    let text = ok(&["run", "customers"], &project);
    assert!(text.contains("Golden record ids: "), "{text}");
}

#[test]
fn a_new_record_gets_the_next_id_and_renames_nothing() {
    let dir = demo();
    let project = dir.path().join("demo");
    let first = json(&["run", "customers"], &project);
    let before = ids_by_members(&project);

    let mut billing = OpenOptions::new()
        .append(true)
        .open(project.join("data/billing.csv"))
        .unwrap();
    writeln!(
        billing,
        "9999;Talleres Inventados Ondarra SL;;taller@ondarra.example;600999999;28001;Madrid;2026-01-01"
    )
    .unwrap();

    let second = json(&["run", "customers"], &project);
    assert_eq!(second["ids"]["new"], 1);
    let after = ids_by_members(&project);
    for (members, id) in &before {
        assert_eq!(after.get(members), Some(id), "{members}");
    }
    let count = first["master_records"].as_u64().unwrap();
    let new_id = &after["billing/9999"];
    assert_eq!(new_id, &format!("cus_{:05}", count + 1));
}

#[test]
fn reset_ids_needs_yes_outside_a_terminal() {
    let dir = demo();
    let project = dir.path().join("demo");
    ok(&["run", "customers"], &project);

    let output = fita(&["run", "customers", "--reset-ids"], &project);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("--yes"), "{stderr}");

    let reset = json(&["run", "customers", "--reset-ids", "--yes"], &project);
    assert_eq!(reset["ids"]["new"], reset["master_records"]);
    assert_eq!(reset["ids"]["kept"], 0);
}
