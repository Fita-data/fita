//! The measure of `similarity` for values made of words.

use crate::functions::jaro_winkler::jaro_winkler;
use crate::functions::score::Metric;
use crate::functions::token_set::token_set;

/// The higher of Jaro-Winkler and token set: close spellings and the same
/// words in another order both score high. [`Measure::Words`](crate::Measure::Words).
pub(crate) struct Words;

impl Metric for Words {
    fn measure(&self, left: &str, right: &str) -> f64 {
        jaro_winkler(left, right).max(token_set(left, right))
    }
}
