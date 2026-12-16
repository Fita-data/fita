//! `fita init` with starter rules, `--domain`, `--name` and `--from`
//! (spec 03 §1). Every value in the files is made up.

mod common;

use std::fs;
use std::path::Path;

use common::*;
use tempfile::TempDir;

const BILLING: &str = "\
Código;CIF;Razón social;Teléfono;Correo;C.P.;Población;Actualizado
F-1;B82135765;Suministros Inventados SL;600 000 001;compras@inventados.example;28001;Madrid;2026-01-02
F-2;A58818501;Ferretería Lunaverde SA;600000002;info@lunaverde.example;08001;Barcelona;2026-02-03
F-3;B82135765;Suministros Inventados, S.L.;600000001;compras@inventados.example;28001;Madrid;2026-03-04
";

const CRM: &str = "\
crm_id,company,vat,contact_email,city
C-1,Suministros Inventados S.L.,B82135765,compras@inventados.example,Madrid
C-2,Transportes Ficticios SA,,ventas@ficticios.example,Valencia
";

fn write(dir: &Path, name: &str, content: &str) -> String {
    let path = dir.join(name);
    fs::write(&path, content).unwrap();
    path.to_string_lossy().into_owned()
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

#[test]
fn init_without_sources_writes_starter_rules_that_load() {
    let dir = TempDir::new().unwrap();
    let out = ok(&["init", "p", "--pack", "es"], dir.path());
    let rules = read(&dir.path().join("p/rules/customers.yaml"));
    for rule in [
        "same_tax_id",
        "different_tax_id",
        "same_email_and_name",
        "same_phone_and_name",
    ] {
        assert!(rules.contains(&format!("- name: {rule}")), "{rules}");
    }
    assert!(rules.contains("# Two records with the same valid tax id"));
    assert!(rules.contains("survivorship:\n  tax_id: [valid, most_frequent]"));
    assert!(
        out.contains("rules/customers.yaml with 4 starter rule(s)"),
        "{out}"
    );
    assert!(out.contains("fita run customers"), "{out}");
    assert!(out.contains("fita review customers"), "{out}");
    assert!(out.contains("fita diagnose customers"), "{out}");
    ok(&["validate", "--project", "p"], dir.path());
}

#[test]
fn the_domain_and_project_names_can_be_chosen() {
    let dir = TempDir::new().unwrap();
    ok(
        &[
            "init",
            "p",
            "--pack",
            "es",
            "--domain",
            "suppliers",
            "--name",
            "Compras",
        ],
        dir.path(),
    );
    let domain = read(&dir.path().join("p/domains/suppliers.yaml"));
    assert!(
        domain.contains("name: suppliers\nprefix: sup\n"),
        "{domain}"
    );
    assert!(read(&dir.path().join("p/rules/suppliers.yaml")).contains("domain: suppliers"));
    assert!(read(&dir.path().join("p/fita.yaml")).contains("name: \"Compras\""));

    ok(
        &["init", "q", "--pack", "es", "--domain", "Almacénes"],
        dir.path(),
    );
    let domain = read(&dir.path().join("q/domains/Almacénes.yaml"));
    assert!(domain.contains("prefix: alm\n"), "{domain}");

    let output = fita(
        &["init", "r", "--pack", "es", "--domain", "a b"],
        dir.path(),
    );
    assert_eq!(output.status.code(), Some(2));
    assert!(!dir.path().join("r").exists());
}

#[test]
fn sources_from_files_get_a_suggested_mapping_and_run() {
    let dir = TempDir::new().unwrap();
    let billing = write(dir.path(), "Facturación 2026.csv", BILLING);
    let crm = write(dir.path(), "crm.csv", CRM);
    let out = ok(
        &[
            "init", "p", "--pack", "es", "--from", &billing, "--from", &crm, "--yes",
        ],
        dir.path(),
    );
    let project = dir.path().join("p");
    assert!(
        out.contains("Source facturacion_2026 (data/Facturación 2026.csv)"),
        "{out}"
    );
    assert!(out.contains("CIF"), "{out}");

    // The files are copied into data/ and the sources point at the copies.
    assert_eq!(read(&project.join("data/crm.csv")), CRM);
    let source = read(&project.join("sources/facturacion_2026.yaml"));
    assert!(
        source.contains("path: \"data/Facturación 2026.csv\""),
        "{source}"
    );
    assert!(source.contains("key: Código\n"), "{source}");
    assert!(source.contains("modified_at: Actualizado"), "{source}");
    assert!(source.contains("  tax_id: CIF\n"), "{source}");
    assert!(
        source.contains("  legal_name: \"Razón social\"\n"),
        "{source}"
    );

    // The second source maps to the attributes the first one made.
    let crm_source = read(&project.join("sources/crm.yaml"));
    assert!(crm_source.contains("  tax_id: vat\n"), "{crm_source}");
    assert!(
        crm_source.contains("  legal_name: company\n"),
        "{crm_source}"
    );
    let domain = read(&project.join("domains/customers.yaml"));
    assert!(
        domain.contains("{ name: email, type: email, personal: true }"),
        "{domain}"
    );

    let rules = read(&project.join("rules/customers.yaml"));
    assert!(
        rules.contains("- name: similar_name_same_postcode"),
        "{rules}"
    );
    assert!(rules.contains("prefix(legal_name.core, 4)"), "{rules}");

    let summary = json(&["run", "customers", "--project", "p"], dir.path());
    assert_eq!(summary["source_records"], 5);
    // F-1, F-3 and C-1 share a valid tax id.
    assert_eq!(summary["merged_master_records"], 1);
}

#[test]
fn a_workbook_source_is_read_like_a_file() {
    let dir = TempDir::new().unwrap();
    let xlsx = dir.path().join("clientes.xlsx");
    let mut book = rust_xlsxwriter::Workbook::new();
    let sheet = book.add_worksheet();
    for (row, line) in CRM.lines().enumerate() {
        for (column, value) in line.split(',').enumerate() {
            sheet
                .write_string(row as u32, column as u16, value)
                .unwrap();
        }
    }
    book.save(&xlsx).unwrap();
    ok(
        &[
            "init",
            "p",
            "--pack",
            "es",
            "--from",
            xlsx.to_str().unwrap(),
        ],
        dir.path(),
    );
    let source = read(&dir.path().join("p/sources/clientes.yaml"));
    assert!(
        source.contains("type: xlsx\n  path: data/clientes.xlsx"),
        "{source}"
    );
    assert!(source.contains("key: crm_id"), "{source}");
    ok(&["run", "customers", "--project", "p"], dir.path());
}

#[test]
fn no_copy_reads_the_file_where_it_is() {
    let dir = TempDir::new().unwrap();
    let crm = write(dir.path(), "crm.csv", CRM);
    ok(
        &["init", "p", "--pack", "es", "--from", &crm, "--no-copy"],
        dir.path(),
    );
    assert!(!dir.path().join("p/data").exists());
    let source = read(&dir.path().join("p/sources/crm.yaml"));
    let absolute = fs::canonicalize(&crm).unwrap();
    assert!(
        source.contains(&absolute.to_string_lossy().into_owned()),
        "{source}"
    );
    ok(&["run", "customers", "--project", "p"], dir.path());
}

#[test]
fn rows_without_an_id_are_numbered() {
    let dir = TempDir::new().unwrap();
    let file = write(
        dir.path(),
        "lista.csv",
        "nombre,nif\nSuministros Inventados SL,B82135765\nFerretería Lunaverde SA,A58818501\n",
    );
    let out = ok(&["init", "p", "--pack", "es", "--from", &file], dir.path());
    assert!(out.contains("Key: _row"), "{out}");
    assert!(out.contains("using the row number"), "{out}");
    assert!(read(&dir.path().join("p/sources/lista.yaml")).contains("key: _row"));
}

#[test]
fn a_failure_leaves_nothing_behind() {
    let dir = TempDir::new().unwrap();
    let odd = write(dir.path(), "notes.pdf", "not a table");
    let output = fita(&["init", "p", "--pack", "es", "--from", &odd], dir.path());
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("files must be"));
    assert!(!dir.path().join("p").exists());

    let missing = dir.path().join("missing.csv");
    let output = fita(
        &[
            "init",
            "p",
            "--pack",
            "es",
            "--from",
            missing.to_str().unwrap(),
        ],
        dir.path(),
    );
    assert_eq!(output.status.code(), Some(2));
    assert!(!dir.path().join("p").exists());

    // Nothing in it maps to an attribute.
    let colours = write(dir.path(), "colours.csv", "x,y\nazul,verde\nrojo,gris\n");
    let output = fita(
        &["init", "p", "--pack", "es", "--from", &colours],
        dir.path(),
    );
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("no column"));
    assert!(!dir.path().join("p").exists());

    // An empty folder that existed stays, empty.
    fs::create_dir(dir.path().join("empty")).unwrap();
    let output = fita(
        &["init", "empty", "--pack", "es", "--from", &colours],
        dir.path(),
    );
    assert!(!output.status.success());
    assert!(dir.path().join("empty").exists());
    assert_eq!(fs::read_dir(dir.path().join("empty")).unwrap().count(), 0);
}

