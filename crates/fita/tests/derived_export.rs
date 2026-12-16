//! `fita export` leaves derived attributes such as `tax_id.kind` out of
//! CSV and JSON unless `--include derived` asks for them (spec 04). Every
//! tax id here is made up.

mod common;

use std::fs;

use common::*;
use serde_json::Value;
use tempfile::TempDir;

const DOMAIN: &str = "\
name: suppliers
prefix: sup
attributes:
  - { name: tax_id, type: tax_id }
  - { name: name, type: text }
";
const SOURCE: &str = "\
name: erp
domain: suppliers
connector: { type: csv, path: erp.csv }
key: id
mapping: { tax_id: nif, name: nombre }
";
const CSV: &str = "id,nif,nombre\n1,B00000001,Uno\n";

fn project() -> TempDir {
    let dir = TempDir::new().unwrap();
    ok(&["init", "p", "--pack", "es"], dir.path());
    let root = dir.path().join("p");
    fs::remove_file(root.join("domains/customers.yaml")).unwrap();
    // Its own rules replace the starter rules of init.
    fs::remove_file(root.join("rules/customers.yaml")).unwrap();
    for (path, content) in [
        ("domains/suppliers.yaml", DOMAIN),
        ("sources/erp.yaml", SOURCE),
        ("erp.csv", CSV),
    ] {
        fs::write(root.join(path), content).unwrap();
    }
    ok(&["run", "suppliers", "--project", "p"], dir.path());
    dir
}

#[test]
fn csv_and_json_leave_derived_attributes_out_by_default() {
    let dir = project();
    let csv = ok(
        &["export", "suppliers", "--project", "p", "--format", "csv"],
        dir.path(),
    );
    assert_eq!(
        csv,
        "master_id,tax_id,name,members,links\nsup_00001,B00000001,Uno,erp/1,\n"
    );
    let json: Value = serde_json::from_str(&ok(
        &["export", "suppliers", "--project", "p", "--format", "json"],
        dir.path(),
    ))
    .unwrap();
    assert!(json[0]["values"].get("tax_id.kind").is_none());
}

#[test]
fn include_derived_adds_them_after_the_declared_ones() {
    let dir = project();
    let args = [
        "export",
        "suppliers",
        "--project",
        "p",
        "--include",
        "derived",
        "--format",
    ];
    let csv = ok(&[&args[..], &["csv"]].concat(), dir.path());
    assert_eq!(
        csv,
        "master_id,tax_id,name,tax_id.kind,members,links\nsup_00001,B00000001,Uno,cif,erp/1,\n"
    );
    let json: Value =
        serde_json::from_str(&ok(&[&args[..], &["json"]].concat(), dir.path())).unwrap();
    assert_eq!(json[0]["values"]["tax_id.kind"]["value"], "cif");
}
