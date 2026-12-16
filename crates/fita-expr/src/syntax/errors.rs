/// Problems in how a condition is written, found before any function or
/// attribute is looked up.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SyntaxError {
    /// The text has nothing but spaces.
    #[error("the condition is empty, write one such as equal(tax_id)")]
    Empty,
    /// A character that has no meaning in the language.
    #[error("unexpected character {0:?}")]
    UnexpectedChar(char),
    /// A word with characters not allowed in names, such as `a.b`.
    #[error("{0:?} is not a valid name, use letters, digits, _ and -, and a dot only before the part of a derived attribute such as legal_name.core")]
    InvalidName(String),
    /// A quoted text without its closing quote.
    #[error("text is missing its closing {0}")]
    UnterminatedText(char),
    /// Something other than what the grammar allows at this point.
    #[error("expected {expected}, found {found}")]
    Expected {
        /// What would have been valid.
        expected: &'static str,
        /// What was written instead.
        found: String,
    },
}
