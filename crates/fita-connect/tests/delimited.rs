//! Delimited text files as people export them: every encoding, separator
//! and oddity of spec 05 §1, one fixture per case.

use std::io::Write;
use std::path::PathBuf;

use fita_connect::{
    open_delimited, read_records, ColumnMapping, ConnectError, DelimitedOptions, KeyColumn,
    RecordOptions, RowReader,
};
use tempfile::TempDir;

fn file(dir: &TempDir, name: &str, content: &[u8]) -> PathBuf {
    let path = dir.path().join(name);
    std::fs::write(&path, content).unwrap();
    path
}

/// The columns, the rows and what was detected.
fn read(
    options: &DelimitedOptions,
) -> (
    Vec<String>,
    Vec<Vec<Option<String>>>,
    fita_connect::Detected,
) {
    let mut reader = open_delimited(options).unwrap();
    let columns = reader.columns().to_vec();
    let mut rows = Vec::new();
    while let Some(row) = reader.next_row().unwrap() {
        rows.push(row.values);
    }
    (columns, rows, reader.detected())
}

fn read_file(
    name: &str,
    content: &[u8],
) -> (
    Vec<String>,
    Vec<Vec<Option<String>>>,
    fita_connect::Detected,
) {
    let dir = TempDir::new().unwrap();
    read(&DelimitedOptions::new(file(&dir, name, content)))
}

fn some(values: &[&str]) -> Vec<Option<String>> {
    values
        .iter()
        .map(|value| (!value.is_empty()).then(|| value.to_string()))
        .collect()
}

#[test]
fn encodings() {
    // (file, expected encoding, expected name in the row)
    let cases: Vec<(Vec<u8>, &str)> = vec![
        (b"id,name\n1,Pe\xc3\xb1a\n".to_vec(), "UTF-8"),
        (b"\xef\xbb\xbfid,name\n1,Pe\xc3\xb1a\n".to_vec(), "UTF-8"),
        (b"id,name\n1,Pe\xf1a\n".to_vec(), "windows-1252"),
        (
            {
                let mut bytes = vec![0xff, 0xfe];
                for unit in "id,name\n1,Peña\n".encode_utf16() {
                    bytes.extend(unit.to_le_bytes());
                }
                bytes
            },
            "UTF-16LE",
        ),
        (
            {
                let mut bytes = vec![0xfe, 0xff];
                for unit in "id,name\n1,Peña\n".encode_utf16() {
                    bytes.extend(unit.to_be_bytes());
                }
                bytes
            },
            "UTF-16BE",
        ),
    ];
    for (content, encoding) in cases {
        let (columns, rows, detected) = read_file("a.csv", &content);
        assert_eq!(columns, ["id", "name"], "{encoding}");
        assert_eq!(rows, vec![some(&["1", "Peña"])], "{encoding}");
        assert_eq!(detected.encoding.as_deref(), Some(encoding));
    }
}

#[test]
fn a_spanish_windows_export_is_read_with_the_country_hint() {
    let dir = TempDir::new().unwrap();
    let content = b"id;razon_social;poblacion\n1;Panader\xeda Pe\xf1alisa SA;Le\xf3n\n2;Ferreter\xeda Lunaverde SL;M\xe1laga\n";
    let options = DelimitedOptions {
        country_hint: Some("es".into()),
        ..DelimitedOptions::new(file(&dir, "a.csv", content))
    };
    let (_, rows, detected) = read(&options);
    assert_eq!(rows[0], some(&["1", "Panadería Peñalisa SA", "León"]));
    assert_eq!(detected.separator.as_deref(), Some(";"));
    assert_eq!(detected.encoding.as_deref(), Some("windows-1252"));
}

#[test]
fn a_forced_encoding_never_replaces_a_byte() {
    let dir = TempDir::new().unwrap();
    let path = file(&dir, "a.csv", b"id,name\n1,ok\n2,Pe\xf1a\n");
    let options = DelimitedOptions {
        encoding: Some("utf-8".into()),
        ..DelimitedOptions::new(path)
    };
    let mut reader = open_delimited(&options).unwrap();
    reader.next_row().unwrap();
    let error = reader.next_row().unwrap_err();
    assert!(
        matches!(error, ConnectError::Encoding { line: 3, .. }),
        "{error}"
    );
    assert!(
        error.to_string().contains("set connector.encoding"),
        "{error}"
    );
}

#[test]
fn an_encoding_that_cannot_decode_a_byte_says_the_row() {
    let dir = TempDir::new().unwrap();
    // UTF-16 with an odd number of bytes: the last one cannot be decoded.
    let path = file(&dir, "a.csv", b"\xff\xfei\x00d\x00\n\x00x");
    let mut reader = match open_delimited(&DelimitedOptions {
        separator: Some(b','),
        ..DelimitedOptions::new(path)
    }) {
        Ok(reader) => reader,
        Err(error) => {
            assert!(matches!(error, ConnectError::Encoding { .. }), "{error}");
            return;
        }
    };
    let error = loop {
        match reader.next_row() {
            Ok(Some(_)) => continue,
            Ok(None) => panic!("an odd UTF-16 file must fail"),
            Err(error) => break error,
        }
    };
    assert!(matches!(error, ConnectError::Encoding { .. }), "{error}");
}

