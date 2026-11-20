//! Runs a domain of a project end to end: read, normalize, match, survive and
//! store.
//!
//! Every run is a full run. It replaces whatever the store held for the
//! domain, the review queue included. Golden record ids are numbered from 1
//! on each run, so they are not stable between runs yet; review items and
//! manual decisions name source records instead.
//!
//! A run goes through one module per step: `sources` reads (a reader per
//! kind of connector), `normalize` runs the packs, `fita_match` groups the
//! records with the manual decisions of `decisions/<domain>.yaml`, `golden`
//! builds the golden records and `report` counts what the summary tells.
//! This file only runs the steps in order and stores the result.
//!
//! The `review` module is [`ReviewService`], the service behind `fita
//! review`: it lists the pairs waiting for a person and writes their
//! decisions, which the next run applies ahead of every rule.

mod error;
mod golden;
mod normalize;
mod report;
mod review;
mod sources;
mod summary;

use std::collections::BTreeMap;
use std::path::Path;

use fita_config::Project;
use fita_core::Store;
use fita_store::FileStore;

use crate::normalize::Normalizer;

pub use error::EngineError;
pub use review::{Clock, PendingReview, ReviewError, ReviewService, ReviewTarget, SystemClock};
pub use summary::{DecisionSummary, NotValid, ReviewSummary, RunSummary};

/// Loads the project in `project_dir`, runs `domain` and saves the result as
/// JSON under `<project_dir>/.fita/`.
pub fn run(project_dir: &Path, domain: &str) -> Result<RunSummary, EngineError> {
    let project = fita_config::load(project_dir)?;
    let mut store = FileStore::new(project_dir);
    run_with_store(&project, domain, &mut store)
}

/// Runs `domain` of an already loaded project and saves the result in `store`.
pub fn run_with_store(
    project: &Project,
    domain_name: &str,
    store: &mut dyn Store,
) -> Result<RunSummary, EngineError> {
    let domain = project
        .domain(domain_name)
        .ok_or_else(|| EngineError::UnknownDomain(domain_name.to_string()))?;
    let sources = project.sources_of(domain_name);
    let rule_set = project.rules_of(domain_name);
    let rules = rule_set.map(|set| set.rules.as_slice()).unwrap_or(&[]);
    let no_strategies = BTreeMap::new();
    let strategies = rule_set.map_or(&no_strategies, |set| &set.survivorship);
    let decisions = project
        .decisions_of(domain_name)
        .map(|set| set.decisions.as_slice())
        .unwrap_or(&[]);

    let normalizer = Normalizer::new(project, domain, &sources)?;
    let source_records = sources::read_sources(&sources)?;
    let normalized = normalizer.normalize(&source_records);
    let not_valid_by_rule =
        report::not_valid_by_rule(rules, &normalized.records, &normalized.codes);

    let matching = fita_match::cluster_with(&normalized.records, rules, decisions);
    let oversized_blocks = report::oversized_blocks(&matching.oversized_blocks);
    let blocked_links = report::blocked_links(&matching.blocked);
    let decision_summary = report::decision_summary(decisions, &normalized.records, &matching);
    let review_summary = report::review_summary(&matching.review);
    let golden = golden::build(domain, matching.clusters, &normalized.records, strategies)?;

    store.replace_source_records(domain_name, &source_records)?;
    store.replace_normalized_records(domain_name, &normalized.records)?;
    store.replace_master_records(domain_name, &golden.masters)?;
    store.replace_review_items(domain_name, &matching.review)?;

    Ok(RunSummary {
        domain: domain.name.clone(),
        sources: sources.len(),
        source_records: source_records.len(),
        rules: rules.len(),
        links: golden.links,
        links_by_rule: golden.links_by_rule,
        blocked_links,
        not_valid_by_rule,
        oversized_blocks,
        master_records: golden.masters.len(),
        merged_master_records: golden.merged,
        decisions: decision_summary,
        review: review_summary,
        warnings: project.warnings.iter().map(ToString::to_string).collect(),
        warnings_by_code: normalized.warnings_by_code,
        foreign_countries: normalized.foreign_countries,
        values_by_pack: normalized.values_by_pack,
    })
}
