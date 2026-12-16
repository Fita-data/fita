//! Spreadsheets (`.xlsx`, `.xlsm`, `.xls`, `.ods`), read row by row.
//!
//! The workbook is read on its own thread, which sends rows through a short
//! channel: an `.xlsx` sheet streams cell by cell and is never whole in
//! memory, and the reader needs no reference into the workbook. Dropping the
//! reader stops the thread. `.xls` and `.ods` have no cell streaming in
//! calamine, so their sheet is loaded on that thread first.

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::thread;

use calamine::{open_workbook_auto, Data, DataRef, ExcelDateTime, Reader, Sheets};

use crate::row::{clean_columns, clean_value, Detected, Row, RowReader};
use crate::ConnectError;

/// Rows waiting in the channel between the workbook thread and the reader.
const CHANNEL_ROWS: usize = 1024;

/// Which sheet to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SheetRef {
    /// By name, exactly as in the workbook.
    Name(String),
    /// By position, from 1.
    Index(u64),
}

/// How to read a spreadsheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetOptions {
    /// The workbook.
    pub path: PathBuf,
    /// The sheet. `None` reads the first sheet with a value.
    pub sheet: Option<SheetRef>,
    /// Row of the column names, from 1. `None` takes the first row with at
    /// least two values.
    pub header_row: Option<u64>,
    /// Cells to read, such as `A3:K2000`. `None` reads the whole sheet.
    pub range: Option<String>,
}

impl SheetOptions {
    /// Options that read the first sheet with data, for the workbook at
    /// `path`.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            sheet: None,
            header_row: None,
            range: None,
        }
    }
}

/// A sheet read row by row.
pub struct SheetReader {
    path: PathBuf,
    columns: Vec<String>,
    rows: Receiver<Message>,
    detected: Detected,
    finished: bool,
}

/// What the workbook thread sends.
enum Message {
    /// The column names and what was detected before the first row.
    Header(Vec<String>, Detected),
    /// A data row.
    Row(Row),
    /// The end, with the final counts.
    Done(Detected),
    /// A failure; nothing follows.
    Failed(ConnectError),
}

/// Opens a workbook on its own thread and reads the header row of the sheet.
pub fn open_sheet(options: &SheetOptions) -> Result<SheetReader, ConnectError> {
    let range = options
        .range
        .as_deref()
        .map(|text| {
            parse_range(text).ok_or_else(|| ConnectError::Workbook {
                path: options.path.clone(),
                message: format!("range {text:?} must be written like A3:K2000"),
            })
        })
        .transpose()?;
    let (sender, receiver) = sync_channel(CHANNEL_ROWS);
    let thread_options = options.clone();
    thread::Builder::new()
        .name("fita-sheet".into())
        .spawn(move || {
            if let Err(error) = read_workbook(&thread_options, range, &sender) {
                let _ = sender.send(Message::Failed(error));
            }
        })
        .map_err(|source| ConnectError::Io {
            path: options.path.clone(),
            source,
        })?;
    match receiver.recv() {
        Ok(Message::Header(columns, detected)) => Ok(SheetReader {
            path: options.path.clone(),
            columns,
            rows: receiver,
            detected,
            finished: false,
        }),
        Ok(Message::Failed(error)) => Err(error),
        _ => Err(ConnectError::Workbook {
            path: options.path.clone(),
            message: "the workbook could not be read".into(),
        }),
    }
}

impl RowReader for SheetReader {
    fn columns(&self) -> &[String] {
        &self.columns
    }

    fn next_row(&mut self) -> Result<Option<Row>, ConnectError> {
        if self.finished {
            return Ok(None);
        }
        match self.rows.recv() {
            Ok(Message::Row(row)) => Ok(Some(row)),
            Ok(Message::Done(detected)) => {
                self.detected = detected;
                self.finished = true;
                Ok(None)
            }
            Ok(Message::Failed(error)) => {
                self.finished = true;
                Err(error)
            }
            Ok(Message::Header(..)) | Err(_) => {
                self.finished = true;
                Err(ConnectError::Workbook {
                    path: self.path.clone(),
                    message: "the workbook stopped before its end".into(),
                })
            }
        }
    }

