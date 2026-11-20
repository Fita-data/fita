//! What a decision is about: an item of the review queue, or any two
//! records of the last run.

use fita_core::{PairId, RecordKey, RecordPair, Store};

use super::ReviewError;

/// The pair a person decides about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReviewTarget {
    /// A pair of the review queue of the last run, by its id.
    Item(PairId),
    /// Any two records the last run read, named by their keys, whether the
    /// queue has them or not: pairs a `keep_apart` rule never queues, or two
    /// records a rule merged that should be split.
    Records(RecordKey, RecordKey),
}

impl ReviewTarget {
    /// The pair, and the rule that queued it when it is in the queue.
    pub(super) fn resolve(
        self,
        store: &dyn Store,
        domain: &str,
    ) -> Result<(RecordPair, Option<String>), ReviewError> {
        let queue = store.review_items(domain)?;
        match self {
            ReviewTarget::Item(id) => queue
                .into_iter()
                .find(|item| item.id() == id)
                .map(|item| (item.pair, Some(item.rule)))
                .ok_or_else(|| ReviewError::UnknownReviewItem {
                    domain: domain.to_string(),
                    id,
                }),
            ReviewTarget::Records(left, right) => {
                let pair = RecordPair::new(left, right)?;
                check_read(store, domain, &pair)?;
                let rule = queue
                    .into_iter()
                    .find(|item| item.pair == pair)
                    .map(|item| item.rule);
                Ok((pair, rule))
            }
        }
    }
}

/// Fails unless the last run of `domain` read both records of `pair`.
fn check_read(store: &dyn Store, domain: &str, pair: &RecordPair) -> Result<(), ReviewError> {
    let records = store.normalized_records(domain)?;
    for key in [pair.left(), pair.right()] {
        if !records.iter().any(|record| &record.key == key) {
            return Err(ReviewError::UnknownRecord {
                domain: domain.to_string(),
                record: key.clone(),
            });
        }
    }
    Ok(())
}
