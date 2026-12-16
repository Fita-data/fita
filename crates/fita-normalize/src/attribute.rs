//! What a domain expects of each attribute, and records normalized against it.

use std::collections::{BTreeMap, BTreeSet};

use fita_core::{NormalizedRecord, SourceRecord};

use crate::{AttributeType, KindError, Normalized, PackSet, Warning};

/// What a domain expects of one attribute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeSpec {
    /// How its values are normalized and which pack step runs.
    pub attribute_type: AttributeType,
    /// Kinds its values must be, such as `cif`, passed to the pack validator.
    /// Empty accepts any kind.
    pub kinds: Vec<String>,
}

impl From<AttributeType> for AttributeSpec {
    fn from(attribute_type: AttributeType) -> Self {
        Self {
            attribute_type,
            kinds: Vec::new(),
        }
    }
}

/// A record normalized through the packs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordOutcome {
    /// The normalized record. Empty values are left out.
    pub record: NormalizedRecord,
    /// Every warning of its values.
    pub warnings: Vec<AttributeWarning>,
    /// The pack that checked each value, by attribute. Values no pack ran
    /// on are left out.
    pub packs: BTreeMap<String, String>,
}

/// A warning found in one attribute of a record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeWarning {
    /// Attribute whose value has the problem.
    pub attribute: String,
    /// The problem.
    pub warning: Warning,
}

impl PackSet {
    /// Checks that some validator of the attribute's type reports every kind
    /// the attribute requires.
    pub fn check(&self, spec: &AttributeSpec) -> Result<(), KindError> {
        if spec.kinds.is_empty() {
            return Ok(());
        }
        let known = self
            .kinds(spec.attribute_type)
            .ok_or(KindError::NoValidator(spec.attribute_type))?;
        match spec.kinds.iter().find(|kind| !known.contains(kind)) {
            None => Ok(()),
            Some(kind) => Err(KindError::UnknownKind {
                attribute_type: spec.attribute_type,
                kind: kind.clone(),
                known,
            }),
        }
    }

    /// Normalizes one raw value of an attribute. When the attribute requires
    /// kinds, the validator accepts only those.
    pub fn normalize_attribute(&self, spec: &AttributeSpec, raw: &str) -> Normalized {
        let kinds = (!spec.kinds.is_empty()).then_some(spec.kinds.as_slice());
        self.normalize_as(spec.attribute_type, kinds, raw)
    }

    /// The derived parts of one raw value of `attribute_type`, such as
    /// `("core", "FERRETERIA LUNAVERDE")`, in the order of
    /// [`AttributeType::derived_parts`]. Empty parts are left out.
    pub fn derived_values(
        &self,
        attribute_type: AttributeType,
        raw: &str,
    ) -> Vec<(&'static str, String)> {
        let normalized = self.normalize(attribute_type, raw);
        crate::derived::derive(self, attribute_type, raw, &normalized)
    }

    /// Normalizes every value of a record. Attributes missing from
    /// `attributes` are [`AttributeType::Text`] and empty values are left out.
    pub fn normalize_record(
        &self,
        record: &SourceRecord,
        attributes: &BTreeMap<String, AttributeSpec>,
    ) -> RecordOutcome {
        let text = AttributeSpec::from(AttributeType::Text);
        let mut values = BTreeMap::new();
        let mut valid = BTreeSet::new();
        let mut warnings = Vec::new();
        let mut packs = BTreeMap::new();
        for (attribute, raw) in &record.values {
            let spec = attributes.get(attribute).unwrap_or(&text);
            let normalized = self.normalize_attribute(spec, raw);
            for (part, value) in crate::derived::derive(self, spec.attribute_type, raw, &normalized)
            {
                values.insert(crate::derived_name(attribute, part), value);
            }
            if normalized.is_valid() {
                valid.insert(attribute.clone());
            }
            if let Some(pack) = normalized.pack {
                packs.insert(attribute.clone(), pack);
            }
            for warning in normalized.warnings {
                warnings.push(AttributeWarning {
                    attribute: attribute.clone(),
                    warning,
                });
            }
            if !normalized.value.is_empty() {
                values.insert(attribute.clone(), normalized.value);
            }
        }
        let record = NormalizedRecord {
            key: record.key.clone(),
            values,
            modified_at: record.modified_at,
            valid,
        };
        RecordOutcome {
            record,
            warnings,
            packs,
        }
    }
}