#[test]
fn unknown_encodings_list_the_known_ones() {
    let dir = TempDir::new().unwrap();
    let options = DelimitedOptions {
        encoding: Some("latin-9".into()),
        ..DelimitedOptions::new(file(&dir, "a.csv", b"id\n1\n"))
    };
    let error = open_delimited(&options).err().unwrap();
    assert!(error.to_string().contains("windows-1252"), "{error}");
}

#[test]
fn separators() {
    for (content, separator) in [
        (&b"id,name,city\n1,a,b\n2,c,d\n"[..], ","),
        (b"id;name;city\n1;a,b;c\n2;d;e\n", ";"),
        (b"id\tname\tcity\n1\ta\tb\n", "\\t"),
        (b"id|name|city\n1|a|b\n", "|"),
        // Commas inside quotes do not count.
        (b"id;name\n1;\"a, b, c\"\n2;\"d, e\"\n", ";"),
    ] {
        let (_, _, detected) = read_file("a.csv", content);
        assert_eq!(
            detected.separator.as_deref(),
            Some(separator),
            "{content:?}"
        );
    }
}

#[test]
fn a_tsv_file_is_tab_separated() {
    let (columns, rows, _) = read_file("a.tsv", b"id\tname, with comma\n1\ta, b\n");
    assert_eq!(columns, ["id", "name, with comma"]);
    assert_eq!(rows, vec![some(&["1", "a, b"])]);
}

#[test]
fn a_single_column_without_separator_is_an_error() {
    let dir = TempDir::new().unwrap();
    let path = file(&dir, "a.csv", b"id\n1\n2\n");
    let error = open_delimited(&DelimitedOptions::new(path)).err().unwrap();
    assert!(
        error.to_string().contains("set connector.separator"),
        "{error}"
    );
}

#[test]
fn line_endings_and_quotes() {
    for content in [
        &b"id,name\r\n1,a\r\n2,\"b\r\nc\"\r\n"[..],
        b"id,name\r1,a\r2,\"b\r\nc\"\r",
        b"id,name\n1,a\n2,\"b\r\nc\"\n",
    ] {
        let (_, rows, _) = read_file("a.csv", content);
        assert_eq!(rows, vec![some(&["1", "a"]), some(&["2", "b\r\nc"])]);
    }
    let (_, rows, _) = read_file("a.csv", b"id,name\n1,\"say \"\"hi\"\"\"\n");
    assert_eq!(rows, vec![some(&["1", "say \"hi\""])]);
}

#[test]
fn another_quote_character() {
    let dir = TempDir::new().unwrap();
    let options = DelimitedOptions {
        quote: Some(b'\''),
        separator: Some(b','),
        ..DelimitedOptions::new(file(&dir, "a.csv", b"id,name\n1,'a, b'\n"))
    };
    let (_, rows, _) = read(&options);
    assert_eq!(rows, vec![some(&["1", "a, b"])]);
}

#[test]
fn the_header_row_can_be_further_down() {
    let dir = TempDir::new().unwrap();
    let options = DelimitedOptions {
        header_row: 3,
        ..DelimitedOptions::new(file(
            &dir,
            "a.csv",
            b"Clientes;2026\nExportado;hoy\nid;name\n1;a\n",
        ))
    };
    let (columns, rows, detected) = read(&options);
    assert_eq!(columns, ["id", "name"]);
    assert_eq!(rows, vec![some(&["1", "a"])]);
    assert_eq!(detected.header_row, Some(3));
}

#[test]
fn headers_are_cleaned() {
    let (columns, _, detected) = read_file("a.csv", b" id ,,name,name,\n1,2,3,4,5\n");
    assert_eq!(columns, ["id", "column_2", "name", "name_2", "column_5"]);
    assert_eq!(detected.renamed_columns, ["name_2"]);
}

#[test]
fn empty_short_and_long_rows() {
    let (_, rows, detected) = read_file("a.csv", b"id,name,city\n1,a,b\n\n,,\n2,c\n3,d,e,,\n");
    assert_eq!(
        rows,
        vec![
            some(&["1", "a", "b"]),
            some(&["2", "c", ""]),
            some(&["3", "d", "e"])
        ]
    );
    assert_eq!(detected.rows_skipped, 1, "{detected:?}");
    assert_eq!(detected.short_rows, 1);

    let dir = TempDir::new().unwrap();
    let path = file(&dir, "a.csv", b"id,name\n1,a\n2,b,extra\n");
    let mut reader = open_delimited(&DelimitedOptions::new(path)).unwrap();
    reader.next_row().unwrap();
    let error = reader.next_row().unwrap_err();
    assert!(error.to_string().contains("row 3"), "{error}");
}

