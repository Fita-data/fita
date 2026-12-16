//! One JSON value per line, compressed with zstd or not, read and written
//! as a stream so no file is ever held whole in memory.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use fita_core::{
    BlockedBy, BlockedPair, IdEntry, IdHistory, IdStatus, LinkKind, MasterId, NormalizedRecord,
    PairId, RecordKey, RunMark, SourceRecord, StoreError, StoredLink,
};
use jiff::Timestamp;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// zstd level: fast, and still small.
const LEVEL: i32 = 3;

/// Bytes handed to zstd at a time.
const BLOCK: usize = 1 << 17;

/// A source record as one line: `{"s":"billing","id":"1","v":{…}}`.
#[derive(Serialize)]
pub(crate) struct SourceLine<'a> {
    s: &'a str,
    id: &'a str,
    v: &'a BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    m: Option<&'a Timestamp>,
}

impl<'a> From<&'a SourceRecord> for SourceLine<'a> {
    fn from(record: &'a SourceRecord) -> Self {
        Self {
            s: &record.key.source,
            id: &record.key.id,
            v: &record.values,
            m: record.modified_at.as_ref(),
        }
    }
}

#[derive(Deserialize)]
pub(crate) struct OwnedSourceLine {
    s: String,
    id: String,
    v: BTreeMap<String, String>,
    #[serde(default)]
    m: Option<Timestamp>,
}

impl From<OwnedSourceLine> for SourceRecord {
    fn from(line: OwnedSourceLine) -> Self {
        Self {
            key: RecordKey::new(line.s, line.id),
            values: line.v,
            modified_at: line.m,
        }
    }
}

/// A normalized record as one line, with `ok` listing its valid values.
#[derive(Serialize)]
pub(crate) struct NormalizedLine<'a> {
    s: &'a str,
    id: &'a str,
    v: &'a BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    m: Option<&'a Timestamp>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    ok: &'a BTreeSet<String>,
}

impl<'a> From<&'a NormalizedRecord> for NormalizedLine<'a> {
    fn from(record: &'a NormalizedRecord) -> Self {
        Self {
            s: &record.key.source,
            id: &record.key.id,
            v: &record.values,
            m: record.modified_at.as_ref(),
            ok: &record.valid,
        }
    }
}

#[derive(Deserialize)]
pub(crate) struct OwnedNormalizedLine {
    s: String,
    id: String,
    v: BTreeMap<String, String>,
    #[serde(default)]
    m: Option<Timestamp>,
    #[serde(default)]
    ok: BTreeSet<String>,
}

impl From<OwnedNormalizedLine> for NormalizedRecord {
    fn from(line: OwnedNormalizedLine) -> Self {
        Self {
            key: RecordKey::new(line.s, line.id),
            values: line.v,
            modified_at: line.m,
            valid: line.ok,
        }
    }
}

/// A link as one line, with record keys as `source/id`.
#[derive(Serialize, Deserialize)]
pub(crate) struct LinkLine {
    left: String,
    right: String,
    rule: String,
    confidence: f64,
    kind: LinkKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    decision_id: Option<PairId>,
}

impl From<&StoredLink> for LinkLine {
    fn from(link: &StoredLink) -> Self {
        Self {
            left: link.left.to_string(),
            right: link.right.to_string(),
            rule: link.rule.clone(),
            confidence: link.confidence,
            kind: link.kind,
            decision_id: link.decision_id,
        }
    }
}

impl TryFrom<LinkLine> for StoredLink {
    type Error = String;

    fn try_from(line: LinkLine) -> Result<Self, Self::Error> {
        Ok(Self {
            left: line.left.parse().map_err(|error| format!("{error}"))?,
            right: line.right.parse().map_err(|error| format!("{error}"))?,
            rule: line.rule,
            confidence: line.confidence,
            kind: line.kind,
            decision_id: line.decision_id,
        })
    }
}

/// A blocked pair as one line, with record keys as `source/id`.
#[derive(Serialize, Deserialize)]
pub(crate) struct BlockedLine {
    left: String,
    right: String,
    rule: String,
    by: BlockedBy,
    name: String,
}

impl From<&BlockedPair> for BlockedLine {
    fn from(pair: &BlockedPair) -> Self {
        Self {
            left: pair.left.to_string(),
            right: pair.right.to_string(),
            rule: pair.rule.clone(),
            by: pair.by,
            name: pair.name.clone(),
        }
    }
}

impl TryFrom<BlockedLine> for BlockedPair {
    type Error = String;

    fn try_from(line: BlockedLine) -> Result<Self, Self::Error> {
        Ok(Self {
            left: line.left.parse().map_err(|error| format!("{error}"))?,
            right: line.right.parse().map_err(|error| format!("{error}"))?,
            rule: line.rule,
            by: line.by,
            name: line.name,
        })
    }
}

