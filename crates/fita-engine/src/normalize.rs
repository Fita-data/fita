//! Step 2, normalization: every record through the packs of its source,
//! counting what the packs found.

use std::collections::BTreeMap;

use fita_config::{Domain, Project, Source};
use fita_core::{NormalizedRecord, SourceRecord};
use fita_normalize::{AttributeSpec, PackError, PackSet};

/// The normalized records of a run and what normalization found.
pub(crate) struct Normalized {
    /// One per source record, in the same order.
    pub records: Vec<NormalizedRecord>,
    /// Warning codes of each record, by attribute, in the same order.
    pub codes: Vec<BTreeMap<String, Vec<String>>>,
    /// Values with each warning code.
    pub warnings_by_code: BTreeMap<String, u64>,
    /// Values of countries without a pack, by country and attribute.
    pub foreign_countries: BTreeMap<String, BTreeMap<String, u64>>,
    /// Values each pack checked, by pack and attribute.
    pub values_by_pack: BTreeMap<String, BTreeMap<String, u64>>,
}

/// Normalizes the records of one domain with the packs of the project.
pub(crate) struct Normalizer<'a> {
    packs: PackSet,
    /// The packs of the sources that name a home pack.
    source_packs: BTreeMap<&'a str, PackSet>,
    attributes: BTreeMap<String, AttributeSpec>,
}

impl<'a> Normalizer<'a> {
    /// Prepares the packs of `project` for `domain` and its `sources`.
    pub(crate) fn new(
        project: &Project,
        domain: &Domain,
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
            packs,
            source_packs,
            attributes: domain.attribute_specs(),
        })
    }

    /// Normalizes `records` and counts the warnings and packs of their values.
    pub(crate) fn normalize(&self, records: &[SourceRecord]) -> Normalized {
        let mut normalized = Normalized {
            records: Vec::with_capacity(records.len()),
            codes: Vec::with_capacity(records.len()),
            warnings_by_code: BTreeMap::new(),
            foreign_countries: BTreeMap::new(),
            values_by_pack: BTreeMap::new(),
        };
        for record in records {
            let packs = self
                .source_packs
                .get(record.key.source.as_str())
                .unwrap_or(&self.packs);
            let outcome = packs.normalize_record(record, &self.attributes);
            let mut codes: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for found in outcome.warnings {
                codes
                    .entry(found.attribute.clone())
                    .or_default()
                    .push(found.warning.code.clone());
                if let Some(country) = found.warning.country {
                    let by_attribute = normalized.foreign_countries.entry(country).or_default();
                    *by_attribute.entry(found.attribute).or_default() += 1;
                }
                *normalized
                    .warnings_by_code
                    .entry(found.warning.code)
                    .or_default() += 1;
            }
            for (attribute, pack) in outcome.packs {
                *normalized
                    .values_by_pack
                    .entry(pack)
                    .or_default()
                    .entry(attribute)
                    .or_default() += 1;
            }
            normalized.records.push(outcome.record);
            normalized.codes.push(codes);
        }
        normalized
    }
}
