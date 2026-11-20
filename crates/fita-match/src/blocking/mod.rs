//! Step 1, candidate pairs: which pairs of records are compared at all.
//!
//! How the pairs are found is a [`Blocking`] strategy. Until blocking is
//! configurable, [`RuleKeys`] blocks on the keys of the deciding (merge and
//! review) rules; a configured `blocking:` would be another strategy.

mod rule_keys;

use fita_config::MatchRule;
use fita_core::NormalizedRecord;

use crate::OversizedBlock;

pub(crate) use rule_keys::RuleKeys;

/// Largest group of records sharing a rule's key that is compared pair by
/// pair. Larger groups would cost too many comparisons and usually come from
/// a placeholder value, so they are reported and left out.
pub const MAX_BLOCK_SIZE: usize = 500;

/// A pair of record positions, smaller first.
pub(crate) type Pair = (usize, usize);

/// The pairs to compare, and the groups too large to expand.
pub(crate) struct Candidates {
    /// Every pair once, sorted.
    pub pairs: Vec<Pair>,
    /// Groups that were not expanded, reported instead.
    pub oversized: Vec<OversizedBlock>,
}

/// A way of finding the pairs of records worth comparing.
pub(crate) trait Blocking {
    /// The candidate pairs among `records` for `deciding_rules` (merge and
    /// review rules together).
    fn candidates(&self, records: &[NormalizedRecord], deciding_rules: &[&MatchRule])
        -> Candidates;
}
