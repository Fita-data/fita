//! The history of golden record ids of a domain, which keeps them stable
//! between runs.

use std::collections::BTreeMap;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::{MasterId, MasterRecord, RecordKey};

/// Every golden record id a domain has given, with the members it had last
/// and whether it is still in use. A run reads it to give each new cluster
/// the id of the old golden record it shares most members with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdHistory {
    /// Number of the next new id.
    pub next_sequence: u64,
    /// Every id given, active or retired, by id.
    pub masters: BTreeMap<MasterId, IdEntry>,
    /// The runs that changed this history, oldest first.
    pub runs: Vec<RunMark>,
}

impl Default for IdHistory {
    fn default() -> Self {
        Self {
            next_sequence: 1,
            masters: BTreeMap::new(),
            runs: Vec::new(),
        }
    }
}

impl IdHistory {
    /// A history for golden records written before there was one: each
    /// keeps its id and its members, as if a run numbered 0 had given them,
    /// so nothing changes name on the first run with a history.
    pub fn from_masters(masters: &[MasterRecord]) -> Self {
        let mut history = Self::default();
        for master in masters {
            history.next_sequence = history
                .next_sequence
                .max(master.id.number().saturating_add(1));
            history.masters.insert(
                master.id.clone(),
                IdEntry {
                    members: master.members.clone(),
                    created_run: 0,
                    joined: BTreeMap::new(),
                    status: IdStatus::Active,
                    redirect_to: None,
                    retired_run: None,
                },
            );
        }
        history
    }

    /// Where `id` points now: itself when active, the id it redirects to
    /// when retired into another, and `None` when it is unknown or was
    /// retired without one.
    pub fn resolve(&self, id: &MasterId) -> Option<&MasterId> {
        let entry = self.masters.get(id)?;
        match entry.status {
            IdStatus::Active => self.masters.get_key_value(id).map(|(key, _)| key),
            IdStatus::Retired => entry.redirect_to.as_ref(),
        }
    }

    /// The run in which `member` joined golden record `id`, as far as the
    /// history knows: the run that gave the id unless it joined later.
    pub fn joined_run(&self, id: &MasterId, member: &RecordKey) -> Option<u64> {
        let entry = self.masters.get(id)?;
        Some(
            entry
                .joined
                .get(member)
                .copied()
                .unwrap_or(entry.created_run),
        )
    }

    /// When run number `run` ran, if this history has it.
    pub fn run_at(&self, run: u64) -> Option<Timestamp> {
        self.runs
            .iter()
            .find(|mark| mark.run == run)
            .map(|mark| mark.at)
    }

    /// The run number of the last run in this history, 0 if there is none.
    pub fn last_run(&self) -> u64 {
        self.runs.last().map_or(0, |mark| mark.run)
    }
}

/// One id of an [`IdHistory`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdEntry {
    /// Members of the golden record in the last run that had it; empty once
    /// retired.
    pub members: Vec<RecordKey>,
    /// Run that gave the id; 0 for ids given before there was a history.
    pub created_run: u64,
    /// Members that joined after `created_run`, with the run they joined
    /// in. The others have been members since the id was given.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub joined: BTreeMap<RecordKey, u64>,
    /// Whether the id is in use.
    pub status: IdStatus,
    /// For a retired id, the active id that holds most of its old members,
    /// if any of them still exist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub redirect_to: Option<MasterId>,
    /// For a retired id, the run that retired it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired_run: Option<u64>,
}

/// Whether an id is in use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IdStatus {
    /// A golden record of the last run has it.
    Active,
    /// No golden record has it any more. It is never given again.
    Retired,
}

/// A run that changed an [`IdHistory`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunMark {
    /// Number of the run in the project.
    pub run: u64,
    /// When it ran.
    pub at: Timestamp,
    /// Hash of the project files it used.
    pub config_hash: String,
}
