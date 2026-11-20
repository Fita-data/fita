//! Reading CSV files.

use fita_config::{Connector, Source};
use fita_connect::{read_csv, ConnectError, CsvOptions};
use fita_core::SourceRecord;

use super::SourceReader;

/// Reads a source with a CSV connector.
pub(crate) struct CsvReader;

impl SourceReader for CsvReader {
    fn read(&self, source: &Source) -> Result<Vec<SourceRecord>, ConnectError> {
        let Connector::Csv { path, separator } = &source.connector;
        let options = CsvOptions {
            path: path.clone(),
            separator: *separator,
            key_column: source.key.clone(),
            modified_at_column: source.modified_at.clone(),
            mapping: source.mapping.clone(),
        };
        read_csv(&source.name, &options)
    }
}
