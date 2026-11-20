//! Record types. Moved from the unit tests of `src/record.rs`, plus the
//! valid attributes of normalized records.

use std::collections::{BTreeMap, BTreeSet};

use fita_core::{ChosenValue, IdError, NormalizedRecord, RecordKey, Strategy};

fn normalized(valid: &[&str]) -> NormalizedRecord {
    NormalizedRecord {
        key: RecordKey::new("crm", "1"),
        values: BTreeMap::from([
            ("email".to_string(), "ana@example.com".to_string()),
            ("tax_id".to_string(), "B82135765".to_string()),
        ]),
        modified_at: None,
        valid: valid.iter().map(|a| a.to_string()).collect(),
    }
}

#[test]
fn record_key_displays_source_and_id() {
    assert_eq!(RecordKey::new("billing", "42").to_string(), "billing/42");
}

#[test]
fn normalized_value_lookup() {
    let record = normalized(&[]);
    assert_eq!(record.value("email"), Some("ana@example.com"));
    assert_eq!(record.value("phone"), None);
}

#[test]
fn strategy_serializes_in_snake_case() {
    let json = serde_json::to_string(&Strategy::Source(vec!["crm".into()])).unwrap();
    assert_eq!(json, r#"{"source":["crm"]}"#);
    assert_eq!(
        serde_json::to_string(&Strategy::MostRecent).unwrap(),
        r#""most_recent""#
    );
}

#[test]
fn chosen_value_exposes_source() {
    let value = ChosenValue {
        value: "B00000001".into(),
        record: RecordKey::new("billing", "7"),
        strategy: Strategy::FirstNonEmpty,
    };
    assert_eq!(value.source(), "billing");
}

#[test]
fn is_valid_needs_the_attribute_listed_and_a_value() {
    let record = normalized(&["tax_id", "phone"]);
    assert!(record.is_valid("tax_id"));
    assert!(!record.is_valid("email"), "not listed");
    assert!(!record.is_valid("phone"), "listed but without a value");
}

#[test]
fn records_stored_before_valid_existed_still_load() {
    let json = r#"{"key":{"source":"crm","id":"1"},"values":{"email":"ana@example.com"},"modified_at":null}"#;
    let record: NormalizedRecord = serde_json::from_str(json).unwrap();
    assert_eq!(record.valid, BTreeSet::new());
}

#[test]
fn valid_is_left_out_of_json_when_empty() {
    let json = serde_json::to_string(&normalized(&[])).unwrap();
    assert!(!json.contains("valid"), "{json}");
    let json = serde_json::to_string(&normalized(&["tax_id"])).unwrap();
    assert!(json.contains(r#""valid":["tax_id"]"#), "{json}");
    let back: NormalizedRecord = serde_json::from_str(&json).unwrap();
    assert_eq!(back, normalized(&["tax_id"]));
}

// Record keys as text

#[test]
fn record_keys_read_back_what_they_print() {
    let key = RecordKey::new("crm", "C-1");
    assert_eq!(key.to_string().parse::<RecordKey>().unwrap(), key);
}

#[test]
fn a_record_id_may_have_slashes() {
    assert_eq!(
        "erp/2024/07".parse::<RecordKey>().unwrap(),
        RecordKey::new("erp", "2024/07")
    );
}

#[test]
fn record_keys_need_a_source_and_an_id() {
    for text in ["crm", "crm/", "/C-1", ""] {
        assert_eq!(
            text.parse::<RecordKey>(),
            Err(IdError::InvalidRecordKey(text.to_string())),
            "{text:?}"
        );
    }
}
