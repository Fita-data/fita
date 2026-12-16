//! The local part, domain and kind of domain of an email address.

use std::collections::BTreeSet;

/// Domains where the dots of the local part do not count and that are
/// written as `gmail.com`.
const GMAIL: [&str; 2] = ["gmail.com", "googlemail.com"];

/// The parts of one email address.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EmailParts {
    /// The local part without `+tag`, and for Gmail without dots.
    pub local: String,
    /// The domain, with `googlemail.com` written `gmail.com`.
    pub domain: String,
    /// `true` when the domain is a free email provider, else `false`.
    pub is_free: String,
}

/// Splits a normalized email address. `free` are the domains of free email
/// providers. Without `@` there are no parts.
pub fn split_email(address: &str, free: &BTreeSet<String>) -> Option<EmailParts> {
    let (local, domain) = address.rsplit_once('@')?;
    if local.is_empty() || domain.is_empty() {
        return None;
    }
    let gmail = GMAIL.contains(&domain);
    let domain = if gmail { GMAIL[0] } else { domain };
    let local = local.split_once('+').map_or(local, |(local, _)| local);
    let local = if gmail {
        local.replace('.', "")
    } else {
        local.to_string()
    };
    Some(EmailParts {
        local,
        domain: domain.to_string(),
        is_free: free.contains(domain).to_string(),
    })
}
