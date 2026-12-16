//! `fita export`: one CSV row per golden record with its members and the
//! rule that joined them, or every golden record in JSON with where each
//! value comes from.

mod common;

use std::fs;

use common::*;
use serde_json::Value;
use tempfile::TempDir;

const DOMAIN: &str = "\
name: suppliers
prefix: sup
attributes:
  - { name: code, type: code }
  - { name: name, type: text }
";
const SOURCE: &str = "\
name: erp
domain: suppliers
connector: { type: csv, path: erp.csv }
key: id
mapping: { code: codigo, name: nombre }
";
const CSV: &str = "id,codigo,nombre\n1,X1,\"Uno, Dos\"\n2,X1,\n";
const RULES: &str = "domain: suppliers\nrules:\n  - name: same_code\n    when: [equal(code)]\n";

/// A project whose two records are one golden record, with a name that has
/// a comma, already run.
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
        ("rules/suppliers.yaml", RULES),
        ("erp.csv", CSV),
    ] {
        fs::write(root.join(path), content).unwrap();
    }
    ok(&["run", "suppliers", "--project", "p"], dir.path());
    dir
}

#[test]
fn csv_has_one_column_per_attribute_and_quotes_commas() {
    let dir = project();
    let csv = ok(
        &["export", "suppliers", "--project", "p", "--format", "csv"],
        dir.path(),
    );
    assert_eq!(
        csv,
        "master_id,code,name,members,links\n\
         sup_00001,X1,\"Uno, Dos\",erp/1 | erp/2,erp/1 + erp/2 by same_code\n"
    );
}

#[test]
fn json_keeps_where_each_value_comes_from() {
    let dir = project();
    let json: Value = serde_json::from_str(&ok(
        &["export", "suppliers", "--project", "p", "--format", "json"],
        dir.path(),
    ))
    .unwrap();
    assert_eq!(json[0]["id"], "sup_00001");
    assert_eq!(json[0]["values"]["name"]["value"], "Uno, Dos");
    assert_eq!(json[0]["values"]["name"]["record"]["source"], "erp");
    assert_eq!(json[0]["values"]["name"]["strategy"], "first_non_empty");
}

#[test]
fn export_to_a_file_reports_what_it_wrote() {
    let dir = project();
    let message = ok(
        &[
            "export",
            "suppliers",
            "--project",
            "p",
            "--format",
            "csv",
            "--out",
            "out.csv",
        ],
        dir.path(),
    );
    assert!(
        message.contains("Wrote 1 golden record(s) of suppliers to out.csv"),
        "{message}"
    );
    assert!(fs::read_to_string(dir.path().join("out.csv"))
        .unwrap()
        .starts_with("master_id,"));
}
