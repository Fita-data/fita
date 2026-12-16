//! `fita diagnose`: the quality report of the last run of a domain, as
//! HTML and JSON. The checks are `fita_engine::diagnose`; the page is
//! `fita-report`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result};
use fita_engine::diagnose::{self, DiagnoseOptions, Diagnosis};
use fita_report::{Lang, RenderOptions};
use fita_store::{FileStore, STATE_DIR};

use crate::cli::{DiagnoseArgs, DiagnoseFailOn, Output, ReportLang};
use crate::failure;
use crate::out::outln;
use crate::ui::Ui;

pub fn run(args: &DiagnoseArgs, ui: &Ui) -> Result<ExitCode> {
    let dir = ui.project()?;
    let project = fita_config::load(&dir)?;
    let domain = super::domain(&project, &args.domain)?;
    let store = FileStore::new(&dir);
    super::ensure_run(ui, &store, &dir, &domain.name, "golden records")?;
    let loaded = diagnose::load(&project, &domain.name, &store)?;
    let diagnosis = diagnose::diagnose(
        &loaded.input(&project, domain),
        &DiagnoseOptions {
            top: usize::from(args.top),
            mask_personal: args.mask_personal,
        },
    );
    drop(loaded);

    if let Some(path) = &args.json {
        let mut text = serde_json::to_string_pretty(&with_version(&diagnosis)?)?;
        text.push('\n');
        fs::write(path, text).with_context(|| format!("cannot write {}", path.display()))?;
    }
    let json_only = ui.output == Output::Json && args.out.is_none();
    let html = if json_only {
        None
    } else {
        let path = args
            .out
            .clone()
            .unwrap_or_else(|| dir.join(STATE_DIR).join(&domain.name).join("report.html"));
        let lang = match args.lang {
            Some(ReportLang::En) => Lang::En,
            Some(ReportLang::Es) => Lang::Es,
            None => Lang::from_env(std::env::var("LANG").ok().as_deref()),
        };
        let page = fita_report::render(
            &diagnosis,
            &RenderOptions {
                lang,
                generated_at: jiff::Timestamp::now(),
                version: env!("CARGO_PKG_VERSION").to_string(),
            },
        )?;
        fs::write(&path, page).with_context(|| format!("cannot write {}", path.display()))?;
        Some(path)
    };

    match ui.output {
        Output::Json => ui.print_json(&diagnosis)?,
        Output::Text => print(ui, &diagnosis, html.as_deref(), args.json.as_deref()),
    }
    if let Some(path) = html.as_deref().filter(|_| args.open) {
        open(ui, path);
    }
    let failed = match args.fail_on {
        Some(DiagnoseFailOn::Critical) => diagnosis.summary.critical > 0,
        Some(DiagnoseFailOn::Warning) => {
            diagnosis.summary.critical + diagnosis.summary.warnings > 0
        }
        None => false,
    };
    if failed {
        if !ui.quiet {
            eprintln!(
                "--fail-on: {} critical finding(s), {} warning(s)",
                diagnosis.summary.critical, diagnosis.summary.warnings
            );
        }
        return Ok(ExitCode::from(failure::EXIT_FAIL_ON));
    }
    Ok(ExitCode::SUCCESS)
}

/// The diagnosis as JSON with `schema_version`, as `--output json` prints
/// it, for the `--json` file.
fn with_version(diagnosis: &Diagnosis) -> Result<serde_json::Value> {
    let mut value = serde_json::to_value(diagnosis)?;
    if let Some(object) = value.as_object_mut() {
        object.insert("schema_version".into(), 1.into());
    }
    Ok(value)
}

fn print(ui: &Ui, diagnosis: &Diagnosis, html: Option<&Path>, json: Option<&Path>) {
    if diagnosis.rules_changed {
        outln!(
            "{}",
            ui.warning("rules changed since the last run; the report is about that run")
        );
    }
    outln!("{}", diagnosis.headline);
    for finding in &diagnosis.findings {
        let severity = match finding.severity {
            diagnose::Severity::Critical => "critical",
            diagnose::Severity::Warning => "warning ",
            diagnose::Severity::Info => "info    ",
        };
        outln!(
            "  {severity}  {}  {} ({})",
            finding.code,
            finding.title,
            finding.count
        );
    }
    if let Some(path) = html {
        outln!("Report in {}", path.display());
    }
    if let Some(path) = json {
        outln!("Diagnosis in {}", path.display());
    }
}

/// Opens `path` in the browser; without one, as on a server, says where it
/// is instead.
fn open(ui: &Ui, path: &Path) {
    let path: PathBuf = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if let Err(error) = opener::open(&path) {
        if !ui.quiet {
            eprintln!(
                "Cannot open a browser here ({error}); the report is in {}",
                path.display()
            );
        }
    }
}
