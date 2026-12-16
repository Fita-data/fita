//! Spreadsheets of spec 05 §2: `.xlsx`, `.xlsm`, `.xls` and `.ods`, written
//! by `tests/fixtures/make_sheets.py` with invented customers.

use std::path::{Path, PathBuf};

use fita_connect::{open_sheet, ConnectError, Detected, RowReader, SheetOptions, SheetRef};
use tempfile::TempDir;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// A row: its line in the sheet and its values.
type Line = (u64, Vec<Option<String>>);

fn read(options: &SheetOptions) -> (Vec<String>, Vec<Line>, Detected) {
    let mut reader = open_sheet(options).unwrap();
    let columns = reader.columns().to_vec();
    let mut rows = Vec::new();
    while let Some(row) = reader.next_row().unwrap() {
        rows.push((row.line, row.values));
    }
    (columns, rows, reader.detected())
}

fn some(values: &[&str]) -> Vec<Option<String>> {
    values
        .iter()
        .map(|value| (!value.is_empty()).then(|| value.to_string()))
        .collect()
}

#[test]
fn every_format_reads_the_same_customers() {
    let dir = TempDir::new().unwrap();
    let xlsm = dir.path().join("clientes.xlsm");
    std::fs::copy(fixture("clientes.xlsx"), &xlsm).unwrap();
    for path in [
        fixture("clientes.xlsx"),
        xlsm,
        fixture("clientes.xls"),
        fixture("clientes.ods"),
    ] {
        let name = path.display().to_string();
        let (columns, rows, detected) = read(&SheetOptions::new(&path));
        assert_eq!(
            columns,
            [
                "id",
                "razon_social",
                "cp",
                "alta",
                "importe",
                "activo",
                "nota"
            ],
            "{name}"
        );
        // The first sheet is empty, the header is the first row with two
        // values, and the empty row 6 is not a record.
        assert_eq!(detected.sheet.as_deref(), Some("Clientes"), "{name}");
        assert_eq!(detected.header_row, Some(3), "{name}");
        let lines: Vec<u64> = rows.iter().map(|(line, _)| *line).collect();
        assert_eq!(lines, [4, 5, 7], "{name}");
        let values: Vec<_> = rows.into_iter().map(|(_, values)| values).collect();
        // Whole numbers without .0, dates in ISO 8601, the shortest float.
        assert_eq!(
            values[0][..6],
            some(&[
                "1",
                "Ferretería Lunaverde SL",
                "8001",
                "2024-03-12",
                "1234.5",
                "true"
            ])[..],
            "{name}"
        );
        assert_eq!(
            values[1][..6],
            some(&[
                "2",
                "Panadería Peñalisa SA",
                "28001",
                "2024-03-12T10:30:00",
                "1000",
                "false"
            ])[..],
            "{name}"
        );
        assert_eq!(values[2][4].as_deref(), Some("0.1"), "{name}");
        // NULL is no value.
        assert_eq!(values[2][6], None, "{name}");
    }
}

#[test]
fn error_cells_are_empty_and_counted() {
    let (_, rows, detected) = read(&SheetOptions::new(fixture("clientes.xlsx")));
    assert_eq!(rows[0].1[6], None);
    assert_eq!(detected.cell_errors, 1);
}

#[test]
fn sheets_by_name_or_position() {
    for sheet in [SheetRef::Name("Clientes".into()), SheetRef::Index(2)] {
        let (_, rows, _) = read(&SheetOptions {
            sheet: Some(sheet),
            ..SheetOptions::new(fixture("clientes.xlsx"))
        });
        assert_eq!(rows.len(), 3);
    }
    let error = open_sheet(&SheetOptions {
        sheet: Some(SheetRef::Name("Clients".into())),
        ..SheetOptions::new(fixture("clientes.xlsx"))
    })
    .err()
    .unwrap();
    assert!(
        error
            .to_string()
            .contains("there is no sheet \"Clients\"; sheets are: Notas, Clientes"),
        "{error}"
    );
}

#[test]
fn a_header_row_and_a_range() {
    // Row 1 as the header: a title with one column.
    let (columns, rows, _) = read(&SheetOptions {
        header_row: Some(1),
        sheet: Some(SheetRef::Index(2)),
        ..SheetOptions::new(fixture("clientes.xlsx"))
    });
    assert_eq!(columns, ["Clientes exportados"]);
    assert_eq!(rows[0].1, some(&["id"]));

    let (columns, rows, _) = read(&SheetOptions {
        range: Some("B3:C5".into()),
        ..SheetOptions::new(fixture("clientes.xlsx"))
    });
    assert_eq!(columns, ["razon_social", "cp"]);
    assert_eq!(
        rows.into_iter()
            .map(|(_, values)| values)
            .collect::<Vec<_>>(),
        [
            some(&["Ferretería Lunaverde SL", "8001"]),
            some(&["Panadería Peñalisa SA", "28001"])
        ]
    );
}

#[test]
fn encrypted_workbooks_say_so() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("secreto.xlsx");
    let mut bytes = vec![0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    bytes.resize(4096, 0);
    std::fs::write(&path, bytes).unwrap();
    let error = open_sheet(&SheetOptions::new(&path)).err().unwrap();
    assert!(matches!(error, ConnectError::Encrypted { .. }), "{error}");
    assert!(error.to_string().contains("the workbook is encrypted"));
}

#[test]
fn a_bad_range_is_an_error() {
    let error = open_sheet(&SheetOptions {
        range: Some("3A:K".into()),
        ..SheetOptions::new(fixture("clientes.xlsx"))
    })
    .err()
    .unwrap();
    assert!(error.to_string().contains("A3:K2000"), "{error}");
}

/// Spec 05 §2: 200,000 rows of an `.xlsx` in under 15 seconds. Run with
/// `cargo test --release -p fita-connect --test sheet -- --ignored`.
#[test]
#[ignore]
fn two_hundred_thousand_rows_in_under_fifteen_seconds() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("big.xlsx");
    let mut book = rust_xlsxwriter::Workbook::new();
    let sheet = book.add_worksheet();
    for (column, name) in [
        "id",
        "razon_social",
        "cif",
        "cp",
        "ciudad",
        "telefono",
        "email",
        "importe",
    ]
    .iter()
    .enumerate()
    {
        sheet.write_string(0, column as u16, *name).unwrap();
    }
    for n in 1..=200_000u32 {
        sheet.write_number(n, 0, f64::from(n)).unwrap();
        sheet
            .write_string(n, 1, format!("Empresa Inventada {n} SL"))
            .unwrap();
        sheet.write_string(n, 2, format!("B{n:08}")).unwrap();
        sheet
            .write_number(n, 3, f64::from(28000 + n % 100))
            .unwrap();
        sheet.write_string(n, 4, "Madrid").unwrap();
        sheet.write_string(n, 5, format!("6{n:08}")).unwrap();
        sheet
            .write_string(n, 6, format!("x{n}@example.com"))
            .unwrap();
        sheet.write_number(n, 7, f64::from(n) / 100.0).unwrap();
    }
    book.save(&path).unwrap();

    let started = std::time::Instant::now();
    let mut reader = open_sheet(&SheetOptions::new(&path)).unwrap();
    let mut count = 0;
    while reader.next_row().unwrap().is_some() {
        count += 1;
    }
    let elapsed = started.elapsed();
    assert_eq!(count, 200_000);
    println!("read 200,000 xlsx rows in {elapsed:?}");
    assert!(elapsed.as_secs_f64() < 15.0, "{elapsed:?}");
}
