//! Running `in_list` on two records.

use fita_core::NormalizedRecord;

use super::InList;
use crate::expr::same_text;
use crate::functions::both;
use crate::CaseSensitive;

/// Tells whether `in_list` holds for `left` and `right`.
pub(super) fn evaluate(
    in_list: &InList,
    left: &NormalizedRecord,
    right: &NormalizedRecord,
    case: &CaseSensitive,
) -> bool {
    let exact = case.contains(in_list.attribute);
    match both(left, right, in_list.attribute) {
        Some((l, r)) => {
            let listed = |value: &str| in_list.values.iter().any(|v| same_text(value, v, exact));
            listed(l) && listed(r)
        }
        None => false,
    }
}
