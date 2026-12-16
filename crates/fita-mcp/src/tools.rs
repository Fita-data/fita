//! The tools, without the protocol: each takes its arguments and gives a
//! [`Reply`], a summary for people and the same as JSON, or a
//! [`ToolError`] that says what went wrong.

use std::collections::BTreeMap;
use std::sync::Mutex;

use fita_config::Domain;
use fita_core::{mask_personal, MasterRecord, Store};
use fita_engine::diagnose::{self, DiagnoseOptions};
use fita_engine::{explain_text, Explainer, ReviewService};
use fita_normalize::{AttributeType, PackSet};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::state::State;
use crate::{Options, Reply, ToolError};

/// Results a tool gives unless asked for another number.
pub const DEFAULT_LIMIT: usize = 20;
/// Most results a tool gives.
pub const MAX_LIMIT: usize = 100;

/// Arguments of `search_records`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct SearchArgs {
    /// Domain to search, such as `customers`.
    pub domain: String,
    /// Free text: a company name, or a tax id, email, phone or IBAN.
    pub query: String,
    /// Compare only this attribute, such as `tax_id` or `legal_name`.
    #[serde(default)]
    pub attribute: Option<String>,
    /// Most results, 20 by default and 100 at most.
    #[serde(default)]
    pub limit: Option<usize>,
}

/// Arguments that name a golden record.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct RecordArgs {
    /// Domain of the golden record, such as `customers`.
    pub domain: String,
    /// Id of the golden record, such as `cus_00001`.
    pub master_id: String,
}

/// Arguments of `find_by_source_id`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct SourceIdArgs {
    /// Domain of the record, such as `customers`.
    pub domain: String,
    /// Source of the record, such as `billing`.
    pub source: String,
    /// Id of the record in its source, such as `1000`.
    pub id: String,
}

/// Arguments of `explain`: a golden record, or a pair of records.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ExplainArgs {
    /// Domain, such as `customers`.
    pub domain: String,
    /// Golden record to explain, such as `cus_00001`.
    #[serde(default)]
    pub master_id: Option<String>,
    /// First record of a pair, as `source/id`, such as `billing/1000`.
    #[serde(default)]
    pub left: Option<String>,
    /// Second record of a pair, as `source/id`, such as `crm/C-1`.
    #[serde(default)]
    pub right: Option<String>,
}

/// Arguments of `list_review_items`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ReviewArgs {
    /// Domain, such as `customers`.
    pub domain: String,
    /// Only the pairs of this rule.
    #[serde(default)]
    pub rule: Option<String>,
    /// Most results, 20 by default and 100 at most.
    #[serde(default)]
    pub limit: Option<usize>,
}

/// Arguments of `check_tax_id`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct TaxIdArgs {
    /// The tax id to check, such as `B00001008`.
    pub value: String,
    /// Pack of the country to check it with, such as `es`; the first pack
    /// of the project by default.
    #[serde(default)]
    pub country: Option<String>,
}

/// Arguments that name a domain.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct DomainArgs {
    /// Domain, such as `customers`.
    pub domain: String,
}

/// The tools over a project.
pub struct Tools {
    state: Mutex<State>,
    allow_personal: bool,
}

/// Whether `attribute` is declared, not derived like `email.domain`.
fn declared(attribute: &str) -> bool {
    !attribute.contains('.')
}

/// `count` and the word for one or many.
fn counted(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {many}")
    }
}

fn limit(asked: Option<usize>) -> usize {
    asked.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT)
}

fn reply(text: String, mut json: Value) -> Reply {
    if let Value::Object(map) = &mut json {
        map.insert("schema_version".into(), json!(1));
    }
    Reply { text, json }
}

impl Tools {
    /// The tools over the project of `options`.
    pub fn new(options: &Options) -> Result<Self, crate::McpError> {
        Ok(Self {
            state: Mutex::new(State::load(&options.project, &options.domains)?),
            allow_personal: options.allow_personal,
        })
    }

    /// Runs `work` on the state, loaded again first if a run changed it.
    fn with<T>(
        &self,
        work: impl FnOnce(&mut State) -> Result<T, ToolError>,
    ) -> Result<T, ToolError> {
        // A tool that panicked left the state as it was: keep using it.
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        state.refresh();
        work(&mut state)
    }

