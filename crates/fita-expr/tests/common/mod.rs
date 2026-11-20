//! Helpers shared by the test files of this crate.

#![allow(dead_code)]

use std::collections::BTreeMap;

use fita_core::{NormalizedRecord, RecordKey};
use fita_expr::{parse, Condition, ParseError};

/// Attributes of the test domain.
pub const ATTRIBUTES: [&str; 6] = [
    "tax_id",
    "postcode",
    "email",
    "razón_social",
    "tax-id2",
    "city",
];

/// Parses `text` against [`ATTRIBUTES`].
pub fn parse_ok(text: &str) -> Condition {
    parse(text, |name| ATTRIBUTES.contains(&name))
        .unwrap_or_else(|error| panic!("{text:?} should parse: {error}"))
}

/// Parses `text` against [`ATTRIBUTES`] and returns the error.
pub fn parse_err(text: &str) -> ParseError {
    match parse(text, |name| ATTRIBUTES.contains(&name)) {
        Ok(condition) => panic!("{text:?} should not parse, got {condition:?}"),
        Err(error) => error,
    }
}

/// A normalized record with `values`, none of them known to be valid.
/// Synthetic data only.
pub fn record(id: &str, values: &[(&str, &str)]) -> NormalizedRecord {
    checked(id, values, &[])
}

/// A normalized record with `values`, where the attributes in `valid` passed
/// their validator.
pub fn checked(id: &str, values: &[(&str, &str)], valid: &[&str]) -> NormalizedRecord {
    NormalizedRecord {
        key: RecordKey::new("test", id),
        values: values
            .iter()
            .map(|(attribute, value)| (attribute.to_string(), value.to_string()))
            .collect::<BTreeMap<_, _>>(),
        modified_at: None,
        valid: valid
            .iter()
            .map(|attribute| attribute.to_string())
            .collect(),
    }
}