/// Reads every line of `path` as an `L` and converts it to a `T`.
pub(crate) fn read_converted<L, T>(path: &Path, compressed: bool) -> Result<Vec<T>, StoreError>
where
    L: DeserializeOwned + TryInto<T, Error = String>,
{
    read::<L>(path, compressed)?
        .into_iter()
        .map(|line| {
            line.try_into().map_err(|message| StoreError::Corrupt {
                path: path.to_path_buf(),
                message,
            })
        })
        .collect()
}

/// The first line of `ids.jsonl`: the history without its ids.
#[derive(Serialize, Deserialize)]
struct IdsHeader {
    format_version: u32,
    next_sequence: u64,
    runs: Vec<RunMark>,
}

/// Version of the `ids.jsonl` format.
const IDS_FORMAT_VERSION: u32 = 1;

/// One id of `ids.jsonl`, with its members as `source/id`.
#[derive(Serialize, Deserialize)]
struct IdLine {
    id: MasterId,
    members: Vec<String>,
    created_run: u64,
    /// Members that joined after `created_run`, as `source/id`, with the
    /// run they joined in.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    joined: BTreeMap<String, u64>,
    status: IdStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    redirect_to: Option<MasterId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    retired_run: Option<u64>,
}

/// A line of `ids.jsonl`: the header first, then the ids.
#[derive(Serialize)]
#[serde(untagged)]
enum IdsLine {
    Header(IdsHeader),
    Id(IdLine),
}

/// Writes `history` to `path`: a header line, then one line per id.
pub(crate) fn write_ids(path: &Path, history: &IdHistory) -> Result<(), StoreError> {
    let header = IdsLine::Header(IdsHeader {
        format_version: IDS_FORMAT_VERSION,
        next_sequence: history.next_sequence,
        runs: history.runs.clone(),
    });
    let lines = history.masters.iter().map(|(id, entry)| {
        IdsLine::Id(IdLine {
            id: id.clone(),
            members: entry.members.iter().map(ToString::to_string).collect(),
            created_run: entry.created_run,
            joined: entry
                .joined
                .iter()
                .map(|(key, run)| (key.to_string(), *run))
                .collect(),
            status: entry.status,
            redirect_to: entry.redirect_to.clone(),
            retired_run: entry.retired_run,
        })
    });
    write(path, false, std::iter::once(header).chain(lines))
}

/// The number of the last run in the history written by [`write_ids`],
/// reading only its header line; 0 if there is no file.
pub(crate) fn last_run_in_ids(path: &Path) -> Result<u64, StoreError> {
    let Some(reader) = open(path, false)? else {
        return Ok(0);
    };
    let corrupt = |message: String| StoreError::Corrupt {
        path: path.to_path_buf(),
        message,
    };
    let mut stream = serde_json::Deserializer::from_reader(reader).into_iter::<IdsHeader>();
    match stream.next() {
        Some(header) => {
            let header = header.map_err(|error| corrupt(format!("header: {error}")))?;
            Ok(header.runs.last().map_or(0, |mark| mark.run))
        }
        None => Ok(0),
    }
}

/// Reads the history written by [`write_ids`], `None` if there is no file.
/// Each line goes straight to its type, without an intermediate value.
pub(crate) fn read_ids(path: &Path) -> Result<Option<IdHistory>, StoreError> {
    let Some(reader) = open(path, false)? else {
        return Ok(None);
    };
    let corrupt = |message: String| StoreError::Corrupt {
        path: path.to_path_buf(),
        message,
    };
    let mut reader = BufReader::new(reader);
    let mut first = String::new();
    reader
        .read_line(&mut first)
        .map_err(|source| StoreError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    if first.trim().is_empty() {
        return Err(corrupt("the header line is missing".to_string()));
    }
    let header: IdsHeader =
        serde_json::from_str(&first).map_err(|error| corrupt(format!("header: {error}")))?;
    if header.format_version > IDS_FORMAT_VERSION {
        return Err(corrupt(format!(
            "format version {} is newer than this version of Fita reads",
            header.format_version
        )));
    }
    let mut history = IdHistory {
        next_sequence: header.next_sequence,
        masters: Default::default(),
        runs: header.runs,
    };
    for line in serde_json::Deserializer::from_reader(reader).into_iter::<IdLine>() {
        let line = line.map_err(|error| corrupt(error.to_string()))?;
        let members = line
            .members
            .iter()
            .map(|key| key.parse::<RecordKey>())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| corrupt(error.to_string()))?;
        let joined = line
            .joined
            .iter()
            .map(|(key, run)| key.parse::<RecordKey>().map(|key| (key, *run)))
            .collect::<Result<BTreeMap<_, _>, _>>()
            .map_err(|error| corrupt(error.to_string()))?;
        history.masters.insert(
            line.id,
            IdEntry {
                members,
                created_run: line.created_run,
                joined,
                status: line.status,
                redirect_to: line.redirect_to,
                retired_run: line.retired_run,
            },
        );
    }
    Ok(Some(history))
}

