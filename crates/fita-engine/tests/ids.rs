//! Stable golden record ids: what `assign_ids` gives each cluster, and that
//! redirects always end at an active id.

use std::collections::BTreeSet;

use fita_core::{IdHistory, IdStatus, MasterId, MasterRecord, RecordKey, RunMark};
use fita_engine::{assign_ids, IdCounts};
use proptest::prelude::*;

fn key(id: &str) -> RecordKey {
    RecordKey::new("erp", id)
}

fn group(ids: &[&str]) -> Vec<RecordKey> {
    ids.iter().map(|id| key(id)).collect()
}

fn id(number: u64) -> MasterId {
    MasterId::new("sup", number).unwrap()
}

fn mark(run: u64) -> RunMark {
    RunMark {
        run,
        at: "2026-12-15T10:00:00Z".parse().unwrap(),
        config_hash: "sha256:test".into(),
    }
}

/// Runs `assign_ids` with the next run number of `history`.
fn assign(history: &mut IdHistory, groups: &[Vec<RecordKey>]) -> (Vec<MasterId>, IdCounts) {
    let run = history.last_run() + 1;
    let groups: Vec<Vec<&RecordKey>> = groups.iter().map(|group| group.iter().collect()).collect();
    assign_ids(history, "sup", &groups, mark(run)).unwrap()
}

fn numbers(ids: &[MasterId]) -> Vec<u64> {
    ids.iter().map(MasterId::number).collect()
}

#[test]
fn a_first_run_numbers_the_clusters_in_order() {
    let mut history = IdHistory::default();
    let (ids, counts) = assign(&mut history, &[group(&["1", "2"]), group(&["3"])]);
    assert_eq!(numbers(&ids), [1, 2]);
    assert_eq!(
        counts,
        IdCounts {
            new: 2,
            ..IdCounts::default()
        }
    );
    assert_eq!(history.next_sequence, 3);
    assert_eq!(history.runs, [mark(1)]);
    let entry = &history.masters[&id(1)];
    assert_eq!(entry.members, group(&["1", "2"]));
    assert_eq!(entry.created_run, 1);
    assert_eq!(entry.status, IdStatus::Active);
}

#[test]
fn the_same_clusters_keep_their_ids_in_any_order() {
    let mut history = IdHistory::default();
    assign(&mut history, &[group(&["1", "2"]), group(&["3"])]);
    let (ids, counts) = assign(&mut history, &[group(&["3"]), group(&["2", "1"])]);
    assert_eq!(numbers(&ids), [2, 1]);
    assert_eq!(
        counts,
        IdCounts {
            kept: 2,
            ..IdCounts::default()
        }
    );
}

#[test]
fn a_new_record_changes_members_and_a_new_cluster_gets_the_next_id() {
    let mut history = IdHistory::default();
    assign(&mut history, &[group(&["1", "2"]), group(&["3"])]);
    let (ids, counts) = assign(
        &mut history,
        &[group(&["4"]), group(&["1", "2", "5"]), group(&["3"])],
    );
    assert_eq!(numbers(&ids), [3, 1, 2]);
    assert_eq!(
        counts,
        IdCounts {
            kept: 1,
            changed: 1,
            new: 1,
            ..IdCounts::default()
        }
    );
    assert_eq!(history.masters[&id(1)].members, group(&["1", "2", "5"]));
    assert_eq!(history.masters[&id(3)].created_run, 2);
}

#[test]
fn the_history_keeps_the_run_each_member_joined_in() {
    let mut history = IdHistory::default();
    assign(&mut history, &[group(&["1", "2"])]);
    assign(&mut history, &[group(&["1", "2", "3"])]);
    assign(&mut history, &[group(&["1", "2", "3", "4"])]);
    assert_eq!(history.joined_run(&id(1), &key("1")), Some(1));
    assert_eq!(history.joined_run(&id(1), &key("3")), Some(2));
    assert_eq!(history.joined_run(&id(1), &key("4")), Some(3));
    // A member that leaves and comes back joins again.
    assign(&mut history, &[group(&["1", "2", "4"]), group(&["3"])]);
    assign(&mut history, &[group(&["1", "2", "3", "4"])]);
    assert_eq!(history.joined_run(&id(1), &key("3")), Some(5));
    assert_eq!(history.joined_run(&id(1), &key("4")), Some(3));
    assert_eq!(
        history.run_at(2),
        Some("2026-12-15T10:00:00Z".parse().unwrap())
    );
}

