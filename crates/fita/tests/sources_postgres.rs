//! A PostgreSQL source in a project (spec 05 §3). Needs the server of
//! `crates/fita-connect/tests/fixtures/pg/seed.sql` and its reader in
//! `FITA_TEST_PG_URL`, so it is ignored by default:
//!
//! ```sh
//! FITA_TEST_PG_URL=postgres://fita_reader:lector-de-prueba@127.0.0.1:5432/fita_test \
//!   cargo test -p fita --test sources_postgres -- --ignored
//! ```

mod common;

use common::*;
use tempfile::TempDir;

#[test]
#[ignore]
fn a_postgres_source_runs_with_the_url_from_the_environment() {
    assert!(
        std::env::var("FITA_TEST_PG_URL").is_ok(),
        "set FITA_TEST_PG_URL"
    );
    let dir = TempDir::new().unwrap();
    ok(&["init", "p", "--demo"], dir.path());
    let before = json(&["run", "customers", "--project", "p"], dir.path());
    std::fs::write(
        dir.path().join("p/sources/erp.yaml"),
        "\
name: erp
domain: customers
connector:
  type: postgres
  url: ${FITA_TEST_PG_URL}
  table: ventas.clientes
key: id
mapping:
  tax_id: nif
  legal_name: razon_social
  postcode: cp
",
    )
    .unwrap();
    let after = json(&["run", "customers", "--project", "p"], dir.path());
    assert_eq!(
        after["source_records"].as_u64().unwrap(),
        before["source_records"].as_u64().unwrap() + 3
    );
    let csv = ok(
        &["export", "customers", "--project", "p", "--format", "csv"],
        dir.path(),
    );
    assert!(csv.contains("erp/1"), "{csv}");
}

#[test]
fn a_missing_variable_is_named_without_the_url() {
    let dir = TempDir::new().unwrap();
    ok(&["init", "p", "--demo"], dir.path());
    std::fs::write(
        dir.path().join("p/sources/erp.yaml"),
        "\
name: erp
domain: customers
connector:
  type: postgres
  url: postgres://reader:${FITA_TEST_NOT_SET_PASSWORD}@db.example/erp
  table: clientes
key: id
mapping:
  tax_id: nif
",
    )
    .unwrap();
    let error = fails(&["run", "customers", "--project", "p"], dir.path());
    assert!(
        error.contains("postgres://db.example/erp: the environment variable FITA_TEST_NOT_SET_PASSWORD is not set"),
        "{error}"
    );
}

#[test]
#[ignore]
fn validate_connects_and_checks_the_columns() {
    assert!(
        std::env::var("FITA_TEST_PG_URL").is_ok(),
        "set FITA_TEST_PG_URL"
    );
    let dir = TempDir::new().unwrap();
    ok(&["init", "p", "--demo"], dir.path());
    let source = |column: &str| {
        format!(
            "\
name: erp
domain: customers
connector:
  type: postgres
  url: ${{FITA_TEST_PG_URL}}
  table: ventas.clientes
key: id
mapping:
  tax_id: {column}
"
        )
    };
    let file = dir.path().join("p/sources/erp.yaml");
    std::fs::write(&file, source("nif")).unwrap();
    let text = ok(&["validate", "--project", "p"], dir.path());
    assert!(text.contains("every source opens"), "{text}");
    std::fs::write(&file, source("columna_inventada")).unwrap();
    let error = fails(&["validate", "--project", "p"], dir.path());
    assert!(error.contains("columna_inventada"), "{error}");
}

#[test]
#[ignore]
fn the_variable_to_export_shows_where_the_user_and_password_go() {
    let url = std::env::var("FITA_TEST_PG_URL").expect("set FITA_TEST_PG_URL");
    let dir = TempDir::new().unwrap();
    ok(&["init", "p", "--demo"], dir.path());
    let with_table = format!("{url}?table=ventas.clientes&sslmode=disable");
    let out = ok(
        &["sources", "add", &with_table, "--yes", "--project", "p"],
        dir.path(),
    );
    let line = out
        .lines()
        .find(|line| line.contains("export FITA_CLIENTES_URL="))
        .unwrap_or_else(|| panic!("{out}"));
    // A URL that connects once the placeholders are filled in, with the
    // parameters that are not the table, and nothing secret.
    assert!(line.contains("'postgres://<user>:<password>@"), "{line}");
    assert!(line.contains("?sslmode=disable'"), "{line}");
    assert!(!line.contains("table="), "{line}");
    assert!(!line.contains("lector-de-prueba"), "{line}");
}
