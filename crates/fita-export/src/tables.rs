//! The tables of an export, built from the result of a run.

use std::collections::{BTreeMap, HashMap};

use fita_config::Domain;
use fita_core::{
    mask_personal, IdHistory, IdStatus, MasterId, MasterRecord, NormalizedRecord, RecordKey,
    ReviewItem,
};
use jiff::Timestamp;

use crate::{Column, Table, Value};

/// Masks the values of `masters` that `--mask-personal` masks in `domain`
/// (see [`Domain::masks`]).
pub fn mask_masters(domain: &Domain, masters: &mut [MasterRecord]) {
    for master in masters {
        for (attribute, chosen) in &mut master.values {
            if domain.masks(attribute, &chosen.value) {
                chosen.value = mask_personal(&chosen.value);
            }
        }
    }
}

/// One row per golden record: `master_id`, one text column per attribute
/// in `attributes`, and `member_count`.
pub fn golden(name: &str, attributes: &[&str], masters: &[MasterRecord]) -> Table {
    let mut columns = vec![Column::text("master_id")];
    columns.extend(attributes.iter().map(|attribute| Column::text(*attribute)));
    columns.push(Column::integer("member_count"));
    let mut table = Table::new(name, columns);
    for master in masters {
        table.rows.push(golden_row(master, attributes));
    }
    table
}

fn golden_row(master: &MasterRecord, attributes: &[&str]) -> Vec<Value> {
    let mut row = vec![Value::from(master.id.to_string())];
    row.extend(attributes.iter().map(|attribute| {
        Value::from(
            master
                .values
                .get(*attribute)
                .map(|chosen| chosen.value.clone()),
        )
    }));
    row.push(Value::Integer(count(master.members.len())));
    row
}

/// The dbt table `<domain>_master`: like [`golden`], plus `updated_at`, the
/// time of the run. Derived attributes such as `tax_id.kind` are named
/// `tax_id_kind`, unless the domain has an attribute with that name.
pub fn dbt_master(
    domain: &str,
    attributes: &[&str],
    masters: &[MasterRecord],
    updated_at: Option<Timestamp>,
) -> Table {
    let mut table = golden(&format!("{domain}_master"), attributes, masters);
    for column in &mut table.columns {
        let plain = column.name.replace('.', "_");
        if plain != column.name && !attributes.contains(&plain.as_str()) {
            column.name = plain;
        }
    }
    table.columns.push(Column::time("updated_at"));
    for row in &mut table.rows {
        row.push(Value::from(updated_at));
    }
    table
}

/// One row per member: `master_id`, `source` and `source_id`.
pub fn members(masters: &[MasterRecord]) -> Table {
    let mut table = Table::new(
        "members",
        vec![
            Column::text("master_id"),
            Column::text("source"),
            Column::text("source_id"),
        ],
    );
    for master in masters {
        for member in &master.members {
            table.rows.push(vec![
                Value::from(master.id.to_string()),
                Value::from(member.source.as_str()),
                Value::from(member.id.as_str()),
            ]);
        }
    }
    table
}

/// Like [`members`], with the `rule` and `confidence` of the link that
/// brought each member in: the first link of the golden record that has it
/// on its right, else on its left. Empty for a golden record of one record.
pub fn members_with_rule(masters: &[MasterRecord]) -> Table {
    let mut table = members(masters);
    table.columns.push(Column::text("rule"));
    table.columns.push(Column::float("confidence"));
    let mut row = 0;
    for master in masters {
        for member in &master.members {
            let link = master
                .links
                .iter()
                .find(|link| &link.right == member)
                .or_else(|| master.links.iter().find(|link| &link.left == member));
            let values = &mut table.rows[row];
            values.push(Value::from(link.map(|link| link.rule.clone())));
            values.push(link.map_or(Value::Null, |link| Value::Float(link.confidence)));
            row += 1;
        }
    }
    table
}

/// One row per link: `master_id`, both records, `rule` and `confidence`.
pub fn links(masters: &[MasterRecord]) -> Table {
    let mut table = Table::new(
        "links",
        vec![
            Column::text("master_id"),
            Column::text("left_source"),
            Column::text("left_id"),
            Column::text("right_source"),
            Column::text("right_id"),
            Column::text("rule"),
            Column::float("confidence"),
        ],
    );
    for master in masters {
        for link in &master.links {
            table.rows.push(vec![
                Value::from(master.id.to_string()),
                Value::from(link.left.source.as_str()),
                Value::from(link.left.id.as_str()),
                Value::from(link.right.source.as_str()),
                Value::from(link.right.id.as_str()),
                Value::from(link.rule.as_str()),
                Value::Float(link.confidence),
            ]);
        }
    }
    table
}

/// One row per value of a golden record: `master_id`, `attribute`,
/// `value`, the record it comes from and the `strategy` that chose it.
pub fn provenance(attributes: &[&str], masters: &[MasterRecord]) -> Table {
    let mut table = Table::new(
        "provenance",
        vec![
            Column::text("master_id"),
            Column::text("attribute"),
            Column::text("value"),
            Column::text("source"),
            Column::text("source_id"),
            Column::text("strategy"),
        ],
    );
    for master in masters {
        for attribute in attributes {
            let Some(chosen) = master.values.get(*attribute) else {
                continue;
            };
            table.rows.push(vec![
                Value::from(master.id.to_string()),
                Value::from(*attribute),
                Value::from(chosen.value.as_str()),
                Value::from(chosen.record.source.as_str()),
                Value::from(chosen.record.id.as_str()),
                Value::from(chosen.strategy.to_string()),
            ]);
        }
    }
    table
}

