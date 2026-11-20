//! Evaluating conditions and expressions on pairs of normalized records.

mod common;

use common::*;
use fita_core::NormalizedRecord;
use fita_expr::{Condition, Expr};

#[test]
fn equal_holds_when_both_values_are_the_same() {
    let condition = parse_ok("equal(tax_id)");
    let a = record("1", &[("tax_id", "B00000001")]);
    let b = record("2", &[("tax_id", "B00000001")]);
    let c = record("3", &[("tax_id", "B00000002")]);
    assert!(condition.evaluate(&a, &b));
    assert!(!condition.evaluate(&a, &c));
}

#[test]
fn different_holds_when_both_values_differ() {
    let condition = parse_ok("different(tax_id)");
    let a = record("1", &[("tax_id", "B00000001")]);
    let b = record("2", &[("tax_id", "B00000001")]);
    let c = record("3", &[("tax_id", "B00000002")]);
    assert!(!condition.evaluate(&a, &b));
    assert!(condition.evaluate(&a, &c));
}

#[test]
fn a_missing_value_satisfies_neither() {
    let full = record("1", &[("tax_id", "B00000001")]);
    let missing = record("2", &[]);
    let blank = record("3", &[("tax_id", "")]);
    for text in ["equal(tax_id)", "different(tax_id)"] {
        let condition = parse_ok(text);
        for (left, right) in [
            (&full, &missing),
            (&missing, &full),
            (&missing, &missing),
            (&full, &blank),
            (&blank, &blank),
        ] {
            assert!(
                !condition.evaluate(left, right),
                "{text} on {:?} and {:?}",
                left.values,
                right.values
            );
        }
    }
}

#[test]
fn values_are_compared_without_regard_to_case() {
    let madrid = record("1", &[("city", "Madrid")]);
    let upper = record("2", &[("city", "MADRID")]);
    let sevilla = record("3", &[("city", "Sevilla")]);
    assert!(parse_ok("equal(city)").evaluate(&madrid, &upper));
    assert!(!parse_ok("different(city)").evaluate(&madrid, &upper));
    assert!(parse_ok("different(city)").evaluate(&madrid, &sevilla));
    assert!(parse_ok("prefix(city, 3)").evaluate(&madrid, &upper));
    assert!(parse_ok("suffix(city, 3)").evaluate(&madrid, &upper));
}

#[test]
fn case_is_ignored_in_any_language() {
    let lower = record("1", &[("razón_social", "ñandú sl")]);
    let upper = record("2", &[("razón_social", "ÑANDÚ SL")]);
    assert!(parse_ok("equal(razón_social)").evaluate(&lower, &upper));
    assert!(parse_ok("prefix(razón_social, 5)").evaluate(&lower, &upper));
    // Accents are not case: they still differ.
    let plain = record("3", &[("razón_social", "NANDU SL")]);
    assert!(parse_ok("different(razón_social)").evaluate(&upper, &plain));
}

#[test]
fn case_variants_keep_exactly_one_of_equal_different_and_empty() {
    let records = [
        record("1", &[("city", "Madrid")]),
        record("2", &[("city", "MADRID")]),
        record("3", &[("city", "madrid")]),
        record("4", &[]),
    ];
    let conditions = [
        parse_ok("equal(city)"),
        parse_ok("different(city)"),
        parse_ok("empty(city)"),
    ];
    for left in &records {
        for right in &records {
            let holding = conditions
                .iter()
                .filter(|c| c.evaluate(left, right))
                .count();
            assert_eq!(holding, 1, "{:?} {:?}", left.values, right.values);
        }
    }
}

#[test]
fn keys_fold_to_lower_case_for_grouping_unless_case_sensitive() {
    use fita_expr::{CaseSensitive, Key};
    let upper = record("1", &[("city", "MADRID")]);
    assert_eq!(Key::Whole("city").of(&upper), Some("MADRID"));
    let none = CaseSensitive::default();
    let whole = Key::Whole("city").group_text(&upper, &none);
    assert_eq!(whole.as_deref(), Some("madrid"));
    let prefix = Key::Prefix("city", 3).group_text(&upper, &none);
    assert_eq!(prefix.as_deref(), Some("mad"));
    assert_eq!(
        Key::Suffix("city", 9).group_text(&record("2", &[]), &none),
        None
    );
    let city = CaseSensitive::new(["city"]);
    let exact = Key::Whole("city").group_text(&upper, &city);
    assert_eq!(exact.as_deref(), Some("MADRID"));
}

