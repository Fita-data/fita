//! Running `contains` on two records.

use fita_core::NormalizedRecord;

use super::Contains;
use crate::expr::fold;
use crate::functions::both;
use crate::CaseSensitive;

/// Tells whether `contains` holds for `left` and `right`.
pub(super) fn evaluate(
    contains: &Contains,
    left: &NormalizedRecord,
    right: &NormalizedRecord,
    case: &CaseSensitive,
) -> bool {
    let exact = case.contains(contains.attribute);
    match both(left, right, contains.attribute) {
        Some((l, r)) => {
            let (l, r, text) = (fold(l, exact), fold(r, exact), fold(contains.text, exact));
            contains_words(&l, &text) && contains_words(&r, &text)
        }
        None => false,
    }
}

/// Tells whether `needle` is in `text` as whole words: it does not start or
/// end in the middle of a word of `text`. `SL` is in `INVENTADOS SL` but not
/// in `SLOVAK`; `@example.com` is in `ana@example.com`.
fn contains_words(text: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let starts_with_word = needle.chars().next().is_some_and(char::is_alphanumeric);
    let ends_with_word = needle.chars().last().is_some_and(char::is_alphanumeric);
    for (start, _) in text.match_indices(needle) {
        let end = start + needle.len();
        let before = text[..start].chars().next_back();
        let after = text[end..].chars().next();
        let clean_start = !starts_with_word || !before.is_some_and(char::is_alphanumeric);
        let clean_end = !ends_with_word || !after.is_some_and(char::is_alphanumeric);
        if clean_start && clean_end {
            return true;
        }
    }
    false
}
