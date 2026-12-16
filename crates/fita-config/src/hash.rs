//! A hash of the files of a project, to tell which configuration a run used.

use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// Folders of a project whose files are configuration. Data files, the
/// state in `.fita/` and anything else are not.
const CONFIG_DIRS: [&str; 5] = ["domains", "sources", "rules", "decisions", "packs"];

/// Hashes `fita.yaml` and every file under the configuration folders of the
/// project in `root`, in path order, as `sha256:<hex>`. The same files give
/// the same hash on every system: paths use `/` and contents are hashed as
/// they are. Files that cannot be read are left out.
pub fn config_hash(root: &Path) -> String {
    let mut files = vec![PathBuf::from(crate::load::SETTINGS_FILE)];
    for dir in CONFIG_DIRS {
        collect(root, Path::new(dir), &mut files);
    }
    files.sort();
    let mut hasher = Sha256::new();
    for relative in files {
        let Ok(content) = fs::read(root.join(&relative)) else {
            continue;
        };
        let name = relative
            .components()
            .map(|part| part.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        hasher.update(name.as_bytes());
        hasher.update([0]);
        hasher.update((content.len() as u64).to_le_bytes());
        hasher.update(&content);
    }
    let digest = hasher.finalize();
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("sha256:{hex}")
}

/// Adds every file under `root/dir` to `files`, as paths relative to `root`.
fn collect(root: &Path, dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(root.join(dir)) else {
        return;
    };
    for entry in entries.flatten() {
        let relative = dir.join(entry.file_name());
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => collect(root, &relative, files),
            Ok(kind) if kind.is_file() => files.push(relative),
            _ => {}
        }
    }
}
