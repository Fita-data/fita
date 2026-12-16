//! What every reader gives: column names, then rows of text values.

use serde::Serialize;

use crate::ConnectError;

/// One row of a source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Where the row starts in the file (its line in a text file, its row in
    /// a sheet, its position in a query), for error messages.
    pub line: u64,
    /// Number of the row among the data rows, from 1, for `key: _row`.
    pub index: u64,
    /// One value per column, in the order of [`RowReader::columns`]. Empty
    /// cells, and cells holding only `NULL`, `N/A` or `-`, are `None`.
    pub values: Vec<Option<String>>,
}

/// What a reader found out about its source while reading it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Detected {
    /// Text encoding, by its WHATWG name, such as `UTF-8` or `windows-1252`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encoding: Option<String>,
    /// Field separator of a delimited text file, such as `;`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub separator: Option<String>,
    /// Sheet of a workbook.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
    /// Row of the column names, from 1, in a file or a sheet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header_row: Option<u64>,
    /// Empty rows that were skipped.
    pub rows_skipped: u64,
    /// Rows with fewer values than columns, filled with empty values.
    pub short_rows: u64,
    /// Cells with a spreadsheet error such as `#N/A`, read as empty.
    pub cell_errors: u64,
    /// Column names that appeared more than once, renamed `name_2`, `name_3`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub renamed_columns: Vec<String>,
    /// What the reader had to do differently from what was asked, such as
    /// reading without TLS because the server does not offer it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

/// A source read row by row, never whole.
pub trait RowReader {
    /// Column names after cleaning: trimmed, without a byte order mark,
    /// `column_<n>` for an empty one, and repeats suffixed `_2`, `_3`.
    fn columns(&self) -> &[String];
    /// The next row, or `None` at the end.
    fn next_row(&mut self) -> Result<Option<Row>, ConnectError>;
    /// What was detected so far. Counts are final once `next_row` has
    /// returned `None`.
    fn detected(&self) -> Detected;
    /// Where the rows come from, for error messages: a file path, or a
    /// database URL without its credentials.
    fn origin(&self) -> String;
}

/// Values that mean "no value" when they are the whole cell.
const EMPTY_WORDS: [&str; 5] = ["NULL", "null", "N/A", "n/a", "-"];

/// The cell as a value: trimmed, and `None` when empty or a word for empty.
pub fn clean_value(raw: &str) -> Option<String> {
    let value = raw.trim();
    if value.is_empty() || EMPTY_WORDS.contains(&value) {
        None
    } else {
        Some(value.to_string())
    }
}

/// Column names from a header row: trimmed, without a byte order mark, an
/// empty one named `column_<n>` (from 1), and repeats suffixed `_2`, `_3`.
/// Returns the names and the renamed repeats.
pub fn clean_columns<'a>(raw: impl IntoIterator<Item = &'a str>) -> (Vec<String>, Vec<String>) {
    let mut names: Vec<String> = Vec::new();
    let mut renamed = Vec::new();
    for (index, name) in raw.into_iter().enumerate() {
        let name = name.trim_start_matches('\u{feff}').trim();
        let name = if name.is_empty() {
            format!("column_{}", index + 1)
        } else {
            name.to_string()
        };
        let unique = if names.contains(&name) {
            let mut n = 2;
            while names.contains(&format!("{name}_{n}")) {
                n += 1;
            }
            let unique = format!("{name}_{n}");
            renamed.push(unique.clone());
            unique
        } else {
            name
        };
        names.push(unique);
    }
    (names, renamed)
}
