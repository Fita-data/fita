//! Functions given to `PackSet` from outside, as `fita-config` does
//! with the ones from `fita-packs`.

use std::collections::BTreeMap;

use fita_normalize::{
    AttributeType, Extension, Functions, PackConfig, PackSet, Validation, Warning,
};

fn pack(validator: &str) -> PackConfig {
    PackConfig {
        parts: Default::default(),
        name: "xx".to_string(),
        extends: BTreeMap::from([(
            AttributeType::TaxId,
            Extension {
                strip_prefix: vec!["XX".to_string()],
                normalizer: None,
                validator: Some(validator.to_string()),
                claim: None,
            },
        )]),
    }
}

fn functions() -> Functions {
    let mut functions = Functions::new();
    functions.add_validator("length_9", ["nine"], |value: &str, _: Option<&[String]>| {
        if value.len() == 9 {
            return Validation {
                kind: Some("nine".to_string()),
                warnings: Vec::new(),
            };
        }
        let warning = Warning::new("wrong_length", "the value is not 9 characters long");
        Validation {
            kind: None,
            warnings: vec![warning],
        }
    });
    functions
}

#[test]
fn runs_functions_given_from_outside() {
    let set = PackSet::new(&[pack("length_9")], &functions()).unwrap();
    let ok = set.normalize(AttributeType::TaxId, "xx 123.456.789");
    assert_eq!(ok.value, "123456789");
    assert!(ok.warnings.is_empty());

    let short = set.normalize(AttributeType::TaxId, "xx-1234");
    assert_eq!(short.value, "1234");
    assert_eq!(short.warnings[0].code, "wrong_length");
}

#[test]
fn a_typo_in_the_manifest_stops_before_any_value() {
    let error = PackSet::new(&[pack("length9")], &functions()).unwrap_err();
    assert!(
        error.to_string().contains("\"length9\" does not exist"),
        "{error}"
    );
}

#[test]
fn without_functions_no_validator_exists() {
    let error = PackSet::new(&[pack("length_9")], &Functions::new()).unwrap_err();
    assert!(
        error
            .to_string()
            .ends_with("does not exist, no validators are available"),
        "{error}"
    );
}
