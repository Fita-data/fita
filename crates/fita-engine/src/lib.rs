//! Runs a domain of a project end to end: read, normalize, match, survive and
//! store.
//!
//! Every run is a full run. It replaces whatever the store held for the
//! domain, the review queue included. Golden record ids are stable: `ids`
//! gives each cluster the id of the old golden record it shares most
//! members with, and keeps the history of retired ids and where they point.
//! Review items and manual decisions name source records, not ids.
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

mod compact;
pub mod diagnose;
mod error;
mod explain;
pub mod explain_text;
mod golden;
mod ids;
mod links;
mod lookup;
mod normalize;
mod progress;
mod report;
mod review;
mod source_test;
mod sources;
pub mod suggest;
mod summary;

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

use fita_config::Project;
use fita_core::{IdHistory, RecordKey, RecordView, RunEnd, RunMark, Store};
use fita_store::FileStore;
use rayon::prelude::*;

use crate::compact::{CompactRecord, Names};
use crate::normalize::{Counts, Normalizer};

/// Source records normalized and written at a time.
const NORMALIZE_CHUNK: usize = 8_192;

pub use error::EngineError;
pub use explain::{
    DecisionNote, ExplainError, Explainer, LinkExplanation, MasterExplanation, Member,
    PairExplanation, RecordExplanation, RuleCheck,
};
pub use ids::{assign_ids, IdCounts};
pub use lookup::{Found, Hit, Lookup, LookupError};
pub use progress::{NoProgress, Phase, Progress};
pub use review::{Clock, PendingReview, ReviewError, ReviewService, ReviewTarget, SystemClock};
pub use source_test::{test_source, AttributeTest, Example, SourceTest};
pub use sources::{check_sources, open_connector, SourceProblem, SourceReport};
pub use summary::{DecisionSummary, NotValid, ReviewSummary, RunSummary, Timings, WarningExample};

/// Loads the project in `project_dir`, runs `domain` and saves the result
/// under `<project_dir>/.fita/`.
pub fn run(project_dir: &Path, domain: &str) -> Result<RunSummary, EngineError> {
    run_with(project_dir, domain, &RunOptions::default())
}

/// How to run a domain. The default runs every source and shows no progress.
#[derive(Clone, Copy)]
pub struct RunOptions<'a> {
    /// Told where the run is.
    pub progress: &'a dyn Progress,
    /// Forget the golden record ids of earlier runs and number them again
    /// from 1, as on a first run.
    pub reset_ids: bool,
    /// Threads to normalize, compare and build golden records with. `None`
    /// uses one per core. The result is the same with any number.
    pub threads: Option<usize>,
    /// Read only these sources of the domain, to try something out. Empty
    /// reads them all. The result is saved as usual, and its summary says
    /// which sources were left out.
    pub sources: &'a [String],
}

impl Default for RunOptions<'_> {
    fn default() -> Self {
        Self {
            progress: &NoProgress,
            reset_ids: false,
            threads: None,
            sources: &[],
        }
    }
}

/// Like [`run`], with options.
pub fn run_with(
    project_dir: &Path,
    domain: &str,
    options: &RunOptions<'_>,
) -> Result<RunSummary, EngineError> {
    let project = fita_config::load(project_dir)?;
    let mut store = FileStore::new(project_dir);
    run_with_store_and(&project, domain, &mut store, options)
}

/// Runs `domain` of an already loaded project and saves the result in `store`.
pub fn run_with_store(
    project: &Project,
    domain_name: &str,
    store: &mut dyn Store,
) -> Result<RunSummary, EngineError> {
    run_with_store_and(project, domain_name, store, &RunOptions::default())
}

