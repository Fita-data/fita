//! prefix() and suffix() find candidate pairs, like equal().

mod common;

use common::*;
use fita_match::cluster;

#[test]
fn a_rule_with_only_prefix_finds_its_pairs() {
    let records = vec![
        record("1", &[("name", "SUMINISTROS INVENTADOS SL")]),
        record("2", &[("name", "SUMINISTROS INVENTADOS")]),
        record("3", &[("name", "SUMINISTROS FICTICIOS SA")]),
        record("4", &[("name", "TRANSPORTES FICTICIOS SA")]),
    ];
    let rules = [merge("same_start", &["prefix(name, 22)"])];
    let matching = cluster(&records, &rules);
    assert_eq!(
        members(&matching.clusters),
        vec![vec![0, 1], vec![2], vec![3]]
    );
}

#[test]
fn a_rule_with_only_suffix_finds_its_pairs() {
    // The same account in two formats: only the last digits agree.
    let records = vec![
        record("1", &[("account", "ES9121000418450200051332")]),
        record("2", &[("account", "0418450200051332")]),
        record("3", &[("account", "ES9121000418450200059999")]),
    ];
    let rules = [merge("same_account_end", &["suffix(account, 10)"])];
    let matching = cluster(&records, &rules);
    assert_eq!(members(&matching.clusters), vec![vec![0, 1], vec![2]]);
}

#[test]
fn prefix_and_equal_together_make_one_key() {
    let records = vec![
        record("1", &[("name", "ACME IBERIA"), ("city", "MADRID")]),
        record("2", &[("name", "ACME INDUSTRIAS"), ("city", "MADRID")]),
        record("3", &[("name", "ACME IBERIA"), ("city", "SEVILLA")]),
    ];
    let rules = [merge("r", &["prefix(name, 4)", "equal(city)"])];
    let matching = cluster(&records, &rules);
    assert_eq!(members(&matching.clusters), vec![vec![0, 1], vec![2]]);
}

#[test]
fn records_without_the_value_are_not_grouped() {
    let records = vec![
        record("1", &[("name", "ACME")]),
        record("2", &[]),
        record("3", &[("name", "")]),
    ];
    let matching = cluster(&records, &[merge("r", &["prefix(name, 2)"])]);
    assert_eq!(members(&matching.clusters), vec![vec![0], vec![1], vec![2]]);
}

#[test]
fn grouping_ignores_case() {
    let records = vec![
        record("1", &[("name", "ACME"), ("city", "Madrid")]),
        record("2", &[("name", "ACME"), ("city", "MADRID")]),
        record("3", &[("name", "ACME"), ("city", "Sevilla")]),
    ];
    let matching = cluster(&records, &[merge("r", &["prefix(name, 4)", "equal(city)"])]);
    assert_eq!(members(&matching.clusters), vec![vec![0, 1], vec![2]]);
}

#[test]
fn grouping_keeps_case_for_case_sensitive_attributes() {
    let records = vec![
        record("1", &[("name", "ACME"), ("city", "Madrid")]),
        record("2", &[("name", "ACME"), ("city", "MADRID")]),
        record("3", &[("name", "ACME"), ("city", "Madrid")]),
    ];
    let mut rule = merge("r", &["prefix(name, 4)", "equal(city)"]);
    rule.case_sensitive = fita_expr::CaseSensitive::new(["city"]);
    let matching = cluster(&records, &[rule]);
    assert_eq!(members(&matching.clusters), vec![vec![0, 2], vec![1]]);
}
