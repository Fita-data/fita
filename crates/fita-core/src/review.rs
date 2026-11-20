use serde::{Deserialize, Serialize};

use crate::{PairId, RecordPair};

/// A pair of records waiting for a person to accept or reject it.
///
/// A pair gets here in two ways: a `review` rule matched it, or a merge
/// rule matched it and a `never_merge` rule kept it apart. The second is a
/// conflict between rules: until someone decides, the `never_merge` rule
/// wins.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReviewItem {
    /// The two records.
    pub pair: RecordPair,
    /// The rule that matched them: a `review` rule, or the merge rule of a
    /// conflict.
    pub rule: String,
    /// Confidence configured for that rule, between 0 and 1. Items with a
    /// higher confidence are listed first.
    pub confidence: f64,
    /// For a conflict, the `never_merge` rule that kept the pair apart
    /// against `rule`. `None` for a pair a `review` rule sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub never_merge: Option<String>,
}

impl ReviewItem {
    /// Id of the item, which is the id of its pair.
    pub fn id(&self) -> PairId {
        self.pair.id()
    }
}
