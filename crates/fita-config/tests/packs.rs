//! Loading the packs listed in `fita.yaml`, or the bundled ones.

mod common;

use std::collections::BTreeMap;

use fita_config::{load, LoadError, Project};
use fita_normalize::{AttributeType, Extension, PackConfig};

use common::*;

const XX_PACK: &str = "\
pack: xx
version: 0.1.0
country: XX
fita: \">=0.1\"
extends:
  tax_id: { validator: es_tax_id, strip_prefix: [XX] }
";

fn load_with_packs(settings: &str, packs: &[(&str, &str)]) -> Result<Project, LoadError> {
    let mut files = with("fita.yaml", "");
    files.retain(|(path, _)| *path != "fita.yaml");
    files.push(("fita.yaml", settings));
    files.extend_from_slice(packs);
    let dir = project(&files);
    load(dir.path())
}

/// Like [`load_with_packs`], without the rules file: for projects with no
/// packs, where `valid()` in the rules would rightly be an error.
fn load_without_rules(settings: &str, packs: &[(&str, &str)]) -> Result<Project, LoadError> {
    let mut files = with("fita.yaml", "");
    files.retain(|(path, _)| *path != "fita.yaml" && !path.starts_with("rules/"));
    files.push(("fita.yaml", settings));
    files.extend_from_slice(packs);
    let dir = project(&files);
    load(dir.path())
}

fn pack_errors(settings: &str, packs: &[(&str, &str)]) -> Vec<String> {
    errors_of(load_with_packs(settings, packs))
}

fn errors_of(result: Result<Project, LoadError>) -> Vec<String> {
    match result {
        Err(LoadError::Invalid { errors, .. }) => errors.iter().map(ToString::to_string).collect(),
        other => panic!("expected validation errors, got {other:?}"),
    }
}

#[test]
fn the_listed_es_pack_is_loaded_from_the_project() {
    let project = load_ok(&valid_files());
    assert!(project.warnings.is_empty(), "{:?}", project.warnings);
    let company_names = project.packs[0].parts.company_names.clone();
    assert_eq!(
        company_names
            .unwrap()
            .split("Panadería Ficticia, S.L.")
            .legal_form,
        Some("SL".to_string())
    );
    assert_eq!(
        project.packs,
        [PackConfig {
            parts: project.packs[0].parts.clone(),
            name: "es".to_string(),
            extends: BTreeMap::from([
                (
                    AttributeType::TaxId,
                    Extension {
                        strip_prefix: vec!["ES".to_string()],
                        normalizer: Some("es_tax_id".to_string()),
                        validator: Some("es_tax_id".to_string()),
                        claim: None,
                    },
                ),
                (
                    AttributeType::Phone,
                    Extension {
                        strip_prefix: Vec::new(),
                        normalizer: Some("es_phone".to_string()),
                        validator: Some("es_phone".to_string()),
                        claim: Some("es_phone".to_string()),
                    },
                ),
                (
                    AttributeType::Iban,
                    Extension {
                        strip_prefix: Vec::new(),
                        normalizer: Some("es_iban".to_string()),
                        validator: Some("es_iban".to_string()),
                        claim: Some("es_iban".to_string()),
                    },
                ),
                (
                    AttributeType::Bic,
                    Extension {
                        strip_prefix: Vec::new(),
                        normalizer: None,
                        validator: Some("es_bic".to_string()),
                        claim: Some("es_bic".to_string()),
                    },
                ),
                (
                    AttributeType::Amount,
                    Extension {
                        strip_prefix: Vec::new(),
                        normalizer: Some("es_amount".to_string()),
                        validator: Some("es_amount".to_string()),
                        claim: Some("es_amount".to_string()),
                    },
                ),
                (
                    AttributeType::Date,
                    Extension {
                        strip_prefix: Vec::new(),
                        normalizer: Some("es_date".to_string()),
                        validator: Some("es_date".to_string()),
                        claim: Some("es_date".to_string()),
                    },
                ),
            ]),
        }]
    );
}

