//! Loads `sources/*.yaml`: where each source is read from and how its
//! columns map to the attributes of its domain.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use fita_normalize::{PackConfig, PackSet};

use super::{Loader, SETTINGS_FILE, SOURCES_DIR};
use crate::model::{Connector, Domain, Source, DEFAULT_CSV_SEPARATOR};
use crate::raw::{RawConnector, RawSource};
use crate::rules::is_valid_name;

impl Loader<'_> {
    pub(super) fn load_sources(&mut self, domains: &[Domain], packs: &[PackConfig]) -> Vec<Source> {
        let files: Vec<(PathBuf, String, RawSource)> = self.read_folder(SOURCES_DIR);
        let mut sources = Vec::new();
        let mut names = BTreeSet::new();
        for (path, _, raw) in files {
            if !is_valid_name(&raw.name) {
                self.error(&path, format!("invalid source name {:?}", raw.name));
            } else if !names.insert(raw.name.clone()) {
                self.error(
                    &path,
                    format!("source {:?} is defined more than once", raw.name),
                );
            }
            if let Some(source) = self.source(&path, raw, domains, packs) {
                sources.push(source);
            }
        }
        sources.sort_by(|a, b| a.name.cmp(&b.name));
        sources
    }

    pub(super) fn source(
        &mut self,
        path: &Path,
        raw: RawSource,
        domains: &[Domain],
        packs: &[PackConfig],
    ) -> Option<Source> {
        if raw.schedule.is_some() {
            self.warning(path, "schedule is not supported yet and is ignored");
        }
        let domain = domains.iter().find(|domain| domain.name == raw.domain);
        if domain.is_none() {
            self.error(path, format!("unknown domain {:?}", raw.domain));
        }
        if raw.key.trim().is_empty() {
            self.error(path, "key must name the column with the record id");
        }
        if raw
            .modified_at
            .as_deref()
            .is_some_and(|c| c.trim().is_empty())
        {
            self.error(path, "modified_at must name a column or be left out");
        }
        if raw.mapping.is_empty() {
            self.error(path, "mapping must map at least one attribute to a column");
        }
        for (attribute, column) in &raw.mapping {
            if let Some(domain) = domain {
                if domain.attribute(attribute).is_none() {
                    self.error(
                        path,
                        format!(
                            "attribute {attribute:?} does not exist in domain {:?}",
                            domain.name
                        ),
                    );
                }
            }
            if column.trim().is_empty() {
                self.error(
                    path,
                    format!("attribute {attribute:?} is mapped to an empty column"),
                );
            }
        }
        if let Some(pack) = &raw.pack {
            if !packs.iter().any(|listed| &listed.name == pack) {
                let listed: Vec<&str> = packs.iter().map(|listed| listed.name.as_str()).collect();
                self.error(
                    path,
                    format!(
                        "pack {pack:?} is not a pack of the project, which has: {}",
                        if listed.is_empty() {
                            "none".to_string()
                        } else {
                            listed.join(", ")
                        }
                    ),
                );
            }
        }
        let connector = self.connector(path, raw.connector)?;
        Some(Source {
            name: raw.name,
            domain: raw.domain,
            connector,
            key: raw.key,
            modified_at: raw.modified_at,
            mapping: raw.mapping,
            pack: raw.pack,
        })
    }

    /// Warns about a pack that extends a type after another one, has no
    /// claim and is the pack of no source: it would never run for that type.
    pub(super) fn check_claimless(&mut self, packs: &PackSet, sources: &[Source]) {
        for (attribute_type, pack) in packs.claimless() {
            if sources
                .iter()
                .any(|source| source.pack.as_ref() == Some(&pack))
            {
                continue;
            }
            self.warning(
                Path::new(SETTINGS_FILE),
                format!(
                    "pack {pack:?} never runs for {attribute_type}: another pack comes first and it has no claim; give a source `pack: {pack}` or list it first"
                ),
            );
        }
    }

    pub(super) fn connector(&mut self, path: &Path, raw: RawConnector) -> Option<Connector> {
        if raw.kind != "csv" {
            self.error(
                path,
                format!(
                    "connector type {:?} is not supported yet, only csv",
                    raw.kind
                ),
            );
            return None;
        }
        let Some(file) = raw.path.filter(|file| !file.trim().is_empty()) else {
            self.error(path, "a csv connector needs a path");
            return None;
        };
        let separator = match raw.separator.as_deref() {
            None => DEFAULT_CSV_SEPARATOR,
            Some(text) => match text.as_bytes() {
                [byte] if byte.is_ascii() && *byte != b'"' && *byte != b'\n' => *byte,
                _ => {
                    self.error(
                        path,
                        format!("separator {text:?} must be a single ASCII character"),
                    );
                    return None;
                }
            },
        };
        Some(Connector::Csv {
            path: self.root.join(file),
            separator,
        })
    }
}
