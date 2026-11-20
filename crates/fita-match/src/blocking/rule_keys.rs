//! Blocking on the keys of the deciding rules: the values of their `equal`
//! conditions and the first or last characters of their `prefix` and
//! `suffix` ones. Merge and review rules both need a key, as both need the
//! matcher to find their pairs.

use std::collections::{HashMap, HashSet};

use fita_config::MatchRule;
use fita_core::NormalizedRecord;

use super::{Blocking, Candidates, Pair, MAX_BLOCK_SIZE};
use crate::OversizedBlock;

/// The [`Blocking`] strategy used until blocking is configurable: records
/// that share the key of a merge or review rule are compared.
pub(crate) struct RuleKeys;

impl Blocking for RuleKeys {
    /// Every pair of records sharing the key of some deciding rule, sorted,
    /// plus the groups too large to expand.
    fn candidates(
        &self,
        records: &[NormalizedRecord],
        deciding_rules: &[&MatchRule],
    ) -> Candidates {
        let mut pairs: HashSet<Pair> = HashSet::new();
        let mut oversized = Vec::new();
        for rule in deciding_rules {
            for group in key_groups(records, rule) {
                if group.len() > MAX_BLOCK_SIZE {
                    oversized.push(OversizedBlock {
                        rule: rule.name.clone(),
                        size: group.len(),
                    });
                    continue;
                }
                for (position, &left) in group.iter().enumerate() {
                    for &right in &group[position + 1..] {
                        pairs.insert((left, right));
                    }
                }
            }
        }
        // A hash set has no stable order; sorting keeps runs reproducible.
        let mut pairs: Vec<Pair> = pairs.into_iter().collect();
        pairs.sort_unstable();
        Candidates { pairs, oversized }
    }
}

/// Groups of two or more records with the same values for every key of
/// `rule` (the values of its `equal` conditions, and the first or last
/// characters of its `prefix` and `suffix` ones), in order of their first
/// record. Records without one
/// of those values are in no group, and neither are records that cannot
/// satisfy a `valid` condition of the rule, so a value shared by many records
/// that is not valid, such as a placeholder id, makes no group at all.
fn key_groups(records: &[NormalizedRecord], rule: &MatchRule) -> Vec<Vec<usize>> {
    let keys = rule.keys();
    if keys.is_empty() {
        return Vec::new();
    }
    let must_be_valid = rule.condition.valid_attributes();
    // Keys are in lower case unless the attribute compares with its case.
    let mut group_of_key: HashMap<Vec<String>, usize> = HashMap::new();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    'records: for (index, record) in records.iter().enumerate() {
        if !must_be_valid
            .iter()
            .all(|attribute| record.is_valid(attribute))
        {
            continue;
        }
        let mut key = Vec::with_capacity(keys.len());
        for part in &keys {
            match part.group_text(record, &rule.case_sensitive) {
                Some(value) => key.push(value),
                None => continue 'records,
            }
        }
        let position = *group_of_key.entry(key).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[position].push(index);
    }
    groups.retain(|group| group.len() > 1);
    groups
}
