use std::collections::HashMap;

use fita_core::{
    BlockedPair, IdHistory, MasterRecord, NormalizedRecord, ReviewItem, RunEnd, RunWriter,
    SourceRecord, Store, StoreError, StoredLink,
};

/// A store that keeps everything in memory. Use it in tests.
#[derive(Debug, Default, Clone)]
pub struct MemoryStore {
    source_records: HashMap<String, Vec<SourceRecord>>,
    normalized_records: HashMap<String, Vec<NormalizedRecord>>,
    master_records: HashMap<String, Vec<MasterRecord>>,
    review_items: HashMap<String, Vec<ReviewItem>>,
    id_histories: HashMap<String, IdHistory>,
    links: HashMap<String, Vec<StoredLink>>,
    blocked: HashMap<String, Vec<BlockedPair>>,
}

impl MemoryStore {
    /// Creates an empty store.
    pub fn new() -> Self {
        Self::default()
    }
}

impl Store for MemoryStore {
    fn replace_source_records(
        &mut self,
        domain: &str,
        records: &[SourceRecord],
    ) -> Result<(), StoreError> {
        self.source_records
            .insert(domain.to_string(), records.to_vec());
        Ok(())
    }

    fn replace_normalized_records(
        &mut self,
        domain: &str,
        records: &[NormalizedRecord],
    ) -> Result<(), StoreError> {
        self.normalized_records
            .insert(domain.to_string(), records.to_vec());
        Ok(())
    }

    fn replace_master_records(
        &mut self,
        domain: &str,
        records: &[MasterRecord],
    ) -> Result<(), StoreError> {
        self.master_records
            .insert(domain.to_string(), records.to_vec());
        Ok(())
    }

    fn source_records(&self, domain: &str) -> Result<Vec<SourceRecord>, StoreError> {
        Ok(self.source_records.get(domain).cloned().unwrap_or_default())
    }

    fn normalized_records(&self, domain: &str) -> Result<Vec<NormalizedRecord>, StoreError> {
        Ok(self
            .normalized_records
            .get(domain)
            .cloned()
            .unwrap_or_default())
    }

    fn master_records(&self, domain: &str) -> Result<Vec<MasterRecord>, StoreError> {
        Ok(self.master_records.get(domain).cloned().unwrap_or_default())
    }

    fn replace_review_items(
        &mut self,
        domain: &str,
        items: &[ReviewItem],
    ) -> Result<(), StoreError> {
        self.review_items.insert(domain.to_string(), items.to_vec());
        Ok(())
    }

    fn review_items(&self, domain: &str) -> Result<Vec<ReviewItem>, StoreError> {
        Ok(self.review_items.get(domain).cloned().unwrap_or_default())
    }

    fn id_history(&self, domain: &str) -> Result<Option<IdHistory>, StoreError> {
        Ok(self.id_histories.get(domain).cloned())
    }

    fn replace_id_history(&mut self, domain: &str, ids: &IdHistory) -> Result<(), StoreError> {
        self.id_histories.insert(domain.to_string(), ids.clone());
        Ok(())
    }

    fn links(&self, domain: &str) -> Result<Vec<StoredLink>, StoreError> {
        Ok(self.links.get(domain).cloned().unwrap_or_default())
    }

    fn blocked(&self, domain: &str) -> Result<Vec<BlockedPair>, StoreError> {
        Ok(self.blocked.get(domain).cloned().unwrap_or_default())
    }

    fn begin_run<'s>(
        &'s mut self,
        domain: &str,
        _run: u64,
    ) -> Result<Box<dyn RunWriter + 's>, StoreError> {
        Ok(Box::new(MemoryRunWriter {
            store: self,
            domain: domain.to_string(),
            source_records: Vec::new(),
            normalized_records: Vec::new(),
            master_records: Vec::new(),
        }))
    }
}

/// A run of a [`MemoryStore`] being written: kept aside until committed.
struct MemoryRunWriter<'s> {
    store: &'s mut MemoryStore,
    domain: String,
    source_records: Vec<SourceRecord>,
    normalized_records: Vec<NormalizedRecord>,
    master_records: Vec<MasterRecord>,
}

impl RunWriter for MemoryRunWriter<'_> {
    fn source_records(&mut self, records: &[SourceRecord]) -> Result<(), StoreError> {
        self.source_records.extend_from_slice(records);
        Ok(())
    }

    fn normalized_records(&mut self, records: &[NormalizedRecord]) -> Result<(), StoreError> {
        self.normalized_records.extend_from_slice(records);
        Ok(())
    }

    fn master_records(&mut self, records: &[MasterRecord]) -> Result<(), StoreError> {
        self.master_records.extend_from_slice(records);
        Ok(())
    }

    fn commit(self: Box<Self>, end: &RunEnd<'_>) -> Result<(), StoreError> {
        let MemoryRunWriter {
            store,
            domain,
            source_records,
            normalized_records,
            master_records,
        } = *self;
        store.source_records.insert(domain.clone(), source_records);
        store
            .normalized_records
            .insert(domain.clone(), normalized_records);
        store.master_records.insert(domain.clone(), master_records);
        store
            .review_items
            .insert(domain.clone(), end.review_items.to_vec());
        store.id_histories.insert(domain.clone(), end.ids.clone());
        store.links.insert(domain.clone(), end.links.to_vec());
        store.blocked.insert(domain, end.blocked.to_vec());
        Ok(())
    }
}
