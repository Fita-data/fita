//! The `valid` and `longest` strategies, and `first_non_empty` written out.
//! Every value is made up.

use fita_core::{NormalizedRecord, RecordKey, Strategy};
use fita_survive::choose;

fn record(id: &str, value: Option<&str>, valid: bool) -> NormalizedRecord {
    NormalizedRecord {
        key: RecordKey::new("erp", id),
        values: value
            .map(|value| [("tax_id".to_string(), value.to_string())].into())
            .unwrap_or_default(),
        modified_at: None,
        valid: if valid {
            ["tax_id".to_string()].into()
        } else {
            Default::default()
        },
    }
}

#[test]
fn valid_takes_the_first_member_a_pack_validated() {
    let wrong = record("1", Some("B82135766"), false);
    let right = record("2", Some("B82135765"), true);
    let also_right = record("3", Some("A58818501"), true);
    let chosen = choose(&[&wrong, &right, &also_right], "tax_id", &[Strategy::Valid]).unwrap();
    assert_eq!(chosen.value, "B82135765");
    assert_eq!(chosen.record, RecordKey::new("erp", "2"));
    assert_eq!(chosen.strategy, Strategy::Valid);
}

#[test]
fn without_a_valid_value_the_next_strategy_decides() {
    let wrong = record("1", Some("B82135766"), false);
    let other = record("2", Some("B00000000"), false);
    let chosen = choose(
        &[&wrong, &other],
        "tax_id",
        &[Strategy::Valid, Strategy::Longest],
    )
    .unwrap();
    assert_eq!(chosen.strategy, Strategy::Longest);
    // Same length: the first member wins.
    assert_eq!(chosen.value, "B82135766");

    let chosen = choose(&[&wrong, &other], "tax_id", &[Strategy::Valid]).unwrap();
    assert_eq!(chosen.strategy, Strategy::FirstNonEmpty);
}

#[test]
fn longest_counts_characters_not_bytes() {
    let accents = record("1", Some("Ñandú"), false);
    let plain = record("2", Some("Nandus"), false);
    let empty = record("3", None, false);
    let chosen = choose(&[&empty, &accents, &plain], "tax_id", &[Strategy::Longest]).unwrap();
    // "Ñandú" is 7 bytes but 5 characters, "Nandus" 6 of each.
    assert_eq!(chosen.value, "Nandus");
}

#[test]
fn longest_breaks_ties_with_the_first_member() {
    let first = record("1", Some("abc"), false);
    let second = record("2", Some("xyz"), false);
    let chosen = choose(&[&first, &second], "tax_id", &[Strategy::Longest]).unwrap();
    assert_eq!(chosen.record, RecordKey::new("erp", "1"));
}

#[test]
fn first_non_empty_can_be_written() {
    let empty = record("1", None, true);
    let some = record("2", Some("B82135765"), false);
    let chosen = choose(&[&empty, &some], "tax_id", &[Strategy::FirstNonEmpty]).unwrap();
    assert_eq!(chosen.value, "B82135765");
    assert_eq!(chosen.strategy, Strategy::FirstNonEmpty);
}
