//! Derived attributes (spec 04) through a run: rules use them, golden
//! records keep them from the member of their parent, and the store holds
//! them. Every name and tax id here is made up.

use std::fs;
use std::path::Path;

use fita_core::{RecordKey, Store};
use fita_store::FileStore;
use tempfile::TempDir;

const FILES: &[(&str, &str)] = &[
    ("fita.yaml", "name: demo\npacks: [es@0.1]\n"),
    (
        "domains/customers.yaml",
        "name: customers\nprefix: cus\nattributes:\n  - { name: tax_id, type: tax_id }\n  - { name: legal_name, type: company_name }\n  - { name: postcode, type: code }\n",
    ),
    (
        "sources/crm.yaml",
        "name: crm\ndomain: customers\nconnector: { type: csv, path: data/crm.csv }\nkey: id\nmapping: { tax_id: nif, legal_name: nombre, postcode: cp }\n",
    ),
    (
        "rules/customers.yaml",
        "\
domain: customers
rules:
  - name: same_kind_and_postcode
    when: [equal(tax_id.kind), equal(postcode)]
    confidence: 0.9
survivorship:
  tax_id: [source(crm)]
",
    ),
    (
        "data/crm.csv",
        "\
id,nif,nombre,cp
1,B00000001,Ferretería Inventada SL,28001
2,00000003T,José Pérez Ejemplo,28001
3,B00000009,Otra Empresa Falsa SL,28001
4,,Sin Nif SL,28001
",
    ),
];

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
fn rules_use_derived_attributes_and_golden_records_keep_them() {
    let dir = TempDir::new().unwrap();
    write_project(dir.path());
    fita_engine::run(dir.path(), "customers").unwrap();

    let store = FileStore::new(dir.path());
    let normalized = store.normalized_records("customers").unwrap();
    let kinds: Vec<Option<&str>> = normalized
        .iter()
        .map(|record| record.value("tax_id.kind"))
        .collect();
    assert_eq!(kinds, [Some("cif"), Some("dni"), Some("cif"), None]);
    // Derived values are never validated.
    assert!(normalized
        .iter()
        .all(|record| !record.valid.contains("tax_id.kind")));

    let masters = store.master_records("customers").unwrap();
    // The two companies share kind and postcode; the person and the record
    // without tax id stay alone.
    let members: Vec<&[RecordKey]> = masters.iter().map(|m| m.members.as_slice()).collect();
    assert_eq!(
        members,
        [
            &[RecordKey::new("crm", "1"), RecordKey::new("crm", "3")][..],
            &[RecordKey::new("crm", "2")][..],
            &[RecordKey::new("crm", "4")][..],
        ]
    );
    let company = &masters[0];
    assert_eq!(company.values["tax_id.kind"].value, "cif");
    assert_eq!(
        company.values["tax_id.kind"].record,
        company.values["tax_id"].record
    );
    assert!(!masters[2].values.contains_key("tax_id.kind"));
}
