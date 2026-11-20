//! Helpers shared by the test files of this crate: a valid project written
//! to a temporary folder, and ways to load it.

#![allow(dead_code)]

use std::fs;

use fita_config::{load, LoadError, Project};
use tempfile::TempDir;

pub const SETTINGS: &str = "name: demo\npacks: [es@0.1]\n";

pub const CUSTOMERS: &str = "\
name: customers
prefix: cus
attributes:
  - { name: tax_id, type: tax_id }
  - { name: legal_name, type: company_name }
  - { name: email, type: email, personal: true }
  - { name: postcode, type: code }
";

pub const BILLING: &str = "\
name: billing
domain: customers
connector:
  type: csv
  path: data/billing.csv
  separator: ';'
key: id
modified_at: updated
mapping:
  tax_id: nif
  legal_name: name
";

pub const CRM: &str = "\
name: crm
domain: customers
connector: { type: csv, path: data/crm.csv }
key: crm_id
mapping:
  email: mail
";

pub const RULES: &str = "\
domain: customers
version: 3
rules:
  - name: same_tax_id_and_postcode
    when: [equal(tax_id), valid(tax_id), equal(postcode)]
    confidence: 0.95
  - name: same_email
    when: [equal(email)]
    confidence: 0.9
survivorship:
  tax_id: [source(billing), most_recent]
  email: [source(crm, billing)]
";

/// A project folder with `files`, after the files of every bundled pack, as
/// `fita init` writes them, so a project can list them.
pub fn project(files: &[(&str, &str)]) -> TempDir {
    let dir = TempDir::new().unwrap();
    let bundled = fita_config::bundled_packs();
    let bundled = bundled.iter().flat_map(|pack| {
        pack.files
            .iter()
            .map(|(path, content)| (path.as_str(), *content))
    });
    for (path, content) in bundled.chain(files.iter().copied()) {
        let full = dir.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, content).unwrap();
    }
    dir
}

pub fn valid_files() -> Vec<(&'static str, &'static str)> {
    vec![
        ("fita.yaml", SETTINGS),
        ("domains/customers.yaml", CUSTOMERS),
        ("sources/billing.yaml", BILLING),
        ("sources/crm.yml", CRM),
        ("rules/customers.yaml", RULES),
    ]
}

/// Valid files with one of them replaced.
pub fn with(path: &'static str, content: &'static str) -> Vec<(&'static str, &'static str)> {
    let mut files = valid_files();
    files.retain(|(p, _)| *p != path);
    files.push((path, content));
    files
}

pub fn load_ok(files: &[(&str, &str)]) -> Project {
    let dir = project(files);
    load(dir.path()).unwrap_or_else(|error| panic!("{error}"))
}

/// Loads a project that must fail and returns its errors as text.
pub fn load_errors(files: &[(&str, &str)]) -> Vec<String> {
    let dir = project(files);
    match load(dir.path()) {
        Err(LoadError::Invalid { errors, .. }) => errors.iter().map(ToString::to_string).collect(),
        other => panic!("expected validation errors, got {other:?}"),
    }
}

pub fn assert_has(messages: &[String], expected: &str) {
    assert!(
        messages.iter().any(|m| m.contains(expected)),
        "no message contains {expected:?}: {messages:#?}"
    );
}
