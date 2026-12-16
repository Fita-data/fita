//! Tables written as Parquet, Excel and CSV come back with the same
//! columns, types and values. Every value is made up.

mod common;

use std::fs;

use common::*;
use fita_export::{tables, Column, Table, Value};
use tempfile::TempDir;

const ATTRIBUTES: [&str; 3] = ["tax_id", "email", "email.domain"];

#[test]
fn golden_records_go_to_parquet_and_back() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("golden.parquet");
    fita_export::parquet::write(&path, &tables::golden("golden", &ATTRIBUTES, &masters())).unwrap();
    let (columns, rows) = read_parquet(&path);
    assert_eq!(
        columns,
        [
            "master_id",
            "tax_id",
            "email",
            "email.domain",
            "member_count"
        ]
    );
    assert_eq!(
        rows,
        [
            vec![
                "cus_00001",
                "B00000017",
                "ventas@nubarron.example",
                "nubarron.example",
                "2"
            ],
            vec!["cus_00002", "A00000024", "", "", "1"],
        ]
    );
}

#[test]
fn members_links_and_provenance_tables() {
    let masters = masters();
    let members = tables::members(&masters);
    assert_eq!(members.rows.len(), 3);
    assert_eq!(members.rows[1][1], Value::from("crm"));
    let links = tables::links(&masters);
    assert_eq!(links.rows.len(), 1);
    assert_eq!(links.rows[0][5], Value::from("same_tax_id"));
    let provenance = tables::provenance(&ATTRIBUTES, &masters);
    assert_eq!(provenance.rows.len(), 4);
    assert_eq!(provenance.rows[0][5], Value::from("source(billing)"));
    let with_rule = tables::members_with_rule(&masters);
    // The first member is on the left of the link, the second on its right.
    assert_eq!(with_rule.rows[0][3], Value::from("same_tax_id"));
    assert_eq!(with_rule.rows[1][4], Value::Float(1.0));
    assert_eq!(with_rule.rows[2][3], Value::Null);
}

#[test]
fn sheets_have_their_names_headers_and_values() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("customers.xlsx");
    let masters = masters();
    let golden = tables::golden("golden", &ATTRIBUTES, &masters);
    let members = tables::members_with_rule(&masters);
    let about = tables::about(&[("domain", "customers".to_string())]);
    fita_export::xlsx::write(&path, &[&golden, &members, &about]).unwrap();
    let sheets = read_xlsx(&path);
    assert_eq!(
        sheets.keys().collect::<Vec<_>>(),
        ["about", "golden", "members"]
    );
    assert_eq!(sheets["golden"][0][0], "master_id");
    assert_eq!(sheets["golden"][1][1], "B00000017");
    assert_eq!(sheets["golden"][2][4], "1");
    assert_eq!(sheets["members"][2][4], "1");
    assert_eq!(sheets["about"][1], ["domain", "customers"]);
}

#[test]
fn csv_writes_times_in_rfc_3339_and_no_value_as_empty() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("t.csv");
    let mut table = Table::new("t", vec![Column::text("a"), Column::time("at")]);
    table.rows.push(vec![
        Value::Null,
        Value::Time("2026-12-15T09:30:00Z".parse().unwrap()),
    ]);
    fita_export::csv::write(&path, &table).unwrap();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "a,at\n,2026-12-15T09:30:00Z\n"
    );
}
