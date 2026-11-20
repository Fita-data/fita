//! `prefix(attribute, length)`: both records have a value and the values
//! start with the same `length` characters, or are the same when shorter.

mod evaluate;

use std::fmt;

use fita_core::NormalizedRecord;

use super::arguments::attribute_and_length;
use super::{Definition, Function};
use crate::syntax::{self, Call};
use crate::{CaseSensitive, Condition, Key, ParseError, Schema};

/// How the registry knows `prefix`.
pub(crate) const DEFINITION: Definition = Definition {
    name: "prefix",
    scores: false,
    build,
};

fn build(
    call: &Call,
    _comparison: Option<&syntax::Comparison>,
    schema: &dyn Schema,
) -> Result<Condition, ParseError> {
    let (attribute, length) = attribute_and_length(call, schema)?;
    Ok(Condition::Prefix { attribute, length })
}

/// `prefix(attribute, length)`, as [`Condition::Prefix`] holds it.
pub(crate) struct Prefix<'a> {
    pub attribute: &'a str,
    pub length: usize,
}

impl<'a> Function<'a> for Prefix<'a> {
    fn name(&self) -> &'static str {
        DEFINITION.name
    }

    fn attribute(&self) -> &'a str {
        self.attribute
    }

    fn write(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}({}, {})", self.name(), self.attribute, self.length)
    }

    fn key(&self) -> Option<Key<'a>> {
        Some(Key::Prefix(self.attribute, self.length))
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
