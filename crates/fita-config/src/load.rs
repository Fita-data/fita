//! Reading project files and turning them into validated types.
//!
//! [`load`] reads the files in order, each kind of file in its own module
//! (`domains`, `sources`, `packs`, `rules`, `survivorship`, `decisions`), all
//! reporting to the same [`Loader`], which collects every issue found.

use std::fs;
use std::path::{Path, PathBuf};

use fita_normalize::PackSet;
use serde::de::DeserializeOwned;

use crate::entries::Place;
use crate::model::Project;
use crate::packs::pack_functions;
use crate::raw::RawSettings;
use crate::{Issue, LoadError};

pub(crate) const SETTINGS_FILE: &str = "fita.yaml";

/// Largest group of records sharing a rule's key compared pair by pair,
/// when `fita.yaml` does not set `max_block_size`.
pub const DEFAULT_MAX_BLOCK_SIZE: usize = 5_000;

/// What the YAML parser says about a quoted text followed by more text, as
/// `'HOSPITAL')` in `[contains(name, 'HOSPITAL')]`. If its wording changes,
/// the hint below is no longer added, and a test says so.
const QUOTE_INSIDE_FLOW_LIST: &str = "invalid trailing content after";

/// How to fix a condition with quotes inside a `[...]` list.
const QUOTE_HINT: &str = "; inside [...] a quote can only wrap a whole entry, so write a condition with quotes on its own \"- \" line, or leave the text unquoted, as in contains(name, HOSPITAL)";
const DOMAINS_DIR: &str = "domains";
const SOURCES_DIR: &str = "sources";
const RULES_DIR: &str = "rules";
const DECISIONS_DIR: &str = crate::decisions::DECISIONS_DIR;

/// Loads and validates the project in `root`.
///
/// Returns every error found, not only the first one. Valid files that use
/// features not supported yet load fine and leave a warning in
/// [`Project::warnings`].
pub fn load(root: &Path) -> Result<Project, LoadError> {
    if !root.join(SETTINGS_FILE).is_file() {
        return Err(LoadError::NotAProject(root.to_path_buf()));
    }
    let mut loader = Loader {
        root,
        errors: Vec::new(),
        warnings: Vec::new(),
        case_sensitive: false,
        countries: crate::Countries::default(),
    };

    let settings = loader.load_settings();
    let name = settings.as_ref().map(|settings| settings.name.clone());
    let max_block_size = settings
        .as_ref()
        .and_then(|settings| settings.max_block_size)
        .map_or(DEFAULT_MAX_BLOCK_SIZE, |size| size as usize);
    loader.case_sensitive = settings
        .as_ref()
        .is_some_and(|settings| settings.case_sensitive);
    // Without fita.yaml the packs of the project are unknown: its error is
    // reported, and nothing is judged by packs it may not have listed.
    let errors_before_packs = loader.errors.len();
    let packs = match settings {
        Some(settings) => loader.load_packs(settings.packs),
        None => Vec::new(),
    };
    let packs_loaded = name.is_some() && loader.errors.len() == errors_before_packs;
    for bundled in crate::packs::bundled().into_iter().flatten() {
        loader.countries.add_names(&bundled);
    }
    // Errors in the packs are already reported; then kinds are not checked.
    let pack_set = PackSet::new(&packs, &pack_functions())
        .ok()
        .filter(|_| name.is_some());
    let domains = loader.load_domains(pack_set.as_ref());
    let sources = loader.load_sources(&domains, &packs);
    if let Some(pack_set) = &pack_set {
        loader.check_claimless(pack_set, &sources);
    }
    // A pack that failed to load is left out, so rules are not judged by the
    // validators that remain: that would blame them for the pack error.
    let rule_packs = pack_set.as_ref().filter(|_| packs_loaded);
    let rules = loader.load_rules(&domains, &sources, rule_packs);
    let decisions = loader.load_decisions(&domains, &sources);

    // Read like the files: by file, then line and column. Issues about a
    // whole file come first; the sort is stable, so ties keep their order.
    sort_by_place(&mut loader.errors);
    sort_by_place(&mut loader.warnings);
    if !loader.errors.is_empty() {
        return Err(LoadError::Invalid {
            errors: loader.errors,
            warnings: loader.warnings,
        });
    }
    Ok(Project {
        root: root.to_path_buf(),
        name: name.unwrap_or_default(),
        domains,
        sources,
        rules,
        decisions,
        packs,
        countries: loader.countries,
        warnings: loader.warnings,
        config_hash: crate::hash::config_hash(root),
        max_block_size,
    })
}

struct Loader<'a> {
    root: &'a Path,
    errors: Vec<Issue>,
    warnings: Vec<Issue>,
    /// The project's choice for attributes that do not set `case_sensitive`.
    case_sensitive: bool,
    /// The countries of the packs loaded so far.
    countries: crate::Countries,
}

