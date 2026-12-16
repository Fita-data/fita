//! The warning codes: their form, the codes packs give, and the reference
//! list of the documentation.

use std::collections::BTreeSet;
use std::path::Path;

use fita_core::WarningCode;
use strum::IntoEnumIterator;

#[test]
fn every_code_has_the_w_form_and_is_unique() {
    let mut seen = BTreeSet::new();
    for code in WarningCode::iter() {
        let text = code.code();
        assert!(text.starts_with("W_"), "{text}");
        assert!(
            text[2..]
                .chars()
                .all(|c| c.is_ascii_uppercase() || c == '_'),
            "{text}"
        );
        assert!(seen.insert(text), "{text} twice");
        assert!(!code.description().is_empty(), "{text} has no description");
    }
}

#[test]
fn the_codes_packs_give_are_read() {
    // The codes of fita-pack-api, as packs give them.
    for (pack, code) in [
        ("invalid_check_digit", WarningCode::InvalidCheckDigit),
        ("unknown_format", WarningCode::UnknownFormat),
        ("missing_check_digit", WarningCode::MissingCheckDigit),
        ("placeholder", WarningCode::Placeholder),
        ("unexpected_kind", WarningCode::UnexpectedKind),
        ("foreign_country", WarningCode::ForeignCountry),
        ("invalid_length", WarningCode::InvalidLength),
        ("unknown_bank", WarningCode::UnknownBank),
        ("foreign_currency", WarningCode::ForeignCurrency),
        ("invalid_date", WarningCode::InvalidDate),
        ("unknown_currency", WarningCode::UnknownCurrency),
        ("invalid_decimals", WarningCode::InvalidDecimals),
    ] {
        assert_eq!(WarningCode::from_pack(pack), Some(code), "{pack}");
        assert_eq!(WarningCode::display_code(pack), code.code());
    }
    assert_eq!(
        WarningCode::from_pack("W_PLACEHOLDER"),
        Some(WarningCode::Placeholder)
    );
}

#[test]
fn a_code_this_version_does_not_know_still_gets_the_w_form() {
    assert_eq!(WarningCode::from_pack("odd_thing"), None);
    assert_eq!(WarningCode::display_code("odd_thing"), "W_ODD_THING");
    assert_eq!(WarningCode::display_code("W_ODD_THING"), "W_ODD_THING");
}

/// `docs/reference/warnings.md` is generated: run with
/// `FITA_UPDATE_REFERENCE=1` to write it again after changing a code.
#[test]
fn the_reference_list_is_up_to_date() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/reference/warnings.md");
    let generated = WarningCode::reference_markdown();
    if std::env::var_os("FITA_UPDATE_REFERENCE").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &generated).unwrap();
    }
    let written = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        written == generated,
        "docs/reference/warnings.md is out of date; run the tests of fita-core with FITA_UPDATE_REFERENCE=1"
    );
    for code in WarningCode::iter() {
        assert!(written.contains(code.code()));
    }
}
