//! `DecisionFiles`, the decision log of a project: what it writes to
//! `decisions/<domain>.yaml` is what loading reads back.

mod common;

use chrono::{TimeZone, Utc};
use fita_config::{decisions_file, load, DecisionFiles};
use fita_core::{Decision, DecisionLog, RecordPair, StoreError, Verdict};

use common::*;

fn decision(a: &str, b: &str, verdict: Verdict) -> Decision {
    Decision {
        pair: RecordPair::new(a.parse().unwrap(), b.parse().unwrap()).unwrap(),
        verdict,
        rule: None,
        decided_at: None,
        note: None,
    }
}

fn loaded(dir: &std::path::Path) -> Vec<Decision> {
    load(dir)
        .unwrap()
        .decisions_of("customers")
        .map(|set| set.decisions.clone())
        .unwrap_or_default()
}

#[test]
fn the_file_of_a_domain_is_in_the_decisions_folder() {
    assert_eq!(
        decisions_file("customers"),
        std::path::Path::new("decisions/customers.yaml")
    );
}

#[test]
fn appending_creates_the_file() {
    let dir = project(&valid_files());
    let first = decision("billing/1", "crm/C-1", Verdict::Accept);
    DecisionFiles::new(dir.path())
        .append("customers", &first)
        .unwrap();
    assert_eq!(loaded(dir.path()), vec![first]);
}

#[test]
fn appending_keeps_earlier_decisions_in_order() {
    let dir = project(&valid_files());
    let mut log = DecisionFiles::new(dir.path());
    let decisions = [
        decision("billing/1", "crm/C-1", Verdict::Accept),
        decision("billing/2", "crm/C-2", Verdict::Reject),
    ];
    for each in &decisions {
        log.append("customers", each).unwrap();
    }
    assert_eq!(loaded(dir.path()), decisions);
}

#[test]
fn appending_keeps_every_field_even_with_quotes() {
    let dir = project(&valid_files());
    let full = Decision {
        rule: Some("same_name".into()),
        decided_at: Some(Utc.with_ymd_and_hms(2026, 1, 5, 10, 0, 0).unwrap()),
        note: Some("confirmed by phone: \"yes\", #1".into()),
        ..decision("billing/1", "crm/C-1", Verdict::Accept)
    };
    DecisionFiles::new(dir.path())
        .append("customers", &full)
        .unwrap();
    assert_eq!(loaded(dir.path()), vec![full]);
}

#[test]
fn appending_to_a_hand_written_file_keeps_its_decisions() {
    let dir = project(&with(
        "decisions/customers.yaml",
        "domain: customers\ndecisions:\n  - { left: billing/1, right: crm/C-1, verdict: accept }\n",
    ));
    DecisionFiles::new(dir.path())
        .append(
            "customers",
            &decision("billing/2", "crm/C-2", Verdict::Reject),
        )
        .unwrap();
    assert_eq!(loaded(dir.path()).len(), 2);
}

#[test]
fn appending_to_a_broken_file_fails_and_leaves_it_alone() {
    let broken =
        "domain: customers\ndecisions:\n  - { left: nope, right: crm/C-1, verdict: accept }\n";
    let dir = project(&with("decisions/customers.yaml", broken));
    let error = DecisionFiles::new(dir.path())
        .append(
            "customers",
            &decision("billing/2", "crm/C-2", Verdict::Reject),
        )
        .unwrap_err();
    assert!(matches!(error, StoreError::Corrupt { .. }), "{error}");
    let text = std::fs::read_to_string(dir.path().join("decisions/customers.yaml")).unwrap();
    assert_eq!(text, broken);
}
