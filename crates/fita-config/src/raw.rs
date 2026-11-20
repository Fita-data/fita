//! File formats exactly as written by users, before validation.

use std::collections::BTreeMap;

use serde::de::IgnoredAny;
use serde::Deserialize;
use serde_saphyr::Spanned;

/// `fita.yaml`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawSettings {
    pub name: String,
    /// Entries such as `es@0.1`. Missing means the default packs.
    pub packs: Option<Vec<String>>,
    /// Whether rules compare values with their case, for every attribute
    /// that does not say otherwise. Missing means no.
    #[serde(default)]
    pub case_sensitive: bool,
    /// Documented but not supported yet.
    pub working_store: Option<IgnoredAny>,
}

/// `domains/*.yaml`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawDomain {
    pub name: String,
    pub prefix: String,
    pub attributes: Vec<RawAttribute>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawAttribute {
    pub name: String,
    #[serde(rename = "type")]
    pub attribute_type: String,
    #[serde(default)]
    pub personal: bool,
    /// Kinds the values must be, as the pack validator reports them.
    #[serde(default)]
    pub kinds: Vec<String>,
    /// Whether rules compare its values with their case, instead of the
    /// project's choice.
    pub case_sensitive: Option<bool>,
}

/// `sources/*.yaml`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawSource {
    pub name: String,
    pub domain: String,
    pub connector: RawConnector,
    pub key: String,
    pub modified_at: Option<String>,
    pub mapping: BTreeMap<String, String>,
    /// Pack whose country the records come from.
    #[serde(default)]
    pub pack: Option<String>,
    /// Documented but not supported yet.
    pub schedule: Option<IgnoredAny>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawConnector {
    #[serde(rename = "type")]
    pub kind: String,
    pub path: Option<String>,
    pub separator: Option<String>,
}

/// `rules/*.yaml`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawRules {
    pub domain: String,
    pub version: Option<u64>,
    /// Each rule keeps its place, to point whole-rule messages at it.
    #[serde(default)]
    pub rules: Vec<Spanned<RawRule>>,
    #[serde(default)]
    pub survivorship: BTreeMap<String, Vec<Spanned<RawEntry>>>,
    /// Documented but not supported yet.
    pub blocking: Option<IgnoredAny>,
    /// Documented but not supported yet.
    pub model: Option<IgnoredAny>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawRule {
    pub name: String,
    pub when: Vec<Spanned<RawEntry>>,
    pub confidence: Option<f64>,
    pub action: Option<String>,
    /// What a `never_merge` rule does when a merge rule disagrees with it:
    /// `review` or `keep_apart`.
    pub on_conflict: Option<String>,
}

/// `decisions/*.yaml`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawDecisions {
    pub domain: String,
    /// Each decision keeps its place, to point errors at it.
    #[serde(default)]
    pub decisions: Vec<Spanned<RawDecision>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawDecision {
    /// A record, written `source/id`, such as `crm/C-4`.
    pub left: String,
    /// The other record.
    pub right: String,
    /// `accept` or `reject`.
    pub verdict: String,
    /// The rule that sent the pair to review, if any.
    pub rule: Option<String>,
    /// When it was decided, in RFC 3339, such as `2026-03-05T12:00:00Z`.
    pub at: Option<String>,
    /// Why, in the words of the person who decided.
    pub note: Option<String>,
}

/// One entry of a `when` list or of a survivorship list. Lists keep each
/// entry's place in the file (`Spanned`), for error positions and to rebuild
/// calls YAML split at their commas. The place is kept around the whole enum
/// because serde loses it inside the variants of an untagged enum.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub(crate) enum RawEntry {
    /// A text such as `equal(tax_id)` or `most_recent`.
    Text(String),
    /// An `any: [...]` block. Not supported yet, so its content is not kept.
    Any {
        #[allow(dead_code)]
        any: IgnoredAny,
    },
    /// A number, a boolean or null, which YAML reads from plain words such
    /// as `08001` or `true`. An error, unless it is a piece of a call that
    /// YAML split at its commas; then it is read back from the file.
    Scalar(Scalar),
    /// Anything else, such as a list or a map. Always an error.
    Other(IgnoredAny),
}

/// Marks a YAML value that is a number, a boolean or null, without keeping
/// it: what the user wrote is read from the file instead, as YAML may have
/// changed it (`08001` becomes 8001).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Scalar;

impl<'de> Deserialize<'de> for Scalar {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(ScalarVisitor)
    }
}

struct ScalarVisitor;

impl serde::de::Visitor<'_> for ScalarVisitor {
    type Value = Scalar;

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("a number, a boolean or null")
    }

    fn visit_bool<E>(self, _: bool) -> Result<Scalar, E> {
        Ok(Scalar)
    }

    fn visit_i64<E>(self, _: i64) -> Result<Scalar, E> {
        Ok(Scalar)
    }

    fn visit_u64<E>(self, _: u64) -> Result<Scalar, E> {
        Ok(Scalar)
    }

    fn visit_i128<E>(self, _: i128) -> Result<Scalar, E> {
        Ok(Scalar)
    }

    fn visit_u128<E>(self, _: u128) -> Result<Scalar, E> {
        Ok(Scalar)
    }

    fn visit_f64<E>(self, _: f64) -> Result<Scalar, E> {
        Ok(Scalar)
    }

    fn visit_unit<E>(self) -> Result<Scalar, E> {
        Ok(Scalar)
    }

    fn visit_none<E>(self) -> Result<Scalar, E> {
        Ok(Scalar)
    }
}
