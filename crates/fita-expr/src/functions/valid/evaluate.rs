//! Running `valid` on two records.

use fita_core::NormalizedRecord;

use super::Valid;
use crate::functions::both;
use crate::CaseSensitive;

/// Tells whether `valid` holds for `left` and `right`.
pub(super) fn evaluate(
    valid: &Valid,
    left: &NormalizedRecord,
    right: &NormalizedRecord,
    _case: &CaseSensitive,
) -> bool {
    let attribute = valid.attribute;
    both(left, right, attribute).is_some() && left.is_valid(attribute) && right.is_valid(attribute)
}
