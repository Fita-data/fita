//! `fita sources test`: the first rows of a source, normalized, with
//! nothing written.

use std::process::ExitCode;

use anyhow::Result;
use fita_engine::SourceTest;

use crate::cli::SourcesTestArgs;
use crate::out::outln;
use crate::ui::Ui;

pub fn run(args: &SourcesTestArgs, ui: &Ui) -> Result<ExitCode> {
    let dir = ui.project()?;
    let project = fita_config::load(&dir)?;
    let test = fita_engine::test_source(&project, &args.name, args.rows, args.show_personal)?;
    if ui.json() {
        ui.print_json(&test)?;
    } else {
        print(ui, &test);
    }
    Ok(ExitCode::SUCCESS)
}

fn print(ui: &Ui, test: &SourceTest) {
    let mut found = Vec::new();
    if let Some(encoding) = &test.detected.encoding {
        found.push(encoding.clone());
    }
    if let Some(separator) = &test.detected.separator {
        found.push(format!("separator {separator:?}"));
    }
    if let Some(sheet) = &test.detected.sheet {
        found.push(format!("sheet {sheet:?}"));
    }
    let found = if found.is_empty() {
        String::new()
    } else {
        format!(" ({})", found.join(", "))
    };
    outln!(
        "Source {} of {}: {} row(s) read{found}",
        test.source,
        test.domain,
        test.rows_read
    );
    outln!("Columns: {}", test.columns.join(", "));
    for attribute in &test.attributes {
        let from = test
            .mapping
            .get(&attribute.attribute)
            .map(String::as_str)
            .unwrap_or_default();
        let warnings: Vec<String> = attribute
            .warnings_by_code
            .iter()
            .map(|(code, count)| format!("{code} {count}"))
            .collect();
        let warnings = if warnings.is_empty() {
            String::new()
        } else {
            format!(", warnings: {}", warnings.join(", "))
        };
        let valid = if attribute.checked {
            format!("{} valid", attribute.valid)
        } else {
            "not checked by a pack".to_string()
        };
        outln!(
            "{} <- {from}: {} value(s), {valid}{warnings}{}",
            attribute.attribute,
            attribute.values,
            if attribute.masked { " (masked)" } else { "" }
        );
        for example in &attribute.examples {
            let normalized = example.normalized.as_deref().unwrap_or("(empty)");
            let codes = if example.warnings.is_empty() {
                String::new()
            } else {
                format!("  {}", example.warnings.join(", "))
            };
            outln!("    {:?} -> {:?}{codes}", example.value, normalized);
        }
    }
    if !test.warnings_by_code.is_empty() {
        let codes: Vec<String> = test
            .warnings_by_code
            .iter()
            .map(|(code, count)| format!("{code} {count}"))
            .collect();
        outln!("Values with warnings: {}", codes.join(", "));
    }
    for warning in &test.detected.warnings {
        outln!("{}", ui.warning(warning));
    }
    if test.detected.short_rows > 0 {
        outln!(
            "{}",
            ui.warning(format!(
                "{} row(s) had fewer values than columns",
                test.detected.short_rows
            ))
        );
    }
    outln!("Nothing was written; fita run reads the whole source.");
}
