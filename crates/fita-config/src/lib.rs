//! Loads a Fita project from disk and validates it.
//!
//! A project is a folder with `fita.yaml`, `domains/`, `sources/`, `rules/`
//! and, optionally, `decisions/`. [`load`] reads every file, checks that
//! names and references are consistent and returns a [`Project`] or every
//! problem it found, each one with the file it comes from.
//!
//! Rule conditions are parsed by `fita-expr`. A mistake in one is reported
//! with its line and column in the file, written `path:line:column`. Rules
//! the matcher cannot run yet (functions not implemented yet, `any` blocks,
//! or merge and review rules without an `equal`, `prefix` or `suffix`
//! condition) and strategies not supported yet produce a warning and are
//! skipped.
//!
//! `decisions/<domain>.yaml` holds manual decisions: which pairs of records
//! a person accepted or rejected, loaded into a [`DecisionSet`] per domain
//! and applied ahead of every rule. [`DecisionFiles`] adds to them, as the
//! [`fita_core::DecisionLog`] of a project.

mod actions;
mod countries;
mod db;
mod decisions;
mod entries;
mod error;
mod hash;
mod load;
mod model;
mod packs;
mod raw;
mod rules;
pub mod schema;

pub use countries::Countries;
pub use db::{has_literal_password, is_select};
pub use decisions::{decisions_file, DecisionError, DecisionFiles, DecisionSet};
pub use error::{Issue, LoadError};
pub use hash::config_hash;
pub use load::{load, DEFAULT_MAX_BLOCK_SIZE};
pub use model::{
    Attribute, Connector, DbSelect, Domain, Mapping, MatchRule, OnConflict, Project, RuleAction,
    RuleSet, Sheet, Source, DEFAULT_CSV_SEPARATOR, DEFAULT_FETCH_SIZE, DEFAULT_HEADER_ROW,
    DEFAULT_STATEMENT_TIMEOUT, ENCODINGS, MANUAL_RULE, ROW_KEY,
};
pub use packs::{bundled_packs, check_together, listed_pack_names, pack_functions, BundledPack};

/// Where the roadmap says what is planned after 0.1.
pub const ROADMAP_URL: &str = "https://fita-data.github.io/fita-docs/roadmap/";

/// The warning for a documented key that fita 0.1 accepts and ignores.
pub(crate) fn unsupported(key: &str) -> String {
    format!("`{key}` is not supported in fita 0.1 and is ignored; see {ROADMAP_URL}")
}
