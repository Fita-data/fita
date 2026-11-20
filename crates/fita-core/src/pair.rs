use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::stable_hash::stable_hash;
use crate::{IdError, PairError, RecordKey};

/// Number of hexadecimal digits in a [`PairId`].
const PAIR_ID_DIGITS: usize = 12;

/// Two different records, smaller key first, so the same two records always
/// make the same pair whatever order they are given in.
///
/// Golden record ids change from run to run, so review items and manual
/// decisions name the records themselves, through a pair.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "PairFields")]
pub struct RecordPair {
    left: RecordKey,
    right: RecordKey,
}

/// The fields of a [`RecordPair`] as stored, checked when read back.
#[derive(Deserialize)]
struct PairFields {
    left: RecordKey,
    right: RecordKey,
}

impl TryFrom<PairFields> for RecordPair {
    type Error = PairError;

    fn try_from(fields: PairFields) -> Result<Self, Self::Error> {
        Self::new(fields.left, fields.right)
    }
}

impl RecordPair {
    /// Builds the pair of `a` and `b`, in either order. Fails when they are
    /// the same record.
    pub fn new(a: RecordKey, b: RecordKey) -> Result<Self, PairError> {
        match a.cmp(&b) {
            Ordering::Less => Ok(Self { left: a, right: b }),
            Ordering::Greater => Ok(Self { left: b, right: a }),
            Ordering::Equal => Err(PairError::SameRecord(a)),
        }
    }

    /// The record with the smaller key.
    pub fn left(&self) -> &RecordKey {
        &self.left
    }

    /// The record with the larger key.
    pub fn right(&self) -> &RecordKey {
        &self.right
    }

    /// Tells whether `key` is one of the two records.
    pub fn contains(&self, key: &RecordKey) -> bool {
        &self.left == key || &self.right == key
    }

    /// Short id of the pair, the same on every run and every machine, used
    /// to name a review item on the command line.
    pub fn id(&self) -> PairId {
        let hash = stable_hash(&[
            &self.left.source,
            &self.left.id,
            &self.right.source,
            &self.right.id,
        ]);
        PairId(hash >> (64 - 4 * PAIR_ID_DIGITS))
    }
}

impl fmt::Display for RecordPair {
    /// Writes `billing/3 + crm/C-4`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} + {}", self.left, self.right)
    }
}

/// Short, stable id of a [`RecordPair`], written as 12 lowercase
/// hexadecimal digits such as `8f13805256f7`.
///
/// It is a hash of the two record keys, so it never changes for the same
/// two records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PairId(u64);

impl fmt::Display for PairId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:0width$x}", self.0, width = PAIR_ID_DIGITS)
    }
}

impl FromStr for PairId {
    type Err = IdError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let invalid = || IdError::InvalidPairId(text.to_string());
        let is_digit = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
        if text.len() != PAIR_ID_DIGITS || !text.chars().all(is_digit) {
            return Err(invalid());
        }
        u64::from_str_radix(text, 16)
            .map(PairId)
            .map_err(|_| invalid())
    }
}

impl TryFrom<String> for PairId {
    type Error = IdError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<PairId> for String {
    fn from(id: PairId) -> Self {
        id.to_string()
    }
}
