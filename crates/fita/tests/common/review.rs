//! A suppliers project for the review tests. A and B have the same name
//! and different refs: same_name merges them and different_ref keeps them
//! apart, a conflict. C and D have similar names: similar_name sends them to
//! review. Synthetic data only.

use std::fs;
use std::path::Path;

use serde_json::Value;
use tempfile::TempDir;

use super::ok;

const DOMAIN: &str = "\
name: suppliers
prefix: sup
attributes:
  - { name: name, type: company_name }
  - { name: ref, type: code }
";
const SOURCE: &str = "\
name: erp
domain: suppliers
connector: { type: csv, path: erp.csv }
key: id
mapping: { name: nombre, ref: ref }
";
const CSV: &str = "\
id,nombre,ref
A,Suministros Inventados,R-001
B,Suministros Inventados,R-002
C,Transportes Ficticios SL,
D,Transportes Ficticios SA,
";
pub const RULES: &str = "\
domain: suppliers
rules:
  - name: same_name
    when: [equal(name)]
    confidence: 0.9
  - name: similar_name
    when: [prefix(name, 10)]
    confidence: 0.7
    action: review
  - name: different_ref
    when: [different(ref)]
    action: never_merge
";

pub const LIST: &[&str] = &["review", "list", "suppliers", "--project", "p"];
pub const RUN: &[&str] = &["run", "suppliers", "--project", "p"];

/// The project `p`, made with `fita init`, with `rules`. Not run yet.
pub fn project_with(rules: &str) -> TempDir {
    let dir = TempDir::new().unwrap();
    ok(&["init", "p", "--pack", "es"], dir.path());
    let root = dir.path().join("p");
    fs::remove_file(root.join("domains/customers.yaml")).unwrap();
    // Its own rules replace the starter rules of init.
    fs::remove_file(root.join("rules/customers.yaml")).unwrap();
    for (path, content) in [
        ("domains/suppliers.yaml", DOMAIN),
        ("sources/erp.yaml", SOURCE),
        ("rules/suppliers.yaml", rules),
        ("erp.csv", CSV),
    ] {
        fs::write(root.join(path), content).unwrap();
    }
    dir
}

/// The project with [`RULES`], run once.
pub fn project_run() -> TempDir {
    let dir = project_with(RULES);
    ok(RUN, dir.path());
    dir
}

/// The id of the pending pair `rule` matched, from `review list` JSON.
pub fn id_of(list: &Value, rule: &str) -> String {
    list["pending"]
        .as_array()
        .unwrap()
        .iter()
        .find(|pending| pending["rule"] == rule)
        .unwrap_or_else(|| panic!("no pending pair for {rule}: {list:#}"))["id"]
        .as_str()
        .unwrap()
        .to_string()
}

/// The decisions file of the project.
pub fn decisions(dir: &Path) -> String {
    fs::read_to_string(dir.join("p/decisions/suppliers.yaml")).unwrap()
}
