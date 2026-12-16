//! `fita init`: empty projects, the demo, the packs a project lists, and the
//! folders it refuses.

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use common::*;
use tempfile::TempDir;

fn settings(project: &Path) -> String {
    fs::read_to_string(project.join("fita.yaml")).unwrap()
}

#[test]
fn creates_a_valid_empty_project() {
    let dir = TempDir::new().unwrap();
    ok(&["init", "acme: test", "--pack", "es"], dir.path());
    let project = dir.path().join("acme: test");

    let loaded = fita_config::load(&project).unwrap();
    assert_eq!(loaded.name, "acme: test");
    assert!(loaded.domain("customers").is_some());
    assert!(loaded.sources.is_empty());
    assert!(project.join("sources").is_dir());
    assert_eq!(
        fs::read_to_string(project.join(".gitignore")).unwrap(),
        "# Data written by fita run\n.fita/\n"
    );
    // The project lists the bundled pack and keeps a copy of it.
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    assert_eq!(loaded.packs.len(), 1);
    assert_eq!(loaded.packs[0].name, "es");
    assert!(settings(&project).ends_with("packs: [es@0.1]\n"));
    assert!(project.join("packs/es/pack.yaml").is_file());
    assert!(project
        .join("packs/es/dictionaries/street_types.csv")
        .is_file());
}

#[test]
fn a_pack_named_twice_is_listed_once() {
    let dir = TempDir::new().unwrap();
    ok(&["init", "p", "--pack", "es", "--pack", "es"], dir.path());
    assert!(settings(&dir.path().join("p")).ends_with("packs: [es@0.1]\n"));
    fita_config::load(&dir.path().join("p")).unwrap();
}

#[test]
fn several_bundled_packs_need_a_choice() {
    let dir = TempDir::new().unwrap();
    let error = fails(&["init", "p"], dir.path());
    assert!(
        error.contains("choose the packs of the project with --pack, from: es, us"),
        "{error}"
    );
    ok(&["init", "p", "--pack", "us", "--pack", "es"], dir.path());
    let project = dir.path().join("p");
    assert!(settings(&project).ends_with("packs: [us@0.1, es@0.1]\n"));
    let loaded = fita_config::load(&project).unwrap();
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
}

#[test]
fn an_unknown_pack_is_refused() {
    let dir = TempDir::new().unwrap();
    let error = fails(&["init", "p", "--pack", "zz"], dir.path());
    assert!(
        error.contains("there is no bundled pack \"zz\", choose from: es, us"),
        "{error}"
    );
}

/// Every file under `root`, as paths relative to it, leaving out `skip`.
fn files_under(root: &Path, skip: &[&str]) -> BTreeSet<PathBuf> {
    let mut found = BTreeSet::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            let relative = path.strip_prefix(root).unwrap().to_path_buf();
            if skip.iter().any(|name| relative.starts_with(name)) {
                continue;
            }
            if path.is_dir() {
                folders.push(path);
            } else {
                found.insert(relative);
            }
        }
    }
    found
}

#[test]
fn the_demo_is_examples_demo_as_it_is() {
    let dir = TempDir::new().unwrap();
    ok(&["init", "demo", "--demo"], dir.path());
    let project = dir.path().join("demo");
    let example = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");

    // Every file of examples/demo, unchanged: its fita.yaml already lists
    // its packs, so init does not add a second packs line. Init adds the
    // packs and .gitignore.
    let written = files_under(&project, &["packs", ".gitignore"]);
    assert_eq!(written, files_under(&example, &[".fita"]));
    for file in &written {
        assert_eq!(
            fs::read(project.join(file)).unwrap(),
            fs::read(example.join(file)).unwrap(),
            "{}",
            file.display()
        );
    }
    let loaded = fita_config::load(&project).unwrap();
    assert_eq!(loaded.sources.len(), 2);
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
}

#[test]
fn refuses_a_folder_with_files() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("keep.txt"), "x").unwrap();
    let error = fails(&["init", ".", "--demo"], dir.path());
    assert!(error.contains("is not empty"), "{error}");
    assert!(!dir.path().join("fita.yaml").exists());
}

#[test]
fn accepts_an_existing_empty_folder() {
    let dir = TempDir::new().unwrap();
    fs::create_dir(dir.path().join("p")).unwrap();
    ok(&["init", "p", "--pack", "es"], dir.path());
    assert!(dir.path().join("p/fita.yaml").is_file());
}

#[test]
fn every_yaml_file_init_writes_names_its_schema() {
    for args in [
        vec!["init", "p", "--pack", "es"],
        vec!["init", "p", "--demo"],
    ] {
        let dir = TempDir::new().unwrap();
        ok(&args, dir.path());
        let project = dir.path().join("p");
        for (path, kind) in [("fita.yaml", "fita"), ("domains/customers.yaml", "domain")] {
            let text = std::fs::read_to_string(project.join(path)).unwrap();
            let first = text.lines().next().unwrap();
            assert_eq!(
                first,
                format!("# yaml-language-server: $schema=https://raw.githubusercontent.com/Fita-data/fita/v0.1.0/schemas/0.1/{kind}.schema.json"),
                "{args:?} {path}"
            );
        }
    }
}

#[test]
fn the_embedded_demo_is_the_one_in_examples() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let embedded = crate_dir.join("demo");
    let examples = crate_dir.join("../../examples/demo");
    let files = |root: &Path| -> BTreeSet<PathBuf> {
        let mut found = BTreeSet::new();
        let mut folders = vec![root.to_path_buf()];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(&folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    if path.file_name().is_some_and(|name| name != ".fita") {
                        folders.push(path);
                    }
                } else {
                    found.insert(path.strip_prefix(root).unwrap().to_path_buf());
                }
            }
        }
        found
    };
    let names = files(&embedded);
    assert_eq!(
        names,
        files(&examples),
        "crates/fita/demo and examples/demo"
    );
    for name in names {
        assert_eq!(
            fs::read(embedded.join(&name)).unwrap(),
            fs::read(examples.join(&name)).unwrap(),
            "{} differs between crates/fita/demo and examples/demo",
            name.display()
        );
    }
}
