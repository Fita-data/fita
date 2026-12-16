//! What carries out the actions of a session on the project: decisions go
//! to `decisions/<domain>.yaml` through the same [`ReviewService`] as
//! `fita review accept` and `reject`.

use std::path::Path;

use fita_config::{DecisionFiles, DecisionSet, Project};
use fita_core::{Store, Verdict};
use fita_engine::{Explainer, ReviewError, ReviewService, ReviewTarget};

use crate::pair::PairView;

/// Carries out decisions, undos and explanations.
pub trait Desk {
    /// Writes the decision about `pair`. `Err` says why it cannot be
    /// written; `Ok` may carry a warning to show.
    fn decide(
        &mut self,
        pair: &PairView,
        verdict: Verdict,
        note: Option<String>,
    ) -> Result<Option<String>, String>;

    /// Takes back the decision about `pair`.
    fn undo(&mut self, pair: &PairView) -> Result<(), String>;

    /// The full explanation of `pair`, as lines of text.
    fn explain(&mut self, pair: &PairView, show_personal: bool) -> Vec<String>;
}

/// The desk of a project folder.
pub struct FileDesk<'a> {
    project: &'a Project,
    store: &'a dyn Store,
    domain: String,
    files: DecisionFiles,
    decisions: DecisionSet,
    /// The decisions file as this session last saw it.
    seen: String,
    decided_by: Option<String>,
}

impl<'a> FileDesk<'a> {
    /// The desk of the project in `dir`, deciding pairs of `domain` signed
    /// with `decided_by`.
    pub fn new(
        dir: &Path,
        project: &'a Project,
        store: &'a dyn Store,
        domain: &str,
        decided_by: Option<String>,
    ) -> Result<Self, String> {
        let files = DecisionFiles::new(dir);
        let decisions = files.read_set(domain).map_err(|error| error.to_string())?;
        let seen = files.text(domain).map_err(|error| error.to_string())?;
        Ok(Self {
            project,
            store,
            domain: domain.to_string(),
            files,
            decisions,
            seen,
            decided_by,
        })
    }

    /// Reads the decisions again when another program changed the file
    /// since this session last wrote it, and says so.
    fn reload_if_changed(&mut self) -> Result<Option<String>, String> {
        let now = self
            .files
            .text(&self.domain)
            .map_err(|error| error.to_string())?;
        if now == self.seen {
            return Ok(None);
        }
        self.decisions = self
            .files
            .read_set(&self.domain)
            .map_err(|error| error.to_string())?;
        self.seen = now;
        Ok(Some(
            "the decisions file changed outside this session; it was read again".to_string(),
        ))
    }

    fn remember(&mut self) -> Result<(), String> {
        self.seen = self
            .files
            .text(&self.domain)
            .map_err(|error| error.to_string())?;
        Ok(())
    }
}

impl Desk for FileDesk<'_> {
    fn decide(
        &mut self,
        pair: &PairView,
        verdict: Verdict,
        note: Option<String>,
    ) -> Result<Option<String>, String> {
        let warning = self.reload_if_changed()?;
        let service =
            ReviewService::new(self.project, self.store).decided_by(self.decided_by.clone());
        let target = ReviewTarget::Records(
            pair.item.pair.left().clone(),
            pair.item.pair.right().clone(),
        );
        match service.decide_among(
            &self.decisions,
            &mut self.files,
            &self.domain,
            target,
            verdict,
            note,
        ) {
            Ok(decision) => {
                self.decisions.decisions.push(decision);
                self.remember()?;
                Ok(warning)
            }
            Err(ReviewError::Decision(reason)) => Err(reason.to_string()),
            Err(error) => Err(error.to_string()),
        }
    }

    fn undo(&mut self, pair: &PairView) -> Result<(), String> {
        self.reload_if_changed()?;
        self.files
            .remove(&self.domain, &pair.item.pair)
            .map_err(|error| error.to_string())?;
        self.decisions
            .decisions
            .retain(|decision| decision.pair != pair.item.pair);
        self.remember()
    }

    fn explain(&mut self, pair: &PairView, show_personal: bool) -> Vec<String> {
        let explainer =
            match Explainer::load(self.project, &self.domain, self.store, !show_personal) {
                Ok(explainer) => explainer,
                Err(error) => return vec![error.to_string()],
            };
        let left = pair.item.pair.left().to_string();
        let right = pair.item.pair.right().to_string();
        match explainer.pair(&left, &right) {
            Ok(explanation) => crate::explain_lines(&explanation),
            Err(error) => vec![error.to_string()],
        }
    }
}