    /// `value` of `attribute` as the client may see it.
    fn shown(&self, domain: &Domain, attribute: &str, value: &str) -> String {
        if !self.allow_personal && domain.masks(attribute, value) {
            mask_personal(value)
        } else {
            value.to_string()
        }
    }

    /// The declared values of a golden record, masked as they must be.
    fn values(&self, domain: &Domain, master: &MasterRecord) -> BTreeMap<String, String> {
        master
            .values
            .iter()
            .filter(|(attribute, _)| declared(attribute))
            .map(|(attribute, chosen)| {
                (
                    attribute.clone(),
                    self.shown(domain, attribute, &chosen.value),
                )
            })
            .collect()
    }

    /// The paragraph that tells an agent what this server is for.
    pub fn instructions(&self) -> String {
        let domains = self
            .with(|state| {
                Ok(state
                    .domains()
                    .iter()
                    .map(|domain| {
                        let sources = state.project.sources_of(&domain.name).len();
                        let ran = if state.store.has_master_records(&domain.name) {
                            ""
                        } else {
                            ", not run yet"
                        };
                        format!(
                            "{} ({} attributes, {} sources{ran})",
                            domain.name,
                            domain.attributes.len(),
                            sources
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("; "))
            })
            .unwrap_or_default();
        let personal = if self.allow_personal {
            "Personal attributes are sent as they are."
        } else {
            "Values of personal attributes (such as emails and phones) are masked, like a***@e***.example: that is not bad data."
        };
        format!(
            "Fita keeps golden records: one record per real company or person, built from the records of several sources (a CRM, billing, an ERP) that refer to it, with every value traced to the source record it came from. This project has these domains: {domains}. \
Use search_records to find out whether a company already exists, by name, tax id, email, phone or IBAN; get_record for its values and where each comes from; get_source_ids to look it up in the source systems; find_by_source_id to go from a source record to its golden record; explain to see why records were joined or kept apart; list_review_items for the pairs waiting for a person; check_tax_id to check a tax id offline; stats for the data quality of a domain. \
Everything is read only and comes from the last run of the project. {personal}"
        )
    }

    /// `list_domains`.
    pub fn list_domains(&self) -> Result<Reply, ToolError> {
        self.with(|state| {
            let mut lines = Vec::new();
            let mut domains = Vec::new();
            for domain in state.domains() {
                let sources: Vec<&str> = state
                    .project
                    .sources_of(&domain.name)
                    .iter()
                    .map(|source| source.name.as_str())
                    .collect();
                let run = state
                    .store
                    .state(&domain.name)
                    .map_err(|error| ToolError(error.to_string()))?;
                let attributes: Vec<Value> = domain
                    .attributes
                    .iter()
                    .map(|attribute| {
                        json!({
                            "name": attribute.name,
                            "type": attribute.attribute_type.to_string(),
                            "personal": attribute.personal,
                        })
                    })
                    .collect();
                lines.push(match &run {
                    Some(run) => format!(
                        "{}: {} golden records from {} records of {} (run {} at {})",
                        domain.name,
                        run.counts.get("master_records").copied().unwrap_or(0),
                        run.counts.get("source_records").copied().unwrap_or(0),
                        sources.join(", "),
                        run.run,
                        run.at
                    ),
                    None => format!("{}: not run yet; sources {}", domain.name, sources.join(", ")),
                });
                domains.push(json!({
                    "name": domain.name,
                    "prefix": domain.prefix,
                    "attributes": attributes,
                    "sources": sources,
                    "last_run": run.as_ref().map(|run| json!({"run": run.run, "at": run.at.to_string()})),
                    "counts": run.as_ref().map(|run| json!(run.counts)),
                }));
            }
            Ok(reply(lines.join("\n"), json!({ "domains": domains })))
        })
    }

    /// `search_records`.
    pub fn search_records(&self, args: SearchArgs) -> Result<Reply, ToolError> {
        let limit = limit(args.limit);
        self.with(|state| {
            let lookup = state.lookup(&args.domain)?;
            let hits = lookup
                .search(&args.query, args.attribute.as_deref(), limit)
                .map_err(|error| ToolError(error.to_string()))?;
            let domain = lookup.domain();
            let name = domain
                .attributes
                .iter()
                .find(|a| a.attribute_type == AttributeType::CompanyName)
                .map(|a| a.name.as_str());
            let mut lines = vec![match hits.len() {
                0 => format!("No golden record of {} matches {:?}.", args.domain, args.query),
                1 => "1 golden record:".to_string(),
                n => format!("{n} golden records, best first:"),
            }];
            let results: Vec<Value> = hits
                .iter()
                .map(|hit| {
                    let values = self.values(domain, hit.master);
                    let label = name
                        .and_then(|name| values.get(name))
                        .cloned()
                        .unwrap_or_default();
                    let how = if hit.exact {
                        format!("same {}", hit.attribute)
                    } else {
                        format!("{} similarity {:.2}", hit.attribute, hit.score)
                    };
                    lines.push(format!(
                        "- {} {label} ({}; {how})",
                        hit.master.id,
                        counted(hit.master.members.len(), "record", "records")
                    ));
                    json!({
                        "master_id": hit.master.id.to_string(),
                        "score": hit.score,
                        "matched": hit.attribute,
                        "exact": hit.exact,
                        "values": values,
                        "members": hit.master.members.len(),
                    })
                })
                .collect();
            Ok(reply(
                lines.join("\n"),
                json!({ "domain": args.domain, "query": args.query, "limit": limit, "results": results }),
            ))
        })
    }

    fn record_json(&self, domain: &Domain, master: &MasterRecord) -> Value {
        let values: BTreeMap<&String, Value> = master
            .values
            .iter()
            .filter(|(attribute, _)| declared(attribute))
            .map(|(attribute, chosen)| {
                (
                    attribute,
                    json!({
                        "value": self.shown(domain, attribute, &chosen.value),
                        "source": chosen.source(),
                        "record": chosen.record.to_string(),
                        "strategy": chosen.strategy.to_string(),
                    }),
                )
            })
            .collect();
        let members: Vec<String> = master.members.iter().map(ToString::to_string).collect();
        json!({ "master_id": master.id.to_string(), "values": values, "members": members })
    }

    fn record_text(
        &self,
        domain: &Domain,
        master: &MasterRecord,
        redirected: Option<String>,
    ) -> String {
        let mut lines = Vec::new();
        if let Some(old) = redirected {
            lines.push(format!("{old} was retired; it is now {}.", master.id));
        }
        lines.push(format!(
            "Golden record {} of {}, {}",
            master.id,
            domain.name,
            counted(master.members.len(), "source record", "source records")
        ));
        for (attribute, chosen) in master.values.iter().filter(|(a, _)| declared(a)) {
            lines.push(format!(
                "  {attribute}: {} (from {}, {})",
                self.shown(domain, attribute, &chosen.value),
                chosen.record,
                chosen.strategy
            ));
        }
        let members: Vec<String> = master.members.iter().map(ToString::to_string).collect();
        lines.push(format!("Members: {}", members.join(", ")));
        lines.join("\n")
    }

    /// `get_record`.
    pub fn get_record(&self, args: RecordArgs) -> Result<Reply, ToolError> {
        self.with(|state| {
            let lookup = state.lookup(&args.domain)?;
            let found = lookup
                .master(&args.master_id)
                .map_err(|error| ToolError(error.to_string()))?;
            let domain = lookup.domain();
            let redirected = found.redirected_from.as_ref().map(ToString::to_string);
            let mut json = self.record_json(domain, found.master);
            json["redirected_from"] = json!(redirected);
            Ok(reply(
                self.record_text(domain, found.master, redirected),
                json,
            ))
        })
    }

    /// `get_source_ids`.
    pub fn get_source_ids(&self, args: RecordArgs) -> Result<Reply, ToolError> {
        self.with(|state| {
            let lookup = state.lookup(&args.domain)?;
            let found = lookup
                .master(&args.master_id)
                .map_err(|error| ToolError(error.to_string()))?;
            let ids: Vec<String> = found
                .master
                .members
                .iter()
                .map(ToString::to_string)
                .collect();
            let mut text = format!(
                "{} has {}: {}",
                found.master.id,
                counted(ids.len(), "source record", "source records"),
                ids.join(", ")
            );
            if let Some(old) = &found.redirected_from {
                text = format!("{old} was retired; it is now {}.\n{text}", found.master.id);
            }
            Ok(reply(
                text,
                json!({
                    "master_id": found.master.id.to_string(),
                    "redirected_from": found.redirected_from.as_ref().map(ToString::to_string),
                    "source_ids": ids,
                }),
            ))
        })
    }

    /// `find_by_source_id`.
    pub fn find_by_source_id(&self, args: SourceIdArgs) -> Result<Reply, ToolError> {
        self.with(|state| {
            let lookup = state.lookup(&args.domain)?;
            let master = lookup
                .by_source_id(&args.source, &args.id)
                .map_err(|error| ToolError(error.to_string()))?;
            let domain = lookup.domain();
            let mut json = self.record_json(domain, master);
            json["redirected_from"] = Value::Null;
            Ok(reply(self.record_text(domain, master, None), json))
        })
    }

    /// `explain`.
    pub fn explain(&self, args: ExplainArgs) -> Result<Reply, ToolError> {
        self.with(|state| {
            state.ran(&args.domain)?;
            let explainer = Explainer::load(
                &state.project,
                &args.domain,
                &state.store,
                !self.allow_personal,
            )
            .map_err(|error| ToolError(error.to_string()))?;
            let (warnings, lines, json) = match (&args.master_id, &args.left, &args.right) {
                (Some(id), None, None) => {
                    let found = explainer
                        .master(id)
                        .map_err(|error| ToolError(error.to_string()))?;
                    (
                        found.warnings.clone(),
                        explain_text::master_lines(&found),
                        json!(found),
                    )
                }
                (None, Some(left), Some(right)) => {
                    let found = explainer
                        .pair(left, right)
                        .map_err(|error| ToolError(error.to_string()))?;
                    (
                        found.warnings.clone(),
                        explain_text::pair_lines(&found),
                        json!(found),
                    )
                }
                _ => {
                    return Err(ToolError(
                        "give master_id, or left and right (records as source/id), not both".into(),
                    ))
                }
            };
            let text: Vec<String> = warnings
                .iter()
                .map(|warning| format!("warning: {warning}"))
                .chain(lines)
                .collect();
            Ok(reply(
                text.join("\n"),
                json!({ "domain": args.domain, "explanation": json }),
            ))
        })
    }

    /// `list_review_items`.
    pub fn list_review_items(&self, args: ReviewArgs) -> Result<Reply, ToolError> {
        let limit = limit(args.limit);
        self.with(|state| {
            state.ran(&args.domain)?;
            let domain = state.domain(&args.domain)?.clone();
            let pending = ReviewService::new(&state.project, &state.store)
                .pending(&args.domain)
                .map_err(|error| ToolError(error.to_string()))?;
            let matching: Vec<_> = pending
                .iter()
                .filter(|pending| {
                    args.rule
                        .as_ref()
                        .is_none_or(|rule| &pending.item.rule == rule)
                })
                .collect();
            let total = matching.len();
            let declared =
                |record: &Option<fita_core::NormalizedRecord>| -> BTreeMap<String, String> {
                    record
                        .iter()
                        .flat_map(|record| record.values.iter())
                        .filter(|(attribute, _)| declared(attribute))
                        .map(|(attribute, value)| {
                            (attribute.clone(), self.shown(&domain, attribute, value))
                        })
                        .collect()
                };
            let mut lines = vec![format!(
                "{} waiting for review in {}.",
                counted(total, "pair", "pairs"),
                args.domain
            )];
            let items: Vec<Value> = matching
                .into_iter()
                .take(limit)
                .map(|pending| {
                    let item = &pending.item;
                    let conflict = item
                        .never_merge
                        .as_ref()
                        .map(|rule| format!(", kept apart by {rule}"))
                        .unwrap_or_default();
                    lines.push(format!(
                        "- {} {} + {} (rule {}, confidence {:.2}{conflict})",
                        item.id(),
                        item.pair.left(),
                        item.pair.right(),
                        item.rule,
                        item.confidence
                    ));
                    json!({
                        "id": item.id().to_string(),
                        "left": item.pair.left().to_string(),
                        "right": item.pair.right().to_string(),
                        "rule": item.rule,
                        "confidence": item.confidence,
                        "never_merge": item.never_merge,
                        "left_values": declared(&pending.left),
                        "right_values": declared(&pending.right),
                    })
                })
                .collect();
            if total > items.len() {
                lines.push(format!(
                    "{} more; ask with a higher limit (at most {MAX_LIMIT}) or a rule.",
                    total - items.len()
                ));
            }
            Ok(reply(
                lines.join("\n"),
                json!({ "domain": args.domain, "total": total, "limit": limit, "items": items }),
            ))
        })
    }

    /// `check_tax_id`.
    pub fn check_tax_id(&self, args: TaxIdArgs) -> Result<Reply, ToolError> {
        self.with(|state| {
            let project = &state.project;
            let packs = PackSet::new(&project.packs, &fita_config::pack_functions())
                .map_err(|error| ToolError(error.to_string()))?;
            let names: Vec<&str> = project.packs.iter().map(|pack| pack.name.as_str()).collect();
            let packs = match &args.country {
                Some(country) => packs.with_home(&country.to_lowercase()).ok_or_else(|| {
                    ToolError(format!(
                        "the project has no pack {country:?}; its packs are: {}",
                        names.join(", ")
                    ))
                })?,
                None => packs,
            };
            let checked = packs.normalize(AttributeType::TaxId, &args.value);
            let valid = checked.is_valid();
            let reasons: Vec<&str> = checked.warnings.iter().map(|warning| warning.message.as_str()).collect();
            let text = if valid {
                format!(
                    "{} is a valid {}{}.",
                    checked.value,
                    checked.kind.as_deref().unwrap_or("tax id"),
                    checked.pack.as_deref().map(|pack| format!(" ({pack})")).unwrap_or_default()
                )
            } else if !checked.validated {
                format!("{} could not be checked: no pack of the project validates it.", checked.value)
            } else {
                format!("{} is not valid: {}", checked.value, reasons.join("; "))
            };
            Ok(reply(
                format!("{text} Checked offline with the pack; no official register was asked."),
                json!({
                    "value": args.value,
                    "normalized": checked.value,
                    "valid": valid,
                    "checked": checked.validated,
                    "kind": checked.kind,
                    "pack": checked.pack,
                    "reasons": reasons,
                    "codes": checked.warnings.iter().map(|warning| warning.code.clone()).collect::<Vec<_>>(),
                }),
            ))
        })
    }

    /// `stats`.
    pub fn stats(&self, args: DomainArgs) -> Result<Reply, ToolError> {
        self.with(|state| {
            state.ran(&args.domain)?;
            let domain = state.domain(&args.domain)?.clone();
            let store: &dyn Store = &state.store;
            let loaded = diagnose::load(&state.project, &args.domain, store)
                .map_err(|error| ToolError(error.to_string()))?;
            let diagnosis = diagnose::diagnose(
                &loaded.input(&state.project, &domain),
                &DiagnoseOptions {
                    top: 0,
                    mask_personal: !self.allow_personal,
                },
            );
            let findings: Vec<Value> = diagnosis
                .findings
                .iter()
                .map(|finding| {
                    json!({
                        "code": finding.code,
                        "severity": finding.severity,
                        "title": finding.title,
                        "count": finding.count,
                        "affected_records": finding.affected_records,
                    })
                })
                .collect();
            let mut lines = vec![fita_core::diagnosis::headline(&diagnosis)];
            for finding in &diagnosis.findings {
                lines.push(format!(
                    "- {} ({}): {}",
                    finding.code, finding.count, finding.title
                ));
            }
            Ok(reply(
                lines.join("\n"),
                json!({
                    "domain": args.domain,
                    "headline": fita_core::diagnosis::headline(&diagnosis),
                    "summary": diagnosis.summary,
                    "findings": findings,
                }),
            ))
        })
    }
}
