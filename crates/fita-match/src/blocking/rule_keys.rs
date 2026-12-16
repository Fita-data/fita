//! Blocking on the keys of the deciding rules: the values of their `equal`
//! conditions and the first or last characters of their `prefix` and
//! `suffix` ones. Merge and review rules both need a key, as both need the
//! matcher to find their pairs.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use fita_config::MatchRule;
use fita_core::RecordView;

use super::{Blocking, Blocks, RuleBlocks};
use crate::OversizedBlock;

/// The [`Blocking`] strategy used until blocking is configurable: records
/// that share the key of a merge or review rule are compared.
pub(crate) struct RuleKeys;

impl Blocking for RuleKeys {
    fn blocks(
        &self,
        records: &[&dyn RecordView],
        deciding_rules: &[&MatchRule],
        max_block_size: usize,
    ) -> Blocks {
        let mut oversized = Vec::new();
        let rules = deciding_rules
            .iter()
            .map(|rule| {
                let mut groups = Vec::new();
                let mut group_of = vec![None; records.len()];
                for group in key_groups(records, rule) {
                    if group.len() > max_block_size {
                        oversized.push(OversizedBlock {
                            rule: rule.name.clone(),
                            size: group.len(),
                        });
                        continue;
                    }
                    let number = u32::try_from(groups.len()).ok();
                    for &record in &group {
                        group_of[record] = number;
                    }
                    groups.push(group);
                }
                RuleBlocks { groups, group_of }
            })
            .collect();
        Blocks { rules, oversized }
    }
}

/// Groups of two or more records with the same values for every key of
/// `rule` (the values of its `equal` conditions, and the first or last
/// characters of its `prefix` and `suffix` ones), in order of their first
/// record. Records without one of those values are in no group, and neither
/// are records that cannot satisfy a `valid` condition of the rule, so a
/// value shared by many records that is not valid, such as a placeholder
/// id, makes no group at all.
///
/// Keys are kept as a 64-bit hash of their values, so a million records
/// take little memory. Two different keys with the same hash would only
/// put two groups together: their records are compared and the rule,
/// which checks the values themselves, does not join them.
fn key_groups(records: &[&dyn RecordView], rule: &MatchRule) -> Vec<Vec<usize>> {
    let keys = rule.keys();
    if keys.is_empty() {
        return Vec::new();
    }
    let must_be_valid = rule.condition.valid_attributes();
    let mut group_of_key: HashMap<u64, usize> = HashMap::new();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    'records: for (index, &record) in records.iter().enumerate() {
        if !must_be_valid
            .iter()
            .all(|attribute| record.is_valid(attribute))
        {
            continue;
        }
        // Keys are in lower case unless the attribute compares with its case.
        let mut hasher = DefaultHasher::new();
        for part in &keys {
            match part.group_text(record, &rule.case_sensitive) {
                Some(value) => value.hash(&mut hasher),
                None => continue 'records,
            }
        }
        let position = *group_of_key.entry(hasher.finish()).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[position].push(index);
    }
    groups.retain(|group| group.len() > 1);
    groups
}
