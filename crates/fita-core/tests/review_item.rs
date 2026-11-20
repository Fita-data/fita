//! Items of the review queue, and the conflicts among them.

use fita_core::{RecordKey, RecordPair, ReviewItem};

fn key(text: &str) -> RecordKey {
    text.parse().unwrap()
}

fn pair(a: &str, b: &str) -> RecordPair {
    RecordPair::new(key(a), key(b)).unwrap()
}

#[test]
fn a_review_item_is_named_by_its_pair() {
    let item = ReviewItem {
        pair: pair("billing/3", "crm/C-4"),
        rule: "similar_name".into(),
        confidence: 0.8,
        never_merge: None,
    };
    assert_eq!(item.id(), item.pair.id());
}

#[test]
fn a_review_item_names_the_never_merge_rule_of_a_conflict_only() {
    let mut item = ReviewItem {
        pair: pair("billing/3", "crm/C-4"),
        rule: "same_name".into(),
        confidence: 0.9,
        never_merge: None,
    };
    let json = serde_json::to_string(&item).unwrap();
    assert!(!json.contains("never_merge"), "{json}");

    item.never_merge = Some("different_ref".into());
    let json = serde_json::to_string(&item).unwrap();
    assert!(json.contains(r#""never_merge":"different_ref""#), "{json}");
    assert_eq!(serde_json::from_str::<ReviewItem>(&json).unwrap(), item);
}
