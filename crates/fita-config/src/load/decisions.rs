//! Loads `decisions/*.yaml`: every decision checked on its own, against the
//! sources of its domain, and against the other decisions of its file.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use fita_core::{Decision, RecordKey, RecordPair};
use serde_saphyr::Spanned;

use super::{Loader, DECISIONS_DIR};
use crate::decisions::{contradictions, parse_decision, DecisionSet};
use crate::entries::{place_of, Place};
use crate::model::{Domain, Source};
use crate::raw::{RawDecision, RawDecisions};

impl Loader<'_> {
    /// Loads `decisions/<domain>.yaml`, at most one file per domain.
    pub(super) fn load_decisions(
        &mut self,
        domains: &[Domain],
        sources: &[Source],
    ) -> Vec<DecisionSet> {
        let files: Vec<(PathBuf, String, RawDecisions)> = self.read_folder(DECISIONS_DIR);
        let mut sets = Vec::new();
        let mut seen = BTreeSet::new();
        for (path, _, raw) in files {
            let Some(domain) = domains.iter().find(|domain| domain.name == raw.domain) else {
                self.error(&path, format!("unknown domain {:?}", raw.domain));
                continue;
            };
            if !seen.insert(raw.domain.clone()) {
                self.error(
                    &path,
                    format!("domain {:?} has more than one decisions file", raw.domain),
                );
                continue;
            }
            let decisions = self.decisions(&path, domain, sources, raw.decisions);
            sets.push(DecisionSet {
                domain: raw.domain,
                decisions,
            });
        }
        sets.sort_by(|a, b| a.domain.cmp(&b.domain));
        sets
    }

    /// The valid decisions of one file, after reporting the others: each
    /// entry on its own, then a pair decided twice, then contradictions.
    fn decisions(
        &mut self,
        path: &Path,
        domain: &Domain,
        sources: &[Source],
        raw: Vec<Spanned<RawDecision>>,
    ) -> Vec<Decision> {
        let mut found: Vec<(Decision, Option<Place>)> = Vec::new();
        let mut pairs: BTreeSet<RecordPair> = BTreeSet::new();
        for entry in raw {
            let place = place_of(&entry);
            let decision = match parse_decision(&entry.value) {
                Ok(decision) => decision,
                Err(problems) => {
                    for problem in problems {
                        self.error_at(path, place, problem);
                    }
                    continue;
                }
            };
            for key in [decision.pair.left(), decision.pair.right()] {
                self.check_decision_source(path, place, domain, sources, key);
            }
            if !pairs.insert(decision.pair.clone()) {
                self.error_at(
                    path,
                    place,
                    format!("{} already has a decision in this file", decision.pair),
                );
                continue;
            }
            found.push((decision, place));
        }
        let all: Vec<&Decision> = found.iter().map(|(decision, _)| decision).collect();
        for position in contradictions(&all) {
            let (decision, place) = &found[position];
            self.error_at(
                path,
                *place,
                format!(
                    "{} is rejected, but accepted pairs in this file put its records in one golden record",
                    decision.pair
                ),
            );
        }
        found.into_iter().map(|(decision, _)| decision).collect()
    }

    /// Reports a record whose source is not one of the domain's: usually a
    /// typo. Whether the record itself exists is only known when a run reads
    /// it.
    fn check_decision_source(
        &mut self,
        path: &Path,
        place: Option<Place>,
        domain: &Domain,
        sources: &[Source],
        key: &RecordKey,
    ) {
        let belongs = sources
            .iter()
            .any(|source| source.name == key.source && source.domain == domain.name);
        if !belongs {
            self.error_at(
                path,
                place,
                format!(
                    "source {:?} does not exist in domain {:?}",
                    key.source, domain.name
                ),
            );
        }
    }
}
