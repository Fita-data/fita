//! The review service: the pairs waiting for a person, and what the person
//! decides about them. `fita review` uses it, and so will the API.
//!
//! The queue is the one the last run saved in the [`Store`]. A decision is
//! checked against the project's other decisions and written through a
//! [`DecisionLog`] at once; the next run applies it, ahead of every rule.
//! A pair decided since the last run is no longer pending.

mod clock;
mod error;
mod target;

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use fita_config::{DecisionSet, Project};
use fita_core::{Decision, DecisionLog, NormalizedRecord, RecordKey, ReviewItem, Store, Verdict};

pub use clock::{Clock, SystemClock};
pub use error::ReviewError;
pub use target::ReviewTarget;

/// A pair waiting for review, with its two records as the last run
/// normalized them, so a person can compare their values.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingReview {
    /// The pair, the rule that matched it and, for a conflict, the
    /// `never_merge` rule that kept it apart.
    pub item: ReviewItem,
    /// The record on the left of the pair, if the last run stored it.
    pub left: Option<NormalizedRecord>,
    /// The record on the right of the pair, if the last run stored it.
    pub right: Option<NormalizedRecord>,
}

/// Lists and decides the review queue of a project.
pub struct ReviewService<'a> {
    project: &'a Project,
    store: &'a dyn Store,
    clock: &'a dyn Clock,
    decided_by: Option<String>,
}

impl<'a> ReviewService<'a> {
    /// The service for `project`, whose last runs are in `store`. Decisions
    /// are dated by the system clock.
    pub fn new(project: &'a Project, store: &'a dyn Store) -> Self {
        Self {
            project,
            store,
            clock: &SystemClock,
            decided_by: None,
        }
    }

    /// The same service, signing decisions with `name`, such as the name
    /// in `git config user.name`.
    pub fn decided_by(self, name: Option<String>) -> Self {
        Self {
            decided_by: name.filter(|name| !name.trim().is_empty()),
            ..self
        }
    }

    /// The same service, dating decisions with `clock`.
    pub fn with_clock(self, clock: &'a dyn Clock) -> Self {
        Self { clock, ..self }
    }

    /// The pairs of `domain` waiting for review, highest confidence first:
    /// the queue of the last run, without the pairs decided since.
    pub fn pending(&self, domain: &str) -> Result<Vec<PendingReview>, ReviewError> {
        let decisions = self.decisions(domain)?;
        let items: Vec<ReviewItem> = self
            .store
            .review_items(domain)?
            .into_iter()
            .filter(|item| !decisions.contains(&item.pair))
            .collect();
        let records = self.records_of(domain, &items)?;
        // A record can be in several pairs, so each pair gets its own copy.
        Ok(items
            .into_iter()
            .map(|item| PendingReview {
                left: records.get(item.pair.left()).cloned(),
                right: records.get(item.pair.right()).cloned(),
                item,
            })
            .collect())
    }

    /// Writes to `log` what a person decided about `target`, a pair of
    /// `domain`, and returns the decision. The next run applies it.
    ///
    /// Fails, writing nothing, when the target is not in the last run, when
    /// its pair is already decided, or when the decision would contradict
    /// another one.
    pub fn decide(
        &self,
        log: &mut dyn DecisionLog,
        domain: &str,
        target: ReviewTarget,
        verdict: Verdict,
        note: Option<String>,
    ) -> Result<Decision, ReviewError> {
        let decisions = self.decisions(domain)?;
        self.decide_among(&decisions, log, domain, target, verdict, note)
    }

    /// Like [`ReviewService::decide`], checking the decision against
    /// `decisions` instead of those the project had when it was loaded:
    /// for a session that decides many pairs, or that read the decisions
    /// file again after another program changed it.
    pub fn decide_among(
        &self,
        decisions: &DecisionSet,
        log: &mut dyn DecisionLog,
        domain: &str,
        target: ReviewTarget,
        verdict: Verdict,
        note: Option<String>,
    ) -> Result<Decision, ReviewError> {
        if self.project.domain(domain).is_none() {
            return Err(ReviewError::UnknownDomain(domain.to_string()));
        }
        let (pair, rule) = target.resolve(self.store, domain)?;
        let decision = Decision {
            pair,
            verdict,
            rule,
            // Decisions files keep whole seconds.
            decided_at: Some(whole_seconds(self.clock.now())),
            note: note.filter(|note| !note.trim().is_empty()),
            decided_by: self.decided_by.clone(),
        };
        decisions.check(&decision)?;
        log.append(domain, &decision)?;
        Ok(decision)
    }

    /// The decisions of `domain`, none when it has no decisions file.
    fn decisions(&self, domain: &str) -> Result<Cow<'a, DecisionSet>, ReviewError> {
        if self.project.domain(domain).is_none() {
            return Err(ReviewError::UnknownDomain(domain.to_string()));
        }
        Ok(match self.project.decisions_of(domain) {
            Some(set) => Cow::Borrowed(set),
            None => Cow::Owned(DecisionSet::empty(domain)),
        })
    }

    /// The records of the last run that `items` name, and no others.
    fn records_of(
        &self,
        domain: &str,
        items: &[ReviewItem],
    ) -> Result<HashMap<RecordKey, NormalizedRecord>, ReviewError> {
        let wanted: HashSet<&RecordKey> = items
            .iter()
            .flat_map(|item| [item.pair.left(), item.pair.right()])
            .collect();
        Ok(self
            .store
            .normalized_records(domain)?
            .into_iter()
            .filter(|record| wanted.contains(&record.key))
            .map(|record| (record.key.clone(), record))
            .collect())
    }
}

/// The time without its fraction of a second, as decisions files keep it.
fn whole_seconds(at: jiff::Timestamp) -> jiff::Timestamp {
    jiff::Timestamp::from_second(at.as_second()).unwrap_or(at)
}
