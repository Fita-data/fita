//! `different(attribute)`: both records have a value and the values are not
//! the same.

mod evaluate;

use fita_core::NormalizedRecord;

use super::arguments::one_attribute;
use super::{Definition, Function};
use crate::syntax::{self, Call};
use crate::{CaseSensitive, Condition, ParseError, Schema};

/// How the registry knows `different`.
pub(crate) const DEFINITION: Definition = Definition {
    name: "different",
    scores: false,
    build,
};

fn build(
    call: &Call,
    _comparison: Option<&syntax::Comparison>,
    schema: &dyn Schema,
) -> Result<Condition, ParseError> {
    Ok(Condition::Different(one_attribute(call, schema)?.0))
}

/// `different(attribute)`, as [`Condition::Different`] holds it.
pub(crate) struct Different<'a> {
    pub attribute: &'a str,
}

impl<'a> Function<'a> for Different<'a> {
    fn name(&self) -> &'static str {
        DEFINITION.name
    }

    fn attribute(&self) -> &'a str {
        self.attribute
    }

    fn excludes_equal_values(&self) -> bool {
        true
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
