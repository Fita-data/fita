//! `levenshtein(attribute)`: how many single character edits turn one value
//! into the other. Lower is closer.

mod metric;

use super::score::{self, ScoreFunction};
use super::Definition;
use crate::syntax::{self, Call};
use crate::{Condition, ParseError, Schema};

pub(crate) use metric::Levenshtein;

/// How the registry knows `levenshtein`.
pub(crate) const DEFINITION: Definition = Definition {
    name: "levenshtein",
    scores: true,
    build,
};

fn build(
    call: &Call,
    comparison: Option<&syntax::Comparison>,
    schema: &dyn Schema,
) -> Result<Condition, ParseError> {
    score::build(call, comparison, schema, |_, _| {
        Ok(ScoreFunction::Levenshtein)
    })
}
