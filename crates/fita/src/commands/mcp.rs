//! `fita mcp`: the MCP server of `fita-mcp` over stdio.

use std::process::ExitCode;

use anyhow::Result;

use crate::cli::McpArgs;
use crate::ui::Ui;

pub fn run(args: &McpArgs, ui: &Ui) -> Result<ExitCode> {
    let dir = ui.project()?;
    fita_mcp::serve_stdio(&fita_mcp::Options {
        project: dir,
        domains: args.domains.clone(),
        allow_personal: args.allow_personal,
    })?;
    Ok(ExitCode::SUCCESS)
}
