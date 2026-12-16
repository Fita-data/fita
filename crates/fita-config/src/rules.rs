//! Parsing of rule conditions and survivorship strategies.
//!
//! Conditions are parsed by `fita-expr`; this module only adapts list entries
//! (see [`crate::entries`]) to it. Survivorship strategies only
//! understand `source(a, b)` and `most_recent` for now, and recognise the
//! rest of the documented names so they can say they are not supported yet.

use fita_core::Strategy;
use fita_expr::{CallError, Condition, ErrorKind, Measure, ParseError, Schema, ValidError};
use fita_normalize::{AttributeType, PackSet};

use crate::entries::{EntryValue, ListEntry};
use crate::model::Domain;

/// Survivorship strategies documented in ARCHITECTURE.md but not supported yet.
const UNSUPPORTED_STRATEGIES: [&str; 2] = ["all", "pinned"];

/// The strategies written by name alone, for suggestions.
const NAMED_STRATEGIES: [(&str, Strategy); 5] = [
    ("most_recent", Strategy::MostRecent),
    ("most_frequent", Strategy::MostFrequent),
    ("valid", Strategy::Valid),
    ("longest", Strategy::Longest),
    ("first_non_empty", Strategy::FirstNonEmpty),
];

/// Result of parsing one entry of a rule's `when` list.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ParsedCondition {
    /// A condition `fita-expr` can evaluate.
    Parsed(Condition),
    /// A documented construct that is not supported yet, by name.
    Unsupported(String),
    /// Not a valid condition. `column` is the column of the problem inside
    /// the condition text, when the problem has one, and `hint` says how to
    /// fix it, when the project knows more than the message.
    Invalid {
        message: String,
        column: Option<usize>,
        hint: Option<String>,
    },
}

/// Result of parsing one survivorship strategy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ParsedStrategy {
    Supported(Strategy),
    Unsupported(String),
    Invalid(String),
}

/// Returns true if `name` can be used as a domain, source or attribute name.
///
/// Names may use letters of any language, digits, `_` and `-`.
pub(crate) fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
}

/// The attributes of a domain as `fita-expr` sees them.
#[derive(Clone, Copy)]
pub(crate) struct DomainSchema<'a> {
    pub domain: &'a Domain,
    /// The packs of the project, or `None` when they have errors.
    pub packs: Option<&'a PackSet>,
}

impl Schema for DomainSchema<'_> {
    fn has_attribute(&self, name: &str) -> bool {
        self.domain.attribute(name).is_some()
    }

    /// An attribute is validated when some pack of the project validates its
    /// type. When the packs have errors, those are reported already, so no
    /// attribute is blamed for them.
    fn is_validated(&self, name: &str) -> bool {
        match (self.domain.attribute(name), self.packs) {
            (Some(attribute), Some(packs)) => packs.validates(attribute.attribute_type),
            (Some(_), None) => true,
            (None, _) => false,
        }
    }

    /// Names and addresses are made of words, so similarity takes the best
    /// of spelling and shared words; codes, emails and text are compared by
    /// spelling; identifiers, amounts and dates only exactly.
    fn similarity_measure(&self, name: &str) -> Result<Measure, String> {
        let Some(attribute) = self.domain.attribute(name) else {
            return Ok(Measure::JaroWinkler);
        };
        match attribute.attribute_type {
            AttributeType::CompanyName | AttributeType::PersonName | AttributeType::Address => {
                Ok(Measure::Words)
            }
            AttributeType::Code | AttributeType::Email | AttributeType::Text => {
                Ok(Measure::JaroWinkler)
            }
            other @ (AttributeType::TaxId
            | AttributeType::Phone
            | AttributeType::Iban
            | AttributeType::Bic
            | AttributeType::Amount
            | AttributeType::Date) => Err(format!(
                "{} values are compared exactly, use equal({name})",
                other.name()
            )),
        }
    }

    fn derived_from(&self, name: &str) -> Option<String> {
        self.domain.attribute(name)?.derived_from.clone()
    }

    fn attribute_names(&self) -> Vec<String> {
        self.domain
            .all_attributes()
            .map(|attribute| attribute.name.clone())
            .collect()
    }
}

