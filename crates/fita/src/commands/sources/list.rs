//! `fita sources list`: the sources of the project and what their last run
//! read.

use std::path::Path;
use std::process::ExitCode;

use anyhow::Result;
use fita_config::{Connector, Source};
use fita_connect::db::redacted;
use fita_store::FileStore;
use serde::Serialize;
use serde_json::Value;

use crate::out::outln;
use crate::ui::Ui;

#[derive(Serialize)]
struct Row {
    name: String,
    domain: String,
    connector: &'static str,
    origin: String,
    /// Rows the last run of the domain read, if it has run.
    rows: Option<u64>,
    /// What the reader warned about in that run.
    warnings: Vec<String>,
}

pub fn run(ui: &Ui) -> Result<ExitCode> {
    let dir = ui.project()?;
    let project = fita_config::load(&dir)?;
    let store = FileStore::new(&dir);
    let mut rows = Vec::new();
    for source in &project.sources {
        let last = last_read(&store, source);
        rows.push(Row {
            name: source.name.clone(),
            domain: source.domain.clone(),
            connector: match source.connector {
                Connector::Csv { .. } => "csv",
                Connector::Xlsx { .. } => "xlsx",
                Connector::Postgres { .. } => "postgres",
            },
            origin: origin(&dir, &source.connector),
            rows: last.as_ref().and_then(|read| read["rows_read"].as_u64()),
            warnings: last
                .as_ref()
                .and_then(|read| read["warnings"].as_array().cloned())
                .unwrap_or_default()
                .iter()
                .filter_map(|warning| warning.as_str().map(ToString::to_string))
                .collect(),
        });
    }
    if ui.json() {
        ui.print_json(&serde_json::json!({ "sources": rows }))?;
        return Ok(ExitCode::SUCCESS);
    }
    if rows.is_empty() {
        outln!("The project has no sources yet; add one with fita sources add <file>");
        return Ok(ExitCode::SUCCESS);
    }
    let table: Vec<[String; 6]> = rows
        .iter()
        .map(|row| {
            [
                row.name.clone(),
                row.domain.clone(),
                row.connector.to_string(),
                row.origin.clone(),
                row.rows.map_or("-".to_string(), |rows| rows.to_string()),
                row.warnings.len().to_string(),
            ]
        })
        .collect();
    let header = ["NAME", "DOMAIN", "TYPE", "ORIGIN", "ROWS", "WARNINGS"].map(String::from);
    let mut widths = header.clone().map(|title| title.chars().count());
    for line in &table {
        for (width, cell) in widths.iter_mut().zip(line) {
            *width = (*width).max(cell.chars().count());
        }
    }
    for line in std::iter::once(&header).chain(&table) {
        let cells: Vec<String> = line
            .iter()
            .zip(widths)
            .map(|(cell, width)| format!("{cell:width$}"))
            .collect();
        outln!("{}", cells.join("  ").trim_end());
    }
    for row in &rows {
        for warning in &row.warnings {
            outln!("{}", ui.warning(format!("{}: {warning}", row.name)));
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// What the last run of the source's domain read from it, from its summary.
fn last_read(store: &FileStore, source: &Source) -> Option<Value> {
    let summary = store.summary(&source.domain).ok()??;
    let summary: Value = serde_json::from_str(&summary).ok()?;
    summary["sources"]
        .as_array()?
        .iter()
        .find(|read| read["name"] == source.name.as_str())
        .cloned()
}

/// Where the source reads from: its path, inside the project when it is,
/// or its URL without credentials.
fn origin(dir: &Path, connector: &Connector) -> String {
    match connector {
        Connector::Csv { path, .. } | Connector::Xlsx { path, .. } => {
            let shown = path.strip_prefix(dir).unwrap_or(path);
            shown.to_string_lossy().replace('\\', "/")
        }
        Connector::Postgres { url, .. } if url.trim_start().starts_with("${") => url.clone(),
        Connector::Postgres { url, .. } => redacted(url),
    }
}
