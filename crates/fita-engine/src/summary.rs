//! What a run reports.

use std::collections::BTreeMap;

use serde::Serialize;

/// Counters of a finished run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RunSummary {
    /// Domain that was run.
    pub domain: String,
    /// Number of sources read.
    pub sources: usize,
    /// Number of records read from every source.
    pub source_records: usize,
    /// Number of match rules applied.
    pub rules: usize,
    /// Number of links between records found by the rules.
    pub links: usize,
    /// The links counted by the rule that made them. Rules that made none
    /// are left out.
    pub links_by_rule: BTreeMap<String, u64>,
    /// Joins that `never_merge` rules prevented, counted by rule name.
    pub blocked_links: BTreeMap<String, u64>,
    /// For rules with `valid(x)`: the values of `x` that are not valid, so
    /// the rule skips their records, by rule name.
    pub not_valid_by_rule: BTreeMap<String, NotValid>,
    /// Groups of records sharing the key of a rule that were too large to
    /// compare, counted by rule name. Their values are never shown.
    pub oversized_blocks: BTreeMap<String, u64>,
    /// Number of golden records written.
    pub master_records: usize,
    /// Golden records built from more than one source record.
    pub merged_master_records: usize,
    /// What the manual decisions of `decisions/<domain>.yaml` did.
    pub decisions: DecisionSummary,
    /// The review queue the run saved.
    pub review: ReviewSummary,
    /// Project warnings, such as rules skipped because they are not supported yet.
    pub warnings: Vec<String>,
    /// Number of values with each normalization warning code, such as
    /// `invalid_check_digit`. Codes that did not occur are left out.
    pub warnings_by_code: BTreeMap<String, u64>,
    /// Number of values that belong to another country than the packs', by
    /// country and then attribute, such as `DE: { iban: 3 }`. A country here
    /// is one the project has no pack for.
    pub foreign_countries: BTreeMap<String, BTreeMap<String, u64>>,
    /// Number of values each pack checked, by pack and then attribute, such
    /// as `us: { phone: 2 }`: the home pack of their source, or the pack that
    /// claimed them.
    pub values_by_pack: BTreeMap<String, BTreeMap<String, u64>>,
}

/// Values a rule with `valid(x)` could not use because they are not valid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NotValid {
    /// Whether the rule is a `never_merge` rule: then it could not protect
    /// these records, rather than not merge them.
    pub never_merge: bool,
    /// Values that are not valid, by attribute and warning code
    /// (`not_checked` when no validator ran on the value). A value with
    /// several warnings counts once per code.
    pub values: BTreeMap<String, BTreeMap<String, u64>>,
}

/// What the manual decisions of a domain did in a run.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct DecisionSummary {
    /// Decisions applied, ahead of every rule. Links made by accepted pairs
    /// are counted in `links_by_rule` under `manual`.
    pub applied: usize,
    /// Decisions about a record this run did not read, such as one deleted
    /// from its source. They are kept, and apply again if it comes back.
    pub stale: usize,
    /// Links merge rules made that rejections kept apart.
    pub blocked_links: usize,
}

/// The review queue a run saved.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ReviewSummary {
    /// Pairs waiting for a person to accept or reject.
    pub items: usize,
    /// Those pairs, by the rule that matched them: a review rule, or the
    /// merge rule of a conflict.
    pub by_rule: BTreeMap<String, u64>,
    /// Pairs a merge rule matched and a `never_merge` rule kept apart, by
    /// merge rule and then `never_merge` rule. The `never_merge` rule wins
    /// until a person decides, so each one is also in the queue. Rules with
    /// `on_conflict: keep_apart` are not here: they settle their conflicts
    /// without asking, and only count in `blocked_links`.
    pub conflicts: BTreeMap<String, BTreeMap<String, u64>>,
}
