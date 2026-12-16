//! Attributes that accept only some kinds: the engine passes their kinds to
//! the pack validator, which checks only those.

use std::collections::BTreeMap;

use fita_core::{RecordKey, SourceRecord};
use fita_normalize::{
    AttributeSpec, AttributeType, Extension, Functions, KindError, PackConfig, PackSet, Validation,
    Warning,
};

/// A made up validator in the style of a kind stack: `P` is a person and `C`
/// a company, both must end in 0; with kinds, other kinds are unexpected.
fn person_or_company(value: &str, kinds: Option<&[String]>) -> Validation {
    let kind = match value.as_bytes().first() {
        Some(b'P') => "person",
        Some(b'C') => "company",
        _ => {
            return Validation {
                kind: None,
                warnings: vec![Warning::new("unknown_format", "not P or C")],
            }
        }
    };
    let accepted = kinds.is_none_or(|kinds| kinds.iter().any(|k| k == kind));
    let warnings = if !accepted {
        vec![Warning::new("unexpected_kind", "another kind")]
    } else if value.ends_with('0') {
        Vec::new()
    } else {
        vec![Warning::new("invalid_check_digit", "does not end in 0")]
    };
    Validation {
        kind: Some(kind.to_string()),
        warnings,
    }
}

fn packs() -> PackSet {
    let mut functions = Functions::new();
    functions.add_validator("xx_id", ["person", "company"], person_or_company);
    let pack = PackConfig {
        parts: Default::default(),
        name: "xx".to_string(),
        extends: BTreeMap::from([(
            AttributeType::TaxId,
            Extension {
                validator: Some("xx_id".to_string()),
                claim: None,
                ..Extension::default()
            },
        )]),
    };
    PackSet::new(&[pack], &functions).unwrap()
}

fn companies_only() -> AttributeSpec {
    AttributeSpec {
        attribute_type: AttributeType::TaxId,
        kinds: vec!["company".to_string()],
    }
}

fn codes(spec: &AttributeSpec, raw: &str) -> Vec<String> {
    let normalized = packs().normalize_attribute(spec, raw);
    normalized.warnings.into_iter().map(|w| w.code).collect()
}

#[test]
fn the_kind_the_validator_reports_is_kept() {
    let packs = packs();
    let company = packs.normalize(AttributeType::TaxId, "c-10");
    assert_eq!(company.kind.as_deref(), Some("company"));
    assert_eq!(packs.normalize(AttributeType::TaxId, "z1").kind, None);
    let without_packs = PackSet::empty().normalize(AttributeType::TaxId, "c10");
    assert_eq!(without_packs.kind, None);
}

#[test]
fn the_attribute_kinds_reach_the_validator() {
    assert!(codes(&companies_only(), "C10").is_empty());
    assert_eq!(codes(&companies_only(), "C11"), ["invalid_check_digit"]);
    assert_eq!(codes(&companies_only(), "P10"), ["unexpected_kind"]);
    let normalized = packs().normalize_attribute(&companies_only(), "P10");
    assert_eq!(normalized.kind.as_deref(), Some("person"));
}

#[test]
fn without_kinds_the_validator_accepts_any() {
    let any = AttributeSpec::from(AttributeType::TaxId);
    assert!(codes(&any, "P10").is_empty());
    assert!(codes(&any, "C10").is_empty());
    assert!(packs()
        .normalize(AttributeType::TaxId, "P10")
        .warnings
        .is_empty());
}

#[test]
fn records_check_each_attribute_with_its_own_kinds() {
    let record = SourceRecord {
        key: RecordKey::new("erp", "1"),
        values: BTreeMap::from([
            ("supplier_id".to_string(), "P10".to_string()),
            ("contact_id".to_string(), "P10".to_string()),
        ]),
        modified_at: None,
    };
    let attributes = BTreeMap::from([
        ("supplier_id".to_string(), companies_only()),
        ("contact_id".to_string(), AttributeType::TaxId.into()),
    ]);
    let warnings = packs().normalize_record(&record, &attributes).warnings;
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(warnings[0].attribute, "supplier_id");
    assert_eq!(warnings[0].warning.code, "unexpected_kind");
}

#[test]
fn required_kinds_must_be_declared_by_the_validator() {
    assert_eq!(packs().check(&companies_only()), Ok(()));

    let typo = AttributeSpec {
        attribute_type: AttributeType::TaxId,
        kinds: vec!["compnay".to_string()],
    };
    let error = packs().check(&typo).unwrap_err();
    assert_eq!(
        error.to_string(),
        "unknown tax_id kind \"compnay\", expected one of: person, company"
    );

    let error = PackSet::empty().check(&companies_only()).unwrap_err();
    assert_eq!(error, KindError::NoValidator(AttributeType::TaxId));
}