#[test]
fn case_sensitive_attributes_compare_with_their_case() {
    use fita_expr::CaseSensitive;
    let madrid = record("1", &[("city", "Madrid"), ("email", "A@example.com")]);
    let upper = record("2", &[("city", "MADRID"), ("email", "a@example.com")]);
    let case = CaseSensitive::new(["city"]);
    let expr = |text: &str| Expr::Condition(parse_ok(text));
    assert!(!expr("equal(city)").evaluate_with(&madrid, &upper, &case));
    assert!(expr("different(city)").evaluate_with(&madrid, &upper, &case));
    assert!(!expr("prefix(city, 3)").evaluate_with(&madrid, &upper, &case));
    // Other attributes still ignore case, and so does evaluate() without a set.
    assert!(expr("equal(email)").evaluate_with(&madrid, &upper, &case));
    assert!(expr("equal(city)").evaluate(&madrid, &upper));
    assert!(case.contains("city"));
    assert!(!case.contains("email"));
}

#[test]
fn conditions_are_symmetric() {
    let a = record("1", &[("tax_id", "A"), ("postcode", "28001")]);
    let b = record("2", &[("tax_id", "A"), ("postcode", "08001")]);
    for text in [
        "equal(tax_id)",
        "different(tax_id)",
        "equal(postcode)",
        "different(postcode)",
    ] {
        let condition = parse_ok(text);
        assert_eq!(
            condition.evaluate(&a, &b),
            condition.evaluate(&b, &a),
            "{text}"
        );
    }
}

#[test]
fn other_attributes_do_not_matter() {
    let condition = parse_ok("equal(tax_id)");
    let a = record("1", &[("tax_id", "A"), ("email", "x@example.com")]);
    let b = record("2", &[("tax_id", "A"), ("email", "y@example.com")]);
    assert!(condition.evaluate(&a, &b));
}

fn all(texts: &[&str]) -> Expr {
    Expr::All(
        texts
            .iter()
            .map(|text| Expr::Condition(parse_ok(text)))
            .collect(),
    )
}

#[test]
fn all_needs_every_condition() {
    let expr = all(&["equal(tax_id)", "different(postcode)"]);
    let a = record("1", &[("tax_id", "A"), ("postcode", "28001")]);
    let b = record("2", &[("tax_id", "A"), ("postcode", "08001")]);
    let c = record("3", &[("tax_id", "A"), ("postcode", "28001")]);
    let d = record("4", &[("tax_id", "A")]);
    assert!(expr.evaluate(&a, &b));
    assert!(!expr.evaluate(&a, &c), "same postcode");
    assert!(!expr.evaluate(&a, &d), "postcode missing");
}

#[test]
fn all_can_nest() {
    let expr = Expr::All(vec![
        all(&["equal(tax_id)"]),
        Expr::All(vec![all(&["equal(postcode)"])]),
    ]);
    let a = record("1", &[("tax_id", "A"), ("postcode", "28001")]);
    let b = record("2", &[("tax_id", "A"), ("postcode", "28001")]);
    let c = record("3", &[("tax_id", "A"), ("postcode", "08001")]);
    assert!(expr.evaluate(&a, &b));
    assert!(!expr.evaluate(&a, &c));
}

#[test]
fn an_empty_all_holds() {
    let a = record("1", &[]);
    assert!(Expr::All(Vec::new()).evaluate(&a, &a));
}

#[test]
fn lists_conditions_and_equal_attributes() {
    let expr = Expr::All(vec![
        Expr::Condition(parse_ok("equal(tax_id)")),
        Expr::Condition(parse_ok("different(email)")),
        all(&["equal(postcode)"]),
    ]);
    let functions: Vec<&str> = expr.conditions().iter().map(|c| c.function()).collect();
    assert_eq!(functions, ["equal", "different", "equal"]);
    assert_eq!(expr.equal_attributes(), ["tax_id", "postcode"]);

    let single = Expr::Condition(Condition::Different("tax_id".into()));
    assert!(single.equal_attributes().is_empty());
    assert_eq!(
        single.conditions(),
        [&Condition::Different("tax_id".into())]
    );
}

#[test]
fn empty_holds_when_either_value_is_missing() {
    let condition = parse_ok("empty(tax_id)");
    let full = record("1", &[("tax_id", "A")]);
    let other = record("2", &[("tax_id", "B")]);
    let missing = record("3", &[]);
    let blank = record("4", &[("tax_id", "")]);
    assert!(!condition.evaluate(&full, &other));
    assert!(!condition.evaluate(&full, &full));
    assert!(condition.evaluate(&full, &missing));
    assert!(condition.evaluate(&missing, &full));
    assert!(condition.evaluate(&missing, &missing));
    assert!(condition.evaluate(&full, &blank));
}

