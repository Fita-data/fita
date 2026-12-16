//! `diagnose` on a small suppliers project made by hand to trigger each
//! check. Every value is made up.

mod common;

use common::*;
use fita_engine::diagnose::{self, DiagnoseOptions, Diagnosis, Severity};
use fita_store::MemoryStore;

const DOMAIN: &str = "\
name: suppliers
prefix: sup
attributes:
  - { name: tax_id, type: tax_id }
  - { name: name, type: company_name }
  - { name: iban, type: iban }
  - { name: phone, type: phone, personal: true }
";

const SOURCE: &str = "\
name: erp
domain: suppliers
connector: { type: csv, path: erp.csv }
key: id
mapping: { tax_id: cif, name: nombre, iban: iban, phone: telefono }
";

/// 1 and 2: same name, different valid tax ids, same bank account.
/// 3: filler tax id. 4 to 8: one tax id in five companies. 9: wrong check
/// letter. Phones mostly empty.
const CSV: &str = "\
id,cif,nombre,iban,telefono
1,B82135765,Suministros Inventados,ES7921000813610123456789,
2,B00001008,Suministros Inventados,ES7921000813610123456789,
3,B00000000,Talleres Imaginarios,,
4,A58818501,Uno Ficticio,,
5,A58818501,Dos Ficticio,,
6,A58818501,Tres Ficticio,,
7,A58818501,Cuatro Ficticio,,
8,A58818501,Cinco Ficticio,,
9,B82135766,Errores Inventados,,612345678
";

const RULES: &str = "\
domain: suppliers
rules:
  - name: same_name
    when: [equal(name)]
    confidence: 0.9
  - name: same_phone
    when: [equal(phone)]
    action: review
";

fn diagnosis(options: DiagnoseOptions) -> Diagnosis {
    let dir = write_project(CSV, RULES);
    write(dir.path(), "domains/suppliers.yaml", DOMAIN);
    write(dir.path(), "sources/erp.yaml", SOURCE);
    let mut store = MemoryStore::default();
    run(dir.path(), &mut store);
    let project = fita_config::load(dir.path()).unwrap();
    let loaded = diagnose::load(&project, "suppliers", &store).unwrap();
    let domain = project.domain("suppliers").unwrap();
    diagnose::diagnose(&loaded.input(&project, domain), &options)
}

#[test]
fn the_summary_counts_records_golden_records_and_duplication() {
    let diagnosis = diagnosis(DiagnoseOptions::default());
    assert_eq!(diagnosis.summary.records, 9);
    assert_eq!(diagnosis.summary.golden_records, 8);
    assert!((diagnosis.summary.duplication_pct - 100.0 / 9.0).abs() < 1e-9);
    assert_eq!(
        diagnosis.headline,
        "Your 1 source holds 9 records for 8 distinct suppliers: 11 % are duplicates. \
         2 records share a bank account with a different company."
    );
    assert_eq!(diagnosis.sources, ["erp"]);
    assert_eq!(diagnosis.run, 1);
    assert!(!diagnosis.rules_changed);
}

#[test]
fn findings_come_most_severe_first() {
    let diagnosis = diagnosis(DiagnoseOptions::default());
    let codes: Vec<(&str, Severity)> = diagnosis
        .findings
        .iter()
        .map(|finding| (finding.code, finding.severity))
        .collect();
    assert_eq!(
        codes,
        [
            ("D_CONFLICTS", Severity::Critical),
            ("D_PLACEHOLDER_TAX_ID", Severity::Critical),
            ("D_SHARED_IDENTIFIER", Severity::Critical),
            ("D_EMPTY_FIELDS", Severity::Warning),
            ("D_INVALID_TAX_ID", Severity::Warning),
            ("D_DUPLICATES", Severity::Info),
            ("D_FORMAT_ISSUES", Severity::Info),
        ]
    );
    assert_eq!(diagnosis.summary.critical, 3);
    assert_eq!(diagnosis.summary.warnings, 2);
}

#[test]
fn each_finding_names_the_records() {
    let diagnosis = diagnosis(DiagnoseOptions::default());
    let shared = diagnosis.finding("D_SHARED_IDENTIFIER").unwrap();
    assert_eq!(shared.count, 1);
    assert_eq!(shared.examples[0].subject, "ES7921000813610123456789");
    assert_eq!(shared.examples[0].records, ["erp/1", "erp/2"]);
    assert!(shared.examples[0]
        .detail
        .starts_with("bank account of 2 tax ids"));

    let conflicts = diagnosis.finding("D_CONFLICTS").unwrap();
    assert_eq!(
        conflicts.examples[0].detail,
        "tax_id: B00001008 ≠ B82135765"
    );

    let placeholder = diagnosis.finding("D_PLACEHOLDER_TAX_ID").unwrap();
    let subjects: Vec<&str> = placeholder
        .examples
        .iter()
        .map(|example| example.subject.as_str())
        .collect();
    assert_eq!(subjects, ["A58818501", "B00000000"]);
    assert_eq!(placeholder.affected_records, 6);

    let invalid = diagnosis.finding("D_INVALID_TAX_ID").unwrap();
    assert_eq!(invalid.count, 1);
    assert_eq!(invalid.examples[0].records, ["erp/9"]);
    assert!(invalid.examples[0].subject.starts_with("erp: W_"));

    let empty = diagnosis.finding("D_EMPTY_FIELDS").unwrap();
    assert_eq!(empty.examples[0].subject, "erp.phone");

    let duplicates = diagnosis.finding("D_DUPLICATES").unwrap();
    assert_eq!(duplicates.examples[0].detail, "2 records of erp");
}

#[test]
fn quality_overlap_and_sizes() {
    let diagnosis = diagnosis(DiagnoseOptions::default());
    let phone = diagnosis
        .quality
        .iter()
        .find(|row| row.attribute == "phone")
        .unwrap();
    assert_eq!((phone.records, phone.empty), (9, 8));
    assert!(phone.in_rules);
    let tax_id = diagnosis
        .quality
        .iter()
        .find(|row| row.attribute == "tax_id")
        .unwrap();
    assert!(tax_id.checked);
    assert_eq!(tax_id.valid, 7);
    assert_eq!(diagnosis.overlap.matrix, [[8]]);
    assert_eq!(diagnosis.overlap.by_source_count, [8]);
    let sizes: Vec<(u64, u64)> = diagnosis
        .sizes
        .iter()
        .map(|size| (size.members, size.golden_records))
        .collect();
    assert_eq!(sizes, [(1, 7), (2, 1)]);
}

#[test]
fn masking_hides_personal_values_and_keeps_the_end_of_shared_ids() {
    let diagnosis = diagnosis(DiagnoseOptions {
        top: 20,
        mask_personal: true,
    });
    assert!(diagnosis.masked);
    let shared = diagnosis.finding("D_SHARED_IDENTIFIER").unwrap();
    assert_eq!(shared.examples[0].subject, "***6789");
    let json = serde_json::to_string(&diagnosis).unwrap();
    assert!(!json.contains("612345678"), "{json}");
}

#[test]
fn top_limits_the_examples() {
    let diagnosis = diagnosis(DiagnoseOptions {
        top: 1,
        mask_personal: false,
    });
    assert!(diagnosis
        .findings
        .iter()
        .all(|finding| finding.examples.len() <= 1));
    assert_eq!(diagnosis.finding("D_PLACEHOLDER_TAX_ID").unwrap().count, 2);
}
