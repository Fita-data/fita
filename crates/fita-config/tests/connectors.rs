//! The `xlsx` and `postgres` connectors and `pad` on `code` attributes
//! (spec 04 and 05 §2–3).

mod common;

use std::time::Duration;

use fita_config::{
    has_literal_password, is_select, Connector, DbSelect, Sheet, DEFAULT_FETCH_SIZE,
    DEFAULT_STATEMENT_TIMEOUT,
};

use common::*;

fn source(connector: &str) -> Vec<(&'static str, &str)> {
    let mut files = valid_files();
    files.push(("sources/erp.yaml", connector));
    files
}

fn domain(attribute: &str) -> String {
    format!(
        "name: customers\nprefix: cus\nattributes:\n  - {{ name: tax_id, type: tax_id }}\n  - {{ name: legal_name, type: company_name }}\n  - {{ name: email, type: email, personal: true }}\n  - {attribute}\n"
    )
}

fn with_domain(domain: &str) -> Vec<(&'static str, &str)> {
    let mut files = valid_files();
    files.retain(|(path, _)| *path != "domains/customers.yaml");
    files.push(("domains/customers.yaml", domain));
    files
}

#[test]
fn xlsx_connectors_load() {
    let project = load_ok(&source(
        "\
name: erp
domain: customers
connector:
  type: xlsx
  path: data/clientes.xlsx
  sheet: Clientes
  header_row: 3
  range: A3:K2000
key: _row
mapping: { tax_id: cif }
",
    ));
    let erp = project.sources_of("customers")[2];
    assert_eq!(erp.name, "erp");
    assert_eq!(
        erp.connector,
        Connector::Xlsx {
            path: project.root.join("data/clientes.xlsx"),
            sheet: Some(Sheet::Name("Clientes".into())),
            header_row: Some(3),
            range: Some("A3:K2000".into()),
        }
    );

    let project = load_ok(&source(
        "\
name: erp
domain: customers
connector: { type: xlsx, path: data/clientes.ods, sheet: 2 }
key: id
mapping: { tax_id: cif }
",
    ));
    assert_eq!(
        project.sources_of("customers")[2].connector,
        Connector::Xlsx {
            path: project.root.join("data/clientes.ods"),
            sheet: Some(Sheet::Index(2)),
            header_row: None,
            range: None,
        }
    );
}

#[test]
fn xlsx_connector_mistakes() {
    for (connector, message) in [
        (
            "{ type: xlsx, path: data/clientes.csv }",
            "an xlsx connector reads .xlsx, .xlsm, .xls and .ods files",
        ),
        ("{ type: xlsx }", "an xlsx connector needs a path"),
        (
            "{ type: xlsx, path: a.xlsx, sheet: 0 }",
            "sheet counts from 1",
        ),
        (
            "{ type: xlsx, path: a.xlsx, range: K3:A1 }",
            "range \"K3:A1\" must be written like A3:K2000",
        ),
        (
            "{ type: xlsx, path: a.xlsx, separator: ';' }",
            "separator is not a setting of an xlsx connector",
        ),
        (
            "{ type: csv, path: a.csv, sheet: Clientes }",
            "sheet is not a setting of a csv connector",
        ),
    ] {
        let yaml = format!("name: erp\ndomain: customers\nconnector: {connector}\nkey: id\nmapping: {{ tax_id: cif }}\n");
        let errors = load_errors(&source(&yaml));
        assert_has(&errors, message);
    }
}

#[test]
fn pad_restores_the_zeros_of_codes() {
    let yaml = domain("{ name: postcode, type: code, pad: 5 }");
    let project = load_ok(&with_domain(&yaml));
    let postcode = project
        .domain("customers")
        .unwrap()
        .attribute("postcode")
        .unwrap();
    assert_eq!(postcode.pad, Some(5));
    assert_eq!(postcode.padded("8001").as_deref(), Some("08001"));
    assert_eq!(postcode.padded(" 801 ").as_deref(), Some("00801"));
    // Only values of only digits that are shorter.
    assert_eq!(postcode.padded("28001"), None);
    assert_eq!(postcode.padded("123456"), None);
    assert_eq!(postcode.padded("AD500"), None);
    assert_eq!(postcode.padded(""), None);
}

#[test]
fn pad_is_only_for_codes() {
    for (attribute, message) in [
        (
            "{ name: postcode, type: text, pad: 5 }",
            "attribute \"postcode\": pad is only for code attributes, not text",
        ),
        (
            "{ name: postcode, type: code, pad: 0 }",
            "attribute \"postcode\": pad must be 1 or more",
        ),
    ] {
        let yaml = domain(attribute);
        assert_has(&load_errors(&with_domain(&yaml)), message);
    }
}

