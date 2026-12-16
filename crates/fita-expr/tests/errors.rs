//! Errors of the parser, each with its 1-based column.

mod common;

use common::*;
use fita_expr::{ArgumentError, CallError, ErrorKind, SyntaxError, ValidError};

/// Asserts that `text` fails at `column` with a message containing `message`.
fn assert_error(text: &str, column: usize, message: &str) {
    let error = parse_err(text);
    assert_eq!(error.column, column, "{text:?}: {error}");
    let shown = error.to_string();
    assert!(
        shown.starts_with(&format!("column {column}: ")),
        "{text:?}: {shown}"
    );
    assert!(
        shown.contains(message),
        "{text:?}: {shown:?} does not contain {message:?}"
    );
}

#[test]
fn empty_text() {
    assert_error("", 1, "the condition is empty");
    assert_error("   ", 1, "the condition is empty");
    assert_eq!(parse_err("").kind, ErrorKind::Syntax(SyntaxError::Empty));
}

#[test]
fn missing_or_wrong_parentheses() {
    assert_error("tax_id", 7, "expected \"(\" after the function name");
    assert_error("equal tax_id", 7, "expected \"(\" after the function name");
    assert_error("equal(tax_id", 13, "expected \",\" or \")\"");
    assert_error("equal(tax_id postcode)", 14, "found \"postcode\"");
    assert_error("equal(,tax_id)", 7, "expected an argument, found \",\"");
    assert_error("equal(tax_id,)", 14, "expected an argument, found \")\"");
    assert_error("(tax_id)", 1, "expected a function such as equal(tax_id)");
}

#[test]
fn text_after_the_condition() {
    assert_error(
        "equal(tax_id) equal(email)",
        15,
        "expected a comparison such as >= 0.85 or the end of the condition, found \"equal\"",
    );
    assert_error("equal(tax_id))", 14, "found \")\"");
    assert_error(
        "equal(tax_id) >= 1 2",
        20,
        "expected the end of the condition",
    );
}

#[test]
fn bad_characters_and_names() {
    assert_error(
        "equal(tax_id) && equal(email)",
        15,
        "unexpected character '&'",
    );
    assert_error("equal(tax_id;)", 13, "unexpected character ';'");
    assert_error("equal(a..b)", 7, "\"a..b\" is not a valid name");
    assert_error("equal(a.)", 7, "\"a.\" is not a valid name");
    // A dot marks a derived attribute, such as legal_name.core.
    assert_error("equal(a.b)", 7, "attribute \"a.b\" does not exist");
    assert_error("equal(tax_id) = 1", 15, "expected \"==\" to compare");
    assert_error("equal(tax_id) ! 1", 15, "unexpected character '!'");
    assert_error("equal('tax_id)", 7, "text is missing its closing '");
}

#[test]
fn columns_count_characters_not_bytes() {
    // "razón" has a two byte character; the column is the one shown to people.
    assert_error("equal(razón_social", 19, "expected \",\" or \")\"");
    assert_error("equal(razón_social) ; x", 21, "unexpected character ';'");
}

#[test]
fn unknown_functions() {
    assert_error("same(tax_id)", 1, "unknown function \"same\"");
    assert_error("  Equal(tax_id)", 3, "unknown function \"Equal\"");
    assert_eq!(
        parse_err("same(tax_id)").kind,
        ErrorKind::Call(CallError::UnknownFunction {
            name: "same".into(),
            suggestion: None
        })
    );
}

#[test]
fn unknown_attributes() {
    assert_error("equal(vat)", 7, "attribute \"vat\" does not exist");
    assert_error("different( nope )", 12, "attribute \"nope\" does not exist");
    assert_eq!(
        parse_err("equal(vat)").kind,
        ErrorKind::Argument(ArgumentError::UnknownAttribute {
            name: "vat".into(),
            suggestion: None
        })
    );
}

#[test]
fn wrong_number_of_arguments() {
    assert_error(
        "equal()",
        7,
        "equal takes one attribute but got 0 argument(s)",
    );
    assert_error(
        "equal(tax_id, email)",
        15,
        "equal takes one attribute but got 2 argument(s)",
    );
    assert_error(
        "different(tax_id, email, postcode)",
        19,
        "different takes one attribute but got 3 argument(s)",
    );
}

