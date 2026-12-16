use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::RecordPair;

/// What a person decided about a pair of records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// The two records are the same entity: they go in the same golden
    /// record, whatever the rules say, `never_merge` rules included.
    Accept,
    /// The two records are different entities: they never go in the same
    /// golden record, whatever the rules say, not even through other records.
    Reject,
}

impl Verdict {
    /// The word this verdict is written with: `accept` or `reject`.
    pub fn word(self) -> &'static str {
        match self {
            Verdict::Accept => "accept",
            Verdict::Reject => "reject",
        }
    }
}

/// A manual decision about a pair of records. Decisions win over every
/// rule and are applied on the next run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Decision {
    /// The two records.
    pub pair: RecordPair,
    /// What was decided.
    pub verdict: Verdict,
    /// The rule that sent the pair to review, when it came from the queue.
    pub rule: Option<String>,
    /// When it was decided, if known. Decisions written by hand may leave it
    /// out.
    pub decided_at: Option<Timestamp>,
    /// Why, in the words of the person who decided.
    pub note: Option<String>,
    /// Who decided, such as the name in `git config user.name`, if known.
    pub decided_by: Option<String>,
}
