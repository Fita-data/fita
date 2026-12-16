//! Loads `domains/*.yaml`: each domain with its prefix and attributes, and
//! the attributes checked against the packs of the project.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use fita_core::is_valid_prefix;
use fita_normalize::{derived_name, AttributeType, PackSet};

use super::{Loader, DOMAINS_DIR};
use crate::model::{Attribute, Domain};
use crate::raw::{RawAttribute, RawDomain};
use crate::rules::is_valid_name;

impl Loader<'_> {
    pub(super) fn load_domains(&mut self, packs: Option<&PackSet>) -> Vec<Domain> {
        let files: Vec<(PathBuf, String, RawDomain)> = self.read_folder(DOMAINS_DIR);
        if files.is_empty() && self.errors.is_empty() {
            self.error(Path::new(DOMAINS_DIR), "the project has no domains");
        }
        let mut domains = Vec::new();
        let mut names = BTreeSet::new();
        let mut prefixes = BTreeSet::new();
        for (path, _, raw) in files {
            if !is_valid_name(&raw.name) {
                self.error(&path, format!("invalid domain name {:?}", raw.name));
            } else if !names.insert(raw.name.clone()) {
                self.error(
                    &path,
                    format!("domain {:?} is defined more than once", raw.name),
                );
            }
            if !is_valid_prefix(&raw.prefix) {
                self.error(
                    &path,
                    format!(
                        "invalid prefix {:?}, use lowercase letters and digits",
                        raw.prefix
                    ),
                );
            } else if !prefixes.insert(raw.prefix.clone()) {
                self.error(
                    &path,
                    format!("prefix {:?} is used by another domain", raw.prefix),
                );
            }
            let attributes = self.domain_attributes(&path, raw.attributes, packs);
            let derived = derived_attributes(&attributes);
            domains.push(Domain {
                name: raw.name,
                prefix: raw.prefix,
                attributes,
                derived,
            });
        }
        domains.sort_by(|a, b| a.name.cmp(&b.name));
        domains
    }

    pub(super) fn domain_attributes(
        &mut self,
        path: &Path,
        raw: Vec<RawAttribute>,
        packs: Option<&PackSet>,
    ) -> Vec<Attribute> {
        if raw.is_empty() {
            self.error(path, "a domain needs at least one attribute");
        }
        let mut attributes = Vec::new();
        let mut names = BTreeSet::new();
        for attribute in raw {
            if attribute.name.contains('.') && attribute.name.split('.').all(is_valid_name) {
                self.error(
                    path,
                    format!(
                        "attribute {:?}: names cannot have a dot, which marks derived attributes such as legal_name.core; these exist without being declared",
                        attribute.name
                    ),
                );
                continue;
            }
            if !is_valid_name(&attribute.name) {
                self.error(path, format!("invalid attribute name {:?}", attribute.name));
            } else if !names.insert(attribute.name.clone()) {
                self.error(
                    path,
                    format!("attribute {:?} is defined more than once", attribute.name),
                );
            }
            let attribute_type = match attribute.attribute_type.parse::<AttributeType>() {
                Ok(attribute_type) => attribute_type,
                Err(error) => {
                    self.error(path, format!("attribute {:?}: {error}", attribute.name));
                    continue;
                }
            };
            if attribute.case_sensitive.is_some() && !attribute_type.keeps_case() {
                self.warning(
                    path,
                    format!(
                        "attribute {:?}: case_sensitive has no effect, {} values are normalized to one case",
                        attribute.name,
                        attribute_type.name()
                    ),
                );
            }
            if attribute.pad.is_some() && attribute_type.name() != "code" {
                self.error(
                    path,
                    format!(
                        "attribute {:?}: pad is only for code attributes, not {}",
                        attribute.name,
                        attribute_type.name()
                    ),
                );
                continue;
            }
            if attribute.role.is_some() && attribute_type.name() != "code" {
                self.error(
                    path,
                    format!(
                        "attribute {:?}: role country is only for code attributes, not {}",
                        attribute.name,
                        attribute_type.name()
                    ),
                );
                continue;
            }
            if attribute.pad == Some(0) {
                self.error(
                    path,
                    format!("attribute {:?}: pad must be 1 or more", attribute.name),
                );
                continue;
            }
            let attribute = Attribute {
                name: attribute.name,
                attribute_type,
                personal: attribute.personal,
                kinds: attribute.kinds,
                case_sensitive: attribute.case_sensitive.unwrap_or(self.case_sensitive),
                pad: attribute.pad.map(usize::from),
                is_country: attribute.role.is_some(),
                derived_from: None,
            };
            if let Some(Err(error)) = packs.map(|packs| packs.check(&attribute.spec())) {
                self.error(path, format!("attribute {:?}: {error}", attribute.name));
            }
            attributes.push(attribute);
        }
        let marked: Vec<&str> = attributes
            .iter()
            .filter(|attribute| attribute.is_country)
            .map(|attribute| attribute.name.as_str())
            .collect();
        if marked.len() > 1 {
            self.error(
                path,
                format!(
                    "only one attribute can have role country, and {} do",
                    marked.join(", ")
                ),
            );
        } else if marked.is_empty() {
            // Without a role, a code attribute named country is the country.
            if let Some(country) = attributes.iter_mut().find(|attribute| {
                attribute.name == "country" && attribute.attribute_type.name() == "code"
            }) {
                country.is_country = true;
            }
        }
        attributes
    }
}

/// The attributes `attributes` derive, after their parents' order. They
/// share the parent's `personal` and `case_sensitive`.
fn derived_attributes(attributes: &[Attribute]) -> Vec<Attribute> {
    attributes
        .iter()
        .flat_map(|parent| {
            parent
                .attribute_type
                .derived_parts()
                .iter()
                .map(move |part| Attribute {
                    name: derived_name(&parent.name, part.name),
                    attribute_type: part.attribute_type,
                    personal: parent.personal,
                    kinds: Vec::new(),
                    case_sensitive: parent.case_sensitive,
                    pad: None,
                    is_country: false,
                    derived_from: Some(parent.name.clone()),
                })
        })
        .collect()
}
