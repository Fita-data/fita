//! Runs a small synthetic project from disk and checks the stored result.
//! Every name, tax id, email and phone here is made up.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use fita_core::{RecordKey, Store, Strategy};
use fita_store::FileStore;
use tempfile::TempDir;

const FILES: &[(&str, &str)] = &[
    ("fita.yaml", "name: demo\npacks: [es@0.1]\n"),
    (
        "domains/customers.yaml",
        "\
name: customers
prefix: cus
attributes:
  - { name: tax_id, type: tax_id }
  - { name: legal_name, type: company_name }
  - { name: email, type: email, personal: true }
  - { name: phone, type: phone, personal: true }
  - { name: postcode, type: code }
",
    ),
    (
        "sources/billing.yaml",
        "\
name: billing
domain: customers
connector: { type: csv, path: data/billing.csv, separator: ';' }
key: id
modified_at: actualizado
mapping:
  tax_id: nif
  legal_name: razon_social
  email: email
  phone: telefono
  postcode: cp
",
    ),
    (
        "sources/crm.yaml",
        "\
name: crm
domain: customers
connector: { type: csv, path: data/crm.csv }
key: crm_id
modified_at: modified
mapping:
  tax_id: tax
  legal_name: name
  email: mail
  phone: phone
",
    ),
    (
        "rules/customers.yaml",
        "\
domain: customers
version: 1
rules:
  - name: same_tax_id
    when: [equal(tax_id)]
    confidence: 1.0
  - name: same_phone
    when: [equal(phone)]
    confidence: 0.9
  - name: same_email
    when: [equal(email)]
    confidence: 0.8
  - name: similar_name
    when: [similarity(legal_name) >= 0.85]
    action: review
survivorship:
  legal_name: [source(billing)]
  email: [source(crm, billing)]
  phone: [most_recent]
",
    ),
    (
        "data/billing.csv",
        "\
id;razon_social;nif;email;telefono;cp;actualizado
1;Ferretería Inventada, S.L.;ES-B00000001;Facturas@Inventada.example;+34 600 000 001;28001;2026-01-10
2;Panadería Ficticia SA;A00000002;;600 000 002;08001;2026-02-01
3;José Pérez Ejemplo;00000003-T;jose@example.com;;46001;
",
    ),
    (
        "data/crm.csv",
        "\
crm_id,name,tax,mail,phone,modified
C-1,FERRETERIA INVENTADA SL,B-00000001,info@inventada.example,600-000-001,2026-03-05T12:00:00Z
C-2,Panaderia Ficticia,,ventas@ficticia.example,600000002,2026-01-15
C-3,Otra Empresa Falsa SL,B00000009,otra@example.org,,2026-01-01
C-4,Jose Perez,,JOSE@example.com,,
",
    ),
];

/// Writes `files` with the bundled packs, as `fita init` does.
fn write_with_packs(dir: &Path, files: &[(&str, &str)]) {
    let packs = fita_config::bundled_packs();
    let pack_files = packs.iter().flat_map(|pack| {
        pack.files
            .iter()
            .map(|(path, content)| (path.as_str(), *content))
    });
    for (path, content) in pack_files.chain(files.iter().copied()) {
        let full = dir.join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, content).unwrap();
    }
}

/// Writes the project with the bundled packs, as `fita init` does.
fn write_project(dir: &Path) {
    let packs = fita_config::bundled_packs();
    let pack_files = packs.iter().flat_map(|pack| {
        pack.files
            .iter()
            .map(|(path, content)| (path.as_str(), *content))
    });
    for (path, content) in pack_files.chain(FILES.iter().copied()) {
        let full = dir.join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, content).unwrap();
    }
}

