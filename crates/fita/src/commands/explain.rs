//! `fita explain`: a golden record, a pair or a record of the last run,
//! with every condition of the rules that linked them.

use std::process::ExitCode;

use anyhow::Result;
use fita_engine::{explain_text, Explainer};
use fita_store::FileStore;

use crate::cli::ExplainArgs;
use crate::out::outln;
use crate::ui::Ui;

pub fn run(args: &ExplainArgs, ui: &Ui) -> Result<ExitCode> {
    let dir = ui.project()?;
    let project = fita_config::load(&dir)?;
    super::domain(&project, &args.domain)?;
    let store = FileStore::new(&dir);
    super::ensure_run(ui, &store, &dir, &args.domain, "golden records")?;
    let explainer = Explainer::load(&project, &args.domain, &store, args.mask_personal)?;
    if let Some(id) = &args.master_id {
        let explanation = explainer.master(id)?;
        if ui.json() {
            ui.print_json(&explanation)?;
        } else {
            print(
                ui,
                &explanation.warnings,
                explain_text::master_lines(&explanation),
            );
        }
    } else if let (Some(left), Some(right)) = (&args.left, &args.right) {
        let explanation = explainer.pair(left, right)?;
        if ui.json() {
            ui.print_json(&explanation)?;
        } else {
            print(
                ui,
                &explanation.warnings,
                explain_text::pair_lines(&explanation),
            );
        }
    } else if let Some(record) = &args.record {
        let explanation = explainer.record(record)?;
        if ui.json() {
            ui.print_json(&explanation)?;
        } else {
            print(
                ui,
                &explanation.warnings,
                explain_text::record_lines(&explanation),
            );
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn print(ui: &Ui, warnings: &[String], lines: Vec<String>) {
    for warning in warnings {
        outln!("{}", ui.warning(warning));
    }
    for line in lines {
        outln!("{line}");
    }
}
