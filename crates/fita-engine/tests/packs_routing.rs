//! Projects with the Spain and US packs: the first listed pack is the home of
//! the values that do not say their country, values that say it go to the
//! pack that claims them, and a source can name its own home pack. Numbers
//! and amounts are made up.

use std::collections::BTreeMap;
use std::fs;

use fita_core::Store;
use fita_engine::RunSummary;
use fita_store::FileStore;
use tempfile::TempDir;

const DOMAIN: &str = "\
name: contacts
prefix: con
attributes:
  - { name: phone, type: phone, personal: true }
  - { name: amount, type: amount }
";

fn source(name: &str, pack: Option<&str>) -> String {
    let pack = pack.map_or(String::new(), |pack| format!("pack: {pack}\n"));
    format!(
        "name: {name}\ndomain: contacts\nconnector: {{ type: csv, path: data/{name}.csv, separator: ';' }}\nkey: id\nmapping:\n  phone: phone\n  amount: amount\n{pack}"
    )
}

/// Runs a project with `packs` and the sources `(name, pack, csv)`, and
/// returns the summary and the stored value of every record, by `source/id`.
fn run(
    packs: &str,
    sources: &[(&str, Option<&str>, &str)],
) -> (RunSummary, BTreeMap<String, (String, String)>) {
    let dir = TempDir::new().unwrap();
    let mut files: Vec<(String, String)> = vec![
        (
            "fita.yaml".into(),
            format!("name: routing\npacks: [{packs}]\n"),
        ),
        ("domains/contacts.yaml".into(), DOMAIN.into()),
    ];
    for (name, pack, csv) in sources {
        files.push((format!("sources/{name}.yaml"), source(name, *pack)));
        files.push((
            format!("data/{name}.csv"),
            format!("id;phone;amount\n{csv}"),
        ));
    }
    for pack in fita_config::bundled_packs() {
        for (path, content) in &pack.files {
            files.push((path.clone(), content.to_string()));
        }
    }
    for (path, content) in &files {
        let full = dir.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, content).unwrap();
    }
    let summary = fita_engine::run(dir.path(), "contacts").unwrap();
    let stored = FileStore::new(dir.path())
        .normalized_records("contacts")
        .unwrap()
        .into_iter()
        .map(|record| {
            let value = |name: &str| record.values.get(name).cloned().unwrap_or_default();
            let key = format!("{}/{}", record.key.source, record.key.id);
            (key, (value("phone"), value("amount")))
        })
        .collect();
    check_project_is_clean(&summary);
    (summary, stored)
}

fn check_project_is_clean(summary: &RunSummary) {
    assert!(summary.warnings.is_empty(), "{:?}", summary.warnings);
}

fn counts(pairs: &[(&str, &[(&str, u64)])]) -> BTreeMap<String, BTreeMap<String, u64>> {
    pairs
        .iter()
        .map(|(key, inner)| {
            let inner = inner.iter().map(|(k, v)| (k.to_string(), *v)).collect();
            (key.to_string(), inner)
        })
        .collect()
}

fn values(stored: &BTreeMap<String, (String, String)>, key: &str) -> (String, String) {
    stored[key].clone()
}

#[test]
fn values_that_say_their_country_go_to_its_pack() {
    let (summary, stored) = run(
        "es@0.1, us@0.1",
        &[(
            "erp",
            None,
            "\
1;600 000 001;1.234,56 €
2;+1 (212) 555-0123;$1,234.56
3;001 212 555 0124;USD 10
4;+1 416 555 0123;CHF 5
5;+33 1 00 00 00 01;1.234,56
",
        )],
    );
    // Without a country: the Spain pack, first in the list.
    assert_eq!(
        values(&stored, "erp/1"),
        ("+34600000001".into(), "1234.56 EUR".into())
    );
    assert_eq!(values(&stored, "erp/5").1, "1234.56 EUR");
    // With the US country code or the dollar: the US pack claims them, also
    // after the Spain pack turned `001` into `+1`.
    assert_eq!(
        values(&stored, "erp/2"),
        ("+12125550123".into(), "1234.56 USD".into())
    );
    assert_eq!(
        values(&stored, "erp/3"),
        ("+12125550124".into(), "10.00 USD".into())
    );
    // Canada shares +1 but is not US, and there is no Swiss or French pack.
    assert_eq!(
        values(&stored, "erp/4"),
        ("+14165550123".into(), "5.00 CHF".into())
    );
    assert_eq!(
        summary.values_by_pack,
        counts(&[
            ("es", &[("amount", 3), ("phone", 3)]),
            ("us", &[("amount", 2), ("phone", 2)])
        ])
    );
    // Only what no listed pack takes is foreign: the Canadian and French
    // phones and the francs. The dollars are not.
    assert_eq!(summary.warnings_by_code["W_FOREIGN_COUNTRY"], 2);
    assert_eq!(summary.warnings_by_code["W_FOREIGN_CURRENCY"], 1);
    assert!(!summary.warnings_by_code.contains_key("W_INVALID_LENGTH"));
    assert_eq!(
        summary.foreign_countries,
        counts(&[("CH", &[("amount", 1)])])
    );
}

#[test]
fn the_first_listed_pack_is_the_home_of_values_without_a_country() {
    let csv = "1;(212) 555-0123;1,234.56\n2;+34 600 000 001;1.234,56 €\n";
    let (summary, stored) = run("us@0.1, es@0.1", &[("crm", None, csv)]);
    assert_eq!(
        values(&stored, "crm/1"),
        ("+12125550123".into(), "1234.56 USD".into())
    );
    assert_eq!(
        values(&stored, "crm/2"),
        ("+34600000001".into(), "1234.56 EUR".into())
    );
    assert_eq!(
        summary.values_by_pack,
        counts(&[
            ("es", &[("amount", 1), ("phone", 1)]),
            ("us", &[("amount", 1), ("phone", 1)])
        ])
    );
    assert!(
        summary.warnings_by_code.is_empty(),
        "{:?}",
        summary.warnings_by_code
    );
}

