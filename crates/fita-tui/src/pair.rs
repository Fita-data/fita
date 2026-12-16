//! A pair waiting for review, with everything the screen shows about it.

use std::collections::{HashMap, HashSet};

use fita_config::Project;
use fita_core::{mask_personal, MasterId, RecordKey, ReviewItem, SourceRecord, Store};
use fita_engine::{ReviewError, ReviewService};
use fita_expr::ConditionTrace;

/// One attribute of a pair: the value of each record as read and as
/// normalized.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeRow {
    /// The attribute.
    pub name: String,
    /// Value of the left record as the source has it.
    pub left_raw: Option<String>,
    /// Value of the right record as the source has it.
    pub right_raw: Option<String>,
    /// Value of the left record after normalization.
    pub left: Option<String>,
    /// Value of the right record after normalization.
    pub right: Option<String>,
    /// Whether the attribute is personal, masked unless shown.
    pub personal: bool,
}

impl AttributeRow {
    /// Whether both records have the same normalized value.
    pub fn same(&self) -> bool {
        self.left.is_some() && self.left == self.right
    }

    /// The two values to show: normalized or raw, masked when personal and
    /// not shown.
    pub fn shown(&self, normalized: bool, show_personal: bool) -> (Option<String>, Option<String>) {
        let (left, right) = if normalized {
            (&self.left, &self.right)
        } else {
            (&self.left_raw, &self.right_raw)
        };
        let mask = |value: &Option<String>| {
            value.as_ref().map(|value| {
                if self.personal && !show_personal {
                    mask_personal(value)
                } else {
                    value.clone()
                }
            })
        };
        (mask(left), mask(right))
    }
}

/// The golden record of a record in the last run, and its size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Golden {
    /// Its id.
    pub id: MasterId,
    /// Its source records.
    pub records: usize,
}

/// A pair waiting for review and what the screen shows about it.
#[derive(Debug, Clone, PartialEq)]
pub struct PairView {
    /// The pair, its rule and confidence.
    pub item: ReviewItem,
    /// The id of the pair, as `fita review list` shows it.
    pub id: String,
    /// The declared attributes of the domain, in order.
    pub rows: Vec<AttributeRow>,
    /// Each condition of the rule on the two records.
    pub why: Vec<ConditionTrace>,
    /// The golden record of each record in the last run.
    pub golden: (Option<Golden>, Option<Golden>),
}

impl PairView {
    /// Whether `text`, in lower case, is in the rule or in a value.
    pub fn matches(&self, text: &str) -> bool {
        if text.is_empty() {
            return true;
        }
        let found = |value: &Option<String>| {
            value
                .as_deref()
                .is_some_and(|value| value.to_lowercase().contains(text))
        };
        self.item.rule.to_lowercase().contains(text)
            || self.id.contains(text)
            || self.rows.iter().any(|row| {
                found(&row.left_raw)
                    || found(&row.right_raw)
                    || found(&row.left)
                    || found(&row.right)
            })
    }

    /// Whether `attribute` is personal in this pair.
    pub fn personal(&self, attribute: &str) -> bool {
        self.rows
            .iter()
            .any(|row| row.personal && attribute.split('.').next() == Some(row.name.as_str()))
    }
}

/// The pairs of `domain` waiting for review, as the last run left them,
/// without those decided since.
pub fn load(
    project: &Project,
    domain: &str,
    store: &dyn Store,
) -> Result<Vec<PairView>, ReviewError> {
    let pending = ReviewService::new(project, store).pending(domain)?;
    let Some(domain_config) = project.domain(domain) else {
        return Err(ReviewError::UnknownDomain(domain.to_string()));
    };
    let wanted: HashSet<&RecordKey> = pending
        .iter()
        .flat_map(|pair| [pair.item.pair.left(), pair.item.pair.right()])
        .collect();
    let raw: HashMap<RecordKey, SourceRecord> = store
        .source_records(domain)?
        .into_iter()
        .filter(|record| wanted.contains(&record.key))
        .map(|record| (record.key.clone(), record))
        .collect();
    let mut golden: HashMap<RecordKey, Golden> = HashMap::new();
    for master in store.master_records(domain)? {
        for member in &master.members {
            if wanted.contains(member) {
                golden.insert(
                    member.clone(),
                    Golden {
                        id: master.id.clone(),
                        records: master.members.len(),
                    },
                );
            }
        }
    }
    let rules = project
        .rules_of(domain)
        .map(|set| set.rules.as_slice())
        .unwrap_or(&[]);
    let views = pending
        .into_iter()
        .map(|pending| {
            let (left_key, right_key) = (pending.item.pair.left(), pending.item.pair.right());
            let raw_value = |key: &RecordKey, attribute: &str| {
                raw.get(key)
                    .and_then(|record| record.values.get(attribute))
                    .filter(|value| !value.trim().is_empty())
                    .cloned()
            };
            let value = |record: &Option<fita_core::NormalizedRecord>, attribute: &str| {
                record
                    .as_ref()
                    .and_then(|record| record.values.get(attribute))
                    .cloned()
            };
            let rows = domain_config
                .attributes
                .iter()
                .map(|attribute| AttributeRow {
                    name: attribute.name.clone(),
                    left_raw: raw_value(left_key, &attribute.name),
                    right_raw: raw_value(right_key, &attribute.name),
                    left: value(&pending.left, &attribute.name),
                    right: value(&pending.right, &attribute.name),
                    personal: attribute.personal,
                })
                .collect();
            let why = match (
                rules.iter().find(|rule| rule.name == pending.item.rule),
                &pending.left,
                &pending.right,
            ) {
                (Some(rule), Some(left), Some(right)) => rule
                    .condition
                    .conditions()
                    .into_iter()
                    .map(|condition| condition.explain_with(left, right, &rule.case_sensitive))
                    .collect(),
                _ => Vec::new(),
            };
            PairView {
                id: pending.item.id().to_string(),
                golden: (
                    golden.get(left_key).cloned(),
                    golden.get(right_key).cloned(),
                ),
                rows,
                why,
                item: pending.item,
            }
        })
        .collect();
    Ok(views)
}
