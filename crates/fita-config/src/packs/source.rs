//! Where packs come from: the project folder or the bundle in `fita-pack`.

use std::path::Path;

use fita_pack::{Manifest, Pack};
use semver::Version;

use super::{issues, manifest_path, PackEntry, PACKS_DIR};
use crate::load::SETTINGS_FILE;
use crate::Issue;

/// Loads the pack of `entry` from `<root>/packs/<name>/` and checks its versions.
pub(crate) fn listed(root: &Path, entry: &PackEntry) -> Result<Pack, Issue> {
    let manifest = manifest_path(&entry.name);
    if !root.join(&manifest).is_file() {
        return Err(Issue::new(
            SETTINGS_FILE,
            format!(
                "pack {:?} not found, expected {}",
                entry.text,
                manifest.display()
            ),
        ));
    }
    let folder = Path::new(PACKS_DIR).join(&entry.name);
    let pack =
        Pack::load(root.join(&folder)).map_err(|error| issues::from_load_error(root, error))?;
    if !entry.version.matches(&pack.manifest.version) {
        return Err(Issue::new(
            SETTINGS_FILE,
            format!(
                "pack {:?} does not match {} version {}",
                entry.text,
                folder.display(),
                pack.manifest.version
            ),
        ));
    }
    supports_this_engine(&pack.manifest).map_err(|message| Issue::new(&manifest, message))?;
    Ok(pack)
}

/// The packs bundled with `fita-pack`, each one checked on its own.
pub(crate) fn bundled() -> Vec<Result<Pack, Issue>> {
    let packs = match fita_pack::bundled() {
        Ok(packs) => packs,
        Err(error) => {
            return vec![Err(Issue::new(
                SETTINGS_FILE,
                format!("bundled packs: {error}"),
            ))]
        }
    };
    packs
        .into_iter()
        .map(|pack| {
            supports_this_engine(&pack.manifest)
                .map_err(|message| Issue::new(SETTINGS_FILE, format!("bundled {message}")))?;
            Ok(pack)
        })
        .collect()
}

fn supports_this_engine(manifest: &Manifest) -> Result<(), String> {
    let engine = engine_version();
    if manifest.fita.matches(&engine) {
        return Ok(());
    }
    Err(format!(
        "pack {:?} needs fita {}, this is fita {engine}",
        manifest.pack, manifest.fita
    ))
}

fn engine_version() -> Version {
    // Cargo only accepts semantic versions in Cargo.toml, so this always parses.
    Version::parse(env!("CARGO_PKG_VERSION")).expect("the crate version is semver")
}
