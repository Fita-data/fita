//! Running `prefix` on two records.

use fita_core::NormalizedRecord;

use super::Prefix;
use crate::{CaseSensitive, Key};

/// Tells whether `prefix` holds for `left` and `right`.
pub(super) fn evaluate(
    prefix: &Prefix,
    left: &NormalizedRecord,
    right: &NormalizedRecord,
    case: &CaseSensitive,
) -> bool {
    Key::Prefix(prefix.attribute, prefix.length).matches(left, right, case)
}
