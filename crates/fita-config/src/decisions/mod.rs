//! Manual decisions, kept in `decisions/<domain>.yaml` in the project and
//! in git with the rules.
//!
//! - `parse` turns one entry of the file into a [`fita_core::Decision`];
//!   loading and writing use the same parser.
//! - `contradictions` finds rejections that accepted pairs overrule.
//! - `set` is the [`DecisionSet`] of a domain, which checks a new decision
//!   against the others before it is written.
//! - `render` writes decisions back as YAML, and `file` is
//!   [`DecisionFiles`], the [`fita_core::DecisionLog`] that does it.

mod contradictions;
mod file;
mod parse;
mod render;
mod set;

pub(crate) use contradictions::contradictions;
pub use file::DecisionFiles;
pub use parse::decisions_file;
pub(crate) use parse::{parse_decision, DECISIONS_DIR};
pub use set::{DecisionError, DecisionSet};