#[test]
fn runs_a_project_end_to_end() {
    let dir = TempDir::new().unwrap();
    write_project(dir.path());

    let summary = fita_engine::run(dir.path(), "customers").unwrap();
    assert_eq!(summary.domain, "customers");
    assert_eq!(summary.source_count, 2);
    assert_eq!(summary.source_records, 7);
    let read: Vec<(&str, u64)> = summary
        .sources
        .iter()
        .map(|source| (source.name.as_str(), source.stats.rows_read))
        .collect();
    let total: u64 = read.iter().map(|(_, rows)| rows).sum();
    assert_eq!(total, 7, "{read:?}");
    assert_eq!(summary.rules, 3);
    assert_eq!(summary.links, 3);
    assert_eq!(summary.master_records, 4);
    assert_eq!(summary.merged_master_records, 3);
    // equal() on tax ids and phones without valid() is worth a warning, and
    // similar_name is not supported yet.
    assert_eq!(summary.warnings.len(), 3, "{:?}", summary.warnings);
    assert!(summary.warnings[0].contains("equal(tax_id) also matches values that failed"));
    assert!(summary.warnings[1].contains("equal(phone) also matches values that failed"));
    assert!(summary.warnings[2].contains("similar_name"));

    let store = FileStore::new(dir.path());
    assert_eq!(store.source_records("customers").unwrap().len(), 7);
    assert_eq!(store.normalized_records("customers").unwrap().len(), 7);
    let masters = store.master_records("customers").unwrap();
    let ids: Vec<String> = masters.iter().map(|m| m.id.to_string()).collect();
    assert_eq!(ids, ["cus_00001", "cus_00002", "cus_00003", "cus_00004"]);

    // Same tax id once normalized.
    let ferreteria = &masters[0];
    assert_eq!(
        ferreteria.members,
        vec![RecordKey::new("billing", "1"), RecordKey::new("crm", "C-1")]
    );
    assert_eq!(ferreteria.links[0].rule, "same_tax_id");
    let tax_id = &ferreteria.values["tax_id"];
    assert_eq!(tax_id.value, "B00000001");
    assert_eq!(tax_id.strategy, Strategy::FirstNonEmpty);
    let email = &ferreteria.values["email"];
    assert_eq!(email.value, "info@inventada.example");
    assert_eq!(email.record, RecordKey::new("crm", "C-1"));
    assert_eq!(
        email.strategy,
        Strategy::Source(vec!["crm".into(), "billing".into()])
    );
    let name = &ferreteria.values["legal_name"];
    assert_eq!(name.value, "FERRETERIA INVENTADA SL");
    assert_eq!(name.source(), "billing");
    // The crm record is newer, so its phone wins, written in E.164 by the
    // bundled pack.
    assert_eq!(
        ferreteria.values["phone"].record,
        RecordKey::new("crm", "C-1")
    );
    assert_eq!(ferreteria.values["phone"].value, "+34600000001");
    assert_eq!(ferreteria.values["phone"].strategy, Strategy::MostRecent);

    // Same phone once normalized. The billing record is newer.
    let panaderia = &masters[1];
    assert_eq!(panaderia.links[0].rule, "same_phone");
    assert_eq!(
        panaderia.values["phone"].record,
        RecordKey::new("billing", "2")
    );
    assert_eq!(panaderia.values["email"].value, "ventas@ficticia.example");

    // Same email once lowercased.
    let jose = &masters[2];
    assert_eq!(
        jose.members,
        vec![RecordKey::new("billing", "3"), RecordKey::new("crm", "C-4")]
    );
    assert_eq!(jose.links[0].rule, "same_email");
    assert_eq!(jose.values["tax_id"].value, "00000003T");

    let alone = &masters[3];
    assert_eq!(alone.members, vec![RecordKey::new("crm", "C-3")]);
    assert!(alone.links.is_empty());
    assert!(!alone.values.contains_key("postcode"));
}

