//! The generic normalizers, one per kind of value.

use fita_normalize::{
    normalize_bic, normalize_email, normalize_iban, normalize_name, normalize_phone,
    normalize_tax_id, normalize_value, AttributeType,
};

#[test]
fn names_are_uppercased_without_accents_or_signs() {
    assert_eq!(normalize_name("José Pérez-Gómez"), "JOSE PEREZ GOMEZ");
    assert_eq!(
        normalize_name("  Distribuciones   Ñandú, S.L. "),
        "DISTRIBUCIONES NANDU SL"
    );
    assert_eq!(normalize_name("O'Neill & Hijos"), "ONEILL HIJOS");
    assert_eq!(
        normalize_name("Comercial\tÀvila/Sur"),
        "COMERCIAL AVILA SUR"
    );
    assert_eq!(normalize_name("Çà et là"), "CA ET LA");
    assert_eq!(normalize_name(" .,; "), "");
}

#[test]
fn emails_are_lowercased_and_trimmed() {
    assert_eq!(normalize_email("  Info@Example.ORG "), "info@example.org");
    assert_eq!(normalize_email("   "), "");
}

#[test]
fn tax_ids_keep_only_uppercase_letters_and_digits() {
    assert_eq!(normalize_tax_id("b-00.000.001"), "B00000001");
    assert_eq!(normalize_tax_id("ES B00000001"), "ESB00000001");
    assert_eq!(normalize_tax_id("x 0000000-t"), "X0000000T");
    assert_eq!(normalize_tax_id("Ñ1"), "1");
    assert_eq!(normalize_tax_id(" - "), "");
}

#[test]
fn phones_keep_digits_and_a_leading_plus() {
    assert_eq!(normalize_phone("+34 (600) 00-00-01"), "+34600000001");
    assert_eq!(normalize_phone("(+34) 600 00 00 01"), "+34600000001");
    assert_eq!(normalize_phone("600 00 00 01"), "600000001");
    assert_eq!(normalize_phone("0034 600 00 00 01"), "0034600000001");
}

#[test]
fn a_plus_after_the_first_digit_is_dropped() {
    assert_eq!(normalize_phone("600 000 001 + 2"), "6000000012");
}

#[test]
fn phones_without_digits_are_empty() {
    assert_eq!(normalize_phone("ext."), "");
    assert_eq!(normalize_phone("+"), "");
    assert_eq!(normalize_phone(" + - "), "");
}

#[test]
fn text_collapses_whitespace() {
    assert_eq!(
        normalize_value(AttributeType::Text, "  a \n b\t c "),
        "a b c"
    );
}

#[test]
fn ibans_use_the_electronic_format() {
    assert_eq!(
        normalize_iban(" es21 2100-0001-05-0000000001 "),
        "ES2121000001050000000001"
    );
    assert_eq!(
        normalize_iban("IBAN: ES21 2100 0001 0500 0000 0001"),
        "ES2121000001050000000001"
    );
    assert_eq!(normalize_iban("IBAN"), "IBAN");
    assert_eq!(normalize_iban(" - "), "");
}

#[test]
fn bics_without_a_branch_name_the_primary_office() {
    assert_eq!(normalize_bic("caixesbb"), "CAIXESBBXXX");
    assert_eq!(normalize_bic("CAIX ES BB XXX"), "CAIXESBBXXX");
    assert_eq!(normalize_bic("BCOEESMM060"), "BCOEESMM060");
    // Not shaped like a BIC, so nothing is added.
    assert_eq!(normalize_bic("12345678"), "12345678");
    assert_eq!(normalize_bic("CAIXES"), "CAIXES");
}
