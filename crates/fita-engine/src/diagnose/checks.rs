//! The checks of a diagnosis, one function each.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use fita_core::{mask_personal, BlockedBy, MasterRecord, RecordKey, WarningCode};
use fita_normalize::AttributeType;

use super::{
    AttributeQuality, CheckedRecord, DiagnoseInput, DiagnoseOptions, Example, Finding, Overlap,
    Severity, SizeCount,
};

/// Golden records with more than one record of the same source.
pub const DUPLICATES: &str = "D_DUPLICATES";
/// Golden records by how many sources they are in.
pub const CROSS_SOURCE: &str = "D_CROSS_SOURCE";
/// Pairs waiting for review.
pub const PENDING_REVIEW: &str = "D_PENDING_REVIEW";
/// Tax ids a pack found wrong.
pub const INVALID_TAX_ID: &str = "D_INVALID_TAX_ID";
/// Tax ids that are filler, such as `B00000000`.
pub const PLACEHOLDER_TAX_ID: &str = "D_PLACEHOLDER_TAX_ID";
/// A bank account, phone or email shared by different valid tax ids.
pub const SHARED_IDENTIFIER: &str = "D_SHARED_IDENTIFIER";
/// Golden records whose members have different valid tax ids.
pub const CONFLICTS: &str = "D_CONFLICTS";
/// Pairs a `never_merge` rule or a decision kept apart.
pub const NEVER_MERGE_HITS: &str = "D_NEVER_MERGE_HITS";
/// Attributes used in rules that are empty in most records of a source.
pub const EMPTY_FIELDS: &str = "D_EMPTY_FIELDS";
/// Warnings of normalization, by code.
pub const FORMAT_ISSUES: &str = "D_FORMAT_ISSUES";
/// Records of countries without a pack.
pub const FOREIGN: &str = "D_FOREIGN";
/// Old records of golden records that have a newer one.
pub const STALE: &str = "D_STALE";

/// Normalized tax ids that are filler, not ids.
const PLACEHOLDERS: [&str; 7] = [
    "00000000T",
    "X",
    "B00000000",
    "11111111H",
    "NIF",
    "NA",
    "N/A",
];

/// Records sharing one tax id, in different golden records, from which it
/// counts as filler.
const PLACEHOLDER_REPEATS: usize = 5;

/// Share of empty values from which an attribute used in rules is a
/// warning.
const EMPTY_SHARE: f64 = 0.5;

/// Age from which a record is stale when its golden record has a newer one.
const STALE_DAYS: i64 = 5 * 365 + 1;

/// Every check, in the order of the table of the spec.
pub(super) fn all(input: &DiagnoseInput<'_>, options: &DiagnoseOptions) -> (Vec<Finding>, u64) {
    let context = Context::new(input, options);
    let findings = vec![
        context.duplicates(),
        context.cross_source(),
        context.pending_review(),
        context.invalid_tax_id(),
        context.placeholder_tax_id(),
        context.shared_identifier(),
        context.conflicts(),
        context.never_merge_hits(),
        context.empty_fields(),
        context.format_issues(),
        context.foreign(),
        context.stale(),
    ];
    (findings, context.bank.get())
}

/// What the checks share: the input, the records by key and the golden
/// record of each.
struct Context<'a> {
    input: &'a DiagnoseInput<'a>,
    options: &'a DiagnoseOptions,
    by_key: HashMap<&'a RecordKey, &'a CheckedRecord>,
    master_of: HashMap<&'a RecordKey, usize>,
    tax_ids: Vec<&'a str>,
    /// Records sharing a bank account with another valid tax id, counted
    /// by `shared_identifier` for the headline.
    bank: std::cell::Cell<u64>,
}

impl<'a> Context<'a> {
    fn new(input: &'a DiagnoseInput<'a>, options: &'a DiagnoseOptions) -> Self {
        let mut master_of = HashMap::new();
        for (index, master) in input.masters.iter().enumerate() {
            for member in &master.members {
                master_of.insert(member, index);
            }
        }
        Self {
            input,
            options,
            by_key: input
                .records
                .iter()
                .map(|record| (&record.record.key, record))
                .collect(),
            master_of,
            tax_ids: input
                .domain
                .attributes
                .iter()
                .filter(|attribute| attribute.attribute_type == AttributeType::TaxId)
                .map(|attribute| attribute.name.as_str())
                .collect(),
            bank: std::cell::Cell::new(0),
        }
    }

