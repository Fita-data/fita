//! Step 1, reading: the records of every source of a domain.
//!
//! Each kind of connector has a file here that opens it as a [`RowReader`],
//! and [`open`] picks it. The rows of every reader become records the same
//! way, in [`fita_connect::read_records`]. To read a new kind of source, add
//! its file here and its arm in [`open`].

mod check;
mod csv;
mod postgres;
mod xlsx;

use fita_config::{Connector, Mapping, Source};
use fita_connect::{
    ColumnMapping, ConnectError, KeyColumn, RecordOptions, RecordStream, RowReader, SourceStats,
};
use fita_core::SourceRecord;
use serde::Serialize;

use crate::EngineError;

pub use check::{check_sources, SourceProblem};
pub use fita_config::ROW_KEY;

/// Opens `source` to read its rows, with the reader of its connector. A
/// database reads at most `limit` rows; files stop where the records do.
pub(crate) fn open(
    source: &Source,
    limit: Option<u64>,
) -> Result<Box<dyn RowReader>, ConnectError> {
    open_connector(&source.connector, source.pack.as_deref(), limit)
}

/// Opens `connector` to read its rows, for a source that has no file in the
/// project yet, such as one `fita init --from` is about to write. `pack` is
/// the pack of its country, if known, a hint to guess the encoding of a
/// text file. A database reads at most `limit` rows.
pub fn open_connector(
    connector: &Connector,
    pack: Option<&str>,
    limit: Option<u64>,
) -> Result<Box<dyn RowReader>, ConnectError> {
    match connector {
        Connector::Csv {
            path,
            separator,
            encoding,
            header_row,
            quote,
        } => csv::open(
            pack,
            &csv::Csv {
                path,
                separator: *separator,
                encoding: encoding.as_deref(),
                header_row: *header_row,
                quote: *quote,
            },
        ),
        Connector::Xlsx {
            path,
            sheet,
            header_row,
            range,
        } => xlsx::open(path, sheet.as_ref(), *header_row, range.as_deref()),
        Connector::Postgres {
            url,
            select,
            fetch_size,
            statement_timeout,
        } => postgres::open(
            &postgres::Postgres {
                url,
                select,
                fetch_size: *fetch_size,
                statement_timeout: *statement_timeout,
            },
            limit,
        ),
    }
}

/// What reading one source found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SourceReport {
    /// Name of the source.
    pub name: String,
    /// Counts and what was detected.
    #[serde(flatten)]
    pub stats: SourceStats,
}

/// How the rows of `source` become records.
pub(crate) fn record_options(source: &Source, limit: Option<u64>) -> RecordOptions {
    RecordOptions {
        key: if source.key == ROW_KEY {
            KeyColumn::RowNumber
        } else {
            KeyColumn::Column(source.key.clone())
        },
        modified_at: source.modified_at.clone(),
        mapping: source
            .mapping
            .iter()
            .map(|(attribute, mapping)| {
                let mapping = match mapping {
                    Mapping::Column(column) => ColumnMapping::Column(column.clone()),
                    Mapping::Concat { columns, separator } => ColumnMapping::Concat {
                        columns: columns.clone(),
                        separator: separator.clone(),
                    },
                };
                (attribute.clone(), mapping)
            })
            .collect(),
        limit,
    }
}

/// Reads every source in the order given, which is sorted by name, and
/// hands its records to `each` in chunks of at most `chunk`, so they are
/// never all in memory. Returns what was read from each source.
pub(crate) fn stream_sources(
    sources: &[&Source],
    chunk: usize,
    mut each: impl FnMut(Vec<SourceRecord>) -> Result<(), EngineError>,
) -> Result<Vec<SourceReport>, EngineError> {
    let mut reports = Vec::new();
    for source in sources {
        let connect = |error| EngineError::Connect {
            source_name: source.name.clone(),
            error,
        };
        let started = std::time::Instant::now();
        let mut reader = open(source, None).map_err(connect)?;
        let options = record_options(source, None);
        let mut stream =
            RecordStream::new(&source.name, reader.as_mut(), &options).map_err(connect)?;
        loop {
            let records = stream
                .by_ref()
                .take(chunk)
                .collect::<Result<Vec<_>, _>>()
                .map_err(connect)?;
            if records.is_empty() {
                break;
            }
            each(records)?;
        }
        let mut stats = stream.finish();
        // From opening, so a database counts its connection too.
        stats.duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        reports.push(SourceReport {
            name: source.name.clone(),
            stats,
        });
    }
    Ok(reports)
}
