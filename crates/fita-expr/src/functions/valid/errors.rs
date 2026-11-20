/// Problems that belong to `valid`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ValidError {
    /// `valid` on an attribute whose values no validator checks, so it could
    /// never hold.
    #[error("no validator checks attribute {0:?}, so valid({0}) would never hold")]
    NotValidated(String),
}
