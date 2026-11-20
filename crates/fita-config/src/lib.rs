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
mod decisions;
mod entries;
mod error;
mod load;
mod model;
mod packs;
mod raw;
mod rules;

pub use decisions::{decisions_file, DecisionError, DecisionFiles, DecisionSet};
pub use error::{Issue, LoadError};
pub use load::load;
pub use model::{
    Attribute, Connector, Domain, MatchRule, OnConflict, Project, RuleAction, RuleSet, Source,
    DEFAULT_CSV_SEPARATOR, MANUAL_RULE,
};
pub use packs::{bundled_packs, check_together, listed_pack_names, pack_functions, BundledPack};
