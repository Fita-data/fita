//! The manual decisions of a run, by position of their records.

use std::collections::HashMap;

use fita_core::{Decision, NormalizedRecord, RecordKey, Verdict};

use super::constraints::Rejections;

/// Accepted pairs to join first, and rejected pairs to keep apart.
/// Decisions about a record this run did not read are left out: they stay
/// in the project and apply again when the record comes back.
pub(crate) struct ManualDecisions {
    accepted: Vec<(usize, usize)>,
    rejections: Rejections,
}

impl ManualDecisions {
    pub(crate) fn new(records: &[NormalizedRecord], decisions: &[Decision]) -> Self {
        let mut manual = Self {
            accepted: Vec::new(),
            rejections: Rejections::default(),
        };
        if decisions.is_empty() {
            return manual;
        }
        let position: HashMap<&RecordKey, usize> = records
            .iter()
            .enumerate()
            .map(|(index, record)| (&record.key, index))
            .collect();
        for decision in decisions {
            let (Some(&left), Some(&right)) = (
                position.get(decision.pair.left()),
                position.get(decision.pair.right()),
            ) else {
                continue;
            };
            match decision.verdict {
                Verdict::Accept => manual.accepted.push((left, right)),
                Verdict::Reject => manual.rejections.add(left, right),
            }
        }
        manual
    }

    /// Accepted pairs, in the order they were decided.
    pub(crate) fn accepted(&self) -> &[(usize, usize)] {
        &self.accepted
    }

    /// Rejected pairs, as a cannot-link constraint.
    pub(crate) fn rejections(&self) -> &Rejections {
        &self.rejections
    }
}
