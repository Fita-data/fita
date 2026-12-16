//! Turning the rows of any reader into the records of a source: the key, the
//! modification time and one value per mapped attribute.

use std::collections::{BTreeMap, HashSet};
use std::time::Instant;

use fita_core::{RecordKey, SourceRecord};
use jiff::{civil, tz::TimeZone, Timestamp};
use serde::Serialize;

use crate::row::{Detected, RowReader};
use crate::ConnectError;

/// Date and time formats accepted in the modification column, besides RFC
/// 3339. Times without an offset are taken as UTC.
const NAIVE_DATE_TIME_FORMATS: [&str; 2] = ["%Y-%m-%d %H:%M:%S", "%Y-%m-%dT%H:%M:%S"];
const NAIVE_DATE_FORMAT: &str = "%Y-%m-%d";

/// Where the id of each record comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyColumn {
    /// A column whose values are unique and not empty.
    Column(String),
    /// The number of the data row (`key: _row`), which changes if rows are
    /// reordered.
    RowNumber,
}

/// Where the value of one attribute comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColumnMapping {
    /// One column.
    Column(String),
    /// Several columns joined with a separator, skipping empty ones, as for
    /// an address split in several columns.
    Concat {
        /// The columns, in order.
        columns: Vec<String>,
        /// Text put between two non-empty values.
        separator: String,
    },
}

impl ColumnMapping {
    /// The columns it reads.
    pub fn columns(&self) -> Vec<&str> {
        match self {
            ColumnMapping::Column(column) => vec![column.as_str()],
            ColumnMapping::Concat { columns, .. } => columns.iter().map(String::as_str).collect(),
        }
    }
}

/// How the rows of a source become records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordOptions {
    /// Id of each record.
    pub key: KeyColumn,
    /// Optional column with the last modification time of each record.
    /// Accepts RFC 3339, `YYYY-MM-DD HH:MM:SS` (UTC) or `YYYY-MM-DD`.
    pub modified_at: Option<String>,
    /// Where each attribute comes from, keyed by attribute name.
    pub mapping: BTreeMap<String, ColumnMapping>,
    /// Read at most this many rows, as `fita sources test` does.
    pub limit: Option<u64>,
}

/// What reading a source found, for the run summary and `sources test`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct SourceStats {
    /// Rows turned into records.
    pub rows_read: u64,
    /// What the reader detected and counted.
    #[serde(flatten)]
    pub detected: Detected,
    /// Time spent reading, in milliseconds.
    pub duration_ms: u64,
}

/// Reads every row of `reader` and maps it to a record of `source`.
pub fn read_records(
    source: &str,
    reader: &mut dyn RowReader,
    options: &RecordOptions,
) -> Result<(Vec<SourceRecord>, SourceStats), ConnectError> {
    let mut stream = RecordStream::new(source, reader, options)?;
    let mut records = Vec::new();
    for record in stream.by_ref() {
        records.push(record?);
    }
    Ok((records, stream.finish()))
}

/// The records of a source one at a time, as its rows are read, so a large
/// source never has to be in memory whole. [`read_records`] collects them.
/// After an error the stream ends.
pub struct RecordStream<'r> {
    source: String,
    reader: &'r mut dyn RowReader,
    origin: String,
    limit: Option<u64>,
    key: (Option<usize>, KeyColumn),
    modified_index: Option<usize>,
    /// Attribute, the columns it reads and the separator of a concat.
    mapped: Vec<(String, Vec<usize>, Option<String>)>,
    seen: HashSet<String>,
    rows_read: u64,
    started: Instant,
    done: bool,
}

impl<'r> RecordStream<'r> {
    /// Opens the records of `source` from `reader`, checking that every
    /// column `options` names is there.
    pub fn new(
        source: &str,
        reader: &'r mut dyn RowReader,
        options: &RecordOptions,
    ) -> Result<Self, ConnectError> {
        let started = Instant::now();
        let columns = reader.columns().to_vec();
        let origin = reader.origin();
        let index_of = |column: &str| -> Result<usize, ConnectError> {
            columns
                .iter()
                .position(|name| name == column)
                .ok_or_else(|| missing_column(&origin, column, &columns))
        };
        let key_index = match &options.key {
            KeyColumn::Column(column) => Some(index_of(column)?),
            KeyColumn::RowNumber => None,
        };
        let modified_index = options.modified_at.as_deref().map(index_of).transpose()?;
        let mut mapped = Vec::new();
        for (attribute, mapping) in &options.mapping {
            let indexes = mapping
                .columns()
                .into_iter()
                .map(index_of)
                .collect::<Result<Vec<_>, _>>()?;
            let separator = match mapping {
                ColumnMapping::Column(_) => None,
                ColumnMapping::Concat { separator, .. } => Some(separator.clone()),
            };
            mapped.push((attribute.clone(), indexes, separator));
        }
        Ok(Self {
            source: source.to_string(),
            reader,
            origin,
            limit: options.limit,
            key: (key_index, options.key.clone()),
            modified_index,
            mapped,
            seen: HashSet::new(),
            rows_read: 0,
            started,
            done: false,
        })
    }

