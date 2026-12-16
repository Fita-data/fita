/// Problems that belong to `valid`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ValidError {
    /// `valid` on an attribute whose values no validator checks, so it could
    /// never hold.
    #[error("no validator checks attribute {0:?}, so valid({0}) would never hold")]
    NotValidated(String),
    /// `valid` on a derived attribute, whose values are never validated.
    #[error(
        "{attribute} is derived and derived attributes are not validated; use valid({parent})"
    )]
    Derived {
        /// The derived attribute.
        attribute: String,
        /// The attribute it derives from.
        parent: String,
    },
}
