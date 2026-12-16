//! `fita explain` (spec 03 §6) on the demo, whose data is synthetic. The
//! text output is compared with the snapshots in `tests/snapshots/`.

mod common;

use std::fs;

use common::*;
use tempfile::TempDir;

/// The demo, run once.
fn demo() -> (TempDir, std::path::PathBuf) {
    let dir = TempDir::new().unwrap();
    ok(&["init", "p", "--demo"], dir.path());
    let project = dir.path().join("p");
    ok(&["run", "customers"], &project);
    (dir, project)
}

#[test]
fn a_golden_record_shows_values_members_and_why_each_link() {
    let (_dir, project) = demo();
    assert_snapshot(
        "explain_master",
        &ok(&["explain", "customers", "cus_00016"], &project),
    );
    let master = json(&["explain", "customers", "cus_00016"], &project);
    assert_eq!(master["schema_version"], 1);
    let condition = &master["links"][0]["conditions"][0];
    assert_eq!(condition["condition"], "equal(email)");
    assert_eq!(condition["holds"], true);
    // JSON keeps the derived attributes the text leaves out.
    assert!(master["values"]["email.domain"].is_object());
}

#[test]
fn a_pair_together_shows_the_path_and_apart_shows_each_rule() {
    let (_dir, project) = demo();
    assert_snapshot(
        "explain_pair_together",
        &ok(
            &[
                "explain",
                "customers",
                "--left",
                "billing/1015",
                "--right",
                "crm/CRM-001",
            ],
            &project,
        ),
    );
    assert_snapshot(
        "explain_pair_apart",
        &ok(
            &[
                "explain",
                "customers",
                "--left",
                "billing/1015",
                "--right",
                "crm/CRM-002",
            ],
            &project,
        ),
    );
}

#[test]
fn a_record_shows_raw_and_normalized_values_masked_when_asked() {
    let (_dir, project) = demo();
    assert_snapshot(
        "explain_record_masked",
        &ok(
            &[
                "explain",
                "customers",
                "--record",
                "crm/CRM-001",
                "--mask-personal",
            ],
            &project,
        ),
    );
    let record = json(
        &[
            "explain",
            "customers",
            "--record",
            "crm/CRM-001",
            "--mask-personal",
        ],
        &project,
    );
    assert_eq!(record["normalized"]["phone.kind"], "mobile");
    assert_eq!(record["normalized"]["email.is_free"], "false");
    assert_ne!(record["normalized"]["email.local"], "administracion");
}

#[test]
fn a_decision_and_a_retired_id_are_explained() {
    let (_dir, project) = demo();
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
    let left = json(
        &["explain", "customers", "--record", "billing/1017"],
        &project,
    );
    let right = json(
        &["explain", "customers", "--record", "billing/1010"],
        &project,
    );
    let pair = json(
        &[
            "explain",
            "customers",
            "--left",
            "billing/1017",
            "--right",
            "billing/1010",
        ],
        &project,
    );
    assert!(pair["review_item"].is_string(), "{pair}");
    ok(
        &[
            "review",
            "accept",
            "customers",
            "--left",
            "billing/1017",
            "--right",
            "billing/1010",
            "--note",
            "Same company, checked by phone",
        ],
        &project,
    );
    ok(&["run", "customers"], &project);

    let text = ok(
        &[
            "explain",
            "customers",
            "--left",
            "billing/1017",
            "--right",
            "billing/1010",
        ],
        &project,
    );
    assert!(text.contains("by decision: accepted on "), "{text}");
    assert!(
        text.contains("\"Same company, checked by phone\""),
        "{text}"
    );

    // One of the two ids was retired and now points to the other.
    let ids = [
        left["master"].as_str().unwrap(),
        right["master"].as_str().unwrap(),
    ];
    let explained: Vec<serde_json::Value> = ids
        .iter()
        .map(|id| json(&["explain", "customers", id], &project))
        .collect();
    let redirected: Vec<_> = explained
        .iter()
        .filter(|master| master.get("redirected_from").is_some())
        .collect();
    assert_eq!(redirected.len(), 1, "{explained:?}");
    assert_eq!(explained[0]["id"], explained[1]["id"]);
}

#[test]
fn changed_rules_are_warned_about() {
    let (_dir, project) = demo();
    let rules = project.join("rules/customers.yaml");
    let text = fs::read_to_string(&rules).unwrap();
    fs::write(&rules, text.replace("confidence: 0.9", "confidence: 0.8")).unwrap();
    let text = ok(&["explain", "customers", "cus_00016"], &project);
    assert!(text.contains("rules changed since the last run"), "{text}");
}

#[test]
fn unknown_ids_records_and_unrun_domains_fail() {
    let (dir, project) = demo();
    let error = fails(&["explain", "customers", "cus_99999"], &project);
    assert!(error.contains("no golden record \"cus_99999\""), "{error}");
    let error = fails(&["explain", "customers", "--record", "crm/NOPE"], &project);
    assert!(error.contains("no record crm/NOPE"), "{error}");
    let error = fails(&["explain", "customers", "--record", "nope"], &project);
    assert!(error.contains("source/id"), "{error}");
    let error = fails(
        &[
            "explain",
            "customers",
            "--left",
            "crm/CRM-001",
            "--right",
            "crm/CRM-001",
        ],
        &project,
    );
    assert!(error.contains("same record twice"), "{error}");
    let error = fails(&["explain", "providers", "cus_00001"], &project);
    assert!(error.contains("providers"), "{error}");

    ok(&["init", "q", "--demo"], dir.path());
    let output = fita(
        &["explain", "customers", "cus_00001"],
        &dir.path().join("q"),
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("fita run customers"));
}
