//! Finding golden records of the last run: by id, by a source record, by
//! an identifier or by a name. It reads what the last run wrote and never
//! runs again; `fita mcp` keeps one per domain in memory.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use fita_config::{Domain, Project};
use fita_core::{IdHistory, MasterId, MasterRecord, RecordKey, SourceRecord, Store};
use fita_normalize::AttributeType;
use thiserror::Error;

use crate::normalize::Normalizer;
use crate::EngineError;

/// The attribute types an identifier is looked up by exactly.
const EXACT: [AttributeType; 4] = [
    AttributeType::TaxId,
    AttributeType::Email,
    AttributeType::Phone,
    AttributeType::Iban,
];

/// Names this similar or more are found.
const MIN_SIMILARITY: f64 = 0.3;

/// Why a golden record was not found.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum LookupError {
    /// No golden record has, or had, this id.
    #[error("{domain} has no golden record {id}")]
    UnknownMaster {
        /// The domain.
        domain: String,
        /// The id asked for.
        id: String,
    },
    /// No golden record has this source record.
    #[error("{domain} has no record {key} in its last run")]
    UnknownRecord {
        /// The domain.
        domain: String,
        /// The record asked for.
        key: String,
    },
    /// The attribute is not one of the domain.
    #[error("{domain} has no attribute {attribute}")]
    UnknownAttribute {
        /// The domain.
        domain: String,
        /// The attribute asked for.
        attribute: String,
    },
}

/// A golden record found by id.
#[derive(Debug, Clone)]
pub struct Found<'a> {
    /// The golden record.
    pub master: &'a MasterRecord,
    /// The retired id that was asked for, when it now points here.
    pub redirected_from: Option<MasterId>,
}

/// A golden record found by a search, and how.
#[derive(Debug, Clone)]
pub struct Hit<'a> {
    /// The golden record.
    pub master: &'a MasterRecord,
    /// From 0 to 1: 1 for an exact identifier, the similarity of the name
    /// otherwise.
    pub score: f64,
    /// The attribute that matched.
    pub attribute: String,
    /// Whether it matched exactly, not by similarity.
    pub exact: bool,
}

/// The golden records of the last run of a domain, indexed to find them.
pub struct Lookup {
    domain: Domain,
    masters: Vec<MasterRecord>,
    by_id: HashMap<MasterId, usize>,
    by_member: HashMap<RecordKey, usize>,
    ids: Option<IdHistory>,
    /// Golden records by attribute and normalized value of a member.
    values: HashMap<(String, String), BTreeSet<usize>>,
    /// The attribute names are compared on, if the domain has one.
    name: Option<String>,
    /// The name cores of each golden record, as trigram sets.
    names: Vec<Vec<BTreeSet<String>>>,
    /// Golden records by a trigram of one of their names.
    trigrams: HashMap<String, BTreeSet<usize>>,
    /// The raw values of a query normalized as a source record would be.
    query: QueryNormalizer,
}

/// What normalizes a query, kept apart because [`Normalizer`] borrows the
/// project.
struct QueryNormalizer {
    project: Project,
}

impl QueryNormalizer {
    fn normalize(
        &self,
        domain: &Domain,
        attributes: &[&str],
        raw: &str,
    ) -> fita_core::NormalizedRecord {
        let record = SourceRecord {
            key: RecordKey::new("query", "1"),
            values: attributes
                .iter()
                .map(|attribute| (attribute.to_string(), raw.to_string()))
                .collect(),
            modified_at: None,
        };
        match Normalizer::new(&self.project, domain, &[]) {
            Ok(normalizer) => normalizer.normalize_one(&record).record,
            // The project loaded, so its packs build; without them a query
            // is only trimmed.
            Err(_) => fita_core::NormalizedRecord {
                key: record.key,
                values: record
                    .values
                    .into_iter()
                    .map(|(attribute, value)| (attribute, value.trim().to_string()))
                    .collect(),
                modified_at: None,
                valid: BTreeSet::new(),
            },
        }
    }
}

