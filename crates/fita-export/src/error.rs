use std::path::PathBuf;

/// Why a table could not be written.
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    /// A file or folder could not be created or written.
    #[error("cannot write {path}: {source}")]
    Io {
        /// The file or folder.
        path: PathBuf,
        /// What went wrong.
        source: std::io::Error,
    },
    /// The Parquet writer failed.
    #[error("cannot write {path} as Parquet: {message}")]
    Parquet {
        /// The file.
        path: PathBuf,
        /// What the writer said.
        message: String,
    },
    /// The Excel writer failed.
    #[error("cannot write {path} as Excel: {message}")]
    Xlsx {
        /// The file.
        path: PathBuf,
        /// What the writer said.
        message: String,
    },
    /// The CSV writer failed.
    #[error("cannot write {path} as CSV: {message}")]
    Csv {
        /// The file.
        path: PathBuf,
        /// What the writer said.
        message: String,
    },
}
