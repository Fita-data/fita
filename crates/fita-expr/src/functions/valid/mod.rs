//! `valid(attribute)`: both records have a value that a validator checked
//! and found no problem in.

mod errors;
mod evaluate;

use fita_core::RecordView;

use super::arguments::one_attribute;
use super::{Definition, Function};
use crate::syntax::{self, Call};
use crate::{CaseSensitive, Condition, ParseError, Schema};

pub use errors::ValidError;

/// How the registry knows `valid`.
pub(crate) const DEFINITION: Definition = Definition {
    name: "valid",
    scores: false,
    build,
};

fn build(
    call: &Call,
    _comparison: Option<&syntax::Comparison>,
    schema: &dyn Schema,
) -> Result<Condition, ParseError> {
    let (attribute, column) = one_attribute(call, schema)?;
    if let Some(parent) = schema.derived_from(&attribute) {
        return Err(ParseError::new(
            column,
            ValidError::Derived { attribute, parent },
        ));
    }
    if !schema.is_validated(&attribute) {
        return Err(ParseError::new(column, ValidError::NotValidated(attribute)));
    }
    Ok(Condition::Valid(attribute))
}

/// `valid(attribute)`, as [`Condition::Valid`] holds it.
pub(crate) struct Valid<'a> {
    pub attribute: &'a str,
}

impl<'a> Function<'a> for Valid<'a> {
    fn name(&self) -> &'static str {
        DEFINITION.name
    }

    fn attribute(&self) -> &'a str {
        self.attribute
    }

    fn evaluate(
        &self,
        left: &dyn RecordView,
        right: &dyn RecordView,
        case: &CaseSensitive,
    ) -> bool {
        evaluate::evaluate(self, left, right, case)
    }
}
