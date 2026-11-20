//! Keys: the part of a value two records must share, which the matcher
//! groups records by.

use fita_core::NormalizedRecord;

use super::case::same_text;
use super::CaseSensitive;

/// A value two records must share: a whole attribute value, or its first or
/// last characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key<'a> {
    /// The whole value of an attribute, from `equal`.
    Whole(&'a str),
    /// The first characters of an attribute value, from `prefix`.
    Prefix(&'a str, usize),
    /// The last characters of an attribute value, from `suffix`.
    Suffix(&'a str, usize),
}

impl<'a> Key<'a> {
    /// The attribute the key is taken from.
    pub fn attribute(&self) -> &'a str {
        match *self {
            Key::Whole(attribute) | Key::Prefix(attribute, _) | Key::Suffix(attribute, _) => {
                attribute
            }
        }
    }

    /// Tells whether both records have a value and share this key, with
    /// regard to case only when the attribute is in `case`.
    pub fn matches(
        &self,
        left: &NormalizedRecord,
        right: &NormalizedRecord,
        case: &CaseSensitive,
    ) -> bool {
        match (self.of(left), self.of(right)) {
            (Some(l), Some(r)) => same_text(l, r, case.contains(self.attribute())),
            _ => false,
        }
    }

    /// The key of `record` as a matcher groups it: in lower case, unless the
    /// attribute is in `case`, so that records sharing the key get the same
    /// text.
    pub fn group_text(&self, record: &NormalizedRecord, case: &CaseSensitive) -> Option<String> {
        let key = self.of(record)?;
        Some(if case.contains(self.attribute()) {
            key.to_string()
        } else {
            key.to_lowercase()
        })
    }

    /// The part of the record's value this key compares, as written, or
    /// `None` when the record has no value. A value shorter than the length
    /// is used whole.
    pub fn of<'r>(&self, record: &'r NormalizedRecord) -> Option<&'r str> {
        let value = record
            .value(self.attribute())
            .filter(|value| !value.is_empty())?;
        Some(match *self {
            Key::Whole(_) => value,
            Key::Prefix(_, length) => first_chars(value, length),
            Key::Suffix(_, length) => last_chars(value, length),
        })
    }
}

/// The first `length` characters of `value`, or all of it when shorter.
fn first_chars(value: &str, length: usize) -> &str {
    match value.char_indices().nth(length) {
        Some((end, _)) => &value[..end],
        None => value,
    }
}

/// The last `length` characters of `value`, or all of it when shorter.
fn last_chars(value: &str, length: usize) -> &str {
    let count = value.chars().count();
    if count <= length {
        return value;
    }
    value
        .char_indices()
        .nth(count - length)
        .map_or(value, |(start, _)| &value[start..])
}
