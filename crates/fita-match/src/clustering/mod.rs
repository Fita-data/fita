//! Step 3, clustering: which decided pairs end up in the same group.
//!
//! 1. Manual `accept` decisions join their records first, as infinite
//!    weight edges that no rule can stop.
//! 2. The pairs merge rules decided are joined, highest confidence first,
//!    unless a cannot-link constraint holds between the two groups: a
//!    `never_merge` rule or a manual `reject` decision, checked between
//!    every record of each group, so a chain cannot join what one keeps
//!    apart.
//! 3. Pairs for a person are queued last, once every group is final: pairs
//!    a `review` rule matched, and conflicts, pairs a merge rule matched
//!    that a `never_merge` rule kept apart.
//!
//! Each part has its module: `groups` (the sets being built), `constraints`
//! (what keeps groups apart), `manual` (the decisions of this run) and
//! `review` (the queue).

mod constraints;
mod groups;
mod manual;
mod review;

use fita_config::{MatchRule, RuleAction, MANUAL_RULE};
use fita_core::{Decision, MatchLink, RecordView, ReviewItem};

use crate::decision::Edge;
use crate::{BlockedByDecision, BlockedLink, Cluster};
use constraints::{Blocker, CannotLink, NeverMergeRules};
use groups::Groups;
use manual::ManualDecisions;
use review::ReviewQueue;

/// What clustering found.
pub(crate) struct Clustered {
    pub clusters: Vec<Cluster>,
    pub blocked: Vec<BlockedLink>,
    pub blocked_by_decisions: Vec<BlockedByDecision>,
    pub review: Vec<ReviewItem>,
}

/// Runs the steps described above. `edges` index `deciding_rules` and come
/// sorted.
pub(crate) fn cluster(
    records: &[&dyn RecordView],
    deciding_rules: &[&MatchRule],
    never_rules: &[&MatchRule],
    edges: &[Edge],
    decisions: &[Decision],
) -> Clustered {
    let manual = ManualDecisions::new(records, decisions);
    let never = NeverMergeRules::new(never_rules);
    // Rules first: a never_merge rule is the reason a conflict is reported.
    let constraints: [&dyn CannotLink; 2] = [&never, manual.rejections()];

    let mut groups = Groups::new(records.len());
    for &(left, right) in manual.accepted() {
        if groups.join(left, right) {
            groups.add_link(left, link(records, left, right, MANUAL_RULE, 1.0));
        }
    }

    let mut blocked = Vec::new();
    let mut blocked_by_decisions = Vec::new();
    let mut queue = ReviewQueue::default();
    for edge in edges {
        let rule = deciding_rules[edge.rule];
        if rule.action == RuleAction::Review {
            queue.propose(edge, None);
            continue;
        }
        let (left, right) = (groups.root(edge.left), groups.root(edge.right));
        if left == right {
            continue;
        }
        match first_blocker(&constraints, &mut groups, records, left, right) {
            None => {
                groups.join(left, right);
                let found = link(records, edge.left, edge.right, &rule.name, rule.confidence);
                groups.add_link(edge.left, found);
            }
            Some(Blocker::Rule(never_merge)) => {
                blocked.push(BlockedLink {
                    left: records[edge.left].key().clone(),
                    right: records[edge.right].key().clone(),
                    rule: rule.name.clone(),
                    never_merge: never_merge.clone(),
                });
                // The rules disagree: a person settles it.
                queue.propose(edge, Some(never_merge));
            }
            Some(Blocker::Rejection(rejected)) => blocked_by_decisions.push(BlockedByDecision {
                left: records[edge.left].key().clone(),
                right: records[edge.right].key().clone(),
                rule: rule.name.clone(),
                rejected,
            }),
        }
    }

    let review = queue.resolve(records, deciding_rules, &constraints, &mut groups);
    Clustered {
        clusters: groups.into_clusters(),
        blocked,
        blocked_by_decisions,
        review,
    }
}

/// The first constraint, in order, that keeps the two groups apart.
fn first_blocker(
    constraints: &[&dyn CannotLink],
    groups: &mut Groups,
    records: &[&dyn RecordView],
    left_root: usize,
    right_root: usize,
) -> Option<Blocker> {
    constraints
        .iter()
        .find_map(|constraint| constraint.blocker(groups, records, left_root, right_root))
}

fn link(
    records: &[&dyn RecordView],
    left: usize,
    right: usize,
    rule: &str,
    confidence: f64,
) -> MatchLink {
    MatchLink {
        left: records[left].key().clone(),
        right: records[right].key().clone(),
        rule: rule.to_string(),
        confidence,
    }
}
