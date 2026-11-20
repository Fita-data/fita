use super::did_you_mean;

/// Problems with the function a condition calls, as a whole.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CallError {
    /// A function that is not part of the language.
    #[error("unknown function {name:?}{}", did_you_mean(.suggestion))]
    UnknownFunction {
        /// The name written.
        name: String,
        /// A function with a close name, when there is one.
        suggestion: Option<String>,
    },
    /// A documented function that is not implemented yet. Callers may treat
    /// this as a warning rather than an error.
    #[error("{0} is not supported yet")]
    Unsupported(String),
    /// A comparison such as `>= 0.8` after a function that is already true
    /// or false, such as `equal`.
    #[error("{function} is true or false and cannot be compared with {operator}")]
    NotComparable {
        /// Function name.
        function: String,
        /// Comparison operator written after it.
        operator: String,
    },
}
