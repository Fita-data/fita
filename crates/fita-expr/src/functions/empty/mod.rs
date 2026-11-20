//! `empty(attribute)`: at least one of the records has no value, so the
//! values cannot be compared.

mod evaluate;

use fita_core::NormalizedRecord;

use super::arguments::one_attribute;
use super::{Definition, Function};
use crate::syntax::{self, Call};
use crate::{CaseSensitive, Condition, ParseError, Schema};

/// How the registry knows `empty`.
pub(crate) const DEFINITION: Definition = Definition {
    name: "empty",
    scores: false,
    build,
};

fn build(
    call: &Call,
    _comparison: Option<&syntax::Comparison>,
    schema: &dyn Schema,
) -> Result<Condition, ParseError> {
    Ok(Condition::Empty(one_attribute(call, schema)?.0))
}

/// `empty(attribute)`, as [`Condition::Empty`] holds it.
pub(crate) struct Empty<'a> {
    pub attribute: &'a str,
}

impl<'a> Function<'a> for Empty<'a> {
    fn name(&self) -> &'static str {
        DEFINITION.name
    }

    fn attribute(&self) -> &'a str {
        self.attribute
    }

    fn evaluate(
        &self,
        left: &NormalizedRecord,
        right: &NormalizedRecord,
        case: &CaseSensitive,
    ) -> bool {
        evaluate::evaluate(self, left, right, case)
    }
}