    fn finding(&self, code: &'static str, severity: Severity, title: String) -> Finding {
        Finding {
            code,
            severity,
            title,
            count: 0,
            affected_records: 0,
            examples: Vec::new(),
        }
    }

    /// `value` of `attribute` as the report shows it.
    fn shown(&self, attribute: &str, value: &str) -> String {
        if self.options.mask_personal && self.input.domain.masks(attribute, value) {
            mask_personal(value)
        } else {
            value.to_string()
        }
    }

    fn keep(&self, examples: &mut Vec<Example>) {
        examples.truncate(self.options.top);
    }

    fn duplicates(&self) -> Finding {
        let mut finding = self.finding(
            DUPLICATES,
            Severity::Info,
            "Golden records with more than one record of the same source".into(),
        );
        let mut examples: Vec<(usize, Example)> = Vec::new();
        for master in self.input.masters {
            let mut by_source: BTreeMap<&str, Vec<&RecordKey>> = BTreeMap::new();
            for member in &master.members {
                by_source.entry(&member.source).or_default().push(member);
            }
            let repeated: Vec<(&str, Vec<&RecordKey>)> = by_source
                .into_iter()
                .filter(|(_, members)| members.len() > 1)
                .collect();
            if repeated.is_empty() {
                continue;
            }
            finding.count += 1;
            for (source, members) in repeated {
                finding.affected_records += members.len() as u64;
                examples.push((
                    members.len(),
                    Example {
                        subject: master.id.to_string(),
                        detail: format!("{} records of {source}", members.len()),
                        records: members.iter().map(ToString::to_string).collect(),
                    },
                ));
            }
        }
        examples.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.subject.cmp(&b.1.subject)));
        finding.examples = examples.into_iter().map(|(_, example)| example).collect();
        self.keep(&mut finding.examples);
        finding
    }

    fn cross_source(&self) -> Finding {
        let mut finding = self.finding(
            CROSS_SOURCE,
            Severity::Info,
            "Golden records with records in more than one source".into(),
        );
        let mut by_count: BTreeMap<usize, u64> = BTreeMap::new();
        for master in self.input.masters {
            let sources: BTreeSet<&str> = master
                .members
                .iter()
                .map(|member| member.source.as_str())
                .collect();
            *by_count.entry(sources.len()).or_default() += 1;
            if sources.len() > 1 {
                finding.count += 1;
                finding.affected_records += master.members.len() as u64;
            }
        }
        finding.examples = by_count
            .into_iter()
            .map(|(sources, golden)| Example {
                subject: format!(
                    "{sources} {}",
                    super::plural(sources as u64, "source", "sources")
                ),
                detail: format!(
                    "{golden} golden {}",
                    super::plural(golden, "record", "records")
                ),
                records: Vec::new(),
            })
            .collect();
        finding
    }

    fn pending_review(&self) -> Finding {
        let mut finding = self.finding(
            PENDING_REVIEW,
            Severity::Warning,
            "Pairs waiting for review".into(),
        );
        let mut by_rule: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        let mut records: BTreeSet<&RecordKey> = BTreeSet::new();
        for item in self.input.review {
            by_rule
                .entry(&item.rule)
                .or_default()
                .push(item.id().to_string());
            records.insert(item.pair.left());
            records.insert(item.pair.right());
        }
        finding.count = self.input.review.len() as u64;
        finding.affected_records = records.len() as u64;
        finding.examples = by_rule
            .into_iter()
            .map(|(rule, pairs)| Example {
                subject: rule.to_string(),
                detail: format!(
                    "{} {}",
                    pairs.len(),
                    super::plural(pairs.len() as u64, "pair", "pairs")
                ),
                records: Vec::new(),
            })
            .collect();
        self.keep(&mut finding.examples);
        finding
    }

    fn invalid_tax_id(&self) -> Finding {
        let mut finding = self.finding(
            INVALID_TAX_ID,
            Severity::Warning,
            "Tax ids a pack found wrong".into(),
        );
        // By source and reason: the records.
        let mut by_reason: BTreeMap<(&str, String), Vec<&CheckedRecord>> = BTreeMap::new();
        for record in self.input.records {
            for attribute in &self.tax_ids {
                if record.record.value(attribute).is_none() {
                    continue;
                }
                let Some(codes) = record.codes.get(*attribute) else {
                    continue;
                };
                let Some(code) = codes.iter().find(|code| is_invalid(code)) else {
                    continue;
                };
                by_reason
                    .entry((record.record.key.source.as_str(), code.clone()))
                    .or_default()
                    .push(record);
                finding.count += 1;
            }
        }
        finding.affected_records = finding.count;
        for ((source, code), records) in by_reason {
            let description = WarningCode::from_pack(&code)
                .map(|known| known.description().to_string())
                .unwrap_or_else(|| code.clone());
            finding.examples.push(Example {
                subject: format!("{source}: {code}"),
                detail: format!("{} · {description}", records.len()),
                records: records
                    .iter()
                    .take(self.options.top)
                    .map(|record| record.record.key.to_string())
                    .collect(),
            });
        }
        self.keep(&mut finding.examples);
        finding
    }

    fn placeholder_tax_id(&self) -> Finding {
        let mut finding = self.finding(
            PLACEHOLDER_TAX_ID,
            Severity::Critical,
            "Tax ids that are filler, not real ids".into(),
        );
        for attribute in &self.tax_ids {
            let mut by_value: BTreeMap<&str, Vec<&CheckedRecord>> = BTreeMap::new();
            for record in self.input.records {
                if let Some(value) = record.record.value(attribute) {
                    by_value.entry(value).or_default().push(record);
                }
            }
            for (value, records) in by_value {
                let pattern = PLACEHOLDERS.contains(&value.to_uppercase().as_str())
                    || records.iter().any(|record| {
                        record
                            .codes
                            .get(*attribute)
                            .is_some_and(|codes| codes.iter().any(|code| code == "W_PLACEHOLDER"))
                    });
                let masters: BTreeSet<usize> = records
                    .iter()
                    .filter_map(|record| self.master_of.get(&record.record.key).copied())
                    .collect();
                let repeated = records.len() >= PLACEHOLDER_REPEATS && masters.len() > 1;
                if !pattern && !repeated {
                    continue;
                }
                finding.count += 1;
                finding.affected_records += records.len() as u64;
                finding.examples.push(Example {
                    subject: self.shown(attribute, value),
                    detail: format!(
                        "{} {} in {} golden {}",
                        records.len(),
                        super::plural(records.len() as u64, "record", "records"),
                        masters.len(),
                        super::plural(masters.len() as u64, "record", "records")
                    ),
                    records: records
                        .iter()
                        .take(self.options.top)
                        .map(|record| record.record.key.to_string())
                        .collect(),
                });
            }
        }
        finding.examples.sort_by(|a, b| {
            b.records
                .len()
                .cmp(&a.records.len())
                .then(a.subject.cmp(&b.subject))
        });
        self.keep(&mut finding.examples);
        finding
    }

    /// The valid tax ids of `record`.
    fn valid_tax_ids(&self, record: &'a CheckedRecord) -> impl Iterator<Item = &'a str> + '_ {
        self.tax_ids.iter().filter_map(move |attribute| {
            record
                .record
                .is_valid(attribute)
                .then(|| record.record.value(attribute))
                .flatten()
        })
    }

    fn shared_identifier(&self) -> Finding {
        let mut finding = self.finding(
            SHARED_IDENTIFIER,
            Severity::Critical,
            "Bank accounts, phones or emails shared by records with different valid tax ids".into(),
        );
        let shared: Vec<(&str, &str)> = self
            .input
            .domain
            .attributes
            .iter()
            .filter_map(|attribute| {
                let what = match attribute.attribute_type {
                    AttributeType::Iban => "bank account",
                    AttributeType::Phone => "phone",
                    AttributeType::Email => "email",
                    _ => return None,
                };
                Some((attribute.name.as_str(), what))
            })
            .collect();
        if self.tax_ids.is_empty() {
            return finding;
        }
        let mut examples: Vec<Example> = Vec::new();
        let mut affected: BTreeSet<&RecordKey> = BTreeSet::new();
        let mut bank: BTreeSet<&RecordKey> = BTreeSet::new();
        for (attribute, what) in shared {
            let mut by_value: BTreeMap<&str, Vec<&CheckedRecord>> = BTreeMap::new();
            for record in self.input.records {
                if let Some(value) = record.record.value(attribute) {
                    by_value.entry(value).or_default().push(record);
                }
            }
            for (value, records) in by_value {
                let tax_ids: BTreeSet<&str> = records
                    .iter()
                    .flat_map(|record| self.valid_tax_ids(record))
                    .collect();
                if tax_ids.len() < 2 {
                    continue;
                }
                finding.count += 1;
                affected.extend(records.iter().map(|record| &record.record.key));
                if what == "bank account" {
                    bank.extend(records.iter().map(|record| &record.record.key));
                }
                let shown = if self.options.mask_personal {
                    mask_keeping_last(value, 4)
                } else {
                    value.to_string()
                };
                let tax_ids: Vec<String> = tax_ids
                    .iter()
                    .map(|tax_id| self.shown(self.tax_ids[0], tax_id))
                    .collect();
                examples.push(Example {
                    subject: shown,
                    detail: format!(
                        "{what} of {} tax ids: {}",
                        tax_ids.len(),
                        tax_ids.join(", ")
                    ),
                    records: records
                        .iter()
                        .take(self.options.top)
                        .map(|record| record.record.key.to_string())
                        .collect(),
                });
            }
        }
        finding.affected_records = affected.len() as u64;
        self.bank.set(bank.len() as u64);
        examples.sort_by(|a, b| {
            b.records
                .len()
                .cmp(&a.records.len())
                .then(a.subject.cmp(&b.subject))
        });
        finding.examples = examples;
        self.keep(&mut finding.examples);
        finding
    }

    fn conflicts(&self) -> Finding {
        let mut finding = self.finding(
            CONFLICTS,
            Severity::Critical,
            "Golden records whose records have different valid tax ids".into(),
        );
        for master in self.input.masters.iter().filter(|m| m.members.len() > 1) {
            for attribute in &self.tax_ids {
                let values: BTreeSet<&str> = master
                    .members
                    .iter()
                    .filter_map(|member| self.by_key.get(member))
                    .filter(|record| record.record.is_valid(attribute))
                    .filter_map(|record| record.record.value(attribute))
                    .collect();
                if values.len() < 2 {
                    continue;
                }
                finding.count += 1;
                finding.affected_records += master.members.len() as u64;
                let values: Vec<String> = values
                    .iter()
                    .map(|value| self.shown(attribute, value))
                    .collect();
                finding.examples.push(Example {
                    subject: master.id.to_string(),
                    detail: format!("{attribute}: {}", values.join(" ≠ ")),
                    records: master.members.iter().map(ToString::to_string).collect(),
                });
            }
        }
        self.keep(&mut finding.examples);
        finding
    }

    fn never_merge_hits(&self) -> Finding {
        let mut finding = self.finding(
            NEVER_MERGE_HITS,
            Severity::Info,
            "Pairs a never_merge rule or a decision kept apart".into(),
        );
        let mut by_name: BTreeMap<String, u64> = BTreeMap::new();
        let mut records: BTreeSet<&RecordKey> = BTreeSet::new();
        for blocked in self.input.blocked {
            let name = match blocked.by {
                BlockedBy::Rule => blocked.name.clone(),
                BlockedBy::Decision => format!("decision ({})", blocked.name),
            };
            *by_name.entry(name).or_default() += 1;
            records.insert(&blocked.left);
            records.insert(&blocked.right);
        }
        finding.count = self.input.blocked.len() as u64;
        finding.affected_records = records.len() as u64;
        finding.examples = by_name
            .into_iter()
            .map(|(name, pairs)| Example {
                subject: name,
                detail: format!("{pairs} {}", super::plural(pairs, "pair", "pairs")),
                records: Vec::new(),
            })
            .collect();
        self.keep(&mut finding.examples);
        finding
    }

    fn empty_fields(&self) -> Finding {
        let mut finding = self.finding(
            EMPTY_FIELDS,
            Severity::Warning,
            "Attributes used in rules that are empty in more than half the records of a source"
                .into(),
        );
        for quality in quality(self.input) {
            if !quality.in_rules || quality.records == 0 {
                continue;
            }
            let share = quality.empty as f64 / quality.records as f64;
            if share <= EMPTY_SHARE {
                continue;
            }
            finding.count += 1;
            finding.affected_records += quality.empty;
            finding.examples.push(Example {
                subject: format!("{}.{}", quality.source, quality.attribute),
                detail: format!(
                    "{} of {} records empty ({:.0} %)",
                    quality.empty,
                    quality.records,
                    share * 100.0
                ),
                records: Vec::new(),
            });
        }
        self.keep(&mut finding.examples);
        finding
    }

    fn format_issues(&self) -> Finding {
        let mut finding = self.finding(
            FORMAT_ISSUES,
            Severity::Info,
            "Values with a warning from normalization".into(),
        );
        let mut by_code: BTreeMap<&str, Vec<(&RecordKey, &str, &str)>> = BTreeMap::new();
        for record in self.input.records {
            let mut any = false;
            for (attribute, codes) in &record.codes {
                for code in codes {
                    if code == WarningCode::ForeignCountry.code() {
                        continue;
                    }
                    any = true;
                    let value = record.record.value(attribute).unwrap_or("");
                    by_code
                        .entry(code)
                        .or_default()
                        .push((&record.record.key, attribute, value));
                }
            }
            if any {
                finding.affected_records += 1;
            }
        }
        for (code, values) in by_code {
            finding.count += values.len() as u64;
            let description = WarningCode::from_pack(code)
                .map(|known| known.description().to_string())
                .unwrap_or_default();
            let samples: Vec<String> = values
                .iter()
                .take(3)
                .map(|(_, attribute, value)| {
                    format!("{attribute} {}", self.shown(attribute, value))
                })
                .collect();
            finding.examples.push(Example {
                subject: code.to_string(),
                detail: format!("{} · {description} · {}", values.len(), samples.join("; ")),
                records: values
                    .iter()
                    .take(self.options.top)
                    .map(|(key, _, _)| key.to_string())
                    .collect(),
            });
        }
        self.keep(&mut finding.examples);
        finding
    }

    fn foreign(&self) -> Finding {
        let mut finding = self.finding(
            FOREIGN,
            Severity::Info,
            "Records of countries without a pack".into(),
        );
        let foreign = WarningCode::ForeignCountry.code();
        let mut by_source: BTreeMap<&str, Vec<&RecordKey>> = BTreeMap::new();
        for record in self.input.records {
            if record
                .codes
                .values()
                .any(|codes| codes.iter().any(|code| code == foreign))
            {
                finding.count += 1;
                by_source
                    .entry(&record.record.key.source)
                    .or_default()
                    .push(&record.record.key);
            }
        }
        finding.affected_records = finding.count;
        finding.examples = by_source
            .into_iter()
            .map(|(source, records)| Example {
                subject: source.to_string(),
                detail: format!(
                    "{} {}",
                    records.len(),
                    super::plural(records.len() as u64, "record", "records")
                ),
                records: records
                    .iter()
                    .take(self.options.top)
                    .map(ToString::to_string)
                    .collect(),
            })
            .collect();
        finding
    }

    fn stale(&self) -> Finding {
        let mut finding = self.finding(
            STALE,
            Severity::Info,
            "Records over five years old in golden records that have a newer one".into(),
        );
        let Some(ran_at) = self.input.ran_at else {
            return finding;
        };
        let Ok(limit) = ran_at.checked_sub(jiff::SignedDuration::from_hours(STALE_DAYS * 24))
        else {
            return finding;
        };
        for master in self.input.masters.iter().filter(|m| m.members.len() > 1) {
            let times: Vec<(&RecordKey, jiff::Timestamp)> = master
                .members
                .iter()
                .filter_map(|member| {
                    let record = self.by_key.get(member)?;
                    Some((member, record.record.modified_at?))
                })
                .collect();
            let Some(newest) = times.iter().map(|(_, at)| *at).max() else {
                continue;
            };
            let old: Vec<&(&RecordKey, jiff::Timestamp)> = times
                .iter()
                .filter(|(_, at)| *at < limit && *at < newest)
                .collect();
            if old.is_empty() {
                continue;
            }
            finding.count += old.len() as u64;
            finding.affected_records += old.len() as u64;
            finding.examples.push(Example {
                subject: master.id.to_string(),
                detail: format!(
                    "{} last changed {}, newest record {}",
                    old[0].0,
                    old[0].1.strftime("%Y-%m-%d"),
                    newest.strftime("%Y-%m-%d")
                ),
                records: old.iter().map(|(key, _)| key.to_string()).collect(),
            });
        }
        self.keep(&mut finding.examples);
        finding
    }
}

