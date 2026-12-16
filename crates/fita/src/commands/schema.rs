//! `fita schema`: the JSON Schema of the project files.

use std::fs;
use std::process::ExitCode;

use anyhow::{Context, Result};
use fita_config::schema::FileKind;
use serde_json::{Map, Value};

use crate::cli::SchemaArgs;
use crate::out::outln;
use crate::ui::Ui;

pub fn run(args: &SchemaArgs, ui: &Ui) -> Result<ExitCode> {
    match &args.out {
        None => {
            let schemas: Map<String, Value> = FileKind::ALL
                .iter()
                .map(|kind| (kind.name().to_string(), kind.schema()))
                .collect();
            outln!("{}", serde_json::to_string_pretty(&schemas)?);
        }
        Some(dir) => {
            fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
            for kind in FileKind::ALL {
                let path = dir.join(kind.file_name());
                let text = format!("{}\n", serde_json::to_string_pretty(&kind.schema())?);
                fs::write(&path, text)
                    .with_context(|| format!("cannot write {}", path.display()))?;
            }
            if !ui.json() {
                outln!(
                    "Wrote {} schema(s) to {}",
                    FileKind::ALL.len(),
                    dir.display()
                );
            } else {
                ui.print_json(&serde_json::json!({ "out": dir, "schemas": FileKind::ALL.len() }))?;
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}