#[test]
fn exactly_one_of_equal_different_and_empty_holds() {
    let records = [
        record("1", &[("tax_id", "A")]),
        record("2", &[("tax_id", "A")]),
        record("3", &[("tax_id", "B")]),
        record("4", &[]),
        record("5", &[("tax_id", "")]),
    ];
    let conditions = [
        parse_ok("equal(tax_id)"),
        parse_ok("different(tax_id)"),
        parse_ok("empty(tax_id)"),
    ];
    for left in &records {
        for right in &records {
            let holding: Vec<&str> = conditions
                .iter()
                .filter(|c| c.evaluate(left, right))
                .map(|c| c.function())
                .collect();
            assert_eq!(
                holding.len(),
                1,
                "{:?} {:?}: {holding:?}",
                left.values,
                right.values
            );
        }
    }
}

#[test]
fn valid_holds_when_both_values_passed_their_validator() {
    let condition = parse_ok("valid(tax_id)");
    let good = checked("1", &[("tax_id", "A")], &["tax_id"]);
    let also_good = checked("2", &[("tax_id", "B")], &["tax_id"]);
    let unchecked = record("3", &[("tax_id", "C")]);
    let missing = checked("4", &[], &["tax_id"]);
    assert!(condition.evaluate(&good, &also_good));
    assert!(!condition.evaluate(&good, &unchecked));
    assert!(!condition.evaluate(&unchecked, &good));
    // A record that claims a valid attribute without a value is not valid.
    assert!(!condition.evaluate(&good, &missing));
}

#[test]
fn valid_is_about_its_own_attribute() {
    let condition = parse_ok("valid(tax_id)");
    let a = checked(
        "1",
        &[("tax_id", "A"), ("email", "x@example.com")],
        &["email"],
    );
    let b = checked(
        "2",
        &[("tax_id", "B"), ("email", "y@example.com")],
        &["email"],
    );
    assert!(!condition.evaluate(&a, &b));
    assert!(parse_ok("valid(email)").evaluate(&a, &b));
}

#[test]
fn different_and_valid_together_mean_two_valid_and_different_values() {
    let expr = all(&["different(tax_id)", "valid(tax_id)"]);
    let valid_a = checked("1", &[("tax_id", "A")], &["tax_id"]);
    let valid_b = checked("2", &[("tax_id", "B")], &["tax_id"]);
    let invalid_b = record("3", &[("tax_id", "B")]);
    let valid_a_again = checked("4", &[("tax_id", "A")], &["tax_id"]);
    assert!(expr.evaluate(&valid_a, &valid_b));
    assert!(!expr.evaluate(&valid_a, &invalid_b), "one is not valid");
    assert!(!expr.evaluate(&valid_a, &valid_a_again), "same value");
}

#[test]
fn empty_and_valid_are_not_equal_attributes() {
    let expr = all(&["equal(email)", "empty(tax_id)", "valid(postcode)"]);
    assert_eq!(expr.equal_attributes(), ["email"]);
    let functions: Vec<&str> = expr.conditions().iter().map(|c| c.function()).collect();
    assert_eq!(functions, ["equal", "empty", "valid"]);
}

#[test]
fn the_records_valid_set_is_read_through_is_valid() {
    let record: NormalizedRecord = checked("1", &[("tax_id", "A")], &["tax_id", "email"]);
    assert!(record.is_valid("tax_id"));
    assert!(!record.is_valid("email"), "no value");
    assert!(!record.is_valid("postcode"));
}

#[test]
fn lists_the_attributes_that_must_be_valid() {
    let expr = all(&[
        "equal(email)",
        "valid(tax_id)",
        "different(postcode)",
        "valid(postcode)",
    ]);
    assert_eq!(expr.valid_attributes(), ["tax_id", "postcode"]);
    assert!(all(&["equal(email)"]).valid_attributes().is_empty());
}

#[test]
fn prefix_compares_the_first_characters() {
    let condition = parse_ok("prefix(tax_id, 4)");
    let a = record("1", &[("tax_id", "ABCD1234")]);
    let b = record("2", &[("tax_id", "ABCD9999")]);
    let c = record("3", &[("tax_id", "ABCE1234")]);
    assert!(condition.evaluate(&a, &b));
    assert!(!condition.evaluate(&a, &c));
}

