/// Problems that belong to `similarity`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SimilarityError {
    /// `similarity` on an attribute it cannot compare, such as a tax id.
    #[error("similarity cannot compare {attribute}: {reason}")]
    NoSimilarity {
        /// The attribute.
        attribute: String,
        /// Why, and what to use instead.
        reason: String,
    },
}
