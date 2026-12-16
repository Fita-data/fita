use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::str::FromStr;

use jiff::Timestamp;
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
    pub modified_at: Option<Timestamp>,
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
    pub modified_at: Option<Timestamp>,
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

/// What matching and survivorship read from a record: its key, its values
/// and which of them are valid. [`NormalizedRecord`] is one; the engine
/// keeps a compact one of its own for large runs.
pub trait RecordView: Sync {
    /// Where the record comes from.
    fn key(&self) -> &RecordKey;

    /// The normalized value of `attribute`, or `None` if it has none.
    fn value(&self, attribute: &str) -> Option<&str>;

    /// Tells whether `attribute` has a value that a validator checked and
    /// found no problem in.
    fn is_valid(&self, attribute: &str) -> bool;

    /// Last modification time reported by the source, if it has one.
    fn modified_at(&self) -> Option<Timestamp>;
}

impl RecordView for NormalizedRecord {
    fn key(&self) -> &RecordKey {
        &self.key
    }

    fn value(&self, attribute: &str) -> Option<&str> {
        NormalizedRecord::value(self, attribute)
    }

    fn is_valid(&self, attribute: &str) -> bool {
        NormalizedRecord::is_valid(self, attribute)
    }

    fn modified_at(&self) -> Option<Timestamp> {
        self.modified_at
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
    /// The value of the first member whose value a pack validated without
    /// warnings.
    Valid,
    /// The value with the most characters wins. Ties go to the first member.
    Longest,
    /// The first non empty value of the cluster. It can be written, and it
    /// is always the last resort when no configured strategy gave a value.
    FirstNonEmpty,
}

impl fmt::Display for Strategy {
    /// Writes the strategy as rules write it, such as `most_recent` or
    /// `source(crm, billing)`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(sources) => write!(f, "source({})", sources.join(", ")),
            Self::MostRecent => f.write_str("most_recent"),
            Self::MostFrequent => f.write_str("most_frequent"),
            Self::Valid => f.write_str("valid"),
            Self::Longest => f.write_str("longest"),
            Self::FirstNonEmpty => f.write_str("first_non_empty"),
        }
    }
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
