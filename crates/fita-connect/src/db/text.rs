//! PostgreSQL values, in the binary format the server sends them, as the
//! text the engine reads.
//!
//! Only the types below are read; any other is an error that asks for a
//! cast, so no value is ever turned into text the wrong way.

use jiff::civil::{Date, DateTime};
use jiff::{SignedDuration, Timestamp};

/// Days between 1970-01-01 and 2000-01-01, the PostgreSQL epoch.
const EPOCH_DAYS: i64 = 10_957;
/// Microseconds between 1970-01-01 and 2000-01-01.
const EPOCH_MICROS: i64 = EPOCH_DAYS * 86_400 * 1_000_000;

/// The PostgreSQL types read as text, by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `text`, `varchar`, `name`.
    Text,
    /// `char(n)`: its padding spaces are removed.
    Char,
    /// `int2`.
    Int2,
    /// `int4`.
    Int4,
    /// `int8`.
    Int8,
    /// `numeric`: exact, never through a float.
    Numeric,
    /// `float4`.
    Float4,
    /// `float8`.
    Float8,
    /// `bool`.
    Bool,
    /// `date`.
    Date,
    /// `timestamp`, without time zone.
    Timestamp,
    /// `timestamptz`, written in UTC.
    TimestampTz,
    /// `uuid`.
    Uuid,
    /// `json`.
    Json,
    /// `jsonb`.
    Jsonb,
}

impl Kind {
    /// The kind of a type by its PostgreSQL name, such as `varchar`.
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "text" | "varchar" | "name" => Kind::Text,
            "bpchar" | "char" => Kind::Char,
            "int2" => Kind::Int2,
            "int4" => Kind::Int4,
            "int8" => Kind::Int8,
            "numeric" => Kind::Numeric,
            "float4" => Kind::Float4,
            "float8" => Kind::Float8,
            "bool" => Kind::Bool,
            "date" => Kind::Date,
            "timestamp" => Kind::Timestamp,
            "timestamptz" => Kind::TimestampTz,
            "uuid" => Kind::Uuid,
            "json" => Kind::Json,
            "jsonb" => Kind::Jsonb,
            _ => return None,
        })
    }
}

/// A value the server sent that is not what its type says.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("a {kind:?} value of {length} bytes cannot be read")]
pub struct Malformed {
    /// The type.
    pub kind: Kind,
    /// Its length in bytes.
    pub length: usize,
}

/// A value of `kind` in binary format as text.
pub fn to_text(kind: Kind, bytes: &[u8]) -> Result<String, Malformed> {
    let malformed = || Malformed {
        kind,
        length: bytes.len(),
    };
    let text = match kind {
        Kind::Text => utf8(bytes).ok_or_else(malformed)?.to_string(),
        Kind::Char => utf8(bytes)
            .ok_or_else(malformed)?
            .trim_end_matches(' ')
            .to_string(),
        Kind::Int2 => i16::from_be_bytes(array(bytes).ok_or_else(malformed)?).to_string(),
        Kind::Int4 => i32::from_be_bytes(array(bytes).ok_or_else(malformed)?).to_string(),
        Kind::Int8 => i64::from_be_bytes(array(bytes).ok_or_else(malformed)?).to_string(),
        Kind::Numeric => numeric(bytes).ok_or_else(malformed)?,
        Kind::Float4 => float(
            f64::from(f32::from_be_bytes(array(bytes).ok_or_else(malformed)?)),
            true,
        ),
        Kind::Float8 => float(
            f64::from_be_bytes(array(bytes).ok_or_else(malformed)?),
            false,
        ),
        Kind::Bool => match bytes {
            [0] => "false".into(),
            [1] => "true".into(),
            _ => return Err(malformed()),
        },
        Kind::Date => {
            date(i32::from_be_bytes(array(bytes).ok_or_else(malformed)?)).ok_or_else(malformed)?
        }
        Kind::Timestamp => timestamp(
            i64::from_be_bytes(array(bytes).ok_or_else(malformed)?),
            false,
        )
        .ok_or_else(malformed)?,
        Kind::TimestampTz => timestamp(
            i64::from_be_bytes(array(bytes).ok_or_else(malformed)?),
            true,
        )
        .ok_or_else(malformed)?,
        Kind::Uuid => uuid(&array::<16>(bytes).ok_or_else(malformed)?),
        Kind::Json => compact_json(utf8(bytes).ok_or_else(malformed)?),
        Kind::Jsonb => match bytes.split_first() {
            Some((1, rest)) => compact_json(utf8(rest).ok_or_else(malformed)?),
            _ => return Err(malformed()),
        },
    };
    Ok(text)
}