/// The pairs waiting for review, with the values of `attributes` of both
/// records, masked when `mask` and `domain` masks them.
pub fn review(
    domain: &Domain,
    attributes: &[&str],
    items: &[ReviewItem],
    records: &HashMap<RecordKey, NormalizedRecord>,
    mask: bool,
) -> Table {
    let mut columns = vec![
        Column::text("pair_id"),
        Column::text("rule"),
        Column::float("confidence"),
        Column::text("never_merge"),
        Column::text("left"),
        Column::text("right"),
    ];
    for side in ["left", "right"] {
        columns.extend(
            attributes
                .iter()
                .map(|attribute| Column::text(format!("{side}.{attribute}"))),
        );
    }
    let mut table = Table::new("review", columns);
    for item in items {
        let mut row = vec![
            Value::from(item.id().to_string()),
            Value::from(item.rule.as_str()),
            Value::Float(item.confidence),
            Value::from(item.never_merge.clone()),
            Value::from(item.pair.left().to_string()),
            Value::from(item.pair.right().to_string()),
        ];
        for key in [item.pair.left(), item.pair.right()] {
            let record = records.get(key);
            row.extend(attributes.iter().map(|attribute| {
                let value = record.and_then(|record| record.values.get(*attribute));
                Value::from(value.map(|value| {
                    if mask && domain.masks(attribute, value) {
                        mask_personal(value)
                    } else {
                        value.clone()
                    }
                }))
            }));
        }
        table.rows.push(row);
    }
    table
}

/// A sheet of `field` and `value` pairs, such as the project and the time
/// of the run.
pub fn about(fields: &[(&str, String)]) -> Table {
    let mut table = Table::new("about", vec![Column::text("field"), Column::text("value")]);
    for (field, value) in fields {
        table
            .rows
            .push(vec![Value::from(*field), Value::from(value.as_str())]);
    }
    table
}

/// The dbt table `<domain>_crossref`: one row per member with `source`,
/// `source_id`, `master_id`, `valid_from` and `valid_to`. `valid_from` is
/// when the record joined its golden record, as far as `history` knows;
/// `valid_to` is always empty, as only current members are kept.
pub fn crossref(domain: &str, masters: &[MasterRecord], history: Option<&IdHistory>) -> Table {
    let mut table = Table::new(
        format!("{domain}_crossref"),
        vec![
            Column::text("source"),
            Column::text("source_id"),
            Column::text("master_id"),
            Column::time("valid_from"),
            Column::time("valid_to"),
        ],
    );
    for master in masters {
        for member in &master.members {
            let valid_from = history.and_then(|history| {
                history
                    .joined_run(&master.id, member)
                    .and_then(|run| history.run_at(run).or_else(|| first_run_at(history)))
            });
            table.rows.push(vec![
                Value::from(member.source.as_str()),
                Value::from(member.id.as_str()),
                Value::from(master.id.to_string()),
                Value::from(valid_from),
                Value::Null,
            ]);
        }
    }
    table
}

/// Ids given before there was a history count from run 0, which has no
/// time: they take the time of the first run the history has.
fn first_run_at(history: &IdHistory) -> Option<Timestamp> {
    history.runs.first().map(|mark| mark.at)
}

/// The dbt table `master_redirect`: each retired id that points somewhere,
/// with `old_master_id`, `new_master_id` (always an active id: chains are
/// followed) and `redirected_at`, the time of the run that retired it.
pub fn redirects(history: Option<&IdHistory>) -> Table {
    let mut table = Table::new(
        "master_redirect",
        vec![
            Column::text("old_master_id"),
            Column::text("new_master_id"),
            Column::time("redirected_at"),
        ],
    );
    let Some(history) = history else {
        return table;
    };
    for (id, entry) in &history.masters {
        if entry.status != IdStatus::Retired {
            continue;
        }
        let Some(target) = active_target(history, id) else {
            continue;
        };
        table.rows.push(vec![
            Value::from(id.to_string()),
            Value::from(target.to_string()),
            Value::from(entry.retired_run.and_then(|run| history.run_at(run))),
        ]);
    }
    table
}

/// The active id `id` ends at, following redirects; `None` when the chain
/// ends at an id retired without one.
fn active_target<'h>(history: &'h IdHistory, id: &MasterId) -> Option<&'h MasterId> {
    let mut seen: BTreeMap<&MasterId, ()> = BTreeMap::new();
    let mut current = history.resolve(id)?;
    loop {
        let entry = history.masters.get(current)?;
        if entry.status == IdStatus::Active {
            return Some(current);
        }
        if seen.insert(current, ()).is_some() {
            return None;
        }
        current = history.resolve(current)?;
    }
}

fn count(members: usize) -> i64 {
    i64::try_from(members).unwrap_or(i64::MAX)
}
