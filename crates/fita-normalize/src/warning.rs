//! Warnings raised while normalizing a value.

use serde::{Deserialize, Serialize};

/// A problem found in a value. It never changes the value and never repeats
/// it, so it is safe to log for `personal` attributes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Warning {
    /// Stable code, such as `invalid_check_digit`.
    pub code: String,
    /// Short explanation for people.
    pub message: String,
    /// ISO 3166-1 code of the country the value belongs to, when a pack says
    /// it is not its own, such as `DE` for a German IBAN in a Spanish project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
}

impl Warning {
    /// Builds a warning from its code and message.
    pub fn new(code: &str, message: &str) -> Self {
        Self {
            code: code.to_string(),
            message: message.to_string(),
            country: None,
        }
    }
}

/// A normalized value with its warnings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Normalized {
    /// Same value that [`normalize_value`](crate::normalize_value) returns.
    pub value: String,
    /// Problems found in the value. Empty values have none.
    pub warnings: Vec<Warning>,
    /// The kind the pack validator recognised, such as `cif`, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// The pack that normalized and checked the value: the home pack, or the
    /// pack that claimed it. `None` when no pack ran.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pack: Option<String>,
    /// Whether a pack validator checked the value. Without a validator a
    /// value has no warnings, but it is not known to be valid either.
    #[serde(default)]
    pub validated: bool,
}

impl Normalized {
    /// Tells whether the value is known to be valid: it is not empty, a
    /// validator checked it and found no problem.
    pub fn is_valid(&self) -> bool {
        self.validated && self.warnings.is_empty() && !self.value.is_empty()
    }
}