#[test]
fn an_empty_list_means_no_packs() {
    let project = load_without_rules("name: demo\npacks: []\n", &[]).unwrap();
    assert!(project.packs.is_empty());
}

#[test]
fn without_packs_valid_is_an_error_that_says_why() {
    let errors = pack_errors("name: demo\npacks: []\n", &[]);
    assert_eq!(
        errors,
        ["rules/customers.yaml:5:33: rule \"same_tax_id_and_postcode\": \"valid(tax_id)\": no validator checks attribute \"tax_id\", so valid(tax_id) would never hold; no attribute of customers has one"]
    );
}

#[test]
fn a_pack_that_fails_to_load_does_not_blame_valid() {
    // The pack error is the cause; valid(tax_id) in the rules is not.
    let errors = pack_errors("name: demo\npacks: [es@0.2]\n", &[]);
    assert_eq!(errors.len(), 1, "{errors:#?}");
    assert!(errors[0].starts_with("fita.yaml: "), "{errors:#?}");
}

#[test]
fn loads_the_listed_packs_from_the_project() {
    let settings = "name: demo\npacks: [xx@0.1]\n";
    let project = load_with_packs(settings, &[("packs/xx/pack.yaml", XX_PACK)]).unwrap();
    assert!(project.warnings.is_empty(), "{:?}", project.warnings);
    assert_eq!(
        project.packs,
        [PackConfig {
            parts: Default::default(),
            name: "xx".to_string(),
            extends: BTreeMap::from([(
                AttributeType::TaxId,
                Extension {
                    strip_prefix: vec!["XX".to_string()],
                    normalizer: None,
                    validator: Some("es_tax_id".to_string()),
                    claim: None,
                },
            )]),
        }]
    );
}

#[test]
fn warns_about_extensions_not_supported_yet() {
    // A phone extension without functions has nothing the engine can run.
    let manifest = format!("{XX_PACK}  phone: {{ default_region: XX }}\n");
    let project = load_with_packs(
        "name: demo\npacks: [xx@0.1]\n",
        &[("packs/xx/pack.yaml", &manifest)],
    )
    .unwrap();
    assert_eq!(project.packs.len(), 1);
    assert_eq!(
        project.warnings[0].to_string(),
        "packs/xx/pack.yaml: pack \"xx\": extensions not supported yet are ignored: phone"
    );
}

#[test]
fn rejects_bad_pack_entries() {
    let errors = pack_errors("name: demo\npacks: [xx, xx@abc, ../xx@0.1, yy@0.1]\n", &[]);
    assert_has(
        &errors,
        "fita.yaml: pack \"xx\" needs a version, such as \"xx@0.1\"",
    );
    assert_has(&errors, "fita.yaml: pack \"xx@abc\": invalid version");
    assert_has(
        &errors,
        "fita.yaml: pack \"../xx@0.1\": invalid name \"../xx\"",
    );
    assert_has(
        &errors,
        "fita.yaml: pack \"yy@0.1\" not found, expected packs/yy/pack.yaml",
    );
    assert_eq!(errors.len(), 4, "{errors:#?}");
}

#[test]
fn rejects_versions_that_do_not_match() {
    let errors = pack_errors(
        "name: demo\npacks: [xx@0.2]\n",
        &[("packs/xx/pack.yaml", XX_PACK)],
    );
    assert_eq!(
        errors,
        ["fita.yaml: pack \"xx@0.2\" does not match packs/xx version 0.1.0"]
    );

    let manifest = XX_PACK.replace("fita: \">=0.1\"", "fita: \">=9\"");
    let errors = pack_errors(
        "name: demo\npacks: [xx@0.1]\n",
        &[("packs/xx/pack.yaml", &manifest)],
    );
    assert_eq!(
        errors,
        ["packs/xx/pack.yaml: pack \"xx\" needs fita >=9, this is fita 0.1.0"]
    );
}