/// Like [`run_with_store`], with options.
pub fn run_with_store_and(
    project: &Project,
    domain_name: &str,
    store: &mut dyn Store,
    options: &RunOptions<'_>,
) -> Result<RunSummary, EngineError> {
    let progress = options.progress;
    let domain = project
        .domain(domain_name)
        .ok_or_else(|| EngineError::UnknownDomain(domain_name.to_string()))?;
    let mut sources = project.sources_of(domain_name);
    let mut warnings: Vec<String> = project.warnings.iter().map(ToString::to_string).collect();
    if !options.sources.is_empty() {
        for name in options.sources {
            match project.sources.iter().find(|source| &source.name == name) {
                None => return Err(EngineError::UnknownSource(name.clone())),
                Some(source) if source.domain != domain_name => {
                    return Err(EngineError::SourceOfOtherDomain {
                        source_name: name.clone(),
                        domain: source.domain.clone(),
                    })
                }
                Some(_) => {}
            }
        }
        let left_out: Vec<&str> = sources
            .iter()
            .filter(|source| !options.sources.contains(&source.name))
            .map(|source| source.name.as_str())
            .collect();
        if !left_out.is_empty() {
            warnings.push(format!(
                "only some sources were read (--source), so this result leaves out the records of {}",
                left_out.join(", ")
            ));
        }
        sources.retain(|source| options.sources.contains(&source.name));
    }
    let rule_set = project.rules_of(domain_name);
    let rules = rule_set.map(|set| set.rules.as_slice()).unwrap_or(&[]);
    let no_strategies = BTreeMap::new();
    let strategies = rule_set.map_or(&no_strategies, |set| &set.survivorship);
    let decisions = project
        .decisions_of(domain_name)
        .map(|set| set.decisions.as_slice())
        .unwrap_or(&[]);

    let pool = match options.threads {
        Some(threads) => Some(
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .map_err(|error| EngineError::Threads {
                    threads,
                    message: error.to_string(),
                })?,
        ),
        None => None,
    };

    let normalizer = Normalizer::new(project, domain, &sources)?;
    let mut history = if options.reset_ids {
        IdHistory::default()
    } else {
        previous_ids(store, domain_name)?
    };
    let run = store.last_run(domain_name)? + 1;

    let mut writer = store.begin_run(domain_name, run)?;
    let names = Names::new(domain.all_attributes().map(|a| a.name.clone()));
    let mut counts = Counts::new(domain);
    let mut records: Vec<CompactRecord<'_>> = Vec::new();
    let mut codes = Vec::new();
    // Read, normalize and write a chunk at a time: each source record is let
    // go once written, and only the compact copy of its normalized record
    // stays, so the raw and the normalized records are never all in memory.
    let run_started = Instant::now();
    let mut normalizing = Duration::ZERO;
    progress.start(Phase::Read, None);
    let source_reports = sources::stream_sources(&sources, NORMALIZE_CHUNK, |chunk| {
        let started = Instant::now();
        let outcomes = run_parallel(&pool, || {
            chunk
                .par_iter()
                .map(|record| normalizer.normalize_one(record))
                .collect::<Vec<_>>()
        });
        normalizing += started.elapsed();
        writer.source_records(&chunk)?;
        let mut normalized = Vec::with_capacity(outcomes.len());
        for (mut outcome, source) in outcomes.into_iter().zip(&chunk) {
            counts.add(&mut outcome, source);
            codes.push(outcome.codes);
            normalized.push(outcome.record);
        }
        drop(chunk);
        writer.normalized_records(&normalized)?;
        progress.advance(normalized.len() as u64);
        records.extend(
            normalized
                .into_iter()
                .map(|record| CompactRecord::new(record, &names)),
        );
        Ok(())
    })?;
    let source_count = records.len();
    let mut timings = Timings {
        read: millis(run_started.elapsed().saturating_sub(normalizing)),
        normalize: millis(normalizing),
        ..Timings::default()
    };
    progress.finish(Phase::Read, source_count as u64);
    progress.start(Phase::Normalize, Some(source_count as u64));
    progress.finish(Phase::Normalize, source_count as u64);
    let not_valid_by_rule = report::not_valid_by_rule(rules, &records, &codes);
    drop(codes);

    progress.start(Phase::Compare, Some(records.len() as u64));
    let started = Instant::now();
    let matching = run_parallel(&pool, || {
        fita_match::cluster_with_options(
            &records,
            rules,
            decisions,
            &fita_match::MatchOptions {
                max_block_size: project.max_block_size,
            },
        )
    });
    timings.compare = millis(started.elapsed());
    let started = Instant::now();
    progress.finish(Phase::Compare, records.len() as u64);
    progress.start(Phase::Cluster, None);
    progress.finish(Phase::Cluster, matching.clusters.len() as u64);
    let oversized_blocks = report::oversized_blocks(&matching.oversized_blocks);
    let blocked_links = report::blocked_links(&matching.blocked);
    let decision_summary = report::decision_summary(decisions, &records, &matching);
    let review_summary = report::review_summary(&matching.review);
    let blocked = links::blocked_pairs(&matching);

    progress.start(Phase::Survive, Some(matching.clusters.len() as u64));
    let groups: Vec<Vec<&RecordKey>> = matching
        .clusters
        .iter()
        .map(|cluster| {
            cluster
                .members
                .iter()
                .map(|&index| records[index].key())
                .collect()
        })
        .collect();
    let mark = RunMark {
        run,
        at: jiff::Timestamp::now(),
        config_hash: project.config_hash.clone(),
    };
    let (ids, id_counts) = assign_ids(&mut history, &domain.prefix, &groups, mark)?;
    drop(groups);
    timings.cluster = millis(started.elapsed());
    let started = Instant::now();
    let golden = golden::build(
        domain,
        matching.clusters,
        ids,
        &records,
        strategies,
        writer.as_mut(),
        &pool,
    )?;
    progress.finish(Phase::Survive, golden.masters as u64);
    drop(records);
    timings.survive = millis(started.elapsed());
    // The summary is saved during the write, so the saved one has no time
    // for it; the one returned does.
    timings.total = millis(run_started.elapsed());

    let summary = RunSummary {
        domain: domain.name.clone(),
        source_count: sources.len(),
        sources: source_reports,
        source_records: source_count,
        rules: rules.len(),
        links: golden.links,
        links_by_rule: golden.links_by_rule,
        blocked_links,
        not_valid_by_rule,
        oversized_blocks,
        master_records: golden.masters,
        merged_master_records: golden.merged,
        decisions: decision_summary,
        review: review_summary,
        warnings,
        only_sources: options.sources.to_vec(),
        timings_ms: timings.clone(),
        warnings_by_code: counts.warnings_by_code,
        warning_examples: counts.warning_examples,
        foreign_countries: counts.foreign_countries,
        values_by_pack: counts.values_by_pack,
        ids: id_counts,
    };

    progress.start(Phase::Write, None);
    let started = Instant::now();
    // The summary always serializes: it is plain data.
    let summary_json = serde_json::to_string_pretty(&summary).ok();
    writer.commit(&RunEnd {
        review_items: &matching.review,
        summary: summary_json.as_deref(),
        config_hash: &project.config_hash,
        ids: &history,
        links: &golden.stored,
        blocked: &blocked,
    })?;
    progress.finish(Phase::Write, summary.master_records as u64);
    let mut summary = summary;
    summary.timings_ms.write = Some(millis(started.elapsed()));
    summary.timings_ms.total = millis(run_started.elapsed());
    Ok(summary)
}

/// Milliseconds of `duration`, as the summary counts time.
fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

/// Runs `work` in `pool` when the run has its own number of threads, and
/// in rayon's shared pool otherwise.
pub(crate) fn run_parallel<R: Send>(
    pool: &Option<rayon::ThreadPool>,
    work: impl FnOnce() -> R + Send,
) -> R {
    match pool {
        Some(pool) => pool.install(work),
        None => work(),
    }
}

/// The id history of `domain`. A domain last run before there was one keeps
/// the ids of its stored golden records, so nothing changes name.
fn previous_ids(store: &dyn Store, domain: &str) -> Result<IdHistory, EngineError> {
    if let Some(history) = store.id_history(domain)? {
        return Ok(history);
    }
    Ok(IdHistory::from_masters(&store.master_records(domain)?))
}
