//! What a new decision must respect: a pair is decided once, and decisions
//! never contradict each other, directly or through other records.

use fita_config::{DecisionError, DecisionSet};
use fita_core::{Decision, RecordPair, Verdict};

fn pair(a: &str, b: &str) -> RecordPair {
    RecordPair::new(a.parse().unwrap(), b.parse().unwrap()).unwrap()
}

fn decision(a: &str, b: &str, verdict: Verdict) -> Decision {
    Decision {
        pair: pair(a, b),
        verdict,
        rule: None,
        decided_at: None,
        note: None,
        decided_by: None,
    }
}

fn set(decisions: &[Decision]) -> DecisionSet {
    DecisionSet {
        domain: "customers".into(),
        decisions: decisions.to_vec(),
    }
}

#[test]
fn any_decision_fits_an_empty_set() {
    let empty = DecisionSet::empty("customers");
    for verdict in [Verdict::Accept, Verdict::Reject] {
        assert_eq!(empty.check(&decision("crm/1", "crm/2", verdict)), Ok(()));
    }
}

#[test]
fn a_pair_is_decided_once_whatever_the_verdict() {
    let set = set(&[decision("crm/1", "crm/2", Verdict::Accept)]);
    assert!(set.contains(&pair("crm/2", "crm/1")));
    assert_eq!(
        set.check(&decision("crm/2", "crm/1", Verdict::Reject)),
        Err(DecisionError::AlreadyDecided(Box::new(pair(
            "crm/1", "crm/2"
        ))))
    );
}

#[test]
fn a_reject_cannot_split_an_accepted_chain() {
    let set = set(&[
        decision("crm/1", "crm/2", Verdict::Accept),
        decision("crm/2", "crm/3", Verdict::Accept),
    ]);
    assert_eq!(
        set.check(&decision("crm/1", "crm/3", Verdict::Reject)),
        Err(DecisionError::Contradicts {
            pair: Box::new(pair("crm/1", "crm/3")),
            rejected: Box::new(pair("crm/1", "crm/3")),
        })
    );
}

#[test]
fn an_accept_cannot_join_a_rejected_pair() {
    let set = set(&[
        decision("crm/2", "crm/3", Verdict::Reject),
        decision("crm/1", "crm/3", Verdict::Accept),
    ]);
    assert_eq!(
        set.check(&decision("crm/1", "crm/2", Verdict::Accept)),
        Err(DecisionError::Contradicts {
            pair: Box::new(pair("crm/1", "crm/2")),
            rejected: Box::new(pair("crm/2", "crm/3")),
        })
    );
}

#[test]
fn unrelated_decisions_fit() {
    let set = set(&[
        decision("crm/1", "crm/2", Verdict::Accept),
        decision("crm/3", "crm/4", Verdict::Reject),
    ]);
    assert_eq!(
        set.check(&decision("crm/2", "crm/3", Verdict::Reject)),
        Ok(())
    );
    assert_eq!(
        set.check(&decision("crm/4", "crm/5", Verdict::Accept)),
        Ok(())
    );
}
