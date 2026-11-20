use crate::{Decision, StoreError};

/// Where manual decisions are written. A port: the engine writes through
/// it, and each way of keeping decisions is an adapter, such as the
/// `decisions/<domain>.yaml` files of a project or, later, a database table.
///
/// Decisions are only ever added, never changed or deleted, so the history
/// of what people decided is kept. Checking that a decision makes sense
/// with the others is the caller's job, before appending it.
pub trait DecisionLog {
    /// Adds `decision` to the decisions of `domain`.
    fn append(&mut self, domain: &str, decision: &Decision) -> Result<(), StoreError>;
}
