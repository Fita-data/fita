//! The links and blocked pairs a run stores for `fita explain`.

use fita_config::MANUAL_RULE;
use fita_core::{BlockedBy, BlockedPair, LinkKind, MasterRecord, RecordPair, StoredLink};
use fita_match::Matching;

/// The links of every golden record: the tree of joins union-find kept,
/// highest confidence first, so one less than its members.
pub(crate) fn stored_links(masters: &[MasterRecord]) -> Vec<StoredLink> {
    masters
        .iter()
        .flat_map(|master| &master.links)
        .map(|link| {
            let manual = link.rule == MANUAL_RULE;
            StoredLink {
                left: link.left.clone(),
                right: link.right.clone(),
                rule: link.rule.clone(),
                confidence: link.confidence,
                kind: if manual {
                    LinkKind::Decision
                } else {
                    LinkKind::Rule
                },
                decision_id: manual
                    .then(|| RecordPair::new(link.left.clone(), link.right.clone()).ok())
                    .flatten()
                    .map(|pair| pair.id()),
            }
        })
        .collect()
}

/// The pairs a merge rule matched that a `never_merge` rule or a `reject`
/// decision kept apart, in the order they were tried.
pub(crate) fn blocked_pairs(matching: &Matching) -> Vec<BlockedPair> {
    let by_rules = matching.blocked.iter().map(|blocked| BlockedPair {
        left: blocked.left.clone(),
        right: blocked.right.clone(),
        rule: blocked.rule.clone(),
        by: BlockedBy::Rule,
        name: blocked.never_merge.clone(),
    });
    let by_decisions = matching
        .blocked_by_decisions
        .iter()
        .map(|blocked| BlockedPair {
            left: blocked.left.clone(),
            right: blocked.right.clone(),
            rule: blocked.rule.clone(),
            by: BlockedBy::Decision,
            name: blocked.rejected.id().to_string(),
        });
    by_rules.chain(by_decisions).collect()
}
