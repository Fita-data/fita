use crate::functions::did_you_mean;

/// Problems with the arguments of a call: how many there are, and what each
/// one is.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ArgumentError {
    /// A function called with the wrong number of arguments.
    #[error("{function} takes {expected} but got {found} argument(s)")]
    WrongArguments {
        /// Function name.
        function: String,
        /// What the function takes, such as `one attribute`.
        expected: &'static str,
        /// Number of arguments written.
        found: usize,
    },
    /// An argument of the wrong sort, such as a number where an attribute
    /// name goes.
    #[error("expected {expected}, found {found}")]
    Expected {
        /// What would have been valid.
        expected: &'static str,
        /// What was written instead.
        found: String,
    },
    /// An attribute name that the caller does not know.
    #[error("attribute {name:?} does not exist{}", did_you_mean(.suggestion))]
    UnknownAttribute {
        /// The name written.
        name: String,
        /// An attribute with a close name, when there is one.
        suggestion: Option<String>,
    },
    /// A count of characters that is not a whole number, 1 or more, as in
    /// `prefix(name, 0)`.
    #[error("{function} needs a whole number of characters, 1 or more, not {value}")]
    InvalidCount {
        /// Function name.
        function: String,
        /// The number written.
        value: String,
    },
    /// The number written before the attribute, as in `prefix(4, name)`.
    #[error("{function} takes the attribute first, then the number of characters, as in {function}(name, 4)")]
    SwappedArguments {
        /// Function name.
        function: String,
    },
}
