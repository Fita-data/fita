//! What the engine runs of a manifest.

use std::collections::BTreeMap;
use std::path::Path;

use fita_normalize::{AttributeType, Extension, PackConfig};
use fita_pack::{Extends, Manifest, ValueFunctions};

use crate::Issue;

pub(crate) struct Converted {
    pub config: PackConfig,
    /// Extensions of the manifest the engine cannot run yet.
    pub unsupported: Vec<&'static str>,
}

impl Converted {
    /// The warning for a pack the user listed, if something is ignored.
    pub(crate) fn warning(&self, manifest_path: &Path) -> Option<Issue> {
        if self.unsupported.is_empty() {
            return None;
        }
        Some(Issue::new(
            manifest_path,
            format!(
                "pack {:?}: extensions not supported yet are ignored: {}",
                self.config.name,
                self.unsupported.join(", ")
            ),
        ))
    }
}

/// Every field of [`Extends`] is named here, so a new extension in `fita-pack`
/// does not compile until it is either converted or listed as unsupported.
pub(crate) fn to_pack_config(manifest: &Manifest) -> Converted {
    let Extends {
        tax_id,
        company_name,
        address,
        phone,
        iban,
        bic,
        amount,
        date,
    } = &manifest.extends;

    let mut extends = BTreeMap::new();
    if let Some(tax_id) = tax_id {
        extends.insert(
            AttributeType::TaxId,
            Extension {
                strip_prefix: tax_id.strip_prefix.clone(),
                normalizer: tax_id.normalizer.clone(),
                validator: Some(tax_id.validator.clone()),
                claim: tax_id.claim.clone(),
            },
        );
    }
    // A phone extension without functions has nothing the engine can run.
    let phone_functions = phone
        .as_ref()
        .filter(|phone| phone.normalizer.is_some() || phone.validator.is_some());
    if let Some(phone) = phone_functions {
        extends.insert(
            AttributeType::Phone,
            Extension {
                strip_prefix: Vec::new(),
                normalizer: phone.normalizer.clone(),
                validator: phone.validator.clone(),
                claim: phone.claim.clone(),
            },
        );
    }
    let mut without_functions = Vec::new();
    let only_functions = [
        (AttributeType::Iban, iban),
        (AttributeType::Bic, bic),
        (AttributeType::Amount, amount),
        (AttributeType::Date, date),
    ];
    for (attribute_type, functions) in only_functions {
        let Some(functions) = functions else {
            continue;
        };
        match function_extension(functions) {
            Some(extension) => {
                extends.insert(attribute_type, extension);
            }
            None => without_functions.push(attribute_type.name()),
        }
    }
    let unsupported = [
        ("company_name", company_name.is_some()),
        ("address", address.is_some()),
        ("phone", phone.is_some() && phone_functions.is_none()),
    ]
    .into_iter()
    .filter_map(|(name, present)| present.then_some(name))
    .chain(without_functions)
    .collect();

    Converted {
        config: PackConfig {
            name: manifest.pack.clone(),
            extends,
        },
        unsupported,
    }
}

/// What the engine runs for an attribute type that only names functions, or
/// `None` when it names none, as there is nothing to run.
fn function_extension(functions: &ValueFunctions) -> Option<Extension> {
    let ValueFunctions {
        normalizer,
        validator,
        claim,
    } = functions;
    (normalizer.is_some() || validator.is_some()).then(|| Extension {
        strip_prefix: Vec::new(),
        normalizer: normalizer.clone(),
        validator: validator.clone(),
        claim: claim.clone(),
    })
}
