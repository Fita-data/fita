//! `ReviewService`: listing the pairs waiting for review, and deciding an
//! item of the queue or any two records of the last run. The next run
//! applies the decision ahead of every rule.

mod common;

use std::path::Path;

use chrono::{DateTime, TimeZone, Utc};
use common::*;
use fita_config::{DecisionError, DecisionFiles};
use fita_core::{Decision, DecisionLog, RecordKey, Store, StoreError, Verdict};
use fita_engine::{Clock, ReviewError, ReviewService, ReviewTarget};
use fita_store::MemoryStore;

/// A decision log that keeps decisions in memory, or fails every write.
#[derive(Default)]
struct MemoryLog {
    written: Vec<(String, Decision)>,
    broken: bool,
}

impl DecisionLog for MemoryLog {
    fn append(&mut self, domain: &str, decision: &Decision) -> Result<(), StoreError> {
        if self.broken {
            return Err(StoreError::Corrupt {
                path: "decisions".into(),
                message: "broken on purpose".into(),
            });
        }
        self.written.push((domain.to_string(), decision.clone()));
        Ok(())
    }
}

struct FixedClock(DateTime<Utc>);

impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        self.0
    }
}

fn key(id: &str) -> RecordKey {
    RecordKey::new("erp", id)
}

/// Runs the conflict project once and returns its folder and store.
fn after_one_run() -> (tempfile::TempDir, MemoryStore) {
    let dir = write_project(CSV, CONFLICT_RULES);
    let mut store = MemoryStore::new();
    run(dir.path(), &mut store);
    (dir, store)
}

/// Decides `target` in the project in `dir`, writing to its decisions file.
fn decide(
    dir: &Path,
    store: &MemoryStore,
    target: ReviewTarget,
    verdict: Verdict,
) -> Result<Decision, ReviewError> {
    let project = fita_config::load(dir).unwrap();
    ReviewService::new(&project, store).decide(
        &mut DecisionFiles::new(dir),
        "suppliers",
        target,
        verdict,
        Some("checked with purchasing".into()),
    )
}

fn queued_id(store: &MemoryStore) -> ReviewTarget {
    ReviewTarget::Item(store.review_items("suppliers").unwrap()[0].id())
}

// Listing

#[test]
fn pending_pairs_come_with_both_records() {
    let (dir, store) = after_one_run();
    let project = fita_config::load(dir.path()).unwrap();
    let pending = ReviewService::new(&project, &store)
        .pending("suppliers")
        .unwrap();
    assert_eq!(pending.len(), 1);
    let (left, right) = (
        pending[0].left.as_ref().unwrap(),
        pending[0].right.as_ref().unwrap(),
    );
    assert_eq!(left.key, key("1"));
    assert_eq!(left.value("tax_id"), Some("B82135765"));
    assert_eq!(right.value("tax_id"), Some("B00001008"));
}

#[test]
fn a_record_in_several_pending_pairs_is_shown_in_each() {
    let csv = "id,cif,nombre\n1,,Suministros Inventados SL\n2,,Suministros Inventadas SA\n3,,Suministros Inventivos SA\n";
    let rules = "domain: suppliers\nrules:\n  - name: similar_name\n    when: [prefix(name, 11)]\n    action: review\n";
    let dir = write_project(csv, rules);
    let mut store = MemoryStore::new();
    run(dir.path(), &mut store);
    let project = fita_config::load(dir.path()).unwrap();
    let pending = ReviewService::new(&project, &store)
        .pending("suppliers")
        .unwrap();
    assert_eq!(pending.len(), 3);
    assert!(pending
        .iter()
        .all(|review| review.left.is_some() && review.right.is_some()));
}

#[test]
fn pairs_decided_since_the_last_run_are_no_longer_pending() {
    let (dir, store) = after_one_run();
    decide(dir.path(), &store, queued_id(&store), Verdict::Accept).unwrap();
    let project = fita_config::load(dir.path()).unwrap();
    assert!(ReviewService::new(&project, &store)
        .pending("suppliers")
        .unwrap()
        .is_empty());
}

// Deciding a queued pair

#[test]
fn accepting_a_queued_conflict_merges_it_on_the_next_run() {
    let (dir, mut store) = after_one_run();
    let decision = decide(dir.path(), &store, queued_id(&store), Verdict::Accept).unwrap();
    assert_eq!(decision.rule.as_deref(), Some("same_name"));

    let summary = run(dir.path(), &mut store);
    assert_eq!(members(&store), vec![erp(&["1", "2"]), erp(&["3"])]);
    assert_eq!(summary.decisions.applied, 1);
    assert_eq!(summary.links_by_rule["manual"], 1);
    assert_eq!(summary.review.items, 0);
}

#[test]
fn rejecting_a_queued_conflict_takes_it_out_of_the_queue() {
    let (dir, mut store) = after_one_run();
    decide(dir.path(), &store, queued_id(&store), Verdict::Reject).unwrap();
    let summary = run(dir.path(), &mut store);
    assert_eq!(members(&store), vec![erp(&["1"]), erp(&["2"]), erp(&["3"])]);
    assert_eq!(summary.review.items, 0);
}

// Deciding any two records

