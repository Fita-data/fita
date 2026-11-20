//! Running `equal` on two records.

use fita_core::NormalizedRecord;

use super::Equal;
use crate::{CaseSensitive, Key};

/// Tells whether `equal` holds for `left` and `right`.
pub(super) fn evaluate(
    equal: &Equal,
    left: &NormalizedRecord,
    right: &NormalizedRecord,
    case: &CaseSensitive,
) -> bool {
    Key::Whole(equal.attribute).matches(left, right, case)
}
