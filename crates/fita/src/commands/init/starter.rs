//! What `fita init` writes for a new domain: the domain file, with a prefix
//! for its ids, and the starter rules for the attributes it has.

use fita_config::schema::FileKind;
use fita_engine::suggest::NewAttribute;
use fita_normalize::{fold, AttributeType};

/// The attributes of a domain created without `--from`.
pub(crate) fn default_attributes() -> Vec<NewAttribute> {
    [
        ("tax_id", AttributeType::TaxId),
        ("legal_name", AttributeType::CompanyName),
        ("email", AttributeType::Email),
        ("phone", AttributeType::Phone),
    ]
    .into_iter()
    .map(|(name, attribute_type)| NewAttribute {
        name: name.to_string(),
        attribute_type,
    })
    .collect()
}

/// Whether `name` can name a domain or a source: letters, digits, `_` and
/// `-`.
pub(crate) fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
}

/// The prefix of the ids of `domain`: `cus` for customers, `sup` for
/// suppliers, else its first three letters in lower case without accents,
/// and a digit after them if another domain has that prefix.
pub(crate) fn domain_prefix(domain: &str, taken: &[&str]) -> String {
    let base: String = match domain {
        "customers" => "cus".to_string(),
        "suppliers" => "sup".to_string(),
        _ => fold(domain)
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_lowercase())
            .take(3)
            .collect(),
    };
    let base = if base.is_empty() {
        "rec".to_string()
    } else {
        base
    };
    if !taken.contains(&base.as_str()) {
        return base;
    }
    (2..)
        .map(|digit| format!("{base}{digit}"))
        .find(|prefix| !taken.contains(&prefix.as_str()))
        .unwrap_or(base)
}

/// Attributes whose values are about people, marked `personal`.
fn is_personal(attribute_type: AttributeType) -> bool {
    matches!(
        attribute_type,
        AttributeType::Email | AttributeType::Phone | AttributeType::PersonName
    )
}

/// `domains/<domain>.yaml`.
pub(crate) fn domain_file(domain: &str, prefix: &str, attributes: &[NewAttribute]) -> String {
    let mut text = format!(
        "{}\nname: {domain}\nprefix: {prefix}\nattributes:\n",
        FileKind::Domain.header()
    );
    for attribute in attributes {
        let personal = if is_personal(attribute.attribute_type) {
            ", personal: true"
        } else {
            ""
        };
        text.push_str(&format!(
            "  - {{ name: {}, type: {}{personal} }}\n",
            attribute.name,
            attribute.attribute_type.name()
        ));
    }
    text
}

/// The attribute a starter rule calls `name`: the one with that name, or
/// else the first of `attribute_type` (for types that say what an attribute
/// is on their own).
fn find<'a>(
    attributes: &'a [NewAttribute],
    name: &str,
    attribute_type: AttributeType,
) -> Option<&'a str> {
    attributes
        .iter()
        .find(|attribute| attribute.name == name)
        .or_else(|| match attribute_type {
            AttributeType::Code | AttributeType::Text | AttributeType::Date => None,
            _ => attributes
                .iter()
                .find(|attribute| attribute.attribute_type == attribute_type),
        })
        .map(|attribute| attribute.name.as_str())
}

/// `rules/<domain>.yaml` with the starter rules for `attributes`, each with
/// a comment that says what it does, and the number of rules.
pub(crate) fn rules_file(domain: &str, attributes: &[NewAttribute]) -> (String, usize) {
    let tax_id = find(attributes, "tax_id", AttributeType::TaxId);
    let name = find(attributes, "legal_name", AttributeType::CompanyName);
    let iban = find(attributes, "iban", AttributeType::Iban);
    let email = find(attributes, "email", AttributeType::Email);
    let phone = find(attributes, "phone", AttributeType::Phone);
    let address = find(attributes, "address", AttributeType::Address);
    let city = find(attributes, "city", AttributeType::Text);
    // Without a postcode column, the postcode of the address.
    let postcode = find(attributes, "postcode", AttributeType::Code)
        .map(ToString::to_string)
        .or_else(|| address.map(|address| format!("{address}.postcode")));

    let mut rules: Vec<String> = Vec::new();
    if let Some(tax_id) = tax_id {
        rules.push(format!(
            "  # Two records with the same valid tax id are the same company.\n  - name: same_tax_id\n    when: [equal({tax_id}), valid({tax_id})]\n    confidence: 1.0\n"
        ));
        rules.push(format!(
            "  # Two valid and different tax ids are never the same company.\n  - name: different_tax_id\n    when: [different({tax_id}), valid({tax_id})]\n    action: never_merge\n    on_conflict: keep_apart\n"
        ));
    }
    if let Some(name) = name {
        if let Some(iban) = iban {
            rules.push(format!(
                "  # Same bank account and very similar name: same company.\n  - name: same_iban_and_name\n    when: [equal({iban}), valid({iban}), similarity({name}) >= 0.85]\n    confidence: 0.95\n"
            ));
        }
        if let Some(email) = email {
            rules.push(format!(
                "  # Same email and similar name, sharing words: an agency's email is\n  # shared by its clients, whose names only start alike.\n  - name: same_email_and_name\n    when: [equal({email}), similarity({name}.core) >= 0.85, token_set({name}.core) >= 0.6]\n    confidence: 0.9\n"
            ));
        }
        if let Some(phone) = phone {
            rules.push(format!(
                "  # Same phone and similar name, sharing words.\n  - name: same_phone_and_name\n    when: [equal({phone}), valid({phone}), similarity({name}.core) >= 0.85, token_set({name}.core) >= 0.6]\n    confidence: 0.85\n"
            ));
        }
        if let Some(postcode) = &postcode {
            rules.push(format!(
                "  # Very similar name in the same postcode: a person should look.\n  - name: similar_name_same_postcode\n    when: [equal({postcode}), prefix({name}.core, 4), similarity({name}.core) >= 0.9]\n    confidence: 0.8\n    action: review\n"
            ));
        }
    }

    let survivorship: Vec<(Option<&str>, &str)> = vec![
        (tax_id, "[valid, most_frequent]"),
        (name, "[most_frequent, longest]"),
        (email, "[most_recent, most_frequent]"),
        (phone, "[valid, most_recent]"),
        (address, "[most_recent, longest]"),
        (
            find(attributes, "postcode", AttributeType::Code),
            "[most_frequent]",
        ),
        (city, "[most_frequent]"),
        (iban, "[valid, most_recent]"),
    ];

    let mut text = format!(
        "{}\ndomain: {domain}\nversion: 1\n",
        FileKind::Rules.header()
    );
    if rules.is_empty() {
        text.push_str("rules: []\n");
    } else {
        text.push_str("rules:\n");
        for rule in &rules {
            text.push_str(rule);
        }
    }
    let kept: Vec<(&str, &str)> = survivorship
        .into_iter()
        .filter_map(|(attribute, strategies)| Some((attribute?, strategies)))
        .collect();
    if !kept.is_empty() {
        text.push_str("survivorship:\n");
        for (attribute, strategies) in kept {
            text.push_str(&format!("  {attribute}: {strategies}\n"));
        }
    }
    (text, rules.len())
}
