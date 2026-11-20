//! Parsing conditions that are valid.

mod common;

use common::*;
use fita_expr::Condition;

#[test]
fn parses_equal_and_different() {
    assert_eq!(parse_ok("equal(tax_id)"), Condition::Equal("tax_id".into()));
    assert_eq!(
        parse_ok("different(postcode)"),
        Condition::Different("postcode".into())
    );
}

#[test]
fn parses_empty_and_valid() {
    assert_eq!(parse_ok("empty(email)"), Condition::Empty("email".into()));
    assert_eq!(parse_ok("valid(tax_id)"), Condition::Valid("tax_id".into()));
    assert_eq!(parse_ok("empty(email)").function(), "empty");
    assert_eq!(parse_ok("valid(tax_id)").function(), "valid");
    assert_eq!(parse_ok("valid(tax_id)").attributes(), ["tax_id"]);
}

#[test]
fn ignores_spaces_anywhere() {
    assert_eq!(
        parse_ok("  equal ( tax_id )  "),
        Condition::Equal("tax_id".into())
    );
    assert_eq!(
        parse_ok("\tdifferent(\ttax_id\t)"),
        Condition::Different("tax_id".into())
    );
}

#[test]
fn accepts_names_in_any_language_and_with_dashes() {
    assert_eq!(
        parse_ok("equal(razón_social)"),
        Condition::Equal("razón_social".into())
    );
    assert_eq!(
        parse_ok("different(tax-id2)"),
        Condition::Different("tax-id2".into())
    );
}

#[test]
fn asks_the_caller_which_names_are_attributes() {
    let condition = fita_expr::parse("equal(nif)", |name| name == "nif").unwrap();
    assert_eq!(condition, Condition::Equal("nif".into()));
}

#[test]
fn reports_function_and_attributes() {
    let equal = parse_ok("equal(tax_id)");
    assert_eq!(equal.function(), "equal");
    assert_eq!(equal.attributes(), ["tax_id"]);
    let different = parse_ok("different(email)");
    assert_eq!(different.function(), "different");
    assert_eq!(different.attributes(), ["email"]);
}

#[test]
fn conditions_print_as_written_in_a_rule() {
    assert_eq!(parse_ok(" equal( tax_id )").to_string(), "equal(tax_id)");
    assert_eq!(
        parse_ok("valid(razón_social)").to_string(),
        "valid(razón_social)"
    );
}

#[test]
fn tells_which_conditions_contradict() {
    let pairs = [
        ("equal(tax_id)", "different(tax_id)", true),
        ("equal(tax_id)", "empty(tax_id)", true),
        ("different(tax_id)", "empty(tax_id)", true),
        ("valid(tax_id)", "empty(tax_id)", true),
        ("equal(tax_id)", "valid(tax_id)", false),
        ("different(tax_id)", "valid(tax_id)", false),
        ("equal(tax_id)", "equal(tax_id)", false),
        ("equal(tax_id)", "empty(email)", false),
    ];
    for (a, b, expected) in pairs {
        let (a, b) = (parse_ok(a), parse_ok(b));
        assert_eq!(a.contradicts(&b), expected, "{a} {b}");
        assert_eq!(b.contradicts(&a), expected, "{b} {a}");
    }
}

#[test]
fn parses_prefix_and_suffix() {
    assert_eq!(
        parse_ok("prefix(tax_id, 4)"),
        Condition::Prefix {
            attribute: "tax_id".into(),
            length: 4
        }
    );
    assert_eq!(
        parse_ok("suffix( email ,12 )"),
        Condition::Suffix {
            attribute: "email".into(),
            length: 12
        }
    );
    // 4.0 is a whole number too.
    assert_eq!(
        parse_ok("prefix(tax_id, 4.0)").to_string(),
        "prefix(tax_id, 4)"
    );
    assert_eq!(parse_ok("suffix(email, 3)").to_string(), "suffix(email, 3)");
    assert_eq!(parse_ok("suffix(email, 3)").function(), "suffix");
    assert_eq!(parse_ok("prefix(email, 3)").attributes(), ["email"]);
}

#[test]
fn tells_which_conditions_imply_others() {
    let implies = |a: &str, b: &str| parse_ok(a).implies(&parse_ok(b));
    assert!(implies("equal(tax_id)", "prefix(tax_id, 4)"));
    assert!(implies("equal(tax_id)", "suffix(tax_id, 4)"));
    assert!(implies("prefix(tax_id, 8)", "prefix(tax_id, 4)"));
    assert!(implies("suffix(tax_id, 8)", "suffix(tax_id, 4)"));
    assert!(!implies("prefix(tax_id, 4)", "prefix(tax_id, 8)"));
    assert!(
        !implies("prefix(tax_id, 4)", "prefix(tax_id, 4)"),
        "not itself"
    );
    assert!(!implies("prefix(tax_id, 8)", "suffix(tax_id, 4)"));
    assert!(!implies("prefix(tax_id, 4)", "equal(tax_id)"));
    assert!(!implies("equal(email)", "prefix(tax_id, 4)"));
    // prefix and suffix need values, so empty() contradicts them.
    assert!(parse_ok("prefix(tax_id, 4)").contradicts(&parse_ok("empty(tax_id)")));
    assert!(parse_ok("empty(tax_id)").contradicts(&parse_ok("suffix(tax_id, 4)")));
    assert!(!parse_ok("prefix(tax_id, 4)").contradicts(&parse_ok("different(tax_id)")));
    assert!(!parse_ok("empty(tax_id)").contradicts(&parse_ok("empty(tax_id)")));
}

#[test]
fn every_function_is_registered() {
    // A function folder that is not in the registry of src/functions/mod.rs
    // compiles, but its name would be unknown. Every folder there is a
    // function, except the shared ones.
    const SHARED: [&str; 2] = ["arguments", "score"];
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/functions");
    let mut folders: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .filter(|name| !SHARED.contains(&name.as_str()))
        .collect();
    folders.sort();
    let mut registered = fita_expr::function_names();
    registered.sort_unstable();
    assert_eq!(registered, folders);
}
