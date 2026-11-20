//! `run_with_store` on small projects written to a temporary folder.

use std::collections::BTreeMap;
use std::fs;

use fita_core::{RecordKey, Store};
use fita_store::MemoryStore;
use tempfile::TempDir;

use fita_engine::{run_with_store, EngineError};

const SETTINGS: &str = "name: test\npacks: [es@0.1]\n";
const DOMAIN: &str = "\
name: suppliers
prefix: sup
attributes:
  - { name: tax_id, type: tax_id }
  - { name: name, type: company_name }
";
const SOURCE: &str = "\
name: erp
domain: suppliers
connector: { type: csv, path: erp.csv }
key: id
mapping: { tax_id: cif, name: nombre }
";
const CSV: &str = "\
id,cif,nombre
1,B00000001,Suministros Inventados SL
2,b-00000001,\"Suministros Inventados, S.L.\"
3,B00000002,Transportes Ficticios SA
";
const RULES: &str = "\
domain: suppliers
rules:
  - name: same_tax_id
    when: [equal(tax_id)]
";

/// A project with `files`, after the bundled packs, as `fita init` writes them.
fn project(files: &[(&str, &str)]) -> (TempDir, fita_config::Project) {
    let dir = TempDir::new().unwrap();
    let packs = fita_config::bundled_packs();
    let pack_files = packs.iter().flat_map(|pack| {
        pack.files
            .iter()
            .map(|(path, content)| (path.as_str(), *content))
    });
    for (path, content) in pack_files.chain(files.iter().copied()) {
        let full = dir.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, content).unwrap();
    }
    let project = fita_config::load(dir.path()).unwrap();
    (dir, project)
}

fn base_files() -> Vec<(&'static str, &'static str)> {
    vec![
        ("fita.yaml", SETTINGS),
        ("domains/suppliers.yaml", DOMAIN),
        ("sources/erp.yaml", SOURCE),
        ("erp.csv", CSV),
    ]
}

#[test]
fn runs_and_saves_into_the_store() {
    let mut files = base_files();
    files.push(("rules/suppliers.yaml", RULES));
    let (_dir, project) = project(&files);
    let mut store = MemoryStore::new();

    let summary = run_with_store(&project, "suppliers", &mut store).unwrap();
    assert_eq!(summary.sources, 1);
    assert_eq!(summary.source_records, 3);
    assert_eq!(summary.rules, 1);
    assert_eq!(summary.links, 1);
    assert_eq!(summary.master_records, 2);
    assert_eq!(summary.merged_master_records, 1);

    assert_eq!(store.source_records("suppliers").unwrap().len(), 3);
    let normalized = store.normalized_records("suppliers").unwrap();
    assert_eq!(normalized[1].value("tax_id"), Some("B00000001"));
    assert_eq!(
        normalized[1].value("name"),
        Some("SUMINISTROS INVENTADOS SL")
    );

    let masters = store.master_records("suppliers").unwrap();
    assert_eq!(masters[0].id.to_string(), "sup_00001");
    assert_eq!(
        masters[0].members,
        vec![RecordKey::new("erp", "1"), RecordKey::new("erp", "2")]
    );
    assert_eq!(masters[0].values["name"].value, "SUMINISTROS INVENTADOS SL");
    assert_eq!(masters[1].id.to_string(), "sup_00002");
    assert_eq!(masters[1].members, vec![RecordKey::new("erp", "3")]);
}

#[test]
fn without_rules_every_record_is_its_own_master() {
    let (_dir, project) = project(&base_files());
    let mut store = MemoryStore::new();
    let summary = run_with_store(&project, "suppliers", &mut store).unwrap();
    assert_eq!(summary.rules, 0);
    assert_eq!(summary.master_records, 3);
    assert_eq!(summary.merged_master_records, 0);
}

#[test]
fn rejects_unknown_domains() {
    let (_dir, project) = project(&base_files());
    let error = run_with_store(&project, "customers", &mut MemoryStore::new()).unwrap_err();
    assert!(matches!(error, EngineError::UnknownDomain(name) if name == "customers"));
}

#[test]
fn source_errors_name_the_source_and_store_nothing() {
    let mut files = base_files();
    files.retain(|(path, _)| *path != "erp.csv");
    files.push(("erp.csv", "id,nombre\n1,Sin CIF SL\n"));
    let (_dir, project) = project(&files);
    let mut store = MemoryStore::new();

    let error = run_with_store(&project, "suppliers", &mut store).unwrap_err();
    assert!(error.to_string().starts_with("source \"erp\":"), "{error}");
    assert!(error.to_string().contains("\"cif\""), "{error}");
    assert!(store.source_records("suppliers").unwrap().is_empty());
}

