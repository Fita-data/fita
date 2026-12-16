//! Properties every normalization keeps (spec 06): it is idempotent, never
//! panics on any UTF-8 text, and gives the same result every time.

use std::collections::BTreeSet;

use fita_normalize::{
    fold, normalize_value, split_email, Addresses, AttributeType, CompanyNames, PersonNames,
};
use proptest::prelude::*;

/// Any text, with a bias to the characters names and addresses have.
fn text() -> impl Strategy<Value = String> {
    prop_oneof![
        any::<String>(),
        "[ a-zA-ZáéíóúñçÑÇ.,&'·/()0-9-]{0,60}",
        "\\PC{0,200}",
    ]
}

fn company_names() -> CompanyNames {
    let mut names = CompanyNames::new();
    for (variant, canonical) in [
        ("SL", "SL"),
        ("S L", "SL"),
        ("SOCIEDAD LIMITADA", "SL"),
        ("SA", "SA"),
        ("FUNDACION", "FUNDACION"),
    ] {
        names.add_legal_form(variant, canonical);
    }
    names.add_leading_legal_form("FUNDACION");
    for word in ["DE", "LA", "EL", "Y", "HERMANOS"] {
        names.add_stopword(word);
    }
    names.add_abbreviation("HNOS", "HERMANOS");
    names.set_ampersand("Y");
    names
}

fn addresses() -> Addresses {
    let mut addresses = Addresses::new();
    for (variant, canonical) in [("C/", "CALLE"), ("CALLE", "CALLE"), ("AVDA", "AVENIDA")] {
        addresses.add_street_type(variant, canonical);
    }
    addresses.set_postcode_digits(5);
    for prefix in 1..=52 {
        addresses.add_province(&format!("{prefix:02}"), &format!("PROVINCIA {prefix}"));
    }
    for word in ["PISO", "BAJO", "NAVE"] {
        addresses.add_rest_marker(word);
    }
    addresses.add_number_marker("NUM");
    for prefix in ["DE", "DE LA", "D'"] {
        addresses.add_street_prefix(prefix);
    }
    addresses
}

fn person_names() -> PersonNames {
    let mut names = PersonNames::new();
    for name in ["MARIA JOSE", "MARIA DEL CARMEN", "JOSE LUIS"] {
        names.add_compound_given_name(name);
    }
    for particle in ["DE", "DEL", "LA", "Y"] {
        names.add_particle(particle);
    }
    names
}

proptest! {
    #[test]
    fn given_and_family_names_make_the_name(raw in text()) {
        let name = normalize_value(AttributeType::PersonName, &raw);
        let parts = person_names().split(&name);
        let joined = [parts.given.as_str(), parts.family.as_str()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        prop_assert_eq!(joined, name);
        prop_assert!(parts.initials.chars().count() <= parts.given.split(' ').count() + parts.family.split(' ').count());
    }

    #[test]
    fn email_parts_never_panic(raw in text()) {
        let address = normalize_value(AttributeType::Email, &raw);
        let free = BTreeSet::from(["gmail.com".to_string()]);
        if let Some(parts) = split_email(&address, &free) {
            prop_assert!(!parts.local.contains('+'));
            prop_assert!(parts.is_free == "true" || parts.is_free == "false");
        }
    }

    #[test]
    fn a_valid_postcode_gives_postcode_and_province(
        before in text(),
        after in text(),
        prefix in 1u32..=52,
        rest in 0u32..1000,
    ) {
        let postcode = format!("{prefix:02}{rest:03}");
        let raw = format!("{before} {postcode} {after}");
        let parts = addresses().parse(&raw);
        prop_assert!(!parts.postcode.is_empty(), "{}", raw);
        prop_assert!(!parts.province.is_empty(), "{}", raw);
        prop_assert_eq!(&parts, &addresses().parse(&raw));
    }

    #[test]
    fn address_parts_never_panic(raw in text()) {
        let parts = addresses().parse(&raw);
        for part in [&parts.street_type, &parts.street, &parts.number, &parts.rest, &parts.city] {
            prop_assert_eq!(part.trim(), part.as_str());
        }
    }

    #[test]
    fn normalizing_twice_changes_nothing(raw in text()) {
        for attribute_type in AttributeType::ALL {
            let once = normalize_value(attribute_type, &raw);
            let twice = normalize_value(attribute_type, &once);
            prop_assert_eq!(&once, &twice, "{}", attribute_type);
        }
    }

    #[test]
    fn folding_twice_changes_nothing(raw in text()) {
        let once = fold(&raw);
        prop_assert_eq!(fold(&once), once);
    }

    #[test]
    fn the_core_is_a_normalized_name(raw in text()) {
        let names = company_names();
        let parts = names.split(&raw);
        let again = normalize_value(AttributeType::CompanyName, &parts.core);
        prop_assert_eq!(&parts.core, &again);
        prop_assert_eq!(parts, names.split(&raw));
    }
}

#[test]
fn long_and_odd_text_does_not_panic() {
    let long = "Ferretería 🦀 Lunaverde, S.L. \u{0}\u{7}\u{202e} ".repeat(400);
    assert!(long.chars().count() >= 10_000);
    for attribute_type in AttributeType::ALL {
        normalize_value(attribute_type, &long);
    }
    addresses().parse(&long);
    let parts = company_names().split(&long);
    assert!(parts.core.starts_with("FERRETERIA LUNAVERDE SL"));
}

#[test]
fn known_edge_cases_are_idempotent() {
    for raw in ["IBANIBANES12", "ǰosé", "ﬁ ŉ İ ß", "ᾳ"] {
        for attribute_type in AttributeType::ALL {
            let once = normalize_value(attribute_type, raw);
            assert_eq!(
                once,
                normalize_value(attribute_type, &once),
                "{attribute_type} {raw}"
            );
        }
    }
}

#[test]
fn fold_removes_accents_and_case_but_not_punctuation() {
    assert_eq!(fold("C/ Sant Pere, 7"), "C/ SANT PERE, 7");
    assert_eq!(
        fold("Çiclo  Ñandú l·lamp straße"),
        "CICLO NANDU LLAMP STRASSE"
    );
    assert_eq!(fold("ǰ"), "J");
}
