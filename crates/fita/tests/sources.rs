//! `fita sources add`, `list` and `test` (spec 03 §3), on the demo. Every
//! value is made up. The text output is compared with the snapshots in
//! `tests/snapshots/`.

mod common;

use std::fs;
use std::path::Path;

use common::*;
use tempfile::TempDir;

const SUPPLIERS: &str = "\
codigo;razon_social;nif;iban
P-1;Suministros Inventados SL;B82135765;ES2121000001050000000001
P-2;Ferretería Lunaverde SA;A58818501;ES4821000001010000000002
";

fn demo() -> (TempDir, std::path::PathBuf) {
    let dir = TempDir::new().unwrap();
    ok(&["init", "p", "--demo"], dir.path());
    let project = dir.path().join("p");
    (dir, project)
}

fn write(dir: &Path, name: &str, content: &str) -> String {
    let path = dir.join(name);
    fs::write(&path, content).unwrap();
    path.to_string_lossy().into_owned()
}

#[test]
fn list_shows_each_source_and_its_last_run() {
    let (_dir, project) = demo();
    assert_snapshot(
        "sources_list_before_run",
        &ok(&["sources", "list"], &project),
    );
    ok(&["run", "customers"], &project);
    assert_snapshot(
        "sources_list_after_run",
        &ok(&["sources", "list"], &project),
    );
    let rows: serde_json::Value =
        serde_json::from_str(&ok(&["sources", "list", "--output", "json"], &project)).unwrap();
    let rows = &rows["sources"];
    assert_eq!(rows[0]["name"], "billing");
    assert_eq!(rows[0]["rows"], 30);
    assert_eq!(rows[1]["connector"], "csv");
}

#[test]
fn test_reads_the_first_rows_and_writes_nothing() {
    let (_dir, project) = demo();
    let out = ok(&["sources", "test", "billing", "--rows", "5"], &project);
    assert_snapshot("sources_test_billing", &out);
    assert!(!project.join(".fita").exists());

    // Personal values are masked unless asked.
    assert!(out.contains("(masked)"), "{out}");
    let shown = ok(
        &[
            "sources",
            "test",
            "billing",
            "--rows",
            "2",
            "--show-personal",
        ],
        &project,
    );
    assert!(!shown.contains("(masked)"), "{shown}");
    assert!(shown.contains("@"), "{shown}");

    let json: serde_json::Value = serde_json::from_str(&ok(
        &["sources", "test", "crm", "--output", "json"],
        &project,
    ))
    .unwrap();
    assert_eq!(json["rows_read"], 25);
    assert_eq!(json["detected"]["separator"], ",");
}

#[test]
fn test_names_an_unknown_source() {
    let (_dir, project) = demo();
    let output = fita(&["sources", "test", "erp"], &project);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("no source called \"erp\""));
}

#[test]
fn add_writes_the_source_and_new_attributes_keeping_the_domain_file() {
    let (dir, project) = demo();
    // A comment and a key after the list must stay where they are.
    let domain_path = project.join("domains/customers.yaml");
    let domain = fs::read_to_string(&domain_path).unwrap();
    let commented = domain.replace(
        "attributes:\n",
        "# Customers of every company of the group.\nattributes:\n  # Ids first.\n",
    );
    fs::write(&domain_path, &commented).unwrap();

    let file = write(dir.path(), "Proveedores Nuevos.csv", SUPPLIERS);
    let out = ok(&["sources", "add", &file, "--yes"], &project);
    assert_snapshot("sources_add", &out);

    let source = fs::read_to_string(project.join("sources/proveedores_nuevos.yaml")).unwrap();
    assert!(
        source.starts_with("# yaml-language-server: $schema="),
        "{source}"
    );
    assert!(source.contains("key: codigo\n"), "{source}");
    assert!(source.contains("  iban: iban\n"), "{source}");
    assert!(project.join("data/Proveedores Nuevos.csv").is_file());

    let domain = fs::read_to_string(&domain_path).unwrap();
    assert_eq!(
        domain,
        format!("{commented}  - {{ name: iban, type: iban }}\n"),
        "{domain}"
    );
    ok(&["validate"], &project);
    ok(&["run", "customers"], &project);
}