#[test]
fn a_pair_a_keep_apart_rule_never_queues_can_be_accepted_by_its_records() {
    let rules = format!("{CONFLICT_RULES}    on_conflict: keep_apart\n");
    let dir = write_project(CSV, &rules);
    let mut store = MemoryStore::new();
    run(dir.path(), &mut store);
    assert!(store.review_items("suppliers").unwrap().is_empty());

    let target = ReviewTarget::Records(key("2"), key("1"));
    let decision = decide(dir.path(), &store, target, Verdict::Accept).unwrap();
    assert_eq!(decision.rule, None, "it was not in the queue");

    run(dir.path(), &mut store);
    assert_eq!(members(&store), vec![erp(&["1", "2"]), erp(&["3"])]);
}

#[test]
fn two_records_a_rule_merged_can_be_split_by_rejecting_them() {
    let rules = "domain: suppliers\nrules:\n  - name: same_name\n    when: [equal(name)]\n";
    let dir = write_project(CSV, rules);
    let mut store = MemoryStore::new();
    run(dir.path(), &mut store);
    assert_eq!(members(&store), vec![erp(&["1", "2"]), erp(&["3"])]);

    let target = ReviewTarget::Records(key("1"), key("2"));
    decide(dir.path(), &store, target, Verdict::Reject).unwrap();
    run(dir.path(), &mut store);
    assert_eq!(members(&store), vec![erp(&["1"]), erp(&["2"]), erp(&["3"])]);
}

#[test]
fn naming_a_queued_pair_by_its_records_keeps_its_rule() {
    let (dir, store) = after_one_run();
    let target = ReviewTarget::Records(key("1"), key("2"));
    let decision = decide(dir.path(), &store, target, Verdict::Reject).unwrap();
    assert_eq!(decision.rule.as_deref(), Some("same_name"));
}

// What is written

#[test]
fn the_decision_is_dated_by_the_clock_and_written_once() {
    let (dir, store) = after_one_run();
    let project = fita_config::load(dir.path()).unwrap();
    let at = Utc.with_ymd_and_hms(2026, 3, 5, 12, 0, 0).unwrap();
    let clock = FixedClock(at);
    let mut log = MemoryLog::default();
    let decision = ReviewService::new(&project, &store)
        .with_clock(&clock)
        .decide(
            &mut log,
            "suppliers",
            queued_id(&store),
            Verdict::Accept,
            Some("  ".into()),
        )
        .unwrap();
    assert_eq!(decision.decided_at, Some(at));
    assert_eq!(decision.note, None, "a blank note is left out");
    assert_eq!(log.written, vec![("suppliers".to_string(), decision)]);
}

#[test]
fn a_failing_log_is_reported() {
    let (dir, store) = after_one_run();
    let project = fita_config::load(dir.path()).unwrap();
    let mut log = MemoryLog {
        broken: true,
        ..MemoryLog::default()
    };
    let error = ReviewService::new(&project, &store)
        .decide(
            &mut log,
            "suppliers",
            queued_id(&store),
            Verdict::Accept,
            None,
        )
        .unwrap_err();
    assert!(matches!(error, ReviewError::Store(_)), "{error}");
}

// Mistakes, which write nothing

#[test]
fn mistakes_are_errors_and_write_nothing() {
    let (dir, store) = after_one_run();
    let project = fita_config::load(dir.path()).unwrap();
    let service = ReviewService::new(&project, &store);
    let mut log = MemoryLog::default();
    let mut attempt = |domain: &str, target: ReviewTarget| {
        service
            .decide(&mut log, domain, target, Verdict::Accept, None)
            .unwrap_err()
    };

    let unknown_id = ReviewTarget::Item("000000000001".parse().unwrap());
    assert!(matches!(
        attempt("suppliers", unknown_id),
        ReviewError::UnknownReviewItem { .. }
    ));
    let unknown_record = ReviewTarget::Records(key("1"), key("99"));
    assert!(matches!(
        attempt("suppliers", unknown_record),
        ReviewError::UnknownRecord { ref record, .. } if *record == key("99")
    ));
    let same_record = ReviewTarget::Records(key("1"), key("1"));
    assert!(matches!(
        attempt("suppliers", same_record),
        ReviewError::Pair(_)
    ));
    assert!(matches!(
        attempt("customers", ReviewTarget::Records(key("1"), key("2"))),
        ReviewError::UnknownDomain(_)
    ));
    assert!(log.written.is_empty());
}

#[test]
fn a_pair_cannot_be_decided_twice() {
    let (dir, store) = after_one_run();
    decide(dir.path(), &store, queued_id(&store), Verdict::Accept).unwrap();
    let error = decide(dir.path(), &store, queued_id(&store), Verdict::Reject).unwrap_err();
    assert!(
        matches!(
            error,
            ReviewError::Decision(DecisionError::AlreadyDecided(_))
        ),
        "{error}"
    );
}

#[test]
fn a_decision_cannot_contradict_earlier_ones() {
    // 1 and 2 accepted, 2 and 3 accepted: rejecting 1 and 3 contradicts them.
    let (dir, store) = after_one_run();
    for (left, right) in [("1", "2"), ("2", "3")] {
        let target = ReviewTarget::Records(key(left), key(right));
        decide(dir.path(), &store, target, Verdict::Accept).unwrap();
    }
    let target = ReviewTarget::Records(key("1"), key("3"));
    let error = decide(dir.path(), &store, target, Verdict::Reject).unwrap_err();
    assert!(
        matches!(
            error,
            ReviewError::Decision(DecisionError::Contradicts { .. })
        ),
        "{error}"
    );
}
