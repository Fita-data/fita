//! The scores and distances behind the functions that give a number,
//! checked against published reference values through `evaluate`.

mod common;

use common::*;
use fita_expr::{Comparison, Condition, Operator, ScoreFunction};

/// The measure of `function` between `a` and `b`.
fn measure(function: ScoreFunction, a: &str, b: &str) -> f64 {
    function.measure(a, b)
}

fn close(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() < 0.001
}

#[test]
fn jaro_winkler_matches_the_reference_values() {
    // From Winkler (1990) and the usual test tables.
    for (a, b, expected) in [
        ("MARTHA", "MARHTA", 0.961),
        ("DWAYNE", "DUANE", 0.840),
        ("DIXON", "DICKSONX", 0.813),
        ("SAME", "SAME", 1.0),
        ("ABC", "XYZ", 0.0),
        ("", "", 1.0),
        ("A", "", 0.0),
    ] {
        let actual = measure(ScoreFunction::JaroWinkler, a, b);
        assert!(close(actual, expected), "{a} {b}: {actual}");
        let swapped = measure(ScoreFunction::JaroWinkler, b, a);
        assert!(close(actual, swapped), "{a} {b} is not symmetric");
    }
}

#[test]
fn levenshtein_counts_edits() {
    for (a, b, expected) in [
        ("kitten", "sitting", 3.0),
        ("flaw", "lawn", 2.0),
        ("", "abc", 3.0),
        ("same", "same", 0.0),
        ("ñandú", "nandu", 2.0),
    ] {
        assert_eq!(
            measure(ScoreFunction::Levenshtein, a, b),
            expected,
            "{a} {b}"
        );
    }
}

#[test]
fn token_set_is_the_share_of_the_shorter_words() {
    for (a, b, expected) in [
        ("ACME IBERIA", "IBERIA ACME SL", 1.0),
        ("ACME IBERIA SL", "ACME PORTUGAL SA", 1.0 / 3.0),
        ("ACME", "ACME", 1.0),
        ("ACME ACME", "ACME", 1.0),
        ("ACME", "IBERIA", 0.0),
        ("", "ACME", 0.0),
        ("C/ MAYOR, 5", "MAYOR 5", 1.0),
    ] {
        let actual = measure(ScoreFunction::TokenSet, a, b);
        assert!(close(actual, expected), "{a} | {b}: {actual}");
    }
}

#[test]
fn similarity_for_words_takes_the_higher_score() {
    use fita_expr::Measure;
    let words = ScoreFunction::Similarity(Measure::Words);
    // Same words in another order: token set wins.
    assert_eq!(measure(words, "PEREZ GOMEZ JUAN", "JUAN PEREZ GOMEZ"), 1.0);
    // A typo in one word: Jaro-Winkler wins.
    let typo = measure(words, "SUMINISTROS", "SUMINISTORS");
    assert!(typo > 0.9, "{typo}");
    assert_eq!(
        measure(
            ScoreFunction::Similarity(Measure::JaroWinkler),
            "MARTHA",
            "MARHTA"
        ),
        measure(ScoreFunction::JaroWinkler, "MARTHA", "MARHTA")
    );
}

#[test]
fn scores_are_compared_with_the_number() {
    let a = record("1", &[("email", "MARTHA")]);
    let b = record("2", &[("email", "MARHTA")]);
    let holds = |text: &str| parse_ok(text).evaluate(&a, &b);
    assert!(holds("jaro_winkler(email) >= 0.96"));
    assert!(!holds("jaro_winkler(email) >= 0.97"));
    assert!(holds("jaro_winkler(email) > 0.9"));
    assert!(holds("jaro_winkler(email) < 0.97"));
    assert!(holds("levenshtein(email) <= 2"));
    assert!(holds("levenshtein(email) == 2"));
    assert!(holds("levenshtein(email) != 1"));
    assert!(!holds("levenshtein(email) < 2"));
}

#[test]
fn scores_need_both_values() {
    let a = record("1", &[("email", "x")]);
    let missing = record("2", &[]);
    // Even a comparison that two values always pass.
    assert!(!parse_ok("jaro_winkler(email) >= 0").evaluate(&a, &missing));
    assert!(!parse_ok("levenshtein(email) > 5").evaluate(&a, &missing));
}

#[test]
fn scores_ignore_case_unless_case_sensitive() {
    use fita_expr::CaseSensitive;
    let a = record("1", &[("city", "Madrid")]);
    let b = record("2", &[("city", "MADRID")]);
    let condition = parse_ok("levenshtein(city) == 0");
    assert!(condition.evaluate(&a, &b));
    let exact = CaseSensitive::new(["city"]);
    assert!(!condition.evaluate_with(&a, &b, &exact));
}

#[test]
fn score_conditions_print_as_written() {
    let condition = Condition::Score {
        function: ScoreFunction::Levenshtein,
        attribute: "code".into(),
        comparison: Comparison {
            operator: Operator::LessOrEqual,
            value: 2.0,
        },
    };
    assert_eq!(condition.to_string(), "levenshtein(code) <= 2");
    assert_eq!(
        parse_ok("similarity(email)>=0.85").to_string(),
        "similarity(email) >= 0.85"
    );
    assert_eq!(condition.function(), "levenshtein");
    assert_eq!(condition.attributes(), ["code"]);
}