/// A file of lines being written, compressed or not. Lines can be added in
/// several goes; [`LineFile::finish`] flushes it to disk.
pub(crate) struct LineFile {
    path: PathBuf,
    sink: Sink,
}

enum Sink {
    Plain(BufWriter<fs::File>),
    // serde writes a few bytes at a time; zstd is much faster fed in large
    // blocks, hence the buffer in front of it.
    Zstd(BufWriter<zstd::stream::write::Encoder<'static, BufWriter<fs::File>>>),
}

impl LineFile {
    /// Creates `path`, compressed with zstd if `compress`.
    pub(crate) fn create(path: &Path, compress: bool) -> Result<Self, StoreError> {
        let io = |source| StoreError::Io {
            path: path.to_path_buf(),
            source,
        };
        let file = BufWriter::new(fs::File::create(path).map_err(io)?);
        let sink = if compress {
            let encoder = zstd::stream::write::Encoder::new(file, LEVEL).map_err(io)?;
            Sink::Zstd(BufWriter::with_capacity(BLOCK, encoder))
        } else {
            Sink::Plain(file)
        };
        Ok(Self {
            path: path.to_path_buf(),
            sink,
        })
    }

    /// Adds one line per item.
    pub(crate) fn append<T: Serialize>(
        &mut self,
        items: impl IntoIterator<Item = T>,
    ) -> Result<(), StoreError> {
        match &mut self.sink {
            Sink::Plain(writer) => write_lines(writer, &self.path, items),
            Sink::Zstd(writer) => write_lines(writer, &self.path, items),
        }
    }

    /// Ends the file and flushes it to disk.
    pub(crate) fn finish(self) -> Result<(), StoreError> {
        let io = |source| StoreError::Io {
            path: self.path.clone(),
            source,
        };
        let file = match self.sink {
            Sink::Plain(file) => file,
            Sink::Zstd(buffered) => {
                let encoder = buffered
                    .into_inner()
                    .map_err(|error| io(error.into_error()))?;
                encoder.finish().map_err(io)?
            }
        };
        file.into_inner()
            .map_err(|error| io(error.into_error()))?
            .sync_all()
            .map_err(io)
    }
}

/// Writes `items` to `path`, one JSON value per line, compressed if
/// `compress`. The file is flushed to disk before returning.
pub(crate) fn write<T: Serialize>(
    path: &Path,
    compress: bool,
    items: impl IntoIterator<Item = T>,
) -> Result<(), StoreError> {
    let mut file = LineFile::create(path, compress)?;
    file.append(items)?;
    file.finish()
}

fn write_lines<T: Serialize>(
    writer: &mut impl Write,
    path: &Path,
    items: impl IntoIterator<Item = T>,
) -> Result<(), StoreError> {
    for item in items {
        serde_json::to_writer(&mut *writer, &item).map_err(|error| StoreError::Corrupt {
            path: path.to_path_buf(),
            message: error.to_string(),
        })?;
        writer.write_all(b"\n").map_err(|source| StoreError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    }
    Ok(())
}

/// Opens `path` to read, decompressing it if `compressed`; `None` when it
/// does not exist.
fn open(path: &Path, compressed: bool) -> Result<Option<Box<dyn Read>>, StoreError> {
    let io = |source| StoreError::Io {
        path: path.to_path_buf(),
        source,
    };
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => return Err(io(source)),
    };
    if compressed {
        let decoder = zstd::stream::read::Decoder::new(file).map_err(io)?;
        Ok(Some(Box::new(decoder)))
    } else {
        Ok(Some(Box::new(BufReader::new(file))))
    }
}

/// Reads every line of `path` as a `T`, decompressing it if `compressed`.
/// A missing file has no lines.
pub(crate) fn read<T: DeserializeOwned>(
    path: &Path,
    compressed: bool,
) -> Result<Vec<T>, StoreError> {
    let Some(reader) = open(path, compressed)? else {
        return Ok(Vec::new());
    };
    serde_json::Deserializer::from_reader(reader)
        .into_iter::<T>()
        .map(|item| {
            item.map_err(|error| StoreError::Corrupt {
                path: path.to_path_buf(),
                message: error.to_string(),
            })
        })
        .collect()
}
