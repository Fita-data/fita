//! The syntax tree of one condition: a call and an optional comparison.
//! Every node keeps the column it starts at, so later checks can point at
//! the exact place of a problem.

use crate::Operator;

/// A parsed condition text.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Syntax {
    pub call: Call,
    pub comparison: Option<Comparison>,
}

/// `name(arguments)`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Call {
    pub name: String,
    pub name_column: usize,
    pub arguments: Vec<Argument>,
    /// Column of the closing parenthesis.
    pub close_column: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Argument {
    pub value: Value,
    pub column: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Value {
    Word(String),
    /// A number and how it was written.
    Number(f64, String),
    Text(String),
}

impl Value {
    pub(crate) fn describe(&self) -> String {
        match self {
            Value::Word(word) => format!("{word:?}"),
            Value::Number(_, text) => format!("number {text}"),
            Value::Text(text) => format!("text {text:?}"),
        }
    }
}

/// The `>= 0.85` part after a call.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Comparison {
    pub operator: Operator,
    pub operator_column: usize,
    pub value: f64,
    pub value_column: usize,
}
