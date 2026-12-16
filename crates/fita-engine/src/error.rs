use fita_config::LoadError;
use fita_connect::ConnectError;
use fita_core::{IdError, StoreError};
use fita_normalize::PackError;

/// Error returned by a run. The review service has its own,
/// [`crate::ReviewError`].
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    /// The project could not be loaded.
    #[error(transparent)]
    Config(#[from] LoadError),
    /// The project has no domain with that name.
    #[error("the project has no domain called {0:?}")]
    UnknownDomain(String),

    /// No source of the project has that name.
    #[error("the project has no source called {0:?}")]
    UnknownSource(String),

    /// A source asked for belongs to another domain.
    #[error("source {source_name:?} belongs to domain {domain:?}")]
    SourceOfOtherDomain {
        /// The source.
        source_name: String,
        /// Its domain.
        domain: String,
    },
    /// A source could not be read.
    #[error("source {source_name:?}: {error}")]
    Connect {
        /// Name of the source.
        source_name: String,
        /// What went wrong.
        error: ConnectError,
    },
    /// The packs of the project cannot run.
    #[error(transparent)]
    Pack(#[from] PackError),
    /// A golden record id could not be built.
    #[error(transparent)]
    Id(#[from] IdError),
    /// The store failed.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The threads asked for could not be started.
    #[error("cannot start {threads} thread(s): {message}")]
    Threads {
        /// How many were asked for.
        threads: usize,
        /// Why they could not start.
        message: String,
    },
}