/// Whether warning `code` says a value is wrong, not only unchecked.
fn is_invalid(code: &str) -> bool {
    [
        WarningCode::InvalidCheckDigit,
        WarningCode::MissingCheckDigit,
        WarningCode::UnknownFormat,
        WarningCode::InvalidLength,
        WarningCode::UnexpectedKind,
    ]
    .iter()
    .any(|known| known.code() == code)
}

/// `value` with all but its last `keep` characters masked, such as
/// `***0001`.
fn mask_keeping_last(value: &str, keep: usize) -> String {
    let chars: Vec<char> = value.chars().collect();
    let start = chars.len().saturating_sub(keep);
    let tail: String = chars[start..].iter().collect();
    format!("***{tail}")
}

/// How the sources overlap in the golden records.
pub(super) fn overlap(sources: &[String], masters: &[MasterRecord]) -> Overlap {
    let index: HashMap<&str, usize> = sources
        .iter()
        .enumerate()
        .map(|(index, name)| (name.as_str(), index))
        .collect();
    let mut matrix = vec![vec![0u64; sources.len()]; sources.len()];
    let mut by_source_count = vec![0u64; sources.len().max(1)];
    for master in masters {
        let present: BTreeSet<usize> = master
            .members
            .iter()
            .filter_map(|member| index.get(member.source.as_str()).copied())
            .collect();
        if let Some(slot) = present.len().checked_sub(1) {
            if let Some(count) = by_source_count.get_mut(slot) {
                *count += 1;
            }
        }
        for &a in &present {
            for &b in &present {
                matrix[a][b] += 1;
            }
        }
    }
    Overlap {
        sources: sources.to_vec(),
        matrix,
        by_source_count,
    }
}