impl Lookup {
    /// Reads the last run of `domain`.
    pub fn load(project: &Project, domain: &str, store: &dyn Store) -> Result<Self, EngineError> {
        let config = project
            .domain(domain)
            .ok_or_else(|| EngineError::UnknownDomain(domain.to_string()))?
            .clone();
        let masters = store.master_records(domain)?;
        let ids = store.id_history(domain)?;
        let by_id = masters
            .iter()
            .enumerate()
            .map(|(index, master)| (master.id.clone(), index))
            .collect();
        let by_member: HashMap<RecordKey, usize> = masters
            .iter()
            .enumerate()
            .flat_map(|(index, master)| master.members.iter().map(move |key| (key.clone(), index)))
            .collect();
        let exact: Vec<String> = config
            .attributes
            .iter()
            .filter(|attribute| EXACT.contains(&attribute.attribute_type))
            .map(|attribute| attribute.name.clone())
            .collect();
        let name = config
            .attributes
            .iter()
            .find(|attribute| attribute.attribute_type == AttributeType::CompanyName)
            .or_else(|| {
                config
                    .attributes
                    .iter()
                    .find(|attribute| attribute.attribute_type == AttributeType::PersonName)
            })
            .map(|attribute| attribute.name.clone());
        let core = name.as_ref().map(|name| format!("{name}.core"));

        let mut values: HashMap<(String, String), BTreeSet<usize>> = HashMap::new();
        let mut names: Vec<Vec<BTreeSet<String>>> = vec![Vec::new(); masters.len()];
        let mut trigrams: HashMap<String, BTreeSet<usize>> = HashMap::new();
        for record in store.normalized_records(domain)? {
            let Some(&index) = by_member.get(&record.key) else {
                continue;
            };
            for (attribute, value) in &record.values {
                if attribute.contains('.') || value.is_empty() {
                    continue;
                }
                values
                    .entry((attribute.clone(), value.clone()))
                    .or_default()
                    .insert(index);
            }
            let found = core
                .as_ref()
                .and_then(|core| record.values.get(core))
                .or_else(|| name.as_ref().and_then(|name| record.values.get(name)));
            if let Some(text) = found {
                let set = trigram_set(text);
                if !set.is_empty() && !names[index].contains(&set) {
                    for trigram in &set {
                        trigrams.entry(trigram.clone()).or_default().insert(index);
                    }
                    names[index].push(set);
                }
            }
        }
        // Identifiers of the golden record itself, in case no member kept
        // them normalized the same way.
        for (index, master) in masters.iter().enumerate() {
            for attribute in &exact {
                if let Some(chosen) = master.values.get(attribute) {
                    values
                        .entry((attribute.clone(), chosen.value.clone()))
                        .or_default()
                        .insert(index);
                }
            }
        }
        Ok(Self {
            domain: config,
            masters,
            by_id,
            by_member,
            ids,
            values,
            name,
            names,
            trigrams,
            query: QueryNormalizer {
                project: project.clone(),
            },
        })
    }

    /// The domain.
    pub fn domain(&self) -> &Domain {
        &self.domain
    }

    /// Every golden record of the last run.
    pub fn masters(&self) -> &[MasterRecord] {
        &self.masters
    }

