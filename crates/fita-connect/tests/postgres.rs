//! Reading PostgreSQL (spec 05 §3). These need a server with
//! `tests/fixtures/pg/seed.sql` loaded and its reader in `FITA_TEST_PG_URL`
//! (the CI job `postgres` does that), so they are ignored by default:
//!
//! ```sh
//! FITA_TEST_PG_URL=postgres://fita_reader:lector-de-prueba@127.0.0.1:5432/fita_test \
//!   cargo test -p fita-connect --test postgres -- --ignored
//! ```

use std::time::Instant;

use fita_connect::{open_postgres, ConnectError, PostgresOptions, RowReader, Select};

fn url() -> String {
    std::env::var("FITA_TEST_PG_URL").expect("FITA_TEST_PG_URL is not set")
}

/// `url()` with `sslmode` set to `mode`.
fn url_with(mode: &str) -> String {
    let url = url();
    let base = url.split('?').next().unwrap_or_default();
    format!("{base}?sslmode={mode}")
}

fn read_all(options: &PostgresOptions) -> (Vec<String>, Vec<Vec<Option<String>>>) {
    let mut reader = open_postgres(options).unwrap_or_else(|error| panic!("{error}"));
    let columns = reader.columns().to_vec();
    let mut rows = Vec::new();
    while let Some(row) = reader.next_row().unwrap_or_else(|error| panic!("{error}")) {
        rows.push(row.values);
    }
    (columns, rows)
}

fn some(values: &[&str]) -> Vec<Option<String>> {
    values
        .iter()
        .map(|value| (!value.is_empty()).then(|| value.to_string()))
        .collect()
}

#[test]
#[ignore]
fn a_table_and_every_type() {
    let (columns, rows) = read_all(&PostgresOptions::new(
        url(),
        Select::Table("ventas.clientes".into()),
    ));
    assert_eq!(
        columns,
        [
            "id",
            "nif",
            "razon_social",
            "cp",
            "alta",
            "creado",
            "actualizado",
            "importe",
            "ratio",
            "puntos",
            "visitas",
            "peso",
            "activo",
            "ref",
            "extra",
            "notas"
        ]
    );
    assert_eq!(
        rows[0],
        some(&[
            "1",
            "B00001008",
            "Ferretería Lunaverde SL",
            "08001",
            "2024-03-12",
            "2024-03-12T10:30:00",
            "2024-03-12T09:30:00Z",
            "1234.50",
            "0.1",
            "7",
            "9000000000",
            "0.1",
            "true",
            "00010203-0405-0607-0809-0a0b0c0d0e0f",
            "{\"n\":2,\"canal\":\"web\"}",
            "{\"a\":1}",
        ])
    );
    assert_eq!(rows[1][7].as_deref(), Some("-0.05"));
    assert_eq!(rows[1][8].as_deref(), Some("0.0000001"));
    assert_eq!(rows[1][12].as_deref(), Some("false"));
    // NULL, and the text NULL, are no value.
    assert_eq!(rows[2][1], None);
    assert_eq!(rows[2][2], None);
}

#[test]
#[ignore]
fn a_table_without_schema_is_in_public() {
    let (_, rows) = read_all(&PostgresOptions::new(
        url(),
        Select::Table("clientes_simples".into()),
    ));
    assert_eq!(rows.len(), 2);
}

#[test]
#[ignore]
fn a_query_and_a_limit() {
    let mut options = PostgresOptions::new(
        url(),
        Select::Query(
            "with c as (select id, razon_social from ventas.clientes)\nselect * from c where id < 3 order by id -- the first two\n;".into(),
        ),
    );
    let (columns, rows) = read_all(&options);
    assert_eq!(columns, ["id", "razon_social"]);
    assert_eq!(rows.len(), 2);
    options.limit = Some(1);
    options.fetch_size = 1;
    assert_eq!(
        read_all(&options).1,
        [some(&["1", "Ferretería Lunaverde SL"])]
    );
}

#[test]
#[ignore]
fn other_types_ask_for_a_cast() {
    let error = open_postgres(&PostgresOptions::new(
        url(),
        Select::Table("ventas.raros".into()),
    ))
    .err()
    .unwrap();
    assert!(
        error
            .to_string()
            .ends_with("column \"datos\" has type bytea; cast it in a query: select datos::text"),
        "{error}"
    );
    assert!(!error.to_string().contains("lector-de-prueba"), "{error}");
}

#[test]
#[ignore]
fn nothing_can_be_written() {
    // A second statement is refused by the extended protocol, and a write
    // inside the query by the read-only transaction.
    for query in [
        "select 1; delete from ventas.clientes",
        "with gone as (delete from ventas.clientes returning id) select * from gone",
    ] {
        let error = open_postgres(&PostgresOptions::new(url(), Select::Query(query.into())))
            .err()
            .unwrap_or_else(|| panic!("{query} must fail"));
        assert!(matches!(error, ConnectError::Database { .. }), "{error}");
    }
    let (_, rows) = read_all(&PostgresOptions::new(
        url(),
        Select::Table("ventas.clientes".into()),
    ));
    assert_eq!(rows.len(), 3);
}

#[test]
#[ignore]
fn tls_modes() {
    for (mode, encrypted) in [
        ("disable", "false"),
        ("prefer", "true"),
        ("require", "true"),
    ] {
        let (_, rows) = read_all(&PostgresOptions::new(
            url_with(mode),
            Select::Query("select ssl from pg_stat_ssl where pid = pg_backend_pid()".into()),
        ));
        assert_eq!(rows, [some(&[encrypted])], "{mode}");
    }
    // The test server's certificate is self-signed, so checking who signed
    // it fails.
    let error = open_postgres(&PostgresOptions::new(
        url_with("verify-full"),
        Select::Table("clientes_simples".into()),
    ))
    .err()
    .unwrap();
    assert!(error.to_string().contains("certificate"), "{error}");
}

#[test]
#[ignore]
fn connection_errors_never_show_the_password() {
    let url = url();
    let wrong = url.replacen("lector-de-prueba", "otra-clave-inventada", 1);
    let error = open_postgres(&PostgresOptions::new(
        wrong,
        Select::Table("clientes_simples".into()),
    ))
    .err()
    .unwrap();
    let text = error.to_string();
    assert!(text.contains("password authentication failed"), "{text}");
    assert!(!text.contains("otra-clave-inventada"), "{text}");
    assert!(!text.contains("fita_reader:"), "{text}");
}

#[test]
#[ignore]
fn a_million_rows_in_under_twenty_seconds() {
    let started = Instant::now();
    let mut reader = open_postgres(&PostgresOptions::new(
        url(),
        Select::Table("ventas.muchos".into()),
    ))
    .unwrap();
    let mut count = 0;
    while reader.next_row().unwrap().is_some() {
        count += 1;
    }
    let elapsed = started.elapsed();
    assert_eq!(count, 1_000_000);
    println!("read 1,000,000 PostgreSQL rows in {elapsed:?}");
    assert!(elapsed.as_secs_f64() < 20.0, "{elapsed:?}");
}
