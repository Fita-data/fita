//! What the engine runs of a manifest.

use std::collections::BTreeMap;
use std::path::Path;

use fita_normalize::{
    Addresses, AttributeType, CompanyNames, Extension, PackConfig, PackParts, PersonNames,
};
use fita_pack::{Address, CompanyName, Extends, Pack, PersonName, ValueFunctions};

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
        Some(
            Issue::new(
                manifest_path,
                format!(
                    "pack {:?}: extensions not supported yet are ignored: {}",
                    self.config.name,
                    self.unsupported.join(", ")
                ),
            )
            .with_code("unsupported_key"),
        )
    }
}

/// Every field of [`Extends`] is named here, so a new extension in `fita-pack`
/// does not compile until it is either converted or listed as unsupported.
pub(crate) fn to_pack_config(pack: &Pack) -> Converted {
    let manifest = &pack.manifest;
    let Extends {
        tax_id,
        company_name,
        person_name,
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
    let unsupported = [("phone", phone.is_some() && phone_functions.is_none())]
        .into_iter()
        .filter_map(|(name, present)| present.then_some(name))
        .chain(without_functions)
        .collect();

    Converted {
        config: PackConfig {
            name: manifest.pack.clone(),
            extends,
            parts: PackParts {
                company_names: company_name
                    .as_ref()
                    .map(|company| company_names(pack, company)),
                addresses: address.as_ref().map(|address| addresses(pack, address)),
                person_names: person_name
                    .as_ref()
                    .map(|person| person_names(pack, person)),
            },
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

/// The person name data of a pack.
fn person_names(pack: &Pack, person: &PersonName) -> PersonNames {
    let mut names = PersonNames::new();
    let compound = pack.dictionary_at(person.compound_given_names.as_deref());
    for (name, _) in compound
        .into_iter()
        .flat_map(|dictionary| dictionary.entries())
    {
        names.add_compound_given_name(name);
    }
    for particle in &person.particles {
        names.add_particle(particle);
    }
    names
}

/// The address data of a pack, from the dictionaries its manifest names.
fn addresses(pack: &Pack, address: &Address) -> Addresses {
    let mut addresses = Addresses::new();
    let entries = |path: Option<&std::path::Path>| {
        pack.dictionary_at(path)
            .into_iter()
            .flat_map(|dictionary| dictionary.entries())
    };
    for (variant, canonical) in entries(address.street_types.as_deref()) {
        addresses.add_street_type(variant, canonical);
    }
    if let Some(postcode) = &address.postcode {
        addresses.set_postcode_digits(postcode.digits().unwrap_or(0));
        for (prefix, province) in entries(postcode.province_from_prefix.as_deref()) {
            addresses.add_province(prefix, province);
        }
    }
    for (word, _) in entries(address.rest_markers.as_deref()) {
        addresses.add_rest_marker(word);
    }
    for word in &address.number_markers {
        addresses.add_number_marker(word);
    }
    for prefix in &address.street_prefixes {
        addresses.add_street_prefix(prefix);
    }
    addresses
}

/// The company name data of a pack, from the dictionaries its manifest
/// names. Loading the pack already checked they exist.
fn company_names(pack: &Pack, company: &CompanyName) -> CompanyNames {
    let mut names = CompanyNames::new();
    let dictionary = |path: &Option<std::path::PathBuf>| {
        pack.dictionary_at(path.as_deref())
            .into_iter()
            .flat_map(|dictionary| dictionary.entries())
    };
    for (variant, canonical) in dictionary(&company.legal_forms) {
        names.add_legal_form(variant, canonical);
    }
    for (word, _) in dictionary(&company.stopwords) {
        names.add_stopword(word);
    }
    for (short, long) in dictionary(&company.abbreviations) {
        names.add_abbreviation(short, long);
    }
    for form in &company.leading_legal_forms {
        names.add_leading_legal_form(form);
    }
    if let Some(word) = &company.ampersand {
        names.set_ampersand(word);
    }
    names
}
