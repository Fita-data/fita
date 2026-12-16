//! The given name, family names and initials of a person name.

use std::collections::BTreeSet;

use crate::normalize_name;

/// What a pack knows about the person names of its country.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PersonNames {
    /// Given names of several words, longest first, then in alphabetical
    /// order.
    compound_given: Vec<Vec<String>>,
    /// Words left out of the initials, such as `DE`.
    particles: BTreeSet<String>,
}

/// The parts of one person name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PersonParts {
    /// The given name: the first word, or a compound one such as `JOSE LUIS`.
    pub given: String,
    /// The rest: the family names.
    pub family: String,
    /// The first letter of every word but the particles, such as `JLGF`.
    pub initials: String,
}

impl PersonNames {
    /// No data: the given name is the first word.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a given name of several words, such as `María José`.
    pub fn add_compound_given_name(&mut self, name: &str) {
        let words = words(name);
        if words.len() < 2 || self.compound_given.contains(&words) {
            return;
        }
        let position = self.compound_given.partition_point(|other| {
            other.len() > words.len() || (other.len() == words.len() && *other < words)
        });
        self.compound_given.insert(position, words);
    }

    /// Adds a word left out of the initials, such as `de`.
    pub fn add_particle(&mut self, word: &str) {
        self.particles.extend(words(word));
    }

    /// Splits a normalized person name, as
    /// [`normalize_person_name`](crate::normalize_person_name) writes it.
    pub fn split(&self, name: &str) -> PersonParts {
        let words: Vec<&str> = name.split(' ').filter(|word| !word.is_empty()).collect();
        if words.is_empty() {
            return PersonParts::default();
        }
        let given_words = self
            .compound_given
            .iter()
            .find(|compound| {
                words.len() > compound.len() && words[..compound.len()] == compound[..]
            })
            .map_or(1, Vec::len);
        let initials = words
            .iter()
            .filter(|word| !self.particles.contains(**word))
            .filter_map(|word| word.chars().next())
            .collect();
        PersonParts {
            given: words[..given_words].join(" "),
            family: words[given_words..].join(" "),
            initials,
        }
    }
}

fn words(text: &str) -> Vec<String> {
    normalize_name(text)
        .split(' ')
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}
