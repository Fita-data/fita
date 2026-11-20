//! [`Condition`]: one parsed condition. Each variant is a function of the
//! language; what it does lives in its folder under `functions/`, reached
//! through [`Condition::with_function`].

use std::fmt;

use fita_core::NormalizedRecord;

use super::{CaseSensitive, Comparison, Key};
use crate::functions::{
    contains, different, empty, equal, in_list, prefix, score, suffix, valid, Function,
};
use crate::ScoreFunction;

/// One parsed condition, such as `equal(tax_id)`, ready to be evaluated on a
/// pair of records.
///
/// Conditions are symmetric: swapping the two records never changes the
/// result. Only `empty` holds when a record has no value for the attribute,
/// so missing data neither joins nor separates records by itself.
///
/// Values are compared without regard to upper and lower case, so `Madrid`
/// and `MADRID` are the same city, unless the attribute is in the
/// [`CaseSensitive`] set given to [`Condition::evaluate_with`]. Stored values
/// keep their case.
#[derive(Debug, Clone, PartialEq)]
pub enum Condition {
    /// `equal(attribute)`: both records have a value and the values are the
    /// same.
    Equal(String),
    /// `different(attribute)`: both records have a value and the values are
    /// not the same.
    Different(String),
    /// `empty(attribute)`: at least one of the records has no value, so the
    /// values cannot be compared. For any attribute, exactly one of `equal`,
    /// `different` and `empty` holds.
    Empty(String),
    /// `valid(attribute)`: both records have a value that a validator checked
    /// and found no problem in.
    Valid(String),
    /// `prefix(attribute, length)`: both records have a value and the values
    /// start with the same `length` characters, or are the same when shorter.
    Prefix {
        /// The attribute compared.
        attribute: String,
        /// How many characters, 1 or more.
        length: usize,
    },
    /// `suffix(attribute, length)`: both records have a value and the values
    /// end with the same `length` characters, or are the same when shorter.
    Suffix {
        /// The attribute compared.
        attribute: String,
        /// How many characters, 1 or more.
        length: usize,
    },
    /// `contains(attribute, 'text')`: both records have a value and both
    /// values contain the text as whole words.
    Contains {
        /// The attribute compared.
        attribute: String,
        /// The text both values must contain, never empty.
        text: String,
    },
    /// `in_list(attribute, a, b, ...)`: both records have a value and both
    /// values are in the list.
    InList {
        /// The attribute compared.
        attribute: String,
        /// The values accepted, as written, at least one.
        values: Vec<String>,
    },
    /// A score or a distance of the two values compared with a number, such
    /// as `similarity(name) >= 0.85` or `levenshtein(code) <= 1`. It holds
    /// only when both records have a value.
    Score {
        /// How the values are measured.
        function: ScoreFunction,
        /// The attribute compared.
        attribute: String,
        /// What the measure must be.
        comparison: Comparison,
    },
}

impl Condition {
    /// Runs `run` with the function of this condition, borrowed from it.
    ///
    /// This is the one place that knows every variant: to add a function,
    /// add its variant above and one arm here, and everything below works.
    pub(crate) fn with_function<'a, R>(&'a self, run: impl FnOnce(&dyn Function<'a>) -> R) -> R {
        match self {
            Condition::Equal(attribute) => run(&equal::Equal { attribute }),
            Condition::Different(attribute) => run(&different::Different { attribute }),
            Condition::Empty(attribute) => run(&empty::Empty { attribute }),
            Condition::Valid(attribute) => run(&valid::Valid { attribute }),
            Condition::Prefix { attribute, length } => run(&prefix::Prefix {
                attribute,
                length: *length,
            }),
            Condition::Suffix { attribute, length } => run(&suffix::Suffix {
                attribute,
                length: *length,
            }),
            Condition::Contains { attribute, text } => run(&contains::Contains { attribute, text }),
            Condition::InList { attribute, values } => run(&in_list::InList { attribute, values }),
            Condition::Score {
                function,
                attribute,
                comparison,
            } => run(&score::Score {
                function: *function,
                attribute,
                comparison: *comparison,
            }),
        }
    }

    /// Name of the function, as written in a rule, such as `equal`.
    pub fn function(&self) -> &'static str {
        self.with_function(|function| function.name())
    }

    /// Attributes the condition reads, in the order they are written.
    pub fn attributes(&self) -> Vec<&str> {
        self.with_function(|function| vec![function.attribute()])
    }

    /// The value both records must share for this condition to hold, for
    /// `equal`, `prefix` and `suffix`. A matcher can group records by it.
    pub fn key(&self) -> Option<Key<'_>> {
        self.with_function(|function| function.key())
    }

    /// Tells whether the condition can never hold for two records with the
    /// same value, as `different(x)` or `similarity(x) < 0.5`: what a
    /// `never_merge` rule needs so as not to keep apart records that agree.
    pub fn excludes_equal_values(&self) -> bool {
        self.with_function(|function| function.excludes_equal_values())
    }

    /// Tells whether this condition and `other` can never hold for the same
    /// pair, such as `equal(x)` and `empty(x)`, or `similarity(x) >= 0.9` and
    /// `similarity(x) < 0.5`.
    pub fn contradicts(&self, other: &Condition) -> bool {
        super::logic::contradicts(self, other)
    }

    /// Tells whether this condition holding means `other` holds too, so
    /// writing both adds nothing: `equal(x)` implies `prefix(x, n)` and
    /// `similarity(x) >= 0.8`, and `prefix(x, 8)` implies `prefix(x, 4)`. A
    /// condition does not imply itself.
    pub fn implies(&self, other: &Condition) -> bool {
        super::logic::implies(self, other)
    }

    /// Things to check about this condition alone, for a warning: a
    /// comparison that holds for any two values, or a distance compared like
    /// a score.
    pub fn hints(&self) -> Vec<String> {
        let written = self.to_string();
        self.with_function(|function| function.hints(&written))
    }

    /// Tells whether the condition holds for `left` and `right`, comparing
    /// every attribute without regard to case.
    pub fn evaluate(&self, left: &NormalizedRecord, right: &NormalizedRecord) -> bool {
        self.evaluate_with(left, right, &CaseSensitive::default())
    }

    /// Tells whether the condition holds for `left` and `right`, comparing
    /// the attributes in `case` with their case and the rest without.
    pub fn evaluate_with(
        &self,
        left: &NormalizedRecord,
        right: &NormalizedRecord,
        case: &CaseSensitive,
    ) -> bool {
        self.with_function(|function| function.evaluate(left, right, case))
    }
}

impl fmt::Display for Condition {
    /// Writes the condition as in a rule, such as `equal(tax_id)`,
    /// `prefix(name, 4)` or `similarity(name) >= 0.85`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.with_function(|function| function.write(f))
    }
}

/// `text` in quotes, as a rule would write it.
pub(crate) fn quoted(text: &str) -> String {
    if text.contains('\'') {
        format!("\"{text}\"")
    } else {
        format!("'{text}'")
    }
}
