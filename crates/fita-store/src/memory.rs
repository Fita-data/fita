use std::collections::HashMap;

use fita_core::{MasterRecord, NormalizedRecord, ReviewItem, SourceRecord, Store, StoreError};

/// A store that keeps everything in memory. Use it in tests.
#[derive(Debug, Default, Clone)]
pub struct MemoryStore {
    source_records: HashMap<String, Vec<SourceRecord>>,
    normalized_records: HashMap<String, Vec<NormalizedRecord>>,
    master_records: HashMap<String, Vec<MasterRecord>>,
    review_items: HashMap<String, Vec<ReviewItem>>,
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
}
