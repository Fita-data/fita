//! Suggests how the columns of a new source map to domain attributes, for
//! `fita init --from`, `fita sources add` and `fita sources test`.
//!
//! Each column is judged by its name, looked up in a dictionary of column
//! names in Spanish, Catalan, English, Portuguese, French and German
//! (`data/column_synonyms.csv`), and by its values, checked with the
//! project's packs. Values win over a name that is not in the dictionary,
//! and confirm or rule out one that is.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::OnceLock;

use fita_config::Domain;
use fita_connect::{ConnectError, RowReader};
use fita_normalize::{fold, AttributeSpec, AttributeType, PackSet};
use serde::Serialize;

/// Rows read to suggest a mapping.
pub const SAMPLE_ROWS: usize = 1_000;

/// Share of the non empty values of a column that must look like a type
/// for its values to say the column is of that type.
const CONTENT_THRESHOLD: f64 = 0.6;

/// The dictionary of column names: `synonym,attribute_type,attribute_name`.
const SYNONYMS: &str = include_str!("../data/column_synonyms.csv");

/// The first rows of a source.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sample {
    /// Column names, as the reader gives them.
    pub columns: Vec<String>,
    /// One value per column for each row; `None` when empty.
    pub rows: Vec<Vec<Option<String>>>,
}

impl Sample {
    /// Reads up to `limit` rows of `reader`.
    pub fn read(reader: &mut dyn RowReader, limit: usize) -> Result<Self, ConnectError> {
        let columns = reader.columns().to_vec();
        let mut rows = Vec::new();
        while rows.len() < limit {
            match reader.next_row()? {
                Some(row) => rows.push(row.values),
                None => break,
            }
        }
        Ok(Self { columns, rows })
    }

    /// The non empty values of the column at `index`.
    fn values(&self, index: usize) -> impl Iterator<Item = &str> {
        self.rows
            .iter()
            .filter_map(move |row| row.get(index).and_then(|value| value.as_deref()))
    }
}

/// How the columns of a source could map to attributes.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MappingSuggestion {
    /// The columns that map to an attribute, in column order.
    pub columns: Vec<ColumnSuggestion>,
    /// The columns left out of the mapping, with why.
    pub not_mapped: Vec<NotMapped>,
    /// The column with a unique id per row, or `None` to use the row number
    /// (`key: _row`).
    pub key: Option<String>,
    /// The column with the date each record last changed, if one is found.
    pub modified_at: Option<String>,
    /// Things to tell the user about the suggestion.
    pub warnings: Vec<String>,
}

/// A column mapped to an attribute.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ColumnSuggestion {
    /// The column of the source.
    pub column: String,
    /// The attribute it maps to.
    pub attribute: String,
    /// The type of the attribute.
    #[serde(rename = "type")]
    pub attribute_type: AttributeType,
    /// How sure the suggestion is, from 0 to 1.
    pub confidence: f64,
    /// Why, for people, such as `column name and 98% of values`.
    pub reason: String,
}

/// A column left out of the mapping.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NotMapped {
    /// The column of the source.
    pub column: String,
    /// Why it is left out.
    pub reason: String,
}

/// What the dictionary says about a column name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Meaning {
    /// An attribute of this type and name.
    Attribute(AttributeType, &'static str),
    /// The date a record last changed.
    Modified,
    /// The date a record was created, used when there is no other date.
    Created,
    /// An id of the row.
    Key,
}

/// The dictionary, by normalized column name.
fn synonyms() -> &'static BTreeMap<String, Meaning> {
    static SYNONYMS_BY_NAME: OnceLock<BTreeMap<String, Meaning>> = OnceLock::new();
    SYNONYMS_BY_NAME.get_or_init(|| {
        let mut by_name = BTreeMap::new();
        for line in SYNONYMS.lines().skip(1) {
            let mut fields = line.split(',');
            let (Some(synonym), Some(kind), Some(name)) =
                (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            let meaning = match (kind, name) {
                ("key", _) => Meaning::Key,
                ("date", "modified_at") => Meaning::Modified,
                ("date", "created_at") => Meaning::Created,
                // The file is part of the program, so its names live as
                // long as it does.
                (kind, name) => match kind.parse::<AttributeType>() {
                    Ok(attribute_type) => Meaning::Attribute(attribute_type, name),
                    Err(_) => continue,
                },
            };
            // The first line of a name wins.
            by_name.entry(column_key(synonym)).or_insert(meaning);
        }
        by_name
    })
}

