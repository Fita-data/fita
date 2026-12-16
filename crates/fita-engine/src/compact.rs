//! A compact copy of a normalized record, the one a run keeps in memory
//! while it matches and builds golden records. A [`NormalizedRecord`] keeps
//! each attribute name and value in its own allocation inside a tree; this
//! keeps all the values of a record in one string, the attributes as small
//! numbers, and reads them through [`RecordView`] like the original.

use fita_core::{NormalizedRecord, RecordKey, RecordView};
use jiff::Timestamp;

/// The attribute names of a run, sorted, so a record can name an attribute
/// by its position.
#[derive(Debug, Default)]
pub(crate) struct Names {
    names: Vec<String>,
}

impl Names {
    /// The names given, sorted and without repeats.
    pub(crate) fn new(names: impl IntoIterator<Item = String>) -> Self {
        let mut names: Vec<String> = names.into_iter().collect();
        names.sort();
        names.dedup();
        Self { names }
    }

    /// The position of `name`, if it is one of the names.
    fn id(&self, name: &str) -> Option<u16> {
        let position = self
            .names
            .binary_search_by(|known| known.as_str().cmp(name))
            .ok()?;
        u16::try_from(position).ok()
    }
}

/// A normalized record in little memory. See the module documentation.
#[derive(Debug)]
pub(crate) struct CompactRecord<'n> {
    key: RecordKey,
    modified_at: Option<Timestamp>,
    /// Every value, one after another, in attribute order.
    text: Box<str>,
    /// For each value, in attribute order: its attribute and where its text
    /// ends in `text`.
    index: Box<[(u16, u32)]>,
    /// The attributes whose value a validator found valid, in order.
    valid: Box<[u16]>,
    names: &'n Names,
}

impl<'n> CompactRecord<'n> {
    /// The compact copy of `record`. Attributes not in `names` are left
    /// out: matching and survivorship only read the attributes of the
    /// domain, which `names` holds.
    pub(crate) fn new(record: NormalizedRecord, names: &'n Names) -> Self {
        let NormalizedRecord {
            key,
            values,
            modified_at,
            valid,
        } = record;
        let mut text = String::with_capacity(values.values().map(String::len).sum());
        let mut index = Vec::with_capacity(values.len());
        // `values` iterates in name order and `names` is sorted, so the
        // positions come out in order too.
        for (name, value) in &values {
            let Some(id) = names.id(name) else {
                continue;
            };
            text.push_str(value);
            index.push((id, u32::try_from(text.len()).unwrap_or(u32::MAX)));
        }
        let valid: Vec<u16> = valid.iter().filter_map(|name| names.id(name)).collect();
        Self {
            key,
            modified_at,
            text: text.into_boxed_str(),
            index: index.into_boxed_slice(),
            valid: valid.into_boxed_slice(),
            names,
        }
    }
}

impl RecordView for CompactRecord<'_> {
    fn key(&self) -> &RecordKey {
        &self.key
    }

    fn value(&self, attribute: &str) -> Option<&str> {
        let id = self.names.id(attribute)?;
        let position = self
            .index
            .binary_search_by_key(&id, |&(known, _)| known)
            .ok()?;
        let start = match position {
            0 => 0,
            _ => self.index[position - 1].1 as usize,
        };
        let end = self.index[position].1 as usize;
        self.text.get(start..end)
    }

    fn is_valid(&self, attribute: &str) -> bool {
        let Some(id) = self.names.id(attribute) else {
            return false;
        };
        self.valid.binary_search(&id).is_ok()
            && self.value(attribute).is_some_and(|value| !value.is_empty())
    }

    fn modified_at(&self) -> Option<Timestamp> {
        self.modified_at
    }
}
