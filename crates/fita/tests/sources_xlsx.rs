//! A source in a workbook: the demo's billing file as an `.xlsx` whose
//! postcodes were saved as numbers, so `08001` is `8001` (spec 05 §2).

mod common;

use std::path::Path;

use common::*;
use tempfile::TempDir;

/// Writes the rows of a `;` CSV to an `.xlsx`, numbers as numbers.
fn csv_to_xlsx(csv: &Path, xlsx: &Path) {
    let text = std::fs::read_to_string(csv).unwrap();
    let mut book = rust_xlsxwriter::Workbook::new();
    let sheet = book.add_worksheet();
    sheet.set_name("Facturación").unwrap();
    for (row, line) in text.lines().enumerate() {
        for (column, value) in line.split(';').enumerate() {
            let (row, column) = (row as u32, column as u16);
            match value.parse::<f64>() {
                Ok(number) if row > 0 => sheet.write_number(row, column, number).unwrap(),
                _ => sheet.write_string(row, column, value).unwrap(),
            };
        }
    }
    book.save(xlsx).unwrap();
}

#[test]
fn a_workbook_source_with_padded_postcodes_runs_like_the_csv() {
    let dir = TempDir::new().unwrap();
    ok(&["init", "p", "--demo"], dir.path());
    let project = dir.path().join("p");
    let from_csv = json(&["run", "customers", "--project", "p"], dir.path());

    csv_to_xlsx(
        &project.join("data/billing.csv"),
        &project.join("data/billing.xlsx"),
    );
    let source = std::fs::read_to_string(project.join("sources/billing.yaml"))
        .unwrap()
        .replace("type: csv", "type: xlsx")
        .replace("path: data/billing.csv", "path: data/billing.xlsx")
        .replace("  separator: \";\"\n", "");
    std::fs::write(project.join("sources/billing.yaml"), source).unwrap();
    let domain = std::fs::read_to_string(project.join("domains/customers.yaml"))
        .unwrap()
        .replace(
            "{ name: postcode, type: code }",
            "{ name: postcode, type: code, pad: 5 }",
        );
    std::fs::write(project.join("domains/customers.yaml"), domain).unwrap();

    let from_xlsx = json(&["run", "customers", "--project", "p"], dir.path());
    assert_eq!(from_xlsx["source_records"], from_csv["source_records"]);
    assert_eq!(from_xlsx["master_records"], from_csv["master_records"]);
    let csv = ok(
        &["export", "customers", "--project", "p", "--format", "csv"],
        dir.path(),
    );
    assert!(csv.contains(",08001,"), "{csv}");
    assert!(!csv.contains(",8001,"), "{csv}");
}
