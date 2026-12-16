//! The stable codes of the warnings a run gives, such as
//! `W_INVALID_CHECK_DIGIT`. The reference list of the documentation is
//! generated from [`WarningCode`], so the two cannot drift apart.

use strum::{EnumIter, EnumMessage, IntoEnumIterator, IntoStaticStr};

/// Where in a run a warning comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WarningStage {
    /// A pack checking a value of a record.
    Normalize,
    /// Comparing records.
    Match,
}

impl WarningStage {
    /// Its name in the reference list.
    pub fn title(self) -> &'static str {
        match self {
            Self::Normalize => "Normalization",
            Self::Match => "Matching",
        }
    }
}

/// A warning a run gives. Its code, from [`WarningCode::code`], never
/// changes once released; the message that comes with a warning may.
///
/// Packs give their warnings in lower case without the prefix, such as
/// `invalid_check_digit`, which [`WarningCode::from_pack`] reads.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, EnumIter, IntoStaticStr, EnumMessage,
)]
pub enum WarningCode {
    /// The check digit or letter does not match the rest of the value: it
    /// was mistyped or made up.
    #[strum(
        serialize = "W_INVALID_CHECK_DIGIT",
        message = "The check digit or letter does not match the rest of the value: it was mistyped or made up."
    )]
    InvalidCheckDigit,
    /// The value looks right but has no check digit or letter at all.
    #[strum(
        serialize = "W_MISSING_CHECK_DIGIT",
        message = "The value looks right but has no check digit or letter at all."
    )]
    MissingCheckDigit,
    /// The value has none of the formats the pack knows.
    #[strum(
        serialize = "W_UNKNOWN_FORMAT",
        message = "The value has none of the formats the pack knows for its type."
    )]
    UnknownFormat,
    /// The value has a known format but too many or too few digits.
    #[strum(
        serialize = "W_INVALID_LENGTH",
        message = "The value has a known format but too many or too few digits."
    )]
    InvalidLength,
    /// The value is a filler such as all zeros, not a real one.
    #[strum(
        serialize = "W_PLACEHOLDER",
        message = "The value is a filler such as all zeros or 12345678, not a real one. It can pass the check digit, so it is never valid for matching."
    )]
    Placeholder,
    /// The value is of a kind the attribute does not take.
    #[strum(
        serialize = "W_UNEXPECTED_KIND",
        message = "The value is of a kind the attribute does not take, such as a person's tax id where only companies are expected."
    )]
    UnexpectedKind,
    /// The value belongs to another country than the pack's.
    #[strum(
        serialize = "W_FOREIGN_COUNTRY",
        message = "The value belongs to another country than the pack's, such as a phone with a foreign country code, or a record whose country has no pack in the project."
    )]
    ForeignCountry,
    /// The country attribute holds something that is not a country.
    #[strum(
        serialize = "W_UNKNOWN_COUNTRY",
        message = "The country attribute of the record holds a value Fita cannot read as a country, so the record uses the packs of its source or project."
    )]
    UnknownCountry,
    /// The value names a bank the pack does not know.
    #[strum(
        serialize = "W_UNKNOWN_BANK",
        message = "The value names a bank, by its code or its BIC, that the pack does not know in its country."
    )]
    UnknownBank,
    /// The value is written like a date, but that day does not exist.
    #[strum(
        serialize = "W_INVALID_DATE",
        message = "The value is written like a date, but that day does not exist, such as the 31st of February."
    )]
    InvalidDate,
    /// The amount is in another currency than the pack's.
    #[strum(
        serialize = "W_FOREIGN_CURRENCY",
        message = "The amount is in another currency than the pack's home currency."
    )]
    ForeignCurrency,
    /// The amount names a currency the pack does not know.
    #[strum(
        serialize = "W_UNKNOWN_CURRENCY",
        message = "The amount names a currency the pack does not know."
    )]
    UnknownCurrency,
    /// The amount has decimals its currency does not have.
    #[strum(
        serialize = "W_INVALID_DECIMALS",
        message = "The amount has decimals its currency does not have, such as a fraction of a euro cent."
    )]
    InvalidDecimals,
    /// No pack checked a value that a rule with `valid(x)` needs checked.
    #[strum(
        serialize = "W_NOT_CHECKED",
        message = "A rule with valid(x) skipped the value because no pack checked it: the attribute's type has no validator in the project's packs."
    )]
    NotChecked,
    /// A group of records sharing a rule's key was too large to compare.
    #[strum(
        serialize = "W_BLOCK_TOO_LARGE",
        message = "A group of records sharing the key of a rule was larger than max_block_size, so its records were not compared pair by pair. It usually comes from a value many records share, such as a placeholder; add valid(x) to the rule or raise max_block_size in fita.yaml."
    )]
    BlockTooLarge,
}

impl WarningCode {
    /// The code, such as `W_INVALID_CHECK_DIGIT`.
    pub fn code(self) -> &'static str {
        self.into()
    }

    /// What the warning means, for people.
    pub fn description(self) -> &'static str {
        // Every variant above has a message.
        self.get_message().unwrap_or_default()
    }

    /// The step of the run that gives it.
    pub fn stage(self) -> WarningStage {
        match self {
            Self::BlockTooLarge => WarningStage::Match,
            _ => WarningStage::Normalize,
        }
    }

    /// The warning with the code a pack gives, such as `invalid_check_digit`,
    /// or with its own code.
    pub fn from_pack(code: &str) -> Option<Self> {
        Self::iter().find(|known| {
            let own = known.code();
            own == code
                || own
                    .strip_prefix("W_")
                    .is_some_and(|rest| rest.eq_ignore_ascii_case(code))
        })
    }

    /// The code to show for a code a pack gave: its [`WarningCode`] if
    /// there is one, else the same code in the `W_` form, so a pack newer
    /// than this version of Fita still gives codes of one form.
    pub fn display_code(code: &str) -> String {
        match Self::from_pack(code) {
            Some(known) => known.code().to_string(),
            None if code.starts_with("W_") => code.to_string(),
            None => format!("W_{}", code.to_ascii_uppercase()),
        }
    }

    /// The reference list of every code, in Markdown, grouped by stage.
    pub fn reference_markdown() -> String {
        let mut text = String::from(
            "# Warnings\n\n\
             <!-- Generated from WarningCode in fita-core. Do not edit by hand. -->\n\n\
             A run counts each warning by its code in its summary, with up to three examples: the record, the attribute and the value, masked when the attribute is `personal`. A code never changes once released.\n",
        );
        let mut stage = None;
        for code in Self::iter() {
            if stage != Some(code.stage()) {
                stage = Some(code.stage());
                text.push_str(&format!(
                    "\n## {}\n\n| Code | Meaning |\n|---|---|\n",
                    code.stage().title()
                ));
            }
            text.push_str(&format!("| `{}` | {} |\n", code.code(), code.description()));
        }
        text
    }
}
