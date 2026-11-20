//! Reading the values a function compares.

use fita_core::NormalizedRecord;

/// The values of `attribute` in both records, or `None` if either is empty.
///
/// Normalized records leave empty values out; an empty string is treated the
/// same way in case a caller builds records by hand.
pub(crate) fn both<'a>(
    left: &'a NormalizedRecord,
    right: &'a NormalizedRecord,
    attribute: &str,
) -> Option<(&'a str, &'a str)> {
    let left = left.value(attribute).filter(|value| !value.is_empty())?;
    let right = right.value(attribute).filter(|value| !value.is_empty())?;
    Some((left, right))
}
