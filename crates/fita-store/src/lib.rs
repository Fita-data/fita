//! Implementations of [`fita_core::Store`].
//!
//! [`MemoryStore`] keeps everything in memory and is meant for tests.
//! [`FileStore`] keeps compressed JSON Lines under `<project>/.fita/` so a
//! project can run locally without a database. The PostgreSQL store will come later; its
//! schema is already in `migrations/`.

mod file;
mod legacy;
mod lines;
mod memory;

pub use file::{FileStore, StateInfo, FORMAT_VERSION, STATE_DIR};
pub use memory::MemoryStore;