    /// The golden record `id`, or the one a retired `id` points to.
    pub fn master(&self, id: &str) -> Result<Found<'_>, LookupError> {
        let unknown = || LookupError::UnknownMaster {
            domain: self.domain.name.clone(),
            id: id.to_string(),
        };
        let parsed: MasterId = id.trim().parse().map_err(|_| unknown())?;
        if let Some(&index) = self.by_id.get(&parsed) {
            return Ok(Found {
                master: &self.masters[index],
                redirected_from: None,
            });
        }
        // A retired id may point to one retired later: follow the chain,
        // as far as there are ids.
        let ids = self.ids.as_ref().ok_or_else(unknown)?;
        let mut now = &parsed;
        for _ in 0..=self.masters.len() {
            if let Some(&index) = self.by_id.get(now) {
                return Ok(Found {
                    master: &self.masters[index],
                    redirected_from: Some(parsed),
                });
            }
            match ids.resolve(now) {
                Some(next) if next != now => now = next,
                _ => break,
            }
        }
        Err(unknown())
    }

    /// The golden record of the source record `source`/`id`.
    pub fn by_source_id(&self, source: &str, id: &str) -> Result<&MasterRecord, LookupError> {
        let key = RecordKey::new(source, id);
        self.by_member
            .get(&key)
            .map(|&index| &self.masters[index])
            .ok_or_else(|| LookupError::UnknownRecord {
                domain: self.domain.name.clone(),
                key: key.to_string(),
            })
    }

    /// Golden records for `query`, best first, at most `limit`. With
    /// `attribute`, only that attribute is compared. Without it, a query
    /// that is a valid identifier (tax id, IBAN, phone) or looks like an
    /// email is looked up exactly; anything else is compared with the
    /// names.
    pub fn search(
        &self,
        query: &str,
        attribute: Option<&str>,
        limit: usize,
    ) -> Result<Vec<Hit<'_>>, LookupError> {
        let query = query.trim();
        if query.is_empty() || limit == 0 {
            return Ok(Vec::new());
        }
        if let Some(attribute) = attribute {
            let found = self.domain.attributes.iter().find(|a| a.name == attribute);
            let Some(found) = found else {
                return Err(LookupError::UnknownAttribute {
                    domain: self.domain.name.clone(),
                    attribute: attribute.to_string(),
                });
            };
            if Some(&found.name) == self.name.as_ref() {
                return Ok(self.similar(query, limit));
            }
            let normalized = self.query.normalize(&self.domain, &[attribute], query);
            let value = normalized
                .values
                .get(attribute)
                .cloned()
                .unwrap_or_default();
            return Ok(self.exact(attribute, &value, limit));
        }

        let exact: Vec<&fita_config::Attribute> = self
            .domain
            .attributes
            .iter()
            .filter(|attribute| EXACT.contains(&attribute.attribute_type))
            .collect();
        let names: Vec<&str> = exact
            .iter()
            .map(|attribute| attribute.name.as_str())
            .collect();
        let normalized = self.query.normalize(&self.domain, &names, query);
        let mut hits = Vec::new();
        for attribute in &exact {
            let Some(value) = normalized.values.get(&attribute.name) else {
                continue;
            };
            let looks_like = normalized.valid.contains(&attribute.name)
                || (attribute.attribute_type == AttributeType::Email && value.contains('@'));
            if looks_like {
                hits.extend(self.exact(&attribute.name, value, limit));
            }
        }
        if hits.is_empty() {
            return Ok(self.similar(query, limit));
        }
        let mut seen = BTreeSet::new();
        hits.retain(|hit| seen.insert(hit.master.id.clone()));
        hits.truncate(limit);
        Ok(hits)
    }

    fn exact(&self, attribute: &str, value: &str, limit: usize) -> Vec<Hit<'_>> {
        self.values
            .get(&(attribute.to_string(), value.to_string()))
            .into_iter()
            .flatten()
            .take(limit)
            .map(|&index| Hit {
                master: &self.masters[index],
                score: 1.0,
                attribute: attribute.to_string(),
                exact: true,
            })
            .collect()
    }

    /// Golden records whose name is like `query`, by the trigrams of its
    /// core (the name without legal form), best first.
    fn similar(&self, query: &str, limit: usize) -> Vec<Hit<'_>> {
        let Some(name) = &self.name else {
            return Vec::new();
        };
        let normalized = self.query.normalize(&self.domain, &[name], query);
        let text = normalized
            .values
            .get(&format!("{name}.core"))
            .or_else(|| normalized.values.get(name))
            .cloned()
            .unwrap_or_else(|| query.to_uppercase());
        let wanted = trigram_set(&text);
        let mut candidates: BTreeMap<usize, ()> = BTreeMap::new();
        for trigram in &wanted {
            for &index in self.trigrams.get(trigram).into_iter().flatten() {
                candidates.insert(index, ());
            }
        }
        let mut hits: Vec<Hit<'_>> = candidates
            .into_keys()
            .filter_map(|index| {
                let score = self.names[index]
                    .iter()
                    .map(|set| dice(&wanted, set))
                    .fold(0.0, f64::max);
                (score >= MIN_SIMILARITY).then(|| Hit {
                    master: &self.masters[index],
                    score: (score * 1000.0).round() / 1000.0,
                    attribute: name.clone(),
                    exact: false,
                })
            })
            .collect();
        hits.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.master.id.cmp(&b.master.id))
        });
        hits.truncate(limit);
        hits
    }
}

/// The trigrams of `text` in upper case, with a space before and after so
/// short words count.
fn trigram_set(text: &str) -> BTreeSet<String> {
    let chars: Vec<char> = format!("  {} ", text.trim().to_uppercase())
        .chars()
        .collect();
    chars
        .windows(3)
        .map(|window| window.iter().collect::<String>())
        .filter(|trigram| trigram.trim().chars().count() > 0)
        .collect()
}

/// The Sørensen–Dice coefficient of two sets.
fn dice(a: &BTreeSet<String>, b: &BTreeSet<String>) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let shared = a.intersection(b).count() as f64;
    2.0 * shared / (a.len() + b.len()) as f64
}
