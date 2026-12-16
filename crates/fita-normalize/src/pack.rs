//! Country packs as the engine runs them.
//!
//! Several packs can extend one attribute type. The first one listed is the
//! home pack: it normalizes every value first and keeps the values no other
//! pack claims. A pack with a claim takes the values that say they are its,
//! such as a phone with its country code, and normalizes and validates them.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use crate::functions::{Claim, DeclaredValidator, Normalizer};
use crate::{
    normalize_value, Addresses, AttributeType, CompanyNames, Functions, PackError, Validation,
};
use crate::{Normalized, PersonNames};

/// What a pack asks for one attribute type.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Extension {
    /// Prefixes removed from the normalized value, such as a country code.
    pub strip_prefix: Vec<String>,
    /// Name of a normalizer in the [`Functions`] given to the [`PackSet`].
    pub normalizer: Option<String>,
    /// Name of a validator in the [`Functions`] given to the [`PackSet`].
    pub validator: Option<String>,
    /// Name of a claim in the [`Functions`] given to the [`PackSet`]: the
    /// values it claims go to this pack when it is not the home pack.
    pub claim: Option<String>,
}

/// A pack read from its manifest: its name and what it extends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackConfig {
    /// Pack name.
    pub name: String,
    /// Extension per attribute type.
    pub extends: BTreeMap<AttributeType, Extension>,
    /// What the pack knows to derive the parts of values.
    pub parts: PackParts,
}

/// What a pack knows to derive the parts of values of its country, such as
/// the legal forms of company names. See [`AttributeType::derived_parts`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackParts {
    /// Legal forms, stopwords and abbreviations of company names.
    pub company_names: Option<CompanyNames>,
    /// Street types, postcodes and provinces of addresses.
    pub addresses: Option<Addresses>,
    /// Compound given names and particles of person names.
    pub person_names: Option<PersonNames>,
}

/// Packs ready to run.
///
/// [`PackSet::new`] resolves every name and checks every pack, so errors show
/// up before any record is read and running a value can never fail.
#[derive(Debug, Clone)]
pub struct PackSet {
    /// The steps of every pack that extends a type, home pack first.
    steps: BTreeMap<AttributeType, Vec<Step>>,
    /// The part data of every pack, in pack order, home pack first.
    parts: Vec<(String, Arc<PackParts>)>,
    /// Domains of free email providers, for `email.is_free`.
    free_email_domains: Arc<BTreeSet<String>>,
}

#[derive(Clone)]
struct Step {
    pack: String,
    strip_prefix: Vec<String>,
    normalizer: Option<(String, Normalizer)>,
    validator: Option<(String, DeclaredValidator)>,
    claim: Option<(String, Claim)>,
}

impl PackSet {
    /// Checks `packs` and resolves the functions they name in `functions`.
    /// For each attribute type, the first pack that extends it is its home.
    pub fn new(packs: &[PackConfig], functions: &Functions) -> Result<Self, PackError> {
        let mut names = BTreeSet::new();
        let mut steps: BTreeMap<AttributeType, Vec<Step>> = BTreeMap::new();
        let mut parts = Vec::new();
        for pack in packs {
            if !names.insert(pack.name.as_str()) {
                return Err(PackError::DuplicatePack(pack.name.clone()));
            }
            parts.push((pack.name.clone(), Arc::new(pack.parts.clone())));
            for (&attribute_type, extension) in &pack.extends {
                let step = Step::new(&pack.name, attribute_type, extension, functions)?;
                steps.entry(attribute_type).or_default().push(step);
            }
        }
        Ok(Self {
            steps,
            parts,
            free_email_domains: Arc::new(functions.free_email_domains().clone()),
        })
    }

    /// A set without packs: values are only normalized, never validated.
    pub fn empty() -> Self {
        Self {
            steps: BTreeMap::new(),
            parts: Vec::new(),
            free_email_domains: Arc::default(),
        }
    }

