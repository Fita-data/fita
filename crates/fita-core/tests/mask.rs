//! Masking personal values for examples. Every value is made up.

use fita_core::mask_personal;

#[test]
fn an_email_keeps_the_first_letters_and_its_last_label() {
    assert_eq!(mask_personal("ana@empresa.example"), "a***@e***.example");
    assert_eq!(
        mask_personal("luis.mora@correo.empresa.example"),
        "l***@c***.e***.example"
    );
}

#[test]
fn a_phone_keeps_its_country_code_and_first_and_last_digits() {
    assert_eq!(mask_personal("+34 612 345 671"), "+34 6** *** **1");
    assert_eq!(mask_personal("612345671"), "6*******1");
    assert_eq!(mask_personal("+34612345671"), "+346*******1");
}

#[test]
fn other_values_keep_the_first_letter_of_each_word() {
    assert_eq!(mask_personal("Juana Pérez Inventada"), "J*** P*** I***");
    assert_eq!(mask_personal("Ñandú"), "Ñ***");
    assert_eq!(mask_personal(""), "");
}

#[test]
fn a_short_number_is_not_taken_for_a_phone() {
    assert_eq!(mask_personal("12 34"), "1*** 3***");
}
