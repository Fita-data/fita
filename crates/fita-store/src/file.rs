use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use fita_core::{
    BlockedPair, IdHistory, MasterRecord, NormalizedRecord, ReviewItem, RunEnd, RunWriter,
    SourceRecord, Store, StoreError, StoredLink,
};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::legacy;
use crate::lines::{
    self, BlockedLine, LineFile, LinkLine, NormalizedLine, OwnedNormalizedLine, OwnedSourceLine,
    SourceLine,
};

/// Folder inside a project where [`FileStore`] keeps its data.
pub const STATE_DIR: &str = ".fita";

/// The format [`FileStore`] writes.
pub const FORMAT_VERSION: u32 = 2;

const STATE_FILE: &str = "state.json";
const SUMMARY_FILE: &str = "summary.json";
const SOURCE_RECORDS_FILE: &str = "source_records.jsonl.zst";
const NORMALIZED_RECORDS_FILE: &str = "normalized_records.jsonl.zst";
const MASTER_RECORDS_FILE: &str = "master_records.jsonl.zst";
const REVIEW_ITEMS_FILE: &str = "review_items.jsonl";
const IDS_FILE: &str = "ids.jsonl";
const LINKS_FILE: &str = "links.jsonl.zst";
const BLOCKED_FILE: &str = "blocked.jsonl.zst";

/// Folders of a write in progress start with this.
const TEMPORARY_PREFIX: &str = ".tmp-";

/// How often a rename is tried when the file is in use, as an antivirus on
/// Windows may hold a file it has just seen being written.
const RENAME_ATTEMPTS: u32 = 10;

/// What `state.json` says about the last run of a domain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateInfo {
    /// Format of the files, [`FORMAT_VERSION`] for those this version writes.
    pub format_version: u32,
    /// Version of Fita that wrote them.
    pub fita_version: String,
    /// Number of the run, counting from 1 in this project.
    pub run: u64,
    /// When the run was written.
    pub at: Timestamp,
    /// Hash of the project files the run used.
    pub config_hash: String,
    /// How many records of each kind were written.
    pub counts: BTreeMap<String, u64>,
}

/// A store that keeps the state of each domain under
/// `<project>/.fita/<domain>/`, so a project can run locally without a
/// database.
///
/// Records are JSON Lines compressed with zstd and are read and written as a
/// stream. A run is written all at once: every file goes to
/// `.fita/<domain>/.tmp-<run>/` first and is then renamed into place, with
/// `state.json` last, so the files a reader sees always belong to one run.
/// The state of Fita before 0.1 is still read, and removed once a run has
/// written the new one. Domain names must be valid folder names, which
/// project validation already guarantees.
#[derive(Debug, Clone)]
pub struct FileStore {
    root: PathBuf,
}

/// How the state of a domain is kept.
enum Format {
    Current,
    Legacy,
}

impl FileStore {
    /// Opens the store of the project in `project_dir`. Nothing is created
    /// until the first write.
    pub fn new(project_dir: &Path) -> Self {
        Self {
            root: project_dir.join(STATE_DIR),
        }
    }

    /// Folder where the data is kept.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Returns true if golden records of `domain` have been written, even if
    /// there were none. Use it to tell "never run" apart from "ran empty".
    pub fn has_master_records(&self, domain: &str) -> bool {
        match self.format(domain) {
            Format::Current => self.file(domain, MASTER_RECORDS_FILE).is_file(),
            Format::Legacy => self.file(domain, legacy::MASTER_RECORDS).is_file(),
        }
    }

