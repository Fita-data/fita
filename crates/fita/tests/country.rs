//! The country of each record picks its pack (spec 04): one CSV with
//! customers of several countries needs no source per country.

mod common;

use std::fs;

use common::*;
use tempfile::TempDir;

const DOMAIN: &str = "\
name: customers
prefix: cus
attributes:
  - { name: legal_name, type: company_name }
  - { name: phone, type: phone }
  - { name: country, type: code }
";

const SOURCE: &str = "\
name: crm
domain: customers
connector: { type: csv, path: data/crm.csv }
key: id
mapping:
  legal_name: nombre
  phone: telefono
  country: pais
";

const DATA: &str = "\
id,nombre,telefono,pais
1,Ferretería Lunaverde SL,600 000 001,España
2,Lunaverde Hardware Inc,(212) 555-0100,Estados Unidos
3,Lunaverde Hardware Inc,212-555-0101,USA
4,Quincaillerie Lunevert,01 23 45 67 89,Francia
5,Ferretería Sin País SL,600 000 002,
6,Narnia Trading,600 000 003,Narnia
";

fn project() -> TempDir {
    let dir = TempDir::new().unwrap();
    ok(&["init", "p", "--pack", "es", "--pack", "us"], dir.path());
    let root = dir.path().join("p");
    fs::write(root.join("domains/customers.yaml"), DOMAIN).unwrap();
    // Its own rules replace the starter rules of init.
    fs::remove_file(root.join("rules/customers.yaml")).unwrap();
    fs::write(root.join("sources/crm.yaml"), SOURCE).unwrap();
    fs::create_dir_all(root.join("data")).unwrap();
    fs::write(root.join("data/crm.csv"), DATA).unwrap();
    dir
}

#[test]
fn each_record_is_normalized_by_the_pack_of_its_country() {
    let dir = project();
    let summary = json(&["run", "customers", "--project", "p"], dir.path());
    let records: serde_json::Value = serde_json::from_str(&ok(
        &["export", "customers", "--project", "p", "--format", "json"],
        dir.path(),
    ))
    .unwrap();
    let text = records.to_string();
    // Spain first in fita.yaml, so a record without country is Spanish; the
    // US numbers only read as phones with the us pack, chosen by country.
    assert!(text.contains("+34600000001"), "{text}");
    assert!(text.contains("+12125550100"), "{text}");
    assert!(text.contains("+12125550101"), "{text}");
    assert!(text.contains("+34600000002"), "{text}");
    // The country is written as its ISO code.
    for code in ["\"ES\"", "\"US\"", "\"FR\""] {
        assert!(text.contains(code), "{code} in {text}");
    }
    let warnings = &summary["warnings_by_code"];
    assert_eq!(warnings["W_FOREIGN_COUNTRY"], 1, "{summary}");
    assert_eq!(warnings["W_UNKNOWN_COUNTRY"], 1, "{summary}");
}
