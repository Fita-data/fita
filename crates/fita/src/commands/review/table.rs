//! The values of the two records of a pair, side by side, one row per
//! attribute of the domain, with the rows whose values differ marked.

use fita_config::Domain;
use fita_core::NormalizedRecord;

/// Marks the rows whose values differ.
pub(super) const DIFFERENT: &str = "*";

/// Shown for a value one record has and the other does not.
const EMPTY: &str = "(empty)";

/// One row: a name, the two values, and whether they differ.
struct Row {
    name: String,
    left: String,
    right: String,
    differs: bool,
}

/// The lines of the table of `left` and `right`, indented by two spaces:
/// a header with the record keys, then the attributes either record has,
/// in the order of the domain.
pub(super) fn lines(
    domain: &Domain,
    left: &NormalizedRecord,
    right: &NormalizedRecord,
) -> Vec<String> {
    let mut rows = vec![Row {
        name: "attribute".into(),
        left: left.key.to_string(),
        right: right.key.to_string(),
        differs: false,
    }];
    for attribute in &domain.attributes {
        let (a, b) = (left.value(&attribute.name), right.value(&attribute.name));
        if a.is_none() && b.is_none() {
            continue;
        }
        rows.push(Row {
            name: attribute.name.clone(),
            left: a.unwrap_or(EMPTY).to_string(),
            right: b.unwrap_or(EMPTY).to_string(),
            differs: a != b,
        });
    }
    let name_width = width(&rows, |row| &row.name);
    let left_width = width(&rows, |row| &row.left);
    rows.iter()
        .map(|row| {
            let mark = if row.differs { DIFFERENT } else { " " };
            format!(
                "  {mark} {:<name_width$}  {:<left_width$}  {}",
                row.name, row.left, row.right
            )
        })
        .collect()
}

/// Width of a column, in characters.
fn width(rows: &[Row], column: fn(&Row) -> &String) -> usize {
    rows.iter()
        .map(|row| column(row).chars().count())
        .max()
        .unwrap_or(0)
}
