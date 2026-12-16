//! Running `equal` on two records.

use fita_core::RecordView;

use super::Equal;
use crate::{CaseSensitive, Key};

/// Tells whether `equal` holds for `left` and `right`.
pub(super) fn evaluate(
    equal: &Equal,
    left: &dyn RecordView,
    right: &dyn RecordView,
    case: &CaseSensitive,
) -> bool {
    Key::Whole(equal.attribute).matches(left, right, case)
}
