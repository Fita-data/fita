//! Delimited text files (CSV, TSV and the like), read row by row. The
//! encoding and the separator are detected when not given, a `.gz` file is
//! decompressed on the fly, and the header row can be any row.

use std::fs::File;
use std::io::{self, BufReader, Cursor, Read};
use std::path::{Path, PathBuf};

use csv::{ByteRecord, ReaderBuilder};
use encoding_rs::Encoding;

use crate::decode::{self, DecodeReader, Undecodable, KNOWN_ENCODINGS, SAMPLE_BYTES};
use crate::row::{clean_columns, clean_value, Detected, Row, RowReader};
use crate::ConnectError;

/// Separators tried when none is given, in order of preference.
const CANDIDATES: [u8; 4] = *b",;\t|";

/// Non-empty lines looked at to detect the separator.
const DETECT_LINES: usize = 50;

/// How to read a delimited text file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelimitedOptions {
    /// The file. A name ending in `.gz` is decompressed.
    pub path: PathBuf,
    /// Field separator. `None` detects it (a tab for `.tsv`).
    pub separator: Option<u8>,
    /// Encoding by its WHATWG name, such as `windows-1252`. `None` detects
    /// it.
    pub encoding: Option<String>,
    /// Row of the column names, from 1. The rows before it are skipped.
    pub header_row: u64,
    /// Quote character. `None` means `"`.
    pub quote: Option<u8>,
    /// Top-level domain of the country the data comes from, such as `es`, a
    /// hint to guess the encoding.
    pub country_hint: Option<String>,
}

impl DelimitedOptions {
    /// Options that detect everything, for the file at `path`.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            separator: None,
            encoding: None,
            header_row: 1,
            quote: None,
            country_hint: None,
        }
    }
}

/// A delimited text file read row by row.
pub struct DelimitedReader {
    path: PathBuf,
    reader: csv::Reader<Box<dyn Read>>,
    columns: Vec<String>,
    record: ByteRecord,
    detected: Detected,
    rows: u64,
}

/// Opens a delimited text file, detects what is not given and reads its
/// header row.
pub fn open_delimited(options: &DelimitedOptions) -> Result<DelimitedReader, ConnectError> {
    let path = options.path.as_path();
    let io_error = |source| ConnectError::Io {
        path: path.to_path_buf(),
        source,
    };
    let mut raw = open_file(path).map_err(io_error)?;
    let mut sample = Vec::with_capacity(SAMPLE_BYTES);
    (&mut raw)
        .take(SAMPLE_BYTES as u64)
        .read_to_end(&mut sample)
        .map_err(io_error)?;
    let eof = sample.len() < SAMPLE_BYTES;

    let (encoding, bom) = match &options.encoding {
        Some(label) => {
            let encoding =
                decode::encoding_for(label).ok_or_else(|| ConnectError::UnknownEncoding {
                    name: label.clone(),
                    known: KNOWN_ENCODINGS.iter().map(ToString::to_string).collect(),
                })?;
            let bom = Encoding::for_bom(&sample)
                .filter(|(found, _)| *found == encoding)
                .map_or(0, |(_, length)| length);
            (encoding, bom)
        }
        None => {
            let sniffed = decode::sniff(&sample, eof, options.country_hint.as_deref());
            (sniffed.encoding, sniffed.bom)
        }
    };

    let separator = match options.separator {
        Some(separator) => separator,
        None if is_tsv(path) => b'\t',
        None => detect_separator(&decode::decode_sample(&sample[bom..], encoding), options)
            .ok_or_else(|| ConnectError::Separator {
                path: path.to_path_buf(),
            })?,
    };

    let mut start: Box<dyn Read> = Box::new(Cursor::new(sample).chain(raw));
    io::copy(&mut (&mut start).take(bom as u64), &mut io::sink()).map_err(io_error)?;
    let text: Box<dyn Read> = if decode::needs_decoding(encoding) {
        Box::new(DecodeReader::new(start, encoding))
    } else {
        start
    };
    let mut reader = ReaderBuilder::new()
        .delimiter(separator)
        .quote(options.quote.unwrap_or(b'"'))
        .has_headers(false)
        .flexible(true)
        .buffer_capacity(256 * 1024)
        .from_reader(text);

    let header_row = options.header_row.max(1);
    let mut record = ByteRecord::new();
    let mut header = None;
    for _ in 0..header_row {
        if !read_record(&mut reader, &mut record, path, encoding)? {
            break;
        }
        header = Some(record.clone());
    }
    let Some(header) = header else {
        return Err(ConnectError::Format {
            path: path.to_path_buf(),
            line: header_row,
            message: format!("the file has no header row (header_row is {header_row})"),
        });
    };
    let names = fields(&header, path, encoding)?;
    let (columns, renamed_columns) = clean_columns(names.iter().map(String::as_str));

    let detected = Detected {
        encoding: Some(encoding.name().to_string()),
        separator: Some(separator_name(separator)),
        header_row: Some(header_row),
        renamed_columns,
        ..Detected::default()
    };
    Ok(DelimitedReader {
        path: path.to_path_buf(),
        reader,
        columns,
        record,
        detected,
        rows: 0,
    })
}

impl RowReader for DelimitedReader {
    fn columns(&self) -> &[String] {
        &self.columns
    }

