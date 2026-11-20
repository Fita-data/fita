//! Running `suffix` on two records.

use fita_core::NormalizedRecord;

use super::Suffix;
use crate::{CaseSensitive, Key};

/// Tells whether `suffix` holds for `left` and `right`.
pub(super) fn evaluate(
    suffix: &Suffix,
    left: &NormalizedRecord,
    right: &NormalizedRecord,
    case: &CaseSensitive,
) -> bool {
    Key::Suffix(suffix.attribute, suffix.length).matches(left, right, case)
}
