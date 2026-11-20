//! `fita run` warns about conflicts and points to the queue, and `fita
//! review list` shows why each pair is there and both records' values.

mod common;

use std::fs;

use common::review::*;
use common::*;
use serde_json::Value;

#[test]
fn a_run_warns_about_conflicts_and_points_to_the_queue() {
    let dir = project_with(RULES);
    let run = ok(RUN, dir.path());
    assert!(
        run.contains("warning: rules \"same_name\" and \"different_ref\" disagree on 1 pair(s)"),
        "{run}"
    );
    assert!(
        run.contains("give \"different_ref\" on_conflict: keep_apart if it is always right"),
        "{run}"
    );
    assert!(
        run.contains("Sent 2 pair(s) to review: same_name 1, similar_name 1; see fita review list suppliers --project p"),
        "{run}"
    );
    let summary = json(RUN, dir.path());
    assert_eq!(
        summary["review"]["conflicts"]["same_name"]["different_ref"],
        1
    );
    assert_eq!(summary["review"]["items"], 2);
}

#[test]
fn keep_apart_silences_the_conflict() {
    let dir = project_with(&format!("{RULES}    on_conflict: keep_apart\n"));
    let run = ok(RUN, dir.path());
    assert!(!run.contains("disagree"), "{run}");
    assert!(
        run.contains("Rule \"different_ref\" kept 1 link(s) apart"),
        "{run}"
    );
    let list = json(LIST, dir.path());
    let pending = list["pending"].as_array().unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0]["rule"], "similar_name");
}

#[test]
fn the_list_shows_why_each_pair_is_there_and_both_records() {
    let dir = project_run();
    let list = ok(LIST, dir.path());
    assert!(
        list.contains("2 pair(s) of suppliers waiting for review"),
        "{list}"
    );
    assert!(list.contains("erp/A + erp/B"), "{list}");
    assert!(
        list.contains("rule \"same_name\" (confidence 0.9) merges them, but never_merge rule \"different_ref\" keeps them apart"),
        "{list}"
    );
    assert!(
        list.contains("rule \"similar_name\" (confidence 0.7) sent them to review"),
        "{list}"
    );
    // Values side by side, with the differing ones marked.
    let line = list.lines().find(|line| line.contains("R-001")).unwrap();
    assert!(line.trim_start().starts_with("* ref"), "{line}");
    assert!(line.contains("R-002"), "{line}");
    let line = list.lines().find(|line| line.contains("(empty)"));
    assert!(
        line.is_none(),
        "C and D both lack a ref: no row for it\n{list}"
    );
    assert!(
        list.contains("fita review accept suppliers <id> --project p"),
        "{list}"
    );
}

#[test]
fn the_json_list_has_the_values_highest_confidence_first() {
    let dir = project_run();
    let list = json(LIST, dir.path());
    let pending = list["pending"].as_array().unwrap();
    assert_eq!(pending.len(), 2);
    assert_eq!(pending[0]["rule"], "same_name");
    assert_eq!(pending[0]["never_merge"], "different_ref");
    assert_eq!(pending[0]["left"], "erp/A");
    assert_eq!(pending[0]["left_values"]["ref"], "R-001");
    assert_eq!(pending[0]["right_values"]["ref"], "R-002");
    assert_eq!(pending[1]["rule"], "similar_name");
    assert_eq!(pending[1]["never_merge"], Value::Null);
    assert_eq!(list["decided_since_last_run"], 0);
}

#[test]
fn listing_needs_a_run_and_a_known_domain() {
    let dir = project_with(RULES);
    let error = fails(LIST, dir.path());
    assert!(
        error.contains("run `fita run suppliers --project p` first"),
        "{error}"
    );

    ok(RUN, dir.path());
    let error = fails(
        &["review", "list", "customers", "--project", "p"],
        dir.path(),
    );
    assert!(error.contains("no domain called \"customers\""), "{error}");
    // The run wrote no decisions file.
    assert!(!fs::exists(dir.path().join("p/decisions")).unwrap());
}