impl Loader<'_> {
    fn error(&mut self, path: &Path, message: impl Into<String>) {
        self.errors.push(Issue::new(path, message));
    }

    fn warning(&mut self, path: &Path, message: impl Into<String>) {
        self.warnings
            .push(Issue::new(path, message).with_code("config_warning"));
    }

    /// A warning with its own code.
    fn warning_coded(&mut self, path: &Path, code: &'static str, message: impl Into<String>) {
        self.warnings
            .push(Issue::new(path, message).with_code(code));
    }

    /// The warning for a documented `key` that 0.1 accepts and ignores.
    fn unsupported(&mut self, path: &Path, key: &str) {
        self.warning_coded(path, "unsupported_key", crate::unsupported(key));
    }

    /// An error at `place` in the file, or about the whole file without one.
    fn error_at(&mut self, path: &Path, place: Option<Place>, message: impl Into<String>) {
        self.errors.push(issue_at(path, place, message));
    }

    /// A warning at `place` in the file, or about the whole file without one.
    fn warning_at(&mut self, path: &Path, place: Option<Place>, message: impl Into<String>) {
        self.warnings
            .push(issue_at(path, place, message).with_code("config_warning"));
    }

    /// Reads and parses one YAML file. `path` is relative to the project.
    /// Returns the text of the file too.
    fn read_yaml<T: DeserializeOwned>(&mut self, path: &Path) -> Option<(String, T)> {
        let text = match fs::read_to_string(self.root.join(path)) {
            Ok(text) => text,
            Err(error) => {
                self.error(path, format!("cannot read file: {error}"));
                return None;
            }
        };
        match serde_saphyr::from_str(&text) {
            Ok(value) => Some((text, value)),
            Err(error) => {
                // Keep each issue on one line: no source snippet. The place
                // goes before the message, as for every other issue.
                let mut message = error.without_snippet().to_string();
                let place = error.location().and_then(|location| {
                    let line = usize::try_from(location.line()).ok()?;
                    let column = usize::try_from(location.column()).ok()?;
                    (line > 0).then_some((line, column))
                });
                if let Some((line, column)) = place {
                    message = message.replace(&format!(" at line {line}, column {column}"), "");
                }
                let hint = if message.contains(QUOTE_INSIDE_FLOW_LIST) {
                    QUOTE_HINT
                } else {
                    ""
                };
                let code = if message.contains("unknown field") {
                    "unknown_key"
                } else {
                    "invalid_yaml"
                };
                self.errors.push(
                    Issue::at(
                        path,
                        place.map(|(line, _)| line),
                        place.map(|(_, column)| column),
                        format!("invalid YAML: {message}{hint}"),
                    )
                    .with_code(code),
                );
                None
            }
        }
    }

    /// Reads every `.yaml` or `.yml` file of a project folder, sorted by
    /// path, with its text. A missing folder counts as empty.
    fn read_folder<T: DeserializeOwned>(&mut self, folder: &str) -> Vec<(PathBuf, String, T)> {
        let dir = self.root.join(folder);
        if !dir.exists() {
            return Vec::new();
        }
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(error) => {
                self.error(Path::new(folder), format!("cannot read folder: {error}"));
                return Vec::new();
            }
        };
        let mut paths = Vec::new();
        for entry in entries {
            match entry {
                Ok(entry) if is_yaml(&entry.path()) => {
                    paths.push(Path::new(folder).join(entry.file_name()))
                }
                Ok(_) => {}
                Err(error) => self.error(Path::new(folder), format!("cannot read folder: {error}")),
            }
        }
        paths.sort();

        let mut files = Vec::new();
        for path in paths {
            if let Some((text, value)) = self.read_yaml(&path) {
                files.push((path, text, value));
            }
        }
        files
    }

    fn load_settings(&mut self) -> Option<RawSettings> {
        let path = Path::new(SETTINGS_FILE);
        let (_, settings): (String, RawSettings) = self.read_yaml(path)?;
        if settings.name.trim().is_empty() {
            self.error(path, "name must not be empty");
        }
        if settings.working_store.is_some() {
            self.unsupported(path, "working_store");
        }
        if settings.max_block_size.is_some_and(|size| size < 2) {
            self.error(
                path,
                "max_block_size must be 2 or more: a group is compared pair by pair",
            );
        }
        Some(settings)
    }
}

fn sort_by_place(issues: &mut [Issue]) {
    issues.sort_by(|a, b| (&a.path, a.line, a.column).cmp(&(&b.path, b.line, b.column)));
}

fn issue_at(path: &Path, place: Option<Place>, message: impl Into<String>) -> Issue {
    Issue::at(
        path,
        place.map(|place| place.line),
        place.and_then(|place| place.column),
        message,
    )
}

fn is_yaml(path: &Path) -> bool {
    path.is_file()
        && matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("yaml" | "yml")
        )
}

mod decisions;
mod domains;
mod entries;
mod packs;
mod rule_checks;
mod rules;
mod sources;
mod survivorship;
