use crate::AttributeType;

/// Why a set of packs cannot be run. Raised when the [`PackSet`](crate::PackSet)
/// is built, before any value is normalized.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PackError {
    /// The same pack is listed more than once.
    #[error("pack {0:?} is listed more than once")]
    DuplicatePack(String),
    /// A pack names a normalizer that was not given to the [`PackSet`](crate::PackSet).
    #[error(
        "pack {pack:?}: {attribute_type} normalizer {name:?} does not exist, {}",
        expected("normalizers", known)
    )]
    UnknownNormalizer {
        /// Pack that names it.
        pack: String,
        /// Attribute type it was named for.
        attribute_type: AttributeType,
        /// The unknown name.
        name: String,
        /// Names of the normalizers that exist.
        known: Vec<String>,
    },
    /// A pack names a validator that was not given to the [`PackSet`](crate::PackSet).
    #[error(
        "pack {pack:?}: {attribute_type} validator {name:?} does not exist, {}",
        expected("validators", known)
    )]
    UnknownValidator {
        /// Pack that names it.
        pack: String,
        /// Attribute type it was named for.
        attribute_type: AttributeType,
        /// The unknown name.
        name: String,
        /// Names of the validators that exist.
        known: Vec<String>,
    },
    /// A pack names a claim that was not given to the [`PackSet`](crate::PackSet).
    #[error(
        "pack {pack:?}: {attribute_type} claim {name:?} does not exist, {}",
        expected("claims", known)
    )]
    UnknownClaim {
        /// Pack that names it.
        pack: String,
        /// Attribute type it was named for.
        attribute_type: AttributeType,
        /// The unknown name.
        name: String,
        /// Names of the claims that exist.
        known: Vec<String>,
    },
    /// A prefix to strip is empty once normalized, so it would match every value.
    #[error("pack {pack:?}: {attribute_type} prefix {prefix:?} is empty after normalizing")]
    EmptyPrefix {
        /// Pack that declares it.
        pack: String,
        /// Attribute type it was declared for.
        attribute_type: AttributeType,
        /// The prefix as written in the pack.
        prefix: String,
    },
}

fn expected(kind: &str, known: &[String]) -> String {
    if known.is_empty() {
        return format!("no {kind} are available");
    }
    format!("expected one of: {}", known.join(", "))
}

/// Why the kinds required for an attribute cannot be checked. Raised when a
/// project is loaded, before any value is normalized.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum KindError {
    /// No pack has a validator for the attribute type, so nothing reports kinds.
    #[error("no pack validates {0}, so its kinds cannot be required")]
    NoValidator(AttributeType),
    /// The validator never reports this kind.
    #[error("unknown {attribute_type} kind {kind:?}, {}", expected("kinds", known))]
    UnknownKind {
        /// Attribute type of the attribute.
        attribute_type: AttributeType,
        /// The kind as written.
        kind: String,
        /// Every kind the validator reports.
        known: Vec<String>,
    },
}
