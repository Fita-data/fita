use std::path::PathBuf;

use crate::RecordKey;

/// Error returned when an id cannot be built or parsed: a
/// [`crate::MasterId`], a [`crate::RecordKey`] or a [`crate::PairId`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IdError {
    /// The prefix is empty or has characters other than lowercase ASCII letters and digits.
    #[error("invalid master id prefix {0:?}, use lowercase letters and digits")]
    InvalidPrefix(String),
    /// Master id numbers start at 1.
    #[error("master id number must be 1 or greater")]
    ZeroNumber,
    /// The text does not look like `prefix_00001`.
    #[error("invalid master id {0:?}, expected something like cus_00001")]
    InvalidFormat(String),
    /// The text does not look like `source/id`.
    #[error("invalid record {0:?}, expected source/id such as crm/C-1")]
    InvalidRecordKey(String),
    /// The text is not 12 lowercase hexadecimal digits.
    #[error(
        "invalid pair id {0:?}, expected 12 characters from 0-9 and a-f, such as 8f13805256f7"
    )]
    InvalidPairId(String),
}

/// Error returned when a [`crate::RecordPair`] cannot be built.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PairError {
    /// Both records of the pair are the same one.
    #[error("a pair needs two different records, {0} is given twice")]
    SameRecord(RecordKey),
}

/// Error returned by a [`crate::Store`] implementation.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// Reading or writing a file failed.
    #[error("cannot access {path}: {source}")]
    Io {
        /// File or directory involved.
        path: PathBuf,
        /// Underlying error.
        source: std::io::Error,
    },
    /// Stored data could not be encoded or decoded.
    #[error("invalid stored data in {path}: {message}")]
    Corrupt {
        /// File involved.
        path: PathBuf,
        /// What went wrong.
        message: String,
    },
}
