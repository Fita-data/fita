//! `in_list(attribute, a, b, ...)`: both records have a value and both
//! values are in the list.

mod evaluate;

use std::fmt;

use fita_core::NormalizedRecord;

use super::arguments::{attribute_name, written_value, wrong_arguments};
use super::{Definition, Function};
use crate::expr::quoted;
use crate::syntax::{self, Call};
use crate::{CaseSensitive, Condition, ParseError, Schema};

/// How the registry knows `in_list`.
pub(crate) const DEFINITION: Definition = Definition {
    name: "in_list",
    scores: false,
    build,
};

fn build(
    call: &Call,
    _comparison: Option<&syntax::Comparison>,
    schema: &dyn Schema,
) -> Result<Condition, ParseError> {
    let Some((attribute, listed)) = call
        .arguments
        .split_first()
        .filter(|(_, listed)| !listed.is_empty())
    else {
        return Err(wrong_arguments(
            call,
            "an attribute and at least one value",
            usize::MAX,
        ));
    };
    let attribute = attribute_name(attribute, schema)?;
    let mut values = Vec::with_capacity(listed.len());
    for argument in listed {
        values.push(written_value(argument)?);
    }
    Ok(Condition::InList { attribute, values })
}

/// `in_list(attribute, a, b, ...)`, as [`Condition::InList`] holds it.
pub(crate) struct InList<'a> {
    pub attribute: &'a str,
    pub values: &'a [String],
}

impl<'a> Function<'a> for InList<'a> {
    fn name(&self) -> &'static str {
        DEFINITION.name
    }

    fn attribute(&self) -> &'a str {
        self.attribute
    }

    fn write(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let values: Vec<String> = self.values.iter().map(|value| quoted(value)).collect();
        write!(
            f,
            "{}({}, {})",
            self.name(),
            self.attribute,
            values.join(", ")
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