/// Words that say which of several addresses, names or emails a column
/// holds, not what it holds: `Billing Street` is a street and
/// `direccion_fiscal` an address. `postal` is not one of them, as
/// `Postal Code` without it would be a code of the row.
const QUALIFIERS: [&str; 21] = [
    "billing",
    "shipping",
    "mailing",
    "delivery",
    "invoice",
    "invoicing",
    "main",
    "primary",
    "legal",
    "registered",
    "fiscal",
    "envio",
    "facturacion",
    "entrega",
    "principal",
    "social",
    "de",
    "del",
    "la",
    "el",
    "the",
];

/// What the dictionary says about `column`: by its whole name, else by its
/// words without [`QUALIFIERS`], so `Billing City` is a city.
fn meaning(column: &str) -> Option<Meaning> {
    let dictionary = synonyms();
    if let Some(meaning) = dictionary.get(&column_key(column)) {
        return Some(*meaning);
    }
    let words: Vec<String> = fold(column)
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    let kept: Vec<&str> = words
        .iter()
        .map(String::as_str)
        .filter(|word| !QUALIFIERS.contains(word))
        .collect();
    if kept.is_empty() || kept.len() == words.len() {
        return None;
    }
    dictionary.get(&kept.concat()).copied()
}

/// A column name as the dictionary looks it up: lower case, without
/// accents, spaces or signs. `Código Postal` and `codigo_postal` are both
/// `codigopostal`.
pub fn column_key(name: &str) -> String {
    fold(name)
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// The types whose values can be told apart by looking at them, in the
/// order they are tried, with the attribute name a column of that type gets
/// when its name says nothing.
const CONTENT_TYPES: [(AttributeType, &str); 7] = [
    (AttributeType::Email, "email"),
    (AttributeType::Iban, "iban"),
    (AttributeType::TaxId, "tax_id"),
    (AttributeType::Phone, "phone"),
    (AttributeType::Bic, "bic"),
    (AttributeType::Date, "date"),
    (AttributeType::Code, "postcode"),
];

/// Whether the values were judged by their name too or only by their content.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Named {
    /// The column name already says the type.
    Yes,
    /// Nothing but the values says it.
    No,
}

/// Share of `values` that look like `attribute_type`, and how many values
/// there were.
fn share_like(
    packs: &PackSet,
    attribute_type: AttributeType,
    values: &[&str],
    named: Named,
) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let spec = AttributeSpec::from(attribute_type);
    let good = values
        .iter()
        .filter(|value| match attribute_type {
            AttributeType::Email => looks_like_email(value),
            // Five digits, as postcodes are in most countries of the packs.
            // Under a postcode name four do too: a postcode kept as a number
            // loses its leading zero, as `08001` becomes `8001`. Alone, four
            // digits are more often a year or an amount.
            AttributeType::Code => {
                let digits = value.len() == 5 || (named == Named::Yes && value.len() == 4);
                digits && value.chars().all(|c| c.is_ascii_digit())
            }
            _ => {
                let normalized = packs.normalize_attribute(&spec, value);
                let clean = normalized.validated && normalized.warnings.is_empty();
                match attribute_type {
                    // The pack writes a phone it accepts in E.164.
                    AttributeType::Phone => clean && normalized.value.starts_with('+'),
                    _ => clean,
                }
            }
        })
        .count();
    good as f64 / values.len() as f64
}

/// Share of values with a legal form, such as `SL`, at which a column
/// named for people holds companies: customers that are companies and
/// self-employed people in one column, as online shops keep them.
const LEGAL_FORM_THRESHOLD: f64 = 0.2;

/// Share of `values` that end in a legal form the packs know.
fn share_with_legal_form(packs: &PackSet, values: &[&str]) -> f64 {
    let with_form = values
        .iter()
        .filter(|value| {
            packs
                .derived_values(AttributeType::CompanyName, value)
                .iter()
                .any(|(part, _)| *part == "legal_form")
        })
        .count();
    with_form as f64 / values.len() as f64
}

/// `local@domain.tld` without spaces.
fn looks_like_email(value: &str) -> bool {
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !value.contains(char::is_whitespace)
        && !domain.contains('@')
        && domain
            .split_once('.')
            .is_some_and(|(name, tld)| !name.is_empty() && tld.len() >= 2)
}

