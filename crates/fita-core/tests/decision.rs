//! Manual decisions about pairs of records.

use fita_core::{Decision, RecordKey, RecordPair, Verdict};
use jiff::Timestamp;

fn key(text: &str) -> RecordKey {
    text.parse().unwrap()
}

fn pair(a: &str, b: &str) -> RecordPair {
    RecordPair::new(key(a), key(b)).unwrap()
}

#[test]
fn verdicts_serialize_in_snake_case() {
    assert_eq!(
        serde_json::to_string(&Verdict::Accept).unwrap(),
        r#""accept""#
    );
    assert_eq!(
        serde_json::to_string(&Verdict::Reject).unwrap(),
        r#""reject""#
    );
}

#[test]
fn decisions_round_trip_through_json() {
    let decision = Decision {
        pair: pair("billing/3", "crm/C-4"),
        verdict: Verdict::Reject,
        rule: Some("similar_name".into()),
        decided_at: Some("2026-03-05T12:00:00Z".parse::<Timestamp>().unwrap()),
        note: Some("different companies at the same address".into()),
        decided_by: None,
    };
    let json = serde_json::to_string(&decision).unwrap();
    assert_eq!(serde_json::from_str::<Decision>(&json).unwrap(), decision);
}
