//! Picks the value of each attribute of a golden record and keeps where it
//! comes from.
//!
//! Strategies are tried in order until one gives a value. If none does, the
//! first non empty value among the members is taken. Supported strategies are
//! `source(a, b, ...)`, `most_recent` and `most_frequent`.

use std::collections::BTreeMap;

use fita_core::{ChosenValue, NormalizedRecord, Strategy};

/// Chooses a value for every attribute in `attributes` from the `members` of
/// one cluster.
///
/// `members` must be in a stable order, because ties and the fallback pick the
/// first one. `strategies` gives the configured strategies per attribute.
/// Attributes that are empty in every member are left out of the result.
pub fn survive(
    members: &[&NormalizedRecord],
    attributes: &[String],
    strategies: &BTreeMap<String, Vec<Strategy>>,
) -> BTreeMap<String, ChosenValue> {
    let mut chosen = BTreeMap::new();
    for attribute in attributes {
        let configured = strategies.get(attribute).map(Vec::as_slice).unwrap_or(&[]);
        if let Some(value) = choose(members, attribute, configured) {
            chosen.insert(attribute.clone(), value);
        }
    }
    chosen
}

/// Chooses the value of one attribute.
pub fn choose(
    members: &[&NormalizedRecord],
    attribute: &str,
    strategies: &[Strategy],
) -> Option<ChosenValue> {
    for strategy in strategies {
        let picked = match strategy {
            Strategy::Source(sources) => by_source(members, attribute, sources),
            Strategy::MostRecent => most_recent(members, attribute),
            Strategy::MostFrequent => most_frequent(members, attribute),
            Strategy::FirstNonEmpty => first_non_empty(members, attribute),
        };
        if let Some(record) = picked {
            return Some(chosen_value(record, attribute, strategy.clone()));
        }
    }
    first_non_empty(members, attribute)
        .map(|record| chosen_value(record, attribute, Strategy::FirstNonEmpty))
}

fn by_source<'a>(
    members: &[&'a NormalizedRecord],
    attribute: &str,
    sources: &[String],
) -> Option<&'a NormalizedRecord> {
    for source in sources {
        let found = members
            .iter()
            .find(|record| &record.key.source == source && record.value(attribute).is_some());
        if let Some(record) = found {
            return Some(record);
        }
    }
    None
}

/// The member with the latest modification time that has a value. Members
/// without a modification time are not considered. Ties go to the first.
fn most_recent<'a>(
    members: &[&'a NormalizedRecord],
    attribute: &str,
) -> Option<&'a NormalizedRecord> {
    let mut best: Option<&NormalizedRecord> = None;
    for record in members {
        if record.value(attribute).is_none() {
            continue;
        }
        let Some(modified_at) = record.modified_at else {
            continue;
        };
        let newer = match best.and_then(|best| best.modified_at) {
            Some(best_time) => modified_at > best_time,
            None => true,
        };
        if newer {
            best = Some(record);
        }
    }
    best
}

/// The first member with the value most members have. Ties go to the value
/// that appears first.
fn most_frequent<'a>(
    members: &[&'a NormalizedRecord],
    attribute: &str,
) -> Option<&'a NormalizedRecord> {
    let mut best: Option<(&'a NormalizedRecord, usize)> = None;
    for (position, record) in members.iter().enumerate() {
        let Some(value) = record.value(attribute) else {
            continue;
        };
        // Count each value once, at its first member.
        let seen_before = members[..position]
            .iter()
            .any(|earlier| earlier.value(attribute) == Some(value));
        if seen_before {
            continue;
        }
        let count = members[position..]
            .iter()
            .filter(|later| later.value(attribute) == Some(value))
            .count();
        if best.is_none_or(|(_, most)| count > most) {
            best = Some((record, count));
        }
    }
    best.map(|(record, _)| record)
}

fn first_non_empty<'a>(
    members: &[&'a NormalizedRecord],
    attribute: &str,
) -> Option<&'a NormalizedRecord> {
    members
        .iter()
        .find(|record| record.value(attribute).is_some())
        .copied()
}

fn chosen_value(record: &NormalizedRecord, attribute: &str, strategy: Strategy) -> ChosenValue {
    ChosenValue {
        value: record.value(attribute).unwrap_or_default().to_string(),
        record: record.key.clone(),
        strategy,
    }
}
