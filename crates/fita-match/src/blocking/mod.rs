//! Step 1, candidate pairs: which pairs of records are compared at all.
//!
//! How the pairs are found is a [`Blocking`] strategy. Until blocking is
//! configurable, [`RuleKeys`] blocks on the keys of the deciding (merge and
//! review) rules; a configured `blocking:` would be another strategy.
//!
//! Pairs are never all in memory: each block is expanded, compared and let
//! go, see `decision`.

mod rule_keys;

use fita_config::MatchRule;
use fita_core::RecordView;

use crate::OversizedBlock;

pub(crate) use rule_keys::RuleKeys;

/// Largest group of records sharing a rule's key that is compared pair by
/// pair, unless the project sets `max_block_size`. Larger groups would cost
/// too many comparisons and usually come from a placeholder value, so they
/// are reported and left out.
pub const DEFAULT_MAX_BLOCK_SIZE: usize = 5_000;

/// A pair of record positions, smaller first.
pub(crate) type Pair = (usize, usize);

/// The groups of records each deciding rule compares.
pub(crate) struct Blocks {
    /// One per deciding rule, in rule order.
    pub rules: Vec<RuleBlocks>,
    /// Groups that were not expanded, reported instead.
    pub oversized: Vec<OversizedBlock>,
}

/// The groups of one rule.
pub(crate) struct RuleBlocks {
    /// Groups of two or more records to compare pair by pair, in order of
    /// their first record.
    pub groups: Vec<Vec<usize>>,
    /// The group of each record, by position, if it is in one that is
    /// compared.
    pub group_of: Vec<Option<u32>>,
}

impl Blocks {
    /// Tells whether an earlier rule than `rule` compares the pair, so the
    /// pair is compared there and not again.
    pub(crate) fn compared_before(&self, rule: usize, (left, right): Pair) -> bool {
        self.rules[..rule].iter().any(|earlier| {
            earlier.group_of[left].is_some() && earlier.group_of[left] == earlier.group_of[right]
        })
    }
}

/// A way of finding the groups of records worth comparing.
pub(crate) trait Blocking {
    /// The groups among `records` for `deciding_rules` (merge and review
    /// rules together), leaving out those larger than `max_block_size`.
    fn blocks(
        &self,
        records: &[&dyn RecordView],
        deciding_rules: &[&MatchRule],
        max_block_size: usize,
    ) -> Blocks;
}
