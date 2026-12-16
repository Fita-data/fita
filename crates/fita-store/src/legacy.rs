//! The state of Fita before 0.1: one pretty JSON array per kind of record.
//! Kept to read projects run with an older version; the next run writes the
//! current format and only then removes these files.

use std::fs;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use fita_core::StoreError;
use serde::de::DeserializeOwned;

/// The files of the old state, by kind of record.
pub(crate) const SOURCE_RECORDS: &str = "source_records.json";
pub(crate) const NORMALIZED_RECORDS: &str = "normalized_records.json";
pub(crate) const MASTER_RECORDS: &str = "master_records.json";
pub(crate) const REVIEW_ITEMS: &str = "review_items.json";

/// Every file of the old state.
pub(crate) const FILES: [&str; 4] = [
    SOURCE_RECORDS,
    NORMALIZED_RECORDS,
    MASTER_RECORDS,
    REVIEW_ITEMS,
];

/// Reads one old file of `dir`, empty when it does not exist.
pub(crate) fn read<T: DeserializeOwned>(dir: &Path, name: &str) -> Result<Vec<T>, StoreError> {
    let path = dir.join(name);
    let file = match fs::File::open(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(source) => return Err(StoreError::Io { path, source }),
    };
    serde_json::from_reader(BufReader::new(file)).map_err(|error| StoreError::Corrupt {
        path,
        message: error.to_string(),
    })
}

/// The old files that exist in `dir`.
pub(crate) fn existing(dir: &Path) -> Vec<PathBuf> {
    FILES
        .iter()
        .map(|name| dir.join(name))
        .filter(|path| path.is_file())
        .collect()
}
