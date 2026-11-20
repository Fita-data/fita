//! The rules of a run, by what they do.

use fita_config::{MatchRule, RuleAction};

/// The rules of a run, split by what they do, each in the order they are
/// written.
pub(crate) struct RulesByAction<'a> {
    /// Merge and review rules together, in the order they are written: the
    /// first one whose conditions hold decides a pair, whichever of the two
    /// it is.
    pub deciding: Vec<&'a MatchRule>,
    /// Rules that keep records apart.
    pub never: Vec<&'a MatchRule>,
}

impl<'a> RulesByAction<'a> {
    /// Sorts `rules` by their action, keeping their order.
    pub(crate) fn new(rules: &'a [MatchRule]) -> Self {
        Self {
            deciding: rules
                .iter()
                .filter(|rule| rule.action != RuleAction::NeverMerge)
                .collect(),
            never: rules
                .iter()
                .filter(|rule| rule.action == RuleAction::NeverMerge)
                .collect(),
        }
    }
}
