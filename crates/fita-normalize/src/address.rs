//! The parts of a postal address: `C/ Mayor, 12, 3º 2ª, 08201 Sabadell
//! (Barcelona)` has street type `CALLE`, street `MAYOR`, number `12`, rest
//! `3 2`, postcode `08201`, city `SABADELL` and province `BARCELONA`.
//!
//! The rules are generic and the words come from the pack of the record's
//! country. Every part is folded: uppercase, without accents.

use std::collections::{BTreeMap, BTreeSet};

use crate::fold;

/// What a pack knows about the addresses of its country.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Addresses {
    /// Variants of street types, as words, with their canonical form,
    /// longest variant first, then in alphabetical order.
    street_types: Vec<(Vec<String>, String)>,
    /// Province by the first two digits of a postcode.
    provinces: BTreeMap<String, String>,
    /// Every province name and each of its halves, such as `ALICANTE` of
    /// `ALACANT/ALICANTE`, to drop them from the text.
    province_names: BTreeSet<String>,
    /// Digits of a postcode, 0 when the pack has none.
    postcode_digits: usize,
    rest_markers: BTreeSet<String>,
    number_markers: BTreeSet<String>,
    /// Words dropped from the start of a street name, longest first.
    street_prefixes: Vec<Vec<String>>,
}

/// The parts of one address. Empty strings are parts not found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AddressParts {
    /// Canonical street type, such as `AVENIDA`.
    pub street_type: String,
    /// Street name without type, number or linking words.
    pub street: String,
    /// Street number, such as `12`, `12-14`, `12B`, `SN` or `KM 3.5`.
    pub number: String,
    /// What follows the number: floor, door, block, staircase.
    pub rest: String,
    /// Postcode, with the leading zero a spreadsheet may have dropped.
    pub postcode: String,
    /// City, when the address names it.
    pub city: String,
    /// Province, from the postcode.
    pub province: String,
}

/// One word of an address.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Token {
    text: String,
    /// A comma comes right before it.
    comma: bool,
    /// Number of the parenthesis it is in, if any.
    group: Option<usize>,
}

impl Addresses {
    /// No data: no street types, postcodes or provinces.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a street type, such as `Avda.` for `AVENIDA`.
    pub fn add_street_type(&mut self, variant: &str, canonical: &str) {
        let words = words(variant);
        if words.is_empty() || self.street_types.iter().any(|(other, _)| *other == words) {
            return;
        }
        let canonical = fold(canonical);
        let position = self.street_types.partition_point(|(other, _)| {
            other.len() > words.len() || (other.len() == words.len() && *other < words)
        });
        self.street_types.insert(position, (words, canonical));
    }

    /// Sets how many digits a postcode has.
    pub fn set_postcode_digits(&mut self, digits: usize) {
        self.postcode_digits = digits;
    }

    /// Adds the province of the postcodes that start with `prefix`.
    pub fn add_province(&mut self, prefix: &str, name: &str) {
        let name = fold(name);
        self.province_names.insert(name.clone());
        for half in name.split('/') {
            self.province_names.insert(half.trim().to_string());
        }
        self.provinces.insert(prefix.trim().to_string(), name);
    }

    /// Adds a word that starts the rest of an address, such as `PISO`.
    pub fn add_rest_marker(&mut self, word: &str) {
        self.rest_markers.extend(words(word));
    }

    /// Adds a word written before a number, such as `NUM`.
    pub fn add_number_marker(&mut self, word: &str) {
        self.number_markers.extend(words(word));
    }

    /// Adds words dropped from the start of a street name, such as `DE LA`.
    pub fn add_street_prefix(&mut self, prefix: &str) {
        let words = words(prefix);
        if words.is_empty() || self.street_prefixes.contains(&words) {
            return;
        }
        let position = self
            .street_prefixes
            .partition_point(|other| other.len() >= words.len());
        self.street_prefixes.insert(position, words);
    }

