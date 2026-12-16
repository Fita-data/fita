//! Reading CSV sources: mapping columns, encodings, dates and the errors
//! that name the file, line and column.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use fita_connect::{read_csv, ConnectError, CsvOptions};
use fita_core::RecordKey;
use jiff::Timestamp;
use tempfile::TempDir;

fn write(dir: &TempDir, content: &[u8]) -> PathBuf {
    let path = dir.path().join("source.csv");
    fs::write(&path, content).unwrap();
    path
}

fn options(path: PathBuf, separator: u8) -> CsvOptions {
    CsvOptions {
        path,
        separator,
        key_column: "id".into(),
        modified_at_column: None,
        mapping: BTreeMap::from([
            ("legal_name".to_string(), "name".to_string()),
            ("tax_id".to_string(), "nif".to_string()),
        ]),
    }
}

#[test]
fn reads_and_maps_columns() {
    let dir = TempDir::new().unwrap();
    let path = write(
        &dir,
        "id;name;nif;ignored\n1;Ferretería Inventada SL;B00000001;x\n2;\"Uno; Dos SA\";;y\n"
            .as_bytes(),
    );
    let records = read_csv("billing", &options(path, b';')).unwrap();

    assert_eq!(records.len(), 2);
    assert_eq!(records[0].key, RecordKey::new("billing", "1"));
    assert_eq!(records[0].values["legal_name"], "Ferretería Inventada SL");
    assert_eq!(records[0].values["tax_id"], "B00000001");
    assert!(!records[0].values.contains_key("ignored"));
    assert_eq!(records[1].values["legal_name"], "Uno; Dos SA");
    assert_eq!(records[1].values["tax_id"], "");
    assert_eq!(records[0].modified_at, None);
}

#[test]
fn handles_a_utf8_bom() {
    let dir = TempDir::new().unwrap();
    let path = write(&dir, "\u{feff}id,name,nif\n1,Ana,X\n".as_bytes());
    let records = read_csv("crm", &options(path, b',')).unwrap();
    assert_eq!(records[0].key.id, "1");
}

#[test]
fn reads_modification_dates() {
    let dir = TempDir::new().unwrap();
    let path = write(
        &dir,
        b"id,name,nif,updated\n1,a,b,2026-03-01T10:00:00+01:00\n2,a,b,2026-03-01 09:30:00\n3,a,b,2026-03-02\n4,a,b,\n",
    );
    let mut opts = options(path, b',');
    opts.modified_at_column = Some("updated".into());
    let records = read_csv("crm", &opts).unwrap();
    let dates: Vec<_> = records.iter().map(|record| record.modified_at).collect();
    assert_eq!(
        dates,
        vec![
            Some("2026-03-01T09:00:00Z".parse::<Timestamp>().unwrap()),
            Some("2026-03-01T09:30:00Z".parse::<Timestamp>().unwrap()),
            Some("2026-03-02T00:00:00Z".parse::<Timestamp>().unwrap()),
            None,
        ]
    );
}

#[test]
fn rejects_bad_dates_with_the_line() {
    let dir = TempDir::new().unwrap();
    let path = write(
        &dir,
        b"id,name,nif,updated\n1,a,b,2026-01-01\n2,a,b,yesterday\n",
    );
    let mut opts = options(path, b',');
    opts.modified_at_column = Some("updated".into());
    let error = read_csv("crm", &opts).unwrap_err();
    assert!(
        matches!(error, ConnectError::Format { line: 3, .. }),
        "{error}"
    );
}

#[test]
fn reports_missing_columns() {
    let dir = TempDir::new().unwrap();
    let path = write(&dir, b"id,name\n1,a\n");
    let error = read_csv("crm", &options(path, b',')).unwrap_err();
    assert!(
        matches!(&error, ConnectError::MissingColumn { column, .. } if column == "nif"),
        "{error}"
    );
}

#[test]
fn rejects_empty_and_repeated_ids() {
    let dir = TempDir::new().unwrap();
    let path = write(&dir, b"id,name,nif\n1,a,b\n 1 ,c,d\n");
    let error = read_csv("crm", &options(path, b',')).unwrap_err();
    assert!(error.to_string().contains("repeated record id"), "{error}");

    let path = write(&dir, b"id,name,nif\n ,a,b\n");
    let error = read_csv("crm", &options(path, b',')).unwrap_err();
    assert!(
        error.to_string().contains("empty value in key column"),
        "{error}"
    );
}

#[test]
fn fills_short_rows_and_rejects_rows_with_extra_values() {
    let dir = TempDir::new().unwrap();
    let path = write(&dir, b"id,name,nif\n1,a\n");
    let records = read_csv("crm", &options(path, b',')).unwrap();
    assert_eq!(records[0].values["tax_id"], "");

    let path = write(&dir, b"id,name,nif\n1,a,b,c\n");
    let error = read_csv("crm", &options(path, b',')).unwrap_err();
    assert!(
        matches!(error, ConnectError::Format { line: 2, .. }),
        "{error}"
    );
}

#[test]
fn reads_latin1_files_exported_from_excel() {
    let dir = TempDir::new().unwrap();
    let path = write(&dir, b"id,name,nif\n1,Ferreter\xeda,b\n");
    let records = read_csv("crm", &options(path, b',')).unwrap();
    assert_eq!(records[0].values["legal_name"], "Ferretería");
}

#[test]
fn reports_missing_files() {
    let dir = TempDir::new().unwrap();
    let error = read_csv("crm", &options(dir.path().join("nope.csv"), b',')).unwrap_err();
    assert!(matches!(error, ConnectError::Io { .. }));
}
