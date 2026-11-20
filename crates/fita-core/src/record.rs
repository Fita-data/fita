use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{IdError, MasterId};

/// Identifies one record in one source: the source name plus the record id
/// the source system uses.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RecordKey {
    /// Name of the source, as configured in `sources/`.
    pub source: String,
    /// Id of the record inside the source.
    pub id: String,
}

impl RecordKey {
    /// Builds a key from a source name and a record id.
    pub fn new(source: impl Into<String>, id: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            id: id.into(),
        }
    }
}

impl fmt::Display for RecordKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.source, self.id)
    }
}

impl FromStr for RecordKey {
    type Err = IdError;

    /// Reads `source/id`, as written by `Display`. Source names never have a
    /// `/`, so the first one ends the source and the id may have more.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text.split_once('/') {
            Some((source, id)) if !source.is_empty() && !id.is_empty() => Ok(Self::new(source, id)),
            _ => Err(IdError::InvalidRecordKey(text.to_string())),
        }
    }
}

/// A record as read from a source, with raw values already mapped to domain
/// attributes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceRecord {
    /// Where the record comes from.
    pub key: RecordKey,
    /// Raw value per attribute, exactly as read.
    pub values: BTreeMap<String, String>,
    /// Last modification time reported by the source, if it has one.
    pub modified_at: Option<DateTime<Utc>>,
}

/// A source record after normalization. Empty values are left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalizedRecord {
    /// Where the record comes from.
    pub key: RecordKey,
    /// Normalized value per attribute. Attributes that normalize to an empty
    /// string are not present.
    pub values: BTreeMap<String, String>,
    /// Last modification time reported by the source, if it has one.
    pub modified_at: Option<DateTime<Utc>>,
    /// Attributes whose value a pack validator checked and found no problem
    /// in, such as a tax id with a right check digit. A value no validator
    /// checks, or with any warning, is not here.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub valid: BTreeSet<String>,
}

impl NormalizedRecord {
    /// Returns the normalized value of `attribute`, or `None` if it is empty.
    pub fn value(&self, attribute: &str) -> Option<&str> {
        self.values.get(attribute).map(String::as_str)
    }

    /// Tells whether `attribute` has a value that a validator checked and
    /// found no problem in.
    pub fn is_valid(&self, attribute: &str) -> bool {
        self.valid.contains(attribute) && self.value(attribute).is_some_and(|v| !v.is_empty())
    }
}

/// How a survivorship value was chosen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Strategy {
    /// Priority by source: the first listed source with a value wins.
    Source(Vec<String>),
    /// The value from the record with the latest modification time wins.
    MostRecent,
    /// The value most members have wins. Ties go to the value of the first
    /// member.
    MostFrequent,
    /// No configured strategy gave a value, so the first non empty value of
    /// the cluster was taken. Not configurable, it is always the last resort.
    FirstNonEmpty,
}

/// The value chosen for one attribute of a golden record, with its provenance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChosenValue {
    /// The chosen normalized value.
    pub value: String,
    /// The record the value comes from. Its `source` is the source of the value.
    pub record: RecordKey,
    /// The strategy that chose it.
    pub strategy: Strategy,
}

impl ChosenValue {
    /// Name of the source the value comes from.
    pub fn source(&self) -> &str {
        &self.record.source
    }
}

/// Why two records ended up in the same golden record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatchLink {
    /// One of the two records.
    pub left: RecordKey,
    /// The other record.
    pub right: RecordKey,
    /// Name of the rule that matched them.
    pub rule: String,
    /// Confidence configured for that rule, between 0 and 1.
    pub confidence: f64,
}

/// A golden record: one entity built from one or more source records.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MasterRecord {
    /// Public id, such as `cus_00001`.
    pub id: MasterId,
    /// Domain the record belongs to.
    pub domain: String,
    /// Source records that form this golden record.
    pub members: Vec<RecordKey>,
    /// Links that joined the members. Empty when there is a single member.
    pub links: Vec<MatchLink>,
    /// Chosen value per attribute. Attributes without any value are left out.
    pub values: BTreeMap<String, ChosenValue>,
}
