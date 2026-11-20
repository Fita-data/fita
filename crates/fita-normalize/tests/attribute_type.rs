//! Attribute type names as written in configuration files.

use fita_normalize::{AttributeType, UnknownAttributeType};

#[test]
fn parses_every_known_name() {
    for attribute_type in AttributeType::ALL {
        assert_eq!(attribute_type.name().parse(), Ok(attribute_type));
    }
}

#[test]
fn rejects_unknown_names() {
    let error = "nif".parse::<AttributeType>().unwrap_err();
    assert_eq!(error, UnknownAttributeType("nif".into()));
    assert!(error.to_string().contains("tax_id"));
}

#[test]
fn only_types_normalized_as_text_keep_their_case() {
    use fita_normalize::{normalize_value, AttributeType};
    for attribute_type in AttributeType::ALL {
        // A value with both cases keeps them only if the type keeps case.
        let normalized = normalize_value(attribute_type, "Ab12");
        let mixed = normalized.chars().any(char::is_uppercase)
            && normalized.chars().any(char::is_lowercase);
        assert_eq!(
            mixed,
            attribute_type.keeps_case(),
            "{attribute_type:?}: {normalized}"
        );
    }
}
