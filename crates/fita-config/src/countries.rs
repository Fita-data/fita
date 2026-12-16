//! The countries of a project's packs, to read the country of a record.
//!
//! A record's country comes from its `country` attribute: an ISO 3166-1
//! alpha-2 or alpha-3 code, or a name in the `countries` dictionary of any
//! pack of the project (`España`, `Spain`). The pack of that country, if the
//! project has it, normalizes the record.

use std::collections::BTreeMap;

use fita_pack::{country, normalize, Pack};

/// Country names and the pack of each country.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Countries {
    /// Normalized name, without dots -> alpha-2 code. The first pack that
    /// names a country wins.
    names: BTreeMap<String, String>,
    /// Alpha-2 code -> name of the pack of that country.
    packs: BTreeMap<String, String>,
}

impl Countries {
    /// Adds the country and the country names of `pack`, a pack of the
    /// project.
    pub(crate) fn add(&mut self, pack: &Pack) {
        self.packs
            .entry(pack.manifest.country.clone())
            .or_insert_with(|| pack.manifest.pack.clone());
        self.add_names(pack);
    }

    /// Adds the country names of `pack` only, such as a bundled pack the
    /// project does not list: its names are still read.
    pub(crate) fn add_names(&mut self, pack: &Pack) {
        for (variant, code) in pack
            .countries()
            .into_iter()
            .flat_map(|names| names.entries())
        {
            self.names
                .entry(variant.replace('.', ""))
                .or_insert_with(|| code.to_string());
        }
    }

    /// The ISO 3166-1 alpha-2 code of `value`, such as `ES` for `España`,
    /// `Spain`, `es`, `ESP` or `E.S.P.`; `None` if it names no country fita
    /// knows.
    pub fn code(&self, value: &str) -> Option<String> {
        let key = normalize(&value.replace('.', ""));
        if key.len() == 2 && country::is_assigned(&key) {
            return Some(key);
        }
        if key.len() == 3 {
            if let Some(code) = country::from_alpha3(&key) {
                return Some(code.to_string());
            }
        }
        self.names.get(&key).cloned()
    }

    /// The pack of the project for the country `code`, if there is one.
    pub fn pack(&self, code: &str) -> Option<&str> {
        self.packs.get(code).map(String::as_str)
    }
}