/// The type the values of a column look like, if enough of them do, and
/// its share.
fn content_type(packs: &PackSet, values: &[&str]) -> Option<(AttributeType, &'static str, f64)> {
    let mut best: Option<(AttributeType, &'static str, f64)> = None;
    for (attribute_type, name) in CONTENT_TYPES {
        let share = share_like(packs, attribute_type, values, Named::No);
        if share >= CONTENT_THRESHOLD && best.is_none_or(|(_, _, most)| share > most) {
            best = Some((attribute_type, name, share));
        }
    }
    best
}

fn percent(share: f64) -> String {
    format!("{}%", (share * 100.0).round())
}

fn round(confidence: f64) -> f64 {
    (confidence * 100.0).round() / 100.0
}

/// Suggests how the columns of `sample` map to attributes, checking their
/// values with `packs`.
pub fn suggest_mapping(sample: &Sample, packs: &PackSet) -> MappingSuggestion {
    let mut columns = Vec::new();
    let mut not_mapped = Vec::new();
    let mut warnings = Vec::new();
    let mut key_candidates = Vec::new();
    let mut modified = None;
    let mut created = None;

    for (index, column) in sample.columns.iter().enumerate() {
        let values: Vec<&str> = sample.values(index).collect();
        let by_name = meaning(column);
        let leave = |reason: &str| NotMapped {
            column: column.clone(),
            reason: reason.to_string(),
        };
        let suggestion = match by_name {
            Some(Meaning::Key) => {
                key_candidates.push(index);
                not_mapped.push(leave("an id of the row"));
                continue;
            }
            Some(Meaning::Modified) => {
                modified.get_or_insert(column.clone());
                not_mapped.push(leave("the date the record last changed"));
                continue;
            }
            Some(Meaning::Created) => {
                created.get_or_insert(column.clone());
                not_mapped.push(leave("the date the record was created"));
                continue;
            }
            Some(Meaning::Attribute(attribute_type, name)) => {
                by_name_and_content(packs, column, attribute_type, name, &values)
            }
            None => by_content(packs, column, &values),
        };
        match suggestion {
            Ok(suggestion) => columns.push(suggestion),
            Err(reason) => not_mapped.push(NotMapped {
                column: column.clone(),
                reason,
            }),
        }
    }

    keep_best_per_attribute(&mut columns, &mut not_mapped, &mut warnings);
    let key = key_candidates
        .into_iter()
        .find(|&index| is_unique(sample, index))
        .map(|index| sample.columns[index].clone());
    if key.is_none() {
        warnings.push(
            "rows have no unique id; using the row number, which changes if rows are reordered"
                .to_string(),
        );
    }
    not_mapped.sort_by_key(|entry| sample.columns.iter().position(|c| *c == entry.column));
    MappingSuggestion {
        columns,
        not_mapped,
        key,
        modified_at: modified.or(created),
        warnings,
    }
}

/// A column whose name is in the dictionary: its values confirm the type,
/// point to another, or rule the column out.
fn by_name_and_content(
    packs: &PackSet,
    column: &str,
    attribute_type: AttributeType,
    name: &str,
    values: &[&str],
) -> Result<ColumnSuggestion, String> {
    let suggestion = |attribute_type, name: &str, confidence, reason: String| ColumnSuggestion {
        column: column.to_string(),
        attribute: name.to_string(),
        attribute_type,
        confidence: round(confidence),
        reason,
    };
    if attribute_type == AttributeType::PersonName && !values.is_empty() {
        let share = share_with_legal_form(packs, values);
        if share >= LEGAL_FORM_THRESHOLD {
            return Ok(suggestion(
                AttributeType::CompanyName,
                "legal_name",
                0.7,
                format!(
                    "the name says person_name, but {} of values have a legal form",
                    percent(share)
                ),
            ));
        }
    }
    let checkable = CONTENT_TYPES
        .iter()
        .any(|(checked, _)| *checked == attribute_type)
        && !(attribute_type == AttributeType::Code && name != "postcode");
    if !checkable {
        return Ok(suggestion(
            attribute_type,
            name,
            0.7,
            "column name".to_string(),
        ));
    }
    if values.is_empty() {
        return Ok(suggestion(
            attribute_type,
            name,
            0.5,
            "column name; no values to check".to_string(),
        ));
    }
    let share = share_like(packs, attribute_type, values, Named::Yes);
    if share >= CONTENT_THRESHOLD {
        return Ok(suggestion(
            attribute_type,
            name,
            0.8 + 0.2 * share,
            format!("column name and {} of values", percent(share)),
        ));
    }
    match content_type(packs, values) {
        Some((other, other_name, other_share)) => Ok(suggestion(
            other,
            other_name,
            0.6 * other_share,
            format!(
                "{} of values are {}, though the name says {}",
                percent(other_share),
                other.name(),
                attribute_type.name()
            ),
        )),
        None => Err(format!(
            "the name says {}, but only {} of values are",
            attribute_type.name(),
            percent(share)
        )),
    }
}

/// A column whose name is not in the dictionary: only its values tell.
fn by_content(packs: &PackSet, column: &str, values: &[&str]) -> Result<ColumnSuggestion, String> {
    match content_type(packs, values) {
        // A date column with an unknown name is not an attribute of a
        // golden record, and may not be the date records changed.
        Some((AttributeType::Date, _, _)) => Err("dates of unknown meaning".to_string()),
        Some((attribute_type, name, share)) => Ok(ColumnSuggestion {
            column: column.to_string(),
            attribute: name.to_string(),
            attribute_type,
            confidence: round(0.9 * share),
            reason: format!("{} of values", percent(share)),
        }),
        None if values.is_empty() => Err("no values".to_string()),
        None => Err("name and values not recognised".to_string()),
    }
}

/// Keeps one column per attribute, the most confident; ties go to the
/// first column.
fn keep_best_per_attribute(
    columns: &mut Vec<ColumnSuggestion>,
    not_mapped: &mut Vec<NotMapped>,
    warnings: &mut Vec<String>,
) {
    let mut best: BTreeMap<&str, (usize, f64)> = BTreeMap::new();
    for (index, column) in columns.iter().enumerate() {
        let entry = best
            .entry(column.attribute.as_str())
            .or_insert((index, column.confidence));
        if column.confidence > entry.1 {
            *entry = (index, column.confidence);
        }
    }
    let keep: HashSet<usize> = best.values().map(|(index, _)| *index).collect();
    let mut index = 0;
    columns.retain(|column| {
        let kept = keep.contains(&index);
        index += 1;
        if !kept {
            warnings.push(format!(
                "column {:?} also looks like {}; only one column maps to an attribute, so it is left out",
                column.column, column.attribute
            ));
            not_mapped.push(NotMapped {
                column: column.column.clone(),
                reason: format!("another column maps to {}", column.attribute),
            });
        }
        kept
    });
}

/// Whether every row has a value in the column, and no two the same.
fn is_unique(sample: &Sample, index: usize) -> bool {
    let mut seen = HashSet::new();
    !sample.rows.is_empty()
        && sample.rows.iter().all(|row| match row.get(index) {
            Some(Some(value)) => seen.insert(value.as_str()),
            _ => false,
        })
}

/// An attribute a source brings that its domain does not have yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NewAttribute {
    /// Its name.
    pub name: String,
    /// Its type.
    #[serde(rename = "type")]
    pub attribute_type: AttributeType,
}