    /// The same packs with `pack` as the home pack of every type it extends,
    /// such as for a source whose records come from that country. `None`
    /// when `pack` is not in the set.
    pub fn with_home(&self, pack: &str) -> Option<Self> {
        let mut found = false;
        let mut steps = self.steps.clone();
        for list in steps.values_mut() {
            if let Some(index) = list.iter().position(|step| step.pack == pack) {
                let step = list.remove(index);
                list.insert(0, step);
                found = true;
            }
        }
        let mut parts = self.parts.clone();
        if let Some(index) = parts.iter().position(|(name, _)| name == pack) {
            let data = parts.remove(index);
            parts.insert(0, data);
            found = true;
        }
        found.then_some(Self {
            steps,
            parts,
            free_email_domains: Arc::clone(&self.free_email_domains),
        })
    }

    /// The packs that extend a type but can only run as its home pack, as
    /// they are not first and have no claim, by type.
    pub fn claimless(&self) -> Vec<(AttributeType, String)> {
        self.steps
            .iter()
            .flat_map(|(&attribute_type, list)| {
                list.iter()
                    .skip(1)
                    .filter(|step| step.claim.is_none())
                    .map(move |step| (attribute_type, step.pack.clone()))
            })
            .collect()
    }

    /// Normalizes one raw value, then runs the pack that takes it, which
    /// accepts any kind.
    pub fn normalize(&self, attribute_type: AttributeType, raw: &str) -> Normalized {
        self.normalize_as(attribute_type, None, raw)
    }

    /// Same as [`PackSet::normalize`], accepting only `kinds` if given. Each
    /// pack is given the kinds its validator reports.
    pub(crate) fn normalize_as(
        &self,
        attribute_type: AttributeType,
        kinds: Option<&[String]>,
        raw: &str,
    ) -> Normalized {
        let value = normalize_value(attribute_type, raw);
        let Some((home, others)) = self
            .steps
            .get(&attribute_type)
            .and_then(|list| list.split_first())
        else {
            return Normalized::plain(value);
        };
        let value = home.prepare(value);
        if value.is_empty() {
            return Normalized::plain(value);
        }
        let claimed = others.iter().find(|step| {
            step.claim
                .as_ref()
                .is_some_and(|(_, claims)| claims(&value))
        });
        match claimed {
            Some(step) => {
                let value = step.prepare(value);
                step.check(value, kinds)
            }
            None => home.check(value, kinds),
        }
    }

    /// Domains of free email providers.
    pub(crate) fn free_email_domains(&self) -> &BTreeSet<String> {
        &self.free_email_domains
    }

    /// The data of the home pack for `field`, if it has any. The data of
    /// another pack never applies, so a Spanish legal form is not one in a
    /// record of the United States.
    pub(crate) fn part_data<T>(&self, field: impl Fn(&PackParts) -> Option<&T>) -> Option<&T> {
        self.parts.first().and_then(|(_, parts)| field(parts))
    }

    /// Tells whether some pack has a validator for `attribute_type`, so its
    /// values can be known to be valid.
    pub fn validates(&self, attribute_type: AttributeType) -> bool {
        self.kinds(attribute_type).is_some()
    }

    /// Every kind the validators of `attribute_type` report, in pack order,
    /// or `None` when no pack validates that type.
    pub(crate) fn kinds(&self, attribute_type: AttributeType) -> Option<Vec<String>> {
        let validators: Vec<&DeclaredValidator> = self
            .steps
            .get(&attribute_type)?
            .iter()
            .filter_map(|step| step.validator.as_ref().map(|(_, validator)| validator))
            .collect();
        if validators.is_empty() {
            return None;
        }
        let mut kinds: Vec<String> = Vec::new();
        for kind in validators.iter().flat_map(|validator| &validator.kinds) {
            if !kinds.contains(kind) {
                kinds.push(kind.clone());
            }
        }
        Some(kinds)
    }
}