#[test]
fn arguments_must_be_attribute_names() {
    assert_error("equal(3)", 7, "expected an attribute name, found number 3");
    assert_error(
        "different(\"tax_id\")",
        11,
        "expected an attribute name, found text \"tax_id\"",
    );
}

#[test]
fn equal_and_different_cannot_be_compared() {
    assert_error(
        "equal(tax_id) >= 0.5",
        15,
        "equal is true or false and cannot be compared with >=",
    );
    assert_error(
        "different(tax_id)==1",
        18,
        "different is true or false and cannot be compared with ==",
    );
    assert_error(
        "equal(tax_id) >= high",
        18,
        "expected a number, found \"high\"",
    );
}

#[test]
fn documented_functions_not_implemented_yet_are_unsupported() {
    for (text, function) in [
        ("phonetic(legal_name)", "phonetic"),
        ("distance_km(address) < 1.5", "distance_km"),
    ] {
        let error = parse_err(text);
        assert_eq!(
            error.kind,
            ErrorKind::Call(CallError::Unsupported(function.into())),
            "{text}"
        );
        assert_eq!(error.column, 1, "{text}");
        assert_eq!(
            error.to_string(),
            format!("column 1: {function} is not supported yet")
        );
    }
}

#[test]
fn syntax_errors_win_over_unsupported_functions() {
    assert_error(
        "similarity(legal_name >= 0.85",
        23,
        "expected \",\" or \")\"",
    );
    assert_error("similarity(legal_name) >=", 26, "expected a number");
    assert_error(
        "similarity(legal_name) >= -",
        27,
        "expected a number, found \"-\"",
    );
}

#[test]
fn numbers_are_plain_decimals() {
    // These look like numbers to Rust but are not numbers in the language.
    assert_error(
        "equal(tax_id) >= 1e5",
        18,
        "expected a number, found \"1e5\"",
    );
    assert_error(
        "equal(tax_id) >= inf",
        18,
        "expected a number, found \"inf\"",
    );
    assert_error("equal(tax_id) >= .5", 18, "\".5\" is not a valid name");
    // These are numbers, so the error is about comparing, not about syntax.
    for number in ["1", "0.85", "-1", "-0.5", "10"] {
        let text = format!("equal(tax_id) >= {number}");
        assert_eq!(
            parse_err(&text).kind,
            ErrorKind::Call(CallError::NotComparable {
                function: "equal".into(),
                operator: ">=".into()
            }),
            "{text}"
        );
    }
}

#[test]
fn every_operator_is_recognised() {
    for operator in ["==", "!=", "<", "<=", ">", ">="] {
        let text = format!("equal(tax_id) {operator} 1");
        assert_eq!(
            parse_err(&text).kind,
            ErrorKind::Call(CallError::NotComparable {
                function: "equal".into(),
                operator: operator.into()
            }),
            "{text}"
        );
    }
}

#[test]
fn empty_and_valid_take_one_attribute_and_cannot_be_compared() {
    assert_error(
        "empty()",
        7,
        "empty takes one attribute but got 0 argument(s)",
    );
    assert_error(
        "valid(tax_id, email)",
        15,
        "valid takes one attribute but got 2 argument(s)",
    );
    assert_error("empty(vat)", 7, "attribute \"vat\" does not exist");
    assert_error(
        "valid('tax_id')",
        7,
        "expected an attribute name, found text \"tax_id\"",
    );
    assert_error(
        "valid(tax_id) >= 1",
        15,
        "valid is true or false and cannot be compared with >=",
    );
}

/// A schema where only `tax_id` has a validator.
struct OnlyTaxIdValidated;

impl fita_expr::Schema for OnlyTaxIdValidated {
    fn has_attribute(&self, name: &str) -> bool {
        ATTRIBUTES.contains(&name)
    }

    fn is_validated(&self, name: &str) -> bool {
        name == "tax_id"
    }
}

#[test]
fn valid_needs_an_attribute_a_validator_checks() {
    let error = fita_expr::parse_with("valid( email )", &OnlyTaxIdValidated).unwrap_err();
    assert_eq!(error.column, 8);
    assert_eq!(
        error.kind,
        ErrorKind::Valid(ValidError::NotValidated("email".into()))
    );
    assert_eq!(
        error.to_string(),
        "column 8: no validator checks attribute \"email\", so valid(email) would never hold"
    );
    // Other functions do not care about validators.
    assert!(fita_expr::parse_with("equal(email)", &OnlyTaxIdValidated).is_ok());
    assert!(fita_expr::parse_with("empty(email)", &OnlyTaxIdValidated).is_ok());
    assert!(fita_expr::parse_with("valid(tax_id)", &OnlyTaxIdValidated).is_ok());
    // An unknown attribute is reported as unknown, not as unvalidated.
    let error = fita_expr::parse_with("valid(vat)", &OnlyTaxIdValidated).unwrap_err();
    assert!(matches!(
        error.kind,
        ErrorKind::Argument(ArgumentError::UnknownAttribute { .. })
    ));
}

