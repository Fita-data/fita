//! From the text of a condition to a syntax tree, before any function or
//! attribute is looked up: the lexer makes tokens, the parser builds the
//! tree.
//!
//! Grammar, where `word`, `number` and `text` come from the lexer:
//!
//! ```text
//! condition  = call [ operator number ] end
//! call       = word "(" [ argument { "," argument } ] ")"
//! argument   = word | number | text
//! operator   = "==" | "!=" | "<" | "<=" | ">" | ">="
//! ```
//!
//! Every node keeps the column it starts at, so later checks can point at
//! the exact place of a problem.

mod errors;
mod lexer;
mod parser;
mod tree;

pub use errors::SyntaxError;
pub(crate) use parser::parse;
pub(crate) use tree::{Argument, Call, Comparison, Syntax, Value};