    fn next_row(&mut self) -> Result<Option<Row>, ConnectError> {
        let encoding = encoding_of(&self.detected);
        loop {
            if !read_record(&mut self.reader, &mut self.record, &self.path, encoding)? {
                return Ok(None);
            }
            let line = self.record.position().map_or(0, |position| position.line());
            let raw = fields(&self.record, &self.path, encoding)?;
            if raw.iter().all(|value| value.trim().is_empty()) {
                self.detected.rows_skipped += 1;
                continue;
            }
            let width = self.columns.len();
            if raw.len() > width && raw[width..].iter().any(|value| !value.trim().is_empty()) {
                return Err(ConnectError::Format {
                    path: self.path.clone(),
                    line,
                    message: format!(
                        "the row has {} values and the header {} columns",
                        raw.len(),
                        width
                    ),
                });
            }
            if raw.len() < width {
                self.detected.short_rows += 1;
            }
            let mut values: Vec<Option<String>> = raw
                .iter()
                .take(width)
                .map(|value| clean_value(value))
                .collect();
            values.resize(width, None);
            self.rows += 1;
            return Ok(Some(Row {
                line,
                index: self.rows,
                values,
            }));
        }
    }

    fn detected(&self) -> Detected {
        self.detected.clone()
    }

    fn origin(&self) -> String {
        self.path.display().to_string()
    }
}

fn open_file(path: &Path) -> io::Result<Box<dyn Read>> {
    let file = BufReader::with_capacity(256 * 1024, File::open(path)?);
    if has_extension(path, "gz") {
        Ok(Box::new(flate2::read::MultiGzDecoder::new(file)))
    } else {
        Ok(Box::new(file))
    }
}

fn has_extension(path: &Path, wanted: &str) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case(wanted))
}

/// Whether the file is tab separated by its name: `.tsv` or `.tsv.gz`.
fn is_tsv(path: &Path) -> bool {
    if has_extension(path, "gz") {
        return path.file_stem().is_some_and(|stem| is_tsv(Path::new(stem)));
    }
    has_extension(path, "tsv")
}

/// The separator that splits the most of the first non-empty lines into the
/// same number of fields, more than one. Ties go to the earlier candidate.
fn detect_separator(sample: &str, options: &DelimitedOptions) -> Option<u8> {
    let quote = options.quote.unwrap_or(b'"');
    let mut best: Option<(usize, u8)> = None;
    for candidate in CANDIDATES {
        let mut reader = ReaderBuilder::new()
            .delimiter(candidate)
            .quote(quote)
            .has_headers(false)
            .flexible(true)
            .from_reader(sample.as_bytes());
        let mut counts: Vec<usize> = Vec::new();
        for record in reader.byte_records() {
            // The sample may end in the middle of a row.
            let Ok(record) = record else { break };
            if record
                .iter()
                .all(|field| field.iter().all(u8::is_ascii_whitespace))
            {
                continue;
            }
            counts.push(record.len());
            if counts.len() == DETECT_LINES {
                break;
            }
        }
        let Some(score) = modal_lines(&counts) else {
            continue;
        };
        if best.is_none_or(|(best_score, _)| score > best_score) {
            best = Some((score, candidate));
        }
    }
    best.map(|(_, separator)| separator)
}

/// How many lines share the most common number of fields, if that number is
/// more than one.
fn modal_lines(counts: &[usize]) -> Option<usize> {
    let mut tally: Vec<(usize, usize)> = Vec::new();
    for count in counts {
        match tally.iter_mut().find(|(fields, _)| fields == count) {
            Some((_, lines)) => *lines += 1,
            None => tally.push((*count, 1)),
        }
    }
    tally
        .into_iter()
        .filter(|(fields, _)| *fields > 1)
        .map(|(_, lines)| lines)
        .max()
}

fn separator_name(separator: u8) -> String {
    match separator {
        b'\t' => "\\t".to_string(),
        other => (other as char).to_string(),
    }
}

fn encoding_of(detected: &Detected) -> &'static Encoding {
    detected
        .encoding
        .as_deref()
        .and_then(|name| Encoding::for_label(name.as_bytes()))
        .unwrap_or(encoding_rs::UTF_8)
}

/// Reads the next record, turning a decoding failure into an error with its
/// line.
fn read_record(
    reader: &mut csv::Reader<Box<dyn Read>>,
    record: &mut ByteRecord,
    path: &Path,
    encoding: &'static Encoding,
) -> Result<bool, ConnectError> {
    reader.read_byte_record(record).map_err(|error| {
        let line = error.position().map_or(0, |position| position.line());
        match error.into_kind() {
            csv::ErrorKind::Io(source) => {
                if let Some(undecodable) = source
                    .get_ref()
                    .and_then(|inner| inner.downcast_ref::<Undecodable>())
                {
                    return ConnectError::Encoding {
                        path: path.to_path_buf(),
                        line: undecodable.line,
                        encoding: encoding.name().to_string(),
                    };
                }
                ConnectError::Io {
                    path: path.to_path_buf(),
                    source,
                }
            }
            other => ConnectError::Format {
                path: path.to_path_buf(),
                line,
                message: format!("{other:?}"),
            },
        }
    })
}

/// The fields of a record as text. They are UTF-8 already: decoded, or
/// checked here when the file was taken as UTF-8.
fn fields(
    record: &ByteRecord,
    path: &Path,
    encoding: &'static Encoding,
) -> Result<Vec<String>, ConnectError> {
    record
        .iter()
        .map(|field| {
            std::str::from_utf8(field)
                .map(ToString::to_string)
                .map_err(|_| ConnectError::Encoding {
                    path: path.to_path_buf(),
                    line: record.position().map_or(0, |position| position.line()),
                    encoding: encoding.name().to_string(),
                })
        })
        .collect()
}
