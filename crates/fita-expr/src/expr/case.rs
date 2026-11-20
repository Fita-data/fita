//! Whether case matters when two values are compared.

use std::borrow::Cow;
use std::collections::BTreeSet;

/// The attributes whose values rules compare with their case. By default
/// there are none, so `Madrid` and `MADRID` are the same city.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CaseSensitive(BTreeSet<String>);

impl CaseSensitive {
    /// A set with the given attributes.
    pub fn new<S: Into<String>>(attributes: impl IntoIterator<Item = S>) -> Self {
        Self(attributes.into_iter().map(Into::into).collect())
    }

    /// Tells whether rules compare `attribute` with its case.
    pub fn contains(&self, attribute: &str) -> bool {
        self.0.contains(attribute)
    }
}

/// Tells whether two texts are the same, with or without regard to upper
/// and lower case, without building lower case copies.
pub(crate) fn same_text(left: &str, right: &str, case_sensitive: bool) -> bool {
    if case_sensitive || left == right {
        return left == right;
    }
    left.chars()
        .flat_map(char::to_lowercase)
        .eq(right.chars().flat_map(char::to_lowercase))
}

/// `text` in lower case, unless case matters.
pub(crate) fn fold(text: &str, case_sensitive: bool) -> Cow<'_, str> {
    if case_sensitive {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(text.to_lowercase())
    }
}
