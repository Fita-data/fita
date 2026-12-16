//! Step 2, normalization: every record through the packs of its source,
//! counting what the packs found.

use std::collections::{BTreeMap, BTreeSet};

use fita_config::{Countries, Domain, Project, Source};
use fita_core::{mask_personal, NormalizedRecord, SourceRecord, WarningCode};
use fita_normalize::{AttributeSpec, PackError, PackSet};

/// Examples kept for each warning code.
const EXAMPLES: usize = 3;

/// What normalization found across the records of a run.
#[derive(Debug, Default)]
pub(crate) struct Counts {
    /// Values with each warning code.
    pub warnings_by_code: BTreeMap<String, u64>,
    /// The first values with each warning code, in record order.
    pub warning_examples: BTreeMap<String, Vec<crate::WarningExample>>,
    /// The attributes whose values are masked in examples.
    personal: BTreeSet<String>,
    /// Values of countries without a pack, by country and attribute.
    pub foreign_countries: BTreeMap<String, BTreeMap<String, u64>>,
    /// Values each pack checked, by pack and attribute.
    pub values_by_pack: BTreeMap<String, BTreeMap<String, u64>>,
}

/// One record through normalization, and what to count about it.
pub(crate) struct Outcome {
    /// The normalized record.
    pub record: NormalizedRecord,
    /// Its warning codes, by attribute, in the `W_` form.
    pub codes: BTreeMap<String, Vec<String>>,
    /// Its values of countries without a pack: country and attribute.
    foreign: Vec<(String, String)>,
    /// The packs that checked its values: attribute and pack.
    packs: Vec<(String, String)>,
}

impl Counts {
    /// Counts for `domain`, masking the examples of its `personal`
    /// attributes.
    pub(crate) fn new(domain: &Domain) -> Self {
        Self {
            personal: domain
                .all_attributes()
                .filter(|attribute| attribute.personal)
                .map(|attribute| attribute.name.clone())
                .collect(),
            ..Self::default()
        }
    }

    /// Counts what `outcome` found for `source`, the record it normalized.
    /// Counting in record order keeps the counts and the examples the same
    /// however the records were normalized.
    pub(crate) fn add(&mut self, outcome: &mut Outcome, source: &SourceRecord) {
        for (attribute, codes) in &outcome.codes {
            for code in codes {
                *self.warnings_by_code.entry(code.clone()).or_default() += 1;
                let examples = self.warning_examples.entry(code.clone()).or_default();
                if examples.len() < EXAMPLES {
                    let value = source.values.get(attribute).map(|value| {
                        if self.personal.contains(attribute) {
                            mask_personal(value)
                        } else {
                            value.clone()
                        }
                    });
                    examples.push(crate::WarningExample {
                        record: source.key.to_string(),
                        attribute: attribute.clone(),
                        value,
                    });
                }
            }
        }
        for (country, attribute) in outcome.foreign.drain(..) {
            *self
                .foreign_countries
                .entry(country)
                .or_default()
                .entry(attribute)
                .or_default() += 1;
        }
        for (attribute, pack) in outcome.packs.drain(..) {
            *self
                .values_by_pack
                .entry(pack)
                .or_default()
                .entry(attribute)
                .or_default() += 1;
        }
    }
}

/// Normalizes the records of one domain with the packs of the project.
///
/// The packs of a record are, first, those of its country (the value of the
/// domain's country attribute) if the project has a pack for it; then those
/// of its source, if it names a pack; then the project's.
pub(crate) struct Normalizer<'a> {
    packs: PackSet,
    /// The packs of the sources that name a home pack.
    source_packs: BTreeMap<&'a str, PackSet>,
    attributes: BTreeMap<String, AttributeSpec>,
    /// The attributes with `pad`.
    padded: Vec<&'a fita_config::Attribute>,
    /// The attribute with the country of each record, if the domain has one.
    country: Option<&'a str>,
    countries: &'a Countries,
    /// The packs with each pack as home, by pack name.
    country_packs: BTreeMap<String, PackSet>,
}