#[test]
fn reports_pack_errors_in_the_pack_file() {
    let unknown_key = XX_PACK.replace("country: XX", "country: XX\ncolour: blue");
    let errors = pack_errors(
        "name: demo\npacks: [xx@0.1]\n",
        &[("packs/xx/pack.yaml", &unknown_key)],
    );
    assert_eq!(errors.len(), 1, "{errors:#?}");
    assert_has(&errors, "packs/xx/pack.yaml: invalid YAML: ");
    assert_has(&errors, "unknown field `colour`");
    assert!(!errors[0].contains('\n'), "{errors:#?}");

    let unknown_validator = XX_PACK.replace("es_tax_id", "es_nif");
    let errors = pack_errors(
        "name: demo\npacks: [xx@0.1]\n",
        &[("packs/xx/pack.yaml", &unknown_validator)],
    );
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].starts_with(
            "packs/xx/pack.yaml: tax_id validator `es_nif` does not exist, expected one of: "
        ) && errors[0].contains("es_tax_id"),
        "{errors:?}"
    );
}

#[test]
fn a_second_pack_for_a_type_without_a_claim_never_runs() {
    let yy = XX_PACK.replace("pack: xx", "pack: yy");
    let files = [
        ("packs/xx/pack.yaml", XX_PACK),
        ("packs/yy/pack.yaml", yy.as_str()),
    ];
    let project = load_with_packs("name: demo\npacks: [xx@0.1, yy@0.1]\n", &files).unwrap();
    assert_eq!(project.packs.len(), 2);
    assert_eq!(
        project.warnings[0].to_string(),
        "fita.yaml: pack \"yy\" never runs for tax_id: another pack comes first and it has no claim; give a source `pack: yy` or list it first"
    );

    // As the pack of a source it runs, so there is nothing to warn about.
    let mut with_source = files.to_vec();
    let billing = BILLING.replace("key: id", "key: id\npack: yy");
    with_source.push(("sources/billing.yaml", billing.as_str()));
    let project = load_with_packs("name: demo\npacks: [xx@0.1, yy@0.1]\n", &with_source).unwrap();
    assert!(project.warnings.is_empty(), "{:?}", project.warnings);
    let billing = project
        .sources
        .iter()
        .find(|s| s.name == "billing")
        .unwrap();
    assert_eq!(billing.pack.as_deref(), Some("yy"));
}

#[test]
fn the_pack_of_a_source_must_be_a_pack_of_the_project() {
    let billing = BILLING.replace("key: id", "key: id\npack: us");
    let errors = load_errors(&with(
        "sources/billing.yaml",
        Box::leak(billing.into_boxed_str()),
    ));
    assert_eq!(
        errors,
        ["sources/billing.yaml: pack \"us\" is not a pack of the project, which has: es"]
    );
}

const SUPPLIERS_CIF_ONLY: &str = "\
name: suppliers
prefix: sup
attributes:
  - { name: tax_id, type: tax_id, kinds: [cif] }
";

#[test]
fn attributes_can_require_kinds_of_the_pack_validator() {
    let mut files = valid_files();
    files.push(("domains/suppliers.yaml", SUPPLIERS_CIF_ONLY));
    let project = load_ok(&files);
    let suppliers = project.domain("suppliers").unwrap();
    assert_eq!(suppliers.attribute("tax_id").unwrap().kinds, ["cif"]);
    assert!(project
        .domain("customers")
        .unwrap()
        .attribute("tax_id")
        .unwrap()
        .kinds
        .is_empty());
}

