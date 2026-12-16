//! The tables of `fita export --format dbt`: names and columns as the
//! fita-dbt package reads them, when each record joined, and redirects
//! flattened to the id in use. Every value is made up.

mod common;

use std::collections::BTreeMap;

use common::*;
use fita_core::{IdEntry, IdHistory, IdStatus, MasterId, RecordKey, RunMark};
use fita_export::{tables, Value};
use jiff::Timestamp;
use tempfile::TempDir;

fn at(run: u64) -> Timestamp {
    format!("2026-12-{:02}T08:00:00Z", 10 + run)
        .parse()
        .unwrap()
}

fn id(number: u64) -> MasterId {
    MasterId::new("cus", number).unwrap()
}

fn entry(members: &[RecordKey], created_run: u64) -> IdEntry {
    IdEntry {
        members: members.to_vec(),
        created_run,
        joined: BTreeMap::new(),
        status: IdStatus::Active,
        redirect_to: None,
        retired_run: None,
    }
}

fn retired(to: u64, run: u64) -> IdEntry {
    IdEntry {
        members: Vec::new(),
        created_run: 1,
        joined: BTreeMap::new(),
        status: IdStatus::Retired,
        redirect_to: Some(id(to)),
        retired_run: Some(run),
    }
}

/// cus_00001 since run 1, crm/C-7 joined it in run 2; cus_00002 from run 1;
/// cus_00003 retired into cus_00004 in run 2, and cus_00004 into
/// cus_00001 in run 3.
fn history() -> IdHistory {
    let mut first = entry(
        &[RecordKey::new("billing", "1"), RecordKey::new("crm", "C-7")],
        1,
    );
    first.joined.insert(RecordKey::new("crm", "C-7"), 2);
    IdHistory {
        next_sequence: 5,
        masters: BTreeMap::from([
            (id(1), first),
            (id(2), entry(&[RecordKey::new("crm", "C-9")], 1)),
            (id(3), retired(4, 2)),
            (id(4), retired(1, 3)),
        ]),
        runs: (1..=3)
            .map(|run| RunMark {
                run,
                at: at(run),
                config_hash: "sha256:prueba".into(),
            })
            .collect(),
    }
}

#[test]
fn crossref_says_when_each_record_joined() {
    let table = tables::crossref("customers", &masters(), Some(&history()));
    assert_eq!(table.name, "customers_crossref");
    let names: Vec<&str> = table.columns.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(
        names,
        ["source", "source_id", "master_id", "valid_from", "valid_to"]
    );
    assert_eq!(table.rows[0][3], Value::Time(at(1)));
    assert_eq!(table.rows[1][3], Value::Time(at(2)));
    assert!(table.rows.iter().all(|row| row[4] == Value::Null));
}

#[test]
fn redirects_end_at_an_id_in_use() {
    let table = tables::redirects(Some(&history()));
    assert_eq!(
        table.rows,
        [
            vec![
                Value::from("cus_00003"),
                Value::from("cus_00001"),
                Value::Time(at(2))
            ],
            vec![
                Value::from("cus_00004"),
                Value::from("cus_00001"),
                Value::Time(at(3))
            ],
        ]
    );
    assert!(tables::redirects(None).rows.is_empty());
}

#[test]
fn master_has_plain_column_names_and_the_time_of_the_run() {
    let table = tables::dbt_master(
        "customers",
        &["tax_id", "email", "email.domain"],
        &masters(),
        Some(at(3)),
    );
    let names: Vec<&str> = table.columns.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "master_id",
            "tax_id",
            "email",
            "email_domain",
            "member_count",
            "updated_at"
        ]
    );
    assert_eq!(table.rows[1][5], Value::Time(at(3)));
}

#[test]
fn the_folder_has_parquet_csv_and_a_readme() {
    let dir = TempDir::new().unwrap();
    let folder = dir.path().join("fita-tables");
    let history = history();
    let master = tables::dbt_master("customers", &["tax_id"], &masters(), Some(at(3)));
    let crossref = tables::crossref("customers", &masters(), Some(&history));
    let redirects = tables::redirects(Some(&history));
    let written = fita_export::dbt::write(
        &folder,
        "customers",
        &[&master, &crossref, &redirects],
        true,
    )
    .unwrap();
    let names: Vec<String> = written
        .iter()
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        [
            "customers_master.parquet",
            "customers_master.csv",
            "customers_crossref.parquet",
            "customers_crossref.csv",
            "master_redirect.parquet",
            "master_redirect.csv",
            "README.txt"
        ]
    );
    let (columns, rows) = read_parquet(&folder.join("master_redirect.parquet"));
    assert_eq!(columns, ["old_master_id", "new_master_id", "redirected_at"]);
    assert_eq!(rows[0][2], at(2).as_microsecond().to_string());
    let csv = std::fs::read_to_string(folder.join("customers_crossref.csv")).unwrap();
    assert!(
        csv.contains("crm,C-7,cus_00001,2026-12-12T08:00:00Z,\n"),
        "{csv}"
    );
}
