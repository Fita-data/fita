//! Masking of personal values, for examples in summaries and reports.

/// `value` with most of its characters hidden, keeping enough to recognise
/// it: an email keeps the first letter of each part and its last domain
/// label (`a***@e***.example`), a phone its country code, first and last
/// digits (`+34 6** *** **1`), and any other value the first letter of each
/// word (`J*** P***`).
pub fn mask_personal(value: &str) -> String {
    let value = value.trim();
    if let Some((local, domain)) = value.split_once('@') {
        return mask_email(local, domain);
    }
    if looks_like_phone(value) {
        return mask_phone(value);
    }
    value
        .split_whitespace()
        .map(first_then_stars)
        .collect::<Vec<_>>()
        .join(" ")
}

fn first_then_stars(part: &str) -> String {
    match part.chars().next() {
        Some(first) => format!("{first}***"),
        None => String::new(),
    }
}

fn mask_email(local: &str, domain: &str) -> String {
    let labels: Vec<&str> = domain.split('.').collect();
    let masked = match labels.split_last() {
        Some((last, rest)) if !rest.is_empty() => {
            let mut parts: Vec<String> = rest.iter().map(|label| first_then_stars(label)).collect();
            parts.push((*last).to_string());
            parts.join(".")
        }
        _ => first_then_stars(domain),
    };
    format!("{}@{masked}", first_then_stars(local))
}

fn looks_like_phone(value: &str) -> bool {
    let digits = value.chars().filter(char::is_ascii_digit).count();
    digits >= 6
        && value
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '+' | ' ' | '-' | '.' | '(' | ')'))
}

fn mask_phone(value: &str) -> String {
    // The country code (`+34`) stays, then the first and last digit.
    // Written without spaces, as `+34600000001`, the code is taken as two
    // digits, the length of most country codes.
    let prefix_end = if value.starts_with('+') {
        value
            .char_indices()
            .skip(1)
            .find(|(_, c)| !c.is_ascii_digit())
            .map_or(3.min(value.len()), |(index, _)| index)
    } else {
        0
    };
    let (prefix, rest) = value.split_at(prefix_end);
    let total = rest.chars().filter(char::is_ascii_digit).count();
    let mut seen = 0;
    let masked: String = rest
        .chars()
        .map(|c| {
            if !c.is_ascii_digit() {
                return c;
            }
            seen += 1;
            if seen == 1 || seen == total {
                c
            } else {
                '*'
            }
        })
        .collect();
    format!("{prefix}{masked}")
}