#[test]
fn a_postgres_url_needs_a_table_or_a_query() {
    let dir = TempDir::new().unwrap();
    let output = fita(
        &[
            "init",
            "p",
            "--pack",
            "es",
            "--from",
            "postgres://lector:secreto-inventado@127.0.0.1:1/erp",
        ],
        dir.path(),
    );
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("?table=schema.table"), "{stderr}");
    assert!(!stderr.contains("secreto-inventado"), "{stderr}");
}

#[test]
fn demo_and_from_do_not_go_together() {
    let dir = TempDir::new().unwrap();
    let crm = write(dir.path(), "crm.csv", CRM);
    let output = fita(&["init", "p", "--demo", "--from", &crm], dir.path());
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn the_json_report_has_the_suggestions() {
    let dir = TempDir::new().unwrap();
    let crm = write(dir.path(), "crm.csv", CRM);
    let report = json(&["init", "p", "--pack", "es", "--from", &crm], dir.path());
    assert_eq!(report["domain"], "customers");
    let source = &report["sources"][0];
    assert_eq!(source["name"], "crm");
    assert_eq!(source["suggestion"]["key"], "crm_id");
    let columns = source["suggestion"]["columns"].as_array().unwrap();
    let vat = columns
        .iter()
        .find(|column| column["column"] == "vat")
        .unwrap();
    assert_eq!(vat["attribute"], "tax_id");
    assert_eq!(vat["type"], "tax_id");
    assert!(report["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|file| file == "sources/crm.yaml"));
}

/// Needs the server of `crates/fita-connect/tests/fixtures/pg/seed.sql`:
/// `FITA_TEST_PG_URL=… cargo test -p fita --test init_from -- --ignored`.
#[test]
#[ignore]
fn a_postgres_table_becomes_a_source_without_its_password() {
    let url = std::env::var("FITA_TEST_PG_URL").expect("set FITA_TEST_PG_URL");
    let dir = TempDir::new().unwrap();
    let from = format!("{url}?table=ventas.clientes");
    let out = ok(&["init", "p", "--pack", "es", "--from", &from], dir.path());
    let source = read(&dir.path().join("p/sources/clientes.yaml"));
    assert!(source.contains("url: \"${FITA_CLIENTES_URL}\""), "{source}");
    assert!(source.contains("table: ventas.clientes"), "{source}");
    assert!(source.contains("  tax_id: nif\n"), "{source}");
    assert!(out.contains("export FITA_CLIENTES_URL="), "{out}");
    assert!(!out.contains("lector-de-prueba"), "{out}");
    let all: String = fs::read_dir(dir.path().join("p/sources"))
        .unwrap()
        .map(|entry| read(&entry.unwrap().path()))
        .collect();
    assert!(!all.contains("lector-de-prueba"));
}
