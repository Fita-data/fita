//! Errors with a stable code and an exit status. Every error fita prints has
//! one of the codes of [`CODES`], documented on the site in `cli-errors.md`.

use fita_config::LoadError;
use fita_core::StoreError;
use fita_engine::{EngineError, ReviewError};

/// Exit status of an error while running: an unreadable file, a database
/// that does not answer.
pub const EXIT_RUNTIME: u8 = 1;
/// Exit status of an invalid use: wrong arguments or an invalid project.
pub const EXIT_USAGE: u8 = 2;
/// Exit status of a command that finished but found what `--fail-on` asked
/// to fail on.
pub const EXIT_FAIL_ON: u8 = 3;

/// Every error code, with its exit status and when it happens.
pub const CODES: &[(&str, u8, &str)] = &[
    (
        "invalid_argument",
        EXIT_USAGE,
        "The arguments of the command are wrong.",
    ),
    (
        "project_not_found",
        EXIT_USAGE,
        "There is no fita.yaml in the folder given with --project, or in the current folder.",
    ),
    (
        "project_exists",
        EXIT_USAGE,
        "fita init was given a folder that is not empty.",
    ),
    (
        "invalid_config",
        EXIT_USAGE,
        "A file of the project has errors; each one is listed with its file, line and column.",
    ),
    (
        "unknown_domain",
        EXIT_USAGE,
        "The project has no domain with that name.",
    ),
    (
        "unknown_source",
        EXIT_USAGE,
        "The project has no source with that name.",
    ),
    (
        "unknown_pack",
        EXIT_USAGE,
        "There is no bundled pack with that name.",
    ),
    (
        "unknown_review_item",
        EXIT_USAGE,
        "The review queue of the last run has no pair with that id.",
    ),
    (
        "unknown_record",
        EXIT_USAGE,
        "The last run did not read a record with that source and id.",
    ),
    (
        "unknown_master",
        EXIT_USAGE,
        "There is no golden record with that id.",
    ),
    (
        "invalid_decision",
        EXIT_USAGE,
        "A review decision contradicts one already taken.",
    ),
    (
        "nothing_mapped",
        EXIT_USAGE,
        "fita init --from found no column of its sources that maps to an attribute.",
    ),
    (
        "not_run_yet",
        EXIT_RUNTIME,
        "The domain has no results yet: run it with fita run first.",
    ),
    (
        "source_unreadable",
        EXIT_RUNTIME,
        "A source could not be opened or read, or lacks a column it maps.",
    ),
    (
        "missing_variable",
        EXIT_USAGE,
        "An environment variable that a source names, such as ${FITA_ERP_URL}, is not set.",
    ),
    (
        "state_unreadable",
        EXIT_RUNTIME,
        "The results under .fita/ could not be read; run the domain again.",
    ),
    (
        "io_error",
        EXIT_RUNTIME,
        "A file could not be read or written.",
    ),
    (
        "internal_error",
        EXIT_RUNTIME,
        "Something fita did not expect. Please report it.",
    ),
];

/// An error with its code and exit status.
#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct Failure {
    /// Stable code in snake_case, one of [`CODES`].
    pub code: &'static str,
    /// Exit status.
    pub exit: u8,
    /// What happened and what to do.
    pub message: String,
}

/// An error of invalid use, exit status 2.
pub fn usage(code: &'static str, message: impl Into<String>) -> anyhow::Error {
    Failure {
        code,
        exit: EXIT_USAGE,
        message: message.into(),
    }
    .into()
}

/// An error while running, exit status 1.
pub fn runtime(code: &'static str, message: impl Into<String>) -> anyhow::Error {
    Failure {
        code,
        exit: EXIT_RUNTIME,
        message: message.into(),
    }
    .into()
}

/// The code and exit status of any error a command returns.
pub fn classify(error: &anyhow::Error) -> (&'static str, u8) {
    let (code, exit) = find(error);
    debug_assert!(
        CODES.iter().any(|(known, _, _)| *known == code),
        "error code {code} is not in CODES"
    );
    (code, exit)
}

fn find(error: &anyhow::Error) -> (&'static str, u8) {
    for cause in error.chain() {
        if let Some(failure) = cause.downcast_ref::<Failure>() {
            return (failure.code, failure.exit);
        }
        if let Some(error) = cause.downcast_ref::<LoadError>() {
            return load(error);
        }
        if let Some(error) = cause.downcast_ref::<fita_mcp::McpError>() {
            use fita_mcp::McpError;
            return match error {
                McpError::Load(error) => load(error),
                McpError::UnknownDomain(_) => ("unknown_domain", EXIT_USAGE),
                McpError::Io(_) => ("io_error", EXIT_RUNTIME),
                McpError::Protocol(_) => ("internal_error", EXIT_RUNTIME),
            };
        }
        if let Some(error) = cause.downcast_ref::<fita_engine::ExplainError>() {
            use fita_engine::ExplainError;
            return match error {
                ExplainError::UnknownDomain(_) => ("unknown_domain", EXIT_USAGE),
                ExplainError::NotRunYet(_) => ("not_run_yet", EXIT_RUNTIME),
                ExplainError::UnknownMaster(..) => ("unknown_master", EXIT_USAGE),
                ExplainError::UnknownRecord(_) => ("unknown_record", EXIT_USAGE),
                ExplainError::SameRecord(_) | ExplainError::BadRecordKey(_) => {
                    ("invalid_argument", EXIT_USAGE)
                }
                ExplainError::Pack(_) => ("invalid_config", EXIT_USAGE),
                ExplainError::Store(error) => store(error),
            };
        }
        if let Some(error) = cause.downcast_ref::<EngineError>() {
            return match error {
                EngineError::Config(error) => load(error),
                EngineError::UnknownDomain(_) => ("unknown_domain", EXIT_USAGE),
                EngineError::UnknownSource(_) | EngineError::SourceOfOtherDomain { .. } => {
                    ("unknown_source", EXIT_USAGE)
                }
                EngineError::Connect { .. } => ("source_unreadable", EXIT_RUNTIME),
                EngineError::Pack(_) => ("invalid_config", EXIT_USAGE),
                EngineError::Store(error) => store(error),
                _ => ("internal_error", EXIT_RUNTIME),
            };
        }
        if let Some(error) = cause.downcast_ref::<ReviewError>() {
            return match error {
                ReviewError::UnknownDomain(_) => ("unknown_domain", EXIT_USAGE),
                ReviewError::UnknownReviewItem { .. } => ("unknown_review_item", EXIT_USAGE),
                ReviewError::UnknownRecord { .. } => ("unknown_record", EXIT_USAGE),
                ReviewError::Pair(_) => ("invalid_argument", EXIT_USAGE),
                ReviewError::Decision(_) => ("invalid_decision", EXIT_USAGE),
                ReviewError::Store(error) => store(error),
            };
        }
        if let Some(error) = cause.downcast_ref::<StoreError>() {
            return store(error);
        }
        if cause.downcast_ref::<std::io::Error>().is_some() {
            return ("io_error", EXIT_RUNTIME);
        }
    }
    ("internal_error", EXIT_RUNTIME)
}

fn load(error: &LoadError) -> (&'static str, u8) {
    match error {
        LoadError::NotAProject(_) => ("project_not_found", EXIT_USAGE),
        LoadError::Invalid { .. } => ("invalid_config", EXIT_USAGE),
    }
}

fn store(error: &StoreError) -> (&'static str, u8) {
    match error {
        StoreError::Io { .. } => ("io_error", EXIT_RUNTIME),
        StoreError::Corrupt { .. } => ("state_unreadable", EXIT_RUNTIME),
    }
}
