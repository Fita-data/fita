//! Step 2, decision: which rule, if any, decides each candidate pair.

use fita_config::MatchRule;
use fita_core::NormalizedRecord;

use crate::blocking::Pair;

/// A pair a deciding rule matched. `rule` indexes `deciding_rules`.
pub(crate) struct Edge {
    pub left: usize,
    pub right: usize,
    pub rule: usize,
}

/// The first deciding rule (merge or review), in order, whose conditions
/// hold decides each pair: a merge rule joins it, a review rule sends it to
/// review. Pairs no rule matches are dropped. The edges come out sorted, see
/// [`sort_edges`].
pub(crate) fn decide(
    records: &[NormalizedRecord],
    deciding_rules: &[&MatchRule],
    pairs: &[Pair],
) -> Vec<Edge> {
    let mut edges = Vec::new();
    for &(left, right) in pairs {
        for (rule, match_rule) in deciding_rules.iter().enumerate() {
            if match_rule.matches(&records[left], &records[right]) {
                edges.push(Edge { left, right, rule });
                break;
            }
        }
    }
    sort_edges(&mut edges, deciding_rules);
    edges
}

/// Highest confidence first; ties keep rule order, then record order.
fn sort_edges(edges: &mut [Edge], deciding_rules: &[&MatchRule]) {
    edges.sort_by(|a, b| {
        let confidence_a = deciding_rules[a.rule].confidence;
        let confidence_b = deciding_rules[b.rule].confidence;
        confidence_b
            .total_cmp(&confidence_a)
            .then(a.rule.cmp(&b.rule))
            .then((a.left, a.right).cmp(&(b.left, b.right)))
    });
}