#[test]
fn words_for_empty_count_only_as_the_whole_value() {
    let (_, rows, _) = read_file(
        "a.csv",
        b"a,b,c,d,e,f,g\nNULL,null,N/A,n/a,-,   ,NULL Hotel\n",
    );
    assert_eq!(rows, vec![some(&["", "", "", "", "", "", "NULL Hotel"])]);
}

#[test]
fn gzip_files_are_read_on_the_fly() {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(b"id;name\n1;a\n").unwrap();
    let (columns, rows, _) = read_file("a.csv.gz", &encoder.finish().unwrap());
    assert_eq!(columns, ["id", "name"]);
    assert_eq!(rows, vec![some(&["1", "a"])]);
}

fn options(key: KeyColumn, mapping: &[(&str, ColumnMapping)]) -> RecordOptions {
    RecordOptions {
        key,
        modified_at: None,
        mapping: mapping
            .iter()
            .map(|(attribute, mapping)| (attribute.to_string(), mapping.clone()))
            .collect(),
        limit: None,
    }
}

#[test]
fn missing_columns_list_the_columns_and_the_closest() {
    let dir = TempDir::new().unwrap();
    let path = file(&dir, "a.csv", b"id,razon_social,cif\n1,a,b\n");
    let mut reader = open_delimited(&DelimitedOptions::new(path)).unwrap();
    let error = read_records(
        "crm",
        &mut reader,
        &options(
            KeyColumn::Column("id".into()),
            &[("tax_id", ColumnMapping::Column("cfi".into()))],
        ),
    )
    .unwrap_err();
    assert_eq!(
        error
            .to_string()
            .split(": ")
            .skip(1)
            .collect::<Vec<_>>()
            .join(": "),
        "column \"cfi\" not found, did you mean \"cif\"?; columns are: id, razon_social, cif"
    );
}

#[test]
fn rows_numbered_as_keys_and_columns_joined() {
    let dir = TempDir::new().unwrap();
    let path = file(
        &dir,
        "a.csv",
        b"tipo,calle,numero,piso\nCalle,Mayor,1,2B\nAvda.,del Puerto,,\n",
    );
    let mut reader = open_delimited(&DelimitedOptions::new(path)).unwrap();
    let address = ColumnMapping::Concat {
        columns: vec![
            "tipo".into(),
            "calle".into(),
            "numero".into(),
            "piso".into(),
        ],
        separator: " ".into(),
    };
    let (records, stats) = read_records(
        "erp",
        &mut reader,
        &options(KeyColumn::RowNumber, &[("address", address)]),
    )
    .unwrap();
    assert_eq!(records[0].key.id, "1");
    assert_eq!(records[1].key.id, "2");
    assert_eq!(records[0].values["address"], "Calle Mayor 1 2B");
    assert_eq!(records[1].values["address"], "Avda. del Puerto");
    assert_eq!(stats.rows_read, 2);
}

#[test]
fn a_limit_reads_only_the_first_rows() {
    let dir = TempDir::new().unwrap();
    let path = file(&dir, "a.csv", b"id,name\n1,a\n2,b\n3,c\n");
    let mut reader = open_delimited(&DelimitedOptions::new(path)).unwrap();
    let mut options = options(
        KeyColumn::Column("id".into()),
        &[("name", ColumnMapping::Column("name".into()))],
    );
    options.limit = Some(2);
    let (records, _) = read_records("crm", &mut reader, &options).unwrap();
    assert_eq!(records.len(), 2);
}

/// Spec 05 §1: a million rows of ten columns in under five seconds. Run with
/// `cargo test --release -p fita-connect --test delimited -- --ignored`.
#[test]
#[ignore]
fn a_million_rows_in_under_five_seconds() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("big.csv");
    let mut out = std::io::BufWriter::new(std::fs::File::create(&path).unwrap());
    writeln!(out, "id;a;b;c;d;e;f;g;h;i").unwrap();
    for n in 0..1_000_000 {
        writeln!(
            out,
            "{n};Empresa Inventada {n} SL;B{n:08};calle {n};2800{};Madrid;6{n:08};x{n}@example.com;2026-01-01;ok",
            n % 10
        )
        .unwrap();
    }
    drop(out);
    let started = std::time::Instant::now();
    let mut reader = open_delimited(&DelimitedOptions::new(&path)).unwrap();
    let mapping: Vec<(&str, ColumnMapping)> = ["a", "b", "c", "d", "e", "f", "g", "h", "i"]
        .iter()
        .map(|column| (*column, ColumnMapping::Column(column.to_string())))
        .collect();
    let (records, _) = read_records(
        "big",
        &mut reader,
        &options(KeyColumn::Column("id".into()), &mapping),
    )
    .unwrap();
    let elapsed = started.elapsed();
    assert_eq!(records.len(), 1_000_000);
    println!("read 1,000,000 rows in {elapsed:?}");
    assert!(elapsed.as_secs_f64() < 5.0, "{elapsed:?}");
}