impl<'a> Normalizer<'a> {
    /// Prepares the packs of `project` for `domain` and its `sources`.
    pub(crate) fn new(
        project: &'a Project,
        domain: &'a Domain,
        sources: &[&'a Source],
    ) -> Result<Self, PackError> {
        let packs = PackSet::new(&project.packs, &fita_config::pack_functions())?;
        // A source that names its pack has it as home; the load checked the name.
        let source_packs: BTreeMap<&str, PackSet> = sources
            .iter()
            .filter_map(|source| {
                let home = source.pack.as_deref()?;
                Some((source.name.as_str(), packs.with_home(home)?))
            })
            .collect();
        Ok(Self {
            source_packs,
            attributes: domain.attribute_specs(),
            padded: domain
                .attributes
                .iter()
                .filter(|attribute| attribute.pad.is_some())
                .collect(),
            country: domain
                .country_attribute()
                .map(|attribute| attribute.name.as_str()),
            countries: &project.countries,
            country_packs: project
                .packs
                .iter()
                .filter_map(|pack| Some((pack.name.clone(), packs.with_home(&pack.name)?)))
                .collect(),
            packs,
        })
    }

    /// Normalizes one record, with the packs of its country or its source.
    pub(crate) fn normalize_one(&self, record: &SourceRecord) -> Outcome {
        let country = self.country_of(record);
        let packs = country
            .as_ref()
            .and_then(|country| country.packs)
            .or_else(|| self.source_packs.get(record.key.source.as_str()))
            .unwrap_or(&self.packs);
        let padded = self.pad(record);
        let found = packs.normalize_record(padded.as_ref().unwrap_or(record), &self.attributes);
        let mut outcome = Outcome {
            record: found.record,
            codes: BTreeMap::new(),
            foreign: Vec::new(),
            packs: found.packs.into_iter().collect(),
        };
        if let (Some(attribute), Some(country)) = (self.country, country) {
            let warning = match (&country.code, country.packs) {
                (Some(code), packs) => {
                    outcome
                        .record
                        .values
                        .insert(attribute.to_string(), code.clone());
                    if packs.is_none() {
                        outcome.foreign.push((code.clone(), attribute.to_string()));
                        Some(WarningCode::ForeignCountry)
                    } else {
                        None
                    }
                }
                (None, _) => Some(WarningCode::UnknownCountry),
            };
            if let Some(warning) = warning {
                outcome
                    .codes
                    .entry(attribute.to_string())
                    .or_default()
                    .push(warning.code().to_string());
            }
        }
        for warning in found.warnings {
            outcome
                .codes
                .entry(warning.attribute.clone())
                .or_default()
                .push(WarningCode::display_code(&warning.warning.code));
            if let Some(country) = warning.warning.country {
                outcome.foreign.push((country, warning.attribute));
            }
        }
        outcome
    }

    /// A copy of `record` with the zeros of `pad` restored, if any value
    /// needs them.
    fn pad(&self, record: &SourceRecord) -> Option<SourceRecord> {
        let mut copy: Option<SourceRecord> = None;
        for attribute in &self.padded {
            let Some(value) = record.values.get(&attribute.name) else {
                continue;
            };
            if let Some(padded) = attribute.padded(value) {
                copy.get_or_insert_with(|| record.clone())
                    .values
                    .insert(attribute.name.clone(), padded);
            }
        }
        copy
    }

    /// The country of `record`, if its country attribute has a value: its
    /// code if fita can read it, and the packs of that country if the
    /// project has them.
    fn country_of(&self, record: &SourceRecord) -> Option<RecordCountry<'_>> {
        let value = record.values.get(self.country?)?;
        if value.trim().is_empty() {
            return None;
        }
        let code = self.countries.code(value);
        let packs = code
            .as_deref()
            .and_then(|code| self.countries.pack(code))
            .and_then(|pack| self.country_packs.get(pack));
        Some(RecordCountry { code, packs })
    }
}

/// What the country attribute of a record says.
struct RecordCountry<'n> {
    /// Its ISO 3166-1 alpha-2 code, if fita can read it.
    code: Option<String>,
    /// The packs of that country, if the project has a pack for it.
    packs: Option<&'n PackSet>,
}