impl Normalized {
    /// A value no pack ran on.
    fn plain(value: String) -> Self {
        Self {
            value,
            warnings: Vec::new(),
            kind: None,
            pack: None,
            validated: false,
        }
    }
}

impl Step {
    fn new(
        pack: &str,
        attribute_type: AttributeType,
        extension: &Extension,
        functions: &Functions,
    ) -> Result<Self, PackError> {
        let mut strip_prefix = Vec::new();
        for prefix in &extension.strip_prefix {
            let normalized = normalize_value(attribute_type, prefix);
            if normalized.is_empty() {
                return Err(PackError::EmptyPrefix {
                    pack: pack.to_string(),
                    attribute_type,
                    prefix: prefix.clone(),
                });
            }
            strip_prefix.push(normalized);
        }
        let normalizer = resolve(
            extension.normalizer.as_ref(),
            |name| functions.normalizer(name),
            |name| PackError::UnknownNormalizer {
                pack: pack.to_string(),
                attribute_type,
                name,
                known: functions.normalizer_names(),
            },
        )?;
        let validator = resolve(
            extension.validator.as_ref(),
            |name| functions.validator(name),
            |name| PackError::UnknownValidator {
                pack: pack.to_string(),
                attribute_type,
                name,
                known: functions.validator_names(),
            },
        )?;
        let claim = resolve(
            extension.claim.as_ref(),
            |name| functions.claim(name),
            |name| PackError::UnknownClaim {
                pack: pack.to_string(),
                attribute_type,
                name,
                known: functions.claim_names(),
            },
        )?;
        Ok(Self {
            pack: pack.to_string(),
            strip_prefix,
            normalizer,
            validator,
            claim,
        })
    }

    /// Removes the first prefix that leaves something and runs the
    /// normalizer. Empty values skip the normalizer.
    fn prepare(&self, mut value: String) -> String {
        for prefix in &self.strip_prefix {
            if let Some(rest) = value.strip_prefix(prefix.as_str()) {
                if !rest.is_empty() {
                    value = rest.to_string();
                    break;
                }
            }
        }
        match &self.normalizer {
            Some((_, normalize)) if !value.is_empty() => normalize(&value),
            _ => value,
        }
    }

    /// Runs the validator on a prepared value. With `kinds`, the validator
    /// accepts those of them it reports, so a value of another pack is not
    /// held to kinds it cannot know.
    fn check(&self, value: String, kinds: Option<&[String]>) -> Normalized {
        let validation = match &self.validator {
            Some((_, validator)) => {
                let own: Option<Vec<String>> = kinds.map(|kinds| {
                    kinds
                        .iter()
                        .filter(|kind| validator.kinds.contains(kind))
                        .cloned()
                        .collect()
                });
                (validator.validate)(&value, own.as_deref())
            }
            None => Validation::default(),
        };
        Normalized {
            value,
            warnings: validation.warnings,
            kind: validation.kind,
            pack: Some(self.pack.clone()),
            validated: self.validator.is_some(),
        }
    }
}

/// Finds the function a pack names, or builds the error for a missing one.
fn resolve<F>(
    name: Option<&String>,
    find: impl Fn(&str) -> Option<F>,
    unknown: impl FnOnce(String) -> PackError,
) -> Result<Option<(String, F)>, PackError> {
    let Some(name) = name else {
        return Ok(None);
    };
    match find(name) {
        Some(function) => Ok(Some((name.clone(), function))),
        None => Err(unknown(name.clone())),
    }
}

impl fmt::Debug for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Step")
            .field("pack", &self.pack)
            .field("strip_prefix", &self.strip_prefix)
            .field(
                "normalizer",
                &self.normalizer.as_ref().map(|(name, _)| name),
            )
            .field("validator", &self.validator.as_ref().map(|(name, _)| name))
            .field("claim", &self.claim.as_ref().map(|(name, _)| name))
            .finish()
    }
}
