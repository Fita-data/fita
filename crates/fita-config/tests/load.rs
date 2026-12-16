//! Loading projects: domains, sources, rules and the errors found in them.

mod common;

use fita_config::{load, Connector, LoadError, MatchRule, OnConflict, RuleAction};
use fita_core::Strategy;
use fita_expr::{CaseSensitive, Condition, Expr};
use fita_normalize::AttributeType;

use common::*;

#[test]
fn loads_a_valid_project() {
    let dir = project(&valid_files());
    let project = load(dir.path()).unwrap();

    assert_eq!(project.name, "demo");
    assert!(project.warnings.is_empty(), "{:?}", project.warnings);

    let customers = project.domain("customers").unwrap();
    assert_eq!(customers.prefix, "cus");
    assert_eq!(customers.attributes.len(), 4);
    assert_eq!(
        customers.attribute_types()["legal_name"],
        AttributeType::CompanyName
    );
    assert!(customers.attribute("email").unwrap().personal);

    let sources = project.sources_of("customers");
    assert_eq!(sources.len(), 2);
    assert_eq!(sources[0].name, "billing");
    assert_eq!(sources[0].modified_at.as_deref(), Some("updated"));
    assert_eq!(
        sources[0].connector,
        Connector::Csv {
            path: dir.path().join("data/billing.csv"),
            separator: Some(b';'),
            encoding: None,
            header_row: 1,
            quote: None,
        }
    );
    assert_eq!(
        sources[1].connector,
        // Without a separator, the reader detects it.
        Connector::Csv {
            path: dir.path().join("data/crm.csv"),
            separator: None,
            encoding: None,
            header_row: 1,
            quote: None,
        }
    );

    let rules = project.rules_of("customers").unwrap();
    assert_eq!(rules.version, Some(3));
    assert_eq!(
        rules.rules,
        vec![
            MatchRule {
                name: "same_tax_id_and_postcode".into(),
                condition: Expr::All(vec![
                    Expr::Condition(Condition::Equal("tax_id".into())),
                    Expr::Condition(Condition::Valid("tax_id".into())),
                    Expr::Condition(Condition::Equal("postcode".into())),
                ]),
                confidence: 0.95,
                action: RuleAction::Merge,
                on_conflict: OnConflict::Review,
                case_sensitive: CaseSensitive::default(),
            },
            MatchRule {
                name: "same_email".into(),
                condition: Expr::All(vec![Expr::Condition(Condition::Equal("email".into()))]),
                confidence: 0.9,
                action: RuleAction::Merge,
                on_conflict: OnConflict::Review,
                case_sensitive: CaseSensitive::default(),
            },
        ]
    );
    assert_eq!(rules.rules[0].attributes(), ["tax_id", "postcode"]);
    assert_eq!(
        rules.survivorship["tax_id"],
        vec![
            Strategy::Source(vec!["billing".into()]),
            Strategy::MostRecent
        ]
    );
}

#[test]
fn rules_and_sources_are_optional() {
    let project = load_ok(&[
        ("fita.yaml", SETTINGS),
        ("domains/customers.yaml", CUSTOMERS),
    ]);
    assert!(project.sources.is_empty());
    assert!(project.rules_of("customers").is_none());
}

#[test]
fn missing_settings_is_not_a_project() {
    let dir = project(&[("domains/customers.yaml", CUSTOMERS)]);
    assert!(matches!(load(dir.path()), Err(LoadError::NotAProject(_))));
}

#[test]
fn needs_at_least_one_domain() {
    let errors = load_errors(&[("fita.yaml", SETTINGS)]);
    assert_has(&errors, "domains: the project has no domains");
}

#[test]
fn reports_yaml_errors_with_the_file() {
    let errors = load_errors(&with("sources/crm.yml", "name: [unclosed\n"));
    assert_has(&errors, "sources/crm.yml:1:7: invalid YAML");
}

#[test]
fn rejects_unknown_keys() {
    let errors = load_errors(&with("fita.yaml", "name: demo\nnmae: typo\n"));
    assert_has(&errors, "fita.yaml:2:1: invalid YAML: unknown field `nmae`");
}

