//! `fita explain`: why a golden record has its members and values, why two
//! records are or are not together, and what became of one record. It reads
//! the result of the last run and never runs again.

use std::collections::{BTreeMap, HashMap, VecDeque};

use fita_config::{Domain, MatchRule, Project, RuleAction, MANUAL_RULE};
use fita_core::{
    mask_personal, BlockedPair, ChosenValue, Decision, IdHistory, IdStatus, MasterId, MasterRecord,
    MatchLink, NormalizedRecord, RecordKey, RecordPair, ReviewItem, SourceRecord, Store,
    StoreError, Verdict,
};
use fita_expr::ConditionTrace;
use serde::Serialize;

use crate::normalize::Normalizer;

/// Why `fita explain` could not explain.
#[derive(Debug, thiserror::Error)]
pub enum ExplainError {
    /// The project has no domain with that name.
    #[error("the project has no domain called {0:?}")]
    UnknownDomain(String),
    /// The domain has no result yet.
    #[error("{0} has no results yet")]
    NotRunYet(String),
    /// No golden record has that id, and it never had.
    #[error("there is no golden record {0:?} in {1}")]
    UnknownMaster(String, String),
    /// The last run read no record with that key.
    #[error("the last run read no record {0}")]
    UnknownRecord(String),
    /// A pair names the same record twice.
    #[error("{0} is the same record twice; name two records")]
    SameRecord(String),
    /// A record key is not written as `source/id`.
    #[error("{0:?} is not a record; write it as source/id, such as crm/C-12")]
    BadRecordKey(String),
    /// The packs could not be prepared to show the warnings of values.
    #[error(transparent)]
    Pack(#[from] fita_normalize::PackError),
    /// The result could not be read.
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// The result of the last run of a domain, loaded to explain it.
pub struct Explainer<'p> {
    project: &'p Project,
    domain: &'p Domain,
    rules: &'p [MatchRule],
    decisions: &'p [Decision],
    masters: Vec<MasterRecord>,
    master_of: HashMap<RecordKey, usize>,
    normalized: HashMap<RecordKey, NormalizedRecord>,
    sources: HashMap<RecordKey, SourceRecord>,
    blocked: Vec<BlockedPair>,
    review: Vec<ReviewItem>,
    history: Option<IdHistory>,
    mask: bool,
    warnings: Vec<String>,
}

/// A value shown in an explanation, masked when asked and personal.
type Values = BTreeMap<String, String>;

/// A golden record explained.
#[derive(Debug, Clone, Serialize)]
pub struct MasterExplanation {
    /// Its id.
    pub id: MasterId,
    /// The retired id that was asked for and now points to `id`, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub redirected_from: Option<MasterId>,
    /// Each value, with the record it comes from and the strategy that
    /// chose it.
    pub values: BTreeMap<String, ChosenValue>,
    /// The members, with their normalized values.
    pub members: Vec<Member>,
    /// The links that joined the members.
    pub links: Vec<LinkExplanation>,
    /// Things to know before reading it, such as rules changed since.
    pub warnings: Vec<String>,
}

/// A member of a golden record.
#[derive(Debug, Clone, Serialize)]
pub struct Member {
    /// The record.
    pub record: RecordKey,
    /// Its normalized values.
    pub values: Values,
}

/// A link between two records, and why.
#[derive(Debug, Clone, Serialize)]
pub struct LinkExplanation {
    /// One record.
    pub left: RecordKey,
    /// The other record.
    pub right: RecordKey,
    /// The rule that made the link, or `manual` for a decision.
    pub rule: String,
    /// The confidence of the rule.
    pub confidence: f64,
    /// Each condition of the rule on the two records, with the rules as
    /// they are now. Empty for a decision, or a rule no longer there.
    pub conditions: Vec<ConditionTrace>,
    /// The decision, for a manual link.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decision: Option<DecisionNote>,
}

/// What a person decided about a pair.
#[derive(Debug, Clone, Serialize)]
pub struct DecisionNote {
    /// Accepted (`accept`) or rejected (`reject`).
    pub verdict: Verdict,
    /// When, if known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decided_at: Option<String>,
    /// Why, in the words of the person.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Two records explained.
#[derive(Debug, Clone, Serialize)]
pub struct PairExplanation {
    /// One record.
    pub left: RecordKey,
    /// The other record.
    pub right: RecordKey,
    /// The golden record of each.
    pub left_master: MasterId,
    /// The golden record of the other.
    pub right_master: MasterId,
    /// Whether they are in the same golden record.
    pub together: bool,
    /// When together, the links from one to the other.
    pub path: Vec<LinkExplanation>,
    /// How each merge and review rule went on the pair.
    pub rules: Vec<RuleCheck>,
    /// The `never_merge` rules and decisions that keep them apart.
    pub kept_apart: Vec<BlockedPair>,
    /// A decision about the pair, if there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decision: Option<DecisionNote>,
    /// The id of the pair in the review queue, if it waits there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review_item: Option<String>,
    /// Things to know before reading it.
    pub warnings: Vec<String>,
}

/// One rule on a pair.
#[derive(Debug, Clone, Serialize)]
pub struct RuleCheck {
    /// The rule.
    pub rule: String,
    /// What it does: `merge`, `review` or `never_merge`.
    pub action: String,
    /// Whether the two records share its key (the values of its `equal`,
    /// `prefix` and `suffix` conditions), so it compares them at all.
    pub shared_key: bool,
    /// Whether every condition holds.
    pub holds: bool,
    /// Each condition on the two records.
    pub conditions: Vec<ConditionTrace>,
}

/// One record explained.
#[derive(Debug, Clone, Serialize)]
pub struct RecordExplanation {
    /// The record.
    pub record: RecordKey,
    /// Its golden record.
    pub master: MasterId,
    /// Its values as read.
    pub raw: Values,
    /// Its values after normalization.
    pub normalized: Values,
    /// The attributes whose value a pack validated without warnings.
    pub valid: Vec<String>,
    /// The warning codes of each value.
    pub value_warnings: BTreeMap<String, Vec<String>>,
    /// Its links with other records.
    pub links: Vec<LinkExplanation>,
    /// Things to know before reading it.
    pub warnings: Vec<String>,
}

impl<'p> Explainer<'p> {
    /// Loads the result of the last run of `domain` from `store`. Personal
    /// values are masked when `mask` is true.
    pub fn load(
        project: &'p Project,
        domain: &str,
        store: &dyn Store,
        mask: bool,
    ) -> Result<Self, ExplainError> {
        let domain_config = project
            .domain(domain)
            .ok_or_else(|| ExplainError::UnknownDomain(domain.to_string()))?;
        let masters = store.master_records(domain)?;
        if masters.is_empty() {
            return Err(ExplainError::NotRunYet(domain.to_string()));
        }
        let mut master_of = HashMap::new();
        for (index, master) in masters.iter().enumerate() {
            for member in &master.members {
                master_of.insert(member.clone(), index);
            }
        }
        let history = store.id_history(domain)?;
        let mut warnings = Vec::new();
        let used = history
            .as_ref()
            .and_then(|history| history.runs.last())
            .map(|mark| mark.config_hash.as_str());
        if used.is_some_and(|hash| hash != project.config_hash) {
            warnings.push(
                "rules changed since the last run; the links are those of that run, and their conditions are checked with the rules as they are now"
                    .to_string(),
            );
        }
        Ok(Self {
            project,
            domain: domain_config,
            rules: project
                .rules_of(domain)
                .map(|set| set.rules.as_slice())
                .unwrap_or(&[]),
            decisions: project
                .decisions_of(domain)
                .map(|set| set.decisions.as_slice())
                .unwrap_or(&[]),
            masters,
            master_of,
            normalized: store
                .normalized_records(domain)?
                .into_iter()
                .map(|record| (record.key.clone(), record))
                .collect(),
            sources: store
                .source_records(domain)?
                .into_iter()
                .map(|record| (record.key.clone(), record))
                .collect(),
            blocked: store.blocked(domain)?,
            review: store.review_items(domain)?,
            history,
            mask,
            warnings,
        })
    }

