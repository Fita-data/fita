//! What a rule does, as written in `action:` and `on_conflict:`.

use crate::model::{OnConflict, RuleAction};

/// Parses `action:`. Without one, a rule merges.
pub(crate) fn parse_action(text: Option<&str>) -> Result<RuleAction, String> {
    match text {
        None | Some("merge") => Ok(RuleAction::Merge),
        Some("review") => Ok(RuleAction::Review),
        Some("never_merge") => Ok(RuleAction::NeverMerge),
        Some(other) => Err(format!(
            "unknown action {other:?}, use merge, review or never_merge"
        )),
    }
}

/// Parses `on_conflict:`. Without one, conflicts go to review.
pub(crate) fn parse_on_conflict(text: Option<&str>) -> Result<OnConflict, String> {
    match text {
        None | Some("review") => Ok(OnConflict::Review),
        Some("keep_apart") => Ok(OnConflict::KeepApart),
        Some(other) => Err(format!(
            "unknown on_conflict {other:?}, use review or keep_apart"
        )),
    }
}
