//! Running a score condition on two records.

use fita_core::RecordView;

use super::Score;
use crate::expr::fold;
use crate::functions::both;
use crate::CaseSensitive;

/// Tells whether the measure of the two values passes the comparison.
/// Both records need a value.
pub(super) fn evaluate(
    score: &Score,
    left: &dyn RecordView,
    right: &dyn RecordView,
    case: &CaseSensitive,
) -> bool {
    let exact = case.contains(score.attribute);
    match both(left, right, score.attribute) {
        Some((l, r)) => {
            let measured = score.function.measure(&fold(l, exact), &fold(r, exact));
            score.comparison.holds(measured)
        }
        None => false,
    }
}

/// The measure of the two values, when both records have one.
pub(super) fn measure(
    score: &Score,
    left: &dyn RecordView,
    right: &dyn RecordView,
    case: &CaseSensitive,
) -> Option<f64> {
    let exact = case.contains(score.attribute);
    let (l, r) = both(left, right, score.attribute)?;
    Some(score.function.measure(&fold(l, exact), &fold(r, exact)))
}
