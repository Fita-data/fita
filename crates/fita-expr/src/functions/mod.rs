//! The functions of the language, one folder each.
//!
//! Every function folder follows the same rule:
//!
//! - `mod.rs` says what the function is: its [`Definition`], which names it
//!   and builds its [`Condition`] from a call (the factory), and its
//!   [`Function`] implementation (what it reads, how it is written, what it
//!   says about equal values).
//! - `evaluate.rs` runs it on two records; score functions have a
//!   `metric.rs` with their measure instead.
//! - `errors.rs` holds the errors that belong to it, when it has any.
//!
//! To add a function:
//!
//! 1. Create its folder following the rule above.
//! 2. Add its variant to [`Condition`] and one arm to
//!    `Condition::with_function`.
//! 3. Add its `DEFINITION` to [`FUNCTIONS`].
//! 4. If it has errors of its own, add them to [`crate::ErrorKind`].
//!
//! The compiler points at steps 2 and 4 when one is missing. For step 3,
//! the test `every_function_is_registered` compares the folders here with
//! the registry.

pub(crate) mod arguments;
pub(crate) mod contains;
pub(crate) mod different;
pub(crate) mod empty;
pub(crate) mod equal;
mod errors;
pub(crate) mod in_list;
pub(crate) mod jaro_winkler;
pub(crate) mod levenshtein;
pub(crate) mod prefix;
pub(crate) mod score;
pub(crate) mod similarity;
pub(crate) mod suffix;
pub(crate) mod suggest;
pub(crate) mod token_set;
pub(crate) mod valid;
mod values;

use std::fmt;

use fita_core::RecordView;

use crate::syntax::{self, Call, Syntax};
use crate::{CaseSensitive, Condition, Key, ParseError, Schema};

pub use errors::CallError;
pub(crate) use suggest::{closest, did_you_mean};
pub(crate) use values::both;

/// What one function of the language does, on the parts of a [`Condition`]
/// it reads. Each function folder implements it; [`Condition`] reaches it
/// through `Condition::with_function`.
pub(crate) trait Function<'a> {
    /// The name, as written in a rule, such as `equal`.
    fn name(&self) -> &'static str;

    /// The attribute it compares.
    fn attribute(&self) -> &'a str;

    /// Writes it as in a rule, such as `equal(tax_id)`.
    fn write(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}({})", self.name(), self.attribute())
    }

    /// The value both records must share for it to hold, if there is one,
    /// so a matcher can group records by it.
    fn key(&self) -> Option<Key<'a>> {
        None
    }

    /// Tells whether it can never hold for two records with the same value.
    fn excludes_equal_values(&self) -> bool {
        false
    }

    /// Things to check about it alone, for a warning. `written` is the
    /// condition as a rule writes it.
    fn hints(&self, _written: &str) -> Vec<String> {
        Vec::new()
    }

    /// Tells whether it holds for `left` and `right`.
    fn evaluate(&self, left: &dyn RecordView, right: &dyn RecordView, case: &CaseSensitive)
        -> bool;

    /// The number a score function measures on `left` and `right`, when
    /// both have a value. Only score functions give one.
    fn measure(
        &self,
        _left: &dyn RecordView,
        _right: &dyn RecordView,
        _case: &CaseSensitive,
    ) -> Option<f64> {
        None
    }
}

/// Builds the [`Condition`] of one function from a call: the factory each
/// function folder gives. `comparison` is the `>= 0.85` after the call, only
/// given to functions that take one.
pub(crate) type Build =
    fn(&Call, Option<&syntax::Comparison>, &dyn Schema) -> Result<Condition, ParseError>;

/// How the registry knows a function.
pub(crate) struct Definition {
    /// The name, as written in a rule.
    pub name: &'static str,
    /// Whether it gives a number to compare, as `similarity`.
    pub scores: bool,
    /// Builds its condition.
    pub build: Build,
}

/// Every function, in the order "did you mean" suggestions prefer.
const FUNCTIONS: [&Definition; 12] = [
    &equal::DEFINITION,
    &different::DEFINITION,
    &empty::DEFINITION,
    &valid::DEFINITION,
    &prefix::DEFINITION,
    &suffix::DEFINITION,
    &contains::DEFINITION,
    &in_list::DEFINITION,
    &similarity::DEFINITION,
    &jaro_winkler::DEFINITION,
    &token_set::DEFINITION,
    &levenshtein::DEFINITION,
];

/// The names of every implemented function, in registry order.
pub fn names() -> Vec<&'static str> {
    FUNCTIONS.iter().map(|definition| definition.name).collect()
}

/// Documented functions that are not implemented yet. A call to one of them
/// is syntactically checked and then reported as [`CallError::Unsupported`].
const NOT_YET: [&str; 2] = ["phonetic", "distance_km"];

/// Builds the condition for `syntax`: finds the function by its name and
/// lets it build itself. `schema` tells which names are attributes.
pub(crate) fn resolve(syntax: Syntax, schema: &dyn Schema) -> Result<Condition, ParseError> {
    let call = &syntax.call;
    let Some(definition) = FUNCTIONS
        .iter()
        .find(|definition| definition.name == call.name)
    else {
        return Err(unknown(call));
    };
    if definition.scores {
        return (definition.build)(call, syntax.comparison.as_ref(), schema);
    }
    let condition = (definition.build)(call, None, schema)?;
    // These functions are true or false, not a score.
    if let Some(comparison) = &syntax.comparison {
        return Err(ParseError::new(
            comparison.operator_column,
            CallError::NotComparable {
                function: condition.function().to_string(),
                operator: comparison.operator.symbol().to_string(),
            },
        ));
    }
    Ok(condition)
}

/// The error for a name that is no implemented function.
fn unknown(call: &Call) -> ParseError {
    if NOT_YET.contains(&call.name.as_str()) {
        return ParseError::new(call.name_column, CallError::Unsupported(call.name.clone()));
    }
    let known = FUNCTIONS
        .iter()
        .map(|definition| definition.name)
        .chain(NOT_YET);
    ParseError::new(
        call.name_column,
        CallError::UnknownFunction {
            name: call.name.clone(),
            suggestion: closest(&call.name, known),
        },
    )
}
