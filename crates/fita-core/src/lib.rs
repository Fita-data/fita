//! Domain types, ids, errors and the storage ports shared by every Fita
//! crate, plus [`UnionFind`], the disjoint sets that both project loading
//! and matching use.
//!
//! This crate depends on nothing else in the workspace. Domain crates build on
//! these types and storage backends implement [`Store`] and [`DecisionLog`].

mod decision;
mod decision_log;
pub mod diagnosis;
mod error;
mod id;
mod ids;
mod links;
mod mask;
mod pair;
mod record;
mod review;
mod stable_hash;
mod store;
mod union_find;
mod warning_code;

pub use decision::{Decision, Verdict};
pub use decision_log::DecisionLog;
pub use error::{IdError, PairError, StoreError};
pub use id::{is_valid_prefix, MasterId};
pub use ids::{IdEntry, IdHistory, IdStatus, RunMark};
pub use links::{BlockedBy, BlockedPair, LinkKind, StoredLink};
pub use mask::mask_personal;
pub use pair::{PairId, RecordPair};
pub use record::{
    ChosenValue, MasterRecord, MatchLink, NormalizedRecord, RecordKey, RecordView, SourceRecord,
    Strategy,
};
pub use review::ReviewItem;
pub use store::{RunEnd, RunState, RunWriter, Store};
pub use union_find::UnionFind;
pub use warning_code::{WarningCode, WarningStage};