    fn detected(&self) -> Detected {
        self.detected.clone()
    }

    fn origin(&self) -> String {
        self.path.display().to_string()
    }
}

/// Cells to read, from 0: first row, first column, last row, last column.
#[derive(Debug, Clone, Copy)]
struct Bounds {
    first_row: u32,
    first_column: u32,
    last_row: u32,
    last_column: u32,
}

impl Bounds {
    fn contains(&self, row: u32, column: u32) -> bool {
        (self.first_row..=self.last_row).contains(&row)
            && (self.first_column..=self.last_column).contains(&column)
    }
}

/// `A3:K2000` as bounds from 0.
fn parse_range(text: &str) -> Option<Bounds> {
    let (start, end) = text.trim().split_once(':')?;
    let (first_row, first_column) = parse_cell(start)?;
    let (last_row, last_column) = parse_cell(end)?;
    (first_row <= last_row && first_column <= last_column).then_some(Bounds {
        first_row,
        first_column,
        last_row,
        last_column,
    })
}

/// `K2000` as (row, column) from 0.
fn parse_cell(text: &str) -> Option<(u32, u32)> {
    let text = text.trim().to_ascii_uppercase();
    let split = text.find(|c: char| c.is_ascii_digit())?;
    let (letters, digits) = text.split_at(split);
    if letters.is_empty() || !letters.chars().all(|c| c.is_ascii_uppercase()) {
        return None;
    }
    let mut column: u32 = 0;
    for letter in letters.bytes() {
        column = column
            .checked_mul(26)?
            .checked_add(u32::from(letter - b'A') + 1)?;
    }
    let row: u32 = digits.parse().ok()?;
    (row >= 1).then_some((row - 1, column - 1))
}

/// A sheet as cells, row after row: from the `.xlsx` stream, or from a
/// sheet loaded whole.
trait Cells {
    /// The next cell: row and column from 0, and its value as text, or
    /// `Err(())` for a cell holding a spreadsheet error.
    fn next_cell(&mut self) -> Result<Option<(u32, u32, CellValue)>, ConnectError>;
}

/// A cell turned into text.
enum CellValue {
    Text(Option<String>),
    Error,
}

/// Streams an `.xlsx` sheet.
struct XlsxCells<'a> {
    cells: calamine::XlsxCellReader<'a, BufReader<File>>,
    path: &'a Path,
    done: bool,
}

impl Cells for XlsxCells<'_> {
    fn next_cell(&mut self) -> Result<Option<(u32, u32, CellValue)>, ConnectError> {
        if self.done {
            return Ok(None);
        }
        let cell = self
            .cells
            .next_cell()
            .map_err(|error| ConnectError::Workbook {
                path: self.path.to_path_buf(),
                message: error.to_string(),
            })?;
        self.done = cell.is_none();
        Ok(cell.map(|cell| {
            let (row, column) = cell.get_position();
            (row, column, data_ref_text(cell.get_value()))
        }))
    }
}

/// The cells of a sheet loaded whole.
struct RangeCells {
    cells: std::vec::IntoIter<(u32, u32, CellValue)>,
}

impl Cells for RangeCells {
    fn next_cell(&mut self) -> Result<Option<(u32, u32, CellValue)>, ConnectError> {
        Ok(self.cells.next())
    }
}

fn workbook_error(path: &Path, error: impl ToString) -> ConnectError {
    let message = error.to_string();
    if message.to_lowercase().contains("password") {
        return ConnectError::Encrypted {
            path: path.to_path_buf(),
        };
    }
    ConnectError::Workbook {
        path: path.to_path_buf(),
        message,
    }
}

