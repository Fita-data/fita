//! Picks the value of each attribute of a golden record and keeps where it
//! comes from.
//!
//! Strategies are tried in order until one gives a value. If none does, the
//! first non empty value among the members is taken. Supported strategies are
//! `source(a, b, ...)`, `valid`, `most_recent`, `most_frequent`, `longest` and
//! `first_non_empty`.

use std::collections::BTreeMap;

use fita_core::{ChosenValue, RecordView, Strategy};

/// Chooses a value for every attribute in `attributes` from the `members` of
/// one cluster.
///
/// `members` must be in a stable order, because ties and the fallback pick the
/// first one. `strategies` gives the configured strategies per attribute.
/// Attributes that are empty in every member are left out of the result.
pub fn survive<R: RecordView + ?Sized>(
    members: &[&R],
    attributes: &[String],
    strategies: &BTreeMap<String, Vec<Strategy>>,
) -> BTreeMap<String, ChosenValue> {
    survive_with_parents(members, attributes, &BTreeMap::new(), strategies)
}

/// Same as [`survive`], with derived attributes. `parents` gives the parent
/// of each derived attribute, such as `address` for `address.postcode`. A
/// derived attribute without strategies of its own takes its value from the
/// member that gave its parent's, with the parent's strategy, so the parts
/// of one golden value come from one record; if that member has no value
/// for it, it has none. Parents must be in `attributes`.
pub fn survive_with_parents<R: RecordView + ?Sized>(
    members: &[&R],
    attributes: &[String],
    parents: &BTreeMap<String, String>,
    strategies: &BTreeMap<String, Vec<Strategy>>,
) -> BTreeMap<String, ChosenValue> {
    let mut chosen = BTreeMap::new();
    let (follow, own): (Vec<&String>, Vec<&String>) = attributes.iter().partition(|attribute| {
        parents.contains_key(*attribute) && !strategies.contains_key(*attribute)
    });
    for attribute in own {
        let configured = strategies.get(attribute).map(Vec::as_slice).unwrap_or(&[]);
        if let Some(value) = choose(members, attribute, configured) {
            chosen.insert(attribute.clone(), value);
        }
    }
    for attribute in follow {
        let Some(parent) = parents.get(attribute).and_then(|parent| chosen.get(parent)) else {
            continue;
        };
        let member = members.iter().find(|record| *record.key() == parent.record);
        if let Some(value) = member.and_then(|record| record.value(attribute)) {
            let value = ChosenValue {
                value: value.to_string(),
                record: parent.record.clone(),
                strategy: parent.strategy.clone(),
            };
            chosen.insert(attribute.clone(), value);
        }
    }
    chosen
}

/// Chooses the value of one attribute.
pub fn choose<R: RecordView + ?Sized>(
    members: &[&R],
    attribute: &str,
    strategies: &[Strategy],
) -> Option<ChosenValue> {
    for strategy in strategies {
        let picked = match strategy {
            Strategy::Source(sources) => by_source(members, attribute, sources),
            Strategy::MostRecent => most_recent(members, attribute),
            Strategy::MostFrequent => most_frequent(members, attribute),
            Strategy::Valid => first_valid(members, attribute),
            Strategy::Longest => longest(members, attribute),
            Strategy::FirstNonEmpty => first_non_empty(members, attribute),
        };
        if let Some(record) = picked {
            return Some(chosen_value(record, attribute, strategy.clone()));
        }
    }
    first_non_empty(members, attribute)
        .map(|record| chosen_value(record, attribute, Strategy::FirstNonEmpty))
}

fn by_source<'a, R: RecordView + ?Sized>(
    members: &[&'a R],
    attribute: &str,
    sources: &[String],
) -> Option<&'a R> {
    for source in sources {
        let found = members
            .iter()
            .find(|record| &record.key().source == source && record.value(attribute).is_some());
        if let Some(record) = found {
            return Some(record);
        }
    }
    None
}

/// The member with the latest modification time that has a value. Members
/// without a modification time are not considered. Ties go to the first.
fn most_recent<'a, R: RecordView + ?Sized>(members: &[&'a R], attribute: &str) -> Option<&'a R> {
    let mut best: Option<&R> = None;
    for record in members {
        if record.value(attribute).is_none() {
            continue;
        }
        let Some(modified_at) = record.modified_at() else {
            continue;
        };
        let newer = match best.and_then(|best| best.modified_at()) {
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
fn most_frequent<'a, R: RecordView + ?Sized>(members: &[&'a R], attribute: &str) -> Option<&'a R> {
    let mut best: Option<(&'a R, usize)> = None;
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

/// The first member whose value a pack validated without warnings.
fn first_valid<'a, R: RecordView + ?Sized>(members: &[&'a R], attribute: &str) -> Option<&'a R> {
    members
        .iter()
        .find(|record| record.value(attribute).is_some() && record.is_valid(attribute))
        .copied()
}

/// The member whose value has the most characters, not bytes. Ties go to
/// the first.
fn longest<'a, R: RecordView + ?Sized>(members: &[&'a R], attribute: &str) -> Option<&'a R> {
    let mut best: Option<(&'a R, usize)> = None;
    for record in members {
        let Some(value) = record.value(attribute) else {
            continue;
        };
        let length = value.chars().count();
        if best.is_none_or(|(_, most)| length > most) {
            best = Some((record, length));
        }
    }
    best.map(|(record, _)| record)
}

fn first_non_empty<'a, R: RecordView + ?Sized>(
    members: &[&'a R],
    attribute: &str,
) -> Option<&'a R> {
    members
        .iter()
        .find(|record| record.value(attribute).is_some())
        .copied()
}

fn chosen_value<R: RecordView + ?Sized>(
    record: &R,
    attribute: &str,
    strategy: Strategy,
) -> ChosenValue {
    ChosenValue {
        value: record.value(attribute).unwrap_or_default().to_string(),
        record: record.key().clone(),
        strategy,
    }
}
