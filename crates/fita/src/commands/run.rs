use std::io::{self, BufRead, IsTerminal, Write};
use std::path::Path;
use std::process::ExitCode;

use anyhow::Result;
use fita_core::WarningCode;
use fita_engine::{
    DecisionSummary, EngineError, IdCounts, ReviewSummary, RunOptions, RunSummary, SourceReport,
};
use fita_store::STATE_DIR;

use crate::cli::{FailOn, Output, RunArgs};
use crate::failure;
use crate::out::outln;
use crate::ui::Ui;

pub fn run(args: &RunArgs, ui: &Ui) -> Result<ExitCode> {
    let project = ui.project()?;
    if args.reset_ids && !confirm_reset(args)? {
        eprintln!("Nothing was run; the golden record ids are kept.");
        return Ok(ExitCode::SUCCESS);
    }
    let progress = ui.progress();
    let options = RunOptions {
        progress: &progress,
        reset_ids: args.reset_ids,
        threads: args.threads.map(usize::from),
        sources: &args.sources,
    };
    let summary = match fita_engine::run_with(&project, &args.domain, &options) {
        Ok(summary) => summary,
        Err(EngineError::UnknownDomain(name)) => {
            // Load the project again only to list its domains.
            let loaded = fita_config::load(&project)?;
            return Err(super::domain(&loaded, &name)
                .err()
                .unwrap_or_else(|| EngineError::UnknownDomain(name).into()));
        }
        Err(error) => return Err(error.into()),
    };
    match ui.output {
        Output::Json => ui.print_json(&summary)?,
        Output::Text => {
            // Project warnings first: they are about the files, and the
            // results then stay at the bottom of the terminal.
            for warning in &summary.warnings {
                outln!("{}", ui.warning(warning));
            }
            outln!(
                "Ran {}: {} source(s), {} record(s), {} rule(s)",
                summary.domain,
                summary.source_count,
                summary.source_records,
                summary.rules
            );
            for source in &summary.sources {
                print_source(ui, source);
            }
            outln!(
                "Found {} link(s) and built {} golden record(s), {} of them from more than one record",
                summary.links, summary.master_records, summary.merged_master_records
            );
            print_ids(&summary.ids);
            for (rule, count) in &summary.links_by_rule {
                outln!("Rule {rule:?} made {count} link(s)");
            }
            for (rule, count) in &summary.blocked_links {
                outln!("Rule {rule:?} kept {count} link(s) apart");
            }
            print_decisions(ui, &summary.decisions);
            print_review(ui, &summary.domain, &project, &summary.review);
            for (rule, not_valid) in &summary.not_valid_by_rule {
                // A never_merge rule does not skip records, it cannot
                // protect them.
                let effect = if not_valid.never_merge {
                    "could not protect"
                } else {
                    "skipped"
                };
                for (attribute, codes) in &not_valid.values {
                    outln!(
                        "Rule {rule:?} {effect} records whose {attribute} is not valid: {}",
                        counts(codes)
                    );
                }
            }
            for (rule, count) in &summary.oversized_blocks {
                outln!("{}", ui.warning(format!("{}: rule {rule:?} left {count} group(s) of records uncompared, larger than max_block_size", WarningCode::BlockTooLarge.code())));
            }
            if !summary.warnings_by_code.is_empty() {
                outln!("Values with warnings:");
                for (code, count) in &summary.warnings_by_code {
                    let examples = summary
                        .warning_examples
                        .get(code)
                        .map(|examples| examples.iter().map(example).collect::<Vec<_>>())
                        .unwrap_or_default();
                    outln!("  {code} {count}: {}", examples.join(", "));
                }
            }
            for (pack, attributes) in &summary.values_by_pack {
                outln!("Pack {pack} checked: {}", counts(attributes));
            }
            for (country, attributes) in &summary.foreign_countries {
                outln!(
                    "{}",
                    ui.warning(format!(
                        "values of {country}, which has no pack in this project: {}",
                        counts(attributes)
                    ))
                );
            }
            outln!(
                "Saved in {} after {}",
                project.join(STATE_DIR).display(),
                seconds(summary.timings_ms.total)
            );
        }
    }
    let failed: Vec<String> = args
        .fail_on
        .iter()
        .filter_map(|what| found(*what, &summary))
        .collect();
    if failed.is_empty() {
        return Ok(ExitCode::SUCCESS);
    }
    if !ui.quiet {
        for reason in &failed {
            eprintln!("--fail-on: {reason}");
        }
    }
    Ok(ExitCode::from(failure::EXIT_FAIL_ON))
}

/// `milliseconds` for people, such as `850 ms` or `12.4 s`.
fn seconds(milliseconds: u64) -> String {
    if milliseconds < 1_000 {
        format!("{milliseconds} ms")
    } else {
        format!("{:.1} s", milliseconds as f64 / 1_000.0)
    }
}

