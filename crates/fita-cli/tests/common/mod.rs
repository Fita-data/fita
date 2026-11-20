//! Runs the real `fita` binary, the public API of this crate, for the test
//! files of this crate.

#![allow(dead_code)]

pub mod review;

use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

/// Runs `fita args` in `cwd`.
pub fn fita(args: &[&str], cwd: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_fita"))
        .args(args)
        .current_dir(cwd)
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
