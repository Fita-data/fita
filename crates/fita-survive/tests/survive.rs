//! Survivorship strategies. Moved from the unit tests of `src/lib.rs`, plus
//! `most_frequent`.

use std::collections::BTreeMap;

use chrono::{DateTime, TimeZone, Utc};
use fita_core::{NormalizedRecord, RecordKey, Strategy};
use fita_survive::{choose, survive};

fn record(
    source: &str,
    id: &str,
    values: &[(&str, &str)],
    modified_day: Option<u32>,
) -> NormalizedRecord {
    NormalizedRecord {
        key: RecordKey::new(source, id),
        values: values
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        modified_at: modified_day.map(day),
        valid: Default::default(),
    }
}

fn day(n: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, n, 0, 0, 0).unwrap()
}

fn source(names: &[&str]) -> Strategy {
    Strategy::Source(names.iter().map(|n| n.to_string()).collect())
}

#[test]
fn source_priority_picks_the_first_listed_source_with_a_value() {
    let billing = record("billing", "1", &[("email", "a@example.com")], None);
    let crm_empty = record("crm", "7", &[], None);
    let erp = record("erp", "3", &[("email", "b@example.com")], None);
    let members = [&billing, &crm_empty, &erp];

    let value = choose(&members, "email", &[source(&["crm", "erp", "billing"])]).unwrap();
    assert_eq!(value.value, "b@example.com");
    assert_eq!(value.record, RecordKey::new("erp", "3"));
    assert_eq!(value.source(), "erp");
    assert_eq!(value.strategy, source(&["crm", "erp", "billing"]));
}

#[test]
fn most_recent_picks_the_latest_dated_value() {
    let old = record("crm", "1", &[("phone", "600000001")], Some(1));
    let undated = record("crm", "2", &[("phone", "600000002")], None);
    let new = record("billing", "3", &[("phone", "600000003")], Some(5));
    let newest_empty = record("billing", "4", &[], Some(9));
    let members = [&old, &undated, &new, &newest_empty];

    let value = choose(&members, "phone", &[Strategy::MostRecent]).unwrap();
    assert_eq!(value.value, "600000003");
    assert_eq!(value.strategy, Strategy::MostRecent);
}

#[test]
fn most_recent_ties_go_to_the_first_member() {
    let a = record("crm", "1", &[("phone", "1")], Some(2));
    let b = record("crm", "2", &[("phone", "2")], Some(2));
    let value = choose(&[&a, &b], "phone", &[Strategy::MostRecent]).unwrap();
    assert_eq!(value.record.id, "1");
}

#[test]
fn strategies_are_tried_in_order() {
    let crm = record("crm", "1", &[("email", "old@example.com")], Some(1));
    let web = record("web", "2", &[("email", "new@example.com")], Some(3));
    let members = [&crm, &web];

    let value = choose(
        &members,
        "email",
        &[source(&["billing"]), Strategy::MostRecent],
    )
    .unwrap();
    assert_eq!(value.value, "new@example.com");
    assert_eq!(value.strategy, Strategy::MostRecent);
}

#[test]
fn falls_back_to_the_first_non_empty_value() {
    let empty = record("crm", "1", &[], None);
    let filled = record("billing", "2", &[("tax_id", "B00000001")], None);
    let members = [&empty, &filled];

    let value = choose(&members, "tax_id", &[Strategy::MostRecent]).unwrap();
    assert_eq!(value.value, "B00000001");
    assert_eq!(value.record, RecordKey::new("billing", "2"));
    assert_eq!(value.strategy, Strategy::FirstNonEmpty);

    let value = choose(&members, "tax_id", &[]).unwrap();
    assert_eq!(value.strategy, Strategy::FirstNonEmpty);
}

#[test]
fn empty_everywhere_gives_nothing() {
    let a = record("crm", "1", &[], Some(1));
    assert_eq!(choose(&[&a], "email", &[Strategy::MostRecent]), None);
    assert_eq!(choose(&[], "email", &[]), None);
}

#[test]
fn survive_builds_every_attribute() {
    let crm = record("crm", "1", &[("email", "ana@example.com")], None);
    let billing = record(
        "billing",
        "2",
        &[("email", "facturas@example.com"), ("tax_id", "B00000001")],
        None,
    );
    let attributes = vec![
        "tax_id".to_string(),
        "email".to_string(),
        "phone".to_string(),
    ];
    let strategies = BTreeMap::from([("email".to_string(), vec![source(&["billing"])])]);

    let values = survive(&[&crm, &billing], &attributes, &strategies);
    assert_eq!(values.len(), 2);
    assert_eq!(values["email"].value, "facturas@example.com");
    assert_eq!(values["tax_id"].strategy, Strategy::FirstNonEmpty);
    assert!(!values.contains_key("phone"));
}

#[test]
fn most_frequent_picks_the_value_most_members_have() {
    let a = record("crm", "1", &[("city", "MADRID")], None);
    let b = record("crm", "2", &[("city", "Madrid")], None);
    let c = record("erp", "3", &[("city", "Madrid")], None);
    let d = record("erp", "4", &[], None);
    let chosen = choose(&[&a, &d, &b, &c], "city", &[Strategy::MostFrequent]).unwrap();
    assert_eq!(chosen.value, "Madrid");
    assert_eq!(chosen.record, RecordKey::new("crm", "2"));
    assert_eq!(chosen.strategy, Strategy::MostFrequent);
}

#[test]
fn most_frequent_ties_go_to_the_first_value() {
    let a = record("crm", "1", &[("city", "Sevilla")], None);
    let b = record("crm", "2", &[("city", "Madrid")], None);
    let chosen = choose(&[&a, &b], "city", &[Strategy::MostFrequent]).unwrap();
    assert_eq!(chosen.value, "Sevilla");
    assert!(choose(&[], "city", &[Strategy::MostFrequent]).is_none());
}
