//! Splits a condition text into tokens, each with its 1-based column.
//!
//! Columns count characters, not bytes, so names such as `razón_social`
//! report the column a person sees in an editor.

use super::SyntaxError;
use crate::{Operator, ParseError};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TokenKind {
    /// A name: a function, an attribute or a bare list value.
    Word(String),
    /// A number such as `0.85`, `4` or `-1`, and how it was written, so
    /// `08001` keeps its leading zero where it is a value, not a number.
    Number(f64, String),
    /// A quoted text, without its quotes.
    Text(String),
    Open,
    Close,
    Comma,
    Operator(Operator),
    /// Always the last token, one column past the last character.
    End,
}

impl TokenKind {
    /// How the token is named in error messages.
    pub(crate) fn describe(&self) -> String {
        match self {
            TokenKind::Word(word) => format!("{word:?}"),
            TokenKind::Number(_, text) => format!("number {text}"),
            TokenKind::Text(text) => format!("text {text:?}"),
            TokenKind::Open => "\"(\"".to_string(),
            TokenKind::Close => "\")\"".to_string(),
            TokenKind::Comma => "\",\"".to_string(),
            TokenKind::Operator(operator) => format!("{:?}", operator.symbol()),
            TokenKind::End => "the end of the condition".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Token {
    pub kind: TokenKind,
    /// 1-based column of the first character.
    pub column: usize,
}

/// Splits `text` into tokens. The result always ends with [`TokenKind::End`].
pub(crate) fn tokenize(text: &str) -> Result<Vec<Token>, ParseError> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let c = chars[index];
        let column = index + 1;
        if c.is_whitespace() {
            index += 1;
            continue;
        }
        let (kind, length) = match c {
            '(' => (TokenKind::Open, 1),
            ')' => (TokenKind::Close, 1),
            ',' => (TokenKind::Comma, 1),
            '"' | '\'' => quoted(&chars, index)?,
            '=' | '!' | '<' | '>' => operator(&chars, index)?,
            c if is_word_char(c) => word(&chars, index)?,
            other => {
                return Err(ParseError::new(column, SyntaxError::UnexpectedChar(other)));
            }
        };
        tokens.push(Token { kind, column });
        index += length;
    }
    tokens.push(Token {
        kind: TokenKind::End,
        column: chars.len() + 1,
    });
    Ok(tokens)
}

/// Characters that may appear in a name or a number.
fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-' || c == '.'
}

/// Characters allowed in names, the same ones the project loader accepts for
/// domain, source and attribute names.
fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-'
}

/// A name, or a derived attribute name such as `legal_name.core`: parts of
/// name characters joined by dots.
fn is_name(text: &str) -> bool {
    text.split('.')
        .all(|part| !part.is_empty() && part.chars().all(is_name_char))
}

fn word(chars: &[char], start: usize) -> Result<(TokenKind, usize), ParseError> {
    let mut end = start;
    while end < chars.len() && is_word_char(chars[end]) {
        end += 1;
    }
    let text: String = chars[start..end].iter().collect();
    let length = end - start;
    if let Some(number) = number(&text) {
        return Ok((TokenKind::Number(number, text), length));
    }
    if is_name(&text) {
        return Ok((TokenKind::Word(text), length));
    }
    Err(ParseError::new(start + 1, SyntaxError::InvalidName(text)))
}

/// Reads `text` as a plain decimal number: an optional `-`, digits, and an
/// optional `.` followed by digits. Forms such as `1e5`, `inf` or `.5` are
/// not numbers here, although Rust would parse some of them.
fn number(text: &str) -> Option<f64> {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = match unsigned.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (unsigned, None),
    };
    let digits = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit());
    if !digits(whole) || fraction.is_some_and(|fraction| !digits(fraction)) {
        return None;
    }
    text.parse().ok()
}

fn quoted(chars: &[char], start: usize) -> Result<(TokenKind, usize), ParseError> {
    let quote = chars[start];
    let Some(offset) = chars[start + 1..].iter().position(|&c| c == quote) else {
        return Err(ParseError::new(
            start + 1,
            SyntaxError::UnterminatedText(quote),
        ));
    };
    let text: String = chars[start + 1..start + 1 + offset].iter().collect();
    Ok((TokenKind::Text(text), offset + 2))
}

fn operator(chars: &[char], start: usize) -> Result<(TokenKind, usize), ParseError> {
    let next_is_equal = chars.get(start + 1) == Some(&'=');
    let (operator, length) = match (chars[start], next_is_equal) {
        ('=', true) => (Operator::Equal, 2),
        ('!', true) => (Operator::NotEqual, 2),
        ('<', true) => (Operator::LessOrEqual, 2),
        ('>', true) => (Operator::GreaterOrEqual, 2),
        ('<', false) => (Operator::Less, 1),
        ('>', false) => (Operator::Greater, 1),
        ('=', false) => {
            return Err(ParseError::new(
                start + 1,
                SyntaxError::Expected {
                    expected: "\"==\" to compare",
                    found: "\"=\"".to_string(),
                },
            ));
        }
        (other, _) => {
            return Err(ParseError::new(
                start + 1,
                SyntaxError::UnexpectedChar(other),
            ));
        }
    };
    Ok((TokenKind::Operator(operator), length))
}
