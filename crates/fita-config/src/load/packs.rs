//! Loads the packs of `fita.yaml`. A project lists its packs with `packs:`;
//! without it, the one bundled pack is used with a warning, and several
//! bundled packs are an error, as Fita cannot choose a country. The steps live
//! in [`crate::packs`].

use std::path::Path;

use fita_normalize::{PackConfig, PackSet};

use super::{Loader, SETTINGS_FILE};
use crate::packs::{self, pack_functions, PackEntry};
use crate::Issue;

impl Loader<'_> {
    pub(super) fn load_packs(&mut self, entries: Option<Vec<String>>) -> Vec<PackConfig> {
        let packs: Vec<PackConfig> = match entries {
            None => self.default_packs(),
            Some(entries) => entries
                .iter()
                .filter_map(|entry| self.listed_pack(entry))
                .collect(),
        };
        if let Err(error) = PackSet::new(&packs, &pack_functions()) {
            self.errors.push(packs::from_pack_error(error));
        }
        packs
    }

    /// A pack listed in `fita.yaml`. What it extends but the engine cannot
    /// run gives a warning, unless its manifest is that of a bundled pack, as
    /// `fita init` copies it: the user did not write it and cannot act on it.
    fn listed_pack(&mut self, entry: &str) -> Option<PackConfig> {
        let pack = PackEntry::parse(entry).and_then(|entry| packs::listed(self.root, &entry));
        let pack = self.keep(pack)?;
        self.countries.add(&pack);
        let converted = packs::to_pack_config(&pack);
        let bundled_copy = packs::bundled()
            .into_iter()
            .flatten()
            .any(|bundled| bundled.manifest == pack.manifest);
        if !bundled_copy {
            let manifest = packs::manifest_path(&pack.manifest.pack);
            self.warnings.extend(converted.warning(&manifest));
        }
        Some(converted.config)
    }

    /// The packs of a project without `packs:`: the one bundled pack, with a
    /// warning to list it, or none and an error when several are bundled.
    /// Bundled packs are not written by the user, so what they extend but the
    /// engine cannot run is not worth a warning.
    fn default_packs(&mut self) -> Vec<PackConfig> {
        let bundled: Vec<_> = packs::bundled()
            .into_iter()
            .filter_map(|pack| self.keep(pack))
            .collect();
        let settings = Path::new(SETTINGS_FILE);
        match bundled.as_slice() {
            [] => Vec::new(),
            [pack] => {
                self.countries.add(pack);
                let entry = packs::entry(&pack.manifest);
                self.warning(
                    settings,
                    format!(
                        "no packs are listed, so the bundled pack {entry} is used; \
                         list it with `packs: [{entry}]` so the project keeps the packs it was tested with"
                    ),
                );
                vec![packs::to_pack_config(pack).config]
            }
            several => {
                let entries: Vec<String> = several
                    .iter()
                    .map(|pack| packs::entry(&pack.manifest))
                    .collect();
                self.error(
                    settings,
                    format!(
                        "no packs are listed and several are bundled; choose with `packs:` from {}",
                        entries.join(", ")
                    ),
                );
                Vec::new()
            }
        }
    }

    fn keep<T>(&mut self, result: Result<T, Issue>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(issue) => {
                self.errors.push(issue);
                None
            }
        }
    }
}
