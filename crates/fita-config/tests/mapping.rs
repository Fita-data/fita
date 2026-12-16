//! `mapping` with `concat`, `key: _row` and the country of a record
//! (spec 04).

mod common;

use fita_config::{Mapping, ROW_KEY};

use common::*;

fn with_source(source: &str) -> Vec<(&'static str, &str)> {
    let mut files = valid_files();
    files.push(("sources/erp.yaml", source));
    files
}

fn with_domain(domain: &str) -> Vec<(&'static str, &str)> {
    let mut files = valid_files();
    files.retain(|(path, _)| *path != "domains/customers.yaml");
    files.push(("domains/customers.yaml", domain));
    files
}

#[test]
fn columns_can_be_joined() {
    let project = load_ok(&with_source(
        "\
name: erp
domain: customers
connector: { type: csv, path: data/erp.csv }
key: id
mapping:
  legal_name: { concat: [nombre, forma] }
  postcode: { concat: [cp], separator: '-' }
  tax_id: nif
",
    ));
    let erp = project.sources_of("customers")[2];
    assert_eq!(
        erp.mapping["legal_name"],
        Mapping::Concat {
            columns: vec!["nombre".into(), "forma".into()],
            separator: " ".into(),
        }
    );
    assert_eq!(erp.mapping["postcode"].columns(), ["cp"]);
    assert_eq!(erp.mapping["tax_id"], Mapping::Column("nif".into()));
}

#[test]
fn joins_need_columns() {
    for (mapping, message) in [
        (
            "{ concat: [] }",
            "attribute \"legal_name\": concat needs at least one column",
        ),
        (
            "{ concat: [a, ''] }",
            "attribute \"legal_name\" is mapped to an empty column",
        ),
        (
            "{ concat: [a], with: b }",
            "unknown field `with`, expected one of concat, separator",
        ),
    ] {
        let source = format!(
            "name: erp\ndomain: customers\nconnector: {{ type: csv, path: e.csv }}\nkey: id\nmapping:\n  legal_name: {mapping}\n"
        );
        let files = with_source(&source);
        let dir = project(&files);
        let errors = match fita_config::load(dir.path()) {
            Err(fita_config::LoadError::Invalid { errors, .. }) => {
                errors.iter().map(ToString::to_string).collect::<Vec<_>>()
            }
            other => panic!("{mapping}: expected errors, got {other:?}"),
        };
        assert_has(&errors, message);
    }
}

#[test]
fn row_numbers_as_keys_warn_that_ids_follow_the_order() {
    let project = load_ok(&with_source(
        "name: erp\ndomain: customers\nconnector: { type: csv, path: e.csv }\nkey: _row\nmapping: { tax_id: nif }\n",
    ));
    assert_eq!(project.sources_of("customers")[2].key, ROW_KEY);
    let warnings: Vec<String> = project.warnings.iter().map(ToString::to_string).collect();
    assert_has(
        &warnings,
        "sources/erp.yaml: key: _row: ids depend on row order",
    );
}

#[test]
fn the_country_attribute() {
    let named = "name: customers\nprefix: cus\nattributes:\n  - { name: tax_id, type: tax_id }\n  - { name: legal_name, type: company_name }\n  - { name: email, type: email }\n  - { name: postcode, type: code }\n  - { name: country, type: code }\n";
    let project = load_ok(&with_domain(named));
    let customers = project.domain("customers").unwrap();
    assert_eq!(customers.country_attribute().unwrap().name, "country");

    let marked = "name: customers\nprefix: cus\nattributes:\n  - { name: tax_id, type: tax_id }\n  - { name: legal_name, type: company_name }\n  - { name: email, type: email }\n  - { name: postcode, type: code }\n  - { name: country, type: text }\n  - { name: pais, type: code, role: country }\n";
    let project = load_ok(&with_domain(marked));
    assert_eq!(
        project
            .domain("customers")
            .unwrap()
            .country_attribute()
            .unwrap()
            .name,
        "pais"
    );

    let none = load_ok(&valid_files());
    assert!(none
        .domain("customers")
        .unwrap()
        .country_attribute()
        .is_none());
}

#[test]
fn country_role_mistakes() {
    for (attributes, message) in [
        (
            "  - { name: pais, type: text, role: country }\n",
            "attribute \"pais\": role country is only for code attributes, not text",
        ),
        (
            "  - { name: pais, type: code, role: country }\n  - { name: nation, type: code, role: country }\n",
            "only one attribute can have role country, and pais, nation do",
        ),
        (
            "  - { name: pais, type: code, role: nation }\n",
            "unknown variant `nation`, expected one of country",
        ),
    ] {
        let domain = format!(
            "name: customers\nprefix: cus\nattributes:\n  - {{ name: tax_id, type: tax_id }}\n  - {{ name: legal_name, type: company_name }}\n  - {{ name: email, type: email }}\n  - {{ name: postcode, type: code }}\n{attributes}"
        );
        assert_has(&load_errors(&with_domain(&domain)), message);
    }
}

#[test]
fn countries_by_code_or_name() {
    let project = load_ok(&valid_files());
    let countries = &project.countries;
    for (value, code) in [
        ("ES", "ES"),
        ("es", "ES"),
        ("ESP", "ES"),
        ("E.S.P.", "ES"),
        ("España", "ES"),
        ("ESPAÑA", "ES"),
        ("espanya", "ES"),
        ("Spain", "ES"),
        ("Estados Unidos", "US"),
        ("EE.UU.", "US"),
        ("U.S.A.", "US"),
        ("UK", "GB"),
        ("Francia", "FR"),
        ("FRA", "FR"),
    ] {
        assert_eq!(countries.code(value).as_deref(), Some(code), "{value}");
    }
    for value in ["Narnia", "XX", "EU", ""] {
        assert_eq!(countries.code(value), None, "{value}");
    }
    // Only the packs of the project are packs of a country.
    assert_eq!(countries.pack("ES"), Some("es"));
    assert_eq!(countries.pack("US"), None);
}