fn utf8(bytes: &[u8]) -> Option<&str> {
    std::str::from_utf8(bytes).ok()
}

fn array<const N: usize>(bytes: &[u8]) -> Option<[u8; N]> {
    bytes.try_into().ok()
}

/// A float in its shortest form that reads back as the same number. A
/// `float4` is written as the `f32` it is, so `0.1` stays `0.1`.
fn float(number: f64, single: bool) -> String {
    if number.is_nan() {
        return "NaN".into();
    }
    if number.is_infinite() {
        return if number > 0.0 {
            "Infinity"
        } else {
            "-Infinity"
        }
        .into();
    }
    if single {
        format!("{}", number as f32)
    } else {
        format!("{number}")
    }
}

/// `numeric` in binary: digit count, weight, sign and display scale, then
/// the digits in base 10,000.
fn numeric(bytes: &[u8]) -> Option<String> {
    let word =
        |at: usize| -> Option<u16> { Some(u16::from_be_bytes(array(bytes.get(at..at + 2)?)?)) };
    let count = usize::from(word(0)?);
    let weight = i64::from(word(2)? as i16);
    let sign = word(4)?;
    let scale = usize::from(word(6)?);
    if bytes.len() != 8 + 2 * count {
        return None;
    }
    match sign {
        0x0000 | 0x4000 => {}
        0xC000 => return Some("NaN".into()),
        0xD000 => return Some("Infinity".into()),
        0xF000 => return Some("-Infinity".into()),
        _ => return None,
    }
    let digits: Vec<u16> = (0..count)
        .map(|index| word(8 + 2 * index))
        .collect::<Option<_>>()?;
    if digits.iter().any(|digit| *digit > 9_999) {
        return None;
    }
    // Groups of four decimal digits from `weight` down to the last one the
    // scale needs. Group `weight - k` is `digits[k]`, or zero past the end.
    let group = |position: i64| -> u16 {
        usize::try_from(weight - position)
            .ok()
            .and_then(|index| digits.get(index).copied())
            .unwrap_or(0)
    };
    let mut integer = String::new();
    for position in (0..=weight.max(0)).rev() {
        if integer.is_empty() {
            integer = group(position).to_string();
        } else {
            integer.push_str(&format!("{:04}", group(position)));
        }
    }
    let mut fraction = String::new();
    let groups = scale.div_ceil(4) as i64;
    for position in 1..=groups {
        fraction.push_str(&format!("{:04}", group(-position)));
    }
    fraction.truncate(scale);
    let negative = sign == 0x4000 && (integer != "0" || fraction.bytes().any(|b| b != b'0'));
    let mut text = String::new();
    if negative {
        text.push('-');
    }
    text.push_str(&integer);
    if !fraction.is_empty() {
        text.push('.');
        text.push_str(&fraction);
    }
    Some(text)
}

/// `date`: days since 2000-01-01.
fn date(days: i32) -> Option<String> {
    match days {
        i32::MAX => return Some("infinity".into()),
        i32::MIN => return Some("-infinity".into()),
        _ => {}
    }
    let date = Date::new(1970, 1, 1)
        .ok()?
        .checked_add(SignedDuration::from_hours(
            24 * (i64::from(days) + EPOCH_DAYS),
        ))
        .ok()?;
    Some(date.strftime("%Y-%m-%d").to_string())
}

/// `timestamp` and `timestamptz`: microseconds since 2000-01-01, in UTC
/// for `timestamptz`. Fractions of a second only when there are some.
fn timestamp(micros: i64, utc: bool) -> Option<String> {
    match micros {
        i64::MAX => return Some("infinity".into()),
        i64::MIN => return Some("-infinity".into()),
        _ => {}
    }
    let at = Timestamp::from_microsecond(micros.checked_add(EPOCH_MICROS)?).ok()?;
    let civil: DateTime = at.to_zoned(jiff::tz::TimeZone::UTC).datetime();
    let mut text = civil.strftime("%Y-%m-%dT%H:%M:%S").to_string();
    let fraction = micros.rem_euclid(1_000_000);
    if fraction != 0 {
        let digits = format!("{fraction:06}");
        text.push('.');
        text.push_str(digits.trim_end_matches('0'));
    }
    if utc {
        text.push('Z');
    }
    Some(text)
}

fn uuid(bytes: &[u8; 16]) -> String {
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// JSON without the spaces and line breaks between its tokens. Strings and
/// numbers stay exactly as they are.
fn compact_json(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    let mut in_string = false;
    let mut escaped = false;
    for c in json.chars() {
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
        } else if c == '"' {
            in_string = true;
            out.push(c);
        } else if !c.is_whitespace() {
            out.push(c);
        }
    }
    out
}
