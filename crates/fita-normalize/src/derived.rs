//! Derived attributes: parts of a value that some types produce, written
//! `<attribute>.<part>`, such as `legal_name.core` or `tax_id.kind`.
//!
//! They are not declared: they exist when their parent does. Their values
//! come from normalizing the parent and are never validated. The parent's
//! value never changes because of them. The list is closed in 0.1.

use crate::{split_email, AttributeType, CompanyNames, Normalized, PackSet, PersonNames};

/// One part a type derives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    /// Its name after the dot, such as `core`.
    pub name: &'static str,
    /// How its values compare in rules.
    pub attribute_type: AttributeType,
}

const fn part(name: &'static str, attribute_type: AttributeType) -> Part {
    Part {
        name,
        attribute_type,
    }
}

const COMPANY_NAME: &[Part] = &[
    part("core", AttributeType::CompanyName),
    part("legal_form", AttributeType::Code),
];
const PERSON_NAME: &[Part] = &[
    part("given", AttributeType::PersonName),
    part("family", AttributeType::PersonName),
    part("initials", AttributeType::Code),
];
const ADDRESS: &[Part] = &[
    part("street_type", AttributeType::Code),
    part("street", AttributeType::Address),
    part("number", AttributeType::Code),
    part("rest", AttributeType::Text),
    part("postcode", AttributeType::Code),
    part("city", AttributeType::Text),
    part("province", AttributeType::Text),
];
const EMAIL: &[Part] = &[
    part("local", AttributeType::Text),
    part("domain", AttributeType::Text),
    part("is_free", AttributeType::Code),
];
const KIND: &[Part] = &[part("kind", AttributeType::Code)];

impl AttributeType {
    /// The parts values of this type derive, empty for most types.
    pub fn derived_parts(self) -> &'static [Part] {
        match self {
            AttributeType::CompanyName => COMPANY_NAME,
            AttributeType::PersonName => PERSON_NAME,
            AttributeType::Address => ADDRESS,
            AttributeType::Email => EMAIL,
            AttributeType::TaxId | AttributeType::Phone => KIND,
            AttributeType::Iban
            | AttributeType::Bic
            | AttributeType::Amount
            | AttributeType::Date
            | AttributeType::Code
            | AttributeType::Text => &[],
        }
    }
}

/// The name of a derived attribute: `parent.part`.
pub fn derived_name(parent: &str, part: &str) -> String {
    format!("{parent}.{part}")
}

/// The derived values of one value, by part name, from its raw and its
/// normalized form. Empty parts are left out.
pub(crate) fn derive(
    packs: &PackSet,
    attribute_type: AttributeType,
    raw: &str,
    normalized: &Normalized,
) -> Vec<(&'static str, String)> {
    if normalized.value.is_empty() {
        return Vec::new();
    }
    let mut parts = Vec::new();
    match attribute_type {
        AttributeType::TaxId | AttributeType::Phone => {
            if let Some(kind) = normalized.kind.as_deref().filter(|kind| !kind.is_empty()) {
                parts.push(("kind", kind.to_string()));
            }
        }
        AttributeType::CompanyName => {
            let none = CompanyNames::new();
            let company = packs
                .part_data(|parts| parts.company_names.as_ref())
                .unwrap_or(&none)
                .split(raw);
            parts.push(("core", company.core));
            if let Some(form) = company.legal_form {
                parts.push(("legal_form", form));
            }
        }
        AttributeType::PersonName => {
            let none = PersonNames::new();
            let person = packs
                .part_data(|parts| parts.person_names.as_ref())
                .unwrap_or(&none)
                .split(&normalized.value);
            parts.extend([
                ("given", person.given),
                ("family", person.family),
                ("initials", person.initials),
            ]);
        }
        AttributeType::Email => {
            if let Some(email) = split_email(&normalized.value, packs.free_email_domains()) {
                parts.extend([
                    ("local", email.local),
                    ("domain", email.domain),
                    ("is_free", email.is_free),
                ]);
            }
        }
        AttributeType::Address => {
            if let Some(addresses) = packs.part_data(|parts| parts.addresses.as_ref()) {
                let address = addresses.parse(raw);
                parts.extend([
                    ("street_type", address.street_type),
                    ("street", address.street),
                    ("number", address.number),
                    ("rest", address.rest),
                    ("postcode", address.postcode),
                    ("city", address.city),
                    ("province", address.province),
                ]);
            }
        }
        _ => {}
    }
    parts.retain(|(_, value)| !value.is_empty());
    parts
}