#[test]
fn unknown_kinds_are_reported_in_the_domain_file() {
    let mut files = valid_files();
    files.push((
        "domains/suppliers.yaml",
        "name: suppliers\nprefix: sup\nattributes:\n  - { name: tax_id, type: tax_id, kinds: [cfi] }\n",
    ));
    assert_eq!(
        load_errors(&files),
        ["domains/suppliers.yaml: attribute \"tax_id\": unknown tax_id kind \"cfi\", expected one of: dni, nie, klm, cif"]
    );
}

#[test]
fn kinds_need_a_pack_that_validates_the_type() {
    let errors = errors_of(load_without_rules(
        "name: demo\npacks: []\n",
        &[("domains/suppliers.yaml", SUPPLIERS_CIF_ONLY)],
    ));
    assert_eq!(
        errors,
        ["domains/suppliers.yaml: attribute \"tax_id\": no pack validates tax_id, so its kinds cannot be required"]
    );
}

#[test]
fn phone_functions_of_a_listed_pack_are_run() {
    let manifest = format!(
        "{XX_PACK}  phone: {{ normalizer: es_phone, validator: es_phone, default_region: XX }}\n"
    );
    let project = load_with_packs(
        "name: demo\npacks: [xx@0.1]\n",
        &[("packs/xx/pack.yaml", &manifest)],
    )
    .unwrap();
    assert!(project.warnings.is_empty(), "{:?}", project.warnings);
    assert_eq!(
        project.packs[0].extends[&AttributeType::Phone],
        Extension {
            strip_prefix: Vec::new(),
            normalizer: Some("es_phone".to_string()),
            validator: Some("es_phone".to_string()),
            claim: None,
        }
    );
}

#[test]
fn a_phone_extension_without_functions_is_not_supported_yet() {
    let manifest = format!("{XX_PACK}  phone: {{ default_region: XX }}\n");
    let project = load_with_packs(
        "name: demo\npacks: [xx@0.1]\n",
        &[("packs/xx/pack.yaml", &manifest)],
    )
    .unwrap();
    assert!(!project.packs[0].extends.contains_key(&AttributeType::Phone));
    assert_eq!(
        project.warnings[0].to_string(),
        "packs/xx/pack.yaml: pack \"xx\": extensions not supported yet are ignored: phone"
    );
}

#[test]
fn phone_attributes_can_require_kinds_of_the_pack_validator() {
    let mut files = valid_files();
    files.push((
        "domains/contacts.yaml",
        "name: contacts\nprefix: con\nattributes:\n  - { name: mobile, type: phone, kinds: [mobile] }\n",
    ));
    let project = load_ok(&files);
    let contacts = project.domain("contacts").unwrap();
    assert_eq!(contacts.attribute("mobile").unwrap().kinds, ["mobile"]);

    let mut files = valid_files();
    files.push((
        "domains/contacts.yaml",
        "name: contacts\nprefix: con\nattributes:\n  - { name: mobile, type: phone, kinds: [cell] }\n",
    ));
    assert_eq!(
        load_errors(&files),
        ["domains/contacts.yaml: attribute \"mobile\": unknown phone kind \"cell\", expected one of: mobile, landline, non_geographic"]
    );
}

#[test]
fn iban_and_bic_functions_of_a_listed_pack_are_run() {
    let manifest = format!(
        "{XX_PACK}  iban: {{ normalizer: es_iban, validator: es_iban }}\n  bic: {{ validator: es_bic }}\n"
    );
    let project = load_with_packs(
        "name: demo\npacks: [xx@0.1]\n",
        &[("packs/xx/pack.yaml", &manifest)],
    )
    .unwrap();
    assert!(project.warnings.is_empty(), "{:?}", project.warnings);
    let extends = &project.packs[0].extends;
    assert_eq!(
        extends[&AttributeType::Iban].validator.as_deref(),
        Some("es_iban")
    );
    assert_eq!(extends[&AttributeType::Bic].normalizer, None);
    assert_eq!(
        extends[&AttributeType::Bic].validator.as_deref(),
        Some("es_bic")
    );
}

