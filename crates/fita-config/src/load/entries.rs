//! Reports issues about one entry of a `when` or survivorship list, at its
//! place in the file: shared by rules and survivorship.

use std::path::Path;

use super::Loader;
use crate::entries::{EntryValue, ListEntry};
use crate::Issue;

impl Loader<'_> {
    /// Reports something to check in one list entry, at its place.
    pub(super) fn entry_warning(
        &mut self,
        path: &Path,
        context: &str,
        entry: &ListEntry,
        message: &str,
    ) {
        let place = entry.place;
        self.warnings.push(
            Issue::at(
                path,
                place.map(|place| place.line),
                place.and_then(|place| place.column),
                format!("{context}: {message}"),
            )
            .with_code("config_warning"),
        );
    }

    /// Reports a problem with one list entry, at its place in the file.
    /// `column` is the column of the problem inside the entry's text, when
    /// the problem has one.
    pub(super) fn entry_error(
        &mut self,
        path: &Path,
        context: &str,
        entry: &ListEntry,
        message: &str,
        column: Option<usize>,
    ) {
        self.entry_error_with_hint(path, context, entry, message, column, None);
    }

    /// Like [`Self::entry_error`], with a hint on how to fix it after the
    /// condition text.
    pub(super) fn entry_error_with_hint(
        &mut self,
        path: &Path,
        context: &str,
        entry: &ListEntry,
        message: &str,
        column: Option<usize>,
        hint: Option<&str>,
    ) {
        let line = entry.place.map(|place| place.line);
        let hint = hint.map(|hint| format!("; {hint}")).unwrap_or_default();
        let issue = match (column, entry.text()) {
            (Some(column), Some(text)) => {
                // The condition comes first, so a hint at the end of the
                // message is not followed by more text.
                match entry.place.and_then(|place| place.column_of(column)) {
                    Some(file_column) => Issue::at(
                        path,
                        line,
                        Some(file_column),
                        format!("{context}: {text:?}: {message}{hint}"),
                    ),
                    // The file column is unknown: say where in the text.
                    None => Issue::at(
                        path,
                        line,
                        None,
                        format!("{context}: {text:?} at column {column}: {message}{hint}"),
                    ),
                }
            }
            _ => Issue::at(
                path,
                line,
                entry.place.and_then(|place| place.column),
                format!("{context}: {message}{hint}"),
            ),
        };
        self.errors.push(issue);
    }

    /// Warns about a call YAML split at its commas and read partly as
    /// something other than text, with the quoted version that YAML keeps
    /// whole.
    pub(super) fn warn_if_retyped(&mut self, path: &Path, context: &str, entry: &ListEntry) {
        let EntryValue::Text {
            text,
            retyped: Some(retyped),
        } = &entry.value
        else {
            return;
        };
        let quoted = format!("'{}'", text.replace('\'', "''"));
        let corrected = retyped.corrected_line.as_deref().unwrap_or(&quoted);
        let message = format!(
            "{context}: YAML split {text} at its commas and did not read {} as text; it was read as written, but quote it so YAML keeps it whole: {corrected}",
            retyped.pieces.join(", ")
        );
        let place = entry.place;
        self.warnings.push(
            Issue::at(
                path,
                place.map(|place| place.line),
                place.and_then(|place| place.column),
                message,
            )
            .with_code("config_warning"),
        );
    }
}
