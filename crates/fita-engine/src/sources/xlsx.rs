//! Reading spreadsheets (`.xlsx`, `.xlsm`, `.xls`, `.ods`).

use std::path::Path;

use fita_config::Sheet;
use fita_connect::{open_sheet, ConnectError, RowReader, SheetOptions, SheetRef};

/// Opens the sheet of a workbook.
pub(crate) fn open(
    path: &Path,
    sheet: Option<&Sheet>,
    header_row: Option<u64>,
    range: Option<&str>,
) -> Result<Box<dyn RowReader>, ConnectError> {
    let options = SheetOptions {
        path: path.to_path_buf(),
        sheet: sheet.map(|sheet| match sheet {
            Sheet::Name(name) => SheetRef::Name(name.clone()),
            Sheet::Index(index) => SheetRef::Index(*index),
        }),
        header_row,
        range: range.map(ToString::to_string),
    };
    Ok(Box::new(open_sheet(&options)?))
}