#[test]
fn iban_and_bic_without_functions_are_not_supported_yet() {
    let manifest = format!("{XX_PACK}  iban: {{}}\n  bic: {{}}\n");
    let project = load_with_packs(
        "name: demo\npacks: [xx@0.1]\n",
        &[("packs/xx/pack.yaml", &manifest)],
    )
    .unwrap();
    assert_eq!(project.packs[0].extends.len(), 1);
    assert_eq!(
        project.warnings[0].to_string(),
        "packs/xx/pack.yaml: pack \"xx\": extensions not supported yet are ignored: iban, bic"
    );
}

#[test]
fn a_typo_in_a_bic_function_stops_the_project() {
    let manifest = format!("{XX_PACK}  bic: {{ validator: es_bik }}\n");
    let errors = pack_errors(
        "name: demo\npacks: [xx@0.1]\n",
        &[("packs/xx/pack.yaml", &manifest)],
    );
    assert_eq!(errors.len(), 1);
    assert!(
        errors[0].starts_with("packs/xx/pack.yaml: bic validator `es_bik` does not exist"),
        "{errors:?}"
    );
}

#[test]
fn without_packs_and_several_bundled_the_project_must_choose() {
    assert_eq!(
        pack_errors("name: demo\n", &[]),
        ["fita.yaml: no packs are listed and several are bundled; choose with `packs:` from es@0.1, us@0.1"]
    );
}

#[test]
fn a_copy_of_a_bundled_pack_is_quiet_and_an_edited_one_is_not() {
    // The copy `fita init` writes says nothing of what the engine ignores.
    let project = load_ok(&valid_files());
    assert!(project.warnings.is_empty(), "{:?}", project.warnings);

    let bundled = fita_config::bundled_packs();
    let (_, manifest) = bundled[0]
        .files
        .iter()
        .find(|(path, _)| path == "packs/es/pack.yaml")
        .unwrap();
    let edited = manifest
        .replace("version: 0.1.0", "version: 0.1.1")
        .replace(
            "    normalizer: es_phone\n    validator: es_phone\n    claim: es_phone\n",
            "",
        );
    let project = load_with_packs(SETTINGS, &[("packs/es/pack.yaml", &edited)]).unwrap();
    assert_eq!(
        project.warnings[0].to_string(),
        "packs/es/pack.yaml: pack \"es\": extensions not supported yet are ignored: phone"
    );
}

#[test]
fn bundled_packs_give_their_entry_and_files() {
    let bundled = fita_config::bundled_packs();
    let names: Vec<&str> = bundled.iter().map(|pack| pack.name.as_str()).collect();
    assert_eq!(names, ["es", "us"]);
    assert_eq!(bundled[0].entry, "es@0.1");
    let paths: Vec<&str> = bundled[0]
        .files
        .iter()
        .map(|(path, _)| path.as_str())
        .collect();
    assert_eq!(paths[0], "packs/es/pack.yaml");
    assert!(
        paths.contains(&"packs/es/dictionaries/street_types.csv"),
        "{paths:?}"
    );
}

#[test]
fn bundled_packs_are_checked_together_before_a_project_lists_them() {
    let bundled = fita_config::bundled_packs();
    assert_eq!(fita_config::check_together(&bundled), Ok(()));
    let twice = [bundled[0].clone(), bundled[0].clone()];
    assert_eq!(
        fita_config::check_together(&twice),
        Err("pack \"es\" is listed more than once".to_string())
    );
}

#[test]
fn the_packs_listed_in_settings_can_be_read() {
    use fita_config::listed_pack_names;
    assert_eq!(
        listed_pack_names("name: x\npacks: [es@0.1, us@0.1]\n"),
        Ok(Some(vec!["es".to_string(), "us".to_string()]))
    );
    assert_eq!(listed_pack_names("name: x\n"), Ok(None));
    assert!(listed_pack_names("name: x\npacks: [es]\n").is_err());
}
