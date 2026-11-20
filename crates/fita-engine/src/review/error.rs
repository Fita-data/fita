use fita_config::DecisionError;
use fita_core::{PairError, PairId, RecordKey, StoreError};

/// Error returned by the review service.
#[derive(Debug, thiserror::Error)]
pub enum ReviewError {
    /// The project has no domain with that name.
    #[error("the project has no domain called {0:?}")]
    UnknownDomain(String),
    /// The store or the decision log failed.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The review queue of the domain has no item with that id.
    #[error("{domain} has no review item {id}; the queue is the one the last run saved")]
    UnknownReviewItem {
        /// Domain whose queue was searched.
        domain: String,
        /// The id asked for.
        id: PairId,
    },
    /// The last run of the domain did not read that record.
    #[error("the last run of {domain} did not read {record}")]
    UnknownRecord {
        /// Domain whose records were searched.
        domain: String,
        /// The record asked for.
        record: RecordKey,
    },
    /// Both records are the same one.
    #[error(transparent)]
    Pair(#[from] PairError),
    /// The decision does not fit with the others: already decided, or a
    /// contradiction.
    #[error(transparent)]
    Decision(#[from] DecisionError),
}