    /// What `state.json` says about the last run of `domain`, or `None` when
    /// it has not run with this version of Fita.
    pub fn state(&self, domain: &str) -> Result<Option<StateInfo>, StoreError> {
        let path = self.file(domain, STATE_FILE);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(source) => return Err(StoreError::Io { path, source }),
        };
        serde_json::from_str(&text)
            .map(Some)
            .map_err(|error| StoreError::Corrupt {
                path,
                message: error.to_string(),
            })
    }

    /// The summary of the last run of `domain`, as JSON, if it was kept.
    pub fn summary(&self, domain: &str) -> Result<Option<String>, StoreError> {
        let path = self.file(domain, SUMMARY_FILE);
        match fs::read_to_string(&path) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(source) => Err(StoreError::Io { path, source }),
        }
    }

    fn dir(&self, domain: &str) -> PathBuf {
        self.root.join(domain)
    }

    fn file(&self, domain: &str, name: &str) -> PathBuf {
        self.dir(domain).join(name)
    }

    /// The current format when there is a `state.json`, which older
    /// versions did not write; else the old one, which also covers a domain
    /// that never ran.
    fn format(&self, domain: &str) -> Format {
        if self.file(domain, STATE_FILE).is_file() {
            Format::Current
        } else {
            Format::Legacy
        }
    }

    fn create_dir(path: &Path) -> Result<(), StoreError> {
        fs::create_dir_all(path).map_err(|source| StoreError::Io {
            path: path.to_path_buf(),
            source,
        })
    }

    /// Writes one kind of record on its own, through a temporary file, and
    /// a `state.json` if there is none yet.
    fn write_one<T: Serialize>(
        &self,
        domain: &str,
        name: &str,
        items: impl IntoIterator<Item = T>,
    ) -> Result<(), StoreError> {
        let dir = self.dir(domain);
        Self::create_dir(&dir)?;
        let temporary = dir.join(format!("{TEMPORARY_PREFIX}{name}"));
        lines::write(&temporary, name.ends_with(".zst"), items)?;
        rename(&temporary, &dir.join(name))?;
        if !self.file(domain, STATE_FILE).is_file() {
            write_json(&dir, STATE_FILE, &new_state(0, ""))?;
        }
        Ok(())
    }

    fn read_current<T, L>(&self, domain: &str, name: &str) -> Result<Vec<T>, StoreError>
    where
        L: serde::de::DeserializeOwned + Into<T>,
    {
        let path = self.file(domain, name);
        let items: Vec<L> = lines::read(&path, name.ends_with(".zst"))?;
        Ok(items.into_iter().map(Into::into).collect())
    }

    /// Removes the folders of writes that never finished.
    fn remove_unfinished(dir: &Path) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let unfinished = entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with(TEMPORARY_PREFIX));
            if unfinished {
                let path = entry.path();
                // Best effort: a leftover is harmless and is tried again next
                // time.
                let _ = if path.is_dir() {
                    fs::remove_dir_all(&path)
                } else {
                    fs::remove_file(&path)
                };
            }
        }
    }
}

impl Store for FileStore {
    fn replace_source_records(
        &mut self,
        domain: &str,
        records: &[SourceRecord],
    ) -> Result<(), StoreError> {
        self.write_one(
            domain,
            SOURCE_RECORDS_FILE,
            records.iter().map(SourceLine::from),
        )
    }

    fn replace_normalized_records(
        &mut self,
        domain: &str,
        records: &[NormalizedRecord],
    ) -> Result<(), StoreError> {
        self.write_one(
            domain,
            NORMALIZED_RECORDS_FILE,
            records.iter().map(NormalizedLine::from),
        )
    }

    fn replace_master_records(
        &mut self,
        domain: &str,
        records: &[MasterRecord],
    ) -> Result<(), StoreError> {
        self.write_one(domain, MASTER_RECORDS_FILE, records)
    }

    fn source_records(&self, domain: &str) -> Result<Vec<SourceRecord>, StoreError> {
        match self.format(domain) {
            Format::Current => self.read_current::<_, OwnedSourceLine>(domain, SOURCE_RECORDS_FILE),
            Format::Legacy => legacy::read(&self.dir(domain), legacy::SOURCE_RECORDS),
        }
    }

    fn normalized_records(&self, domain: &str) -> Result<Vec<NormalizedRecord>, StoreError> {
        match self.format(domain) {
            Format::Current => {
                self.read_current::<_, OwnedNormalizedLine>(domain, NORMALIZED_RECORDS_FILE)
            }
            Format::Legacy => legacy::read(&self.dir(domain), legacy::NORMALIZED_RECORDS),
        }
    }

    fn master_records(&self, domain: &str) -> Result<Vec<MasterRecord>, StoreError> {
        match self.format(domain) {
            Format::Current => self.read_current::<_, MasterRecord>(domain, MASTER_RECORDS_FILE),
            Format::Legacy => legacy::read(&self.dir(domain), legacy::MASTER_RECORDS),
        }
    }