    /// Splits a raw address into its parts.
    pub fn parse(&self, raw: &str) -> AddressParts {
        let mut tokens = tokenize(raw);
        let mut parts = AddressParts::default();

        let postcode = self.take_postcode(&mut tokens);
        let has_postcode = postcode.is_some();
        if let Some((index, postcode)) = postcode {
            parts.province = postcode
                .get(..2)
                .and_then(|prefix| self.provinces.get(prefix))
                .cloned()
                .unwrap_or_default();
            parts.postcode = postcode;
            parts.city = take_city_after(&mut tokens, index);
        }
        if parts.city.is_empty() {
            parts.city = self.take_last_segment(&mut tokens);
        }
        if has_postcode {
            self.drop_province_names(&mut tokens);
        }
        if let Some(first) = tokens.first_mut() {
            first.comma = false;
        }

        let start = self.take_street_type(&tokens, &mut parts.street_type);
        match self.find_number(&tokens, start) {
            Some((at, end, number)) => {
                let mut street_end = at;
                if street_end > start && self.number_markers.contains(&tokens[at - 1].text) {
                    street_end -= 1;
                }
                parts.street = self.street(&tokens[start..street_end]);
                parts.number = number;
                parts.rest = join(&tokens[end..]);
            }
            None if parts.street_type.is_empty() => {
                parts.street = join(&tokens);
            }
            None => {
                let cut = (start + 1..tokens.len())
                    .find(|&i| tokens[i].comma || self.rest_markers.contains(&tokens[i].text))
                    .unwrap_or(tokens.len());
                parts.street = self.street(&tokens[start..cut]);
                parts.rest = join(&tokens[cut..]);
            }
        }
        parts
    }

    /// Removes the postcode, and a `CP` before it, and returns where it was
    /// and its value. The last one wins. A postcode with one digit less is
    /// accepted, padded, when a word without digits follows it, as a
    /// spreadsheet drops the zero of `08001`.
    fn take_postcode(&self, tokens: &mut Vec<Token>) -> Option<(usize, String)> {
        let digits = self.postcode_digits;
        if digits == 0 {
            return None;
        }
        let valid = |code: &str| {
            self.provinces.is_empty()
                || code
                    .get(..2)
                    .is_some_and(|prefix| self.provinces.contains_key(prefix))
        };
        let full = tokens
            .iter()
            .rposition(|token| is_digits(&token.text, digits) && valid(&token.text));
        let (mut index, code) = match full {
            Some(index) => (index, tokens[index].text.clone()),
            None => {
                let short = (0..tokens.len()).rev().find(|&i| {
                    let followed = tokens.get(i + 1).is_some_and(|next| {
                        !has_digit(&next.text) && !self.rest_markers.contains(&next.text)
                    });
                    is_digits(&tokens[i].text, digits - 1)
                        && followed
                        && valid(&format!("0{}", tokens[i].text))
                })?;
                (short, format!("0{}", tokens[short].text))
            }
        };
        let comma = tokens[index].comma;
        tokens.remove(index);
        if index > 0 && tokens[index - 1].text == "CP" {
            index -= 1;
            tokens.remove(index);
        } else if index > 1 && tokens[index - 2].text == "C" && tokens[index - 1].text == "P" {
            index -= 2;
            tokens.drain(index..index + 2);
        }
        if let Some(next) = tokens.get_mut(index) {
            next.comma |= comma;
        }
        Some((index, code))
    }

    /// When nothing follows the postcode, the city is the text after the
    /// last comma, if it has no digits and does not start the rest.
    fn take_last_segment(&self, tokens: &mut Vec<Token>) -> String {
        let Some(start) = tokens.iter().rposition(|token| token.comma) else {
            return String::new();
        };
        let end = (start..tokens.len())
            .find(|&i| tokens[i].group.is_some())
            .unwrap_or(tokens.len());
        let segment = &tokens[start..end];
        let usable = start > 0
            && !segment.is_empty()
            && !segment.iter().any(|token| has_digit(&token.text))
            && !self.rest_markers.contains(&segment[0].text)
            && !self.number_markers.contains(&segment[0].text);
        if !usable {
            return String::new();
        }
        let city = join(segment);
        tokens.drain(start..end);
        city
    }

    /// Removes province names in parentheses, or after the last comma.
    fn drop_province_names(&self, tokens: &mut Vec<Token>) {
        let groups: BTreeSet<usize> = tokens.iter().filter_map(|token| token.group).collect();
        for group in groups {
            let text = join_where(tokens, |token| token.group == Some(group));
            if self.province_names.contains(&text) {
                tokens.retain(|token| token.group != Some(group));
            }
        }
        if let Some(start) = tokens.iter().rposition(|token| token.comma) {
            if start > 0 && self.province_names.contains(&join(&tokens[start..])) {
                tokens.truncate(start);
            }
        }
    }

