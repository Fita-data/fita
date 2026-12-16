//! `key: _row` and `concat` in a source (spec 04), through the binary.

mod common;

use std::fs;

use common::*;
use tempfile::TempDir;

#[test]
fn row_numbers_and_joined_columns() {
    let dir = TempDir::new().unwrap();
    ok(&["init", "p", "--pack", "es"], dir.path());
    let root = dir.path().join("p");
    // Its own domain replaces the starter domain and rules of init.
    fs::remove_file(root.join("rules/customers.yaml")).unwrap();
    fs::write(
        root.join("domains/customers.yaml"),
        "name: customers\nprefix: cus\nattributes:\n  - { name: legal_name, type: company_name }\n  - { name: address, type: address }\n",
    )
    .unwrap();
    fs::write(
        root.join("sources/erp.yaml"),
        "\
name: erp
domain: customers
connector: { type: csv, path: data/erp.csv }
key: _row
mapping:
  legal_name: nombre
  address: { concat: [tipo_via, calle, numero, piso], separator: ' ' }
",
    )
    .unwrap();
    fs::create_dir_all(root.join("data")).unwrap();
    fs::write(
        root.join("data/erp.csv"),
        "nombre;tipo_via;calle;numero;piso\nFerretería Lunaverde SL;Calle;Mayor;1;2B\nPanadería Peñalisa SA;Avda.;del Puerto;;\n",
    )
    .unwrap();

    let validate = ok(&["validate", "--project", "p"], dir.path());
    assert!(validate.contains("ids depend on row order"), "{validate}");
    let run = ok(&["run", "customers", "--project", "p"], dir.path());
    assert!(run.contains("ids depend on row order"), "{run}");

    let csv = ok(
        &["export", "customers", "--project", "p", "--format", "csv"],
        dir.path(),
    );
    assert!(csv.contains("erp/1"), "{csv}");
    assert!(csv.contains("erp/2"), "{csv}");
    assert!(csv.contains(",Calle Mayor 1 2B,"), "{csv}");
    assert!(csv.contains(",Avda. del Puerto,"), "{csv}");
    assert!(!csv.contains("  "), "empty columns are skipped: {csv}");
}
