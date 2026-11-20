//! Finds records that describe the same entity and groups them.
//!
//! Matching runs in three steps, as described in `docs/ARCHITECTURE.md`:
//!
//! 1. **Candidate pairs.** Until blocking is supported, the `equal`,
//!    `prefix` and `suffix` conditions of each merge or review rule act as
//!    its blocking key: only records that share those values are compared.
//!    Records that cannot satisfy a `valid` condition of the rule are left
//!    out first. A group larger than [`MAX_BLOCK_SIZE`] is not expanded and
//!    is reported instead. Pairs are deduplicated across rules.
//! 2. **Decision.** For each pair, merge and review rules are tried in
//!    order and the first one whose conditions hold decides, and gets the
//!    credit: a merge rule joins the pair, a review rule sends it to review.
//! 3. **Clustering.** Manual `accept` decisions are joined first, ahead of
//!    every rule. Union-find then joins the decided pairs, highest
//!    confidence first. A join is skipped when a `never_merge` rule or a
//!    manual `reject` decision holds for any record of one side and any
//!    record of the other, so a chain such as A~B, B~C never puts A and C
//!    together when either keeps them apart. Last come the pairs for a
//!    person to review: pairs a review rule matched, and conflicts, pairs a
//!    merge rule matched that a `never_merge` rule kept apart. Only a
//!    rejection, or ending up in the same golden record, keeps a pair out.
//!
//! Each step has its module: `blocking` (a `Blocking` strategy),
//! `decision` and `clustering`. This file only runs them in order.

mod blocking;
mod clustering;
mod decision;
mod model;
mod rules;

use fita_config::MatchRule;
use fita_core::{Decision, NormalizedRecord};

use crate::blocking::{Blocking, RuleKeys};
use crate::rules::RulesByAction;

pub use blocking::MAX_BLOCK_SIZE;
/// Kept here for callers of `fita_match::UnionFind`; it lives in `fita-core`.
pub use fita_core::UnionFind;
pub use model::{BlockedByDecision, BlockedLink, Cluster, Matching, OversizedBlock};

/// Groups `records` into clusters with `rules`, with no manual decisions.
/// See the crate documentation for the steps.
pub fn cluster(records: &[NormalizedRecord], rules: &[MatchRule]) -> Matching {
    cluster_with(records, rules, &[])
}

/// Groups `records` into clusters with `rules`, applying `decisions` ahead
/// of every rule. See the crate documentation for the steps.
pub fn cluster_with(
    records: &[NormalizedRecord],
    rules: &[MatchRule],
    decisions: &[Decision],
) -> Matching {
    let rules = RulesByAction::new(rules);
    let candidates = RuleKeys.candidates(records, &rules.deciding);
    let edges = decision::decide(records, &rules.deciding, &candidates.pairs);
    let result = clustering::cluster(records, &rules.deciding, &rules.never, &edges, decisions);
    Matching {
        clusters: result.clusters,
        blocked: result.blocked,
        blocked_by_decisions: result.blocked_by_decisions,
        review: result.review,
        oversized_blocks: candidates.oversized,
    }
}
