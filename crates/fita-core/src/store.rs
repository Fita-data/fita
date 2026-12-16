use crate::{
    BlockedPair, IdHistory, MasterRecord, NormalizedRecord, ReviewItem, SourceRecord, StoreError,
    StoredLink,
};

/// Everything one run of a domain leaves behind, written at once by
/// [`Store::replace_run`].
#[derive(Debug, Clone, Copy)]
pub struct RunState<'a> {
    /// Raw source records.
    pub source_records: &'a [SourceRecord],
    /// Normalized records.
    pub normalized_records: &'a [NormalizedRecord],
    /// Golden records.
    pub master_records: &'a [MasterRecord],
    /// The review queue.
    pub review_items: &'a [ReviewItem],
    /// What `fita run --output json` prints for this run, as JSON, if the
    /// store keeps it.
    pub summary: Option<&'a str>,
    /// Hash of the project files the run used, such as `sha256:3f…`.
    pub config_hash: &'a str,
    /// Number of the run in the project, one more than
    /// [`Store::last_run`].
    pub run: u64,
    /// The golden record ids after this run.
    pub ids: &'a IdHistory,
    /// The links that hold each golden record together.
    pub links: &'a [StoredLink],
    /// The pairs a merge rule matched that were kept apart.
    pub blocked: &'a [BlockedPair],
}

/// Everything a run leaves besides its records, handed to
/// [`RunWriter::commit`] once the records are written.
#[derive(Debug, Clone, Copy)]
pub struct RunEnd<'a> {
    /// The review queue.
    pub review_items: &'a [ReviewItem],
    /// What `fita run --output json` prints for this run, as JSON, if the
    /// store keeps it.
    pub summary: Option<&'a str>,
    /// Hash of the project files the run used, such as `sha256:3f…`.
    pub config_hash: &'a str,
    /// The golden record ids after this run.
    pub ids: &'a IdHistory,
    /// The links that hold each golden record together.
    pub links: &'a [StoredLink],
    /// The pairs a merge rule matched that were kept apart.
    pub blocked: &'a [BlockedPair],
}

/// Writes one run of a domain piece by piece, so a large run never needs
/// all its records in memory at once. Each method adds records after those
/// already given. Nothing replaces the stored run until
/// [`commit`](RunWriter::commit); a writer dropped before that leaves the
/// stored run as it was.
pub trait RunWriter {
    /// Adds raw source records.
    fn source_records(&mut self, records: &[SourceRecord]) -> Result<(), StoreError>;

    /// Adds normalized records.
    fn normalized_records(&mut self, records: &[NormalizedRecord]) -> Result<(), StoreError>;

    /// Adds golden records.
    fn master_records(&mut self, records: &[MasterRecord]) -> Result<(), StoreError>;

    /// Writes the rest of the run and makes it the stored one.
    fn commit(self: Box<Self>, end: &RunEnd<'_>) -> Result<(), StoreError>;
}

/// Persistence used by the engine. Domain crates never talk to storage
/// directly, they get data through this trait.
///
/// Every `replace_*` method replaces everything stored for the domain, which
/// is what a full run does. Manual decisions are not here: they are project
/// files (`decisions/<domain>.yaml`), kept in git with the rules.
pub trait Store {
    /// Replaces the raw source records of `domain`.
    fn replace_source_records(
        &mut self,
        domain: &str,
        records: &[SourceRecord],
    ) -> Result<(), StoreError>;

    /// Replaces the normalized records of `domain`.
    fn replace_normalized_records(
        &mut self,
        domain: &str,
        records: &[NormalizedRecord],
    ) -> Result<(), StoreError>;

    /// Replaces the golden records of `domain`.
    fn replace_master_records(
        &mut self,
        domain: &str,
        records: &[MasterRecord],
    ) -> Result<(), StoreError>;

    /// Returns the raw source records of `domain`, empty if there are none.
    fn source_records(&self, domain: &str) -> Result<Vec<SourceRecord>, StoreError>;

    /// Returns the normalized records of `domain`, empty if there are none.
    fn normalized_records(&self, domain: &str) -> Result<Vec<NormalizedRecord>, StoreError>;

    /// Returns the golden records of `domain`, empty if there are none.
    fn master_records(&self, domain: &str) -> Result<Vec<MasterRecord>, StoreError>;

    /// Replaces the review queue of `domain`, which each run rebuilds.
    fn replace_review_items(
        &mut self,
        domain: &str,
        items: &[ReviewItem],
    ) -> Result<(), StoreError>;

    /// Returns the review queue of `domain` as the last run left it, empty
    /// if there is none.
    fn review_items(&self, domain: &str) -> Result<Vec<ReviewItem>, StoreError>;

    /// Returns the history of golden record ids of `domain`, `None` when no
    /// run has written one.
    fn id_history(&self, domain: &str) -> Result<Option<IdHistory>, StoreError>;

    /// Replaces the history of golden record ids of `domain`.
    fn replace_id_history(&mut self, domain: &str, ids: &IdHistory) -> Result<(), StoreError>;

    /// Returns the links of the last run of `domain`, empty if there are
    /// none.
    fn links(&self, domain: &str) -> Result<Vec<StoredLink>, StoreError>;

    /// Returns the pairs the last run of `domain` kept apart, empty if
    /// there are none.
    fn blocked(&self, domain: &str) -> Result<Vec<BlockedPair>, StoreError>;

    /// Number of the last run of `domain`, 0 if it never ran.
    fn last_run(&self, domain: &str) -> Result<u64, StoreError> {
        Ok(self
            .id_history(domain)?
            .map_or(0, |history| history.last_run()))
    }

    /// Starts writing run number `run` of `domain`, which replaces the
    /// stored one when committed. Links and blocked pairs are only written
    /// this way.
    fn begin_run<'s>(
        &'s mut self,
        domain: &str,
        run: u64,
    ) -> Result<Box<dyn RunWriter + 's>, StoreError>;

    /// Replaces everything stored for `domain` with what a run left, all
    /// at once through [`Store::begin_run`].
    fn replace_run(&mut self, domain: &str, run: &RunState<'_>) -> Result<(), StoreError> {
        let mut writer = self.begin_run(domain, run.run)?;
        writer.source_records(run.source_records)?;
        writer.normalized_records(run.normalized_records)?;
        writer.master_records(run.master_records)?;
        writer.commit(&RunEnd {
            review_items: run.review_items,
            summary: run.summary,
            config_hash: run.config_hash,
            ids: run.ids,
            links: run.links,
            blocked: run.blocked,
        })
    }
}
