//! Survivorship strategies as written in `rules/*.yaml`: the supported
//! ones, the documented ones not supported yet, and mistakes.

mod common;

use fita_core::Strategy;

use common::*;

/// A rules file whose `email` survivorship lists `strategies`, one per line
/// and quoted, so YAML never splits them.
fn rules(strategies: &[&str]) -> &'static str {
    let mut text = String::from("domain: customers\nsurvivorship:\n  email:\n");
    for strategy in strategies {
        text.push_str(&format!("    - '{strategy}'\n"));
    }
    Box::leak(text.into_boxed_str())
}

#[test]
fn supported_strategies_load_in_order() {
    let project = load_ok(&with(
        "rules/customers.yaml",
        rules(&["source(crm, billing)", "most_recent", "most_frequent"]),
    ));
    assert_eq!(
        project.rules_of("customers").unwrap().survivorship["email"],
        vec![
            Strategy::Source(vec!["crm".into(), "billing".into()]),
            Strategy::MostRecent,
            Strategy::MostFrequent,
        ]
    );
}

#[test]
fn documented_strategies_not_supported_yet_are_skipped_with_a_warning() {
    let project = load_ok(&with(
        "rules/customers.yaml",
        rules(&["valid", "most_recent"]),
    ));
    let warnings: Vec<String> = project.warnings.iter().map(ToString::to_string).collect();
    assert_has(&warnings, "valid is not supported yet and is skipped");
    assert_eq!(
        project.rules_of("customers").unwrap().survivorship["email"],
        vec![Strategy::MostRecent]
    );
}

#[test]
fn mistakes_are_errors() {
    for (strategy, expected) in [
        ("newest", "unknown survivorship strategy \"newest\""),
        (
            "first_non_empty",
            "unknown survivorship strategy \"first_non_empty\"",
        ),
        ("source()", "\"source()\" must list source names"),
        (
            "source(crm",
            "\"source(crm\" is missing a closing parenthesis",
        ),
        ("source(crm,)", "\"source(crm,)\" must list source names"),
    ] {
        let errors = load_errors(&with("rules/customers.yaml", rules(&[strategy])));
        assert_has(&errors, expected);
    }
}
