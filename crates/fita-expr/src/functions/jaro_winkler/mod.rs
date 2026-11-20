//! `jaro_winkler(attribute)`: how close the spellings of the two values are,
//! from 0 to 1.

mod metric;

use super::score::{self, ScoreFunction};
use super::Definition;
use crate::syntax::{self, Call};
use crate::{Condition, ParseError, Schema};

pub(crate) use metric::{jaro_winkler, JaroWinkler};

/// How the registry knows `jaro_winkler`.
pub(crate) const DEFINITION: Definition = Definition {
    name: "jaro_winkler",
    scores: true,
    build,
};

fn build(
    call: &Call,
    comparison: Option<&syntax::Comparison>,
    schema: &dyn Schema,
) -> Result<Condition, ParseError> {
    score::build(call, comparison, schema, |_, _| {
        Ok(ScoreFunction::JaroWinkler)
    })
}