    fn replace_review_items(
        &mut self,
        domain: &str,
        items: &[ReviewItem],
    ) -> Result<(), StoreError> {
        self.write_one(domain, REVIEW_ITEMS_FILE, items)
    }

    fn review_items(&self, domain: &str) -> Result<Vec<ReviewItem>, StoreError> {
        match self.format(domain) {
            Format::Current => self.read_current::<_, ReviewItem>(domain, REVIEW_ITEMS_FILE),
            Format::Legacy => legacy::read(&self.dir(domain), legacy::REVIEW_ITEMS),
        }
    }

    fn id_history(&self, domain: &str) -> Result<Option<IdHistory>, StoreError> {
        lines::read_ids(&self.file(domain, IDS_FILE))
    }

    fn replace_id_history(&mut self, domain: &str, ids: &IdHistory) -> Result<(), StoreError> {
        let dir = self.dir(domain);
        Self::create_dir(&dir)?;
        let temporary = dir.join(format!("{TEMPORARY_PREFIX}{IDS_FILE}"));
        lines::write_ids(&temporary, ids)?;
        rename(&temporary, &dir.join(IDS_FILE))
    }

    fn links(&self, domain: &str) -> Result<Vec<StoredLink>, StoreError> {
        lines::read_converted::<LinkLine, _>(&self.file(domain, LINKS_FILE), true)
    }

    fn blocked(&self, domain: &str) -> Result<Vec<BlockedPair>, StoreError> {
        lines::read_converted::<BlockedLine, _>(&self.file(domain, BLOCKED_FILE), true)
    }

    /// The run in `state.json`, or the last run of the id history if that
    /// is later.
    fn last_run(&self, domain: &str) -> Result<u64, StoreError> {
        let state = self.state(domain)?.map_or(0, |state| state.run);
        let ids = lines::last_run_in_ids(&self.file(domain, IDS_FILE))?;
        Ok(state.max(ids))
    }

    /// Writes every file of the run in `.fita/<domain>/.tmp-<run>/`, as
    /// the records come; [`RunWriter::commit`] then renames them into place.
    fn begin_run<'s>(
        &'s mut self,
        domain: &str,
        run: u64,
    ) -> Result<Box<dyn RunWriter + 's>, StoreError> {
        let dir = self.dir(domain);
        Self::create_dir(&dir)?;
        Self::remove_unfinished(&dir);
        let temporary = dir.join(format!("{TEMPORARY_PREFIX}{run}"));
        Self::create_dir(&temporary)?;
        Ok(Box::new(FileRunWriter {
            source_records: LineFile::create(&temporary.join(SOURCE_RECORDS_FILE), true)?,
            normalized_records: LineFile::create(&temporary.join(NORMALIZED_RECORDS_FILE), true)?,
            master_records: LineFile::create(&temporary.join(MASTER_RECORDS_FILE), true)?,
            counts: [0; 3],
            dir,
            temporary,
            run,
        }))
    }
}

/// A run of a [`FileStore`] being written in its temporary folder.
struct FileRunWriter {
    dir: PathBuf,
    temporary: PathBuf,
    run: u64,
    source_records: LineFile,
    normalized_records: LineFile,
    master_records: LineFile,
    /// Source, normalized and golden records written so far.
    counts: [u64; 3],
}

impl RunWriter for FileRunWriter {
    fn source_records(&mut self, records: &[SourceRecord]) -> Result<(), StoreError> {
        self.counts[0] += records.len() as u64;
        self.source_records
            .append(records.iter().map(SourceLine::from))
    }

    fn normalized_records(&mut self, records: &[NormalizedRecord]) -> Result<(), StoreError> {
        self.counts[1] += records.len() as u64;
        self.normalized_records
            .append(records.iter().map(NormalizedLine::from))
    }

    fn master_records(&mut self, records: &[MasterRecord]) -> Result<(), StoreError> {
        self.counts[2] += records.len() as u64;
        self.master_records.append(records)
    }

