//! Pack errors as issues, reported against the file to fix.

use std::path::{Path, PathBuf};

use fita_normalize::PackError;

use super::manifest_path;
use crate::load::SETTINGS_FILE;
use crate::Issue;

/// An error of `fita-pack`, with its path made relative to the project.
pub(crate) fn from_load_error(root: &Path, error: fita_pack::Error) -> Issue {
    let (path, message) = match error {
        fita_pack::Error::Io { path, source } => (path, format!("cannot read file: {source}")),
        fita_pack::Error::Yaml { path, source } => {
            (path, format!("invalid YAML: {}", source.without_snippet()))
        }
        fita_pack::Error::Csv { path, source } => (path, format!("invalid CSV: {source}")),
        fita_pack::Error::Invalid { path, message } => (path, message),
    };
    let path = match path.strip_prefix(root) {
        Ok(relative) => relative.to_path_buf(),
        Err(_) => path,
    };
    Issue::new(path, message)
}

/// An error of the packs as a whole: in `fita.yaml` when it is about the
/// list, in the manifest when it is about one pack.
pub(crate) fn from_pack_error(error: PackError) -> Issue {
    let path = match &error {
        PackError::DuplicatePack(_) => PathBuf::from(SETTINGS_FILE),
        PackError::UnknownNormalizer { pack, .. }
        | PackError::UnknownValidator { pack, .. }
        | PackError::UnknownClaim { pack, .. }
        | PackError::EmptyPrefix { pack, .. } => manifest_path(pack),
    };
    Issue::new(path, error.to_string())
}
