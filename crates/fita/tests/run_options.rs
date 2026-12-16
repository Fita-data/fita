//! `fita run` with `--source`, `--fail-on` and the time of each phase
//! (spec 03 §4). On the demo, whose data is synthetic.

mod common;

use std::fs;

use common::*;
use tempfile::TempDir;

fn demo() -> (TempDir, std::path::PathBuf) {
    let dir = TempDir::new().unwrap();
    ok(&["init", "p", "--demo"], dir.path());
    let project = dir.path().join("p");
    (dir, project)
}

/// Adds `rules` to the end of the demo's rule list.
fn add_rules(project: &std::path::Path, rules: &str) {
    let path = project.join("rules/customers.yaml");
    let text = fs::read_to_string(&path).unwrap();
    let text = text.replace("survivorship:", &format!("{rules}survivorship:"));
    fs::write(path, text).unwrap();
}

#[test]
fn source_limits_the_run_and_the_summary_says_so() {
    let (_dir, project) = demo();
    let summary = json(&["run", "customers", "--source", "crm"], &project);
    assert_eq!(summary["source_records"], 25);
    assert_eq!(summary["only_sources"], serde_json::json!(["crm"]));
    assert!(summary["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| warning
            .as_str()
            .unwrap()
            .contains("leaves out the records of billing")));

    let whole = json(&["run", "customers"], &project);
    assert_eq!(whole["source_records"], 55);
    assert!(whole.get("only_sources").is_none());
}

#[test]
fn source_must_be_a_source_of_the_domain() {
    let (dir, project) = demo();
    let output = fita(&["run", "customers", "--source", "erp"], &project);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("no source called \"erp\""));

    let file = dir.path().join("prov.csv");
    fs::write(&file, "codigo;nif\nP-1;B82135765\nP-2;A58818501\n").unwrap();
    ok(
        &[
            "sources",
            "add",
            file.to_str().unwrap(),
            "--domain",
            "suppliers",
        ],
        &project,
    );
    let output = fita(&["run", "customers", "--source", "prov"], &project);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("belongs to domain \"suppliers\""));
}

#[test]
fn fail_on_exits_with_3_only_for_what_was_found() {
    let (_dir, project) = demo();
    // The demo has no review rule, conflict or warning.
    for what in ["review", "conflicts", "warnings"] {
        let output = fita(&["run", "customers", "--fail-on", what], &project);
        assert_eq!(output.status.code(), Some(0), "{what}");
    }

    add_rules(
        &project,
        "  - name: same_city\n    when: [equal(city)]\n    action: review\n",
    );
    let output = fita(&["run", "customers", "--fail-on", "review"], &project);
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--fail-on: "), "{stderr}");
    assert!(stderr.contains("pair(s) wait for review"), "{stderr}");
    // The result is saved all the same.
    assert!(project.join(".fita/customers/state.json").is_file());
    let output = fita(&["run", "customers", "--fail-on", "conflicts"], &project);
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn fail_on_conflicts_and_warnings() {
    let (_dir, project) = demo();
    add_rules(
        &project,
        "  - name: different_name\n    when: [different(legal_name)]\n    action: never_merge\n",
    );
    let output = fita(
        &[
            "run",
            "customers",
            "--fail-on",
            "conflicts",
            "--output",
            "json",
        ],
        &project,
    );
    assert_eq!(output.status.code(), Some(3));
    // stdout stays one JSON document.
    let summary: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(!summary["review"]["conflicts"]
        .as_object()
        .unwrap()
        .is_empty());

    let billing = project.join("data/billing.csv");
    let text = fs::read_to_string(&billing).unwrap();
    fs::write(&billing, text.replacen("B00001008", "B00001009", 1)).unwrap();
    let output = fita(&["run", "customers", "--fail-on", "warnings"], &project);
    assert_eq!(
        output.status.code(),
        Some(3),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("about values"));
}

#[test]
fn the_summary_has_the_time_of_each_phase() {
    let (_dir, project) = demo();
    let summary = json(&["run", "customers"], &project);
    for phase in [
        "read",
        "normalize",
        "compare",
        "cluster",
        "survive",
        "write",
        "total",
    ] {
        assert!(summary["timings_ms"][phase].is_u64(), "{phase}");
    }
    let saved: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(project.join(".fita/customers/summary.json")).unwrap(),
    )
    .unwrap();
    assert!(saved["timings_ms"]["write"].is_null());
    assert!(saved["timings_ms"]["read"].is_u64());

    let text = ok(&["run", "customers"], &project);
    assert!(text.lines().last().unwrap().contains(" after "), "{text}");
}
