//! Runs the real `fita` binary, the public API of this crate, for the test
//! files of this crate.

#![allow(dead_code)]

pub mod review;

use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

/// The name decisions are signed with in tests: made up, and the same
/// on every machine.
pub const TEST_USER: &str = "Ana Ejemplo";

/// `fita` in `cwd`, with no git configuration of the machine, so a
/// decision is signed with [`TEST_USER`] and never with a real name.
pub fn command(cwd: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_fita"));
    command
        .current_dir(cwd)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("USER", TEST_USER)
        .env_remove("USERNAME");
    command
}

/// Runs `fita args` in `cwd`.
pub fn fita(args: &[&str], cwd: &Path) -> Output {
    command(cwd)
        .args(args)
        .output()
        .expect("the fita binary runs")
}

/// Runs `fita args`, which must succeed, and returns its stdout.
pub fn ok(args: &[&str], cwd: &Path) -> String {
    let output = fita(args, cwd);
    assert!(
        output.status.success(),
        "fita {args:?} failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

/// Runs `fita args`, which must fail, and returns its stderr.
pub fn fails(args: &[&str], cwd: &Path) -> String {
    let output = fita(args, cwd);
    assert!(!output.status.success(), "fita {args:?} should fail");
    String::from_utf8(output.stderr).unwrap()
}

/// Runs `fita args --output json`, which must succeed, and parses it.
pub fn json(args: &[&str], cwd: &Path) -> Value {
    let mut args = args.to_vec();
    args.extend(["--output", "json"]);
    serde_json::from_str(&ok(&args, cwd)).unwrap()
}

/// Compares `actual` with `tests/snapshots/<name>.txt`. With
/// `FITA_UPDATE_SNAPSHOTS=1` it writes the file instead, to review the
/// change in the diff.
pub fn assert_snapshot(name: &str, actual: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(format!("{name}.txt"));
    if std::env::var_os("FITA_UPDATE_SNAPSHOTS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        expected == actual,
        "{name} differs from tests/snapshots/{name}.txt (FITA_UPDATE_SNAPSHOTS=1 rewrites it):\n--- expected\n{expected}\n--- actual\n{actual}"
    );
}
