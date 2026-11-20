//! Decisions that cannot all hold together.

use std::collections::HashMap;

use fita_core::{Decision, RecordKey, UnionFind, Verdict};

/// The position of every rejection whose two records the accepted pairs
/// of `decisions` put in one golden record, directly or through other
/// records. Order does not matter: together they cannot all hold.
pub(crate) fn contradictions(decisions: &[&Decision]) -> Vec<usize> {
    let mut ids: HashMap<&RecordKey, usize> = HashMap::new();
    let mut pairs = Vec::with_capacity(decisions.len());
    for decision in decisions {
        let next = ids.len();
        let left = *ids.entry(decision.pair.left()).or_insert(next);
        let next = ids.len();
        let right = *ids.entry(decision.pair.right()).or_insert(next);
        pairs.push((left, right));
    }
    let mut joined = UnionFind::new(ids.len());
    for (decision, &(left, right)) in decisions.iter().zip(&pairs) {
        if decision.verdict == Verdict::Accept {
            joined.union(left, right);
        }
    }
    let mut found = Vec::new();
    for (position, (decision, &(left, right))) in decisions.iter().zip(&pairs).enumerate() {
        if decision.verdict == Verdict::Reject && joined.find(left) == joined.find(right) {
            found.push(position);
        }
    }
    found
}
