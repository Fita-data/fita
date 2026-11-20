//! Cannot-link constraints: what keeps two groups of records apart.
//!
//! Each source of constraints implements [`CannotLink`], so clustering
//! treats them all the same and a new one, such as the two valid and
//! different tax ids of `docs/ARCHITECTURE.md`, is a new implementation
//! rather than a change to clustering.

use std::collections::HashMap;

use fita_config::{MatchRule, OnConflict};
use fita_core::{NormalizedRecord, RecordPair};

use super::groups::Groups;

/// Why two groups cannot be joined.
pub(crate) enum Blocker {
    /// The `never_merge` rule with this name holds between them.
    Rule(String),
    /// This pair, one record on each side, was rejected by a person.
    Rejection(RecordPair),
}

/// Something that keeps two groups of records apart.
pub(crate) trait CannotLink {
    /// What keeps the groups rooted at `left` and `right` apart, if
    /// anything.
    fn blocker(
        &self,
        groups: &mut Groups,
        records: &[NormalizedRecord],
        left: usize,
        right: usize,
    ) -> Option<Blocker>;

    /// Tells whether it keeps the groups apart without asking anyone, so a
    /// pair between them stays out of the review queue.
    fn settles(
        &self,
        groups: &mut Groups,
        records: &[NormalizedRecord],
        left: usize,
        right: usize,
    ) -> bool;
}

/// The `never_merge` rules of a run.
pub(crate) struct NeverMergeRules<'a> {
    rules: &'a [&'a MatchRule],
}

impl<'a> NeverMergeRules<'a> {
    pub(crate) fn new(rules: &'a [&'a MatchRule]) -> Self {
        Self { rules }
    }

    fn holds(
        rule: &MatchRule,
        groups: &Groups,
        records: &[NormalizedRecord],
        left: usize,
        right: usize,
    ) -> bool {
        groups.members(left).iter().any(|&a| {
            groups
                .members(right)
                .iter()
                .any(|&b| rule.matches(&records[a], &records[b]))
        })
    }
}

impl CannotLink for NeverMergeRules<'_> {
    /// The first rule, in the order written, that holds between a record
    /// of each group.
    fn blocker(
        &self,
        groups: &mut Groups,
        records: &[NormalizedRecord],
        left: usize,
        right: usize,
    ) -> Option<Blocker> {
        self.rules
            .iter()
            .find(|rule| Self::holds(rule, groups, records, left, right))
            .map(|rule| Blocker::Rule(rule.name.clone()))
    }

    /// A rule with `on_conflict: keep_apart` states a fact: when it holds,
    /// nobody is asked, whatever other rules say.
    fn settles(
        &self,
        groups: &mut Groups,
        records: &[NormalizedRecord],
        left: usize,
        right: usize,
    ) -> bool {
        self.rules
            .iter()
            .filter(|rule| rule.on_conflict == OnConflict::KeepApart)
            .any(|rule| Self::holds(rule, groups, records, left, right))
    }
}

/// Pairs a person rejected, by position of their records in this run.
#[derive(Default)]
pub(crate) struct Rejections {
    /// The records each record was rejected with, both ways.
    partners: HashMap<usize, Vec<usize>>,
}

impl Rejections {
    pub(crate) fn add(&mut self, left: usize, right: usize) {
        self.partners.entry(left).or_default().push(right);
        self.partners.entry(right).or_default().push(left);
    }

    /// A rejected pair with a record in each group. Looks up the partners
    /// of the smaller group's records, instead of comparing every record of
    /// one group with every record of the other.
    fn between(
        &self,
        groups: &mut Groups,
        records: &[NormalizedRecord],
        left: usize,
        right: usize,
    ) -> Option<RecordPair> {
        if self.partners.is_empty() {
            return None;
        }
        let (small, large) = if groups.members(left).len() <= groups.members(right).len() {
            (left, right)
        } else {
            (right, left)
        };
        for position in 0..groups.members(small).len() {
            let record = groups.members(small)[position];
            for &partner in self.partners.get(&record).into_iter().flatten() {
                if groups.root(partner) == large {
                    // Two different positions: always a valid pair.
                    return RecordPair::new(
                        records[record].key.clone(),
                        records[partner].key.clone(),
                    )
                    .ok();
                }
            }
        }
        None
    }
}

impl CannotLink for Rejections {
    fn blocker(
        &self,
        groups: &mut Groups,
        records: &[NormalizedRecord],
        left: usize,
        right: usize,
    ) -> Option<Blocker> {
        self.between(groups, records, left, right)
            .map(Blocker::Rejection)
    }

    /// A rejection is a person's answer: there is nothing left to ask.
    fn settles(
        &self,
        groups: &mut Groups,
        records: &[NormalizedRecord],
        left: usize,
        right: usize,
    ) -> bool {
        self.between(groups, records, left, right).is_some()
    }
}
