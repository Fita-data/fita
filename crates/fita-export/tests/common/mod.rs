//! Reading exported files back, and made-up golden records to export.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs::File;
use std::path::Path;

use arrow_array::{Array, Int64Array, RecordBatch, StringArray, TimestampMicrosecondArray};
use calamine::{open_workbook, Data, Reader, Xlsx};
use fita_core::{ChosenValue, MasterId, MasterRecord, MatchLink, RecordKey, Strategy};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;

/// The rows of a Parquet file, every value as text: empty for no value,
/// times as microseconds.
pub fn read_parquet(path: &Path) -> (Vec<String>, Vec<Vec<String>>) {
    let reader = ParquetRecordBatchReaderBuilder::try_new(File::open(path).unwrap())
        .unwrap()
        .build()
        .unwrap();
    let batches: Vec<RecordBatch> = reader.map(Result::unwrap).collect();
    let schema = batches[0].schema();
    let names = schema.fields().iter().map(|f| f.name().clone()).collect();
    let mut rows = Vec::new();
    for batch in &batches {
        for row in 0..batch.num_rows() {
            rows.push(
                batch
                    .columns()
                    .iter()
                    .map(|column| text(column.as_ref(), row))
                    .collect(),
            );
        }
    }
    (names, rows)
}

fn text(column: &dyn Array, row: usize) -> String {
    if column.is_null(row) {
        return String::new();
    }
    let any = column.as_any();
    if let Some(strings) = any.downcast_ref::<StringArray>() {
        strings.value(row).to_string()
    } else if let Some(numbers) = any.downcast_ref::<Int64Array>() {
        numbers.value(row).to_string()
    } else if let Some(times) = any.downcast_ref::<TimestampMicrosecondArray>() {
        times.value(row).to_string()
    } else if let Some(numbers) = any.downcast_ref::<arrow_array::Float64Array>() {
        numbers.value(row).to_string()
    } else {
        panic!("unexpected column type {:?}", column.data_type())
    }
}

/// The sheets of an xlsx file, by name, each as rows of text.
pub fn read_xlsx(path: &Path) -> BTreeMap<String, Vec<Vec<String>>> {
    let mut workbook: Xlsx<_> = open_workbook(path).unwrap();
    let mut sheets = BTreeMap::new();
    for name in workbook.sheet_names() {
        let range = workbook.worksheet_range(&name).unwrap();
        let rows = range
            .rows()
            .map(|row| {
                row.iter()
                    .map(|cell| match cell {
                        Data::Empty => String::new(),
                        Data::Float(number) => number.to_string(),
                        other => other.to_string(),
                    })
                    .collect()
            })
            .collect();
        sheets.insert(name, rows);
    }
    sheets
}

fn key(source: &str, id: &str) -> RecordKey {
    RecordKey::new(source, id)
}

fn chosen(value: &str, record: RecordKey, strategy: Strategy) -> ChosenValue {
    ChosenValue {
        value: value.into(),
        record,
        strategy,
    }
}

/// Two golden records: one of two records joined by `same_tax_id`, one of
/// a single record without email.
pub fn masters() -> Vec<MasterRecord> {
    let first = MasterRecord {
        id: MasterId::new("cus", 1).unwrap(),
        domain: "customers".into(),
        members: vec![key("billing", "1"), key("crm", "C-7")],
        links: vec![MatchLink {
            left: key("billing", "1"),
            right: key("crm", "C-7"),
            rule: "same_tax_id".into(),
            confidence: 1.0,
        }],
        values: BTreeMap::from([
            (
                "tax_id".to_string(),
                chosen(
                    "B00000017",
                    key("billing", "1"),
                    Strategy::Source(vec!["billing".into()]),
                ),
            ),
            (
                "email".to_string(),
                chosen(
                    "ventas@nubarron.example",
                    key("crm", "C-7"),
                    Strategy::MostRecent,
                ),
            ),
            (
                "email.domain".to_string(),
                chosen("nubarron.example", key("crm", "C-7"), Strategy::MostRecent),
            ),
        ]),
    };
    let second = MasterRecord {
        id: MasterId::new("cus", 2).unwrap(),
        domain: "customers".into(),
        members: vec![key("crm", "C-9")],
        links: Vec::new(),
        values: BTreeMap::from([(
            "tax_id".to_string(),
            chosen("A00000024", key("crm", "C-9"), Strategy::FirstNonEmpty),
        )]),
    };
    vec![first, second]
}
