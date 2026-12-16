//! Reading the last run of a domain for [`super::diagnose`].

use fita_config::Project;
use fita_core::{BlockedPair, MasterRecord, ReviewItem, Store};
use jiff::Timestamp;
use rayon::prelude::*;

use super::{CheckedRecord, DiagnoseInput};
use crate::normalize::Normalizer;
use crate::EngineError;

/// The last run of a domain, read and normalized again.
pub struct Loaded {
    /// Golden records.
    pub masters: Vec<MasterRecord>,
    /// Source records with the warnings of their values.
    pub records: Vec<CheckedRecord>,
    /// Pairs waiting for review.
    pub review: Vec<ReviewItem>,
    /// Pairs kept apart.
    pub blocked: Vec<BlockedPair>,
    /// Number of the run.
    pub run: u64,
    /// When it ran.
    pub ran_at: Option<Timestamp>,
    /// Whether the rules changed since.
    pub rules_changed: bool,
}

impl Loaded {
    /// The input of [`super::diagnose`].
    pub fn input<'a>(
        &'a self,
        project: &'a Project,
        domain: &'a fita_config::Domain,
    ) -> DiagnoseInput<'a> {
        DiagnoseInput {
            project,
            domain,
            masters: &self.masters,
            records: &self.records,
            review: &self.review,
            blocked: &self.blocked,
            run: self.run,
            ran_at: self.ran_at,
            rules_changed: self.rules_changed,
        }
    }
}

/// Reads the last run of `domain` from `store`. The source records are
/// normalized again, as the run did, for the warnings of each value, which
/// are not stored; a run that read them can normalize them again.
pub fn load(project: &Project, domain: &str, store: &dyn Store) -> Result<Loaded, EngineError> {
    let domain_config = project
        .domain(domain)
        .ok_or_else(|| EngineError::UnknownDomain(domain.to_string()))?;
    let sources = project.sources_of(domain);
    let normalizer = Normalizer::new(project, domain_config, &sources)?;
    let records = store
        .source_records(domain)?
        .par_iter()
        .map(|record| {
            let outcome = normalizer.normalize_one(record);
            CheckedRecord {
                record: outcome.record,
                codes: outcome.codes,
            }
        })
        .collect();
    let history = store.id_history(domain)?;
    let last = history.as_ref().and_then(|history| history.runs.last());
    Ok(Loaded {
        masters: store.master_records(domain)?,
        records,
        review: store.review_items(domain)?,
        blocked: store.blocked(domain)?,
        run: last.map_or(0, |mark| mark.run),
        ran_at: last.map(|mark| mark.at),
        rules_changed: last.is_some_and(|mark| mark.config_hash != project.config_hash),
    })
}