    /// What reading found, once the stream is read.
    pub fn finish(self) -> SourceStats {
        SourceStats {
            rows_read: self.rows_read,
            detected: self.reader.detected(),
            duration_ms: self.started.elapsed().as_millis() as u64,
        }
    }

    fn next_record(&mut self) -> Result<Option<SourceRecord>, ConnectError> {
        let Some(row) = self.reader.next_row()? else {
            return Ok(None);
        };
        if self.limit.is_some_and(|limit| row.index > limit) {
            return Ok(None);
        }
        let at = |message: String| ConnectError::Format {
            path: self.origin.clone().into(),
            line: row.line,
            message,
        };
        let id = match &self.key {
            (Some(index), KeyColumn::Column(column)) => match &row.values[*index] {
                Some(id) => id.clone(),
                None => return Err(at(format!("empty value in key column {column:?}"))),
            },
            _ => row.index.to_string(),
        };
        if !self.seen.insert(id.clone()) {
            return Err(at(format!("repeated record id {id:?}")));
        }
        let modified_at = match self.modified_index {
            Some(index) => {
                parse_modified_at(row.values[index].as_deref().unwrap_or_default()).map_err(at)?
            }
            None => None,
        };
        let mut values = BTreeMap::new();
        for (attribute, indexes, separator) in &self.mapped {
            let value = match separator {
                None => row.values[indexes[0]].clone().unwrap_or_default(),
                Some(separator) => {
                    let parts: Vec<&str> = indexes
                        .iter()
                        .filter_map(|index| row.values[*index].as_deref())
                        .collect();
                    parts.join(separator)
                }
            };
            values.insert(attribute.clone(), value);
        }
        self.rows_read += 1;
        Ok(Some(SourceRecord {
            key: RecordKey::new(self.source.as_str(), id),
            values,
            modified_at,
        }))
    }
}

impl Iterator for RecordStream<'_> {
    type Item = Result<SourceRecord, ConnectError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        match self.next_record() {
            Ok(Some(record)) => Some(Ok(record)),
            Ok(None) => {
                self.done = true;
                None
            }
            Err(error) => {
                self.done = true;
                Some(Err(error))
            }
        }
    }
}

/// The error for a column that is not in the source, with the columns there
/// are and the closest one.
fn missing_column(origin: &str, column: &str, columns: &[String]) -> ConnectError {
    let suggestion = columns
        .iter()
        .map(|name| (distance(&name.to_lowercase(), &column.to_lowercase()), name))
        .filter(|(distance, name)| *distance <= 2.max(name.chars().count() / 3))
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, name)| name.clone());
    ConnectError::MissingColumn {
        path: origin.into(),
        column: column.to_string(),
        columns: columns.to_vec(),
        suggestion,
    }
}

/// Edit distance between two texts, in characters.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut current = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != *cb);
            current.push(
                (previous[j] + cost)
                    .min(previous[j + 1] + 1)
                    .min(current[j] + 1),
            );
        }
        previous = current;
    }
    previous[b.len()]
}

/// Parses the modification column. An empty value means no date. A date and
/// time with an offset is converted to UTC; one without an offset, or a date
/// alone (at midnight), is taken as UTC.
pub(crate) fn parse_modified_at(text: &str) -> Result<Option<Timestamp>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if let Ok(timestamp) = text.parse::<Timestamp>() {
        return Ok(Some(timestamp));
    }
    let utc = |date_time: civil::DateTime| {
        date_time
            .to_zoned(TimeZone::UTC)
            .ok()
            .map(|zoned| zoned.timestamp())
    };
    for format in NAIVE_DATE_TIME_FORMATS {
        if let Some(timestamp) = civil::DateTime::strptime(format, text).ok().and_then(utc) {
            return Ok(Some(timestamp));
        }
    }
    if let Some(timestamp) = civil::Date::strptime(NAIVE_DATE_FORMAT, text)
        .ok()
        .and_then(|date| utc(date.to_datetime(civil::Time::midnight())))
    {
        return Ok(Some(timestamp));
    }
    Err(format!("cannot read modification date {text:?}"))
}
