use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// Type of a domain attribute. It decides how values are normalized.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttributeType {
    /// Tax identification number, such as a Spanish NIF or CIF.
    TaxId,
    /// Name of a company.
    CompanyName,
    /// Name of a person.
    PersonName,
    /// Postal address.
    Address,
    /// Phone number.
    Phone,
    /// Email address.
    Email,
    /// Bank account number.
    Iban,
    /// Bank identifier code, also called SWIFT code.
    Bic,
    /// Money amount.
    Amount,
    /// Calendar date.
    Date,
    /// Short code, such as a country or customer group.
    Code,
    /// Free text.
    Text,
}

impl AttributeType {
    /// Every known type, in the order used in documentation.
    pub const ALL: [AttributeType; 12] = [
        AttributeType::TaxId,
        AttributeType::CompanyName,
        AttributeType::PersonName,
        AttributeType::Address,
        AttributeType::Phone,
        AttributeType::Email,
        AttributeType::Iban,
        AttributeType::Bic,
        AttributeType::Amount,
        AttributeType::Date,
        AttributeType::Code,
        AttributeType::Text,
    ];

    /// Tells whether normalized values of this type keep the case they were
    /// written in. Names and tax ids are upper cased, emails lower cased, and
    /// phones, IBANs and BICs have one case, so for them case never matters.
    pub fn keeps_case(self) -> bool {
        match self {
            AttributeType::Address
            | AttributeType::Amount
            | AttributeType::Date
            | AttributeType::Code
            | AttributeType::Text => true,
            AttributeType::TaxId
            | AttributeType::CompanyName
            | AttributeType::PersonName
            | AttributeType::Phone
            | AttributeType::Email
            | AttributeType::Iban
            | AttributeType::Bic => false,
        }
    }

    /// Name used in configuration files, such as `tax_id`.
    pub fn name(self) -> &'static str {
        match self {
            AttributeType::TaxId => "tax_id",
            AttributeType::CompanyName => "company_name",
            AttributeType::PersonName => "person_name",
            AttributeType::Address => "address",
            AttributeType::Phone => "phone",
            AttributeType::Email => "email",
            AttributeType::Iban => "iban",
            AttributeType::Bic => "bic",
            AttributeType::Amount => "amount",
            AttributeType::Date => "date",
            AttributeType::Code => "code",
            AttributeType::Text => "text",
        }
    }
}

impl fmt::Display for AttributeType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Error returned when parsing a type name that does not exist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownAttributeType(pub String);

impl fmt::Display for UnknownAttributeType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let known: Vec<&str> = AttributeType::ALL.iter().map(|t| t.name()).collect();
        write!(
            f,
            "unknown attribute type {:?}, expected one of: {}",
            self.0,
            known.join(", ")
        )
    }
}

impl std::error::Error for UnknownAttributeType {}

impl FromStr for AttributeType {
    type Err = UnknownAttributeType;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        AttributeType::ALL
            .into_iter()
            .find(|t| t.name() == name)
            .ok_or_else(|| UnknownAttributeType(name.to_string()))
    }
}
