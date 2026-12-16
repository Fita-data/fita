//! `fita sources test`: the first rows of one source, read and normalized
//! as a run would, with nothing written.

use std::collections::BTreeMap;

use fita_config::{Mapping, Project};
use fita_connect::{Detected, RecordStream};
use fita_core::mask_personal;
use serde::Serialize;

use crate::normalize::Normalizer;
use crate::sources::{open, record_options};
use crate::EngineError;

/// Examples shown per attribute.
const EXAMPLES: usize = 5;

/// What the first rows of a source give.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SourceTest {
    /// The source.
    pub source: String,
    /// Its domain.
    pub domain: String,
    /// The columns the reader found.
    pub columns: Vec<String>,
    /// Attribute -> the column, or the columns joined, it comes from.
    pub mapping: BTreeMap<String, String>,
    /// Rows read.
    pub rows_read: u64,
    /// Encoding, separator, sheet and what else the reader found out.
    pub detected: Detected,
    /// Per attribute of the mapping, in its order.
    pub attributes: Vec<AttributeTest>,
    /// Values with each warning code, every attribute together.
    pub warnings_by_code: BTreeMap<String, u64>,
}

/// What the values of one attribute gave.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AttributeTest {
    /// The attribute.
    pub attribute: String,
    /// Records with a value.
    pub values: u64,
    /// Values a pack validated without warnings.
    pub valid: u64,
    /// Whether a pack checks the values of the attribute: false when none
    /// was valid and none had a warning, as no validator ran.
    pub checked: bool,
    /// Values with each warning code.
    pub warnings_by_code: BTreeMap<String, u64>,
    /// The first different values, as read and as normalized, masked when
    /// the attribute is `personal` unless asked otherwise.
    pub examples: Vec<Example>,
    /// Whether the examples are masked.
    pub masked: bool,
}

/// One value as read and as normalized.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Example {
    /// As read from the source.
    pub value: String,
    /// After normalization; `None` when it is empty after it.
    pub normalized: Option<String>,
    /// Its warning codes.
    pub warnings: Vec<String>,
}

/// Reads the first `rows` rows of the source `name` of `project` and
/// normalizes them. Personal values are masked unless `show_personal`.
pub fn test_source(
    project: &Project,
    name: &str,
    rows: u64,
    show_personal: bool,
) -> Result<SourceTest, EngineError> {
    let source = project
        .sources
        .iter()
        .find(|source| source.name == name)
        .ok_or_else(|| EngineError::UnknownSource(name.to_string()))?;
    let domain = project
        .domain(&source.domain)
        .ok_or_else(|| EngineError::UnknownDomain(source.domain.clone()))?;
    let normalizer = Normalizer::new(project, domain, &[source])?;
    let connect = |error| EngineError::Connect {
        source_name: source.name.clone(),
        error,
    };
    let mut reader = open(source, Some(rows)).map_err(connect)?;
    let columns = reader.columns().to_vec();
    let options = record_options(source, Some(rows));
    let mut stream = RecordStream::new(&source.name, reader.as_mut(), &options).map_err(connect)?;

    // In the order of the domain, as the user wrote it.
    let mut attributes: Vec<AttributeTest> = domain
        .attributes
        .iter()
        .map(|attribute| &attribute.name)
        .filter(|name| source.mapping.contains_key(*name))
        .map(|attribute| AttributeTest {
            attribute: attribute.clone(),
            values: 0,
            valid: 0,
            checked: false,
            warnings_by_code: BTreeMap::new(),
            examples: Vec::new(),
            masked: !show_personal
                && domain
                    .attribute(attribute)
                    .is_some_and(|attribute| attribute.personal),
        })
        .collect();
    let mut warnings_by_code: BTreeMap<String, u64> = BTreeMap::new();
    for record in stream.by_ref() {
        let record = record.map_err(connect)?;
        let outcome = normalizer.normalize_one(&record);
        for test in &mut attributes {
            let Some(raw) = record.values.get(&test.attribute) else {
                continue;
            };
            test.values += 1;
            if outcome.record.is_valid(&test.attribute) {
                test.valid += 1;
            }
            let codes = outcome
                .codes
                .get(&test.attribute)
                .cloned()
                .unwrap_or_default();
            for code in &codes {
                *test.warnings_by_code.entry(code.clone()).or_default() += 1;
                *warnings_by_code.entry(code.clone()).or_default() += 1;
            }
            let shown = |value: &str| {
                if test.masked {
                    mask_personal(value)
                } else {
                    value.to_string()
                }
            };
            let example = Example {
                value: shown(raw),
                normalized: outcome.record.value(&test.attribute).map(shown),
                warnings: codes,
            };
            if test.examples.len() < EXAMPLES && !test.examples.contains(&example) {
                test.examples.push(example);
            }
        }
    }
    let stats = stream.finish();
    for test in &mut attributes {
        test.checked = test.valid > 0 || !test.warnings_by_code.is_empty();
    }
    Ok(SourceTest {
        source: source.name.clone(),
        domain: source.domain.clone(),
        columns,
        mapping: source
            .mapping
            .iter()
            .map(|(attribute, mapping)| {
                let from = match mapping {
                    Mapping::Column(column) => column.clone(),
                    Mapping::Concat { columns, separator } => {
                        format!("{} joined with {separator:?}", columns.join(" + "))
                    }
                };
                (attribute.clone(), from)
            })
            .collect(),
        rows_read: stats.rows_read,
        detected: stats.detected,
        attributes,
        warnings_by_code,
    })
}
