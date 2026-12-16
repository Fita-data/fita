//! A CSV exported from Excel on Windows (windows-1252, `;`) runs without
//! telling fita its encoding or separator.

mod common;

use common::*;
use tempfile::TempDir;

#[test]
fn a_windows_export_runs_without_encoding_or_separator() {
    let dir = TempDir::new().unwrap();
    ok(&["init", "p", "--demo"], dir.path());
    let project = dir.path().join("p");
    let billing = std::fs::read_to_string(project.join("data/billing.csv")).unwrap();
    let (latin1, _, unmappable) = encoding_rs::WINDOWS_1252.encode(&billing);
    assert!(!unmappable);
    std::fs::write(project.join("data/billing.csv"), latin1).unwrap();
    let source = std::fs::read_to_string(project.join("sources/billing.yaml")).unwrap();
    let source: String = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("separator"))
        .map(|line| format!("{line}\n"))
        .collect();
    std::fs::write(project.join("sources/billing.yaml"), source).unwrap();

    let summary = json(&["run", "customers", "--project", "p"], dir.path());
    assert_eq!(summary["source_records"], 55);
    assert_eq!(summary["master_records"], 40);
    let csv = ok(
        &["export", "customers", "--project", "p", "--format", "csv"],
        dir.path(),
    );
    // "Panadería Peñalisa SA", decoded right and then normalized.
    assert!(csv.contains("PANADERIA PENALISA SA"), "{csv}");
}