    /// The golden record `id`, following a retired id to the one that took
    /// its members.
    pub fn master(&self, id: &str) -> Result<MasterExplanation, ExplainError> {
        let unknown = || ExplainError::UnknownMaster(id.to_string(), self.domain.name.clone());
        let asked: MasterId = id.parse().map_err(|_| unknown())?;
        let (found, redirected_from) = match self.masters.iter().find(|m| m.id == asked) {
            Some(master) => (master, None),
            None => {
                let entry = self
                    .history
                    .as_ref()
                    .and_then(|history| history.masters.get(&asked))
                    .filter(|entry| entry.status == IdStatus::Retired)
                    .ok_or_else(unknown)?;
                let target = entry.redirect_to.as_ref().ok_or_else(unknown)?;
                let master = self
                    .masters
                    .iter()
                    .find(|master| &master.id == target)
                    .ok_or_else(unknown)?;
                (master, Some(asked))
            }
        };
        let values = found
            .values
            .iter()
            .map(|(attribute, chosen)| {
                let mut chosen = chosen.clone();
                chosen.value = self.shown(attribute, &chosen.value);
                (attribute.clone(), chosen)
            })
            .collect();
        Ok(MasterExplanation {
            id: found.id.clone(),
            redirected_from,
            values,
            members: found
                .members
                .iter()
                .map(|key| Member {
                    record: key.clone(),
                    values: self.normalized_values(key),
                })
                .collect(),
            links: found.links.iter().map(|link| self.link(link)).collect(),
            warnings: self.warnings.clone(),
        })
    }

