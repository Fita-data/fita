//! The packs bundled with Fita, as entries for `fita.yaml` and as files to
//! write into a project, which is how `fita init` gives a project its packs.

use fita_normalize::{PackConfig, PackSet};
use fita_pack::{Manifest, Pack};

use super::{manifest_path, pack_functions, to_pack_config};

/// A pack bundled with Fita.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundledPack {
    /// Pack name, such as `es`.
    pub name: String,
    /// Its entry for `packs:` in `fita.yaml`, such as `es@0.1`.
    pub entry: String,
    /// Its full version, such as `0.1.0`.
    pub version: String,
    /// Its files as (path relative to the project, content): the manifest at
    /// `packs/<name>/pack.yaml` and its dictionaries.
    pub files: Vec<(String, &'static str)>,
    config: PackConfig,
}

/// Checks that `packs` can be listed together in a project, before writing
/// them: two packs cannot extend the same attribute type.
pub fn check_together(packs: &[BundledPack]) -> Result<(), String> {
    let configs: Vec<PackConfig> = packs.iter().map(|pack| pack.config.clone()).collect();
    PackSet::new(&configs, &pack_functions())
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// Every pack bundled with Fita, sorted by name.
pub fn bundled_packs() -> Vec<BundledPack> {
    fita_pack::bundles()
        .iter()
        .filter_map(|bundle| {
            // A bundle that does not load is reported when a project uses it.
            let pack = Pack::from_files(bundle).ok()?;
            let folder = manifest_path(bundle.name);
            let folder = folder.parent()?;
            let files = bundle
                .files
                .iter()
                .map(|(path, content)| {
                    (
                        folder.join(path).to_string_lossy().replace('\\', "/"),
                        *content,
                    )
                })
                .collect();
            Some(BundledPack {
                name: bundle.name.to_string(),
                entry: entry(&pack.manifest),
                version: pack.manifest.version.to_string(),
                files,
                config: to_pack_config(&pack).config,
            })
        })
        .collect()
}

/// The entry that lists `manifest` in `fita.yaml`: its name and the major and
/// minor version, such as `es@0.1`, which accepts later patch releases.
pub(crate) fn entry(manifest: &Manifest) -> String {
    let version = &manifest.version;
    format!("{}@{}.{}", manifest.pack, version.major, version.minor)
}

/// The names of the packs a `fita.yaml` lists, such as `["es"]` for
/// `packs: [es@0.1]`, or `None` when it has no `packs` key. Fails when the
/// settings do not parse or an entry is not `name@version`.
pub fn listed_pack_names(settings: &str) -> Result<Option<Vec<String>>, String> {
    let raw: crate::raw::RawSettings =
        serde_saphyr::from_str(settings).map_err(|error| error.without_snippet().to_string())?;
    let Some(entries) = raw.packs else {
        return Ok(None);
    };
    entries
        .iter()
        .map(|entry| {
            super::PackEntry::parse(entry)
                .map(|entry| entry.name)
                .map_err(|issue| issue.to_string())
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Some)
}
