/// Problems that belong to the functions that give a number.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ScoreError {
    /// A function that gives a number, used without comparing it.
    #[error("{function} gives a number to compare, as in {function}(name) {example}")]
    NeedsComparison {
        /// Function name.
        function: String,
        /// A comparison that fits the function, such as `>= 0.85`.
        example: &'static str,
    },
    /// A comparison outside what the function can give, such as
    /// `similarity(name) >= 85`.
    #[error("{condition} can never hold: {reason}")]
    NeverHolds {
        /// The condition, as written.
        condition: String,
        /// What the function can give, and how to fix it.
        reason: String,
    },
}