#[test]
fn a_source_can_name_the_pack_of_its_country() {
    // The same values without a country, from a Spanish and a US source.
    let csv = "1;212 555 0123;1,234.56\n2;+34 600 000 001;5 €\n";
    let (summary, stored) = run(
        "es@0.1, us@0.1",
        &[("spain", None, csv), ("usa", Some("us"), csv)],
    );
    // From the Spanish source, 212 555 0123 is read as Spanish, which it is
    // not, and the amount as euros; from the US source, both are American.
    assert_eq!(
        values(&stored, "spain/1"),
        ("+342125550123".into(), "1234.56 EUR".into())
    );
    assert_eq!(
        values(&stored, "usa/1"),
        ("+12125550123".into(), "1234.56 USD".into())
    );
    // Values that say their country still go to its pack in both sources.
    assert_eq!(
        values(&stored, "spain/2"),
        ("+34600000001".into(), "5.00 EUR".into())
    );
    assert_eq!(
        values(&stored, "usa/2"),
        ("+34600000001".into(), "5.00 EUR".into())
    );
    assert_eq!(
        summary.values_by_pack,
        counts(&[
            ("es", &[("amount", 3), ("phone", 3)]),
            ("us", &[("amount", 1), ("phone", 1)])
        ])
    );
}

const DATES: &str = "\
name: contacts
prefix: con
attributes:
  - { name: signed_on, type: date }
";

/// Runs dates from sources `(name, pack, dates)` and returns the summary and
/// the stored date of every record, by `source/id`.
fn run_dates(
    packs: &str,
    sources: &[(&str, Option<&str>, &[&str])],
) -> (RunSummary, BTreeMap<String, String>) {
    let dir = TempDir::new().unwrap();
    let mut files: Vec<(String, String)> = vec![
        (
            "fita.yaml".into(),
            format!("name: dates\npacks: [{packs}]\n"),
        ),
        ("domains/contacts.yaml".into(), DATES.into()),
    ];
    for (name, pack, dates) in sources {
        let pack = pack.map_or(String::new(), |pack| format!("pack: {pack}\n"));
        files.push((
            format!("sources/{name}.yaml"),
            format!("name: {name}\ndomain: contacts\nconnector: {{ type: csv, path: data/{name}.csv, separator: ';' }}\nkey: id\nmapping:\n  signed_on: date\n{pack}"),
        ));
        let rows: String = dates
            .iter()
            .enumerate()
            .map(|(i, d)| format!("{}; {d}\n", i + 1))
            .collect();
        files.push((format!("data/{name}.csv"), format!("id;date\n{rows}")));
    }
    for pack in fita_config::bundled_packs() {
        for (path, content) in &pack.files {
            files.push((path.clone(), content.to_string()));
        }
    }
    for (path, content) in &files {
        let full = dir.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, content).unwrap();
    }
    let summary = fita_engine::run(dir.path(), "contacts").unwrap();
    check_project_is_clean(&summary);
    let stored = FileStore::new(dir.path())
        .normalized_records("contacts")
        .unwrap()
        .into_iter()
        .map(|record| {
            let key = format!("{}/{}", record.key.source, record.key.id);
            (
                key,
                record.values.get("signed_on").cloned().unwrap_or_default(),
            )
        })
        .collect();
    (summary, stored)
}

#[test]
fn dates_are_read_the_way_their_pack_writes_them() {
    let dates: &[&str] = &[
        "12/03/2024",          // both orders read it: the home pack decides
        "25/03/2024",          // only day first reads it
        "03/25/2024",          // only month first reads it
        "12 de marzo de 2024", // Spanish
        "March 12, 2024",      // English
        "2024-03-12",          // every pack
    ];
    let (summary, stored) = run_dates(
        "es@0.1, us@0.1",
        &[("spain", None, dates), ("usa", Some("us"), dates)],
    );
    let expected = [
        ("1", "2024-03-12", "2024-12-03"),
        ("2", "2024-03-25", "2024-03-25"),
        ("3", "2024-03-25", "2024-03-25"),
        ("4", "2024-03-12", "2024-03-12"),
        ("5", "2024-03-12", "2024-03-12"),
        ("6", "2024-03-12", "2024-03-12"),
    ];
    for (id, spain, usa) in expected {
        assert_eq!(stored[&format!("spain/{id}")], spain, "spain/{id}");
        assert_eq!(stored[&format!("usa/{id}")], usa, "usa/{id}");
    }
    // In the Spanish source, only the dates that say they are written the
    // US way go to the US pack, and the other way round.
    assert_eq!(
        summary.values_by_pack,
        counts(&[
            ("es", &[("signed_on", 4 + 2)]),
            ("us", &[("signed_on", 2 + 4)])
        ])
    );
    assert!(
        summary.warnings_by_code.is_empty(),
        "{:?}",
        summary.warnings_by_code
    );
}

#[test]
fn days_that_do_not_exist_are_reported() {
    let (summary, stored) = run_dates(
        "es@0.1, us@0.1",
        &[("spain", None, &["31/02/2024", "soon"])],
    );
    assert_eq!(stored["spain/1"], "31/02/2024");
    assert_eq!(summary.warnings_by_code["W_INVALID_DATE"], 1);
    assert_eq!(summary.warnings_by_code["W_UNKNOWN_FORMAT"], 1);
}
