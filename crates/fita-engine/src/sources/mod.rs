//! Step 1, reading: the records of every source of a domain.
//!
//! Each kind of connector has a [`SourceReader`], the strategy that reads
//! it, and [`reader_for`] picks it: the factory. To read a new kind of
//! source, add its reader in a file here and its arm in [`reader_for`].

mod csv;

use fita_config::{Connector, Source};
use fita_connect::ConnectError;
use fita_core::SourceRecord;

use crate::EngineError;

/// Reads the records of one kind of source.
pub(crate) trait SourceReader {
    /// Reads every record of `source`, mapped to the attributes of its domain.
    fn read(&self, source: &Source) -> Result<Vec<SourceRecord>, ConnectError>;
}

/// The reader for a connector.
pub(crate) fn reader_for(connector: &Connector) -> &'static dyn SourceReader {
    match connector {
        Connector::Csv { .. } => &csv::CsvReader,
    }
}

/// Reads every source in the order given, which is sorted by name.
pub(crate) fn read_sources(sources: &[&Source]) -> Result<Vec<SourceRecord>, EngineError> {
    let mut records = Vec::new();
    for source in sources {
        let read = reader_for(&source.connector)
            .read(source)
            .map_err(|error| EngineError::Connect {
                source_name: source.name.clone(),
                error,
            })?;
        records.extend(read);
    }
    Ok(records)
}