/// What the run found of `what`, said for people, if anything.
fn found(what: FailOn, summary: &RunSummary) -> Option<String> {
    match what {
        FailOn::Review => (summary.review.items > 0)
            .then(|| format!("{} pair(s) wait for review", summary.review.items)),
        FailOn::Conflicts => {
            let conflicts: u64 = summary
                .review
                .conflicts
                .values()
                .flat_map(|by_rule| by_rule.values())
                .sum();
            (conflicts > 0).then(|| format!("{conflicts} conflict(s) between rules"))
        }
        FailOn::Warnings => {
            let values: u64 = summary.warnings_by_code.values().sum();
            let sources: usize = summary
                .sources
                .iter()
                .map(|source| source.stats.detected.warnings.len())
                .sum();
            let blocks: u64 = summary.oversized_blocks.values().sum();
            let total = summary.warnings.len() as u64 + values + sources as u64 + blocks;
            (total > 0).then(|| {
                format!(
                    "{total} warning(s): {} about the project, {sources} about reading the sources, {values} about values, {blocks} about groups too large to compare",
                    summary.warnings.len()
                )
            })
        }
    }
}

/// Asks in the terminal before `--reset-ids`, unless `--yes`. Outside a
/// terminal `--yes` is required.
fn confirm_reset(args: &RunArgs) -> Result<bool> {
    if args.yes {
        return Ok(true);
    }
    let stdin = io::stdin();
    if !stdin.is_terminal() {
        return Err(crate::failure::usage(
            "invalid_argument",
            "--reset-ids forgets the golden record ids of earlier runs; add --yes to do it outside a terminal",
        ));
    }
    eprint!(
        "This numbers the golden records of {} again from 1, and ids kept in other systems will stop matching. Continue? [y/N] ",
        args.domain
    );
    io::stderr().flush()?;
    let mut answer = String::new();
    stdin.lock().read_line(&mut answer)?;
    Ok(matches!(answer.trim(), "y" | "Y" | "yes" | "YES" | "Yes"))
}

/// What happened to the ids of the run before, leaving out what did not
/// happen.
fn print_ids(ids: &IdCounts) {
    let parts: Vec<String> = [
        (ids.kept, "kept"),
        (ids.changed, "kept with other members"),
        (ids.new, "new"),
        (ids.split, "split off"),
        (ids.merged, "merged into another"),
        (ids.retired, "retired"),
    ]
    .into_iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, what)| format!("{count} {what}"))
    .collect();
    if !parts.is_empty() {
        outln!("Golden record ids: {}", parts.join(", "));
    }
}

/// One line per source: rows, time and what was detected, then what the
/// reader had to do differently.
fn print_source(ui: &Ui, source: &SourceReport) {
    let stats = &source.stats;
    let detected = &stats.detected;
    let mut found = Vec::new();
    if let Some(sheet) = &detected.sheet {
        found.push(format!("sheet {sheet:?}"));
    }
    if let Some(encoding) = &detected.encoding {
        found.push(encoding.clone());
    }
    if let Some(separator) = &detected.separator {
        found.push(format!("separator {separator:?}"));
    }
    if let Some(row) = detected.header_row.filter(|row| *row != 1) {
        found.push(format!("header row {row}"));
    }
    let detail = if found.is_empty() {
        String::new()
    } else {
        format!(" ({})", found.join(", "))
    };
    let mut line = format!(
        "Read {}: {} row(s) in {} ms{detail}",
        source.name, stats.rows_read, stats.duration_ms
    );
    for (count, what) in [
        (detected.rows_skipped, "empty row(s) skipped"),
        (detected.short_rows, "short row(s) filled with empty values"),
        (detected.cell_errors, "cell error(s) read as empty"),
    ] {
        if count > 0 {
            line.push_str(&format!(", {count} {what}"));
        }
    }
    outln!("{line}");
    for warning in &detected.warnings {
        outln!(
            "{}",
            ui.warning(format!("source {}: {warning}", source.name))
        );
    }
}

/// Writes counts as `name 2, other 1`.
/// A value with a warning, as `source/id attribute "value"`.
fn example(example: &fita_engine::WarningExample) -> String {
    match &example.value {
        Some(value) => format!("{} {} {value:?}", example.record, example.attribute),
        None => format!("{} {}", example.record, example.attribute),
    }
}

fn counts(counts: &std::collections::BTreeMap<String, u64>) -> String {
    let parts: Vec<String> = counts
        .iter()
        .map(|(name, count)| format!("{name} {count}"))
        .collect();
    parts.join(", ")
}

/// What the manual decisions did.
fn print_decisions(ui: &Ui, decisions: &DecisionSummary) {
    if decisions.applied > 0 {
        outln!(
            "Applied {} manual decision(s) ahead of the rules",
            decisions.applied
        );
    }
    if decisions.blocked_links > 0 {
        outln!(
            "Manual rejections kept {} link(s) apart",
            decisions.blocked_links
        );
    }
    if decisions.stale > 0 {
        outln!(
            "{}",
            ui.warning(format!(
                "{} manual decision(s) name records this run did not read, so they did nothing",
                decisions.stale
            ))
        );
    }
}

/// The conflicts between rules, and what went to the review queue.
fn print_review(ui: &Ui, domain: &str, project: &Path, review: &ReviewSummary) {
    for (rule, never_merges) in &review.conflicts {
        for (never_merge, count) in never_merges {
            outln!("{}", ui.warning(format!("rules {rule:?} and {never_merge:?} disagree on {count} pair(s): {never_merge:?} keeps them apart until someone reviews them; give {never_merge:?} on_conflict: keep_apart if it is always right")));
        }
    }
    if review.items > 0 {
        outln!(
            "Sent {} pair(s) to review: {}; see fita review list {domain}{}",
            review.items,
            counts(&review.by_rule),
            ui.project_flag(project)
        );
    }
}
