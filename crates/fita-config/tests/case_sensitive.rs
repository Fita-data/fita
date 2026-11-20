//! `case_sensitive`: whether rules compare values with their case, chosen for
//! the project in fita.yaml and for one attribute in its domain.

mod common;

use std::collections::BTreeMap;

use fita_core::{NormalizedRecord, RecordKey};

use common::*;

const DOMAIN: &str = "\
name: customers
prefix: cus
attributes:
  - { name: city, type: text }
  - { name: code, type: code, case_sensitive: true }
  - { name: street, type: address, case_sensitive: false }
  - { name: email, type: email }
";

const RULES: &str = "\
domain: customers
rules:
  - name: same_city
    when: [equal(city)]
";

fn files(settings: &'static str) -> Vec<(&'static str, &'static str)> {
    let mut files = with("domains/customers.yaml", DOMAIN);
    files.retain(|(path, _)| !path.starts_with("sources/") && !path.starts_with("rules/"));
    files.retain(|(path, _)| *path != "fita.yaml");
    files.push(("fita.yaml", settings));
    files.push(("rules/customers.yaml", RULES));
    files
}

fn flags(settings: &'static str) -> Vec<(String, bool)> {
    let project = load_ok(&files(settings));
    let domain = project.domain("customers").unwrap();
    domain
        .attributes
        .iter()
        .map(|attribute| (attribute.name.clone(), attribute.case_sensitive))
        .collect()
}

fn flag(pairs: &[(&str, bool)]) -> Vec<(String, bool)> {
    pairs
        .iter()
        .map(|(name, on)| (name.to_string(), *on))
        .collect()
}

fn record(id: &str, city: &str) -> NormalizedRecord {
    NormalizedRecord {
        key: RecordKey::new("test", id),
        values: BTreeMap::from([("city".to_string(), city.to_string())]),
        modified_at: None,
        valid: Default::default(),
    }
}

#[test]
fn by_default_rules_ignore_case() {
    assert_eq!(
        flags("name: demo\npacks: [es@0.1]\n"),
        flag(&[
            ("city", false),
            ("code", true),
            ("street", false),
            ("email", false)
        ])
    );
}

#[test]
fn the_project_chooses_for_attributes_that_do_not_say() {
    assert_eq!(
        flags("name: demo\npacks: [es@0.1]\ncase_sensitive: true\n"),
        flag(&[
            ("city", true),
            ("code", true),
            ("street", false),
            ("email", true)
        ])
    );
}

#[test]
fn rules_follow_the_choice() {
    let (madrid, upper) = (record("1", "Madrid"), record("2", "MADRID"));
    let project = load_ok(&files("name: demo\npacks: [es@0.1]\n"));
    let rule = &project.rules_of("customers").unwrap().rules[0];
    assert!(rule.matches(&madrid, &upper));

    let project = load_ok(&files(
        "name: demo\npacks: [es@0.1]\ncase_sensitive: true\n",
    ));
    let rule = &project.rules_of("customers").unwrap().rules[0];
    assert!(rule.case_sensitive.contains("city"));
    assert!(!rule.matches(&madrid, &upper));
}

#[test]
fn case_sensitive_on_a_type_normalized_to_one_case_is_a_warning() {
    let domain = "\
name: customers
prefix: cus
attributes:
  - { name: tax_id, type: tax_id, case_sensitive: true }
  - { name: email, type: email, case_sensitive: false }
  - { name: city, type: text, case_sensitive: true }
";
    let mut files = with("domains/customers.yaml", domain);
    files.retain(|(path, _)| !path.starts_with("sources/") && !path.starts_with("rules/"));
    let project = load_ok(&files);
    let warnings: Vec<String> = project.warnings.iter().map(ToString::to_string).collect();
    assert_eq!(
        warnings,
        [
            "domains/customers.yaml: attribute \"tax_id\": case_sensitive has no effect, tax_id values are normalized to one case",
            "domains/customers.yaml: attribute \"email\": case_sensitive has no effect, email values are normalized to one case",
        ]
    );
}

#[test]
fn the_project_choice_never_warns() {
    // The project setting applies to every attribute, so types normalized to
    // one case are not worth a warning there.
    let project = load_ok(&with(
        "fita.yaml",
        "name: demo\npacks: [es@0.1]\ncase_sensitive: true\n",
    ));
    assert!(project.warnings.is_empty(), "{:?}", project.warnings);
}

#[test]
fn case_sensitive_must_be_true_or_false() {
    let errors = load_errors(&with(
        "fita.yaml",
        "name: demo\npacks: [es@0.1]\ncase_sensitive: maybe\n",
    ));
    // Only the YAML error: without fita.yaml, packs are not judged either.
    assert_eq!(errors, ["fita.yaml:3:17: invalid YAML: invalid boolean"]);
    let domain = "\
name: customers
prefix: cus
attributes:
  - { name: city, type: text, case_sensitive: sometimes }
";
    let errors = load_errors(&with("domains/customers.yaml", domain));
    assert_has(&errors, "domains/customers.yaml:4:47: invalid YAML");
}
