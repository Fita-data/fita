//! The core and the legal form of a company name: `Ferretería Lunaverde,
//! S.L.` has core `FERRETERIA LUNAVERDE` and legal form `SL`.

use std::collections::{BTreeMap, BTreeSet};

use crate::normalize_name;

/// What a pack knows about the company names of its country. Every word is
/// stored as [`normalize_name`] writes it, so `S.L.` is `SL`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompanyNames {
    /// Variants of legal forms, as words, with their canonical form,
    /// longest variant first, then in alphabetical order, so the same data
    /// in any order gives an equal value.
    legal_forms: Vec<(Vec<String>, String)>,
    /// Canonical legal forms also looked for at the start of a name.
    leading: BTreeSet<String>,
    stopwords: BTreeSet<String>,
    abbreviations: BTreeMap<String, String>,
    /// The word `&` stands for, such as `Y`.
    ampersand: Option<String>,
}

/// The parts of one company name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompanyParts {
    /// The name without legal form, abbreviations expanded and without
    /// stopwords. Empty when nothing is left, such as for `SL`.
    pub core: String,
    /// The canonical legal form found, such as `SL`.
    pub legal_form: Option<String>,
}

impl CompanyNames {
    /// No data: the core is the name and there are no legal forms.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a legal form, such as `Sociedad Limitada` for `SL`. Variants
    /// that normalize to nothing are ignored.
    pub fn add_legal_form(&mut self, variant: &str, canonical: &str) {
        let words = words(variant);
        if words.is_empty() || self.legal_forms.iter().any(|(other, _)| *other == words) {
            return;
        }
        let canonical = normalize_name(canonical);
        let position = self.legal_forms.partition_point(|(other, _)| {
            other.len() > words.len() || (other.len() == words.len() && *other < words)
        });
        self.legal_forms.insert(position, (words, canonical));
    }

    /// Lets a canonical legal form, such as `FUNDACION`, also start a name.
    pub fn add_leading_legal_form(&mut self, canonical: &str) {
        self.leading.insert(normalize_name(canonical));
    }

    /// Adds a word left out of the core, such as `DE`.
    pub fn add_stopword(&mut self, word: &str) {
        self.stopwords.insert(normalize_name(word));
    }

    /// Adds an abbreviation expanded in the core, such as `HNOS` for
    /// `HERMANOS`.
    pub fn add_abbreviation(&mut self, short: &str, long: &str) {
        self.abbreviations
            .insert(normalize_name(short), normalize_name(long));
    }

    /// Sets the word `&` stands for, such as `Y`.
    pub fn set_ampersand(&mut self, word: &str) {
        let word = normalize_name(word);
        self.ampersand = (!word.is_empty()).then_some(word);
    }

    /// Splits a raw company name into its core and legal form.
    ///
    /// The legal form is looked for at the end, longest variant first, and
    /// for the leading forms also at the start. Then abbreviations are
    /// expanded and stopwords removed, unless that leaves nothing or a single
    /// word shorter than three letters.
    pub fn split(&self, raw: &str) -> CompanyParts {
        let replaced;
        let text = match &self.ampersand {
            Some(word) if raw.contains('&') => {
                replaced = raw.replace('&', &format!(" {word} "));
                replaced.as_str()
            }
            _ => raw,
        };
        let mut words = words(text);
        let legal_form = self.take_legal_form(&mut words);
        for word in &mut words {
            if let Some(long) = self.abbreviations.get(word) {
                word.clone_from(long);
            }
        }
        let kept: Vec<&String> = words
            .iter()
            .filter(|word| !self.stopwords.contains(*word))
            .collect();
        let too_short = match kept.as_slice() {
            [] => true,
            [only] => only.chars().count() < 3,
            _ => false,
        };
        let core = if too_short {
            words.join(" ")
        } else {
            kept.iter()
                .map(|word| word.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        };
        CompanyParts { core, legal_form }
    }

    /// Removes the legal form from `words` and returns its canonical form.
    fn take_legal_form(&self, words: &mut Vec<String>) -> Option<String> {
        for (variant, canonical) in &self.legal_forms {
            if words.ends_with(variant) {
                words.truncate(words.len() - variant.len());
                return Some(canonical.clone());
            }
        }
        for (variant, canonical) in &self.legal_forms {
            if self.leading.contains(canonical) && words.starts_with(variant) {
                words.drain(..variant.len());
                return Some(canonical.clone());
            }
        }
        None
    }
}

fn words(text: &str) -> Vec<String> {
    normalize_name(text)
        .split(' ')
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}
