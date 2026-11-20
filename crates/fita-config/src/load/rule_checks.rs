//! Warnings about rules that load but would probably not do what their
//! author meant: conditions written twice or implied by others, keys that
//! also match placeholder values, rules shaped like another action, and
//! rules listed in an order that gives pairs the lower confidence.

use std::path::Path;

use fita_expr::{Condition, Schema};

use super::Loader;
use crate::entries::{ListEntry, Place};
use crate::model::{MatchRule, RuleAction};
use crate::rules::DomainSchema;

impl Loader<'_> {
    /// Warns about a rule that loads but probably does not do what its
    /// author meant.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn check_rule(
        &mut self,
        path: &Path,
        place: Option<Place>,
        context: &str,
        schema: DomainSchema,
        action: RuleAction,
        confidence_written: bool,
        parsed: &[(Condition, ListEntry)],
    ) {
        let has = |wanted: &Condition| parsed.iter().any(|(condition, _)| condition == wanted);
        for (position, (condition, entry)) in parsed.iter().enumerate() {
            let mut found: Vec<String> = Vec::new();

            if parsed[..position]
                .iter()
                .any(|(earlier, _)| earlier == condition)
            {
                found.push(format!("{condition} is written twice"));
            }
            if let Some((stronger, _)) = parsed.iter().find(|(other, _)| other.implies(condition)) {
                found.push(format!(
                    "{condition} adds nothing, {stronger} already requires it"
                ));
            }
            // The attribute whose values equal, prefix and suffix share.
            let shared = condition.key().map(|key| key.attribute());
            if let Some(attribute) = shared {
                let unchecked = schema.is_validated(attribute)
                    && !has(&Condition::Valid(attribute.to_string()));
                if action != RuleAction::NeverMerge && unchecked {
                    found.push(format!(
                        "{condition} also matches values that failed their validator, which unrelated records can share, such as placeholder ids; add valid({attribute}) to match only valid values"
                    ));
                }
            }
            if let Condition::Different(attribute) = condition {
                if has(&Condition::Valid(attribute.clone())) {
                    let message = match action {
                        RuleAction::Merge => Some(format!(
                            "this merge rule joins records whose {attribute} values are valid and different, which is usually a never_merge rule; add action: never_merge if that is the intent"
                        )),
                        RuleAction::Review => Some(format!(
                            "this review rule sends records whose {attribute} values are valid and different to review, which is usually a never_merge rule; add action: never_merge if that is the intent"
                        )),
                        RuleAction::NeverMerge => None,
                    };
                    found.extend(message);
                }
            }
            found.extend(condition.hints());
            for message in found {
                self.entry_warning(path, context, entry, &message);
            }
        }
        if action == RuleAction::NeverMerge {
            let separates = parsed
                .iter()
                .any(|(condition, _)| condition.excludes_equal_values());
            if !separates {
                self.warning_at(
                    path,
                    place,
                    format!(
                        "{context} is never_merge without a condition that equal values fail, such as different() or similarity() < 0.5, so it also keeps apart records that agree; add one on the attribute whose values must differ"
                    ),
                );
            }
            if confidence_written {
                self.warning_at(
                    path,
                    place,
                    format!("{context}: confidence is not used by never_merge rules"),
                );
            }
        }
    }

    /// Warns when a merge or review rule comes after a less confident one: a
    /// pair both match is decided by the first, with its lower confidence.
    pub(super) fn check_rule_order(&mut self, path: &Path, rules: &[(MatchRule, Option<Place>)]) {
        let merges: Vec<&(MatchRule, Option<Place>)> = rules
            .iter()
            .filter(|(rule, _)| rule.action != RuleAction::NeverMerge)
            .collect();
        for (position, (rule, place)) in merges.iter().enumerate() {
            let place = *place;
            let weaker = merges[..position]
                .iter()
                .map(|(earlier, _)| earlier)
                .find(|earlier| earlier.confidence < rule.confidence);
            if let Some(weaker) = weaker {
                self.warning_at(
                    path,
                    place,
                    format!(
                        "rule {:?} (confidence {}) comes after rule {:?} (confidence {}), so a pair both match gets the lower confidence; list merge rules from the most to the least confident",
                        rule.name, rule.confidence, weaker.name, weaker.confidence
                    ),
                );
            }
        }
    }
}
