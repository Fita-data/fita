//! `fita export` to jsonl, parquet, xlsx and dbt (spec 03 §7), on the
//! demo, whose data is synthetic. The files are read back.

mod common;

use std::fs::{self, File};
use std::path::Path;

use arrow_array::{Array, Int64Array, RecordBatch, StringArray};
use calamine::{open_workbook, Data, Reader, Xlsx};
use common::*;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use tempfile::TempDir;

fn demo() -> (TempDir, std::path::PathBuf) {
    let dir = TempDir::new().unwrap();
    ok(&["init", "p", "--demo"], dir.path());
    let project = dir.path().join("p");
    ok(&["run", "customers"], &project);
    (dir, project)
}

fn batches(path: &Path) -> Vec<RecordBatch> {
    ParquetRecordBatchReaderBuilder::try_new(File::open(path).unwrap())
        .unwrap()
        .build()
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

fn column_names(batch: &RecordBatch) -> Vec<String> {
    batch
        .schema()
        .fields()
        .iter()
        .map(|field| field.name().clone())
        .collect()
}

fn strings<'b>(batch: &'b RecordBatch, name: &str) -> &'b StringArray {
    batch
        .column_by_name(name)
        .unwrap()
        .as_any()
        .downcast_ref::<StringArray>()
        .unwrap()
}

fn sheet(path: &Path, name: &str) -> Vec<Vec<String>> {
    let mut workbook: Xlsx<_> = open_workbook(path).unwrap();
    workbook
        .worksheet_range(name)
        .unwrap()
        .rows()
        .map(|row| {
            row.iter()
                .map(|cell| match cell {
                    Data::Empty => String::new(),
                    other => other.to_string(),
                })
                .collect()
        })
        .collect()
}

#[test]
fn jsonl_has_one_golden_record_per_line_like_json() {
    let (_dir, project) = demo();
    let lines = ok(&["export", "customers", "--format", "jsonl"], &project);
    let json: serde_json::Value =
        serde_json::from_str(&ok(&["export", "customers", "--format", "json"], &project)).unwrap();
    let lines: Vec<serde_json::Value> = lines
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines.len(), 40);
    assert_eq!(serde_json::Value::Array(lines), json);
}

#[test]
fn parquet_has_every_attribute_and_the_files_asked_for() {
    let (_dir, project) = demo();
    let out = project.join("golden.parquet");
    let text = ok(
        &[
            "export",
            "customers",
            "--format",
            "parquet",
            "--out",
            out.to_str().unwrap(),
            "--include",
            "members",
        ],
        &project,
    );
    assert!(text.contains("golden.members.parquet"), "{text}");
    let golden = batches(&out);
    let names = column_names(&golden[0]);
    assert_eq!(names.first().unwrap(), "master_id");
    assert_eq!(names.last().unwrap(), "member_count");
    assert!(names.contains(&"legal_name.core".to_string()), "{names:?}");
    let rows: usize = golden.iter().map(RecordBatch::num_rows).sum();
    assert_eq!(rows, 40);
    let counts = golden[0]
        .column_by_name("member_count")
        .unwrap()
        .as_any()
        .downcast_ref::<Int64Array>()
        .unwrap();
    let members: i64 = counts.iter().flatten().sum();
    assert_eq!(members, 55);

    let members = batches(&project.join("golden.members.parquet"));
    assert_eq!(
        column_names(&members[0]),
        ["master_id", "source", "source_id"]
    );
    assert_eq!(members.iter().map(RecordBatch::num_rows).sum::<usize>(), 55);
    assert!(!project.join("golden.links.parquet").exists());
}

