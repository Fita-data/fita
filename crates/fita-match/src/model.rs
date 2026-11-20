//! What matching gives back: clusters, and what kept records apart.

use fita_core::{MatchLink, RecordKey, RecordPair, ReviewItem};

/// A group of records that describe the same entity.
#[derive(Debug, Clone, PartialEq)]
pub struct Cluster {
    /// Positions of the records in the input slice, in ascending order.
    pub members: Vec<usize>,
    /// Links that joined the members, one less than the number of members.
    pub links: Vec<MatchLink>,
}

/// A join that a `never_merge` rule prevented.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockedLink {
    /// One record of the pair a merge rule matched.
    pub left: RecordKey,
    /// The other record of that pair.
    pub right: RecordKey,
    /// The merge rule that matched them.
    pub rule: String,
    /// The `never_merge` rule that kept their groups apart.
    pub never_merge: String,
}

/// A join a merge rule proposed that a manual `reject` decision prevented,
/// the way a `never_merge` rule would.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockedByDecision {
    /// One record of the pair a merge rule matched.
    pub left: RecordKey,
    /// The other record of that pair.
    pub right: RecordKey,
    /// The merge rule that matched them.
    pub rule: String,
    /// The rejected pair that kept their golden records apart.
    pub rejected: RecordPair,
}

/// A group of records sharing the key of a rule that was too large to
/// compare pair by pair. Its values are not kept, as they may be personal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OversizedBlock {
    /// The merge rule whose key the records share.
    pub rule: String,
    /// Number of records in the group.
    pub size: usize,
}

/// What [`crate::cluster`] found.
#[derive(Debug, Clone, PartialEq)]
pub struct Matching {
    /// Every record in exactly one cluster, alone if nothing matched it.
    /// Clusters come out ordered by their first member.
    pub clusters: Vec<Cluster>,
    /// Joins that `never_merge` rules prevented, in the order they were tried.
    pub blocked: Vec<BlockedLink>,
    /// Joins that manual `reject` decisions prevented, in the order they
    /// were tried.
    pub blocked_by_decisions: Vec<BlockedByDecision>,
    /// Pairs left for a person to accept or reject, one item per pair of
    /// records, highest confidence first: pairs a `review` rule matched, and
    /// conflicts, pairs a merge rule matched that a `never_merge` rule kept
    /// apart (with `never_merge` set). Only a rejection, or ending up in the
    /// same golden record, keeps a pair out.
    pub review: Vec<ReviewItem>,
    /// Groups that were not compared because they were too large.
    pub oversized_blocks: Vec<OversizedBlock>,
}
