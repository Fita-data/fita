//! Entries of `when` and survivorship lists, with their place in the file.
//!
//! In a flow list such as `[source(crm, billing), most_recent]` YAML splits
//! at every comma, so it sees `source(crm`, `billing)` and `most_recent`.
//! [`entries`] joins those pieces back into one call.
//!
//! YAML also gives each piece a type: in `[in_list(postcode, 08001, 28001)]`
//! it reads `08001` as the number 8001. Joining the values would silently
//! change the condition, so a call with such a piece is rebuilt from the file
//! text instead, exactly as written, and marked so the loader can warn with
//! the quoted version that YAML keeps whole.

use serde_saphyr::Spanned;

use crate::raw::RawEntry;

/// Where an entry is in its file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Place {
    /// Line, starting at 1.
    pub line: usize,
    /// Column of the first character of the entry's text, when every
    /// character of the text is the same character in the file. Unknown for
    /// texts with escapes, folded over several lines, or rebuilt with other
    /// spacing than the file's.
    pub column: Option<usize>,
}

impl Place {
    /// File column of the character at `column` (1-based) of the entry's text.
    pub fn column_of(&self, column: usize) -> Option<usize> {
        self.column.map(|start| start + column.saturating_sub(1))
    }
}

/// A split call that YAML read partly as something other than text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Retyped {
    /// The pieces that were not read as text, as written in the file.
    pub pieces: Vec<String>,
    /// The line of the file with the call quoted, when the call is on one
    /// line: the corrected version to suggest.
    pub corrected_line: Option<String>,
}

/// The value of one list entry.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum EntryValue {
    /// A text such as `equal(tax_id)`, possibly joined from split pieces.
    Text {
        text: String,
        /// Set when the text was rebuilt from the file because YAML read
        /// part of it as another type.
        retyped: Option<Retyped>,
    },
    /// An `any: [...]` block.
    Any,
    /// Anything else, such as a number or a map.
    Other,
    /// A split call with a piece that cannot be read back from the file,
    /// such as a list or a map. Holds what is known of it.
    Broken(String),
}

/// One entry of a list, after joining the calls YAML split.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ListEntry {
    pub value: EntryValue,
    /// Where the entry starts, when known.
    pub place: Option<Place>,
}

impl ListEntry {
    /// The text of the entry, if it is one.
    pub fn text(&self) -> Option<&str> {
        match &self.value {
            EntryValue::Text { text, .. } => Some(text),
            _ => None,
        }
    }
}

/// Turns the entries of a YAML list into [`ListEntry`]s. `source` is the text
/// of the file the list was read from.
pub(crate) fn entries(list: Vec<Spanned<RawEntry>>, source: &str) -> Vec<ListEntry> {
    let mut result = Vec::with_capacity(list.len());
    let mut group: Vec<Spanned<RawEntry>> = Vec::new();
    let mut balance = 0;
    for item in list {
        if group.is_empty() {
            match &item.value {
                RawEntry::Text(text)
                    if paren_balance(text) > 0 && is_plain(&item, text, source) =>
                {
                    balance = paren_balance(text);
                    group.push(item);
                }
                _ => result.push(single(item, source)),
            }
            continue;
        }
        match &item.value {
            RawEntry::Text(text) => {
                balance += paren_balance(text);
                group.push(item);
                if balance <= 0 {
                    result.push(joined(std::mem::take(&mut group), source));
                }
            }
            // A piece YAML gave another type, such as the 08001 of a list,
            // or a list or map that cannot be part of a call.
            RawEntry::Scalar(_) | RawEntry::Other(_) => group.push(item),
            // A block never belongs inside a call: the call was left open.
            RawEntry::Any { .. } => {
                result.push(joined(std::mem::take(&mut group), source));
                result.push(single(item, source));
            }
        }
    }
    if !group.is_empty() {
        result.push(joined(group, source));
    }
    result
}

/// Tells whether `item` is written without quotes. Only a plain text can
/// be a piece of a split call: quotes are what keep YAML from splitting.
fn is_plain(item: &Spanned<RawEntry>, text: &str, source: &str) -> bool {
    written(item, source).is_none_or(|written| written == text)
}

fn paren_balance(text: &str) -> i64 {
    let mut balance = 0;
    for c in text.chars() {
        match c {
            '(' => balance += 1,
            ')' => balance -= 1,
            _ => {}
        }
    }
    balance
}

/// The text of `item` as written in `source`, quotes included.
fn written<'a, T>(item: &Spanned<T>, source: &'a str) -> Option<&'a str> {
    let span = item.referenced.span();
    let start = usize::try_from(span.byte_offset()?).ok()?;
    let len = usize::try_from(span.byte_len()?).ok()?;
    source.get(start..start.checked_add(len)?)
}

/// Byte range of `first` to the end of `last` in the file.
fn byte_range<T>(first: &Spanned<T>, last: &Spanned<T>) -> Option<(usize, usize)> {
    let start = usize::try_from(first.referenced.span().byte_offset()?).ok()?;
    let last_span = last.referenced.span();
    let end = usize::try_from(last_span.byte_offset()? + last_span.byte_len()?).ok()?;
    (start <= end).then_some((start, end))
}

