//! Reasoning about two conditions of one rule: whether they can never hold
//! together, or whether one already requires the other. These rules are
//! about pairs of functions, so they live together here rather than in the
//! folder of either function.

use super::same_text;
use super::Condition;

/// Tells whether `this` and `other` can never hold for the same pair. See
/// [`Condition::contradicts`].
pub(crate) fn contradicts(this: &Condition, other: &Condition) -> bool {
    use Condition::{Different, Empty, Equal, InList, Score};
    if this.attributes() != other.attributes() {
        return false;
    }
    match (this, other) {
        (Equal(_), Different(_)) | (Different(_), Equal(_)) => true,
        (Empty(_), Empty(_)) => false,
        // Every other function needs both values.
        (Empty(_), _) | (_, Empty(_)) => true,
        (
            Equal(_),
            Score {
                function,
                comparison,
                ..
            },
        )
        | (
            Score {
                function,
                comparison,
                ..
            },
            Equal(_),
        ) => !comparison.holds(function.of_equal_values()),
        (
            Score {
                function: a,
                comparison: x,
                ..
            },
            Score {
                function: b,
                comparison: y,
                ..
            },
        ) if a == b => match (x.interval(), y.interval()) {
            (Some(x), Some(y)) => x.intersect(&y).is_empty(),
            _ => false,
        },
        (InList { values: a, .. }, InList { values: b, .. }) => !a
            .iter()
            .any(|value| b.iter().any(|other| same_text(value, other, false))),
        _ => false,
    }
}

/// Tells whether `this` holding means `other` holds too. See
/// [`Condition::implies`].
pub(crate) fn implies(this: &Condition, other: &Condition) -> bool {
    use Condition::{Equal, InList, Prefix, Score, Suffix};
    if this == other || this.attributes() != other.attributes() {
        return false;
    }
    match (this, other) {
        (Equal(_), Prefix { .. } | Suffix { .. }) => true,
        (
            Equal(_),
            Score {
                function,
                comparison,
                ..
            },
        ) => comparison.holds(function.of_equal_values()),
        (
            Prefix { length: longer, .. },
            Prefix {
                length: shorter, ..
            },
        )
        | (
            Suffix { length: longer, .. },
            Suffix {
                length: shorter, ..
            },
        ) => longer > shorter,
        (
            Score {
                function: a,
                comparison: narrow,
                ..
            },
            Score {
                function: b,
                comparison: wide,
                ..
            },
        ) if a == b => match (narrow.interval(), wide.interval()) {
            (Some(narrow), Some(wide)) => wide.contains(&narrow),
            _ => false,
        },
        (InList { values: fewer, .. }, InList { values: more, .. }) => fewer
            .iter()
            .all(|value| more.iter().any(|other| same_text(value, other, false))),
        _ => false,
    }
}
