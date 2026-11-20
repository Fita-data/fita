//! The Levenshtein distance.

use crate::functions::score::Metric;
use crate::Comparison;

/// The [`Metric`] of `levenshtein`.
pub(crate) struct Levenshtein;

impl Metric for Levenshtein {
    fn measure(&self, left: &str, right: &str) -> f64 {
        levenshtein(left, right)
    }

    fn is_distance(&self) -> bool {
        true
    }

    /// A distance compared with a fraction, as a score would be.
    fn hints(&self, written: &str, attribute: &str, comparison: &Comparison) -> Vec<String> {
        if comparison.value.fract() == 0.0 {
            return Vec::new();
        }
        vec![format!(
            "{written} compares a distance like a score: levenshtein counts single character edits, a whole number, and lower is closer, as in levenshtein({attribute}) <= 2"
        )]
    }
}

/// The number of single character insertions, deletions and substitutions
/// that turn one text into the other.
pub(crate) fn levenshtein(a: &str, b: &str) -> f64 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0; b.len() + 1];
    for (i, x) in a.iter().enumerate() {
        current[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let substitution = previous[j] + usize::from(x != y);
            current[j + 1] = substitution.min(previous[j + 1] + 1).min(current[j] + 1);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()] as f64
}
