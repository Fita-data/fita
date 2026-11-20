//! The review queue of a run: pairs proposed while clustering, kept if
//! they are still undecided once every group is final.

use std::collections::HashMap;

use fita_config::MatchRule;
use fita_core::{NormalizedRecord, RecordPair, ReviewItem};

use super::constraints::CannotLink;
use super::groups::Groups;
use crate::decision::Edge;

/// A pair that may go to review. `rule` indexes the deciding rules;
/// `never_merge` names the rule that blocked a merge rule's pair.
struct Candidate {
    left: usize,
    right: usize,
    rule: usize,
    never_merge: Option<String>,
}

/// Pairs proposed for review while clustering.
#[derive(Default)]
pub(crate) struct ReviewQueue {
    candidates: Vec<Candidate>,
}

impl ReviewQueue {
    /// Proposes the pair of `edge`, with the `never_merge` rule it conflicts
    /// with, if any.
    pub(crate) fn propose(&mut self, edge: &Edge, never_merge: Option<String>) {
        self.candidates.push(Candidate {
            left: edge.left,
            right: edge.right,
            rule: edge.rule,
            never_merge,
        });
    }

    /// The proposed pairs still worth a person's time, highest confidence
    /// first, then by pair: those whose records ended up in different
    /// groups that no constraint settles. Groups are final by now, so
    /// whether two of them are settled is worked out once per pair of
    /// groups.
    pub(crate) fn resolve(
        self,
        records: &[NormalizedRecord],
        deciding_rules: &[&MatchRule],
        constraints: &[&dyn CannotLink],
        groups: &mut Groups,
    ) -> Vec<ReviewItem> {
        let mut settled: HashMap<(usize, usize), bool> = HashMap::new();
        let mut items = Vec::new();
        for candidate in self.candidates {
            let (a, b) = (groups.root(candidate.left), groups.root(candidate.right));
            if a == b {
                continue; // one golden record already, through another link
            }
            let key = (a.min(b), a.max(b));
            let is_settled = match settled.get(&key) {
                Some(&known) => known,
                None => {
                    let known = constraints
                        .iter()
                        .any(|constraint| constraint.settles(groups, records, a, b));
                    settled.insert(key, known);
                    known
                }
            };
            if is_settled {
                continue;
            }
            let rule = deciding_rules[candidate.rule];
            // Two different positions: always a valid pair.
            let Ok(pair) = RecordPair::new(
                records[candidate.left].key.clone(),
                records[candidate.right].key.clone(),
            ) else {
                continue;
            };
            items.push(ReviewItem {
                pair,
                rule: rule.name.clone(),
                confidence: rule.confidence,
                never_merge: candidate.never_merge,
            });
        }
        items.sort_by(|a, b| {
            b.confidence
                .total_cmp(&a.confidence)
                .then_with(|| a.pair.cmp(&b.pair))
        });
        items
    }
}