/// Golden records by number of members, smallest first.
pub(super) fn sizes(masters: &[MasterRecord]) -> Vec<SizeCount> {
    let mut by_size: BTreeMap<u64, u64> = BTreeMap::new();
    for master in masters {
        *by_size.entry(master.members.len() as u64).or_default() += 1;
    }
    by_size
        .into_iter()
        .map(|(members, golden_records)| SizeCount {
            members,
            golden_records,
        })
        .collect()
}

/// Empty and valid values of each attribute a source maps.
pub(super) fn quality(input: &DiagnoseInput<'_>) -> Vec<AttributeQuality> {
    let in_rules: BTreeSet<&str> = input
        .project
        .rules_of(&input.domain.name)
        .map(|set| {
            set.rules
                .iter()
                .flat_map(|rule| rule.condition.conditions())
                .flat_map(|condition| condition.attributes())
                .collect()
        })
        .unwrap_or_default();
    let mut by_source: BTreeMap<&str, Vec<&CheckedRecord>> = BTreeMap::new();
    for record in input.records {
        by_source
            .entry(&record.record.key.source)
            .or_default()
            .push(record);
    }
    let mut rows = Vec::new();
    for source in input.project.sources_of(&input.domain.name) {
        let records = by_source
            .get(source.name.as_str())
            .map_or(&[][..], Vec::as_slice);
        for attribute in &input.domain.attributes {
            if !source.mapping.contains_key(&attribute.name) {
                continue;
            }
            let name = attribute.name.as_str();
            let empty = records
                .iter()
                .filter(|record| record.record.value(name).is_none())
                .count() as u64;
            let valid = records
                .iter()
                .filter(|record| record.record.is_valid(name))
                .count() as u64;
            let not_checked = WarningCode::NotChecked.code();
            let checked = records.iter().any(|record| {
                record.record.is_valid(name)
                    || record.codes.get(name).is_some_and(|codes| {
                        codes.iter().any(|code| {
                            code != not_checked && code != WarningCode::ForeignCountry.code()
                        })
                    })
            });
            rows.push(AttributeQuality {
                source: source.name.clone(),
                attribute: attribute.name.clone(),
                records: records.len() as u64,
                empty,
                valid,
                checked,
                in_rules: in_rules.contains(name),
            });
        }
    }
    rows
}
