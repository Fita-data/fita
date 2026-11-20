//! `contains(attribute, 'text')`: both records have a value and both values
//! contain the text as whole words.

mod errors;
mod evaluate;

use std::fmt;

use fita_core::NormalizedRecord;

use super::arguments::{attribute_name, written_value, wrong_arguments};
use super::{Definition, Function};
use crate::expr::quoted;
use crate::syntax::{self, Call};
use crate::{CaseSensitive, Condition, ParseError, Schema};

pub use errors::ContainsError;

/// How the registry knows `contains`.
pub(crate) const DEFINITION: Definition = Definition {
    name: "contains",
    scores: false,
    build,
};

fn build(
    call: &Call,
    _comparison: Option<&syntax::Comparison>,
    schema: &dyn Schema,
) -> Result<Condition, ParseError> {
    let [attribute, text] = call.arguments.as_slice() else {
        return Err(wrong_arguments(call, "an attribute and a text", 2));
    };
    let attribute = attribute_name(attribute, schema)?;
    let value = written_value(text)?;
    if value.trim().is_empty() {
        return Err(ParseError::new(
            text.column,
            ContainsError::EmptyText {
                function: call.name.clone(),
            },
        ));
    }
    Ok(Condition::Contains {
        attribute,
        text: value,
    })
}

/// `contains(attribute, 'text')`, as [`Condition::Contains`] holds it.
pub(crate) struct Contains<'a> {
    pub attribute: &'a str,
    pub text: &'a str,
}

impl<'a> Function<'a> for Contains<'a> {
    fn name(&self) -> &'static str {
        DEFINITION.name
    }

    fn attribute(&self) -> &'a str {
        self.attribute
    }

    fn write(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}({}, {})",
            self.name(),
            self.attribute,
            quoted(self.text)
        )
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
