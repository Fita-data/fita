//! Rules with scores, contains() and in_list() in the matcher.

mod common;

use common::*;
use fita_match::cluster;

#[test]
fn a_typo_is_joined_by_a_similarity_rule() {
    let records = vec![
        record(
            "1",
            &[("name", "TRANSPORTES FICTICIOS SA"), ("city", "Sevilla")],
        ),
        record(
            "2",
            &[("name", "TRANSPORTES FICTISIOS SA"), ("city", "Sevilla")],
        ),
        record(
            "3",
            &[("name", "TRANSPORTES OTROS SL"), ("city", "Sevilla")],
        ),
    ];
    let rules = [merge(
        "similar_name",
        &[
            "prefix(name, 4)",
            "jaro_winkler(name) >= 0.95",
            "equal(city)",
        ],
    )];
    let matching = cluster(&records, &rules);
    assert_eq!(members(&matching.clusters), vec![vec![0, 1], vec![2]]);
}

#[test]
fn a_low_score_keeps_records_apart() {
    // Same tax id, but names that have nothing in common: never together.
    let records = vec![
        record(
            "1",
            &[("tax_id", "B82135765"), ("name", "SUMINISTROS INVENTADOS")],
        ),
        record(
            "2",
            &[("tax_id", "B82135765"), ("name", "TALLERES EJEMPLARES")],
        ),
    ];
    let rules = [
        merge("same_tax_id", &["equal(tax_id)"]),
        never("unrelated_names", &["token_set(name) < 0.5"]),
    ];
    let matching = cluster(&records, &rules);
    assert_eq!(members(&matching.clusters), vec![vec![0], vec![1]]);
    assert_eq!(matching.blocked[0].never_merge, "unrelated_names");
}

#[test]
fn contains_and_in_list_filter_pairs() {
    let records = vec![
        record("1", &[("city", "Madrid"), ("name", "HOSPITAL NORTE")]),
        record("2", &[("city", "MADRID"), ("name", "HOSPITAL NORTE SL")]),
        record("3", &[("city", "Berlin"), ("name", "HOSPITAL NORTE")]),
        record("4", &[("city", "Berlin"), ("name", "HOSPITAL NORTE GMBH")]),
    ];
    let rules = [merge(
        "hospitals_in_spain",
        &[
            "prefix(name, 8)",
            "contains(name, 'HOSPITAL')",
            "in_list(city, Madrid, Sevilla)",
        ],
    )];
    let matching = cluster(&records, &rules);
    assert_eq!(
        members(&matching.clusters),
        vec![vec![0, 1], vec![2], vec![3]]
    );
}
