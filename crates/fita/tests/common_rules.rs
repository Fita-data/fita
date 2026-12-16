//! The rules every command follows: the project found from the current
//! folder, `--quiet`, `--color`, exit statuses, errors with a code, JSON
//! documents with `schema_version`, and a closed pipe as a normal end.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::Stdio;

use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::Value;
use tempfile::TempDir;

fn fita(cwd: &Path) -> Command {
    let mut command = Command::cargo_bin("fita").unwrap();
    command
        .current_dir(cwd)
        .env_remove("FITA_PROJECT")
        .env_remove("NO_COLOR")
        .env_remove("CLICOLOR_FORCE");
    command
}

/// A temporary folder with the demo project in `p/`, run once.
fn demo() -> TempDir {
    let dir = TempDir::new().unwrap();
    fita(dir.path())
        .args(["init", "p", "--demo"])
        .assert()
        .success();
    fita(dir.path())
        .args(["run", "customers", "--project", "p"])
        .assert()
        .success();
    dir
}

#[test]
fn version_has_the_commit_and_date() {
    let dir = TempDir::new().unwrap();
    fita(dir.path())
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::is_match(r"^fita \d+\.\d+\.\d+ \(\S+ \S+\)\n$").unwrap());
}

#[test]
fn the_current_folder_is_the_project_when_it_has_fita_yaml() {
    let dir = demo();
    fita(&dir.path().join("p"))
        .args(["export", "customers", "--format", "csv"])
        .assert()
        .success()
        .stdout(predicate::str::starts_with("master_id,"));
}

#[test]
fn fita_project_names_the_project() {
    let dir = demo();
    fita(dir.path())
        .env("FITA_PROJECT", "p")
        .args(["validate"])
        .assert()
        .success()
        .stdout(predicate::str::contains("is valid"));
}

#[test]
fn without_a_project_the_error_says_what_to_do() {
    let dir = TempDir::new().unwrap();
    fita(dir.path())
        .args(["run", "customers"])
        .assert()
        .code(2)
        .stdout("")
        .stderr("error: no project here: run in a folder with fita.yaml or pass --project\n");
}

#[test]
fn errors_in_json_are_a_document_with_a_code() {
    let dir = TempDir::new().unwrap();
    let output = fita(dir.path())
        .args(["run", "customers", "--output", "json"])
        .assert()
        .code(2)
        .get_output()
        .stdout
        .clone();
    let error: Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(error["schema_version"], 1);
    assert_eq!(error["error"]["code"], "project_not_found");
    assert!(error["error"]["message"]
        .as_str()
        .unwrap()
        .contains("no project here"));
}

#[test]
fn json_documents_start_with_the_schema_version() {
    let dir = demo();
    let output = fita(dir.path())
        .args(["run", "customers", "--project", "p", "--output", "json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(output).unwrap();
    assert!(text.starts_with("{\n  \"schema_version\": 1,"), "{text}");
    let summary: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(summary["domain"], "customers");
}

#[test]
fn exit_statuses() {
    let dir = TempDir::new().unwrap();
    fita(dir.path())
        .args(["init", "p", "--demo"])
        .assert()
        .code(0);
    // A result the domain does not have yet: an error while running.
    fita(dir.path())
        .args(["export", "customers", "--project", "p", "--format", "csv"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("first"));
    // A domain the project does not have: invalid use, with the domains.
    fita(dir.path())
        .args(["run", "suppliers", "--project", "p"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("its domains are: customers"));
    // Wrong arguments.
    fita(dir.path())
        .args(["run", "--no-such-flag"])
        .assert()
        .code(2);
}

#[test]
fn error_codes_in_json() {
    let dir = TempDir::new().unwrap();
    fita(dir.path())
        .args(["init", "p", "--demo"])
        .assert()
        .success();
    for (args, code) in [
        (
            vec!["export", "customers", "--format", "csv"],
            "not_run_yet",
        ),
        (vec!["run", "suppliers"], "unknown_domain"),
        (vec!["review", "list", "customers"], "not_run_yet"),
    ] {
        let mut command = fita(dir.path());
        command
            .args(&args)
            .args(["--project", "p", "--output", "json"]);
        let output = command.assert().failure().get_output().stdout.clone();
        let error: Value = serde_json::from_slice(&output).unwrap();
        assert_eq!(error["error"]["code"], code, "{args:?}");
    }
    let output = fita(dir.path())
        .args(["init", "p", "--demo", "--output", "json"])
        .assert()
        .code(2)
        .get_output()
        .stdout
        .clone();
    let error: Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(error["error"]["code"], "project_exists");
}

#[test]
fn quiet_runs_leave_stderr_empty() {
    let dir = TempDir::new().unwrap();
    fita(dir.path())
        .args(["init", "p", "--demo"])
        .assert()
        .success();
    fita(dir.path())
        .args(["run", "customers", "--project", "p", "--quiet"])
        .assert()
        .success()
        .stderr("");
}

#[test]
fn no_progress_when_stderr_is_not_a_terminal() {
    let dir = TempDir::new().unwrap();
    fita(dir.path())
        .args(["init", "p", "--demo"])
        .assert()
        .success();
    fita(dir.path())
        .args(["run", "customers", "--project", "p"])
        .assert()
        .success()
        .stderr("");
}

#[test]
fn color_follows_color_and_no_color() {
    let dir = TempDir::new().unwrap();
    let escape = predicate::str::contains("\u{1b}[");
    fita(dir.path())
        .args(["run", "customers", "--color", "always"])
        .assert()
        .code(2)
        .stderr(escape.clone());
    fita(dir.path())
        .args(["run", "customers"])
        .env("CLICOLOR_FORCE", "1")
        .assert()
        .code(2)
        .stderr(escape.clone());
    fita(dir.path())
        .args(["run", "customers"])
        .env("NO_COLOR", "1")
        .assert()
        .code(2)
        .stderr(escape.clone().not());
    fita(dir.path())
        .args(["run", "customers", "--color", "never"])
        .env("CLICOLOR_FORCE", "1")
        .assert()
        .code(2)
        .stderr(escape.not());
}

#[test]
fn a_closed_pipe_ends_quietly() {
    let dir = TempDir::new().unwrap();
    fita(dir.path())
        .args(["init", "p", "--demo"])
        .assert()
        .success();
    // Enough records that the export does not fit in the pipe's buffer.
    let mut csv = std::fs::File::create(dir.path().join("p/data/billing.csv")).unwrap();
    writeln!(
        csv,
        "id;razon_social;nif;email;telefono;cp;poblacion;actualizado"
    )
    .unwrap();
    for i in 0..20_000 {
        writeln!(
            csv,
            "{i};Empresa Inventada {i} SL;;;;28001;Madrid;2026-01-01"
        )
        .unwrap();
    }
    drop(csv);
    fita(dir.path())
        .args(["run", "customers", "--project", "p", "--quiet"])
        .assert()
        .success();

    let mut child = std::process::Command::new(assert_cmd::cargo::cargo_bin("fita"))
        .args(["export", "customers", "--project", "p", "--format", "csv"])
        .current_dir(dir.path())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut first = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut first)
        .unwrap();
    assert!(first.starts_with("master_id,"), "{first}");
    // The reader goes away, as `head -1` does.
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
}

#[test]
fn help_lists_the_exit_statuses() {
    let dir = TempDir::new().unwrap();
    fita(dir.path())
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Exit status:"))
        .stdout(predicate::str::contains(
            "3  finished, but found what --fail-on",
        ));
}
