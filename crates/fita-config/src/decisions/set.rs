//! The manual decisions of one domain, and the rules a new one must follow.

use fita_core::{Decision, RecordPair};

use super::contradictions;

/// Manual decisions of a domain, loaded from `decisions/<domain>.yaml`.
///
/// A decision names the two source records it is about, not a golden
/// record: a golden record id can be retired when records join or split,
/// a pair of records always means the same.
#[derive(Debug, Clone, PartialEq)]
pub struct DecisionSet {
    /// Domain the decisions apply to.
    pub domain: String,
    /// The decisions, in the order they are written. Loading already
    /// rejects a pair decided twice and decisions that contradict each
    /// other, directly or through other decisions.
    pub decisions: Vec<Decision>,
}

/// Why a decision cannot be added to a [`DecisionSet`]. Pairs are boxed to
/// keep the error small.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DecisionError {
    /// The pair already has a decision: decisions are not changed.
    #[error("{0} already has a decision")]
    AlreadyDecided(Box<RecordPair>),
    /// With the new decision, accepted pairs would put a rejected pair in
    /// one golden record.
    #[error("deciding {pair} this way contradicts other decisions: {rejected} is rejected, but accepted pairs would put it in one golden record")]
    Contradicts {
        /// The pair of the new decision.
        pair: Box<RecordPair>,
        /// A rejected pair the new decision would overrule.
        rejected: Box<RecordPair>,
    },
}

impl DecisionSet {
    /// No decisions yet for `domain`.
    pub fn empty(domain: &str) -> Self {
        Self {
            domain: domain.to_string(),
            decisions: Vec::new(),
        }
    }

    /// Tells whether `pair` already has a decision.
    pub fn contains(&self, pair: &RecordPair) -> bool {
        self.decisions.iter().any(|decision| &decision.pair == pair)
    }

    /// Checks that `decision` can join the others: its pair has no decision
    /// yet, and it contradicts none of them.
    pub fn check(&self, decision: &Decision) -> Result<(), DecisionError> {
        if self.contains(&decision.pair) {
            return Err(DecisionError::AlreadyDecided(Box::new(
                decision.pair.clone(),
            )));
        }
        let mut all: Vec<&Decision> = self.decisions.iter().collect();
        all.push(decision);
        match contradictions(&all).first() {
            Some(&position) => Err(DecisionError::Contradicts {
                pair: Box::new(decision.pair.clone()),
                rejected: Box::new(all[position].pair.clone()),
            }),
            None => Ok(()),
        }
    }
}
