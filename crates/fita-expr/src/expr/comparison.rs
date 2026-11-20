//! Comparisons of a score or a distance with a number, such as `>= 0.85`,
//! and the ranges of numbers they accept.

use std::fmt;

/// A comparison operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operator {
    /// `==`
    Equal,
    /// `!=`
    NotEqual,
    /// `<`
    Less,
    /// `<=`
    LessOrEqual,
    /// `>`
    Greater,
    /// `>=`
    GreaterOrEqual,
}

impl Operator {
    /// The operator as written, such as `>=`.
    pub fn symbol(self) -> &'static str {
        match self {
            Operator::Equal => "==",
            Operator::NotEqual => "!=",
            Operator::Less => "<",
            Operator::LessOrEqual => "<=",
            Operator::Greater => ">",
            Operator::GreaterOrEqual => ">=",
        }
    }
}

/// An operator and the number it compares with, such as `>= 0.85`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Comparison {
    /// How to compare.
    pub operator: Operator,
    /// The number written.
    pub value: f64,
}

impl Comparison {
    /// Tells whether `measured` passes the comparison.
    pub fn holds(&self, measured: f64) -> bool {
        match self.operator {
            Operator::Equal => measured == self.value,
            Operator::NotEqual => measured != self.value,
            Operator::Less => measured < self.value,
            Operator::LessOrEqual => measured <= self.value,
            Operator::Greater => measured > self.value,
            Operator::GreaterOrEqual => measured >= self.value,
        }
    }

    /// The numbers the comparison accepts, or `None` for `!=`, which is not
    /// one range.
    pub(crate) fn interval(&self) -> Option<Interval> {
        let value = self.value;
        Some(match self.operator {
            Operator::Equal => Interval::new(Bound::Closed(value), Bound::Closed(value)),
            Operator::NotEqual => return None,
            Operator::Less => Interval::new(Bound::Unbounded, Bound::Open(value)),
            Operator::LessOrEqual => Interval::new(Bound::Unbounded, Bound::Closed(value)),
            Operator::Greater => Interval::new(Bound::Open(value), Bound::Unbounded),
            Operator::GreaterOrEqual => Interval::new(Bound::Closed(value), Bound::Unbounded),
        })
    }
}

impl fmt::Display for Comparison {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.operator.symbol(), self.value)
    }
}

/// One end of an [`Interval`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Bound {
    Unbounded,
    Closed(f64),
    Open(f64),
}

/// A range of numbers, such as `[0, 1]` or `(0.8, ∞)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Interval {
    low: Bound,
    high: Bound,
}

impl Interval {
    pub(crate) fn new(low: Bound, high: Bound) -> Self {
        Self { low, high }
    }

    /// The numbers in both intervals.
    pub(crate) fn intersect(&self, other: &Interval) -> Interval {
        Interval {
            low: tighter_low(self.low, other.low),
            high: tighter_high(self.high, other.high),
        }
    }

    /// Tells whether no number is in the interval.
    pub(crate) fn is_empty(&self) -> bool {
        match (self.low, self.high) {
            (Bound::Unbounded, _) | (_, Bound::Unbounded) => false,
            (Bound::Closed(low), Bound::Closed(high)) => low > high,
            (Bound::Closed(low) | Bound::Open(low), Bound::Closed(high) | Bound::Open(high)) => {
                low >= high
            }
        }
    }

    /// Tells whether every number of `other` is in this interval.
    pub(crate) fn contains(&self, other: &Interval) -> bool {
        self.intersect(other) == *other || other.is_empty()
    }
}

/// The higher of two lower ends; at the same number, the open one.
fn tighter_low(a: Bound, b: Bound) -> Bound {
    match (a, b) {
        (Bound::Unbounded, other) | (other, Bound::Unbounded) => other,
        (a, b) => {
            let (x, y) = (number(a), number(b));
            if x > y || (x == y && matches!(a, Bound::Open(_))) {
                a
            } else {
                b
            }
        }
    }
}

/// The lower of two upper ends; at the same number, the open one.
fn tighter_high(a: Bound, b: Bound) -> Bound {
    match (a, b) {
        (Bound::Unbounded, other) | (other, Bound::Unbounded) => other,
        (a, b) => {
            let (x, y) = (number(a), number(b));
            if x < y || (x == y && matches!(a, Bound::Open(_))) {
                a
            } else {
                b
            }
        }
    }
}

fn number(bound: Bound) -> f64 {
    match bound {
        Bound::Closed(value) | Bound::Open(value) => value,
        // Callers handle unbounded ends before asking for a number.
        Bound::Unbounded => 0.0,
    }
}
