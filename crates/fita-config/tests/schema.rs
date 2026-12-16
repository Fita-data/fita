//! The JSON Schema of the project files: the copies in `schemas/` match the
//! generated ones, valid projects pass them and mistakes do not.

use std::fs;
use std::path::{Path, PathBuf};

use fita_config::schema::{FileKind, SCHEMA_VERSION};
use serde_json::Value;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn validator(kind: FileKind) -> jsonschema::Validator {
    jsonschema::validator_for(&kind.schema()).expect("the schema is valid")
}

fn yaml(text: &str) -> Value {
    serde_saphyr::from_str(text).expect("valid YAML")
}

/// The kind of a project file, from its folder.
fn kind_of(relative: &Path) -> Option<FileKind> {
    let folder = relative.parent()?.to_str()?;
    match (folder, relative.file_name()?.to_str()?) {
        ("", "fita.yaml") => Some(FileKind::Settings),
        ("domains", _) => Some(FileKind::Domain),
        ("sources", _) => Some(FileKind::Source),
        ("rules", _) => Some(FileKind::Rules),
        ("decisions", _) => Some(FileKind::Decisions),
        _ => None,
    }
}

#[test]
fn the_schemas_in_the_repository_are_the_generated_ones() {
    for kind in FileKind::ALL {
        let path = repo()
            .join("schemas")
            .join(SCHEMA_VERSION)
            .join(kind.file_name());
        let on_disk = fs::read_to_string(&path).unwrap_or_default();
        let generated = format!(
            "{}\n",
            serde_json::to_string_pretty(&kind.schema()).unwrap()
        );
        assert!(
            on_disk == generated,
            "{} is out of date: run `cargo run -p fita -- schema --out schemas/{SCHEMA_VERSION}`",
            path.display()
        );
    }
}

#[test]
fn every_schema_names_its_published_url() {
    for kind in FileKind::ALL {
        assert_eq!(kind.schema()["$id"], kind.url());
        assert!(kind.url().ends_with(&kind.file_name()));
        assert!(kind
            .header()
            .starts_with("# yaml-language-server: $schema=https://"));
    }
}

#[test]
fn the_files_of_the_demo_pass_their_schema() {
    let demo = repo().join("examples/demo");
    let mut checked = 0;
    for folder in ["", "domains", "sources", "rules", "decisions"] {
        let Ok(entries) = fs::read_dir(demo.join(folder)) else {
            continue;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            let relative = path.strip_prefix(&demo).unwrap().to_path_buf();
            let Some(kind) = kind_of(&relative) else {
                continue;
            };
            let value = yaml(&fs::read_to_string(&path).unwrap());
            let errors: Vec<String> = validator(kind)
                .iter_errors(&value)
                .map(|error| error.to_string())
                .collect();
            assert!(errors.is_empty(), "{}: {errors:?}", relative.display());
            checked += 1;
        }
    }
    assert!(checked >= 5, "checked {checked} files");
}

#[test]
fn a_split_call_and_unsupported_keys_pass_the_schema() {
    let rules = yaml(
        "domain: customers\n\
         rules:\n  - name: same_postcode\n    when: [in_list(cp, 08001, 08002), equal(name)]\n\
         blocking: { keys: [cp] }\n\
         model: {}\n",
    );
    assert!(validator(FileKind::Rules).is_valid(&rules));
    let settings = yaml("name: p\npacks: [es@0.1]\nworking_store: postgres\n");
    assert!(validator(FileKind::Settings).is_valid(&settings));
}

#[test]
fn mistakes_fail_the_schema() {
    let cases = [
        (FileKind::Settings, "name: p\npack: [es]\n"),
        (FileKind::Domain, "name: customers\nprefix: cus\nattributes:\n  - { name: x }\n"),
        (
            FileKind::Source,
            "name: crm\ndomain: customers\nconnector: { type: csv, file: a.csv }\nkey: id\nmapping: {}\n",
        ),
        (FileKind::Rules, "domain: customers\nrules:\n  - { name: r, when: [equal(x)], weight: 2 }\n"),
        (FileKind::Decisions, "domain: customers\ndecisions:\n  - { left: a/1, right: a/2 }\n"),
    ];
    for (kind, text) in cases {
        assert!(
            !validator(kind).is_valid(&yaml(text)),
            "{}: {text}",
            kind.name()
        );
    }
}