    /// The records `left` and `right`.
    pub fn pair(&self, left: &str, right: &str) -> Result<PairExplanation, ExplainError> {
        let left = self.key(left)?;
        let right = self.key(right)?;
        let (left_master, right_master) = (self.master_index(&left)?, self.master_index(&right)?);
        let together = left_master == right_master;
        let path = if together {
            self.path(&self.masters[left_master], &left, &right)
        } else {
            Vec::new()
        };
        let (a, b) = (&self.normalized[&left], &self.normalized[&right]);
        let rules = self
            .rules
            .iter()
            .map(|rule| {
                let conditions: Vec<ConditionTrace> = rule
                    .condition
                    .conditions()
                    .into_iter()
                    .map(|condition| {
                        self.masked_trace(condition.explain_with(a, b, &rule.case_sensitive))
                    })
                    .collect();
                let keys = rule.keys();
                let shared_key = !keys.is_empty()
                    && keys.iter().all(|key| {
                        let left = key.group_text(a, &rule.case_sensitive);
                        left.is_some() && left == key.group_text(b, &rule.case_sensitive)
                    });
                RuleCheck {
                    rule: rule.name.clone(),
                    action: action_name(rule.action).to_string(),
                    shared_key,
                    holds: conditions.iter().all(|trace| trace.holds),
                    conditions,
                }
            })
            .collect();
        let pair = RecordPair::new(left.clone(), right.clone())
            .map_err(|_| ExplainError::SameRecord(left.to_string()))?;
        let kept_apart = self
            .blocked
            .iter()
            .filter(|blocked| {
                RecordPair::new(blocked.left.clone(), blocked.right.clone()).as_ref() == Ok(&pair)
            })
            .cloned()
            .collect();
        let review_item = self
            .review
            .iter()
            .find(|item| item.pair == pair)
            .map(|item| item.id().to_string());
        Ok(PairExplanation {
            left_master: self.masters[left_master].id.clone(),
            right_master: self.masters[right_master].id.clone(),
            left,
            right,
            together,
            path,
            rules,
            kept_apart,
            decision: self.decision(&pair),
            review_item,
            warnings: self.warnings.clone(),
        })
    }

    /// The record `key`.
    pub fn record(&self, key: &str) -> Result<RecordExplanation, ExplainError> {
        let key = self.key(key)?;
        let master = &self.masters[self.master_index(&key)?];
        let normalized = &self.normalized[&key];
        let mut raw = Values::new();
        let mut value_warnings = BTreeMap::new();
        if let Some(source_record) = self.sources.get(&key) {
            raw = source_record
                .values
                .iter()
                .map(|(attribute, value)| (attribute.clone(), self.shown(attribute, value)))
                .collect();
            let source = self
                .project
                .sources
                .iter()
                .filter(|source| source.name == key.source)
                .collect::<Vec<_>>();
            let normalizer = Normalizer::new(self.project, self.domain, &source)?;
            value_warnings = normalizer.normalize_one(source_record).codes;
        }
        Ok(RecordExplanation {
            master: master.id.clone(),
            raw,
            normalized: self.normalized_values(&key),
            valid: normalized.valid.iter().cloned().collect(),
            value_warnings,
            links: master
                .links
                .iter()
                .filter(|link| link.left == key || link.right == key)
                .map(|link| self.link(link))
                .collect(),
            record: key,
            warnings: self.warnings.clone(),
        })
    }

