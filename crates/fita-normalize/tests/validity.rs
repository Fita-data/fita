//! Which values are known to be valid: checked by a validator with no
//! warning. `valid(attribute)` in rules reads this through the record.

use std::collections::BTreeMap;

use fita_core::{RecordKey, SourceRecord};
use fita_normalize::{
    AttributeSpec, AttributeType, Extension, Functions, PackConfig, PackSet, Validation, Warning,
};

/// A made up validator: only digits are fine.
fn digits_only(value: &str, _: Option<&[String]>) -> Validation {
    if value.chars().all(|c| c.is_ascii_digit()) {
        return Validation::default();
    }
    Validation {
        kind: None,
        warnings: vec![Warning::new("not_digits", "the value has letters")],
    }
}

/// A pack that extends `tax_id`, with or without the validator.
fn pack(validator: Option<&str>) -> PackConfig {
    PackConfig {
        parts: Default::default(),
        name: "xx".to_string(),
        extends: BTreeMap::from([(
            AttributeType::TaxId,
            Extension {
                strip_prefix: Vec::new(),
                normalizer: None,
                validator: validator.map(ToString::to_string),
                claim: None,
            },
        )]),
    }
}

fn set(validator: Option<&str>) -> PackSet {
    let mut functions = Functions::new();
    functions.add_validator("digits_only", ["digits"], digits_only);
    PackSet::new(&[pack(validator)], &functions).unwrap()
}

#[test]
fn a_value_is_valid_when_a_validator_finds_no_problem() {
    let set = set(Some("digits_only"));
    let good = set.normalize(AttributeType::TaxId, "123");
    assert!(good.validated);
    assert!(good.is_valid());
    let bad = set.normalize(AttributeType::TaxId, "12a");
    assert!(bad.validated);
    assert!(!bad.is_valid(), "it has a warning");
}

#[test]
fn without_a_validator_nothing_is_known_to_be_valid() {
    let set = set(None);
    let value = set.normalize(AttributeType::TaxId, "123");
    assert!(value.warnings.is_empty());
    assert!(!value.validated);
    assert!(!value.is_valid());
    // Nor without any pack.
    let plain = PackSet::empty().normalize(AttributeType::TaxId, "123");
    assert!(!plain.is_valid());
}

#[test]
fn an_empty_value_is_never_valid() {
    let set = set(Some("digits_only"));
    assert!(!set.normalize(AttributeType::TaxId, "  ").is_valid());
}

#[test]
fn tells_which_types_some_pack_validates() {
    assert!(set(Some("digits_only")).validates(AttributeType::TaxId));
    assert!(!set(None).validates(AttributeType::TaxId));
    assert!(!set(Some("digits_only")).validates(AttributeType::Email));
    assert!(!PackSet::empty().validates(AttributeType::TaxId));
}

#[test]
fn normalized_records_list_their_valid_attributes() {
    let set = set(Some("digits_only"));
    let attributes = BTreeMap::from([
        (
            "good".to_string(),
            AttributeSpec::from(AttributeType::TaxId),
        ),
        ("bad".to_string(), AttributeSpec::from(AttributeType::TaxId)),
        (
            "blank".to_string(),
            AttributeSpec::from(AttributeType::TaxId),
        ),
        (
            "email".to_string(),
            AttributeSpec::from(AttributeType::Email),
        ),
    ]);
    let source = SourceRecord {
        key: RecordKey::new("erp", "1"),
        values: BTreeMap::from([
            ("good".to_string(), "123".to_string()),
            ("bad".to_string(), "12a".to_string()),
            ("blank".to_string(), " ".to_string()),
            ("email".to_string(), "ana@example.com".to_string()),
        ]),
        modified_at: None,
    };
    let record = set.normalize_record(&source, &attributes).record;
    let valid: Vec<&str> = record.valid.iter().map(String::as_str).collect();
    assert_eq!(valid, ["good"]);
    assert!(record.is_valid("good"));
    assert!(!record.is_valid("bad"));
    assert!(!record.is_valid("email"), "no validator for emails");
}
