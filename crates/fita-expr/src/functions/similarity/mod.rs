//! `similarity(attribute)`: how alike the two values are, from 0 to 1, with
//! the [`Measure`] that fits the attribute, chosen by the schema when the
//! condition is parsed.

mod errors;
mod metric;

use super::score::{self, ScoreFunction};
use super::Definition;
use crate::syntax::{self, Call};
use crate::{Condition, ParseError, Schema};

pub use errors::SimilarityError;
pub(crate) use metric::Words;

/// The measure `similarity(x)` uses for an attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    /// Jaro-Winkler, for values such as codes, emails and free text.
    JaroWinkler,
    /// The higher of Jaro-Winkler and token set, for values made of words,
    /// such as names and addresses: a close spelling and the same words in
    /// another order both score high.
    Words,
}

/// How the registry knows `similarity`.
pub(crate) const DEFINITION: Definition = Definition {
    name: "similarity",
    scores: true,
    build,
};

fn build(
    call: &Call,
    comparison: Option<&syntax::Comparison>,
    schema: &dyn Schema,
) -> Result<Condition, ParseError> {
    score::build(call, comparison, schema, |attribute, column| {
        match schema.similarity_measure(attribute) {
            Ok(measure) => Ok(ScoreFunction::Similarity(measure)),
            Err(reason) => Err(ParseError::new(
                column,
                SimilarityError::NoSimilarity {
                    attribute: attribute.to_string(),
                    reason,
                },
            )),
        }
    })
}
