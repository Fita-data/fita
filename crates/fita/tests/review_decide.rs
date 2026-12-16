//! `fita review accept` and `reject`: by the id of a queued pair, or by any
//! two records of the last run. The decision goes to
//! `decisions/<domain>.yaml` and the next run applies it.

mod common;

use common::review::*;
use common::*;

fn decide(verdict: &str, pair: &[&str]) -> Vec<String> {
    let mut args = vec![
        "review".to_string(),
        verdict.to_string(),
        "suppliers".to_string(),
    ];
    args.extend(pair.iter().map(|part| part.to_string()));
    args.extend(["--project".to_string(), "p".to_string()]);
    args
}

fn args(owned: &[String]) -> Vec<&str> {
    owned.iter().map(String::as_str).collect()
}

// By id

#[test]
fn accepting_a_conflict_merges_it_on_the_next_run() {
    let dir = project_run();
    let id = id_of(&json(LIST, dir.path()), "same_name");
    let mut command = decide("accept", &[&id]);
    command.extend(["--note".into(), "same company, two refs".into()]);
    let accepted = ok(&args(&command), dir.path());
    assert!(
        accepted.contains(&format!("Accepted {id}: erp/A + erp/B")),
        "{accepted}"
    );
    let file = decisions(dir.path());
    assert!(file.contains("verdict: accept"), "{file}");
    assert!(file.contains("note: \"same company, two refs\""), "{file}");
    assert!(file.contains(&format!("by: \"{TEST_USER}\"")), "{file}");

    // Decided, not applied yet.
    let list = json(LIST, dir.path());
    assert_eq!(list["pending"].as_array().unwrap().len(), 1);
    assert_eq!(list["decided_since_last_run"], 1);

    let summary = json(RUN, dir.path());
    assert_eq!(summary["decisions"]["applied"], 1);
    assert_eq!(summary["links_by_rule"]["manual"], 1);
    assert_eq!(summary["merged_master_records"], 1);
    assert_eq!(summary["review"]["items"], 1);
}

#[test]
fn rejecting_keeps_a_pair_apart_and_out_of_the_queue() {
    let dir = project_run();
    let list = json(LIST, dir.path());
    for rule in ["same_name", "similar_name"] {
        let id = id_of(&list, rule);
        let rejected = json(&args(&decide("reject", &[&id])), dir.path());
        assert_eq!(rejected["verdict"], "reject");
        assert_eq!(rejected["id"], id.as_str());
    }
    let summary = json(RUN, dir.path());
    assert_eq!(summary["decisions"]["applied"], 2);
    assert_eq!(summary["merged_master_records"], 0);
    assert_eq!(summary["review"]["items"], 0);
    let list = ok(LIST, dir.path());
    assert!(
        list.contains("No pairs of suppliers waiting for review"),
        "{list}"
    );
}

// By records

#[test]
fn a_pair_keep_apart_never_queues_can_be_accepted_by_its_records() {
    let dir = project_with(&format!("{RULES}    on_conflict: keep_apart\n"));
    ok(RUN, dir.path());
    let accepted = json(
        &args(&decide("accept", &["--left", "erp/B", "--right", "erp/A"])),
        dir.path(),
    );
    assert_eq!(accepted["left"], "erp/A", "pairs put the smaller key first");
    assert_eq!(accepted["right"], "erp/B");

    let summary = json(RUN, dir.path());
    assert_eq!(summary["links_by_rule"]["manual"], 1);
    assert_eq!(summary["merged_master_records"], 1);
}

#[test]
fn two_records_a_rule_merged_can_be_split() {
    let dir =
        project_with("domain: suppliers\nrules:\n  - name: same_name\n    when: [equal(name)]\n");
    assert_eq!(json(RUN, dir.path())["merged_master_records"], 1);
    ok(
        &args(&decide("reject", &["--left", "erp/A", "--right", "erp/B"])),
        dir.path(),
    );
    let summary = json(RUN, dir.path());
    assert_eq!(summary["merged_master_records"], 0);
    assert_eq!(summary["decisions"]["blocked_links"], 1);
}

// Mistakes

#[test]
fn the_pair_is_named_by_an_id_or_by_two_records() {
    let dir = project_run();
    for pair in [
        vec![],
        vec!["--left", "erp/A"],
        vec!["--right", "erp/B"],
        vec!["627c9f76d2df", "--left", "erp/A", "--right", "erp/B"],
        vec!["sup_00001"],
        vec!["--left", "erp", "--right", "erp/B"],
    ] {
        let output = fita(&args(&decide("accept", &pair)), dir.path());
        assert_eq!(output.status.code(), Some(2), "{pair:?}");
    }
}

#[test]
fn unknown_pairs_are_explained() {
    let dir = project_run();
    let error = fails(&args(&decide("accept", &["000000000001"])), dir.path());
    assert!(
        error.contains("suppliers has no review item 000000000001, see `fita review list suppliers --project p`"),
        "{error}"
    );
    let error = fails(
        &args(&decide("accept", &["--left", "erp/A", "--right", "erp/Z"])),
        dir.path(),
    );
    assert!(
        error.contains("the last run of suppliers did not read erp/Z"),
        "{error}"
    );
    let error = fails(
        &args(&decide("accept", &["--left", "erp/A", "--right", "erp/A"])),
        dir.path(),
    );
    assert!(
        error.contains("a pair needs two different records"),
        "{error}"
    );
}

#[test]
fn a_pair_is_decided_once_and_never_against_other_decisions() {
    let dir = project_run();
    let id = id_of(&json(LIST, dir.path()), "same_name");
    ok(&args(&decide("accept", &[&id])), dir.path());
    let error = fails(&args(&decide("reject", &[&id])), dir.path());
    assert!(
        error.contains("erp/A + erp/B already has a decision"),
        "{error}"
    );

    // A~B and B~C accepted: rejecting A and C contradicts them.
    ok(
        &args(&decide("accept", &["--left", "erp/B", "--right", "erp/C"])),
        dir.path(),
    );
    let error = fails(
        &args(&decide("reject", &["--left", "erp/A", "--right", "erp/C"])),
        dir.path(),
    );
    assert!(error.contains("contradicts other decisions"), "{error}");
}