#[test]
fn suffix_compares_the_last_characters() {
    let condition = parse_ok("suffix(tax_id, 3)");
    let a = record("1", &[("tax_id", "ES00001234")]);
    let b = record("2", &[("tax_id", "PT99999234")]);
    let c = record("3", &[("tax_id", "ES00001235")]);
    assert!(condition.evaluate(&a, &b));
    assert!(!condition.evaluate(&a, &c));
}

#[test]
fn a_value_shorter_than_the_count_is_used_whole() {
    let prefix = parse_ok("prefix(tax_id, 4)");
    let suffix = parse_ok("suffix(tax_id, 4)");
    let short = record("1", &[("tax_id", "AB")]);
    let same = record("2", &[("tax_id", "AB")]);
    let longer = record("3", &[("tax_id", "ABCD")]);
    // Identical values always match, whatever their length.
    assert!(prefix.evaluate(&short, &same));
    assert!(suffix.evaluate(&short, &same));
    // "AB" is not "ABCD": the short value has no 4 characters to share.
    assert!(!prefix.evaluate(&short, &longer));
    assert!(!suffix.evaluate(&short, &longer));
}

#[test]
fn prefix_and_suffix_count_characters_not_bytes() {
    let a = record("1", &[("razón_social", "ÑANDÚ SL")]);
    let b = record("2", &[("razón_social", "ÑANDÚ SA")]);
    assert!(parse_ok("prefix(razón_social, 5)").evaluate(&a, &b));
    assert!(!parse_ok("prefix(razón_social, 8)").evaluate(&a, &b));
    let c = record("3", &[("razón_social", "CAFÉ ÑU")]);
    let d = record("4", &[("razón_social", "TÉ ÑU")]);
    assert!(parse_ok("suffix(razón_social, 4)").evaluate(&c, &d));
}

#[test]
fn prefix_and_suffix_need_both_values() {
    let condition = parse_ok("prefix(tax_id, 2)");
    let full = record("1", &[("tax_id", "AB")]);
    let missing = record("2", &[]);
    let blank = record("3", &[("tax_id", "")]);
    assert!(!condition.evaluate(&full, &missing));
    assert!(!condition.evaluate(&missing, &missing));
    assert!(!condition.evaluate(&full, &blank));
    assert!(!parse_ok("suffix(tax_id, 2)").evaluate(&missing, &full));
}

#[test]
fn keys_cover_equal_prefix_and_suffix() {
    use fita_expr::Key;
    let expr = all(&[
        "equal(email)",
        "different(postcode)",
        "prefix(tax_id, 4)",
        "suffix(postcode, 2)",
    ]);
    assert_eq!(
        expr.keys(),
        [
            Key::Whole("email"),
            Key::Prefix("tax_id", 4),
            Key::Suffix("postcode", 2)
        ]
    );
    let record = record("1", &[("email", "x@example.com"), ("tax_id", "ABCDEF")]);
    assert_eq!(Key::Whole("email").of(&record), Some("x@example.com"));
    assert_eq!(Key::Prefix("tax_id", 4).of(&record), Some("ABCD"));
    assert_eq!(Key::Suffix("tax_id", 2).of(&record), Some("EF"));
    assert_eq!(Key::Suffix("postcode", 2).of(&record), None);
    assert_eq!(Key::Prefix("tax_id", 4).attribute(), "tax_id");
}

#[test]
fn contains_needs_the_text_in_both_values_as_whole_words() {
    let condition = parse_ok("contains(razón_social, 'SL')");
    let a = record("1", &[("razón_social", "INVENTADOS SL")]);
    let b = record("2", &[("razón_social", "FICTICIOS SL")]);
    let slovak = record("3", &[("razón_social", "SLOVAK TRADE")]);
    let missing = record("4", &[]);
    assert!(condition.evaluate(&a, &b));
    assert!(
        !condition.evaluate(&a, &slovak),
        "SL inside SLOVAK is not a word"
    );
    assert!(!condition.evaluate(&a, &missing));
    // Case does not matter by default, and texts that start with a symbol
    // match inside a word.
    let lower = record("5", &[("razón_social", "inventados sl")]);
    assert!(condition.evaluate(&a, &lower));
    let mail = parse_ok("contains(email, '@example.com')");
    let x = record("6", &[("email", "ana@example.com")]);
    let y = record("7", &[("email", "luis@EXAMPLE.com")]);
    assert!(mail.evaluate(&x, &y));
    let word = parse_ok("contains(email, 'example')");
    assert!(
        word.evaluate(&x, &y),
        "example is a word of ana@example.com"
    );
}