#[test]
fn add_refuses_a_name_in_use_and_takes_another() {
    let (dir, project) = demo();
    let file = write(dir.path(), "crm.csv", SUPPLIERS);
    let output = fita(&["sources", "add", &file], &project);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("source \"crm\" already exists, use --name"),
        "{stderr}"
    );
    ok(&["sources", "add", &file, "--name", "crm_2"], &project);
    assert!(project.join("sources/crm_2.yaml").is_file());
}

#[test]
fn add_takes_the_key_column_asked_for() {
    let (dir, project) = demo();
    let file = write(dir.path(), "prov.csv", SUPPLIERS);
    let output = fita(&["sources", "add", &file, "--key", "nf"], &project);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("did you mean \"nif\"?"), "{stderr}");
    // Nothing is left of the failed add.
    assert!(!project.join("data/prov.csv").exists());
    assert!(!project.join("sources/prov.yaml").exists());

    ok(&["sources", "add", &file, "--key", "nif"], &project);
    let source = fs::read_to_string(project.join("sources/prov.yaml")).unwrap();
    assert!(source.contains("key: nif\n"), "{source}");
}

#[test]
fn add_to_a_new_domain_creates_it_with_starter_rules() {
    let (dir, project) = demo();
    let file = write(dir.path(), "prov.csv", SUPPLIERS);
    let report: serde_json::Value = serde_json::from_str(&ok(
        &[
            "sources",
            "add",
            &file,
            "--domain",
            "suppliers",
            "--output",
            "json",
        ],
        &project,
    ))
    .unwrap();
    assert_eq!(report["new_domain"], true);
    assert_eq!(report["domain"], "suppliers");
    let domain = fs::read_to_string(project.join("domains/suppliers.yaml")).unwrap();
    assert!(domain.contains("prefix: sup\n"), "{domain}");
    let rules = fs::read_to_string(project.join("rules/suppliers.yaml")).unwrap();
    assert!(rules.contains("- name: same_iban_and_name"), "{rules}");

    // With two domains, --domain is needed.
    let other = write(dir.path(), "otros.csv", SUPPLIERS);
    let output = fita(&["sources", "add", &other], &project);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("choose one with --domain"));
}

#[test]
fn add_reads_the_sheet_asked_for() {
    let (dir, project) = demo();
    let xlsx = dir.path().join("libro.xlsx");
    let mut book = rust_xlsxwriter::Workbook::new();
    book.add_worksheet().set_name("Notas").unwrap();
    let sheet = book.add_worksheet();
    sheet.set_name("Proveedores").unwrap();
    for (row, line) in SUPPLIERS.lines().enumerate() {
        for (column, value) in line.split(';').enumerate() {
            sheet
                .write_string(row as u32, column as u16, value)
                .unwrap();
        }
    }
    book.save(&xlsx).unwrap();
    ok(
        &[
            "sources",
            "add",
            xlsx.to_str().unwrap(),
            "--sheet",
            "Proveedores",
        ],
        &project,
    );
    let source = fs::read_to_string(project.join("sources/libro.yaml")).unwrap();
    assert!(source.contains("  sheet: Proveedores\n"), "{source}");
    assert!(source.contains("  tax_id: nif\n"), "{source}");
    ok(&["run", "customers"], &project);
}

#[test]
fn a_database_that_cannot_be_read_is_named_without_its_password() {
    let (_dir, project) = demo();
    // Nothing listens on port 1, so the connection is refused.
    let url = "postgres://lector:clave-inventada@127.0.0.1:1/erp?table=clientes";
    let out = fails(&["sources", "add", url, "--yes"], &project);
    assert!(out.contains("postgres://127.0.0.1:1/erp"), "{out}");
    assert!(!out.contains("clave-inventada"), "{out}");
    assert!(!out.contains("lector"), "{out}");
}
