use std::fs;
use std::io::{BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

use fita_core::{MasterRecord, NormalizedRecord, ReviewItem, SourceRecord, Store, StoreError};
use serde::de::DeserializeOwned;
use serde::Serialize;

/// Folder inside a project where [`FileStore`] keeps its data.
pub const STATE_DIR: &str = ".fita";

const SOURCE_RECORDS_FILE: &str = "source_records.json";
const NORMALIZED_RECORDS_FILE: &str = "normalized_records.json";
const MASTER_RECORDS_FILE: &str = "master_records.json";
const REVIEW_ITEMS_FILE: &str = "review_items.json";

/// A store that keeps one JSON file per domain and kind of record under
/// `<project>/.fita/<domain>/`. Use it to run a project locally without a
/// database.
///
/// Files are written to a temporary name and renamed, so a failed write never
/// leaves half a file behind. Domain names must be valid folder names, which
/// project validation already guarantees.
#[derive(Debug, Clone)]
pub struct FileStore {
    root: PathBuf,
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
        self.file(domain, MASTER_RECORDS_FILE).is_file()
    }

    fn file(&self, domain: &str, name: &str) -> PathBuf {
        self.root.join(domain).join(name)
    }

    fn write<T: Serialize>(
        &self,
        domain: &str,
        name: &str,
        records: &[T],
    ) -> Result<(), StoreError> {
        let path = self.file(domain, name);
        let dir = self.root.join(domain);
        fs::create_dir_all(&dir).map_err(|source| StoreError::Io {
            path: dir.clone(),
            source,
        })?;

        let temporary = path.with_extension("json.tmp");
        let io_error = |source| StoreError::Io {
            path: temporary.clone(),
            source,
        };
        let file = fs::File::create(&temporary).map_err(io_error)?;
        let mut writer = BufWriter::new(file);
        serde_json::to_writer_pretty(&mut writer, records).map_err(|error| {
            StoreError::Corrupt {
                path: temporary.clone(),
                message: error.to_string(),
            }
        })?;
        writer.flush().map_err(io_error)?;
        writer
            .into_inner()
            .map_err(|error| io_error(error.into_error()))?
            .sync_all()
            .map_err(io_error)?;

        fs::rename(&temporary, &path).map_err(|source| StoreError::Io { path, source })
    }

    fn read<T: DeserializeOwned>(&self, domain: &str, name: &str) -> Result<Vec<T>, StoreError> {
        let path = self.file(domain, name);
        let file = match fs::File::open(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(source) => return Err(StoreError::Io { path, source }),
        };
        serde_json::from_reader(BufReader::new(file)).map_err(|error| StoreError::Corrupt {
            path,
            message: error.to_string(),
        })
    }
}

impl Store for FileStore {
    fn replace_source_records(
        &mut self,
        domain: &str,
        records: &[SourceRecord],
    ) -> Result<(), StoreError> {
        self.write(domain, SOURCE_RECORDS_FILE, records)
    }

    fn replace_normalized_records(
        &mut self,
        domain: &str,
        records: &[NormalizedRecord],
    ) -> Result<(), StoreError> {
        self.write(domain, NORMALIZED_RECORDS_FILE, records)
    }

    fn replace_master_records(
        &mut self,
        domain: &str,
        records: &[MasterRecord],
    ) -> Result<(), StoreError> {
        self.write(domain, MASTER_RECORDS_FILE, records)
    }

    fn source_records(&self, domain: &str) -> Result<Vec<SourceRecord>, StoreError> {
        self.read(domain, SOURCE_RECORDS_FILE)
    }

    fn normalized_records(&self, domain: &str) -> Result<Vec<NormalizedRecord>, StoreError> {
        self.read(domain, NORMALIZED_RECORDS_FILE)
    }

    fn master_records(&self, domain: &str) -> Result<Vec<MasterRecord>, StoreError> {
        self.read(domain, MASTER_RECORDS_FILE)
    }

    fn replace_review_items(
        &mut self,
        domain: &str,
        items: &[ReviewItem],
    ) -> Result<(), StoreError> {
        self.write(domain, REVIEW_ITEMS_FILE, items)
    }

    fn review_items(&self, domain: &str) -> Result<Vec<ReviewItem>, StoreError> {
        self.read(domain, REVIEW_ITEMS_FILE)
    }
}