/// Whether the file is an encrypted Office document: an `.xlsx` saved with
/// a password is a compound file, not a zip.
fn is_encrypted_ooxml(path: &Path) -> bool {
    const COMPOUND_FILE: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    let is_ooxml = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            ["xlsx", "xlsm"].contains(&extension.to_ascii_lowercase().as_str())
        });
    let mut magic = [0u8; 8];
    is_ooxml
        && File::open(path)
            .and_then(|mut file| file.read_exact(&mut magic))
            .is_ok()
        && magic == COMPOUND_FILE
}

/// Runs on the workbook thread: opens it, picks the sheet and sends its
/// rows.
fn read_workbook(
    options: &SheetOptions,
    range: Option<Bounds>,
    sender: &SyncSender<Message>,
) -> Result<(), ConnectError> {
    let path = options.path.as_path();
    if !path.is_file() {
        return Err(ConnectError::Io {
            path: path.to_path_buf(),
            source: std::io::Error::new(std::io::ErrorKind::NotFound, "no such file"),
        });
    }
    if is_encrypted_ooxml(path) {
        return Err(ConnectError::Encrypted {
            path: path.to_path_buf(),
        });
    }
    let mut workbook = open_workbook_auto(path).map_err(|error| workbook_error(path, error))?;
    let names = workbook.sheet_names();
    let sheet = match &options.sheet {
        Some(wanted) => pick_sheet(path, &names, wanted)?,
        None => first_sheet_with_data(&mut workbook, path, &names)?,
    };
    match &mut workbook {
        Sheets::Xlsx(xlsx) => {
            let cells = xlsx
                .worksheet_cells_reader(&sheet)
                .map_err(|error| workbook_error(path, error))?;
            let mut cells = XlsxCells {
                cells,
                path,
                done: false,
            };
            send_rows(&mut cells, &sheet, options, range, sender)
        }
        other => {
            let loaded = other
                .worksheet_range(&sheet)
                .map_err(|error| workbook_error(path, error))?;
            let mut cells = RangeCells {
                cells: range_cells(&loaded).into_iter(),
            };
            send_rows(&mut cells, &sheet, options, range, sender)
        }
    }
}

/// Every cell of a loaded sheet, row after row.
fn range_cells(range: &calamine::Range<Data>) -> Vec<(u32, u32, CellValue)> {
    let Some((first_row, first_column)) = range.start() else {
        return Vec::new();
    };
    let mut cells = Vec::new();
    for (row_offset, row) in range.rows().enumerate() {
        for (column_offset, cell) in row.iter().enumerate() {
            let value = data_text(cell);
            if matches!(value, CellValue::Text(None)) {
                continue;
            }
            cells.push((
                first_row + row_offset as u32,
                first_column + column_offset as u32,
                value,
            ));
        }
    }
    cells
}

fn pick_sheet(path: &Path, names: &[String], wanted: &SheetRef) -> Result<String, ConnectError> {
    let found = match wanted {
        SheetRef::Name(name) => names.iter().find(|candidate| *candidate == name).cloned(),
        SheetRef::Index(index) => usize::try_from(*index)
            .ok()
            .and_then(|index| index.checked_sub(1))
            .and_then(|index| names.get(index))
            .cloned(),
    };
    found.ok_or_else(|| ConnectError::UnknownSheet {
        path: path.to_path_buf(),
        sheet: match wanted {
            SheetRef::Name(name) => name.clone(),
            SheetRef::Index(index) => index.to_string(),
        },
        sheets: names.to_vec(),
    })
}

fn first_sheet_with_data(
    workbook: &mut Sheets<BufReader<File>>,
    path: &Path,
    names: &[String],
) -> Result<String, ConnectError> {
    for name in names {
        let has_data = match &mut *workbook {
            Sheets::Xlsx(xlsx) => {
                let cells = xlsx
                    .worksheet_cells_reader(name)
                    .map_err(|error| workbook_error(path, error))?;
                let mut cells = XlsxCells {
                    cells,
                    path,
                    done: false,
                };
                let mut found = false;
                while let Some((_, _, value)) = cells.next_cell()? {
                    if !matches!(value, CellValue::Text(None)) {
                        found = true;
                        break;
                    }
                }
                found
            }
            other => other
                .worksheet_range(name)
                .map_err(|error| workbook_error(path, error))?
                .used_cells()
                .next()
                .is_some(),
        };
        if has_data {
            return Ok(name.clone());
        }
    }
    Err(ConnectError::Workbook {
        path: path.to_path_buf(),
        message: "every sheet is empty".into(),
    })
}

