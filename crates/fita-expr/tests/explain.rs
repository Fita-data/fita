//! `Condition::explain`: the value of each side, the measure of a score and
//! whether the condition holds, always agreeing with `evaluate`.

mod common;

use common::*;
use fita_expr::{CaseSensitive, SideTrace};

fn side(value: Option<&str>, valid: bool) -> SideTrace {
    SideTrace {
        value: value.map(str::to_string),
        valid,
    }
}

#[test]
fn equal_tells_both_values_and_that_it_holds() {
    let left = checked("1", &[("tax_id", "B00001008")], &["tax_id"]);
    let right = checked("2", &[("tax_id", "B00001008")], &[]);
    let trace = parse_ok("equal(tax_id)").explain(&left, &right);
    assert_eq!(trace.condition, "equal(tax_id)");
    assert_eq!(trace.attribute, "tax_id");
    assert_eq!(trace.left, side(Some("B00001008"), true));
    assert_eq!(trace.right, side(Some("B00001008"), false));
    assert_eq!(trace.measured, None);
    assert!(trace.holds);
}

#[test]
fn a_missing_value_is_none_and_the_condition_does_not_hold() {
    let left = record("1", &[("city", "MADRID")]);
    let right = record("2", &[]);
    let trace = parse_ok("equal(city)").explain(&left, &right);
    assert_eq!(trace.right, side(None, false));
    assert!(!trace.holds);
    assert!(parse_ok("empty(city)").explain(&left, &right).holds);
}

#[test]
fn a_score_gives_the_number_it_measured() {
    let left = record("1", &[("razón_social", "SUMINISTROS INVENTADOS")]);
    let right = record("2", &[("razón_social", "SUMINISTROS INVENTADAS")]);
    let trace = parse_ok("jaro_winkler(razón_social) >= 0.9").explain(&left, &right);
    let measured = trace.measured.unwrap();
    assert!(measured > 0.9 && measured < 1.0, "{measured}");
    assert!(trace.holds);

    let trace = parse_ok("levenshtein(razón_social) <= 0").explain(&left, &right);
    assert_eq!(trace.measured, Some(1.0));
    assert!(!trace.holds);

    let lonely = record("3", &[]);
    let trace = parse_ok("jaro_winkler(razón_social) >= 0.9").explain(&left, &lonely);
    assert_eq!(trace.measured, None);
    assert!(!trace.holds);
}

#[test]
fn explain_agrees_with_evaluate_and_follows_case() {
    let left = record("1", &[("city", "Madrid"), ("postcode", "28001")]);
    let right = record("2", &[("city", "MADRID"), ("postcode", "28002")]);
    for text in [
        "equal(city)",
        "different(city)",
        "prefix(postcode, 4)",
        "suffix(postcode, 1)",
        "contains(city, 'madrid')",
        "in_list(city, MADRID, Sevilla)",
        "similarity(city) >= 0.9",
    ] {
        let condition = parse_ok(text);
        assert_eq!(
            condition.explain(&left, &right).holds,
            condition.evaluate(&left, &right),
            "{text}"
        );
    }
    let case = CaseSensitive::new(["city"]);
    let condition = parse_ok("equal(city)");
    assert!(condition.explain(&left, &right).holds);
    assert!(!condition.explain_with(&left, &right, &case).holds);
}