#[test]
fn rejects_unknown_attribute_types() {
    let domain = "name: customers\nprefix: cus\nattributes:\n  - { name: tax_id, type: nif }\n";
    let errors = load_errors(&[("fita.yaml", SETTINGS), ("domains/customers.yaml", domain)]);
    assert_has(
        &errors,
        "domains/customers.yaml: attribute \"tax_id\": unknown attribute type \"nif\"",
    );
}

#[test]
fn rejects_duplicate_attributes() {
    let domain = "name: customers\nprefix: cus\nattributes:\n  - { name: a, type: text }\n  - { name: a, type: code }\n";
    let errors = load_errors(&[("fita.yaml", SETTINGS), ("domains/customers.yaml", domain)]);
    assert_has(&errors, "attribute \"a\" is defined more than once");
}

#[test]
fn rejects_repeated_and_invalid_prefixes() {
    let suppliers =
        "name: suppliers\nprefix: cus\nattributes:\n  - { name: tax_id, type: tax_id }\n";
    let errors = load_errors(&with("domains/suppliers.yaml", suppliers));
    assert_has(
        &errors,
        "domains/suppliers.yaml: prefix \"cus\" is used by another domain",
    );

    let bad = "name: suppliers\nprefix: Sup_\nattributes:\n  - { name: tax_id, type: tax_id }\n";
    let errors = load_errors(&with("domains/suppliers.yaml", bad));
    assert_has(&errors, "invalid prefix \"Sup_\"");
}

#[test]
fn rejects_repeated_domain_names() {
    let copy = "name: customers\nprefix: cu2\nattributes:\n  - { name: tax_id, type: tax_id }\n";
    let errors = load_errors(&with("domains/copy.yaml", copy));
    assert_has(&errors, "domain \"customers\" is defined more than once");
}

#[test]
fn rejects_bad_sources() {
    let source = "\
name: erp
domain: suppliers
connector: { type: ftp, path: x }
key: id
mapping: { tax_id: nif }
";
    let errors = load_errors(&with("sources/erp.yaml", source));
    assert_has(&errors, "sources/erp.yaml: unknown domain \"suppliers\"");
    assert_has(&errors, "connector type \"ftp\" is not supported");

    let source = "\
name: erp
domain: customers
connector: { type: csv, path: erp.csv, separator: ';;' }
key: id
mapping: { vat: nif }
";
    let errors = load_errors(&with("sources/erp.yaml", source));
    assert_has(
        &errors,
        "attribute \"vat\" does not exist in domain \"customers\"",
    );
    assert_has(&errors, "separator \";;\" must be a single ASCII character");
}

#[test]
fn rejects_repeated_source_names() {
    let errors = load_errors(&with("sources/billing2.yaml", BILLING));
    assert_has(
        &errors,
        "sources/billing2.yaml: source \"billing\" is defined more than once",
    );
}

#[test]
fn rejects_confidence_out_of_range() {
    let rules = "\
domain: customers
rules:
  - name: too_sure
    when: [equal(tax_id)]
    confidence: 1.5
";
    let errors = load_errors(&with("rules/customers.yaml", rules));
    assert_has(
        &errors,
        "rules/customers.yaml:3:5: rule \"too_sure\": confidence must be between 0 and 1",
    );
}

#[test]
fn rejects_rules_on_unknown_attributes_and_functions() {
    let rules = "\
domain: customers
rules:
  - name: by_vat
    when: [equal(vat)]
  - name: made_up
    when: [same(tax_id)]
";
    let errors = load_errors(&with("rules/customers.yaml", rules));
    assert_has(
        &errors,
        "rule \"by_vat\": \"equal(vat)\": attribute \"vat\" does not exist",
    );
    assert_has(
        &errors,
        "rule \"made_up\": \"same(tax_id)\": unknown function \"same\"",
    );
}

