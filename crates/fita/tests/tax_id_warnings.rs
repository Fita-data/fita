//! Tax id warnings counted by `fita run` on the demo.

mod common;

use std::path::Path;

use common::ok as fita;
fn invalid_count(cwd: &Path) -> u64 {
    let out = fita(
        &["--output", "json", "run", "customers", "--project", "p"],
        cwd,
    );
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    v["warnings_by_code"]["W_INVALID_CHECK_DIGIT"]
        .as_u64()
        .unwrap_or(0)
}
#[test]
fn demo_reports_bad_cifs() {
    let d = tempfile::TempDir::new().unwrap();
    fita(&["init", "p", "--demo"], d.path());
    assert_eq!(invalid_count(d.path()), 0, "every demo tax id is valid");
    let billing = d.path().join("p/data/billing.csv");
    let text = std::fs::read_to_string(&billing)
        .unwrap()
        .replace(";B00001008;", ";B00001009;")
        .replace(";ESA00001370;", ";ESA00001371;");
    std::fs::write(&billing, text).unwrap();
    assert_eq!(invalid_count(d.path()), 2);
}
#[test]
fn text_output_mentions_the_warnings() {
    let d = tempfile::TempDir::new().unwrap();
    fita(&["init", "p", "--demo"], d.path());
    let billing = d.path().join("p/data/billing.csv");
    let text = std::fs::read_to_string(&billing)
        .unwrap()
        .replace(";B00001008;", ";B00001009;");
    std::fs::write(&billing, text).unwrap();
    let out = fita(&["run", "customers", "--project", "p"], d.path());
    assert!(out.contains("W_INVALID_CHECK_DIGIT"), "{out}");
}