#[test]
fn a_merge_keeps_the_id_with_more_shared_members_and_redirects_the_other() {
    let mut history = IdHistory::default();
    assign(&mut history, &[group(&["1"]), group(&["2", "3"])]);
    let (ids, counts) = assign(&mut history, &[group(&["1", "2", "3"])]);
    assert_eq!(numbers(&ids), [2]);
    assert_eq!(
        counts,
        IdCounts {
            changed: 1,
            merged: 1,
            ..IdCounts::default()
        }
    );
    let retired = &history.masters[&id(1)];
    assert_eq!(retired.status, IdStatus::Retired);
    assert_eq!(retired.redirect_to, Some(id(2)));
    assert_eq!(retired.retired_run, Some(2));
    assert!(retired.members.is_empty());
    assert_eq!(history.resolve(&id(1)), Some(&id(2)));
    assert_eq!(history.resolve(&id(2)), Some(&id(2)));
}

#[test]
fn on_a_tie_the_larger_then_the_smaller_old_id_wins() {
    let mut history = IdHistory::default();
    assign(&mut history, &[group(&["1"]), group(&["2"])]);
    let (ids, _) = assign(&mut history, &[group(&["1", "2"])]);
    assert_eq!(numbers(&ids), [1]);

    let mut history = IdHistory::default();
    assign(&mut history, &[group(&["1"]), group(&["2", "3"])]);
    // One shared member each; the old id with more members wins.
    let (ids, _) = assign(&mut history, &[group(&["1", "2"]), group(&["3"])]);
    assert_eq!(numbers(&ids), [2, 3]);
}

#[test]
fn a_split_keeps_the_id_where_most_members_go_and_numbers_the_rest() {
    let mut history = IdHistory::default();
    assign(&mut history, &[group(&["1", "2", "3"])]);
    let (ids, counts) = assign(&mut history, &[group(&["3"]), group(&["1", "2"])]);
    assert_eq!(numbers(&ids), [2, 1]);
    assert_eq!(
        counts,
        IdCounts {
            changed: 1,
            split: 1,
            ..IdCounts::default()
        }
    );
}

#[test]
fn a_retired_id_points_to_where_most_of_its_members_went() {
    let mut history = IdHistory::default();
    assign(
        &mut history,
        &[
            group(&["a1", "a2", "a3"]),
            group(&["b1", "b2", "b3", "b4"]),
            group(&["c1", "c2", "c3", "c4"]),
        ],
    );
    let (ids, counts) = assign(
        &mut history,
        &[
            group(&["b1", "b2", "b3", "b4", "a1"]),
            group(&["c1", "c2", "c3", "c4", "a2", "a3"]),
        ],
    );
    assert_eq!(numbers(&ids), [2, 3]);
    assert_eq!(counts.merged, 1);
    assert_eq!(history.masters[&id(1)].redirect_to, Some(id(3)));
}

#[test]
fn an_id_whose_records_are_gone_is_retired_without_a_redirect() {
    let mut history = IdHistory::default();
    assign(&mut history, &[group(&["1"]), group(&["2"])]);
    let (ids, counts) = assign(&mut history, &[group(&["2"])]);
    assert_eq!(numbers(&ids), [2]);
    assert_eq!(
        counts,
        IdCounts {
            kept: 1,
            retired: 1,
            ..IdCounts::default()
        }
    );
    let retired = &history.masters[&id(1)];
    assert_eq!(retired.status, IdStatus::Retired);
    assert_eq!(retired.redirect_to, None);
    assert_eq!(history.resolve(&id(1)), None);
    // A retired id is never given again.
    let (ids, _) = assign(&mut history, &[group(&["2"]), group(&["1"])]);
    assert_eq!(numbers(&ids), [2, 3]);
}

#[test]
fn retired_ids_resolve_to_the_id_their_records_have_now() {
    let mut history = IdHistory::default();
    assign(
        &mut history,
        &[group(&["a"]), group(&["b"]), group(&["c", "d"])],
    );
    // 2 joins 3.
    assign(&mut history, &[group(&["a"]), group(&["b", "c", "d"])]);
    assert_eq!(history.masters[&id(2)].redirect_to, Some(id(3)));
    // 1 and 3 join, and 3, the larger, keeps its id.
    let (ids, _) = assign(&mut history, &[group(&["a", "b", "c", "d"])]);
    assert_eq!(numbers(&ids), [3]);
    assert_eq!(history.masters[&id(1)].redirect_to, Some(id(3)));
    // A new record x gets its own id, then joins them too.
    let (ids, _) = assign(&mut history, &[group(&["x"]), group(&["a", "b", "c", "d"])]);
    assert_eq!(numbers(&ids), [4, 3]);
    let (ids, _) = assign(&mut history, &[group(&["x", "a", "b", "c", "d"])]);
    assert_eq!(numbers(&ids), [3]);
    assert_eq!(history.masters[&id(4)].redirect_to, Some(id(3)));
    for retired in [1, 2, 4] {
        assert_eq!(history.resolve(&id(retired)), Some(&id(3)), "{retired}");
    }
}

