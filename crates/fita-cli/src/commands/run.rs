use std::path::Path;
use std::process::ExitCode;

use anyhow::Result;
use fita_engine::{DecisionSummary, ReviewSummary};
use fita_store::STATE_DIR;

use crate::cli::{Output, RunArgs};

pub fn run(args: &RunArgs, output: Output) -> Result<ExitCode> {
    let summary = fita_engine::run(&args.project, &args.domain)?;
    match output {
        Output::Json => super::print_json(&summary)?,
        Output::Text => {
            // Project warnings first: they are about the files, and the
            // results then stay at the bottom of the terminal.
            for warning in &summary.warnings {
                println!("warning: {warning}");
            }
            println!(
                "Ran {}: {} source(s), {} record(s), {} rule(s)",
                summary.domain, summary.sources, summary.source_records, summary.rules
            );
            println!(
                "Found {} link(s) and built {} golden record(s), {} of them from more than one record",
                summary.links, summary.master_records, summary.merged_master_records
            );
            for (rule, count) in &summary.links_by_rule {
                println!("Rule {rule:?} made {count} link(s)");
            }
            for (rule, count) in &summary.blocked_links {
                println!("Rule {rule:?} kept {count} link(s) apart");
            }
            print_decisions(&summary.decisions);
            print_review(&summary.domain, &args.project, &summary.review);
            for (rule, not_valid) in &summary.not_valid_by_rule {
                // A never_merge rule does not skip records, it cannot
                // protect them.
                let effect = if not_valid.never_merge {
                    "could not protect"
                } else {
                    "skipped"
                };
                for (attribute, codes) in &not_valid.values {
                    println!(
                        "Rule {rule:?} {effect} records whose {attribute} is not valid: {}",
                        counts(codes)
                    );
                }
            }
            for (rule, count) in &summary.oversized_blocks {
                println!(
                    "warning: rule {rule:?} left {count} group(s) of records uncompared, too large to compare pair by pair"
                );
            }
            if !summary.warnings_by_code.is_empty() {
                println!(
                    "Values with warnings: {}",
                    counts(&summary.warnings_by_code)
                );
            }
            for (pack, attributes) in &summary.values_by_pack {
                println!("Pack {pack} checked: {}", counts(attributes));
            }
            for (country, attributes) in &summary.foreign_countries {
                println!(
                    "warning: values of {country}, which has no pack in this project: {}",
                    counts(attributes)
                );
            }
            println!("Saved in {}", args.project.join(STATE_DIR).display());
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Writes counts as `name 2, other 1`.
fn counts(counts: &std::collections::BTreeMap<String, u64>) -> String {
    let parts: Vec<String> = counts
        .iter()
        .map(|(name, count)| format!("{name} {count}"))
        .collect();
    parts.join(", ")
}

/// What the manual decisions did.
fn print_decisions(decisions: &DecisionSummary) {
    if decisions.applied > 0 {
        println!(
            "Applied {} manual decision(s) ahead of the rules",
            decisions.applied
        );
    }
    if decisions.blocked_links > 0 {
        println!(
            "Manual rejections kept {} link(s) apart",
            decisions.blocked_links
        );
    }
    if decisions.stale > 0 {
        println!(
            "warning: {} manual decision(s) name records this run did not read, so they did nothing",
            decisions.stale
        );
    }
}

/// The conflicts between rules, and what went to the review queue.
fn print_review(domain: &str, project: &Path, review: &ReviewSummary) {
    for (rule, never_merges) in &review.conflicts {
        for (never_merge, count) in never_merges {
            println!(
                "warning: rules {rule:?} and {never_merge:?} disagree on {count} pair(s): {never_merge:?} keeps them apart until someone reviews them; give {never_merge:?} on_conflict: keep_apart if it is always right"
            );
        }
    }
    if review.items > 0 {
        println!(
            "Sent {} pair(s) to review: {}; see fita review list {domain} --project {}",
            review.items,
            counts(&review.by_rule),
            project.display()
        );
    }
}
