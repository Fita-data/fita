//! Reading delimited text files (CSV, TSV).

use std::path::Path;

use fita_connect::{open_delimited, ConnectError, DelimitedOptions, RowReader};

/// The options of a CSV connector, as `Connector::Csv` holds them.
pub(crate) struct Csv<'a> {
    pub path: &'a Path,
    pub separator: Option<u8>,
    pub encoding: Option<&'a str>,
    pub header_row: u64,
    pub quote: Option<u8>,
}

/// Opens a delimited text file. The pack of the source is a hint to guess
/// the encoding.
pub(crate) fn open(pack: Option<&str>, csv: &Csv<'_>) -> Result<Box<dyn RowReader>, ConnectError> {
    let options = DelimitedOptions {
        path: csv.path.to_path_buf(),
        separator: csv.separator,
        encoding: csv.encoding.map(ToString::to_string),
        header_row: csv.header_row,
        quote: csv.quote,
        country_hint: pack.map(ToString::to_string),
    };
    Ok(Box::new(open_delimited(&options)?))
}