impl DomainSchema<'_> {
    /// Names of the attributes `valid()` works on, in declaration order.
    fn validated_attributes(&self) -> Vec<&str> {
        self.domain
            .attributes
            .iter()
            .filter(|attribute| self.is_validated(&attribute.name))
            .map(|attribute| attribute.name.as_str())
            .collect()
    }
}

/// Parses one entry of a `when` list against the attributes of a domain.
pub(crate) fn parse_condition(entry: &ListEntry, schema: DomainSchema) -> ParsedCondition {
    match &entry.value {
        EntryValue::Text { text, .. } => match fita_expr::parse_with(text, &schema) {
            Ok(condition) => ParsedCondition::Parsed(condition),
            Err(ParseError {
                kind: ErrorKind::Call(CallError::Unsupported(function)),
                ..
            }) => ParsedCondition::Unsupported(function),
            Err(ParseError {
                kind: kind @ ErrorKind::Valid(ValidError::NotValidated(_)),
                column,
            }) => {
                let validated = schema.validated_attributes();
                let hint = if validated.is_empty() {
                    format!("no attribute of {} has one", schema.domain.name)
                } else {
                    format!("valid() works on {}", validated.join(", "))
                };
                ParsedCondition::Invalid {
                    message: kind.to_string(),
                    column: Some(column),
                    hint: Some(hint),
                }
            }
            Err(error) => ParsedCondition::Invalid {
                message: error.kind.to_string(),
                column: Some(error.column),
                hint: None,
            },
        },
        EntryValue::Any => ParsedCondition::Unsupported("any".into()),
        EntryValue::Other => ParsedCondition::Invalid {
            message: "a condition must be a text such as equal(tax_id)".into(),
            column: None,
            hint: None,
        },
        EntryValue::Broken(_) => ParsedCondition::Invalid {
            message: SPLIT_BROKEN.into(),
            column: None,
            hint: None,
        },
    }
}

/// Error for a call YAML split at its commas that cannot be rebuilt.
pub(crate) const SPLIT_BROKEN: &str =
    "YAML split this call at its commas and part of it is not text; write the whole call on its own \"- \" line or quote it";

/// Parses one survivorship strategy, such as `source(crm, billing)`.
pub(crate) fn parse_strategy(text: &str) -> ParsedStrategy {
    let text = text.trim();
    if let Some((_, strategy)) = NAMED_STRATEGIES.iter().find(|(name, _)| *name == text) {
        return ParsedStrategy::Supported(strategy.clone());
    }
    if UNSUPPORTED_STRATEGIES.contains(&text) {
        return ParsedStrategy::Unsupported(text.to_string());
    }
    let Some(("source", rest)) = split_call(text) else {
        let name = text.split('(').next().unwrap_or(text).trim();
        let names = NAMED_STRATEGIES
            .iter()
            .map(|(name, _)| *name)
            .chain(["source"]);
        let suggestion = match fita_expr::closest_name(name, names) {
            Some(close) => format!(", did you mean {close:?}?"),
            None => format!(
                "; strategies are {}, source(...)",
                NAMED_STRATEGIES.map(|(name, _)| name).join(", ")
            ),
        };
        return ParsedStrategy::Invalid(format!(
            "unknown survivorship strategy {text:?}{suggestion}"
        ));
    };
    let Some(inner) = rest.strip_suffix(')') else {
        return ParsedStrategy::Invalid(format!("{text:?} is missing a closing parenthesis"));
    };
    let mut sources = Vec::new();
    for name in inner.split(',').map(str::trim) {
        if !is_valid_name(name) {
            return ParsedStrategy::Invalid(format!("{text:?} must list source names"));
        }
        sources.push(name.to_string());
    }
    ParsedStrategy::Supported(Strategy::Source(sources))
}

/// Splits `name(rest` into the function name and everything after `(`.
fn split_call(text: &str) -> Option<(&str, &str)> {
    let (function, rest) = text.split_once('(')?;
    let function = function.trim();
    if function.is_empty() || !function.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
        return None;
    }
    Some((function, rest))
}
