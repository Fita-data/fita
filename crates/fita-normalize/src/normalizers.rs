//! Simple, type specific normalizers.

use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

/// Normalizes a company or person name for matching.
///
/// Uppercases, removes accents and other diacritics (so `Ñ` becomes `N`),
/// turns dashes, slashes and underscores into spaces, drops any other
/// punctuation and collapses whitespace. `Pérez-Gómez, S.L.` becomes
/// `PEREZ GOMEZ SL`.
pub fn normalize_name(raw: &str) -> String {
    let mut cleaned = String::with_capacity(raw.len());
    for c in raw.nfd() {
        if is_combining_mark(c) {
            continue;
        }
        if c.is_alphanumeric() {
            cleaned.extend(c.to_uppercase());
        } else if c.is_whitespace() || is_word_separator(c) {
            cleaned.push(' ');
        }
    }
    collapse_whitespace(&cleaned)
}

/// Folds text for comparing without accents or case: uppercases, removes
/// diacritics (`ç` becomes `C`, `ñ` becomes `N`), writes `l·l` as `LL` and
/// `ß` as `SS`, and collapses whitespace. Punctuation is kept, so
/// `C/ Sant Pere, 7` becomes `C/ SANT PERE, 7`. It never depends on the
/// locale of the system.
pub fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for c in text.nfd() {
        if is_combining_mark(c) || c == '·' {
            continue;
        }
        for upper in c.to_uppercase() {
            folded.extend(upper.nfd().filter(|c| !is_combining_mark(*c)));
        }
    }
    collapse_whitespace(&folded)
}

/// Titles that can start a person name, such as `Sr.` or `Dr.`.
const TITLES: [&str; 12] = [
    "SR", "SRA", "D", "DNA", "DON", "DONA", "SRES", "MR", "MRS", "MS", "DR", "DRA",
];

/// Normalizes a person name: as [`normalize_name`], without the titles that
/// start it (`Sr.`, `Dña.`, `Dr.`), and with `SURNAMES, GIVEN` written as
/// `GIVEN SURNAMES`. `Sra. García López, María` becomes `MARIA GARCIA
/// LOPEZ`. A title alone is kept.
pub fn normalize_person_name(raw: &str) -> String {
    let parts: Vec<&str> = raw.split(',').collect();
    let ordered = match parts.as_slice() {
        [surnames, given] if !normalize_name(given).is_empty() => {
            format!("{} {}", without_titles(given), without_titles(surnames))
        }
        _ => raw.to_string(),
    };
    without_titles(&ordered)
}

/// [`normalize_name`] of `text` without the titles that start it, unless
/// nothing else is left.
fn without_titles(text: &str) -> String {
    let name = normalize_name(text);
    let words: Vec<&str> = name.split(' ').collect();
    let titles = words
        .iter()
        .take_while(|word| TITLES.contains(word))
        .count()
        .min(words.len().saturating_sub(1));
    words[titles..].join(" ")
}

/// Normalizes an email address: trims it, lowercases it, and keeps only the
/// address of `"Ana" <ana@example.com>` or `mailto:ana@example.com`.
pub fn normalize_email(raw: &str) -> String {
    let mut text = raw.trim();
    if let (Some(open), Some(close)) = (text.rfind('<'), text.rfind('>')) {
        if open < close {
            text = text[open + 1..close].trim();
        }
    }
    let lower = text.to_lowercase();
    let mut address = lower.as_str();
    while let Some(rest) = address.strip_prefix("mailto:") {
        address = rest.trim_start();
    }
    address.trim().to_string()
}

/// Normalizes a tax id: keeps ASCII letters and digits, uppercased. Country
/// prefixes and check digits are left to the packs, see
/// [`PackSet`](crate::PackSet).
pub fn normalize_tax_id(raw: &str) -> String {
    upper_alphanumeric(raw)
}

/// Normalizes a phone number: keeps its digits, and a `+` written before them,
/// which starts every international number in E.164. `+34 (600) 00-00-01`
/// becomes `+34600000001` and `600 00 00 01` becomes `600000001`. A value with
/// no digits becomes empty. Country rules, such as national prefixes or
/// lengths, are left to the packs, see [`PackSet`](crate::PackSet).
pub fn normalize_phone(raw: &str) -> String {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    let plus_first = raw.chars().find(|c| *c == '+' || c.is_ascii_digit()) == Some('+');
    if plus_first && !digits.is_empty() {
        format!("+{digits}")
    } else {
        digits
    }
}

/// Normalizes an IBAN to the electronic format of ISO 13616: uppercase ASCII
/// letters and digits, without the `IBAN` that starts the printed format.
/// `IBAN es21 2100 0001 0500 0000 0001` becomes `ES2121000001050000000001`.
/// Check digits and national formats are left to the packs.
pub fn normalize_iban(raw: &str) -> String {
    let clean = upper_alphanumeric(raw);
    // Every leading `IBAN`, so normalizing twice changes nothing.
    let mut rest = clean.as_str();
    while let Some(after) = rest.strip_prefix("IBAN").filter(|after| !after.is_empty()) {
        rest = after;
    }
    rest.to_string()
}

/// Normalizes a BIC (SWIFT code) as ISO 9362 writes it: uppercase ASCII
/// letters and digits, with `XXX`, the primary office, added when it names no
/// branch, so `caixesbb` and `CAIXESBBXXX` are equal. Whether the bank exists
/// is left to the packs.
pub fn normalize_bic(raw: &str) -> String {
    let clean = upper_alphanumeric(raw);
    let names_no_branch =
        clean.len() == 8 && clean.as_bytes()[4..6].iter().all(u8::is_ascii_uppercase);
    if names_no_branch {
        format!("{clean}XXX")
    } else {
        clean
    }
}

/// Default normalizer for types without a specific one: trims and collapses
/// whitespace.
pub(crate) fn normalize_text(raw: &str) -> String {
    collapse_whitespace(raw)
}

/// The ASCII letters and digits of `raw`, uppercased.
fn upper_alphanumeric(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

fn is_word_separator(c: char) -> bool {
    matches!(c, '-' | '‐' | '–' | '—' | '/' | '\\' | '_')
}

fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
