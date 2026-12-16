//! The decisions files of a project, as a [`DecisionLog`].

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use fita_core::{Decision, DecisionLog, RecordPair, StoreError};

use super::parse::{decisions_file, parse_decision};
use super::render::render;
use crate::raw::RawDecisions;

/// Writes decisions to `decisions/<domain>.yaml` in a project folder.
///
/// Each append rewrites the file in a normal form, to a temporary name
/// first and then renamed, so a failed write never leaves half a file. A
/// decision added by hand keeps its fields, but not comments or spacing.
/// It does not check decisions: see [`crate::DecisionSet::check`].
#[derive(Debug, Clone)]
pub struct DecisionFiles {
    root: PathBuf,
}

impl DecisionFiles {
    /// The decisions files of the project in `project_dir`.
    pub fn new(project_dir: &Path) -> Self {
        Self {
            root: project_dir.to_path_buf(),
        }
    }

    /// The decisions of `domain` as the file holds them now, none when
    /// there is no file yet. Unlike loading the project, it does not check
    /// them against each other.
    pub fn read_set(&self, domain: &str) -> Result<crate::DecisionSet, StoreError> {
        let path = self.root.join(decisions_file(domain));
        Ok(crate::DecisionSet {
            domain: domain.to_string(),
            decisions: Self::read(&path)?,
        })
    }

    /// The text of the decisions file of `domain`, empty when there is
    /// none, to notice when another program changes it.
    pub fn text(&self, domain: &str) -> Result<String, StoreError> {
        let path = self.root.join(decisions_file(domain));
        match fs::read_to_string(&path) {
            Ok(text) => Ok(text),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(String::new()),
            Err(source) => Err(StoreError::Io { path, source }),
        }
    }

    /// Takes the decision about `pair` out of the decisions of `domain`, to
    /// undo it. Returns whether there was one.
    pub fn remove(&mut self, domain: &str, pair: &RecordPair) -> Result<bool, StoreError> {
        let path = self.root.join(decisions_file(domain));
        let mut decisions = Self::read(&path)?;
        let before = decisions.len();
        decisions.retain(|decision| &decision.pair != pair);
        if decisions.len() == before {
            return Ok(false);
        }
        Self::write(&path, &render(domain, &decisions))?;
        Ok(true)
    }

    /// The decisions already in `path`, none when it does not exist yet.
    fn read(path: &Path) -> Result<Vec<Decision>, StoreError> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(source) => {
                return Err(StoreError::Io {
                    path: path.to_path_buf(),
                    source,
                })
            }
        };
        let corrupt = |message: String| StoreError::Corrupt {
            path: path.to_path_buf(),
            message,
        };
        let raw: RawDecisions = serde_saphyr::from_str(&text)
            .map_err(|error| corrupt(error.without_snippet().to_string()))?;
        raw.decisions
            .iter()
            .map(|entry| {
                parse_decision(&entry.value).map_err(|problems| corrupt(problems.join("; ")))
            })
            .collect()
    }

    fn write(path: &Path, text: &str) -> Result<(), StoreError> {
        let io_error = |source| StoreError::Io {
            path: path.to_path_buf(),
            source,
        };
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(io_error)?;
        }
        let temporary = path.with_extension("yaml.tmp");
        fs::write(&temporary, text).map_err(io_error)?;
        fs::rename(&temporary, path).map_err(io_error)
    }
}

impl DecisionLog for DecisionFiles {
    fn append(&mut self, domain: &str, decision: &Decision) -> Result<(), StoreError> {
        let path = self.root.join(decisions_file(domain));
        let mut decisions = Self::read(&path)?;
        decisions.push(decision.clone());
        Self::write(&path, &render(domain, &decisions))
    }
}
