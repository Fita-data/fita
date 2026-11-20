use std::collections::{BTreeMap, HashSet};
use std::fs::File;
use std::path::{Path, PathBuf};

use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use csv::{ReaderBuilder, StringRecord};
use fita_core::{RecordKey, SourceRecord};

use crate::ConnectError;

/// Date and time formats accepted in the modification column, besides RFC 3339.
/// Times without an offset are taken as UTC.
const NAIVE_DATE_TIME_FORMATS: [&str; 2] = ["%Y-%m-%d %H:%M:%S", "%Y-%m-%dT%H:%M:%S"];

/// How to read a CSV source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvOptions {
    /// Path of the file. It must be UTF-8 and have a header row.
    pub path: PathBuf,
    /// Field separator byte, such as `b','` or `b';'`.
    pub separator: u8,
    /// Column with the record id. Ids must be unique and not empty.
    pub key_column: String,
    /// Optional column with the last modification time of each record.
    /// Accepts RFC 3339, `YYYY-MM-DD HH:MM:SS` (UTC) or `YYYY-MM-DD`.
    pub modified_at_column: Option<String>,
    /// Source column for each attribute, keyed by attribute name.
    pub mapping: BTreeMap<String, String>,
}

/// Reads every record of a CSV file and maps its columns to attributes.
///
/// `source` is the source name stored in each [`RecordKey`]. Columns that are
/// not mapped are ignored. Values are kept exactly as read.
pub fn read_csv(source: &str, options: &CsvOptions) -> Result<Vec<SourceRecord>, ConnectError> {
    let path = options.path.as_path();
    let file = File::open(path).map_err(|source| ConnectError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut reader = ReaderBuilder::new()
        .delimiter(options.separator)
        .has_headers(true)
        .from_reader(file);

    let headers = reader
        .headers()
        .map_err(|error| csv_error(path, error))?
        .clone();
    let key_index = column_index(path, &headers, &options.key_column)?;
    let modified_index = match &options.modified_at_column {
        Some(column) => Some(column_index(path, &headers, column)?),
        None => None,
    };
    let mut attribute_indexes = Vec::new();
    for (attribute, column) in &options.mapping {
        attribute_indexes.push((attribute.clone(), column_index(path, &headers, column)?));
    }

    let mut records = Vec::new();
    let mut seen_ids = HashSet::new();
    for row in reader.records() {
        let row = row.map_err(|error| csv_error(path, error))?;
        let line = row.position().map_or(0, |position| position.line());
        let format_error = |message: String| ConnectError::Format {
            path: path.to_path_buf(),
            line,
            message,
        };

        let id = field(&row, key_index).trim();
        if id.is_empty() {
            return Err(format_error(format!(
                "empty value in key column {:?}",
                options.key_column
            )));
        }
        if !seen_ids.insert(id.to_string()) {
            return Err(format_error(format!("repeated record id {id:?}")));
        }

        let modified_at = match modified_index {
            Some(index) => parse_modified_at(field(&row, index)).map_err(format_error)?,
            None => None,
        };

        let mut values = BTreeMap::new();
        for (attribute, index) in &attribute_indexes {
            values.insert(attribute.clone(), field(&row, *index).to_string());
        }
        records.push(SourceRecord {
            key: RecordKey::new(source, id),
            values,
            modified_at,
        });
    }
    Ok(records)
}

fn column_index(path: &Path, headers: &StringRecord, column: &str) -> Result<usize, ConnectError> {
    headers
        .iter()
        .position(|header| header.trim() == column)
        .ok_or_else(|| ConnectError::MissingColumn {
            path: path.to_path_buf(),
            column: column.to_string(),
        })
}

/// Returns a field of a row. The reader rejects rows with a different number
/// of fields than the header, so every index found in the header exists.
fn field(row: &StringRecord, index: usize) -> &str {
    row.get(index).unwrap_or_default()
}

fn csv_error(path: &Path, error: csv::Error) -> ConnectError {
    let line = error.position().map_or(0, |position| position.line());
    let message = match error.kind() {
        csv::ErrorKind::Utf8 { .. } => "the file is not valid UTF-8".to_string(),
        _ => error.to_string(),
    };
    match error.into_kind() {
        csv::ErrorKind::Io(source) => ConnectError::Io {
            path: path.to_path_buf(),
            source,
        },
        _ => ConnectError::Format {
            path: path.to_path_buf(),
            line,
            message,
        },
    }
}

/// Parses the modification column. An empty value means no date.
fn parse_modified_at(text: &str) -> Result<Option<DateTime<Utc>>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if let Ok(date_time) = DateTime::parse_from_rfc3339(text) {
        return Ok(Some(date_time.with_timezone(&Utc)));
    }
    for format in NAIVE_DATE_TIME_FORMATS {
        if let Ok(date_time) = NaiveDateTime::parse_from_str(text, format) {
            return Ok(Some(date_time.and_utc()));
        }
    }
    if let Ok(date) = NaiveDate::parse_from_str(text, "%Y-%m-%d") {
        return Ok(Some(date.and_time(chrono::NaiveTime::MIN).and_utc()));
    }
    Err(format!("cannot read modification date {text:?}"))
}
