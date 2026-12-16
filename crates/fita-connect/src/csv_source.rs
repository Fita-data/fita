//! Reading a whole CSV file into records in one call.

use std::collections::BTreeMap;
use std::path::PathBuf;

use fita_core::SourceRecord;

use crate::delimited::{open_delimited, DelimitedOptions};
use crate::records::{read_records, ColumnMapping, KeyColumn, RecordOptions};
use crate::ConnectError;

/// How to read a CSV source with [`read_csv`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvOptions {
    /// Path of the file. Its encoding is detected; it must have a header row.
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
/// `source` is the source name stored in each [`fita_core::RecordKey`].
/// Columns that are not mapped are ignored. Values are trimmed, and a cell
/// holding only `NULL`, `N/A` or `-` is empty.
pub fn read_csv(source: &str, options: &CsvOptions) -> Result<Vec<SourceRecord>, ConnectError> {
    let mut reader = open_delimited(&DelimitedOptions {
        separator: Some(options.separator),
        ..DelimitedOptions::new(&options.path)
    })?;
    let record_options = RecordOptions {
        key: KeyColumn::Column(options.key_column.clone()),
        modified_at: options.modified_at_column.clone(),
        mapping: options
            .mapping
            .iter()
            .map(|(attribute, column)| (attribute.clone(), ColumnMapping::Column(column.clone())))
            .collect(),
        limit: None,
    };
    let (records, _) = read_records(source, &mut reader, &record_options)?;
    Ok(records)
}
