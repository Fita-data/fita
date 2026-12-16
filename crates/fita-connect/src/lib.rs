//! Connectors that read records from sources: delimited text files (CSV,
//! TSV), spreadsheets (`.xlsx`, `.xlsm`, `.xls`, `.ods`) and PostgreSQL,
//! read only, and the conversion of their rows into records.
//!
//! Every reader implements [`RowReader`] and reads row by row, so a source
//! is never held whole in memory before its rows are converted.

mod csv_source;
pub mod db;
mod decode;
mod delimited;
mod records;
mod row;
mod sheet;

pub use csv_source::{read_csv, CsvOptions};
pub use db::postgres::{open_postgres, PostgresOptions, PostgresReader, Select};
pub use decode::KNOWN_ENCODINGS;
pub use delimited::{open_delimited, DelimitedOptions, DelimitedReader};
pub use records::{
    read_records, ColumnMapping, KeyColumn, RecordOptions, RecordStream, SourceStats,
};
pub use row::{clean_columns, clean_value, Detected, Row, RowReader};
pub use sheet::{open_sheet, SheetOptions, SheetReader, SheetRef};

use std::path::PathBuf;

/// Error returned by a connector.
#[derive(Debug, thiserror::Error)]
pub enum ConnectError {
    /// The file could not be opened or read.
    #[error("cannot read {path}: {source}")]
    Io {
        /// File involved.
        path: PathBuf,
        /// Underlying error.
        source: std::io::Error,
    },
    /// A row could not be read.
    #[error("{path}, row {line}: {message}")]
    Format {
        /// File involved.
        path: PathBuf,
        /// Line where the row starts, from 1.
        line: u64,
        /// What is wrong.
        message: String,
    },
    /// A byte cannot be decoded with the encoding of the file.
    #[error("{path}, row {line}: the text is not valid {encoding}; set connector.encoding, such as encoding: windows-1252")]
    Encoding {
        /// File involved.
        path: PathBuf,
        /// Line of the byte, from 1.
        line: u64,
        /// The encoding used.
        encoding: String,
    },
    /// `connector.encoding` names an encoding fita does not read.
    #[error("unknown encoding {name:?}, use one of: {}", known.join(", "))]
    UnknownEncoding {
        /// The name given.
        name: String,
        /// The names fita accepts.
        known: Vec<String>,
    },
    /// No separator splits the rows into columns.
    #[error("{path}: could not detect the separator; set connector.separator")]
    Separator {
        /// File involved.
        path: PathBuf,
    },
    /// A configured column is not in the header row.
    #[error("{path}: column {column:?} not found{}; columns are: {}", suggestion.as_ref().map(|name| format!(", did you mean {name:?}?")).unwrap_or_default(), columns.join(", "))]
    MissingColumn {
        /// File involved.
        path: PathBuf,
        /// Column name that was expected.
        column: String,
        /// The columns there are.
        columns: Vec<String>,
        /// The closest column name, if one is close.
        suggestion: Option<String>,
    },
    /// A workbook could not be read.
    #[error("{path}: {message}")]
    Workbook {
        /// File involved.
        path: PathBuf,
        /// What is wrong.
        message: String,
    },
    /// The workbook is protected with a password.
    #[error("{path}: the workbook is encrypted; save a copy without a password")]
    Encrypted {
        /// File involved.
        path: PathBuf,
    },
    /// The sheet asked for is not in the workbook.
    #[error("{path}: there is no sheet {sheet:?}; sheets are: {}", sheets.join(", "))]
    UnknownSheet {
        /// File involved.
        path: PathBuf,
        /// The sheet asked for.
        sheet: String,
        /// The sheets of the workbook.
        sheets: Vec<String>,
    },
    /// A database could not be read. The origin never has the password.
    #[error("{origin}: {message}")]
    Database {
        /// Host and database, without user or password.
        origin: String,
        /// What went wrong.
        message: String,
    },
    /// A column of a type fita does not read.
    #[error("{origin}: column {column:?} has type {type_name}; cast it in a query: select {column}::text")]
    UnsupportedType {
        /// Host and database, without user or password.
        origin: String,
        /// The column.
        column: String,
        /// Its PostgreSQL type.
        type_name: String,
    },
}
