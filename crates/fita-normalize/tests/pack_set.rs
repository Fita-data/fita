//! What `PackSet` runs for each value, and what it rejects when it is built.

use std::collections::BTreeMap;

use fita_normalize::{
    AttributeType, Extension, Functions, PackConfig, PackError, PackSet, Validation, Warning,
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

/// A made up normalizer: pads to 6 characters with leading zeros.
fn pad_6(value: &str) -> String {
    format!("{value:0>6}")
}

fn functions() -> Functions {
    let mut functions = Functions::new();
    functions.add_normalizer("pad_6", pad_6);
    functions.add_validator("digits_only", ["digits"], digits_only);
    functions
}

fn with_normalizer(normalizer: &str) -> PackConfig {
    let mut pack = pack("xx", &["XX"], Some("digits_only"));
    let extension = pack.extends.get_mut(&AttributeType::TaxId).unwrap();
    extension.normalizer = Some(normalizer.to_string());
    pack
}

fn pack(name: &str, strip_prefix: &[&str], validator: Option<&str>) -> PackConfig {
    PackConfig {
        parts: Default::default(),
        name: name.to_string(),
        extends: BTreeMap::from([(
            AttributeType::TaxId,
            Extension {
                strip_prefix: strip_prefix.iter().map(ToString::to_string).collect(),
                normalizer: None,
                validator: validator.map(ToString::to_string),
                claim: None,
            },
        )]),
    }
}

fn set(packs: &[PackConfig]) -> PackSet {
    PackSet::new(packs, &functions()).unwrap()
}

fn codes(set: &PackSet, raw: &str) -> Vec<String> {
    let normalized = set.normalize(AttributeType::TaxId, raw);
    normalized.warnings.into_iter().map(|w| w.code).collect()
}

#[test]
fn runs_generic_normalization_then_the_prefix_then_the_validator() {
    let set = set(&[pack("xx", &["XX", "ZZ"], Some("digits_only"))]);
    let normalized = set.normalize(AttributeType::TaxId, "xx-123.456");
    assert_eq!(normalized.value, "123456");
    assert!(normalized.warnings.is_empty());
    assert_eq!(codes(&set, "zz 12a"), ["not_digits"]);
    assert_eq!(codes(&set, "12a"), ["not_digits"]);
}

#[test]
fn only_the_first_prefix_that_leaves_something_is_removed() {
    let set = set(&[pack("xx", &["XX", "X"], None)]);
    assert_eq!(set.normalize(AttributeType::TaxId, "XXX1").value, "X1");
    assert_eq!(set.normalize(AttributeType::TaxId, "XX").value, "X");
    assert_eq!(set.normalize(AttributeType::TaxId, "X").value, "X");
}

#[test]
fn empty_values_are_not_validated() {
    let set = set(&[pack("xx", &[], Some("digits_only"))]);
    assert!(codes(&set, " - ").is_empty());
}

#[test]
fn without_packs_nothing_is_validated() {
    assert!(codes(&PackSet::empty(), "abc").is_empty());
    assert_eq!(
        PackSet::empty()
            .normalize(AttributeType::TaxId, "xx-1")
            .value,
        "XX1"
    );
}

#[test]
fn other_types_are_untouched() {
    let set = set(&[pack("xx", &["XX"], Some("digits_only"))]);
    let normalized = set.normalize(AttributeType::Text, " XX  a ");
    assert_eq!(normalized.value, "XX a");
    assert!(normalized.warnings.is_empty());
}

#[test]
fn unknown_validators_fail_with_the_known_ones() {
    let error = PackSet::new(&[pack("xx", &[], Some("digits"))], &functions()).unwrap_err();
    assert_eq!(
        error.to_string(),
        "pack \"xx\": tax_id validator \"digits\" does not exist, expected one of: digits_only"
    );
}

#[test]
fn a_pack_cannot_be_listed_twice() {
    let packs = [pack("xx", &[], None), pack("xx", &[], None)];
    let error = PackSet::new(&packs, &functions()).unwrap_err();
    assert_eq!(error, PackError::DuplicatePack("xx".to_string()));
}

#[test]
fn prefixes_that_normalize_to_nothing_are_rejected() {
    let error = PackSet::new(&[pack("xx", &["-"], None)], &functions()).unwrap_err();
    assert!(matches!(error, PackError::EmptyPrefix { prefix, .. } if prefix == "-"));
}

#[test]
fn the_normalizer_runs_after_the_prefix_and_before_the_validator() {
    let set = set(&[with_normalizer("pad_6")]);
    let normalized = set.normalize(AttributeType::TaxId, "xx-123");
    assert_eq!(normalized.value, "000123");
    assert!(normalized.warnings.is_empty());
    assert_eq!(codes(&set, "XX 12a"), ["not_digits"]);
    assert_eq!(set.normalize(AttributeType::TaxId, "12a").value, "00012A");
}

#[test]
fn empty_values_are_not_normalized() {
    let set = set(&[with_normalizer("pad_6")]);
    assert_eq!(set.normalize(AttributeType::TaxId, " - ").value, "");
}

#[test]
fn unknown_normalizers_fail_with_the_known_ones() {
    let error = PackSet::new(&[with_normalizer("pad")], &functions()).unwrap_err();
    assert_eq!(
        error.to_string(),
        "pack \"xx\": tax_id normalizer \"pad\" does not exist, expected one of: pad_6"
    );
    let error = PackSet::new(&[with_normalizer("pad_6")], &Functions::new()).unwrap_err();
    assert!(
        error.to_string().ends_with("no normalizers are available"),
        "{error}"
    );
}
