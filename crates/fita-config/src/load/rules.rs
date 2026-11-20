//! Loads the match rules of `rules/*.yaml`: parses their conditions, checks
//! what they mean and warns about rules that would not do what was meant.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use fita_expr::{Condition, Expr};
use fita_normalize::PackSet;
use serde_saphyr::Spanned;

use super::{Loader, RULES_DIR};
use crate::actions::{parse_action, parse_on_conflict};
use crate::entries::{entries, place_of, ListEntry, Place};
use crate::model::{Domain, MatchRule, RuleAction, RuleSet, Source, MANUAL_RULE};
use crate::raw::{RawRule, RawRules};
use crate::rules::{parse_condition, DomainSchema, ParsedCondition};

impl Loader<'_> {
    pub(super) fn load_rules(
        &mut self,
        domains: &[Domain],
        sources: &[Source],
        packs: Option<&PackSet>,
    ) -> Vec<RuleSet> {
        let files: Vec<(PathBuf, String, RawRules)> = self.read_folder(RULES_DIR);
        let mut sets = Vec::new();
        let mut seen = BTreeSet::new();
        for (path, text, raw) in files {
            let Some(domain) = domains.iter().find(|domain| domain.name == raw.domain) else {
                self.error(&path, format!("unknown domain {:?}", raw.domain));
                continue;
            };
            if !seen.insert(raw.domain.clone()) {
                self.error(
                    &path,
                    format!("domain {:?} has more than one rules file", raw.domain),
                );
                continue;
            }
            if raw.blocking.is_some() {
                self.warning(&path, "blocking is not supported yet and is ignored");
            }
            if raw.model.is_some() {
                self.warning(
                    &path,
                    "the probabilistic model is not supported yet and is ignored",
                );
            }
            let schema = DomainSchema { domain, packs };
            let rules = self.match_rules(&path, &text, schema, raw.rules);
            let survivorship = self.survivorship(&path, &text, domain, sources, raw.survivorship);
            sets.push(RuleSet {
                domain: raw.domain,
                version: raw.version,
                rules,
                survivorship,
            });
        }
        sets.sort_by(|a, b| a.domain.cmp(&b.domain));
        sets
    }

    pub(super) fn match_rules(
        &mut self,
        path: &Path,
        source: &str,
        schema: DomainSchema,
        raw: Vec<Spanned<RawRule>>,
    ) -> Vec<MatchRule> {
        let mut rules = Vec::new();
        let mut names = BTreeSet::new();
        for spanned in raw {
            let place = place_of(&spanned);
            let rule = spanned.value;
            if rule.name.trim().is_empty() {
                self.error_at(path, place, "a rule needs a name");
            } else if rule.name == MANUAL_RULE {
                self.error_at(
                    path,
                    place,
                    format!("rule name {MANUAL_RULE:?} is reserved for links made by manual decisions, choose another"),
                );
            } else if !names.insert(rule.name.clone()) {
                self.error_at(
                    path,
                    place,
                    format!("rule {:?} is defined more than once", rule.name),
                );
            }
            if let Some(rule) = self.match_rule(path, place, source, schema, rule) {
                rules.push((rule, place));
            }
        }
        self.check_rule_order(path, &rules);
        rules.into_iter().map(|(rule, _)| rule).collect()
    }

    /// Validates one rule. Returns it only if it is valid and the matcher
    /// can run it. `source` is the text of the rules file.
    pub(super) fn match_rule(
        &mut self,
        path: &Path,
        place: Option<Place>,
        source: &str,
        schema: DomainSchema,
        rule: RawRule,
    ) -> Option<MatchRule> {
        let name = &rule.name;
        let context = format!("rule {name:?}");
        let confidence = rule.confidence.unwrap_or(1.0);
        let mut valid = true;
        let mut unsupported = BTreeSet::new();

        if !(0.0..=1.0).contains(&confidence) {
            self.error_at(
                path,
                place,
                format!("rule {name:?}: confidence must be between 0 and 1"),
            );
            valid = false;
        }
        let action = self.rule_option(path, place, name, parse_action(rule.action.as_deref()));
        let on_conflict = self.rule_option(
            path,
            place,
            name,
            parse_on_conflict(rule.on_conflict.as_deref()),
        );
        let (action, on_conflict) = match (action, on_conflict) {
            (Some(action), Some(on_conflict)) => (action, on_conflict),
            _ => {
                valid = false;
                Default::default()
            }
        };
        if rule.on_conflict.is_some() && action != RuleAction::NeverMerge {
            self.warning_at(
                path,
                place,
                format!(
                    "rule {name:?}: on_conflict is only used by never_merge rules, it tells what to do when a merge rule disagrees"
                ),
            );
        }
        if rule.when.is_empty() {
            self.error_at(
                path,
                place,
                format!("rule {name:?}: when needs at least one condition"),
            );
            valid = false;
        }

        let mut parsed: Vec<(Condition, ListEntry)> = Vec::new();
        for entry in entries(rule.when, source) {
            self.warn_if_retyped(path, &context, &entry);
            match parse_condition(&entry, schema) {
                ParsedCondition::Parsed(condition) => parsed.push((condition, entry)),
                ParsedCondition::Unsupported(what) => {
                    unsupported.insert(what);
                }
                ParsedCondition::Invalid {
                    message,
                    column,
                    hint,
                } => {
                    self.entry_error_with_hint(
                        path,
                        &context,
                        &entry,
                        &message,
                        column,
                        hint.as_deref(),
                    );
                    valid = false;
                }
            }
        }

        // Conditions that can never hold together make the rule useless.
        for (position, (condition, entry)) in parsed.iter().enumerate() {
            let earlier = parsed[..position]
                .iter()
                .find(|(earlier, _)| earlier.contradicts(condition));
            if let Some((earlier, _)) = earlier {
                let message = format!(
                    "{earlier} and {condition} can never hold together, so the rule would never match"
                );
                self.entry_error(path, &context, entry, &message, None);
                valid = false;
            }
        }

        if !valid {
            return None;
        }
        if !unsupported.is_empty() {
            let list: Vec<String> = unsupported.into_iter().collect();
            self.warning_at(
                path,
                place,
                format!(
                    "rule {name:?} is skipped, not supported yet: {}",
                    list.join(", ")
                ),
            );
            return None;
        }
        let condition = Expr::All(
            parsed
                .iter()
                .map(|(condition, _)| Expr::Condition(condition.clone()))
                .collect(),
        );
        if action != RuleAction::NeverMerge && condition.keys().is_empty() {
            // Suggest a key on the attribute the rule already compares.
            let example = parsed
                .first()
                .and_then(|(condition, _)| condition.attributes().first().copied())
                .map(|attribute| format!(", such as prefix({attribute}, 4)"))
                .unwrap_or_default();
            self.warning_at(
                path,
                place,
                format!(
                    "rule {name:?} is skipped: until blocking is supported, a {} rule needs an equal(), prefix() or suffix() condition to find the pairs to compare{example}",
                    action.word()
                ),
            );
            return None;
        }
        let confidence_written = rule.confidence.is_some();
        self.check_rule(
            path,
            place,
            &context,
            schema,
            action,
            confidence_written,
            &parsed,
        );
        Some(MatchRule {
            name: rule.name,
            condition,
            confidence,
            action,
            on_conflict,
            case_sensitive: schema.domain.case_sensitive(),
        })
    }

    /// The value of an option of rule `name`, or `None` after reporting why
    /// it is invalid.
    fn rule_option<T>(
        &mut self,
        path: &Path,
        place: Option<Place>,
        name: &str,
        parsed: Result<T, String>,
    ) -> Option<T> {
        match parsed {
            Ok(value) => Some(value),
            Err(message) => {
                self.error_at(path, place, format!("rule {name:?}: {message}"));
                None
            }
        }
    }
}