    /// Finds the street type at the start and returns where the name starts.
    fn take_street_type(&self, tokens: &[Token], street_type: &mut String) -> usize {
        let texts: Vec<&str> = tokens.iter().map(|token| token.text.as_str()).collect();
        for (variant, canonical) in &self.street_types {
            if texts.len() >= variant.len() && texts[..variant.len()] == variant[..] {
                street_type.clone_from(canonical);
                return variant.len();
            }
        }
        0
    }

    /// Finds the number after at least one word of the street name: the
    /// first before the first comma, else the one right after that comma. A number
    /// after a rest word, such as `NAVE 4`, is not the street number.
    /// Returns where it starts, where it ends and its value.
    fn find_number(&self, tokens: &[Token], start: usize) -> Option<(usize, usize, String)> {
        let number_at = |i: usize| -> Option<(usize, String)> {
            let token = &tokens[i].text;
            if token == "KM" {
                let next = tokens.get(i + 1)?;
                return is_kilometre(&next.text).then(|| (i + 2, format!("KM {}", next.text)));
            }
            is_number(token).then(|| (i + 1, number_value(token)))
        };
        let after_rest = |i: usize| i > 0 && self.rest_markers.contains(&tokens[i - 1].text);
        let candidate = |i: usize| -> Option<(usize, usize, String)> {
            if after_rest(i) {
                return None;
            }
            number_at(i).map(|(end, value)| (i, end, value))
        };
        let first_comma = (start + 1..tokens.len()).find(|&i| tokens[i].comma);
        let before_comma = first_comma.unwrap_or(tokens.len());
        if let Some(found) = (start + 1..before_comma).find_map(candidate) {
            return Some(found);
        }
        if let Some(comma) = first_comma {
            let at = if self.number_markers.contains(&tokens[comma].text) {
                comma + 1
            } else {
                comma
            };
            if at < tokens.len() {
                if let Some(found) = candidate(at) {
                    return Some(found);
                }
            }
            // A number further on belongs to what follows the comma, such
            // as `calle B 4` in an industrial estate.
            return None;
        }
        None
    }

    /// The street name: the words without the linking words at the start,
    /// unless nothing else is left.
    fn street(&self, tokens: &[Token]) -> String {
        let mut words: Vec<&str> = tokens.iter().map(|token| token.text.as_str()).collect();
        let whole = self
            .street_prefixes
            .iter()
            .find(|prefix| words.len() > prefix.len() && words[..prefix.len()] == prefix[..]);
        if let Some(prefix) = whole {
            words.drain(..prefix.len());
        }
        // `D'ARAGO` and, after `DE`, `L'HOSPITAL`.
        let glued = self.street_prefixes.iter().find_map(|prefix| {
            let [glued] = prefix.as_slice() else {
                return None;
            };
            let rest = words.first()?.strip_prefix(glued.as_str())?;
            (glued.ends_with('\'') && !rest.is_empty()).then_some(rest)
        });
        if let Some(rest) = glued {
            words[0] = rest;
        }
        words.join(" ")
    }
}

/// The city is what follows the postcode up to a comma, a parenthesis or
/// the end. It is removed with it.
fn take_city_after(tokens: &mut Vec<Token>, index: usize) -> String {
    let end = (index..tokens.len())
        .find(|&i| tokens[i].group.is_some() || (i > index && tokens[i].comma))
        .unwrap_or(tokens.len());
    let city = join(&tokens[index..end]);
    tokens.drain(index..end);
    city
}