#[test]
fn phones_match_in_any_format_once_the_pack_writes_them_in_e164() {
    let dir = TempDir::new().unwrap();
    write_project(dir.path());
    fs::write(
        dir.path().join("data/billing.csv"),
        "\
id;razon_social;nif;email;telefono;cp;actualizado
1;Empresa Uno Inventada;;;+34 600 000 011;;2026-01-01
2;Empresa Dos Inventada;;;+33 6 00 00 00 12;;2026-01-01
",
    )
    .unwrap();
    fs::write(
        dir.path().join("data/crm.csv"),
        "\
crm_id,name,tax,mail,phone,modified
C-1,Otro Nombre Uno,,,0034 600-000-011,2026-01-02
C-2,Tercer Nombre Uno,,,600 00 00 11,2026-01-03
C-3,Empresa Tres Ficticia,,,600000012,2026-01-03
",
    )
    .unwrap();

    let summary = fita_engine::run(dir.path(), "customers").unwrap();
    assert_eq!(summary.master_records, 3);
    assert_eq!(summary.merged_master_records, 1);
    assert_eq!(summary.warnings_by_code["W_FOREIGN_COUNTRY"], 1);
    // Phone warnings do not name a country.
    assert!(summary.foreign_countries.is_empty());

    let masters = FileStore::new(dir.path())
        .master_records("customers")
        .unwrap();
    let merged = masters.iter().find(|m| m.members.len() > 1).unwrap();
    assert_eq!(
        merged.members,
        vec![
            RecordKey::new("billing", "1"),
            RecordKey::new("crm", "C-1"),
            RecordKey::new("crm", "C-2"),
        ]
    );
    assert_eq!(merged.values["phone"].value, "+34600000011");
    // The same digits with another country code are another phone.
    let foreign = masters
        .iter()
        .find(|m| m.members == [RecordKey::new("billing", "2")])
        .unwrap();
    assert_eq!(foreign.values["phone"].value, "+33600000012");
}

#[test]
fn bank_accounts_match_in_any_format_and_foreign_ones_only_warn() {
    let dir = TempDir::new().unwrap();
    let files = [
        ("fita.yaml", "name: banks\npacks: [es@0.1]\n"),
        (
            "domains/suppliers.yaml",
            "\
name: suppliers
prefix: sup
attributes:
  - { name: name, type: company_name }
  - { name: iban, type: iban, personal: true }
  - { name: bic, type: bic }
",
        ),
        (
            "sources/erp.yaml",
            "\
name: erp
domain: suppliers
connector: { type: csv, path: data/erp.csv, separator: ';' }
key: id
mapping:
  name: name
  iban: iban
  bic: swift
",
        ),
        (
            "rules/suppliers.yaml",
            "domain: suppliers\nversion: 1\nrules:\n  - name: same_iban\n    when: [equal(iban)]\n",
        ),
        (
            "data/erp.csv",
            "\
id;name;iban;swift
1;Proveedor Uno;ES21 2100 0001 0500 0000 0001;CAIXESBB
2;Proveedor Uno SL;IBAN: es2121000001050000000001;caixesbbxxx
3;Proveedor 1;2100-0001-05-0000000001;
4;Lieferant Zwei;DE36 1001 0010 0000 0000 01;DEUTDEFF
5;Proveedor Tres;ES50 9999 0001 4800 0000 0006;ZZZZESMM
",
        ),
    ];
    write_with_packs(dir.path(), &files);

    let summary = fita_engine::run(dir.path(), "suppliers").unwrap();
    assert_eq!(summary.master_records, 3);
    assert_eq!(summary.merged_master_records, 1);
    // The German IBAN and BIC only warn; the unknown bank warns on both.
    assert_eq!(summary.warnings_by_code["W_FOREIGN_COUNTRY"], 2);
    assert_eq!(summary.warnings_by_code["W_UNKNOWN_BANK"], 2);
    assert_eq!(summary.warnings_by_code.len(), 2);
    // The foreign values say which country they belong to.
    assert_eq!(
        summary.foreign_countries,
        BTreeMap::from([(
            "DE".to_string(),
            BTreeMap::from([("bic".to_string(), 1), ("iban".to_string(), 1)])
        )])
    );

    let masters = FileStore::new(dir.path())
        .master_records("suppliers")
        .unwrap();
    let merged = masters.iter().find(|m| m.members.len() > 1).unwrap();
    assert_eq!(merged.members.len(), 3);
    assert_eq!(merged.values["iban"].value, "ES2121000001050000000001");
    assert_eq!(merged.values["bic"].value, "CAIXESBBXXX");
}

