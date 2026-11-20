//! Running `empty` on two records.

use fita_core::NormalizedRecord;

use super::Empty;
use crate::functions::both;
use crate::CaseSensitive;

/// Tells whether `empty` holds for `left` and `right`.
pub(super) fn evaluate(
    empty: &Empty,
    left: &NormalizedRecord,
    right: &NormalizedRecord,
    _case: &CaseSensitive,
) -> bool {
    both(left, right, empty.attribute).is_none()
}