    fn key(&self, text: &str) -> Result<RecordKey, ExplainError> {
        let key: RecordKey = text
            .parse()
            .map_err(|_| ExplainError::BadRecordKey(text.to_string()))?;
        if self.normalized.contains_key(&key) && self.master_of.contains_key(&key) {
            Ok(key)
        } else {
            Err(ExplainError::UnknownRecord(text.to_string()))
        }
    }

    fn master_index(&self, key: &RecordKey) -> Result<usize, ExplainError> {
        self.master_of
            .get(key)
            .copied()
            .ok_or_else(|| ExplainError::UnknownRecord(key.to_string()))
    }

    /// The links from `from` to `to` inside `master`, by the fewest links.
    fn path(
        &self,
        master: &MasterRecord,
        from: &RecordKey,
        to: &RecordKey,
    ) -> Vec<LinkExplanation> {
        let mut came_by: HashMap<&RecordKey, &MatchLink> = HashMap::new();
        let mut queue = VecDeque::from([from]);
        let mut seen = vec![from];
        while let Some(current) = queue.pop_front() {
            if current == to {
                break;
            }
            for link in &master.links {
                let next = if &link.left == current {
                    &link.right
                } else if &link.right == current {
                    &link.left
                } else {
                    continue;
                };
                if !seen.contains(&next) {
                    seen.push(next);
                    came_by.insert(next, link);
                    queue.push_back(next);
                }
            }
        }
        let mut links = Vec::new();
        let mut current = to;
        while current != from {
            let Some(link) = came_by.get(current) else {
                break;
            };
            links.push(self.link(link));
            current = if &link.left == current {
                &link.right
            } else {
                &link.left
            };
        }
        links.reverse();
        links
    }

    fn link(&self, link: &MatchLink) -> LinkExplanation {
        let decision = RecordPair::new(link.left.clone(), link.right.clone())
            .ok()
            .filter(|_| link.rule == MANUAL_RULE)
            .and_then(|pair| self.decision(&pair));
        let conditions = match (
            self.rules.iter().find(|rule| rule.name == link.rule),
            self.normalized.get(&link.left),
            self.normalized.get(&link.right),
        ) {
            (Some(rule), Some(left), Some(right)) => rule
                .condition
                .conditions()
                .into_iter()
                .map(|condition| {
                    self.masked_trace(condition.explain_with(left, right, &rule.case_sensitive))
                })
                .collect(),
            _ => Vec::new(),
        };
        LinkExplanation {
            left: link.left.clone(),
            right: link.right.clone(),
            rule: link.rule.clone(),
            confidence: link.confidence,
            conditions,
            decision,
        }
    }

    fn decision(&self, pair: &RecordPair) -> Option<DecisionNote> {
        self.decisions
            .iter()
            .rev()
            .find(|decision| &decision.pair == pair)
            .map(|decision| DecisionNote {
                verdict: decision.verdict,
                decided_at: decision.decided_at.map(|at| at.to_string()),
                note: decision.note.clone(),
            })
    }

    fn normalized_values(&self, key: &RecordKey) -> Values {
        self.normalized
            .get(key)
            .map(|record| {
                record
                    .values
                    .iter()
                    .map(|(attribute, value)| (attribute.clone(), self.shown(attribute, value)))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn shown(&self, attribute: &str, value: &str) -> String {
        if self.mask && self.domain.masks(attribute, value) {
            mask_personal(value)
        } else {
            value.to_string()
        }
    }

    fn masked_trace(&self, mut trace: ConditionTrace) -> ConditionTrace {
        if self.mask && self.domain.masks(&trace.attribute, "") {
            for side in [&mut trace.left, &mut trace.right] {
                side.value = side.value.as_deref().map(mask_personal);
            }
        }
        trace
    }
}

fn action_name(action: RuleAction) -> &'static str {
    match action {
        RuleAction::Merge => "merge",
        RuleAction::Review => "review",
        RuleAction::NeverMerge => "never_merge",
    }
}
