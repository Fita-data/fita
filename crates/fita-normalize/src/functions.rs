//! Functions that packs can name, given by whoever wires the packs in.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use crate::Warning;

/// Returns the canonical form of a value, such as restoring lost leading zeros.
pub type Normalizer = Arc<dyn Fn(&str) -> String + Send + Sync>;

/// Tells whether a value says it belongs to a pack, such as a phone with the
/// pack's country code.
pub type Claim = fn(&str) -> bool;

/// Checks a normalized value. With kinds, only those kinds are accepted;
/// without, any kind the validator knows.
pub type Validator = Arc<dyn Fn(&str, Option<&[String]>) -> Validation + Send + Sync>;

/// What a validator found in one value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Validation {
    /// The kind of value it recognised, such as `cif`, or `None` when the
    /// format is unknown. Always one of the kinds the validator declares, even
    /// when it is not one of the kinds asked for.
    pub kind: Option<String>,
    /// Problems found in the value.
    pub warnings: Vec<Warning>,
}

/// A validator and every kind it can report.
#[derive(Clone)]
pub(crate) struct DeclaredValidator {
    pub validate: Validator,
    pub kinds: Vec<String>,
}

/// The functions available to packs, by the name manifests use.
#[derive(Clone, Default)]
pub struct Functions {
    normalizers: BTreeMap<String, Normalizer>,
    validators: BTreeMap<String, DeclaredValidator>,
    claims: BTreeMap<String, Claim>,
}

impl Functions {
    /// No functions at all.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a normalizer called `name`, replacing any with the same name.
    pub fn add_normalizer(
        &mut self,
        name: impl Into<String>,
        normalizer: impl Fn(&str) -> String + Send + Sync + 'static,
    ) {
        self.normalizers.insert(name.into(), Arc::new(normalizer));
    }

    /// Adds a validator called `name` that reports one of `kinds` for every
    /// value whose format it knows, replacing any with the same name.
    pub fn add_validator<K: Into<String>>(
        &mut self,
        name: impl Into<String>,
        kinds: impl IntoIterator<Item = K>,
        validator: impl Fn(&str, Option<&[String]>) -> Validation + Send + Sync + 'static,
    ) {
        let declared = DeclaredValidator {
            validate: Arc::new(validator),
            kinds: kinds.into_iter().map(Into::into).collect(),
        };
        self.validators.insert(name.into(), declared);
    }

    /// Adds a claim called `name`, replacing any with the same name.
    pub fn add_claim(&mut self, name: impl Into<String>, claim: Claim) {
        self.claims.insert(name.into(), claim);
    }

    pub(crate) fn claim(&self, name: &str) -> Option<Claim> {
        self.claims.get(name).copied()
    }

    pub(crate) fn claim_names(&self) -> Vec<String> {
        self.claims.keys().cloned().collect()
    }

    pub(crate) fn normalizer(&self, name: &str) -> Option<Normalizer> {
        self.normalizers.get(name).cloned()
    }

    pub(crate) fn normalizer_names(&self) -> Vec<String> {
        self.normalizers.keys().cloned().collect()
    }

    pub(crate) fn validator(&self, name: &str) -> Option<DeclaredValidator> {
        self.validators.get(name).cloned()
    }

    pub(crate) fn validator_names(&self) -> Vec<String> {
        self.validators.keys().cloned().collect()
    }
}

impl fmt::Debug for Functions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Functions")
            .field("normalizers", &self.normalizers.keys())
            .field("validators", &self.validators.keys())
            .field("claims", &self.claims.keys())
            .finish()
    }
}
