/// Problems that belong to `contains`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ContainsError {
    /// A text argument with nothing in it, as in `contains(name, '')`.
    #[error("{function} needs a text that is not empty")]
    EmptyText {
        /// Function name.
        function: String,
    },
}