/// Splits folded text into words. Dots, `º` and `ª` end words; commas and
/// parentheses are remembered; `C/MAYOR` is two words and `S/N` one.
fn tokenize(raw: &str) -> Vec<Token> {
    let text: Vec<char> = fold(raw).chars().collect();
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut comma = false;
    let mut depth = 0usize;
    let mut groups = 0usize;
    let mut group = None;
    for (i, &c) in text.iter().enumerate() {
        let digit_before = i > 0 && text[i - 1].is_ascii_digit();
        let digit_after = text.get(i + 1).is_some_and(char::is_ascii_digit);
        match c {
            '.' | ','
                if digit_before && digit_after && current.chars().all(|c| c.is_ascii_digit()) =>
            {
                // `3,5` and `3.5` in `KM 3,5`. A comma between digits is a
                // decimal one only after KM.
                let after_km = tokens
                    .last()
                    .is_some_and(|token: &Token| token.text == "KM");
                if c == '.' || after_km {
                    current.push('.');
                } else {
                    push(&mut tokens, &mut current, &mut comma, group);
                    comma = true;
                }
            }
            // A dot ends a word, so `Avda.Diagonal` is two. Ordinals go:
            // `3º 2ª` is `3 2` and `Nº` is `N`.
            '.' | 'º' | 'ª' | '°' => push(&mut tokens, &mut current, &mut comma, group),
            ',' | ';' => {
                push(&mut tokens, &mut current, &mut comma, group);
                comma = true;
            }
            '(' => {
                push(&mut tokens, &mut current, &mut comma, group);
                depth += 1;
                if depth == 1 {
                    groups += 1;
                    group = Some(groups);
                }
            }
            ')' => {
                push(&mut tokens, &mut current, &mut comma, group);
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    group = None;
                }
            }
            c if c.is_alphanumeric() || matches!(c, '/' | '-' | '\'') => current.push(c),
            _ => push(&mut tokens, &mut current, &mut comma, group),
        }
    }
    push(&mut tokens, &mut current, &mut comma, group);
    split_glued_types(tokens)
}

/// Ends the current word, if it has a letter or a digit.
fn push(tokens: &mut Vec<Token>, current: &mut String, comma: &mut bool, group: Option<usize>) {
    if current.chars().any(char::is_alphanumeric) {
        tokens.push(Token {
            text: std::mem::take(current),
            comma: std::mem::take(comma),
            group,
        });
    } else {
        current.clear();
    }
}

/// `C/MAYOR` is the street type `C/` and the name `MAYOR`.
fn split_glued_types(tokens: Vec<Token>) -> Vec<Token> {
    let mut out = Vec::with_capacity(tokens.len());
    for token in tokens {
        let split = token.text.find('/').filter(|&slash| {
            let (head, tail) = (&token.text[..slash], &token.text[slash + 1..]);
            (1..=2).contains(&head.len())
                && head.chars().all(|c| c.is_ascii_alphabetic())
                && tail.chars().count() > 1
                && tail.chars().next().is_some_and(char::is_alphabetic)
        });
        match split {
            Some(slash) => {
                out.push(Token {
                    text: token.text[..=slash].to_string(),
                    ..token.clone()
                });
                out.push(Token {
                    text: token.text[slash + 1..].to_string(),
                    comma: false,
                    group: token.group,
                });
            }
            None => out.push(token),
        }
    }
    out
}

fn words(text: &str) -> Vec<String> {
    tokenize(text).into_iter().map(|token| token.text).collect()
}

fn join(tokens: &[Token]) -> String {
    join_where(tokens, |_| true)
}

fn join_where(tokens: &[Token], keep: impl Fn(&Token) -> bool) -> String {
    tokens
        .iter()
        .filter(|token| keep(token))
        .map(|token| token.text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_digits(text: &str, count: usize) -> bool {
    count > 0 && text.len() == count && text.bytes().all(|b| b.is_ascii_digit())
}

fn has_digit(text: &str) -> bool {
    text.chars().any(|c| c.is_ascii_digit())
}

/// `12`, `12B`, `12-14`, `12BIS`, `S/N` or `SN`.
fn is_number(text: &str) -> bool {
    if text == "SN" || text == "S/N" {
        return true;
    }
    text.split('-').all(|part| {
        let digits = part.bytes().take_while(u8::is_ascii_digit).count();
        let suffix = &part[digits..];
        digits > 0
            && digits <= 5
            && (suffix.is_empty()
                || suffix == "BIS"
                || (suffix.len() == 1 && suffix.bytes().all(|b| b.is_ascii_uppercase())))
    }) && text.split('-').count() <= 2
}

fn number_value(text: &str) -> String {
    if text == "S/N" {
        "SN".to_string()
    } else {
        text.to_string()
    }
}

/// A kilometre point, such as `12` or `3.5`.
fn is_kilometre(text: &str) -> bool {
    let mut parts = text.split('.');
    let whole = parts.next().unwrap_or_default();
    let fraction = parts.next();
    parts.next().is_none()
        && !whole.is_empty()
        && whole.bytes().all(|b| b.is_ascii_digit())
        && fraction.is_none_or(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()))
}