/// The cells of one row, by column from 0.
struct RowCells {
    number: u32,
    cells: Vec<(u32, CellValue)>,
}

/// Groups cells into rows and sends them: first the header, then the data
/// rows, then the counts.
fn send_rows(
    cells: &mut dyn Cells,
    sheet: &str,
    options: &SheetOptions,
    range: Option<Bounds>,
    sender: &SyncSender<Message>,
) -> Result<(), ConnectError> {
    let mut detected = Detected {
        sheet: Some(sheet.to_string()),
        ..Detected::default()
    };
    let mut rows = RowGrouper {
        cells,
        pending: None,
        range,
    };
    // The header: the row asked for, or the first with at least two values.
    let header = loop {
        let Some(row) = rows.next()? else {
            return Err(ConnectError::Workbook {
                path: options.path.clone(),
                message: match options.header_row {
                    Some(number) => format!("sheet {sheet:?} has no row {number}"),
                    None => format!("sheet {sheet:?} has no row with two or more values"),
                },
            });
        };
        let number = u64::from(row.number) + 1;
        match options.header_row {
            Some(wanted) if number < wanted => continue,
            Some(wanted) if number > wanted => {
                return Err(ConnectError::Workbook {
                    path: options.path.clone(),
                    message: format!("row {wanted} of sheet {sheet:?} is empty; set header_row"),
                })
            }
            Some(_) => break row,
            None if row.text_values() >= 2 => break row,
            None => continue,
        }
    };
    detected.header_row = Some(u64::from(header.number) + 1);
    let first_column = range.map_or(0, |bounds| bounds.first_column);
    let last_column = header
        .cells
        .iter()
        .map(|(column, _)| *column)
        .max()
        .unwrap_or(first_column);
    let names: Vec<String> = (first_column..=last_column)
        .map(|column| {
            header
                .cells
                .iter()
                .find(|(at, _)| *at == column)
                .and_then(|(_, value)| match value {
                    CellValue::Text(text) => text.clone(),
                    CellValue::Error => None,
                })
                .unwrap_or_default()
        })
        .collect();
    let (columns, renamed) = clean_columns(names.iter().map(String::as_str));
    detected.renamed_columns = renamed;
    let width = columns.len();
    if sender
        .send(Message::Header(columns, detected.clone()))
        .is_err()
    {
        return Ok(());
    }

    let mut index = 0;
    while let Some(row) = rows.next()? {
        let mut values: Vec<Option<String>> = vec![None; width];
        for (column, value) in row.cells {
            let Some(slot) = column
                .checked_sub(first_column)
                .and_then(|offset| values.get_mut(offset as usize))
            else {
                // Cells right of the last named column, such as notes.
                continue;
            };
            match value {
                CellValue::Text(text) => *slot = text,
                CellValue::Error => detected.cell_errors += 1,
            }
        }
        if values.iter().all(Option::is_none) {
            detected.rows_skipped += 1;
            continue;
        }
        index += 1;
        let row = Row {
            line: u64::from(row.number) + 1,
            index,
            values,
        };
        if sender.send(Message::Row(row)).is_err() {
            return Ok(());
        }
    }
    let _ = sender.send(Message::Done(detected));
    Ok(())
}

/// Groups a stream of cells, row after row, into rows.
struct RowGrouper<'a> {
    cells: &'a mut dyn Cells,
    pending: Option<(u32, u32, CellValue)>,
    range: Option<Bounds>,
}

