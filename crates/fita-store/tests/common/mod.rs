//! Records shared by the test files of this crate. Synthetic data only.

#![allow(dead_code)]

use std::collections::BTreeMap;

use fita_core::{
    ChosenValue, MasterId, MasterRecord, NormalizedRecord, RecordKey, SourceRecord, Strategy,
};

pub fn source_record(id: &str) -> SourceRecord {
    SourceRecord {
        key: RecordKey::new("billing", id),
        values: BTreeMap::from([("legal_name".to_string(), "Inventada, S.L.".to_string())]),
        modified_at: None,
    }
}

pub fn normalized_record(id: &str) -> NormalizedRecord {
    NormalizedRecord {
        key: RecordKey::new("billing", id),
        values: BTreeMap::from([("legal_name".to_string(), "INVENTADA SL".to_string())]),
        modified_at: None,
        valid: Default::default(),
    }
}

pub fn master_record(number: u64) -> MasterRecord {
    let key = RecordKey::new("billing", number.to_string());
    MasterRecord {
        id: MasterId::new("cus", number).unwrap(),
        domain: "customers".into(),
        members: vec![key.clone()],
        links: Vec::new(),
        values: BTreeMap::from([(
            "legal_name".to_string(),
            ChosenValue {
                value: "INVENTADA SL".into(),
                record: key,
                strategy: Strategy::FirstNonEmpty,
            },
        )]),
    }
}
