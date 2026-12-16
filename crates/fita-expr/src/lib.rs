//! The rule expression language: parses rule conditions and evaluates them
//! on a pair of normalized records.
//!
//! The language is deliberately small. A condition reads only the two records
//! it is given: no loops, no variables, nothing outside the records, so a rule
//! can never hang the engine or leak data.
//!
//! ```
//! use fita_expr::{parse, Condition};
//!
//! let attributes = ["tax_id", "postcode"];
//! let condition = parse("equal(tax_id)", |name| attributes.contains(&name)).unwrap();
//! assert_eq!(condition, Condition::Equal("tax_id".into()));
//!
//! let error = parse("equal(tax_id", |name| attributes.contains(&name)).unwrap_err();
//! assert_eq!(error.column, 13);
//! assert_eq!(error.to_string(), "column 13: expected \",\" or \")\", found the end of the condition");
//! ```
//!
//! # Syntax
//!
//! A condition is a function call, optionally compared with a number:
//! `equal(tax_id)`, `similarity(legal_name) >= 0.85`. Arguments are names,
//! plain decimal numbers or texts in single or double quotes. Names use
//! letters of any language, digits, `_` and `-`. Errors carry the 1-based
//! column, counted in characters, where the problem starts.
//!
//! # Functions
//!
//! | Function | Holds when |
//! | --- | --- |
//! | `equal(attribute)` | both records have a value and the values are the same |
//! | `different(attribute)` | both records have a value and the values are not the same |
//! | `empty(attribute)` | at least one record has no value, so they cannot be compared |
//! | `valid(attribute)` | both records have a value that a validator checked and found no problem in |
//! | `prefix(attribute, n)` | both records have a value and the first `n` characters are the same |
//! | `suffix(attribute, n)` | both records have a value and the last `n` characters are the same |
//! | `contains(attribute, 'text')` | both values contain the text as whole words |
//! | `in_list(attribute, a, b, ...)` | both values are in the list |
//!
//! Functions that give a number are compared with one, as in
//! `similarity(name) >= 0.85`, and hold only when both records have a value:
//!
//! | Function | Gives |
//! | --- | --- |
//! | `jaro_winkler(attribute)` | how close the spellings are, from 0 to 1 |
//! | `token_set(attribute)` | the share of the words of the value with fewer words that the other has, from 0 to 1 |
//! | `levenshtein(attribute)` | how many single character edits turn one value into the other; lower is closer |
//! | `similarity(attribute)` | the measure that fits the attribute, from 0 to 1, chosen by [`Schema::similarity_measure`] |
//!
//! `contains` finds the text where it does not start or end in the middle of
//! a word, so `'SL'` is in `INVENTADOS SL` but not in `SLOVAK`. `in_list`
//! keeps values as written, so `08001` keeps its leading zero.
//!
//! `prefix` and `suffix` count characters, not bytes. A value shorter than
//! `n` is used whole, so two identical short values still match, as they do
//! when `prefix(x, n)` is a blocking key.
//!
//! For any attribute, exactly one of `equal`, `different` and `empty` holds.
//! `valid` reads [`fita_core::RecordView::is_valid`], filled during
//! normalization; it is an error on an attribute no validator checks.
//!
//! `phonetic` and `distance_km` parse, and are then reported as
//! [`CallError::Unsupported`] so callers can skip the rule with a warning.
//!
//! # Layout
//!
//! `syntax/` turns the text into a call, `functions/` has one folder per
//! function, which builds its [`Condition`] and evaluates it, and `expr/`
//! holds the compiled form and the reasoning about conditions together. See
//! the `functions` module for how to add a function.
//!
//! Values are compared as they come out of normalization, so `equal` sees
//! `+34600000001` and `600 000 001` as the same phone once normalized, and
//! without regard to upper and lower case, so `Madrid` and `MADRID` are the
//! same city. A [`CaseSensitive`] set, given to [`Expr::evaluate_with`],
//! names the attributes that compare with their case. Stored values keep
//! their case.
//!
//! # Combining conditions
//!
//! A `when` list means every condition must hold: [`Expr::All`].

mod error;
mod expr;
mod functions;
mod syntax;

pub use error::{
    ArgumentError, CallError, ContainsError, ErrorKind, ParseError, ScoreError, SimilarityError,
    SyntaxError, ValidError,
};
pub use expr::{
    CaseSensitive, Comparison, Condition, ConditionTrace, Expr, Key, Operator, SideTrace,
};
pub use functions::names as function_names;
pub use functions::score::ScoreFunction;
pub use functions::similarity::Measure;
pub use functions::suggest::closest as closest_name;

/// What the parser needs to know about the attributes of the records a
/// condition will run on. See [`parse_with`].
pub trait Schema {
    /// Tells whether `name` is an attribute.
    fn has_attribute(&self, name: &str) -> bool;

    /// Tells whether a validator checks the values of attribute `name`, so
    /// `valid(name)` can hold.
    fn is_validated(&self, name: &str) -> bool;

    /// The attribute `name` derives from, if it is a derived attribute such
    /// as `legal_name.core`. Derived attributes are never validated.
    fn derived_from(&self, _name: &str) -> Option<String> {
        None
    }

    /// Every attribute name, to suggest one when a name is misspelled.
    /// Without names there are no suggestions.
    fn attribute_names(&self) -> Vec<String> {
        Vec::new()
    }

    /// The measure `similarity(name)` uses for attribute `name`, or why it
    /// cannot compare it, such as "tax ids are compared exactly". Without an
    /// answer, Jaro-Winkler.
    fn similarity_measure(&self, _name: &str) -> Result<Measure, String> {
        Ok(Measure::JaroWinkler)
    }
}

/// Parses one condition, such as `equal(tax_id)`.
///
/// `is_attribute` tells whether a name is an attribute of the records the
/// condition will run on; any other name is an error. Every attribute counts
/// as validated; use [`parse_with`] when some are not. Returns the first
/// problem found, with its column.
pub fn parse(text: &str, is_attribute: impl Fn(&str) -> bool) -> Result<Condition, ParseError> {
    parse_with(text, &Attributes(is_attribute))
}

/// Parses one condition against `schema`: unknown names are an error, and
/// so is `valid` on an attribute no validator checks. Returns the first
/// problem found, with its column.
pub fn parse_with(text: &str, schema: &dyn Schema) -> Result<Condition, ParseError> {
    let syntax = syntax::parse(text)?;
    functions::resolve(syntax, schema)
}

/// A schema that only knows which names are attributes.
struct Attributes<F>(F);

impl<F: Fn(&str) -> bool> Schema for Attributes<F> {
    fn has_attribute(&self, name: &str) -> bool {
        (self.0)(name)
    }

    fn is_validated(&self, _name: &str) -> bool {
        true
    }
}
