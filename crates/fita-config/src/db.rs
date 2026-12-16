//! Checks of database connectors that do not need a database.

/// Whether a connection URL as written in a project file has a password
/// that is not a `${VAR}` reference: in its user part
/// (`postgres://user:secret@host`) or as a `password=` parameter.
pub fn has_literal_password(url: &str) -> bool {
    let is_reference = |text: &str| {
        let text = text.trim();
        text.is_empty()
            || (text.starts_with("${") && text.ends_with('}') && !text[2..].contains("${"))
    };
    let Some((_, rest)) = url.split_once("://") else {
        return false;
    };
    let (address, query) = match rest.split_once('?') {
        Some((address, query)) => (address, Some(query)),
        None => (rest, None),
    };
    let authority = address.split('/').next().unwrap_or_default();
    if let Some((user, _)) = authority.rsplit_once('@') {
        if let Some((_, password)) = user.split_once(':') {
            if !is_reference(password) {
                return true;
            }
        }
    }
    query.is_some_and(|query| {
        query.split('&').any(|pair| match pair.split_once('=') {
            Some((key, value)) => key.eq_ignore_ascii_case("password") && !is_reference(value),
            None => false,
        })
    })
}

/// Whether a query starts with `select` or `with`, after its comments and
/// spaces: the only queries fita reads.
pub fn is_select(query: &str) -> bool {
    let mut rest = query;
    loop {
        rest = rest.trim_start();
        if let Some(comment) = rest.strip_prefix("--") {
            rest = comment.split_once('\n').map_or("", |(_, after)| after);
        } else if let Some(comment) = rest.strip_prefix("/*") {
            let Some((_, after)) = comment.split_once("*/") else {
                return false;
            };
            rest = after;
        } else {
            break;
        }
    }
    let word: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect::<String>()
        .to_ascii_lowercase();
    word == "select" || word == "with"
}