impl RowGrouper<'_> {
    fn next_in_range(&mut self) -> Result<Option<(u32, u32, CellValue)>, ConnectError> {
        loop {
            let cell = match self.pending.take() {
                Some(cell) => Some(cell),
                None => self.cells.next_cell()?,
            };
            match (cell, self.range) {
                (None, _) => return Ok(None),
                (Some(cell), Some(bounds)) if !bounds.contains(cell.0, cell.1) => {
                    if cell.0 > bounds.last_row {
                        return Ok(None);
                    }
                }
                (Some(cell), _) => return Ok(Some(cell)),
            }
        }
    }

    /// The next row with at least one cell.
    fn next(&mut self) -> Result<Option<RowCells>, ConnectError> {
        let Some((number, column, value)) = self.next_in_range()? else {
            return Ok(None);
        };
        let mut row = RowCells {
            number,
            cells: vec![(column, value)],
        };
        while let Some((number, column, value)) = self.next_in_range()? {
            if number != row.number {
                self.pending = Some((number, column, value));
                break;
            }
            row.cells.push((column, value));
        }
        row.cells
            .retain(|(_, value)| !matches!(value, CellValue::Text(None)));
        if row.cells.is_empty() {
            return self.next();
        }
        Ok(Some(row))
    }
}

impl RowCells {
    fn text_values(&self) -> usize {
        self.cells
            .iter()
            .filter(|(_, value)| matches!(value, CellValue::Text(Some(_))))
            .count()
    }
}

/// A streamed cell as text.
fn data_ref_text(data: &DataRef<'_>) -> CellValue {
    match data {
        DataRef::Empty => CellValue::Text(None),
        DataRef::String(text) => CellValue::Text(clean_value(text)),
        DataRef::SharedString(text) => CellValue::Text(clean_value(text)),
        DataRef::Int(number) => CellValue::Text(Some(number.to_string())),
        DataRef::Float(number) => CellValue::Text(Some(float_text(*number))),
        DataRef::Bool(value) => CellValue::Text(Some(value.to_string())),
        DataRef::DateTime(date) => CellValue::Text(Some(date_text(date))),
        DataRef::DateTimeIso(text) | DataRef::DurationIso(text) => {
            CellValue::Text(clean_value(text))
        }
        DataRef::Error(_) => CellValue::Error,
    }
}

/// A loaded cell as text.
fn data_text(data: &Data) -> CellValue {
    match data {
        Data::Empty => CellValue::Text(None),
        Data::String(text) => CellValue::Text(clean_value(text)),
        Data::Int(number) => CellValue::Text(Some(number.to_string())),
        Data::Float(number) => CellValue::Text(Some(float_text(*number))),
        Data::Bool(value) => CellValue::Text(Some(value.to_string())),
        Data::DateTime(date) => CellValue::Text(Some(date_text(date))),
        Data::DateTimeIso(text) | Data::DurationIso(text) => CellValue::Text(clean_value(text)),
        Data::Error(_) => CellValue::Error,
    }
}

/// A number as text: whole numbers without `.0`, others in the shortest form
/// that reads back as the same number.
pub(crate) fn float_text(number: f64) -> String {
    const EXACT: f64 = 9_007_199_254_740_992.0; // 2^53
    if number.fract() == 0.0 && number.abs() < EXACT {
        format!("{}", number as i64)
    } else {
        format!("{number}")
    }
}

/// A date cell in ISO 8601: `2024-03-12`, or `2024-03-12T10:30:00` with a
/// time. A duration, or a serial number outside the calendar, stays a
/// number.
fn date_text(date: &ExcelDateTime) -> String {
    let serial = date.as_f64();
    if date.is_duration() || !(0.0..2_958_466.0).contains(&serial) {
        return float_text(serial);
    }
    let (year, month, day, hour, minute, second, _) = date.to_ymd_hms_milli();
    if (hour, minute, second) == (0, 0, 0) {
        format!("{year:04}-{month:02}-{day:02}")
    } else {
        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}")
    }
}
