//! The joins and separations of a run, kept so `fita explain` can tell why
//! records are together or apart without running again.

use serde::{Deserialize, Serialize};

use crate::{PairId, RecordKey};

/// A link that joined two records into the same golden record: one edge of
/// the tree that holds its members together.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredLink {
    /// One of the two records.
    pub left: RecordKey,
    /// The other record.
    pub right: RecordKey,
    /// The rule that matched them, or the name manual decisions go by.
    pub rule: String,
    /// Confidence of that rule, between 0 and 1.
    pub confidence: f64,
    /// Whether a rule or a manual decision made it.
    pub kind: LinkKind,
    /// The id of the accepted pair, for a link a decision made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision_id: Option<PairId>,
}

/// What made a [`StoredLink`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkKind {
    /// A merge rule.
    Rule,
    /// A manual `accept` decision.
    Decision,
}

/// Two records a merge rule matched and that were kept apart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockedPair {
    /// One record of the pair.
    pub left: RecordKey,
    /// The other record.
    pub right: RecordKey,
    /// The merge rule that matched them.
    pub rule: String,
    /// Whether a `never_merge` rule or a manual `reject` decision kept
    /// their golden records apart.
    pub by: BlockedBy,
    /// The `never_merge` rule, or the id of the rejected pair.
    pub name: String,
}

/// What kept a [`BlockedPair`] apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BlockedBy {
    /// A `never_merge` rule.
    Rule,
    /// A manual `reject` decision.
    Decision,
}
