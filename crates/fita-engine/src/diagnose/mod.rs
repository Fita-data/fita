//! `fita diagnose`: what the last run says about the quality of the data.
//!
//! [`load`] reads the result of the last run and normalizes the source
//! records again for the warnings of each value, which are not stored.
//! [`diagnose`] is pure: it takes that and returns a [`Diagnosis`] that
//! `fita-report` turns into HTML and `--output json` prints.

mod checks;
mod load;

use std::collections::BTreeMap;

use fita_config::{Domain, Project};
use fita_core::{BlockedPair, MasterRecord, NormalizedRecord, ReviewItem};
use jiff::Timestamp;

pub use fita_core::diagnosis::{
    headline, plural, thousands, AttributeQuality, Diagnosis, Example, Finding, Overlap, Severity,
    SizeCount, Summary,
};

pub use load::{load, Loaded};

/// A source record of the last run, normalized again, with the warning
/// codes of its values.
#[derive(Debug, Clone)]
pub struct CheckedRecord {
    /// The normalized record.
    pub record: NormalizedRecord,
    /// Its warning codes (`W_…`), by attribute.
    pub codes: BTreeMap<String, Vec<String>>,
}

/// What [`diagnose`] looks at.
pub struct DiagnoseInput<'a> {
    /// The project, for its name, sources and rules.
    pub project: &'a Project,
    /// The domain.
    pub domain: &'a Domain,
    /// Golden records of the last run.
    pub masters: &'a [MasterRecord],
    /// Every source record of the last run.
    pub records: &'a [CheckedRecord],
    /// Pairs waiting for review.
    pub review: &'a [ReviewItem],
    /// Pairs a `never_merge` rule or a decision kept apart.
    pub blocked: &'a [BlockedPair],
    /// Number of the last run.
    pub run: u64,
    /// When it ran.
    pub ran_at: Option<Timestamp>,
    /// Whether the rules changed since.
    pub rules_changed: bool,
}

/// How to diagnose.
#[derive(Debug, Clone, Copy)]
pub struct DiagnoseOptions {
    /// Examples kept per finding.
    pub top: usize,
    /// Mask personal values in the examples.
    pub mask_personal: bool,
}

impl Default for DiagnoseOptions {
    fn default() -> Self {
        Self {
            top: 20,
            mask_personal: false,
        }
    }
}

/// Diagnoses the last run of a domain.
pub fn diagnose(input: &DiagnoseInput<'_>, options: &DiagnoseOptions) -> Diagnosis {
    let (mut findings, shared_bank_account) = checks::all(input, options);
    findings.retain(|finding| finding.count > 0);
    findings.sort_by(|a, b| a.severity.cmp(&b.severity).then(a.code.cmp(b.code)));
    let records = input.records.len() as u64;
    let golden_records = input.masters.len() as u64;
    let duplication_pct = if records == 0 {
        0.0
    } else {
        (1.0 - golden_records as f64 / records as f64) * 100.0
    };
    let count = |severity: Severity| {
        findings
            .iter()
            .filter(|finding| finding.severity == severity)
            .count() as u64
    };
    let summary = Summary {
        records,
        golden_records,
        duplication_pct,
        critical: count(Severity::Critical),
        warnings: count(Severity::Warning),
        shared_bank_account,
    };
    let sources: Vec<String> = input
        .project
        .sources_of(&input.domain.name)
        .iter()
        .map(|source| source.name.clone())
        .collect();
    let mut diagnosis = Diagnosis {
        project: input.project.name.clone(),
        domain: input.domain.name.clone(),
        run: input.run,
        ran_at: input.ran_at,
        overlap: checks::overlap(&sources, input.masters),
        sizes: checks::sizes(input.masters),
        quality: checks::quality(input),
        sources,
        rules_changed: input.rules_changed,
        masked: options.mask_personal,
        summary,
        headline: String::new(),
        findings,
    };
    diagnosis.headline = headline(&diagnosis);
    diagnosis
}

pub use checks::{
    CONFLICTS, CROSS_SOURCE, DUPLICATES, EMPTY_FIELDS, FOREIGN, FORMAT_ISSUES, INVALID_TAX_ID,
    NEVER_MERGE_HITS, PENDING_REVIEW, PLACEHOLDER_TAX_ID, SHARED_IDENTIFIER, STALE,
};