#[test]
fn misspelled_functions_get_a_suggestion() {
    assert_error(
        "equals(tax_id)",
        1,
        "unknown function \"equals\", did you mean \"equal\"?",
    );
    assert_error(
        "Equal(tax_id)",
        1,
        "unknown function \"Equal\", did you mean \"equal\"?",
    );
    assert_error("diferent(tax_id)", 1, "did you mean \"different\"?");
    // Two letters swapped, the most common typo, is one edit.
    assert_error("eqaul(tax_id)", 1, "did you mean \"equal\"?");
    assert_error("vaild(tax_id)", 1, "did you mean \"valid\"?");
    assert_error("simillarity(name) > 0.8", 1, "did you mean \"similarity\"?");
    // Too far from any function: no guess.
    assert_error("same(tax_id)", 1, "unknown function \"same\"");
    assert!(!parse_err("same(tax_id)")
        .to_string()
        .contains("did you mean"));
}

/// A schema with names, so misspelled attributes get suggestions.
struct Named;

impl fita_expr::Schema for Named {
    fn has_attribute(&self, name: &str) -> bool {
        ATTRIBUTES.contains(&name)
    }

    fn is_validated(&self, _: &str) -> bool {
        true
    }

    fn attribute_names(&self) -> Vec<String> {
        ATTRIBUTES.iter().map(|name| name.to_string()).collect()
    }
}

#[test]
fn misspelled_attributes_get_a_suggestion() {
    let error = fita_expr::parse_with("equal(tax_ids)", &Named).unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::Argument(ArgumentError::UnknownAttribute {
            name: "tax_ids".into(),
            suggestion: Some("tax_id".into())
        })
    );
    assert_eq!(
        error.to_string(),
        "column 7: attribute \"tax_ids\" does not exist, did you mean \"tax_id\"?"
    );
    let error = fita_expr::parse_with("equal(razon_social)", &Named).unwrap_err();
    assert!(
        error
            .to_string()
            .ends_with("did you mean \"razón_social\"?"),
        "{error}"
    );
    let error = fita_expr::parse_with("equal(emial)", &Named).unwrap_err();
    assert!(
        error.to_string().ends_with("did you mean \"email\"?"),
        "{error}"
    );
    let error = fita_expr::parse_with("equal(phone)", &Named).unwrap_err();
    assert!(!error.to_string().contains("did you mean"), "{error}");
    // Without names, as with a closure, there is nothing to suggest.
    assert!(!parse_err("equal(tax_ids)")
        .to_string()
        .contains("did you mean"));
}

#[test]
fn prefix_and_suffix_need_an_attribute_and_a_count() {
    assert_error(
        "prefix(tax_id)",
        14,
        "prefix takes an attribute and a number of characters but got 1 argument(s)",
    );
    assert_error(
        "suffix(tax_id, 4, 5)",
        19,
        "suffix takes an attribute and a number of characters but got 3 argument(s)",
    );
    assert_error(
        "prefix(tax_id, 0)",
        16,
        "prefix needs a whole number of characters, 1 or more, not 0",
    );
    assert_error("prefix(tax_id, 2.5)", 16, "not 2.5");
    assert_error("suffix(tax_id, -1)", 16, "not -1");
    assert_error(
        "prefix(tax_id, email)",
        16,
        "expected a number of characters, such as 4, found \"email\"",
    );
    assert_error(
        "prefix(tax_id, '4')",
        16,
        "expected a number of characters, such as 4, found text \"4\"",
    );
    assert_error(
        "prefix(4, tax_id)",
        8,
        "prefix takes the attribute first, then the number of characters, as in prefix(name, 4)",
    );
    assert_error("suffix(vat, 4)", 8, "attribute \"vat\" does not exist");
    assert_error(
        "prefix(tax_id, 4) >= 1",
        19,
        "prefix is true or false and cannot be compared with >=",
    );
    assert_eq!(
        parse_err("prefix(tax_id, 0)").kind,
        ErrorKind::Argument(ArgumentError::InvalidCount {
            function: "prefix".into(),
            value: "0".into()
        })
    );
}