impl MappingSuggestion {
    /// Fits the suggestion to `domain`, for a second source of it: each
    /// column maps to the domain's attribute of the same name and type, or
    /// else to its first attribute of that type not mapped yet. Returns the
    /// attributes the domain lacks, which the caller adds; each one also
    /// gets a warning.
    pub fn fit_to(&mut self, domain: &Domain) -> Vec<NewAttribute> {
        let attributes: Vec<NewAttribute> = domain
            .attributes
            .iter()
            .map(|attribute| NewAttribute {
                name: attribute.name.clone(),
                attribute_type: attribute.attribute_type,
            })
            .collect();
        self.fit_to_attributes(&domain.name, &attributes)
    }

    /// Like [`fit_to`](Self::fit_to), for a domain given by its name and
    /// attributes, such as one not written yet.
    pub fn fit_to_attributes(
        &mut self,
        domain: &str,
        attributes: &[NewAttribute],
    ) -> Vec<NewAttribute> {
        let mut taken: BTreeSet<String> = BTreeSet::new();
        let mut new = Vec::new();
        for column in &mut self.columns {
            let same = attributes.iter().find(|attribute| {
                attribute.name == column.attribute
                    && attribute.attribute_type == column.attribute_type
            });
            let same_type = || {
                attributes.iter().find(|attribute| {
                    attribute.attribute_type == column.attribute_type
                        && !taken.contains(&attribute.name)
                })
            };
            match same.or_else(same_type) {
                Some(attribute) => column.attribute = attribute.name.clone(),
                None => {
                    self.warnings.push(format!(
                        "attribute {:?} ({}) is new in domain {:?} and is added to it",
                        column.attribute,
                        column.attribute_type.name(),
                        domain
                    ));
                    new.push(NewAttribute {
                        name: column.attribute.clone(),
                        attribute_type: column.attribute_type,
                    });
                }
            }
            taken.insert(column.attribute.clone());
        }
        new
    }
}
