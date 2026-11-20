//! The share of shared words.

use std::collections::BTreeSet;

use crate::functions::score::Metric;

/// The [`Metric`] of `token_set`.
pub(crate) struct TokenSet;

impl Metric for TokenSet {
    fn measure(&self, left: &str, right: &str) -> f64 {
        token_set(left, right)
    }
}

/// The share of the words of the text with fewer words that the other text
/// has too, from 0 to 1. Word order and repeated words do not count, so
/// `ACME IBERIA` and `IBERIA ACME SL` score 1.
pub(crate) fn token_set(a: &str, b: &str) -> f64 {
    let a = words(a);
    let b = words(b);
    let fewer = a.len().min(b.len());
    if fewer == 0 {
        return 0.0;
    }
    a.intersection(&b).count() as f64 / fewer as f64
}

/// The words of a text: runs of letters and digits.
fn words(text: &str) -> BTreeSet<&str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect()
}
