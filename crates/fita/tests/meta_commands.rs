//! `fita completions`, `fita version` and `fita docs-cli`. They need no
//! project.

mod common;

use std::collections::BTreeSet;

use common::*;
use tempfile::TempDir;

#[test]
fn completions_for_every_shell() {
    let dir = TempDir::new().unwrap();
    for (shell, mark) in [
        ("bash", "_fita()"),
        ("zsh", "#compdef fita"),
        ("fish", "complete -c fita"),
        ("powershell", "Register-ArgumentCompleter"),
        ("elvish", "edit:completion:arg-completer[fita]"),
    ] {
        let script = ok(&["completions", shell], dir.path());
        assert!(script.contains(mark), "{shell}: {mark} missing");
        assert!(script.contains("diagnose"), "{shell} lacks the commands");
    }
    let error = fails(&["completions", "tcsh"], dir.path());
    assert!(error.contains("invalid value 'tcsh'"), "{error}");
}

/// The scripts in `completions/` go into every release archive; they must be
/// what `fita completions` prints. The failure says how to write one again.
#[test]
fn the_completions_in_the_repository_are_current() {
    let dir = TempDir::new().unwrap();
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../completions");
    for (shell, file) in [
        ("bash", "fita.bash"),
        ("zsh", "_fita"),
        ("fish", "fita.fish"),
        ("powershell", "_fita.ps1"),
    ] {
        let script = ok(&["completions", shell], dir.path());
        let kept = std::fs::read_to_string(folder.join(file)).unwrap();
        assert!(
            script == kept,
            "completions/{file} is out of date: run `fita completions {shell} > completions/{file}`"
        );
    }
}

#[test]
fn version_as_text_and_json() {
    let dir = TempDir::new().unwrap();
    let version = env!("CARGO_PKG_VERSION");
    let text = ok(&["version"], dir.path());
    assert!(text.starts_with(&format!("fita {version} (")), "{text}");
    assert!(text.contains("bundled packs: es "), "{text}");
    let long = ok(&["--version"], dir.path());
    assert_eq!(text.lines().next(), long.lines().next());

    let json = json(&["version"], dir.path());
    assert_eq!(json["schema_version"], 1);
    assert_eq!(json["version"], version);
    for key in ["commit", "date", "target"] {
        assert!(json[key].is_string(), "{key}: {json}");
    }
    let packs = json["packs"].as_array().unwrap();
    assert!(packs
        .iter()
        .any(|pack| pack["name"] == "es" && pack["version"].is_string()));
}

#[test]
fn docs_cli_writes_a_page_per_visible_command() {
    let dir = TempDir::new().unwrap();
    let out = dir.path().join("cli");
    let said = ok(&["docs-cli", "--out", out.to_str().unwrap()], dir.path());
    assert!(said.starts_with("Wrote "), "{said}");
    let files: BTreeSet<String> = std::fs::read_dir(&out)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    for page in [
        "index.md",
        "errors.md",
        "init.md",
        "run.md",
        "review.md",
        "review-list.md",
        "sources-add.md",
        "mcp.md",
        "completions.md",
        "version.md",
    ] {
        assert!(files.contains(page), "{page} missing: {files:?}");
    }
    // Hidden commands stay out of the reference.
    assert!(!files.contains("schema.md") && !files.contains("docs-cli.md"));

    let index = std::fs::read_to_string(out.join("index.md")).unwrap();
    for file in &files {
        if file != "index.md" && file != "errors.md" {
            assert!(
                index.contains(&format!("]({file})")),
                "{file} not in the index"
            );
        }
    }
    assert!(index.contains("`--project <DIR>`"), "{index}");
    assert!(index.contains("| `3` |"), "{index}");
    let errors = std::fs::read_to_string(out.join("errors.md")).unwrap();
    for code in [
        "project_not_found",
        "unknown_domain",
        "not_run_yet",
        "internal_error",
    ] {
        assert!(errors.contains(&format!("`{code}`")), "{code} missing");
    }
    let page = std::fs::read_to_string(out.join("review-list.md")).unwrap();
    assert_snapshot("docs_cli_review_list", &page);
}

#[test]
fn every_command_of_the_help_has_examples() {
    let dir = TempDir::new().unwrap();
    let out = dir.path().join("cli");
    ok(&["docs-cli", "--out", out.to_str().unwrap()], dir.path());
    for entry in std::fs::read_dir(&out).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if name == "index.md" || name == "errors.md" {
            continue;
        }
        let page = std::fs::read_to_string(&path).unwrap();
        assert!(
            page.contains("## Examples\n\n```sh\nfita "),
            "{name} has no examples"
        );
    }
}