#[test]
fn amounts_match_in_any_format_and_foreign_currencies_only_warn() {
    let dir = TempDir::new().unwrap();
    let files = [
        ("fita.yaml", "name: money\npacks: [es@0.1]\n"),
        (
            "domains/suppliers.yaml",
            "name: suppliers\nprefix: sup\nattributes:\n  - { name: name, type: company_name }\n  - { name: credit_limit, type: amount }\n",
        ),
        (
            "sources/erp.yaml",
            "name: erp\ndomain: suppliers\nconnector: { type: csv, path: data/erp.csv, separator: ';' }\nkey: id\nmapping:\n  name: name\n  credit_limit: limit\n",
        ),
        (
            "rules/suppliers.yaml",
            "domain: suppliers\nversion: 1\nrules:\n  - name: same_limit\n    when: [equal(credit_limit)]\n",
        ),
        (
            "data/erp.csv",
            "\
id;name;limit
1;Proveedor Uno;1.234,5 €
2;Proveedor Uno SL;EUR 1234.50
3;Proveedor 1;1234,50
4;Supplier Two;USD 1,234.50
5;Proveedor Tres;$500
6;Proveedor Cuatro;0,125 €
",
        ),
    ];
    write_with_packs(dir.path(), &files);

    let summary = fita_engine::run(dir.path(), "suppliers").unwrap();
    // The three euro amounts are one; the dollars are another amount.
    assert_eq!(summary.master_records, 4);
    assert_eq!(summary.merged_master_records, 1);
    assert_eq!(summary.warnings_by_code["W_FOREIGN_CURRENCY"], 1);
    // `$` is not used in Spain, only the code `USD`.
    assert_eq!(summary.warnings_by_code["W_UNKNOWN_CURRENCY"], 1);
    assert_eq!(summary.warnings_by_code["W_INVALID_DECIMALS"], 1);
    assert_eq!(
        summary.foreign_countries,
        BTreeMap::from([(
            "US".to_string(),
            BTreeMap::from([("credit_limit".to_string(), 1)])
        )])
    );

    let masters = FileStore::new(dir.path())
        .master_records("suppliers")
        .unwrap();
    let merged = masters.iter().find(|m| m.members.len() > 1).unwrap();
    assert_eq!(merged.members.len(), 3);
    assert_eq!(merged.values["credit_limit"].value, "1234.50 EUR");
    let limits: Vec<&str> = masters
        .iter()
        .map(|m| m.values["credit_limit"].value.as_str())
        .collect();
    assert!(limits.contains(&"1234.50 USD"), "{limits:?}");
    assert!(limits.contains(&"$500"), "{limits:?}");
}

#[test]
fn running_twice_gives_the_same_result() {
    let dir = TempDir::new().unwrap();
    write_project(dir.path());

    fita_engine::run(dir.path(), "customers").unwrap();
    let first = FileStore::new(dir.path())
        .master_records("customers")
        .unwrap();
    fita_engine::run(dir.path(), "customers").unwrap();
    let second = FileStore::new(dir.path())
        .master_records("customers")
        .unwrap();
    assert_eq!(first, second);
}

#[test]
fn invalid_projects_do_not_run() {
    let dir = TempDir::new().unwrap();
    write_project(dir.path());
    fs::write(
        dir.path().join("rules/customers.yaml"),
        "domain: customers\nrules:\n  - name: x\n    when: [equal(nope)]\n",
    )
    .unwrap();

    let error = fita_engine::run(dir.path(), "customers").unwrap_err();
    assert!(
        error.to_string().contains("rules/customers.yaml"),
        "{error}"
    );
    assert!(!dir.path().join(".fita").exists());
}
