//! Domain types, ids, errors and the storage ports shared by every Fita
//! crate, plus [`UnionFind`], the disjoint sets that both project loading
//! and matching use.
//!
//! This crate depends on nothing else in the workspace. Domain crates build on
//! these types and storage backends implement [`Store`] and [`DecisionLog`].

mod decision;
mod decision_log;
mod error;
mod id;
mod pair;
mod record;
mod review;
mod stable_hash;
mod store;
mod union_find;

pub use decision::{Decision, Verdict};
pub use decision_log::DecisionLog;
pub use error::{IdError, PairError, StoreError};
pub use id::{is_valid_prefix, MasterId};
pub use pair::{PairId, RecordPair};
pub use record::{
    ChosenValue, MasterRecord, MatchLink, NormalizedRecord, RecordKey, SourceRecord, Strategy,
};
pub use review::ReviewItem;
pub use store::Store;
pub use union_find::UnionFind;
