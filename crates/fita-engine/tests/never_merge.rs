//! never_merge rules, end to end: CSV, normalization, matching and golden
//! records. Synthetic data only.

use std::fs;

use fita_core::{RecordKey, Store};
use fita_store::MemoryStore;
use tempfile::TempDir;

use fita_engine::run_with_store;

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
/// Three suppliers with the same name: two with different tax ids, one
/// without a tax id.
const CSV: &str = "\
id,cif,nombre
1,B00000001,Suministros Inventados
2,B00000002,Suministros Inventados
3,,Suministros Inventados
";

fn run(rules: &str) -> (fita_engine::RunSummary, Vec<Vec<RecordKey>>) {
    let (summary, members, _) = run_csv(CSV, rules);
    (summary, members)
}

/// Runs `rules` on `csv` and returns the summary, the members of each
/// golden record and the normalized records.
fn run_csv(
    csv: &'static str,
    rules: &str,
) -> (
    fita_engine::RunSummary,
    Vec<Vec<RecordKey>>,
    Vec<fita_core::NormalizedRecord>,
) {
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
        let full = dir.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, content).unwrap();
    }
    let project = fita_config::load(dir.path()).unwrap();
    let mut store = MemoryStore::new();
    let summary = run_with_store(&project, "suppliers", &mut store).unwrap();
    let members = store
        .master_records("suppliers")
        .unwrap()
        .into_iter()
        .map(|master| master.members)
        .collect();
    let normalized = store.normalized_records("suppliers").unwrap();
    (summary, members, normalized)
}

fn erp(ids: &[&str]) -> Vec<RecordKey> {
    ids.iter().map(|id| RecordKey::new("erp", *id)).collect()
}

#[test]
fn same_name_alone_merges_everything() {
    let (summary, members) = run("\
domain: suppliers
rules:
  - name: same_name
    when: [equal(name)]
");
    assert_eq!(members, vec![erp(&["1", "2", "3"])]);
    assert!(summary.blocked_links.is_empty());
}

#[test]
fn different_tax_ids_are_never_merged_not_even_through_another_record() {
    let (summary, members) = run("\
domain: suppliers
rules:
  - name: same_name
    when: [equal(name)]
  - name: different_tax_id
    when: [different(tax_id)]
    action: never_merge
");
    // 3 has no tax id, so it may join 1; then 2 cannot join that group,
    // because 1 and 2 have different tax ids.
    assert_eq!(members, vec![erp(&["1", "3"]), erp(&["2"])]);
    assert_eq!(summary.rules, 2);
    assert_eq!(summary.links, 1);
    assert_eq!(summary.blocked_links["different_tax_id"], 2);
    assert!(summary.warnings.is_empty(), "{:?}", summary.warnings);
}

/// Tax ids from the Spain pack's golden tests: 1 and 2 are valid CIFs, 3 has
/// a wrong check digit, 4 has none.
const VALIDITY_CSV: &str = "\
id,cif,nombre
1,B82135765,Suministros Inventados
2,B00001008,Suministros Inventados
3,B82135766,Suministros Inventados
4,,Suministros Inventados
";

#[test]
fn the_pack_validator_decides_what_valid_means() {
    let (summary, members, normalized) = run_csv(
        VALIDITY_CSV,
        "\
domain: suppliers
rules:
  - name: same_name
    when: [equal(name)]
  - name: different_tax_id
    when: [different(tax_id), valid(tax_id)]
    action: never_merge
",
    );
    let valid: Vec<bool> = normalized
        .iter()
        .map(|record| record.is_valid("tax_id"))
        .collect();
    assert_eq!(valid, [true, true, false, false]);

    // 1 and 2 are valid and different: never together. 3 failed its check
    // digit, so it proves nothing and joins 1, and so does 4.
    assert_eq!(members, vec![erp(&["1", "3", "4"]), erp(&["2"])]);
    assert_eq!(summary.links, 2);
    assert_eq!(summary.links_by_rule.len(), 1);
    assert_eq!(summary.links_by_rule["same_name"], 2);
    assert_eq!(summary.blocked_links["different_tax_id"], 3);
    assert!(summary.warnings.is_empty(), "{:?}", summary.warnings);
}

#[test]
fn the_summary_says_why_a_rule_skipped_records() {
    let (summary, _, _) = run_csv(
        VALIDITY_CSV,
        "\
domain: suppliers
rules:
  - name: same_name
    when: [equal(name)]
  - name: different_tax_id
    when: [different(tax_id), valid(tax_id)]
    action: never_merge
",
    );
    // Record 3 has a wrong check digit, so different_tax_id never sees it;
    // record 4 has no tax id at all, which is not counted.
    let not_valid = &summary.not_valid_by_rule["different_tax_id"];
    assert!(not_valid.never_merge);
    let skipped = &not_valid.values["tax_id"];
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped["W_INVALID_CHECK_DIGIT"], 1);
    assert!(!summary.not_valid_by_rule.contains_key("same_name"));
}
