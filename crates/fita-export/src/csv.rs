//! Tables as CSV: a header, then one line per row; times in RFC 3339 and
//! no value as an empty field.

use std::fs::File;
use std::path::Path;

use crate::{ExportError, Table};

/// Writes `table` to `path`.
pub fn write(path: &Path, table: &Table) -> Result<(), ExportError> {
    let failed = |message: String| ExportError::Csv {
        path: path.to_path_buf(),
        message,
    };
    let file = File::create(path).map_err(|source| ExportError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut writer = ::csv::Writer::from_writer(file);
    writer
        .write_record(table.columns.iter().map(|column| column.name.as_str()))
        .map_err(|error| failed(error.to_string()))?;
    for row in &table.rows {
        writer
            .write_record(row.iter().map(|value| value.to_text()))
            .map_err(|error| failed(error.to_string()))?;
    }
    writer.flush().map_err(|source| ExportError::Io {
        path: path.to_path_buf(),
        source,
    })
}
