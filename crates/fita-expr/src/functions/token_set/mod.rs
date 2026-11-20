//! `token_set(attribute)`: the share of the words of the value with fewer
//! words that the other value has too, from 0 to 1.

mod metric;

use super::score::{self, ScoreFunction};
use super::Definition;
use crate::syntax::{self, Call};
use crate::{Condition, ParseError, Schema};

pub(crate) use metric::{token_set, TokenSet};

/// How the registry knows `token_set`.
pub(crate) const DEFINITION: Definition = Definition {
    name: "token_set",
    scores: true,
    build,
};

fn build(
    call: &Call,
    comparison: Option<&syntax::Comparison>,
    schema: &dyn Schema,
) -> Result<Condition, ParseError> {
    score::build(call, comparison, schema, |_, _| Ok(ScoreFunction::TokenSet))
}
