//! Loads the survivorship strategies of `rules/*.yaml`, per attribute.

use std::collections::BTreeMap;
use std::path::Path;

use fita_core::Strategy;
use serde_saphyr::Spanned;

use super::Loader;
use crate::entries::{entries, EntryValue};
use crate::model::{Domain, Source};
use crate::raw::RawEntry;
use crate::rules::{parse_strategy, ParsedStrategy, SPLIT_BROKEN};

impl Loader<'_> {
    pub(super) fn survivorship(
        &mut self,
        path: &Path,
        source: &str,
        domain: &Domain,
        sources: &[Source],
        raw: BTreeMap<String, Vec<Spanned<RawEntry>>>,
    ) -> BTreeMap<String, Vec<Strategy>> {
        let mut result = BTreeMap::new();
        for (attribute, list) in raw {
            if domain.attribute(&attribute).is_none() {
                self.error(
                    path,
                    format!(
                        "survivorship: attribute {attribute:?} does not exist in domain {:?}",
                        domain.name
                    ),
                );
                continue;
            }
            let context = format!("survivorship of {attribute:?}");
            let mut strategies = Vec::new();
            for entry in entries(list, source) {
                self.warn_if_retyped(path, &context, &entry);
                let text = match &entry.value {
                    EntryValue::Text { text, .. } => text.clone(),
                    EntryValue::Broken(_) => {
                        self.entry_error(path, &context, &entry, SPLIT_BROKEN, None);
                        continue;
                    }
                    EntryValue::Any | EntryValue::Other => {
                        self.entry_error(
                            path,
                            &context,
                            &entry,
                            "a strategy must be a text such as most_recent",
                            None,
                        );
                        continue;
                    }
                };
                match parse_strategy(&text) {
                    ParsedStrategy::Supported(strategy) => {
                        self.check_strategy_sources(path, &attribute, domain, sources, &strategy);
                        strategies.push(strategy);
                    }
                    ParsedStrategy::Unsupported(name) => self.entry_warning(
                        path,
                        &context,
                        &entry,
                        &format!("{name} is not supported yet and is skipped"),
                    ),
                    ParsedStrategy::Invalid(message) => {
                        self.entry_error(path, &context, &entry, &message, None)
                    }
                }
            }
            result.insert(attribute, strategies);
        }
        result
    }

    pub(super) fn check_strategy_sources(
        &mut self,
        path: &Path,
        attribute: &str,
        domain: &Domain,
        sources: &[Source],
        strategy: &Strategy,
    ) {
        let Strategy::Source(names) = strategy else {
            return;
        };
        for name in names {
            let belongs = sources
                .iter()
                .any(|source| &source.name == name && source.domain == domain.name);
            if !belongs {
                self.error(
                    path,
                    format!(
                        "survivorship of {attribute:?}: source {name:?} does not exist in domain {:?}",
                        domain.name
                    ),
                );
            }
        }
    }
}
