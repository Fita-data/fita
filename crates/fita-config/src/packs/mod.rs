//! Wiring of `fita-packs` into the engine: where the packs of a project come
//! from, and how their manifests and functions become what `fita-normalize`
//! runs. Every step returns an [`Issue`](crate::Issue) instead of failing, so
//! the loader can report all of them at once.

mod bundle;
mod convert;
mod entry;
mod functions;
mod issues;
mod source;

use std::path::{Path, PathBuf};

pub(crate) use bundle::entry;
pub use bundle::{bundled_packs, check_together, listed_pack_names, BundledPack};
pub(crate) use convert::to_pack_config;
pub(crate) use entry::PackEntry;
pub use functions::pack_functions;
pub(crate) use issues::from_pack_error;
/// Folder of a project that holds its packs.
pub(crate) const PACKS_DIR: &str = "packs";

/// `packs/<name>/pack.yaml`, relative to the project.
pub(crate) fn manifest_path(name: &str) -> PathBuf {
    Path::new(PACKS_DIR)
        .join(name)
        .join(fita_pack::MANIFEST_FILE)
}

pub(crate) use source::{bundled, listed};
