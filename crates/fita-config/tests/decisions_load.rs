//! Loading `decisions/<domain>.yaml`: each entry, its records' sources, and
//! the decisions of a file against each other.

mod common;

use chrono::{TimeZone, Utc};
use fita_core::{RecordKey, RecordPair, Verdict};

use common::*;

const PATH: &str = "decisions/customers.yaml";

/// A decisions file for customers with one entry per line of `entries`.
fn file(entries: &[&str]) -> &'static str {
    let mut text = String::from("domain: customers\ndecisions:\n");
    for entry in entries {
        text.push_str(&format!("  - {entry}\n"));
    }
    Box::leak(text.into_boxed_str())
}

fn errors_for(entries: &[&str]) -> Vec<String> {
    load_errors(&with(PATH, file(entries)))
}

#[test]
fn a_decision_file_loads() {
    let decisions = "\
domain: customers
decisions:
  - left: billing/1
    right: crm/C-1
    verdict: accept
    rule: same_name
    at: \"2026-01-05T10:00:00Z\"
    note: confirmed by phone
";
    let project = load_ok(&with(PATH, decisions));
    let set = project.decisions_of("customers").unwrap();
    assert_eq!(set.decisions.len(), 1);
    let found = &set.decisions[0];
    assert_eq!(
        found.pair,
        RecordPair::new(RecordKey::new("billing", "1"), RecordKey::new("crm", "C-1")).unwrap()
    );
    assert_eq!(found.verdict, Verdict::Accept);
    assert_eq!(found.rule.as_deref(), Some("same_name"));
    assert_eq!(
        found.decided_at,
        Some(Utc.with_ymd_and_hms(2026, 1, 5, 10, 0, 0).unwrap())
    );
    assert_eq!(found.note.as_deref(), Some("confirmed by phone"));
}

#[test]
fn a_decision_needs_only_the_pair_and_the_verdict() {
    let project = load_ok(&with(
        PATH,
        file(&["{ left: billing/1, right: crm/C-1, verdict: reject }"]),
    ));
    let found = &project.decisions_of("customers").unwrap().decisions[0];
    assert_eq!(found.verdict, Verdict::Reject);
    assert_eq!(
        (&found.rule, found.decided_at, &found.note),
        (&None, None, &None)
    );
}

#[test]
fn a_project_without_decisions_has_none() {
    assert!(load_ok(&valid_files()).decisions_of("customers").is_none());
}

#[test]
fn unknown_domains_are_an_error() {
    let errors = load_errors(&with(PATH, "domain: suppliers\ndecisions: []\n"));
    assert_has(
        &errors,
        "decisions/customers.yaml: unknown domain \"suppliers\"",
    );
}

#[test]
fn a_domain_cannot_have_two_decisions_files() {
    let mut files = with(PATH, "domain: customers\ndecisions: []\n");
    files.push(("decisions/more.yaml", "domain: customers\ndecisions: []\n"));
    assert_has(
        &load_errors(&files),
        "domain \"customers\" has more than one decisions file",
    );
}

#[test]
fn bad_fields_are_errors_at_their_entry() {
    for (entry, expected) in [
        (
            "{ left: billing-1, right: crm/C-1, verdict: accept }",
            "left \"billing-1\" must be written source/id",
        ),
        (
            "{ left: billing/1, right: crm/C-1, verdict: maybe }",
            "unknown verdict \"maybe\", use accept or reject",
        ),
        (
            "{ left: billing/1, right: billing/1, verdict: accept }",
            "left and right are both billing/1",
        ),
        (
            "{ left: billing/1, right: crm/C-1, verdict: accept, at: not-a-date }",
            "at \"not-a-date\" is not a valid date and time",
        ),
        (
            "{ left: erp/1, right: crm/C-1, verdict: accept }",
            "source \"erp\" does not exist in domain \"customers\"",
        ),
    ] {
        assert_has(
            &errors_for(&[entry]),
            &format!("decisions/customers.yaml:3:5: {expected}"),
        );
    }
}

#[test]
fn every_bad_field_of_an_entry_is_reported() {
    let errors = errors_for(&["{ left: x, right: y, verdict: maybe }"]);
    assert_has(&errors, "left \"x\" must be written source/id");
    assert_has(&errors, "right \"y\" must be written source/id");
    assert_has(&errors, "unknown verdict \"maybe\"");
}

#[test]
fn a_pair_cannot_be_decided_twice_in_one_file() {
    let errors = errors_for(&[
        "{ left: billing/1, right: crm/C-1, verdict: accept }",
        "{ left: crm/C-1, right: billing/1, verdict: reject }",
    ]);
    assert_has(
        &errors,
        "decisions/customers.yaml:4:5: billing/1 + crm/C-1 already has a decision in this file",
    );
}

#[test]
fn a_reject_cannot_contradict_an_accepted_chain() {
    // The rejection comes first: order does not matter.
    let errors = errors_for(&[
        "{ left: billing/1, right: billing/2, verdict: reject }",
        "{ left: billing/1, right: crm/C-1, verdict: accept }",
        "{ left: crm/C-1, right: billing/2, verdict: accept }",
    ]);
    assert_has(
        &errors,
        "decisions/customers.yaml:3:5: billing/1 + billing/2 is rejected, but accepted pairs in this file put its records in one golden record",
    );
}