#[test]
fn warns_and_skips_unsupported_rules() {
    let rules = "\
domain: customers
blocking:
  - [tax_id]
rules:
  - name: fuzzy_name
    when:
      - similarity(legal_name) >= 0.85
      - equal(postcode)
    action: review
  - name: different_tax_id
    when: [different(tax_id), valid(tax_id)]
    action: never_merge
  - name: same_tax_id
    when: [equal(tax_id)]
survivorship:
  tax_id: [pinned, valid, most_recent]
";
    let project = load_ok(&with("rules/customers.yaml", rules));
    let warnings: Vec<String> = project.warnings.iter().map(ToString::to_string).collect();
    assert_has(
        &warnings,
        "rules/customers.yaml: `blocking` is not supported in fita 0.1 and is ignored; see https://",
    );
    // fuzzy_name (action: review) and different_tax_id, the never_merge
    // example of ARCHITECTURE.md, both run now.
    assert!(
        !warnings.iter().any(|w| w.contains("fuzzy_name")),
        "{warnings:#?}"
    );
    assert!(
        !warnings.iter().any(|w| w.contains("different_tax_id")),
        "{warnings:#?}"
    );
    assert_has(
        &warnings,
        "survivorship of \"tax_id\": pinned is not supported yet",
    );

    let set = project.rules_of("customers").unwrap();
    let names: Vec<&str> = set.rules.iter().map(|rule| rule.name.as_str()).collect();
    assert_eq!(names, ["fuzzy_name", "different_tax_id", "same_tax_id"]);
    assert_eq!(set.rules[0].action, RuleAction::Review);
    assert_eq!(
        set.survivorship["tax_id"],
        vec![Strategy::Valid, Strategy::MostRecent]
    );
}

#[test]
fn rejects_bad_survivorship() {
    let rules = "\
domain: customers
survivorship:
  tax_id: [source(sap)]
  vat: [most_recent]
  email: [newest]
";
    let errors = load_errors(&with("rules/customers.yaml", rules));
    assert_has(
        &errors,
        "source \"sap\" does not exist in domain \"customers\"",
    );
    assert_has(&errors, "attribute \"vat\" does not exist");
    assert_has(&errors, "unknown survivorship strategy \"newest\"");
}

#[test]
fn rejects_rules_for_unknown_or_repeated_domains() {
    let errors = load_errors(&with("rules/other.yaml", "domain: suppliers\n"));
    assert_has(&errors, "rules/other.yaml: unknown domain \"suppliers\"");

    let errors = load_errors(&with("rules/again.yaml", "domain: customers\n"));
    assert_has(&errors, "domain \"customers\" has more than one rules file");
}

#[test]
fn collects_every_error() {
    let rules = "\
domain: customers
rules:
  - name: a
    when: [equal(nope)]
    confidence: -1
";
    let errors = load_errors(&with("rules/customers.yaml", rules));
    assert_eq!(errors.len(), 2, "{errors:#?}");
}

#[test]
fn ignores_files_that_are_not_yaml() {
    let mut files = valid_files();
    files.push(("sources/README.md", "not yaml: [\n"));
    let project = load_ok(&files);
    assert_eq!(project.sources.len(), 2);
}

#[test]
fn rejects_repeated_keys() {
    let errors = load_errors(&with("fita.yaml", "name: demo\nname: other\n"));
    assert_eq!(
        errors,
        ["fita.yaml:2:1: invalid YAML: duplicate mapping key: name, set DuplicateKeyPolicy in Options if acceptable"]
    );
}

#[test]
fn documented_keys_not_supported_in_0_1_warn_and_never_pass_silently() {
    let files = with(
        "fita.yaml",
        "name: p\npacks: [es@0.1]\nworking_store: postgres\n",
    );
    let project = load_ok(&files);
    let warnings: Vec<String> = project.warnings.iter().map(ToString::to_string).collect();
    assert_has(
        &warnings,
        "fita.yaml: `working_store` is not supported in fita 0.1 and is ignored",
    );
    let rules = "domain: customers\nrules:\n  - name: same_tax_id\n    when: [equal(tax_id)]\nmodel: { kind: fellegi_sunter }\n";
    let project = load_ok(&with("rules/customers.yaml", rules));
    let warnings: Vec<String> = project.warnings.iter().map(ToString::to_string).collect();
    assert_has(&warnings, "`model` is not supported in fita 0.1");
}
