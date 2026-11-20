use std::fmt;

pub use crate::functions::arguments::ArgumentError;
pub use crate::functions::contains::ContainsError;
pub use crate::functions::score::ScoreError;
pub use crate::functions::similarity::SimilarityError;
pub use crate::functions::valid::ValidError;
pub use crate::functions::CallError;
pub use crate::syntax::SyntaxError;

/// Error returned by [`crate::parse`]: what is wrong and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// Position of the problem in the condition text, counted in characters
    /// and starting at 1. One past the last character means the text ended
    /// too early.
    pub column: usize,
    /// What is wrong.
    pub kind: ErrorKind,
}

impl ParseError {
    pub(crate) fn new(column: usize, kind: impl Into<ErrorKind>) -> Self {
        Self {
            column,
            kind: kind.into(),
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "column {}: {}", self.column, self.kind)
    }
}

impl std::error::Error for ParseError {}

/// The kinds of problem [`crate::parse`] reports, by where they are found.
/// Each kind of error is defined next to the code that finds it: the syntax,
/// the call, the arguments, or the folder of one function.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ErrorKind {
    /// How the condition is written.
    #[error(transparent)]
    Syntax(#[from] SyntaxError),
    /// The function called, as a whole.
    #[error(transparent)]
    Call(#[from] CallError),
    /// The arguments of the call.
    #[error(transparent)]
    Argument(#[from] ArgumentError),
    /// Errors of `valid`.
    #[error(transparent)]
    Valid(#[from] ValidError),
    /// Errors of `contains`.
    #[error(transparent)]
    Contains(#[from] ContainsError),
    /// Errors of the functions that give a number.
    #[error(transparent)]
    Score(#[from] ScoreError),
    /// Errors of `similarity`.
    #[error(transparent)]
    Similarity(#[from] SimilarityError),
}
