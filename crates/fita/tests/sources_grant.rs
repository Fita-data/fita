//! `fita sources grant` prints the SQL of a read-only PostgreSQL role
//! (spec 05 §3), and runs nothing.

mod common;

use common::*;
use tempfile::TempDir;

#[test]
fn the_sql_for_some_tables() {
    let dir = TempDir::new().unwrap();
    let sql = ok(
        &[
            "sources",
            "grant",
            "--engine",
            "postgres",
            "--role",
            "fita_reader",
            "--database",
            "erp",
            "--table",
            "ventas.clientes",
            "--table",
            "proveedores",
        ],
        dir.path(),
    );
    assert_eq!(
        sql,
        "\
-- A read-only role for fita. Change the password, then run this as a
-- superuser or as the owner of the tables. fita never runs it.
create role fita_reader login password '<set-a-password>';
grant connect on database erp to fita_reader;
grant usage on schema ventas to fita_reader;
grant usage on schema public to fita_reader;
grant select on ventas.clientes to fita_reader;
grant select on public.proveedores to fita_reader;
alter role fita_reader set default_transaction_read_only = on;
"
    );
}

#[test]
fn the_sql_for_whole_schemas_and_names_that_need_quotes() {
    let dir = TempDir::new().unwrap();
    let sql = ok(
        &[
            "sources",
            "grant",
            "--engine",
            "postgres",
            "--role",
            "Lector O'Hara",
            "--schema",
            "Ventas",
            "--schema",
            "user",
        ],
        dir.path(),
    );
    assert_eq!(
        sql,
        "\
-- A read-only role for fita. Change the password, then run this as a
-- superuser or as the owner of the tables. fita never runs it.
create role \"Lector O'Hara\" login password '<set-a-password>';
do $$ begin execute format('grant connect on database %I to %I', current_database(), 'Lector O''Hara'); end $$;
grant usage on schema \"Ventas\" to \"Lector O'Hara\";
grant usage on schema \"user\" to \"Lector O'Hara\";
grant select on all tables in schema \"Ventas\" to \"Lector O'Hara\";
grant select on all tables in schema \"user\" to \"Lector O'Hara\";
alter role \"Lector O'Hara\" set default_transaction_read_only = on;
"
    );
}

#[test]
fn the_sql_as_json() {
    let dir = TempDir::new().unwrap();
    let value = json(
        &[
            "sources",
            "grant",
            "--engine",
            "postgres",
            "--role",
            "fita_reader",
        ],
        dir.path(),
    );
    assert_eq!(value["schema_version"], 1);
    assert_eq!(value["engine"], "postgres");
    assert_eq!(
        value["statements"],
        serde_json::json!([
            "create role fita_reader login password '<set-a-password>';",
            "do $$ begin execute format('grant connect on database %I to %I', current_database(), 'fita_reader'); end $$;",
            "grant usage on schema public to fita_reader;",
            "grant select on all tables in schema public to fita_reader;",
            "alter role fita_reader set default_transaction_read_only = on;",
        ])
    );
}

#[test]
fn bad_names_and_engines_are_usage_errors() {
    let dir = TempDir::new().unwrap();
    let output = fita(
        &[
            "sources", "grant", "--engine", "postgres", "--role", "r", "--table", "a..b",
        ],
        dir.path(),
    );
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("\"a..b\" is not a name"));
    let output = fita(
        &["sources", "grant", "--engine", "mysql", "--role", "r"],
        dir.path(),
    );
    assert_eq!(output.status.code(), Some(2));
}
