//! Attribute types and the normalizers that clean values before matching.
//!
//! Normalization is a pure function: the same input always gives the same
//! output, plus warnings per value. Values are normalized first and then run
//! through the country packs of the project, see [`PackSet`].

mod address;
mod attribute;
mod attribute_type;
mod company;
mod derived;
mod email;
mod error;
mod functions;
mod normalizers;
mod pack;
mod person;
mod warning;

use std::collections::BTreeMap;

use fita_core::{NormalizedRecord, SourceRecord};

pub use address::{AddressParts, Addresses};
pub use attribute::{AttributeSpec, AttributeWarning, RecordOutcome};
pub use attribute_type::{AttributeType, UnknownAttributeType};
pub use company::{CompanyNames, CompanyParts};
pub use derived::{derived_name, Part};
pub use email::{split_email, EmailParts};
pub use error::{KindError, PackError};
pub use functions::{Claim, Functions, Normalizer, Validation, Validator};
pub use normalizers::{
    fold, normalize_bic, normalize_email, normalize_iban, normalize_name, normalize_person_name,
    normalize_phone, normalize_tax_id,
};
pub use pack::{Extension, PackConfig, PackParts, PackSet};
pub use person::{PersonNames, PersonParts};
pub use warning::{Normalized, Warning};

/// Normalizes one raw value according to its attribute type.
///
/// Returns an empty string when nothing is left after cleaning.
pub fn normalize_value(attribute_type: AttributeType, raw: &str) -> String {
    match attribute_type {
        AttributeType::CompanyName => normalize_name(raw),
        AttributeType::PersonName => normalize_person_name(raw),
        AttributeType::Email => normalize_email(raw),
        AttributeType::TaxId => normalize_tax_id(raw),
        AttributeType::Phone => normalize_phone(raw),
        AttributeType::Iban => normalize_iban(raw),
        AttributeType::Bic => normalize_bic(raw),
        AttributeType::Address
        | AttributeType::Amount
        | AttributeType::Date
        | AttributeType::Code
        | AttributeType::Text => normalizers::normalize_text(raw),
    }
}

/// Normalizes every value of a source record, without packs.
///
/// `types` gives the type of each attribute of the domain. Attributes missing
/// from `types` are normalized as [`AttributeType::Text`]. Values that end up
/// empty are left out of the result. Use [`PackSet::normalize_record`] to also
/// run the packs of a project.
pub fn normalize_record(
    record: &SourceRecord,
    types: &BTreeMap<String, AttributeType>,
) -> NormalizedRecord {
    let attributes = types
        .iter()
        .map(|(name, &attribute_type)| (name.clone(), AttributeSpec::from(attribute_type)))
        .collect();
    PackSet::empty()
        .normalize_record(record, &attributes)
        .record
}
