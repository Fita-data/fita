//! Step 2, decision: which rule, if any, decides each candidate pair.

use fita_config::MatchRule;
use fita_core::RecordView;
use rayon::prelude::*;

use crate::blocking::Blocks;

/// A pair a deciding rule matched. `rule` indexes `deciding_rules`.
pub(crate) struct Edge {
    pub left: usize,
    pub right: usize,
    pub rule: usize,
}

/// The first deciding rule (merge or review), in order, whose conditions
/// hold decides each pair of a block: a merge rule joins it, a review rule
/// sends it to review. Pairs no rule matches are dropped.
///
/// Blocks are compared in parallel, each expanded into its pairs and let go;
/// a pair that an earlier rule's block also holds is compared there only.
/// The edges come out sorted, see [`sort_edges`], so the result does not
/// depend on the number of threads.
pub(crate) fn decide(
    records: &[&dyn RecordView],
    deciding_rules: &[&MatchRule],
    blocks: &Blocks,
) -> Vec<Edge> {
    let mut edges: Vec<Edge> = Vec::new();
    for (rule, rule_blocks) in blocks.rules.iter().enumerate() {
        let found: Vec<Edge> = rule_blocks
            .groups
            .par_iter()
            .flat_map_iter(|group| {
                group.iter().enumerate().flat_map(move |(position, &left)| {
                    group[position + 1..].iter().filter_map(move |&right| {
                        if blocks.compared_before(rule, (left, right)) {
                            return None;
                        }
                        deciding_rules
                            .iter()
                            .position(|match_rule| {
                                match_rule.matches(records[left], records[right])
                            })
                            .map(|rule| Edge { left, right, rule })
                    })
                })
            })
            .collect();
        edges.extend(found);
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
