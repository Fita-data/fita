//! Running `valid` on two records.

use fita_core::RecordView;

use super::Valid;
use crate::functions::both;
use crate::CaseSensitive;

/// Tells whether `valid` holds for `left` and `right`.
pub(super) fn evaluate(
    valid: &Valid,
    left: &dyn RecordView,
    right: &dyn RecordView,
    _case: &CaseSensitive,
) -> bool {
    let attribute = valid.attribute;
    both(left, right, attribute).is_some() && left.is_valid(attribute) && right.is_valid(attribute)
}
