//! `fita explain` as text: the lines the command prints and the review
//! screen shows in its explain panel, so both read the same.

use fita_core::Verdict;
use fita_expr::ConditionTrace;

use crate::explain::{
    DecisionNote, LinkExplanation, MasterExplanation, PairExplanation, RecordExplanation,
};

/// A golden record explained, as lines of text. The warnings are left
/// out: the caller shows them as it shows warnings.
pub fn master_lines(master: &MasterExplanation) -> Vec<String> {
    let mut lines = Vec::new();
    match &master.redirected_from {
        Some(old) => lines.push(format!(
            "Golden record {} (asked for {old}, retired: its records are now here)",
            master.id
        )),
        None => lines.push(format!("Golden record {}", master.id)),
    }
    lines.push("Values:".to_string());
    let width = width(master.values.keys().filter(|name| declared(name)));
    for (attribute, chosen) in master.values.iter().filter(|(name, _)| declared(name)) {
        lines.push(format!(
            "  {attribute:width$}  {}  from {} ({})",
            chosen.value, chosen.record, chosen.strategy
        ));
    }
    lines.push("Members:".to_string());
    for member in &master.members {
        let values: Vec<String> = member
            .values
            .iter()
            .filter(|(attribute, _)| declared(attribute))
            .map(|(attribute, value)| format!("{attribute}={value}"))
            .collect();
        lines.push(format!("  {}  {}", member.record, values.join(", ")));
    }
    if master.links.is_empty() {
        lines.push("Links: none, it has one record".to_string());
    } else {
        lines.push("Links:".to_string());
        for link in &master.links {
            link_lines(&mut lines, link, "  ");
        }
    }
    lines
}

/// A pair explained, as lines of text, without its warnings.
pub fn pair_lines(pair: &PairExplanation) -> Vec<String> {
    let mut lines = Vec::new();
    if pair.together {
        lines.push(format!(
            "{} and {} are in the same golden record {}, joined by:",
            pair.left, pair.right, pair.left_master
        ));
        for link in &pair.path {
            link_lines(&mut lines, link, "  ");
        }
    } else {
        lines.push(format!(
            "{} ({}) and {} ({}) are in different golden records",
            pair.left, pair.left_master, pair.right, pair.right_master
        ));
    }
    lines.push("Rules on the pair:".to_string());
    for rule in &pair.rules {
        let verdict = match (rule.shared_key, rule.holds) {
            (_, true) => "every condition holds",
            (false, false) => "they share no key, so the rule does not compare them",
            (true, false) => "a condition fails",
        };
        lines.push(format!("  {} ({}): {verdict}", rule.rule, rule.action));
        for condition in &rule.conditions {
            lines.push(format!("    {}", condition_line(condition)));
        }
    }
    for blocked in &pair.kept_apart {
        lines.push(format!(
            "Kept apart by {} {:?}",
            match blocked.by {
                fita_core::BlockedBy::Rule => "rule",
                fita_core::BlockedBy::Decision => "decision",
            },
            blocked.name
        ));
    }
    if let Some(decision) = &pair.decision {
        lines.push(format!("Decision: {}", decision_line(decision)));
    }
    if let Some(item) = &pair.review_item {
        lines.push(format!("Waiting for review as {item}"));
    }
    lines
}

/// A record explained, as lines of text, without its warnings.
pub fn record_lines(record: &RecordExplanation) -> Vec<String> {
    let mut lines = Vec::new();
    lines.push(format!(
        "Record {}, in golden record {}",
        record.record, record.master
    ));
    let attributes: Vec<&String> = record
        .raw
        .keys()
        .chain(record.normalized.keys())
        .filter(|name| declared(name))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    let width = width(attributes.iter().copied());
    for attribute in attributes {
        let raw = record.raw.get(attribute).map_or("", String::as_str);
        let normalized = record.normalized.get(attribute).map_or("", String::as_str);
        let mut notes = Vec::new();
        if record.valid.contains(attribute) {
            notes.push("valid".to_string());
        }
        if let Some(codes) = record.value_warnings.get(attribute) {
            notes.extend(codes.iter().cloned());
        }
        let notes = if notes.is_empty() {
            String::new()
        } else {
            format!("  [{}]", notes.join(", "))
        };
        let shown = if raw.is_empty() || raw == normalized {
            normalized.to_string()
        } else {
            format!("{raw} -> {normalized}")
        };
        let line = format!("  {attribute:width$}  {shown}{notes}");
        lines.push(line.trim_end().to_string());
    }
    if record.links.is_empty() {
        lines.push("Links: none".to_string());
    } else {
        lines.push("Links:".to_string());
        for link in &record.links {
            link_lines(&mut lines, link, "  ");
        }
    }
    lines
}

fn link_lines(lines: &mut Vec<String>, link: &LinkExplanation, indent: &str) {
    match &link.decision {
        Some(decision) => lines.push(format!(
            "{indent}{} - {}  by decision: {}",
            link.left,
            link.right,
            decision_line(decision)
        )),
        None => lines.push(format!(
            "{indent}{} - {}  {} (confidence {:.2})",
            link.left, link.right, link.rule, link.confidence
        )),
    }
    for condition in &link.conditions {
        lines.push(format!("{indent}  {}", condition_line(condition)));
    }
}

/// A condition on a pair, such as `equal(tax_id): B00001008 = B00001008 ✓`.
pub fn condition_line(trace: &ConditionTrace) -> String {
    let side = |value: &Option<String>| value.clone().unwrap_or_else(|| "(empty)".to_string());
    let (left, right) = (side(&trace.left.value), side(&trace.right.value));
    let mark = if trace.holds { "✓" } else { "✗" };
    let body = if let Some(measured) = trace.measured {
        format!("{measured:.2} ({left} | {right})")
    } else if trace.condition.starts_with("valid(") {
        let valid = |valid: bool| if valid { "valid" } else { "not valid" };
        format!(
            "{left} {}, {right} {}",
            valid(trace.left.valid),
            valid(trace.right.valid)
        )
    } else {
        let sign = if trace.left.value == trace.right.value {
            "="
        } else {
            "≠"
        };
        format!("{left} {sign} {right}")
    };
    format!("{}: {body} {mark}", trace.condition)
}

fn decision_line(decision: &DecisionNote) -> String {
    let verdict = match decision.verdict {
        Verdict::Accept => "accepted",
        Verdict::Reject => "rejected",
    };
    let mut line = verdict.to_string();
    if let Some(at) = &decision.decided_at {
        line.push_str(&format!(" on {at}"));
    }
    if let Some(note) = &decision.note {
        line.push_str(&format!(": {note:?}"));
    }
    line
}

/// Whether `attribute` is declared, not derived such as `email.domain`.
/// The text output leaves the derived ones out; `--output json` has them.
fn declared(attribute: &str) -> bool {
    !attribute.contains('.')
}

fn width<'a>(names: impl Iterator<Item = &'a String>) -> usize {
    names.map(|name| name.chars().count()).max().unwrap_or(0)
}