#[test]
fn a_domain_without_sources_produces_nothing() {
    let (_dir, project) = project(&[("fita.yaml", SETTINGS), ("domains/suppliers.yaml", DOMAIN)]);
    let summary = run_with_store(&project, "suppliers", &mut MemoryStore::new()).unwrap();
    assert_eq!(summary.sources, 0);
    assert_eq!(summary.master_records, 0);
}

#[test]
fn counts_tax_id_warnings_and_keeps_the_values() {
    let mut files = base_files();
    files.retain(|(path, _)| *path != "erp.csv");
    files.push((
        "erp.csv",
        "\
id,cif,nombre
1,B82135765,Suministros Inventados SL
2,b-82135766,Suministros Inventados SL
3,B-82135766,Suministros Inventados SL
4,HELLO123,Transportes Ficticios SA
5,,Sin CIF SL
6,00000000T,Cliente de Relleno SL
",
    ));
    files.push(("rules/suppliers.yaml", RULES));
    let (_dir, project) = project(&files);
    let mut store = MemoryStore::new();

    let summary = run_with_store(&project, "suppliers", &mut store).unwrap();
    assert_eq!(
        summary.warnings_by_code,
        BTreeMap::from([
            ("invalid_check_digit".to_string(), 2),
            ("placeholder".to_string(), 1),
            ("unknown_format".to_string(), 1),
        ])
    );
    let normalized = store.normalized_records("suppliers").unwrap();
    assert_eq!(normalized[1].value("tax_id"), Some("B82135766"));
    assert_eq!(summary.merged_master_records, 1);
}

#[test]
fn runs_the_packs_listed_in_the_project() {
    let csv = "id,cif,nombre\n1,XX-48213576X,Uno SL\n2,XX-48213576A,Dos SL\n3,HELLO123,Tres SL\n";
    let pack = "\
pack: xx
version: 0.1.0
country: XX
fita: \">=0.1\"
extends:
  tax_id: { validator: es_tax_id, strip_prefix: [XX] }
";
    let mut files = base_files();
    files.retain(|(path, _)| *path != "erp.csv" && *path != "fita.yaml");
    files.push(("erp.csv", csv));

    let mut with_pack = files.clone();
    with_pack.push(("fita.yaml", "name: test\npacks: [xx@0.1]\n"));
    with_pack.push(("packs/xx/pack.yaml", pack));
    let (_dir, loaded) = project(&with_pack);
    let mut store = MemoryStore::new();
    let summary = run_with_store(&loaded, "suppliers", &mut store).unwrap();
    assert_eq!(
        summary.warnings_by_code,
        BTreeMap::from([
            ("invalid_check_digit".to_string(), 1),
            ("unknown_format".to_string(), 1),
        ])
    );
    let normalized = store.normalized_records("suppliers").unwrap();
    assert_eq!(normalized[0].value("tax_id"), Some("48213576X"));

    let mut without_packs = files;
    without_packs.push(("fita.yaml", "name: test\npacks: []\n"));
    let (_dir, loaded) = project(&without_packs);
    let summary = run_with_store(&loaded, "suppliers", &mut MemoryStore::new()).unwrap();
    assert!(summary.warnings_by_code.is_empty());
}

#[test]
fn an_attribute_can_accept_only_some_kinds() {
    let mut files = base_files();
    files.retain(|(path, _)| *path != "erp.csv" && *path != "domains/suppliers.yaml");
    files.push((
        "domains/suppliers.yaml",
        "\
name: suppliers
prefix: sup
attributes:
  - { name: tax_id, type: tax_id, kinds: [cif] }
  - { name: name, type: company_name }
",
    ));
    files.push((
        "erp.csv",
        "id,cif,nombre\n1,B82135765,Suministros Inventados SL\n2,48213576X,Ana Inventada\n3,48213576A,Luis Ficticio\n",
    ));
    let (_dir, project) = project(&files);
    let summary = run_with_store(&project, "suppliers", &mut MemoryStore::new()).unwrap();
    assert_eq!(
        summary.warnings_by_code,
        BTreeMap::from([("unexpected_kind".to_string(), 2)])
    );
}