#[test]
fn in_list_needs_both_values_in_the_list() {
    let condition = parse_ok("in_list(postcode, 08001, '28001', X1)");
    let barcelona = record("1", &[("postcode", "08001")]);
    let madrid = record("2", &[("postcode", "28001")]);
    let other = record("3", &[("postcode", "41001")]);
    let code = record("4", &[("postcode", "x1")]);
    assert!(condition.evaluate(&barcelona, &madrid));
    assert!(
        condition.evaluate(&barcelona, &code),
        "case does not matter"
    );
    assert!(!condition.evaluate(&barcelona, &other));
    assert!(!condition.evaluate(&barcelona, &record("5", &[])));
    // 08001 keeps its leading zero: 8001 is not in the list.
    let short = record("6", &[("postcode", "8001")]);
    assert!(!condition.evaluate(&short, &short));
    assert_eq!(
        condition.to_string(),
        "in_list(postcode, '08001', '28001', 'X1')"
    );
    assert_eq!(
        parse_ok("contains(email, \"it's\")").to_string(),
        "contains(email, \"it's\")"
    );
}

#[test]
fn contradictions_and_implications_of_the_new_functions() {
    let contradicts = |a: &str, b: &str| parse_ok(a).contradicts(&parse_ok(b));
    let implies = |a: &str, b: &str| parse_ok(a).implies(&parse_ok(b));
    // Ranges of the same function that do not meet.
    assert!(contradicts(
        "jaro_winkler(email) >= 0.9",
        "jaro_winkler(email) < 0.5"
    ));
    assert!(contradicts(
        "levenshtein(email) <= 1",
        "levenshtein(email) > 3"
    ));
    assert!(!contradicts(
        "jaro_winkler(email) >= 0.5",
        "jaro_winkler(email) <= 0.9"
    ));
    assert!(!contradicts(
        "jaro_winkler(email) >= 0.9",
        "token_set(email) < 0.5"
    ));
    assert!(!contradicts(
        "jaro_winkler(email) >= 0.9",
        "jaro_winkler(email) != 0.95"
    ));
    // equal() means a score of 1 and a distance of 0.
    assert!(contradicts("equal(email)", "levenshtein(email) >= 1"));
    assert!(contradicts("equal(email)", "similarity(email) < 0.5"));
    assert!(implies("equal(email)", "similarity(email) >= 0.8"));
    assert!(implies("equal(email)", "levenshtein(email) <= 2"));
    // Everything needs values.
    assert!(contradicts("empty(email)", "contains(email, 'x')"));
    assert!(contradicts("in_list(email, a)", "empty(email)"));
    assert!(contradicts("jaro_winkler(email) > 0.5", "empty(email)"));
    // A narrower range implies a wider one.
    assert!(implies(
        "jaro_winkler(email) >= 0.95",
        "jaro_winkler(email) >= 0.9"
    ));
    assert!(!implies(
        "jaro_winkler(email) >= 0.9",
        "jaro_winkler(email) >= 0.95"
    ));
    // Lists.
    assert!(contradicts("in_list(email, a, b)", "in_list(email, c)"));
    assert!(!contradicts("in_list(email, a, b)", "in_list(email, B, c)"));
    assert!(implies("in_list(email, a)", "in_list(email, a, b)"));
    assert!(!implies("in_list(email, a, b)", "in_list(email, a)"));
}

#[test]
fn which_conditions_exclude_equal_values() {
    let excludes = |text: &str| parse_ok(text).excludes_equal_values();
    assert!(excludes("different(email)"));
    assert!(excludes("similarity(email) < 0.5"));
    assert!(excludes("levenshtein(email) >= 2"));
    assert!(!excludes("similarity(email) >= 0.5"));
    assert!(!excludes("levenshtein(email) <= 2"));
    assert!(!excludes("equal(email)"));
    assert!(!excludes("in_list(email, a)"));
}

#[test]
fn hints_about_a_single_comparison() {
    let hints = |text: &str| parse_ok(text).hints();
    assert_eq!(
        hints("similarity(email) >= 0"),
        ["similarity(email) >= 0 holds for any two values, so it only requires both records to have one"]
    );
    assert_eq!(
        hints("levenshtein(email) >= 0.9"),
        ["levenshtein(email) >= 0.9 compares a distance like a score: levenshtein counts single character edits, a whole number, and lower is closer, as in levenshtein(email) <= 2"]
    );
    assert!(hints("levenshtein(email) <= 2").is_empty());
    assert!(hints("similarity(email) >= 0.85").is_empty());
    assert!(hints("equal(email)").is_empty());
}
