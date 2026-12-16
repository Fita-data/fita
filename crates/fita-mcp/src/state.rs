//! The project and the last run of its domains, as the server holds them:
//! loaded at start, and again when a `state.json` changes.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use fita_config::Project;
use fita_engine::Lookup;
use fita_store::FileStore;

use crate::{McpError, ToolError};

/// When the `state.json` of each domain last changed; `None` when it has
/// none.
type Stamps = BTreeMap<String, Option<SystemTime>>;

/// The loaded project and what was built from it.
pub(crate) struct State {
    dir: PathBuf,
    /// The domains served: all of the project, or those named.
    only: Vec<String>,
    pub project: Arc<Project>,
    pub store: FileStore,
    stamps: Stamps,
    lookups: HashMap<String, Arc<Lookup>>,
}

impl State {
    /// Loads the project in `dir`, serving `only` those domains if any are
    /// named.
    pub fn load(dir: &Path, only: &[String]) -> Result<Self, McpError> {
        let project = fita_config::load(dir)?;
        for domain in only {
            if project.domain(domain).is_none() {
                return Err(McpError::UnknownDomain(domain.clone()));
            }
        }
        let store = FileStore::new(dir);
        let mut state = Self {
            dir: dir.to_path_buf(),
            only: only.to_vec(),
            project: Arc::new(project),
            store,
            stamps: Stamps::new(),
            lookups: HashMap::new(),
        };
        state.stamps = state.stamps();
        Ok(state)
    }

    /// The domains served, in the order of the project.
    pub fn domains(&self) -> Vec<&fita_config::Domain> {
        self.project
            .domains
            .iter()
            .filter(|domain| self.only.is_empty() || self.only.contains(&domain.name))
            .collect()
    }

    fn stamps(&self) -> Stamps {
        self.project
            .domains
            .iter()
            .map(|domain| {
                let path = self.store.root().join(&domain.name).join("state.json");
                let changed = std::fs::metadata(path)
                    .and_then(|meta| meta.modified())
                    .ok();
                (domain.name.clone(), changed)
            })
            .collect()
    }

    /// Loads the project again if a run wrote a `state.json` since. A
    /// project that no longer loads keeps the last one, and says so on
    /// stderr.
    pub fn refresh(&mut self) {
        let now = self.stamps();
        if now == self.stamps {
            return;
        }
        match fita_config::load(&self.dir) {
            Ok(project) => {
                self.project = Arc::new(project);
                self.lookups.clear();
                self.stamps = self.stamps();
                eprintln!("fita mcp: a run changed the project; loaded it again");
            }
            Err(error) => {
                self.stamps = now;
                eprintln!("fita mcp: the project no longer loads, keeping the last one: {error}");
            }
        }
    }

    /// The domain `name`, if it is served.
    pub fn domain(&self, name: &str) -> Result<&fita_config::Domain, ToolError> {
        self.domains()
            .into_iter()
            .find(|domain| domain.name == name)
            .ok_or_else(|| {
                let names: Vec<&str> = self.domains().iter().map(|d| d.name.as_str()).collect();
                ToolError(format!(
                    "unknown domain {name:?}; the domains are: {}",
                    names.join(", ")
                ))
            })
    }

    /// Checks that `domain` is served and has run.
    pub fn ran(&self, domain: &str) -> Result<(), ToolError> {
        self.domain(domain)?;
        if self.store.has_master_records(domain) {
            Ok(())
        } else {
            Err(ToolError(format!(
                "{domain} has not run yet: run `fita run {domain}` in the project first"
            )))
        }
    }

    /// The golden records of the last run of `domain`, indexed.
    pub fn lookup(&mut self, domain: &str) -> Result<Arc<Lookup>, ToolError> {
        self.ran(domain)?;
        if let Some(found) = self.lookups.get(domain) {
            return Ok(Arc::clone(found));
        }
        let lookup = Lookup::load(&self.project, domain, &self.store)
            .map_err(|error| ToolError(error.to_string()))?;
        let lookup = Arc::new(lookup);
        self.lookups.insert(domain.to_string(), Arc::clone(&lookup));
        Ok(lookup)
    }
}
