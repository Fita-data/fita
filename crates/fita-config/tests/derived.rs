//! Derived attributes such as `legal_name.core` (spec 04): they exist
//! because their parent does, rules and survivorship can use them, and
//! they cannot be declared, mapped or validated.

mod common;

use fita_normalize::AttributeType;

use common::*;

fn with_rules(rules: &str) -> Vec<(&'static str, &str)> {
    let mut files = valid_files();
    files.retain(|(path, _)| *path != "rules/customers.yaml");
    files.push(("rules/customers.yaml", rules));
    files
}

#[test]
fn parents_bring_their_parts() {
    let project = load_ok(&valid_files());
    let domain = project.domain("customers").unwrap();
    let names: Vec<&str> = domain.derived.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "tax_id.kind",
            "legal_name.core",
            "legal_name.legal_form",
            "email.local",
            "email.domain",
            "email.is_free",
        ]
    );
    let core = domain.attribute("legal_name.core").unwrap();
    assert_eq!(core.derived_from.as_deref(), Some("legal_name"));
    assert_eq!(core.attribute_type, AttributeType::CompanyName);
    // They share personal with their parent.
    assert!(domain.attribute("email.local").unwrap().personal);
    assert!(domain.attribute("postcode.kind").is_none());
}

#[test]
fn rules_and_survivorship_can_use_them() {
    let project = load_ok(&with_rules(
        "\
domain: customers
rules:
  - name: same_core
    when: [equal(legal_name.core), equal(tax_id.kind), similarity(legal_name.core) >= 0.9]
    confidence: 0.9
survivorship:
  legal_name.core: [source(billing)]
",
    ));
    assert_eq!(project.rules_of("customers").unwrap().rules.len(), 1);
}

#[test]
fn valid_on_a_part_suggests_the_parent() {
    let errors = load_errors(&with_rules(
        "domain: customers\nrules:\n  - name: r\n    when: [equal(tax_id), valid(tax_id.kind)]\n    confidence: 0.9\n",
    ));
    assert_has(
        &errors,
        "tax_id.kind is derived and derived attributes are not validated; use valid(tax_id)",
    );
}

#[test]
fn parts_a_type_does_not_have_are_unknown() {
    let errors = load_errors(&with_rules(
        "domain: customers\nrules:\n  - name: r\n    when: [equal(postcode.core)]\n    confidence: 0.9\n",
    ));
    assert_has(&errors, "attribute \"postcode.core\" does not exist");
}

#[test]
fn attributes_cannot_be_named_like_parts() {
    let errors = load_errors(&with(
        "domains/customers.yaml",
        "name: customers\nprefix: cus\nattributes:\n  - { name: legal_name, type: company_name }\n  - { name: legal_name.core, type: text }\n",
    ));
    assert_has(
        &errors,
        "attribute \"legal_name.core\": names cannot have a dot",
    );
}

#[test]
fn sources_map_the_parent_not_the_part() {
    let mut files = valid_files();
    files.push((
        "sources/erp.yaml",
        "name: erp\ndomain: customers\nconnector: { type: csv, path: data/erp.csv }\nkey: id\nmapping:\n  legal_name.core: nombre\n",
    ));
    let errors = load_errors(&files);
    assert_has(
        &errors,
        "legal_name.core is derived from legal_name when fita normalizes it; map legal_name instead",
    );
}

#[test]
fn source_columns_may_have_dots() {
    let mut files = valid_files();
    files.push((
        "sources/erp.yaml",
        "name: erp\ndomain: customers\nconnector: { type: csv, path: data/erp.csv }\nkey: id\nmapping:\n  legal_name: legal_name.core\n",
    ));
    let project = load_ok(&files);
    let erp = project.sources_of("customers")[2];
    assert_eq!(erp.mapping["legal_name"].columns(), ["legal_name.core"]);
}
