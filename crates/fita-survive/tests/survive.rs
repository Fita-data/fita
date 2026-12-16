//! Survivorship strategies. Moved from the unit tests of `src/lib.rs`, plus
//! `most_frequent`.

use std::collections::BTreeMap;

use fita_core::{NormalizedRecord, RecordKey, Strategy};
use fita_survive::{choose, survive, survive_with_parents};
use jiff::Timestamp;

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

fn day(n: u32) -> Timestamp {
    format!("2026-01-{n:02}T00:00:00Z").parse().unwrap()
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
    assert_eq!(choose::<NormalizedRecord>(&[], "email", &[]), None);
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
    assert!(choose::<NormalizedRecord>(&[], "city", &[Strategy::MostFrequent]).is_none());
}

#[test]
fn derived_attributes_follow_the_member_of_their_parent() {
    let billing = record(
        "billing",
        "1",
        &[("address", "CALLE MAYOR 1"), ("address.street", "MAYOR")],
        None,
    );
    let crm = record(
        "crm",
        "7",
        &[
            ("address", "C/ MAYOR, 1, 28001"),
            ("address.street", "MAYOR"),
            ("address.postcode", "28001"),
        ],
        None,
    );
    let members = [&billing, &crm];
    let attributes: Vec<String> = ["address", "address.street", "address.postcode"]
        .map(String::from)
        .to_vec();
    let parents: BTreeMap<String, String> = [
        ("address.street".to_string(), "address".to_string()),
        ("address.postcode".to_string(), "address".to_string()),
    ]
    .into();

    // Without strategies of its own, a part comes from the record that gave
    // its parent, even when another member has a value for it.
    let strategies = BTreeMap::from([("address".to_string(), vec![source(&["billing"])])]);
    let values = survive_with_parents(&members, &attributes, &parents, &strategies);
    assert_eq!(
        values["address.street"].record,
        RecordKey::new("billing", "1")
    );
    assert_eq!(values["address.street"].strategy, source(&["billing"]));
    assert!(!values.contains_key("address.postcode"));

    // With strategies of its own, it is chosen like any attribute.
    let strategies = BTreeMap::from([
        ("address".to_string(), vec![source(&["billing"])]),
        ("address.postcode".to_string(), vec![Strategy::MostFrequent]),
    ]);
    let values = survive_with_parents(&members, &attributes, &parents, &strategies);
    assert_eq!(values["address.postcode"].value, "28001");
}
