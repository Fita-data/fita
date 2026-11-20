//! `equal(attribute)`: both records have a value and the values are the same.

mod evaluate;

use fita_core::NormalizedRecord;

use super::arguments::one_attribute;
use super::{Definition, Function};
use crate::syntax::{self, Call};
use crate::{CaseSensitive, Condition, Key, ParseError, Schema};

/// How the registry knows `equal`.
pub(crate) const DEFINITION: Definition = Definition {
    name: "equal",
    scores: false,
    build,
};

fn build(
    call: &Call,
    _comparison: Option<&syntax::Comparison>,
    schema: &dyn Schema,
) -> Result<Condition, ParseError> {
    Ok(Condition::Equal(one_attribute(call, schema)?.0))
}

/// `equal(attribute)`, as [`Condition::Equal`] holds it.
pub(crate) struct Equal<'a> {
    pub attribute: &'a str,
}

impl<'a> Function<'a> for Equal<'a> {
    fn name(&self) -> &'static str {
        DEFINITION.name
    }

    fn attribute(&self) -> &'a str {
        self.attribute
    }

    fn key(&self) -> Option<Key<'a>> {
        Some(Key::Whole(self.attribute))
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
