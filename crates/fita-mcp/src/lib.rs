//! The MCP server of `fita mcp`: the golden records of a local project for
//! AI agents, over stdio and read only.
//!
//! [`Tools`] are the tools without the protocol, tested on their own. The
//! server in `server` gives them to MCP clients with `rmcp`. Values of
//! personal attributes are masked unless [`Options::allow_personal`].
//! stdout carries only the protocol; logs go to stderr and never hold
//! values.

mod server;
mod state;
mod tools;

use std::path::PathBuf;

use serde_json::Value;
use thiserror::Error;

pub use server::FitaServer;
pub use tools::{
    DomainArgs, ExplainArgs, RecordArgs, ReviewArgs, SearchArgs, SourceIdArgs, TaxIdArgs, Tools,
    DEFAULT_LIMIT, MAX_LIMIT,
};

/// How to serve a project.
#[derive(Debug, Clone)]
pub struct Options {
    /// The project folder.
    pub project: PathBuf,
    /// The domains to serve; all when empty.
    pub domains: Vec<String>,
    /// Send values of personal attributes as they are.
    pub allow_personal: bool,
}

/// What a tool gives: a summary for people and the same as JSON, with
/// `schema_version`.
#[derive(Debug, Clone, PartialEq)]
pub struct Reply {
    /// The summary.
    pub text: String,
    /// The structured result.
    pub json: Value,
}

/// Why a tool gave no result, said so the agent can act on it.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{0}")]
pub struct ToolError(pub String);

/// Why the server could not start or stopped.
#[derive(Debug, Error)]
pub enum McpError {
    /// The project does not load.
    #[error(transparent)]
    Load(#[from] fita_config::LoadError),
    /// A domain named with `--domain` is not in the project.
    #[error("the project has no domain {0}")]
    UnknownDomain(String),
    /// Reading or writing stdio failed.
    #[error("stdio failed: {0}")]
    Io(#[from] std::io::Error),
    /// The protocol failed.
    #[error("the MCP session failed: {0}")]
    Protocol(String),
}

/// Serves the project of `options` over stdin and stdout until the client
/// closes them.
pub fn serve_stdio(options: &Options) -> Result<(), McpError> {
    let tools = Tools::new(options)?;
    if options.allow_personal {
        eprintln!("fita mcp: personal attributes will be sent to the MCP client");
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(server::serve(tools))
}
