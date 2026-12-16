//! `fita diagnose` (spec 09) on the demo, whose data is synthetic. The
//! HTML of the demo is compared with a snapshot in `tests/snapshots/`,
//! with its times and font left out.

mod common;

use std::fs;

use common::*;
use tempfile::TempDir;

fn demo() -> (TempDir, std::path::PathBuf) {
    let dir = TempDir::new().unwrap();
    ok(&["init", "p", "--demo"], dir.path());
    let project = dir.path().join("p");
    ok(&["run", "customers"], &project);
    (dir, project)
}

/// The demo with two filler tax ids, a wrong check letter and a review
/// rule, so every kind of severity shows.
fn demo_with_problems() -> (TempDir, std::path::PathBuf) {
    let (dir, project) = demo();
    let billing = project.join("data/billing.csv");
    let text = fs::read_to_string(&billing).unwrap();
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    for line in [3, 4] {
        let mut fields: Vec<&str> = lines[line].split(';').collect();
        fields[2] = "B00000000";
        lines[line] = fields.join(";");
    }
    lines[5] = lines[5].replacen("B00002113", "B00002114", 1);
    fs::write(&billing, lines.join("\n") + "\n").unwrap();
    let rules = project.join("rules/customers.yaml");
    let text = fs::read_to_string(&rules).unwrap();
    fs::write(
        &rules,
        text.replace(
            "survivorship:",
            "  - name: same_city\n    when: [equal(city)]\n    action: review\nsurvivorship:",
        ),
    )
    .unwrap();
    ok(&["run", "customers"], &project);
    (dir, project)
}

/// `html` without what changes from one run to another: times and the
/// font, which is long and always the same.
fn stable(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(at) = rest.find("base64,") {
        out.push_str(&rest[..at + 7]);
        let end = rest[at..].find(')').map_or(rest.len(), |end| at + end);
        out.push('…');
        rest = &rest[end..];
    }
    out.push_str(rest);
    let mut lines: Vec<String> = Vec::new();
    for line in out.lines() {
        let line = if line.starts_with("<p>demo · Domain customers") {
            line.split(" · 20").next().unwrap_or(line).to_string() + " · <ran_at></p>"
        } else if line.starts_with("<footer>") {
            "<footer><generated></footer>".to_string()
        } else {
            line.to_string()
        };
        lines.push(line);
    }
    lines.join("\n") + "\n"
}

#[test]
fn the_report_of_the_demo() {
    let (_dir, project) = demo_with_problems();
    let text = ok(&["diagnose", "customers", "--lang", "en"], &project);
    assert!(text.contains("D_PLACEHOLDER_TAX_ID"), "{text}");
    assert!(text.contains("Report in "), "{text}");
    let html = fs::read_to_string(project.join(".fita/customers/report.html")).unwrap();
    assert!(html.len() < fita_report::MAX_BYTES);
    assert!(!html.contains("src=\"http") && !html.contains("url(http"));
    assert_snapshot("diagnose_demo_html", &stable(&html));
}

#[test]
fn json_has_the_findings_and_the_summary() {
    let (_dir, project) = demo_with_problems();
    let diagnosis = json(&["diagnose", "customers"], &project);
    assert_eq!(diagnosis["schema_version"], 1);
    assert_eq!(diagnosis["summary"]["records"], 55);
    assert_eq!(diagnosis["summary"]["golden_records"], 40);
    let codes: Vec<&str> = diagnosis["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["code"].as_str().unwrap())
        .collect();
    assert_eq!(codes[0], "D_PLACEHOLDER_TAX_ID");
    assert!(codes.contains(&"D_PENDING_REVIEW"));
    // Without --out, --output json writes no HTML.
    assert!(!project.join(".fita/customers/report.html").exists());
}

#[test]
fn out_json_and_lang() {
    let (dir, project) = demo();
    let html = dir.path().join("informe.html");
    let json_file = dir.path().join("informe.json");
    ok(
        &[
            "diagnose",
            "customers",
            "--out",
            html.to_str().unwrap(),
            "--json",
            json_file.to_str().unwrap(),
            "--lang",
            "es",
        ],
        &project,
    );
    let page = fs::read_to_string(&html).unwrap();
    assert!(page.contains("<html lang=\"es\">"));
    assert!(page.contains("Tus 2 fuentes contienen 55 registros"));
    let saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&json_file).unwrap()).unwrap();
    assert_eq!(saved["schema_version"], 1);
    assert_eq!(saved["domain"], "customers");
}

#[test]
fn fail_on_exits_with_3() {
    let (_dir, project) = demo();
    let output = fita(
        &["diagnose", "customers", "--fail-on", "critical"],
        &project,
    );
    assert_eq!(output.status.code(), Some(0));
    let (_dir, project) = demo_with_problems();
    let output = fita(
        &["diagnose", "customers", "--fail-on", "critical"],
        &project,
    );
    assert_eq!(output.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&output.stderr).contains("1 critical finding(s)"));
}

#[test]
fn mask_personal_masks_the_report() {
    let (_dir, project) = demo_with_problems();
    ok(
        &["diagnose", "customers", "--mask-personal", "--lang", "en"],
        &project,
    );
    let html = fs::read_to_string(project.join(".fita/customers/report.html")).unwrap();
    assert!(html.contains("Personal values are masked in this report."));
    assert!(!html.contains("administracion@"));
    assert!(!html.contains("id=\"hide-values\""));
}

#[test]
fn it_needs_a_run() {
    let dir = TempDir::new().unwrap();
    ok(&["init", "p", "--demo"], dir.path());
    let output = fita(&["diagnose", "customers"], &dir.path().join("p"));
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("fita run customers"));
}
