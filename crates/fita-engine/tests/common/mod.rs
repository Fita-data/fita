//! A suppliers project written to a temporary folder, and ways to run it.
//! Synthetic data only.

#![allow(dead_code)]

use std::fs;
use std::path::Path;

use fita_core::{RecordKey, Store};
use fita_engine::{run_with_store, RunSummary};
use fita_store::MemoryStore;
use tempfile::TempDir;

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

/// 1 and 2 have the same name and valid, different tax ids; 3 is another
/// company.
pub const CSV: &str = "\
id,cif,nombre
1,B82135765,Suministros Inventados
2,B00001008,Suministros Inventados
3,,Transportes Ficticios
";

/// same_name merges 1 and 2, different_tax_id keeps them apart: a conflict.
pub const CONFLICT_RULES: &str = "\
domain: suppliers
rules:
  - name: same_name
    when: [equal(name)]
    confidence: 0.9
  - name: different_tax_id
    when: [different(tax_id), valid(tax_id)]
    action: never_merge
";

/// A project with `csv` and `rules`, after the bundled packs, as `fita
/// init` writes them.
pub fn write_project(csv: &str, rules: &str) -> TempDir {
    let dir = TempDir::new().unwrap();
    let packs = fita_config::bundled_packs();
    let pack_files = packs.iter().flat_map(|pack| {
        pack.files
            .iter()
            .map(|(path, content)| (path.as_str(), *content))
    });
    let files = [
        ("fita.yaml", SETTINGS),
        ("domains/suppliers.yaml", DOMAIN),
        ("sources/erp.yaml", SOURCE),
        ("erp.csv", csv),
        ("rules/suppliers.yaml", rules),
    ];
    for (path, content) in pack_files.chain(files) {
        write(dir.path(), path, content);
    }
    dir
}

pub fn write(dir: &Path, path: &str, content: &str) {
    let full = dir.join(path);
    fs::create_dir_all(full.parent().unwrap()).unwrap();
    fs::write(full, content).unwrap();
}

/// Loads the project again, as every command does, so it sees the
/// decisions written since, and runs it.
pub fn run(dir: &Path, store: &mut MemoryStore) -> RunSummary {
    let project = fita_config::load(dir).unwrap();
    run_with_store(&project, "suppliers", store).unwrap()
}

/// The members of every golden record of the last run.
pub fn members(store: &MemoryStore) -> Vec<Vec<RecordKey>> {
    store
        .master_records("suppliers")
        .unwrap()
        .into_iter()
        .map(|master| master.members)
        .collect()
}

pub fn erp(ids: &[&str]) -> Vec<RecordKey> {
    ids.iter().map(|id| RecordKey::new("erp", *id)).collect()
}

/// `count` records in groups of three that share a tax id and a name, one
/// in three without a tax id, as `erp.csv`. Every tax id is a made-up CIF of
/// province 00.
pub fn synthetic_csv(count: usize) -> String {
    let mut csv = String::from("id,cif,nombre\n");
    for i in 0..count {
        let company = i / 3;
        let name = format!("Suministros Inventados {company}");
        // Every third record has no tax id, so names join some groups.
        let cif = if i % 3 == 2 {
            String::new()
        } else {
            cif(company)
        };
        csv.push_str(&format!("{i},{cif},{name}\n"));
    }
    csv
}

/// A made-up CIF of province 00 with its check digit.
fn cif(number: usize) -> String {
    let digits = format!("00{:05}", number % 100_000);
    let mut sum = 0;
    for (position, digit) in digits.chars().enumerate() {
        let mut value = digit.to_digit(10).unwrap();
        if position % 2 == 0 {
            value *= 2;
            value = value / 10 + value % 10;
        }
        sum += value;
    }
    format!("B{digits}{}", (10 - sum % 10) % 10)
}