/// Where `item` starts in its file, such as the first key of a rule.
pub(crate) fn place_of<T>(item: &Spanned<T>) -> Option<Place> {
    line_and_column(item).map(|(line, column)| Place {
        line,
        column: Some(column),
    })
}

fn line_and_column<T>(item: &Spanned<T>) -> Option<(usize, usize)> {
    let line = usize::try_from(item.referenced.line()).ok()?;
    let column = usize::try_from(item.referenced.column()).ok()?;
    // Line 0 means serde-saphyr does not know where the value is.
    (line > 0 && column > 0).then_some((line, column))
}

fn single(item: Spanned<RawEntry>, source: &str) -> ListEntry {
    let place = line_and_column(&item).map(|(line, column)| {
        let column = match (&item.value, written(&item, source)) {
            (RawEntry::Text(text), Some(written)) => text_offset(text, written).map(|o| column + o),
            // Without the written text, a quoted text cannot be told apart.
            (RawEntry::Text(_), None) => None,
            _ => Some(column),
        };
        Place { line, column }
    });
    let value = match item.value {
        RawEntry::Text(text) => EntryValue::Text {
            text,
            retyped: None,
        },
        RawEntry::Any { .. } => EntryValue::Any,
        RawEntry::Scalar(_) | RawEntry::Other(_) => EntryValue::Other,
    };
    ListEntry { value, place }
}

/// How many file characters come before the text in `written`: 0 for a
/// plain scalar, 1 for a quoted one without escapes. `None` when the text is
/// not a plain copy of the file, such as a text with escapes.
fn text_offset(text: &str, written: &str) -> Option<usize> {
    if written == text {
        return Some(0);
    }
    for quote in ['\'', '"'] {
        let inner = written
            .strip_prefix(quote)
            .and_then(|rest| rest.strip_suffix(quote));
        if inner == Some(text) {
            return Some(1);
        }
    }
    None
}

/// Joins the pieces of one call that YAML split at its commas.
fn joined(mut group: Vec<Spanned<RawEntry>>, source: &str) -> ListEntry {
    // A call left open with nothing after it was not split: keep it as is.
    if group.len() == 1 {
        if let Some(item) = group.pop() {
            return single(item, source);
        }
    }
    // `group` is never empty: it starts with the text that opened the call.
    let (first, last) = (&group[0], &group[group.len() - 1]);
    let line = line_and_column(first);
    let range = byte_range(first, last);

    let all_text = group
        .iter()
        .all(|piece| matches!(piece.value, RawEntry::Text(_)));
    let (text, retyped) = if all_text {
        let texts: Vec<&str> = group
            .iter()
            .filter_map(|piece| match &piece.value {
                RawEntry::Text(text) => Some(text.trim()),
                _ => None,
            })
            .collect();
        (texts.join(", "), None)
    } else {
        // Only scalars can be read back exactly: the place serde-saphyr gives
        // a list or a map covers just its opening bracket.
        let written: Option<Vec<&str>> = group
            .iter()
            .map(|piece| match piece.value {
                RawEntry::Text(_) | RawEntry::Scalar(_) => {
                    written(piece, source).filter(|text| !text.is_empty())
                }
                RawEntry::Any { .. } | RawEntry::Other(_) => None,
            })
            .collect();
        let Some(written) = written else {
            let known: Vec<&str> = group
                .iter()
                .filter_map(|piece| match &piece.value {
                    RawEntry::Text(text) => Some(text.as_str()),
                    _ => None,
                })
                .collect();
            return ListEntry {
                value: EntryValue::Broken(known.join(", ")),
                place: line.map(|(line, column)| Place {
                    line,
                    column: Some(column),
                }),
            };
        };
        let text = written.join(", ");
        let pieces = group
            .iter()
            .zip(&written)
            .filter(|(piece, _)| !matches!(piece.value, RawEntry::Text(_)))
            .map(|(_, written)| written.to_string())
            .collect();
        let corrected_line = range.and_then(|range| corrected_line(source, range, &text));
        (
            text,
            Some(Retyped {
                pieces,
                corrected_line,
            }),
        )
    };

    // The text keeps file columns only if the file holds exactly that text.
    let same_as_file = range.and_then(|(start, end)| source.get(start..end)) == Some(text.as_str());
    let place = line.map(|(line, column)| Place {
        line,
        column: same_as_file.then_some(column),
    });
    ListEntry {
        value: EntryValue::Text { text, retyped },
        place,
    }
}

/// The line of `source` that holds `range`, with that range replaced by
/// `text` in single quotes. `None` if the range spans several lines.
fn corrected_line(source: &str, (start, end): (usize, usize), text: &str) -> Option<String> {
    let span = source.get(start..end)?;
    if span.contains('\n') {
        return None;
    }
    let line_start = source[..start].rfind('\n').map_or(0, |index| index + 1);
    let line_end = source[end..]
        .find('\n')
        .map_or(source.len(), |index| end + index);
    let quoted = format!("'{}'", text.replace('\'', "''"));
    let line = format!(
        "{}{quoted}{}",
        &source[line_start..start],
        &source[end..line_end]
    );
    Some(line.trim().to_string())
}