#[test]
fn score_functions_need_a_comparison() {
    assert_error(
        "similarity(email)",
        18,
        "similarity gives a number to compare, as in similarity(name) >= 0.85",
    );
    assert_error(
        "levenshtein(email)",
        19,
        "levenshtein gives a number to compare, as in levenshtein(name) <= 2",
    );
    assert_error(
        "jaro_winkler(email, 3) > 0.9",
        21,
        "jaro_winkler takes one attribute but got 2 argument(s)",
    );
    assert_error(
        "token_set(vat) > 0.9",
        11,
        "attribute \"vat\" does not exist",
    );
}

#[test]
fn comparisons_outside_what_a_function_gives_never_hold() {
    assert_error(
        "similarity(email) >= 85",
        22,
        "similarity(email) >= 85 can never hold: scores go from 0 to 1, write 0.85 for 85%",
    );
    assert_error(
        "jaro_winkler(email) > 1",
        23,
        "jaro_winkler(email) > 1 can never hold: scores go from 0 to 1",
    );
    assert_error(
        "token_set(email) < 0",
        20,
        "token_set(email) < 0 can never hold: scores go from 0 to 1",
    );
    assert_error(
        "levenshtein(email) < 0",
        22,
        "levenshtein(email) < 0 can never hold: distances are 0 or more",
    );
    // 250 is no percentage, so there is no "write ... for ...%" hint.
    let error = parse_err("similarity(email) >= 250");
    assert_eq!(error.column, 22);
    assert!(
        error.to_string().ends_with("scores go from 0 to 1"),
        "{error}"
    );
}

#[test]
fn contains_needs_an_attribute_and_a_text() {
    assert_error(
        "contains(email)",
        15,
        "contains takes an attribute and a text but got 1 argument(s)",
    );
    assert_error(
        "contains(email, 'a', 'b')",
        22,
        "contains takes an attribute and a text but got 3 argument(s)",
    );
    assert_error(
        "contains(email, '')",
        17,
        "contains needs a text that is not empty",
    );
    assert_error(
        "contains(email, ' ')",
        17,
        "contains needs a text that is not empty",
    );
    assert_error(
        "contains('x', email)",
        10,
        "expected an attribute name, found text \"x\"",
    );
}

#[test]
fn in_list_needs_an_attribute_and_values() {
    assert_error(
        "in_list(email)",
        14,
        "in_list takes an attribute and at least one value but got 1 argument(s)",
    );
    assert_error(
        "in_list()",
        9,
        "in_list takes an attribute and at least one value but got 0 argument(s)",
    );
    assert_error("in_list(vat, ES)", 9, "attribute \"vat\" does not exist");
    assert_error("in_list(email, ES) == 1", 20, "in_list is true or false");
}

/// A schema where similarity cannot compare tax ids, as for a project.
struct TaxIdsExact;

impl fita_expr::Schema for TaxIdsExact {
    fn has_attribute(&self, name: &str) -> bool {
        ATTRIBUTES.contains(&name)
    }

    fn is_validated(&self, _: &str) -> bool {
        true
    }

    fn similarity_measure(&self, name: &str) -> Result<fita_expr::Measure, String> {
        if name == "tax_id" {
            Err("tax ids are compared exactly, use equal(tax_id)".into())
        } else {
            Ok(fita_expr::Measure::Words)
        }
    }
}

#[test]
fn similarity_asks_the_schema_how_to_compare() {
    let error = fita_expr::parse_with("similarity(tax_id) >= 0.9", &TaxIdsExact).unwrap_err();
    assert_eq!(error.column, 12);
    assert_eq!(
        error.to_string(),
        "column 12: similarity cannot compare tax_id: tax ids are compared exactly, use equal(tax_id)"
    );
    // Explicit functions do not ask.
    assert!(fita_expr::parse_with("jaro_winkler(tax_id) >= 0.9", &TaxIdsExact).is_ok());
    let condition = fita_expr::parse_with("similarity(email) >= 0.9", &TaxIdsExact).unwrap();
    assert!(matches!(
        condition,
        fita_expr::Condition::Score {
            function: fita_expr::ScoreFunction::Similarity(fita_expr::Measure::Words),
            ..
        }
    ));
}
