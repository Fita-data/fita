//! Running `different` on two records.

use fita_core::NormalizedRecord;

use super::Different;
use crate::expr::same_text;
use crate::functions::both;
use crate::CaseSensitive;

/// Tells whether `different` holds for `left` and `right`.
pub(super) fn evaluate(
    different: &Different,
    left: &NormalizedRecord,
    right: &NormalizedRecord,
    case: &CaseSensitive,
) -> bool {
    let exact = case.contains(different.attribute);
    match both(left, right, different.attribute) {
        Some((l, r)) => !same_text(l, r, exact),
        None => false,
    }
}
