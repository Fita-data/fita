//! Names of domains, sources and attributes: letters of any language,
//! digits, `_` and `-`, nothing else.

mod common;

use common::*;

fn domain_with_attribute(name: &str) -> &'static str {
    let text = format!("{CUSTOMERS}  - {{ name: '{name}', type: text }}\n");
    Box::leak(text.into_boxed_str())
}

#[test]
fn names_may_use_letters_of_any_language_digits_underscores_and_dashes() {
    for name in ["razón_social", "tax-id2"] {
        let project = load_ok(&with("domains/customers.yaml", domain_with_attribute(name)));
        assert!(project
            .domain("customers")
            .unwrap()
            .attribute(name)
            .is_some());
    }
}

#[test]
fn other_names_are_errors() {
    for name in ["a b", "../x"] {
        let errors = load_errors(&with("domains/customers.yaml", domain_with_attribute(name)));
        assert_has(&errors, &format!("invalid attribute name {name:?}"));
    }
    let errors = load_errors(&with("domains/customers.yaml", domain_with_attribute("")));
    assert_has(&errors, "invalid attribute name \"\"");
}

#[test]
fn source_names_follow_the_same_rule() {
    let source = CRM.replace("name: crm", "name: '../crm'");
    let errors = load_errors(&with("sources/crm.yml", Box::leak(source.into_boxed_str())));
    assert_has(&errors, "invalid source name \"../crm\"");
}