#[test]
fn redirect_chains_are_flattened() {
    let mut history = IdHistory::default();
    assign(
        &mut history,
        &[
            group(&["a"]),
            group(&["b", "c"]),
            group(&["d", "e", "f", "g"]),
        ],
    );
    // 1 joins 2.
    assign(
        &mut history,
        &[group(&["a", "b", "c"]), group(&["d", "e", "f", "g"])],
    );
    assert_eq!(history.masters[&id(1)].redirect_to, Some(id(2)));
    // 2 joins 3: 1, which pointed to 2, now points to 3.
    assign(&mut history, &[group(&["a", "b", "c", "d", "e", "f", "g"])]);
    assert_eq!(history.masters[&id(2)].redirect_to, Some(id(3)));
    assert_eq!(history.masters[&id(1)].redirect_to, Some(id(3)));
}

#[test]
fn golden_records_written_before_the_history_keep_their_ids() {
    let masters: Vec<MasterRecord> = [(4, group(&["1", "2"])), (9, group(&["3"]))]
        .into_iter()
        .map(|(number, members)| MasterRecord {
            id: id(number),
            domain: "suppliers".into(),
            members,
            links: Vec::new(),
            values: Default::default(),
        })
        .collect();
    let mut history = IdHistory::from_masters(&masters);
    assert_eq!(history.next_sequence, 10);
    assert_eq!(history.last_run(), 0);
    let (ids, counts) = assign(
        &mut history,
        &[group(&["3"]), group(&["1", "2"]), group(&["5"])],
    );
    assert_eq!(numbers(&ids), [9, 4, 10]);
    assert_eq!(counts.kept, 2);
    assert_eq!(counts.new, 1);
}

#[test]
fn ids_grow_past_five_digits() {
    let mut history = IdHistory {
        next_sequence: 99_999,
        ..IdHistory::default()
    };
    let (ids, _) = assign(&mut history, &[group(&["1"]), group(&["2"])]);
    assert_eq!(ids[0].to_string(), "sup_99999");
    assert_eq!(ids[1].to_string(), "sup_100000");
}

/// Runs made of random partitions of some of 24 records.
fn runs() -> impl Strategy<Value = Vec<Vec<Vec<RecordKey>>>> {
    let run = prop::collection::vec(prop::option::of(0..6usize), 24).prop_map(|slots| {
        let mut groups: Vec<Vec<RecordKey>> = vec![Vec::new(); 6];
        for (record, slot) in slots.into_iter().enumerate() {
            if let Some(slot) = slot {
                groups[slot].push(key(&record.to_string()));
            }
        }
        groups.retain(|group| !group.is_empty());
        groups
    });
    prop::collection::vec(run, 1..8)
}

proptest! {
    #[test]
    fn redirects_end_at_an_active_id_and_ids_are_never_given_twice(runs in runs()) {
        let mut history = IdHistory::default();
        let mut ever_given: BTreeSet<MasterId> = BTreeSet::new();
        let mut retired: BTreeSet<MasterId> = BTreeSet::new();
        for groups in &runs {
            let (ids, counts) = assign(&mut history, groups);

            // One distinct id per group, each active with the group's members.
            let distinct: BTreeSet<&MasterId> = ids.iter().collect();
            prop_assert_eq!(distinct.len(), groups.len());
            for (id, group) in ids.iter().zip(groups) {
                let entry = &history.masters[id];
                prop_assert_eq!(entry.status, IdStatus::Active);
                prop_assert_eq!(&entry.members, group);
                prop_assert!(!retired.contains(id), "{} came back", id);
                prop_assert!(id.number() < history.next_sequence);
            }
            let active = history
                .masters
                .values()
                .filter(|entry| entry.status == IdStatus::Active)
                .count();
            prop_assert_eq!(active, groups.len());

            // Every redirect points straight at an active id: no chains,
            // no cycles.
            for (id, entry) in &history.masters {
                if entry.status == IdStatus::Retired {
                    retired.insert(id.clone());
                    if let Some(target) = &entry.redirect_to {
                        prop_assert_eq!(history.masters[target].status, IdStatus::Active);
                    }
                }
            }

            let total = counts.kept + counts.changed + counts.new + counts.split;
            prop_assert_eq!(total, groups.len() as u64);
            let given_before = ever_given.len();
            ever_given.extend(ids.iter().cloned());
            prop_assert_eq!(
                (ever_given.len() - given_before) as u64,
                counts.new + counts.split
            );
        }
    }
}
