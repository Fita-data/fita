//! `fita run --threads`: any number gives the same result; 0 is refused.
//! The demo data is synthetic.

mod common;

use common::*;
use tempfile::TempDir;

#[test]
fn one_thread_gives_what_the_default_gives() {
    let dir = TempDir::new().unwrap();
    ok(&["init", "demo", "--demo"], dir.path());
    let project = dir.path().join("demo");
    ok(&["run", "customers", "--threads", "1"], &project);
    let one = ok(&["export", "customers", "--format", "csv"], &project);
    ok(&["run", "customers"], &project);
    let default = ok(&["export", "customers", "--format", "csv"], &project);
    assert_eq!(one, default);
}

#[test]
fn zero_threads_is_a_usage_error() {
    let dir = TempDir::new().unwrap();
    ok(&["init", "demo", "--demo"], dir.path());
    let output = fita(
        &["run", "customers", "--threads", "0"],
        &dir.path().join("demo"),
    );
    assert_eq!(output.status.code(), Some(2));
}