#[test]
fn xlsx_has_golden_members_review_and_about_sheets_masked_when_asked() {
    let (_dir, project) = demo();
    let rules = project.join("rules/customers.yaml");
    let text = fs::read_to_string(&rules).unwrap();
    fs::write(
        &rules,
        text.replace(
            "survivorship:",
            "  - name: same_city\n    when: [equal(city)]\n    action: review\nsurvivorship:",
        ),
    )
    .unwrap();
    ok(&["run", "customers"], &project);
    let out = project.join("customers.xlsx");
    ok(
        &[
            "export",
            "customers",
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--mask-personal",
        ],
        &project,
    );
    let workbook: Xlsx<_> = open_workbook(&out).unwrap();
    assert_eq!(
        workbook.sheet_names(),
        ["golden", "members", "review", "about"]
    );
    drop(workbook);

    let golden = sheet(&out, "golden");
    let email = golden[0].iter().position(|name| name == "email").unwrap();
    let emails: Vec<&String> = golden[1..]
        .iter()
        .map(|row| &row[email])
        .filter(|value| !value.is_empty())
        .collect();
    assert!(!emails.is_empty());
    assert!(
        emails.iter().all(|value| value.contains("***")),
        "{emails:?}"
    );
    let members = sheet(&out, "members");
    assert_eq!(
        members[0],
        ["master_id", "source", "source_id", "rule", "confidence"]
    );
    assert_eq!(members.len(), 56);
    let review = sheet(&out, "review");
    assert!(review.len() > 1);
    let left_email = review[0]
        .iter()
        .position(|name| name == "left.email")
        .unwrap();
    let email = review[1..]
        .iter()
        .map(|row| &row[left_email])
        .find(|email| !email.is_empty())
        .unwrap();
    assert!(email.contains("***"), "{email}");
    let about = sheet(&out, "about");
    assert!(about.contains(&vec!["personal_values".to_string(), "masked".to_string()]));
    assert!(about.contains(&vec!["golden_records".to_string(), "40".to_string()]));
}

#[test]
fn dbt_writes_the_three_tables_with_their_columns() {
    let (_dir, project) = demo();
    let folder = project.join("fita-tables");
    ok(
        &[
            "export",
            "customers",
            "--format",
            "dbt",
            "--out",
            folder.to_str().unwrap(),
            "--csv",
        ],
        &project,
    );
    let master = batches(&folder.join("customers_master.parquet"));
    let names = column_names(&master[0]);
    assert_eq!(names.first().unwrap(), "master_id");
    assert!(names.contains(&"legal_name_core".to_string()), "{names:?}");
    assert_eq!(&names[names.len() - 2..], ["member_count", "updated_at"]);
    let crossref = batches(&folder.join("customers_crossref.parquet"));
    assert_eq!(
        column_names(&crossref[0]),
        ["source", "source_id", "master_id", "valid_from", "valid_to"]
    );
    assert_eq!(
        crossref.iter().map(RecordBatch::num_rows).sum::<usize>(),
        55
    );
    assert_eq!(crossref[0].column(3).null_count(), 0);
    assert_eq!(crossref[0].column(4).null_count(), crossref[0].num_rows());
    assert_eq!(strings(&crossref[0], "master_id").value(0), "cus_00001");
    // No id was retired: the table has no rows, only its columns.
    let redirect = ParquetRecordBatchReaderBuilder::try_new(
        File::open(folder.join("master_redirect.parquet")).unwrap(),
    )
    .unwrap();
    let names: Vec<&String> = redirect
        .schema()
        .fields()
        .iter()
        .map(|f| f.name())
        .collect();
    assert_eq!(names, ["old_master_id", "new_master_id", "redirected_at"]);
    assert!(folder.join("customers_crossref.csv").is_file());
    assert!(fs::read_to_string(folder.join("README.txt"))
        .unwrap()
        .contains("read_parquet"));
}

#[test]
fn binary_formats_need_out_and_csv_only_goes_with_dbt() {
    let (_dir, project) = demo();
    for format in ["parquet", "xlsx", "dbt"] {
        let output = fita(&["export", "customers", "--format", format], &project);
        assert_eq!(output.status.code(), Some(2), "{format}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(&format!("{format} needs --out")),
            "{stderr}"
        );
    }
    let output = fita(
        &["export", "customers", "--format", "parquet", "--out", "-"],
        &project,
    );
    assert_eq!(output.status.code(), Some(2));
    let output = fita(
        &["export", "customers", "--format", "csv", "--csv"],
        &project,
    );
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn mask_personal_works_in_csv_too() {
    let (_dir, project) = demo();
    let csv = ok(
        &["export", "customers", "--format", "csv", "--mask-personal"],
        &project,
    );
    assert!(!csv.contains("administracion@"), "{csv}");
    assert!(csv.contains("a***@"), "{csv}");
}
