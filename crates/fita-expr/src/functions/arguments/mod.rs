//! Reading the arguments of a call, shared by every function: an attribute,
//! a number of characters, a value as written.

mod errors;

use crate::functions::closest;
use crate::syntax::{Argument, Call, Value};
use crate::{ParseError, Schema};

pub use errors::ArgumentError;

/// Checks that `call` has exactly one argument, an existing attribute, and
/// returns its name and column.
pub(crate) fn one_attribute(
    call: &Call,
    schema: &dyn Schema,
) -> Result<(String, usize), ParseError> {
    let argument = match call.arguments.as_slice() {
        [argument] => argument,
        arguments => {
            // Point at the first extra argument, or at ")" when there is none.
            let column = arguments
                .get(1)
                .map_or(call.close_column, |extra| extra.column);
            return Err(ParseError::new(
                column,
                ArgumentError::WrongArguments {
                    function: call.name.clone(),
                    expected: "one attribute",
                    found: arguments.len(),
                },
            ));
        }
    };
    let name = attribute_name(argument, schema)?;
    Ok((name, argument.column))
}

/// Checks that `call` has an attribute and a whole number of characters, as
/// in `prefix(name, 4)`, and returns them.
pub(crate) fn attribute_and_length(
    call: &Call,
    schema: &dyn Schema,
) -> Result<(String, usize), ParseError> {
    let [attribute, length] = call.arguments.as_slice() else {
        // Point at the first extra argument, or at ")" when one is missing.
        let column = call
            .arguments
            .get(2)
            .map_or(call.close_column, |extra| extra.column);
        return Err(ParseError::new(
            column,
            ArgumentError::WrongArguments {
                function: call.name.clone(),
                expected: "an attribute and a number of characters",
                found: call.arguments.len(),
            },
        ));
    };
    if let (Value::Number(..), Value::Word(_)) = (&attribute.value, &length.value) {
        return Err(ParseError::new(
            attribute.column,
            ArgumentError::SwappedArguments {
                function: call.name.clone(),
            },
        ));
    }
    let name = attribute_name(attribute, schema)?;
    let Value::Number(number, _) = length.value else {
        return Err(ParseError::new(
            length.column,
            ArgumentError::Expected {
                expected: "a number of characters, such as 4",
                found: length.value.describe(),
            },
        ));
    };
    let Some(count) = whole_count(number) else {
        return Err(ParseError::new(
            length.column,
            ArgumentError::InvalidCount {
                function: call.name.clone(),
                value: number.to_string(),
            },
        ));
    };
    Ok((name, count))
}

/// `number` as a count of characters: a whole number, 1 or more.
fn whole_count(number: f64) -> Option<usize> {
    let whole = number >= 1.0 && number.fract() == 0.0 && number <= f64::from(u32::MAX);
    // The checks above make the conversion exact.
    whole.then_some(number as usize)
}

/// The attribute an argument names, if it is a name of an attribute.
pub(crate) fn attribute_name(
    argument: &Argument,
    schema: &dyn Schema,
) -> Result<String, ParseError> {
    let Value::Word(name) = &argument.value else {
        return Err(ParseError::new(
            argument.column,
            ArgumentError::Expected {
                expected: "an attribute name",
                found: argument.value.describe(),
            },
        ));
    };
    if !schema.has_attribute(name) {
        let names = schema.attribute_names();
        let suggestion = closest(name, names.iter().map(String::as_str));
        return Err(ParseError::new(
            argument.column,
            ArgumentError::UnknownAttribute {
                name: name.clone(),
                suggestion,
            },
        ));
    }
    Ok(name.clone())
}

/// The value an argument gives as written: a text, a bare word, or a number
/// as written, so `08001` keeps its leading zero.
pub(crate) fn written_value(argument: &Argument) -> Result<String, ParseError> {
    Ok(match &argument.value {
        Value::Text(text) | Value::Word(text) | Value::Number(_, text) => text.clone(),
    })
}

/// The error for a call with the wrong number of arguments, pointing at the
/// first extra one, or at ")" when one is missing. `most` is how many the
/// function takes at most.
pub(crate) fn wrong_arguments(call: &Call, expected: &'static str, most: usize) -> ParseError {
    let column = call
        .arguments
        .get(most)
        .map_or(call.close_column, |extra| extra.column);
    ParseError::new(
        column,
        ArgumentError::WrongArguments {
            function: call.name.clone(),
            expected,
            found: call.arguments.len(),
        },
    )
}
