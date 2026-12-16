//! Tables as an Excel workbook: one sheet per table, the header in bold,
//! the first row frozen and the columns as wide as their values.

use std::path::Path;

use rust_xlsxwriter::{Format, Workbook, XlsxError};

use crate::{ExportError, Table, Value};

/// Writes `tables` to `path`, one sheet each, named after the table.
pub fn write(path: &Path, tables: &[&Table]) -> Result<(), ExportError> {
    write_workbook(path, tables).map_err(|error| ExportError::Xlsx {
        path: path.to_path_buf(),
        message: error.to_string(),
    })
}

fn write_workbook(path: &Path, tables: &[&Table]) -> Result<(), XlsxError> {
    let mut workbook = Workbook::new();
    let bold = Format::new().set_bold();
    for table in tables {
        let sheet = workbook.add_worksheet();
        sheet.set_name(&table.name)?;
        for (column, header) in table.columns.iter().enumerate() {
            sheet.write_string_with_format(0, column_index(column), &header.name, &bold)?;
        }
        for (row, values) in table.rows.iter().enumerate() {
            let row = u32::try_from(row + 1).unwrap_or(u32::MAX);
            for (column, value) in values.iter().enumerate() {
                let column = column_index(column);
                match value {
                    Value::Null => {}
                    Value::Text(text) => {
                        sheet.write_string(row, column, text)?;
                    }
                    // Excel keeps numbers as doubles: ids and counts in a
                    // sheet are far below where they lose precision.
                    Value::Integer(number) => {
                        sheet.write_number(row, column, *number as f64)?;
                    }
                    Value::Float(number) => {
                        sheet.write_number(row, column, *number)?;
                    }
                    Value::Time(at) => {
                        sheet.write_string(row, column, at.to_string())?;
                    }
                }
            }
        }
        sheet.set_freeze_panes(1, 0)?;
        sheet.autofit();
    }
    workbook.save(path)
}

fn column_index(column: usize) -> u16 {
    u16::try_from(column).unwrap_or(u16::MAX)
}