#[test]
fn postgres_connectors_load() {
    let project = load_ok(&source(
        "\
name: erp
domain: customers
connector:
  type: postgres
  url: postgres://fita_reader:${FITA_ERP_PASSWORD}@db.example:5432/erp?sslmode=require
  query: |
    -- the active ones
    select id, nif from clientes where activo
  fetch_size: 1000
  statement_timeout: 10m
key: id
mapping: { tax_id: nif }
",
    ));
    assert_eq!(
        project.sources_of("customers")[2].connector,
        Connector::Postgres {
            url: "postgres://fita_reader:${FITA_ERP_PASSWORD}@db.example:5432/erp?sslmode=require"
                .into(),
            select: DbSelect::Query(
                "-- the active ones\nselect id, nif from clientes where activo\n".into()
            ),
            fetch_size: 1000,
            statement_timeout: Duration::from_secs(600),
        }
    );

    let project = load_ok(&source(
        "name: erp\ndomain: customers\nconnector: { type: postgres, url: '${FITA_ERP_URL}', table: ventas.clientes }\nkey: id\nmapping: { tax_id: nif }\n",
    ));
    assert_eq!(
        project.sources_of("customers")[2].connector,
        Connector::Postgres {
            url: "${FITA_ERP_URL}".into(),
            select: DbSelect::Table("ventas.clientes".into()),
            fetch_size: DEFAULT_FETCH_SIZE,
            statement_timeout: DEFAULT_STATEMENT_TIMEOUT,
        }
    );
}

#[test]
fn postgres_connector_mistakes() {
    let never = "never write passwords in project files; use ${VAR}";
    for (connector, message) in [
        (
            "{ type: postgres, url: 'postgres://reader:s3cret@db/erp', table: t }",
            never,
        ),
        (
            "{ type: postgres, url: 'postgres://reader@db/erp?password=s3cret', table: t }",
            never,
        ),
        (
            "{ type: postgres, table: t }",
            "a postgres connector needs a url",
        ),
        (
            "{ type: postgres, url: 'mysql://db/erp', table: t }",
            "url must start with postgres:// or postgresql://",
        ),
        (
            "{ type: postgres, url: 'postgres://db/erp' }",
            "a postgres connector needs a table or a query",
        ),
        (
            "{ type: postgres, url: 'postgres://db/erp', table: t, query: 'select 1' }",
            "give a table or a query, not both",
        ),
        (
            "{ type: postgres, url: 'postgres://db/erp', query: 'delete from clientes' }",
            "a query must start with select or with",
        ),
        (
            "{ type: postgres, url: 'postgres://db/erp', query: '/* select */ update t set a = 1' }",
            "a query must start with select or with",
        ),
        (
            "{ type: postgres, url: 'postgres://db/erp', table: a.b.c }",
            "table \"a.b.c\" must be written as schema.table or table",
        ),
        (
            "{ type: postgres, url: 'postgres://db/erp', table: t, statement_timeout: soon }",
            "statement_timeout \"soon\" must be a duration",
        ),
        (
            "{ type: postgres, url: 'postgres://db/erp', table: t, fetch_size: 0 }",
            "fetch_size must be 1 or more",
        ),
        (
            "{ type: postgres, url: 'postgres://db/erp', table: t, path: a.csv }",
            "path is not a setting of a postgres connector",
        ),
        (
            "{ type: csv, path: a.csv, table: t }",
            "table is not a setting of a csv connector",
        ),
    ] {
        let yaml = format!(
            "name: erp\ndomain: customers\nconnector: {connector}\nkey: id\nmapping: {{ tax_id: cif }}\n"
        );
        assert_has(&load_errors(&source(&yaml)), message);
    }
}

#[test]
fn literal_passwords_and_queries() {
    for url in [
        "postgres://reader@db/erp",
        "postgres://reader:${FITA_PW}@db/erp",
        "postgres://reader:@db/erp",
        "${FITA_ERP_URL}",
        "postgres://db/erp?password=${FITA_PW}&sslmode=require",
    ] {
        assert!(!has_literal_password(url), "{url}");
    }
    for url in [
        "postgres://reader:s3cret@db/erp",
        "postgresql://reader:s3cret${X}@db/erp",
        "postgres://db/erp?sslmode=require&PASSWORD=s3cret",
    ] {
        assert!(has_literal_password(url), "{url}");
    }
    for query in [
        "select 1",
        "  WITH a as (select 1) select * from a",
        "-- note\n/* more */ select 1",
        "Select\n1",
    ] {
        assert!(is_select(query), "{query}");
    }
    for query in [
        "delete from t",
        "selected",
        "/* select",
        "-- select 1",
        "(select 1)",
    ] {
        assert!(!is_select(query), "{query}");
    }
}
