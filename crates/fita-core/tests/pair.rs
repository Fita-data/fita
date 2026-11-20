//! Pairs of records and their stable ids.

use fita_core::{IdError, PairError, PairId, RecordKey, RecordPair};

fn key(text: &str) -> RecordKey {
    text.parse().unwrap()
}

fn pair(a: &str, b: &str) -> RecordPair {
    RecordPair::new(key(a), key(b)).unwrap()
}

#[test]
fn a_pair_keeps_the_smaller_key_first() {
    let forward = pair("billing/3", "crm/C-4");
    let backward = pair("crm/C-4", "billing/3");
    assert_eq!(forward, backward);
    assert_eq!(forward.left(), &key("billing/3"));
    assert_eq!(forward.right(), &key("crm/C-4"));
    assert_eq!(forward.to_string(), "billing/3 + crm/C-4");
}

#[test]
fn a_pair_needs_two_different_records() {
    assert_eq!(
        RecordPair::new(key("crm/C-1"), key("crm/C-1")),
        Err(PairError::SameRecord(key("crm/C-1")))
    );
}

#[test]
fn a_pair_knows_its_records() {
    let pair = pair("billing/3", "crm/C-4");
    assert!(pair.contains(&key("billing/3")));
    assert!(pair.contains(&key("crm/C-4")));
    assert!(!pair.contains(&key("crm/C-5")));
}

#[test]
fn stored_pairs_are_checked_when_read_back() {
    let json = r#"{"left":{"source":"crm","id":"C-4"},"right":{"source":"billing","id":"3"}}"#;
    let read: RecordPair = serde_json::from_str(json).unwrap();
    assert_eq!(read.left(), &key("billing/3"), "put back in order");

    let same = r#"{"left":{"source":"crm","id":"C-4"},"right":{"source":"crm","id":"C-4"}}"#;
    assert!(serde_json::from_str::<RecordPair>(same).is_err());
}

#[test]
fn pair_ids_never_change() {
    // These values are part of the format: decisions and scripts keep them.
    // If this test fails, the id of every pair changed.
    assert_eq!(
        pair("billing/3", "crm/C-4").id().to_string(),
        "8f13805256f7"
    );
    assert_eq!(pair("crm/C-1", "crm/C-2").id().to_string(), "82f33247a31e");
}

#[test]
fn pair_ids_do_not_depend_on_the_order_of_the_records() {
    assert_eq!(
        pair("billing/3", "crm/C-4").id(),
        pair("crm/C-4", "billing/3").id()
    );
}

#[test]
fn pair_ids_tell_apart_keys_that_concatenate_the_same() {
    // Without lengths in the hash, all of these would hash "ab" + "c".
    let ids = [
        pair("a/bc", "x/y").id(),
        pair("ab/c", "x/y").id(),
        pair("a/b", "cx/y").id(),
    ];
    assert_ne!(ids[0], ids[1]);
    assert_ne!(ids[0], ids[2]);
    assert_ne!(ids[1], ids[2]);
}

#[test]
fn pair_ids_read_back_what_they_print() {
    let id = pair("billing/3", "crm/C-4").id();
    assert_eq!(id.to_string().parse::<PairId>().unwrap(), id);
    let json = serde_json::to_string(&id).unwrap();
    assert_eq!(json, r#""8f13805256f7""#);
    assert_eq!(serde_json::from_str::<PairId>(&json).unwrap(), id);
}

#[test]
fn pair_ids_have_twelve_lowercase_hexadecimal_digits() {
    assert_eq!(
        "000000000001".parse::<PairId>().unwrap().to_string(),
        "000000000001"
    );
    for text in [
        "8f13805256f",
        "8f13805256f70",
        "8F13805256F7",
        "8f13805256fg",
        "+f13805256f7",
        "",
    ] {
        assert_eq!(
            text.parse::<PairId>(),
            Err(IdError::InvalidPairId(text.to_string())),
            "{text:?}"
        );
    }
}
