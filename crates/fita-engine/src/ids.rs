//! Stable golden record ids: each new cluster takes the id of the old golden
//! record it shares most members with, so ids survive new records and new
//! rules. Pure: the history comes in and goes out, nothing is read or
//! written here.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use fita_core::{IdEntry, IdError, IdHistory, IdStatus, MasterId, RecordKey, RunMark};
use serde::Serialize;

/// What a run did to the golden record ids, for the summary.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct IdCounts {
    /// Ids kept with the same members.
    pub kept: u64,
    /// Ids kept with different members.
    pub changed: u64,
    /// New ids for clusters that share no member with an old golden record.
    pub new: u64,
    /// Old ids retired because their members joined another golden record.
    pub merged: u64,
    /// New ids for clusters split out of an old golden record that kept its
    /// id elsewhere.
    pub split: u64,
    /// Old ids retired because none of their members exists any more.
    pub retired: u64,
}

/// Gives an id to each of `groups`, the members of the clusters of this
/// run, from `history`, and updates `history` with the run `mark`. Returns
/// the id of each group, in order, and what changed.
///
/// 1. Each pair of a new group and an active old id that share members is
///    ranked by shared members, then by size of the old id, then by id,
///    then by group order.
/// 2. Going down that ranking, an old id goes to a group when neither has
///    been given yet.
/// 3. Groups left get new ids, in group order, from `next_sequence`.
/// 4. Old ids left are retired, pointing to the id of the group that holds
///    most of their old members (the smaller id on a tie), or to nothing
///    when none of those exists. Redirects to an id retired now move to
///    where it points, so they always end at an active id and never loop.
///
/// With an empty history the ids follow the order of `groups`, from 1.
pub fn assign_ids(
    history: &mut IdHistory,
    prefix: &str,
    groups: &[Vec<&RecordKey>],
    mark: RunMark,
) -> Result<(Vec<MasterId>, IdCounts), IdError> {
    let run = mark.run;
    let mut counts = IdCounts::default();

    // Which active old id each member had.
    let mut old_id_of: HashMap<&RecordKey, &MasterId> = HashMap::new();
    for (id, entry) in &history.masters {
        if entry.status == IdStatus::Active {
            for member in &entry.members {
                old_id_of.insert(member, id);
            }
        }
    }

    // Shared members of every (group, old id) pair that has some.
    let mut pairs: Vec<(usize, usize, &MasterId, usize)> = Vec::new();
    let mut overlaps_old = vec![false; groups.len()];
    for (group, members) in groups.iter().enumerate() {
        let mut shared: BTreeMap<&MasterId, usize> = BTreeMap::new();
        for member in members {
            if let Some(id) = old_id_of.get(*member) {
                *shared.entry(id).or_default() += 1;
            }
        }
        overlaps_old[group] = !shared.is_empty();
        for (id, count) in shared {
            let size = history
                .masters
                .get(id)
                .map_or(0, |entry| entry.members.len());
            pairs.push((count, size, id, group));
        }
    }
    pairs.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then(b.1.cmp(&a.1))
            .then(a.2.cmp(b.2))
            .then(a.3.cmp(&b.3))
    });

    let mut given: Vec<Option<MasterId>> = vec![None; groups.len()];
    let mut taken: BTreeSet<&MasterId> = BTreeSet::new();
    for (_, _, id, group) in pairs {
        if given[group].is_none() && !taken.contains(id) {
            given[group] = Some(id.clone());
            taken.insert(id);
        }
    }
    // Active old ids that no group took: they are retired below.
    let leaving: Vec<MasterId> = history
        .masters
        .iter()
        .filter(|(id, entry)| entry.status == IdStatus::Active && !taken.contains(id))
        .map(|(id, _)| id.clone())
        .collect();
    drop(taken);
    drop(old_id_of);

    let mut ids = Vec::with_capacity(groups.len());
    for (group, members) in groups.iter().enumerate() {
        let id = match given[group].take() {
            Some(id) => {
                // Invariant: `given` only holds ids taken from the history.
                let entry = history
                    .masters
                    .get_mut(&id)
                    .expect("an id given to a group comes from the history");
                if same_members(&entry.members, members) {
                    counts.kept += 1;
                } else {
                    counts.changed += 1;
                    let before: HashSet<&RecordKey> = entry.members.iter().collect();
                    let mut joined = BTreeMap::new();
                    for &member in members {
                        let since = if before.contains(member) {
                            entry.joined.get(member).copied()
                        } else {
                            Some(run)
                        };
                        if let Some(since) = since {
                            joined.insert(member.clone(), since);
                        }
                    }
                    drop(before);
                    entry.joined = joined;
                    entry.members = owned(members);
                }
                id
            }
            None => {
                let id = MasterId::new(prefix, history.next_sequence)?;
                history.next_sequence += 1;
                if overlaps_old[group] {
                    counts.split += 1;
                } else {
                    counts.new += 1;
                }
                history.masters.insert(
                    id.clone(),
                    IdEntry {
                        members: owned(members),
                        created_run: run,
                        joined: BTreeMap::new(),
                        status: IdStatus::Active,
                        redirect_to: None,
                        retired_run: None,
                    },
                );
                id
            }
        };
        ids.push(id);
    }

    // The id each member has now, to know where retired ids went.
    let mut new_id_of: HashMap<&RecordKey, &MasterId> = HashMap::new();
    for (members, id) in groups.iter().zip(&ids) {
        for &member in members {
            new_id_of.insert(member, id);
        }
    }
    let mut retired_now: BTreeMap<MasterId, Option<MasterId>> = BTreeMap::new();
    for id in leaving {
        let Some(entry) = history.masters.get(&id) else {
            continue;
        };
        let mut destinations: BTreeMap<&MasterId, usize> = BTreeMap::new();
        for member in &entry.members {
            if let Some(&new_id) = new_id_of.get(member) {
                *destinations.entry(new_id).or_default() += 1;
            }
        }
        // Most members wins; on a tie the earlier, smaller id stays, as the
        // map goes in id order.
        let target = destinations
            .into_iter()
            .fold(None::<(&MasterId, usize)>, |best, (id, count)| match best {
                Some((_, best_count)) if best_count >= count => best,
                _ => Some((id, count)),
            })
            .map(|(id, _)| id.clone());
        retired_now.insert(id, target);
    }
    drop(new_id_of);

    for (id, target) in &retired_now {
        if let Some(entry) = history.masters.get_mut(id) {
            entry.status = IdStatus::Retired;
            entry.members.clear();
            entry.joined.clear();
            entry.redirect_to = target.clone();
            entry.retired_run = Some(run);
        }
        if target.is_some() {
            counts.merged += 1;
        } else {
            counts.retired += 1;
        }
    }
    // Ids retired before that pointed to one retired now follow it.
    for entry in history.masters.values_mut() {
        if let Some(target) = &entry.redirect_to {
            if let Some(next) = retired_now.get(target) {
                entry.redirect_to = next.clone();
            }
        }
    }
    history.runs.push(mark);
    Ok((ids, counts))
}

/// True when `old` and `new` hold the same members, in any order.
fn same_members(old: &[RecordKey], new: &[&RecordKey]) -> bool {
    if old.len() != new.len() {
        return false;
    }
    let old: BTreeSet<&RecordKey> = old.iter().collect();
    new.iter().all(|member| old.contains(member))
}

fn owned(members: &[&RecordKey]) -> Vec<RecordKey> {
    members.iter().map(|&member| member.clone()).collect()
}
