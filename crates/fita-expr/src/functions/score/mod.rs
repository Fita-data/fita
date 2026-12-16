//! What the functions that give a number share: `similarity`,
//! `jaro_winkler`, `token_set` and `levenshtein` are compared with a number,
//! as in `similarity(name) >= 0.85`. Each of them measures values with its
//! own [`Metric`], the strategy it brings from its folder.

mod errors;
mod evaluate;

use std::fmt;

use fita_core::RecordView;

use super::arguments::one_attribute;
use super::{jaro_winkler, levenshtein, similarity, token_set, Function};
use crate::expr::{Bound, Interval};
use crate::syntax::{self, Call};
use crate::{CaseSensitive, Comparison, Condition, Measure, ParseError, Schema};

pub use errors::ScoreError;

/// What a [`Condition::Score`] measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScoreFunction {
    /// `similarity(x)`: the measure that fits the attribute, chosen when the
    /// condition is parsed. A score from 0 to 1.
    Similarity(Measure),
    /// `jaro_winkler(x)`: how close the spellings are, from 0 to 1.
    JaroWinkler,
    /// `token_set(x)`: the share of the words of the value with fewer words
    /// that the other value has too, from 0 to 1.
    TokenSet,
    /// `levenshtein(x)`: how many single character edits turn one value into
    /// the other, 0 or more. Lower is closer.
    Levenshtein,
}

impl ScoreFunction {
    /// The function name, as written in a rule.
    pub fn name(self) -> &'static str {
        match self {
            ScoreFunction::Similarity(_) => similarity::DEFINITION.name,
            ScoreFunction::JaroWinkler => jaro_winkler::DEFINITION.name,
            ScoreFunction::TokenSet => token_set::DEFINITION.name,
            ScoreFunction::Levenshtein => levenshtein::DEFINITION.name,
        }
    }

    /// The measure it uses: the strategy of its folder.
    pub(crate) fn metric(self) -> &'static dyn Metric {
        match self {
            ScoreFunction::Similarity(Measure::JaroWinkler) | ScoreFunction::JaroWinkler => {
                &jaro_winkler::JaroWinkler
            }
            ScoreFunction::Similarity(Measure::Words) => &similarity::Words,
            ScoreFunction::TokenSet => &token_set::TokenSet,
            ScoreFunction::Levenshtein => &levenshtein::Levenshtein,
        }
    }

    /// Tells whether the function gives a distance, where lower is closer,
    /// rather than a score, where higher is closer.
    pub fn is_distance(self) -> bool {
        self.metric().is_distance()
    }

    /// What two equal values measure: a score of 1 or a distance of 0.
    pub fn of_equal_values(self) -> f64 {
        if self.is_distance() {
            0.0
        } else {
            1.0
        }
    }

    /// The numbers the function can give.
    pub(crate) fn range(self) -> Interval {
        if self.is_distance() {
            Interval::new(Bound::Closed(0.0), Bound::Unbounded)
        } else {
            Interval::new(Bound::Closed(0.0), Bound::Closed(1.0))
        }
    }

    /// Measures two values.
    pub fn measure(self, left: &str, right: &str) -> f64 {
        self.metric().measure(left, right)
    }
}

/// How a score function measures two values: the strategy each score
/// function folder gives. Values come in the case they are compared in.
pub(crate) trait Metric {
    /// Measures two values.
    fn measure(&self, left: &str, right: &str) -> f64;

    /// Tells whether it gives a distance, where lower is closer.
    fn is_distance(&self) -> bool {
        false
    }

    /// Things to check about a comparison of this measure, for a warning.
    /// `written` is the condition as a rule writes it.
    fn hints(&self, _written: &str, _attribute: &str, _comparison: &Comparison) -> Vec<String> {
        Vec::new()
    }
}

/// A score condition, as [`Condition::Score`] holds it.
pub(crate) struct Score<'a> {
    pub function: ScoreFunction,
    pub attribute: &'a str,
    pub comparison: Comparison,
}

impl<'a> Function<'a> for Score<'a> {
    fn name(&self) -> &'static str {
        self.function.name()
    }

    fn attribute(&self) -> &'a str {
        self.attribute
    }

    fn write(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}({}) {}", self.name(), self.attribute, self.comparison)
    }

    fn excludes_equal_values(&self) -> bool {
        !self.comparison.holds(self.function.of_equal_values())
    }

    /// A comparison that holds for any two values, and what the measure
    /// itself has to say.
    fn hints(&self, written: &str) -> Vec<String> {
        let mut hints = Vec::new();
        if let Some(accepted) = self.comparison.interval() {
            if accepted.contains(&self.function.range()) {
                hints.push(format!(
                    "{written} holds for any two values, so it only requires both records to have one"
                ));
            }
        }
        let metric = self.function.metric();
        hints.extend(metric.hints(written, self.attribute, &self.comparison));
        hints
    }

    fn evaluate(
        &self,
        left: &dyn RecordView,
        right: &dyn RecordView,
        case: &CaseSensitive,
    ) -> bool {
        evaluate::evaluate(self, left, right, case)
    }

    fn measure(
        &self,
        left: &dyn RecordView,
        right: &dyn RecordView,
        case: &CaseSensitive,
    ) -> Option<f64> {
        evaluate::measure(self, left, right, case)
    }
}

/// Builds a score condition: one attribute, the function `choose` gives for
/// it, and a comparison that can hold. Shared by every score function.
pub(crate) fn build(
    call: &Call,
    comparison: Option<&syntax::Comparison>,
    schema: &dyn Schema,
    choose: impl FnOnce(&str, usize) -> Result<ScoreFunction, ParseError>,
) -> Result<Condition, ParseError> {
    let (attribute, column) = one_attribute(call, schema)?;
    let function = choose(&attribute, column)?;
    let Some(written) = comparison else {
        return Err(ParseError::new(
            call.close_column + 1,
            ScoreError::NeedsComparison {
                function: function.name().to_string(),
                example: if function.is_distance() {
                    "<= 2"
                } else {
                    ">= 0.85"
                },
            },
        ));
    };
    let comparison = Comparison {
        operator: written.operator,
        value: written.value,
    };
    let condition = Condition::Score {
        function,
        attribute,
        comparison,
    };
    // A comparison outside what the function can give never holds.
    let possible = match comparison.interval() {
        Some(accepted) => !accepted.intersect(&function.range()).is_empty(),
        None => true,
    };
    if !possible {
        let reason = if function.is_distance() {
            "distances are 0 or more".to_string()
        } else if written.value > 1.0 && written.value <= 100.0 {
            format!(
                "scores go from 0 to 1, write {} for {}%",
                written.value / 100.0,
                written.value
            )
        } else {
            "scores go from 0 to 1".to_string()
        };
        return Err(ParseError::new(
            written.value_column,
            ScoreError::NeverHolds {
                condition: condition.to_string(),
                reason,
            },
        ));
    }
    Ok(condition)
}
