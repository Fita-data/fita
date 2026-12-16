//! Databases, read only. PostgreSQL is the one in 0.1.
//!
//! Connection URLs come from project files, which must never hold a
//! password: they name environment variables as `${VAR}`, expanded here
//! just before connecting. No message ever shows a whole URL, only
//! [`redacted`] origins.

pub mod grant;
pub mod postgres;
pub mod text;

/// `text` with every `${VAR}` replaced by the value of `VAR` as `lookup`
/// gives it. A variable without value is an error that names it.
pub fn expand_vars(
    text: &str,
    lookup: impl Fn(&str) -> Option<String>,
) -> Result<String, MissingVar> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find('}') else {
            out.push_str(&rest[start..]);
            return Ok(out);
        };
        let name = &after[..end];
        let value = lookup(name).ok_or_else(|| MissingVar(name.to_string()))?;
        out.push_str(&value);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// An environment variable a connection URL names that is not set.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the environment variable {0} is not set")]
pub struct MissingVar(pub String);

/// The names of the variables `text` refers to as `${VAR}`.
pub fn var_names(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("${") {
        let after = &rest[start + 2..];
        let Some(end) = after.find('}') else { break };
        names.push(after[..end].to_string());
        rest = &after[end + 1..];
    }
    names
}

/// A connection URL without user, password or parameters:
/// `postgres://host:5432/db`. What messages and summaries show.
pub fn redacted(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return "postgres://…".into();
    };
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let rest = rest.rsplit_once('@').map_or(rest, |(_, host)| host);
    format!("{scheme}://{rest}")
}