    /// Finishes every file, then renames them into place one by one,
    /// `state.json` last. Renaming a whole folder over a full one is not
    /// possible on every system, and one by one lets a rename that an
    /// antivirus blocks on Windows be tried again. The state of older
    /// versions is removed at the end.
    fn commit(self: Box<Self>, end: &RunEnd<'_>) -> Result<(), StoreError> {
        let FileRunWriter {
            dir,
            temporary,
            run,
            source_records,
            normalized_records,
            master_records,
            counts,
        } = *self;
        source_records.finish()?;
        normalized_records.finish()?;
        master_records.finish()?;

        let mut state = new_state(run, end.config_hash);
        state.counts = BTreeMap::from([
            ("source_records".to_string(), counts[0]),
            ("normalized_records".to_string(), counts[1]),
            ("master_records".to_string(), counts[2]),
            ("review_items".to_string(), end.review_items.len() as u64),
        ]);
        let in_temporary = |name: &str| temporary.join(name);
        lines::write(&in_temporary(REVIEW_ITEMS_FILE), false, end.review_items)?;
        lines::write_ids(&in_temporary(IDS_FILE), end.ids)?;
        lines::write(
            &in_temporary(LINKS_FILE),
            true,
            end.links.iter().map(LinkLine::from),
        )?;
        lines::write(
            &in_temporary(BLOCKED_FILE),
            true,
            end.blocked.iter().map(BlockedLine::from),
        )?;
        let mut files = vec![
            LINKS_FILE,
            BLOCKED_FILE,
            SOURCE_RECORDS_FILE,
            NORMALIZED_RECORDS_FILE,
            MASTER_RECORDS_FILE,
            REVIEW_ITEMS_FILE,
            IDS_FILE,
        ];
        if let Some(summary) = end.summary {
            write_text(&in_temporary(SUMMARY_FILE), summary)?;
            files.push(SUMMARY_FILE);
        }
        write_json(&temporary, STATE_FILE, &state)?;
        files.push(STATE_FILE);

        for name in files {
            rename(&in_temporary(name), &dir.join(name))?;
        }
        if end.summary.is_none() {
            remove_if_present(&dir.join(SUMMARY_FILE))?;
        }
        fs::remove_dir(&temporary).map_err(|source| StoreError::Io {
            path: temporary.clone(),
            source,
        })?;
        for old in legacy::existing(&dir) {
            remove_if_present(&old)?;
        }
        Ok(())
    }
}

/// A `state.json` for run number `run`, written now.
fn new_state(run: u64, config_hash: &str) -> StateInfo {
    StateInfo {
        format_version: FORMAT_VERSION,
        fita_version: env!("CARGO_PKG_VERSION").to_string(),
        run,
        at: Timestamp::now(),
        config_hash: config_hash.to_string(),
        counts: BTreeMap::new(),
    }
}

/// Renames `from` to `to`, replacing it, and tries again for a while when
/// the file is in use.
fn rename(from: &Path, to: &Path) -> Result<(), StoreError> {
    let mut attempt = 0;
    loop {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(error)
                if error.kind() == std::io::ErrorKind::PermissionDenied
                    && attempt + 1 < RENAME_ATTEMPTS =>
            {
                attempt += 1;
                thread::sleep(Duration::from_millis(50 * u64::from(attempt)));
            }
            Err(source) => {
                return Err(StoreError::Io {
                    path: to.to_path_buf(),
                    source,
                })
            }
        }
    }
}

fn remove_if_present(path: &Path) -> Result<(), StoreError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(StoreError::Io {
            path: path.to_path_buf(),
            source,
        }),
    }
}

fn write_text(path: &Path, text: &str) -> Result<(), StoreError> {
    fs::write(path, text).map_err(|source| StoreError::Io {
        path: path.to_path_buf(),
        source,
    })
}

/// Writes `value` as pretty JSON to `dir/name` through a temporary file.
fn write_json<T: Serialize>(dir: &Path, name: &str, value: &T) -> Result<(), StoreError> {
    let path = dir.join(name);
    let mut text = serde_json::to_string_pretty(value).map_err(|error| StoreError::Corrupt {
        path: path.clone(),
        message: error.to_string(),
    })?;
    text.push('\n');
    let temporary = dir.join(format!("{TEMPORARY_PREFIX}{name}"));
    write_text(&temporary, &text)?;
    rename(&temporary, &path)
}
