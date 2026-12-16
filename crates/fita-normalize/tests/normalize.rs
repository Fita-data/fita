//! `normalize_value` and `normalize_record`, and records run through packs.

use std::collections::BTreeMap;

use fita_core::{RecordKey, SourceRecord};
use fita_normalize::{
    normalize_record, normalize_value, AttributeSpec, AttributeType, Extension, Functions,
    PackConfig, PackSet, Validation, Warning,
};

#[test]
fn dispatches_by_type() {
    assert_eq!(
        normalize_value(AttributeType::CompanyName, "Café Ñandú, S.L."),
        "CAFE NANDU SL"
    );
    assert_eq!(
        normalize_value(AttributeType::Email, " Ana@Example.COM "),
        "ana@example.com"
    );
    assert_eq!(
        normalize_value(AttributeType::TaxId, "ES-B00.000.001"),
        "ESB00000001"
    );
    assert_eq!(
        normalize_value(AttributeType::Phone, "+34 600 00 00 01"),
        "+34600000001"
    );
    assert_eq!(normalize_value(AttributeType::Code, "  A   12 "), "A 12");
}

#[test]
fn normalizes_a_record_and_drops_empty_values() {
    let record = SourceRecord {
        key: RecordKey::new("crm", "1"),
        values: BTreeMap::from([
            (
                "legal_name".to_string(),
                "Ferretería Inventada, S.A.".to_string(),
            ),
            ("phone".to_string(), "  -  ".to_string()),
            ("notes".to_string(), " some  text ".to_string()),
        ]),
        modified_at: None,
    };
    let types = BTreeMap::from([
        ("legal_name".to_string(), AttributeType::CompanyName),
        ("phone".to_string(), AttributeType::Phone),
    ]);
    let normalized = normalize_record(&record, &types);
    assert_eq!(normalized.key, record.key);
    assert_eq!(
        normalized.value("legal_name"),
        Some("FERRETERIA INVENTADA SA")
    );
    assert_eq!(normalized.value("phone"), None);
    assert_eq!(normalized.value("notes"), Some("some text"));
}

#[test]
fn records_report_warnings_per_attribute() {
    let record = SourceRecord {
        key: RecordKey::new("erp", "7"),
        values: BTreeMap::from([
            ("tax_id".to_string(), "xx-12a".to_string()),
            ("vat".to_string(), "xx 123".to_string()),
            ("old_tax_id".to_string(), " ".to_string()),
            ("notes".to_string(), "12a".to_string()),
        ]),
        modified_at: None,
    };
    let types = BTreeMap::from([
        ("tax_id".to_string(), AttributeType::TaxId),
        ("vat".to_string(), AttributeType::TaxId),
        ("old_tax_id".to_string(), AttributeType::TaxId),
    ]);
    let mut functions = Functions::new();
    functions.add_validator(
        "digits_only",
        ["digits"],
        |value: &str, _: Option<&[String]>| {
            if value.chars().all(|c| c.is_ascii_digit()) {
                return Validation::default();
            }
            Validation {
                kind: None,
                warnings: vec![Warning::new("not_digits", "the value has letters")],
            }
        },
    );
    let pack = PackConfig {
        parts: Default::default(),
        name: "xx".to_string(),
        extends: BTreeMap::from([(
            AttributeType::TaxId,
            Extension {
                strip_prefix: vec!["XX".to_string()],
                normalizer: None,
                validator: Some("digits_only".to_string()),
                claim: None,
            },
        )]),
    };
    let set = PackSet::new(&[pack], &functions).unwrap();

    let attributes: BTreeMap<String, AttributeSpec> = types
        .iter()
        .map(|(name, &attribute_type)| (name.clone(), attribute_type.into()))
        .collect();
    let outcome = set.normalize_record(&record, &attributes);
    let (normalized, warnings) = (outcome.record, outcome.warnings);
    assert_eq!(normalized.value("tax_id"), Some("12A"));
    assert_eq!(normalized.value("vat"), Some("123"));
    assert_eq!(normalized.value("old_tax_id"), None);
    assert_eq!(normalized.value("notes"), Some("12a"));
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(warnings[0].attribute, "tax_id");
    assert_eq!(warnings[0].warning.code, "not_digits");
}

#[test]
fn normalizing_twice_changes_nothing() {
    let samples = [
        "  José  Pérez-Gómez ",
        "ES 12.345.678-z",
        "Ana@Example.org",
        "(+34) 600-000-001",
    ];
    let types = [
        AttributeType::PersonName,
        AttributeType::TaxId,
        AttributeType::Email,
        AttributeType::Phone,
        AttributeType::Text,
    ];
    for attribute_type in types {
        for sample in samples {
            let once = normalize_value(attribute_type, sample);
            assert_eq!(
                normalize_value(attribute_type, &once),
                once,
                "{attribute_type:?} {sample}"
            );
        }
    }
}
