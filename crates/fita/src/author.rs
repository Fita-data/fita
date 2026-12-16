//! Who is deciding, to sign decisions with.

use std::path::Path;
use std::process::{Command, Stdio};

/// The name in `git config user.name` for the project in `dir`, else the
/// user of the system; `None` when neither is known.
pub fn name(dir: &Path) -> Option<String> {
    let git = Command::new("git")
        .args(["config", "user.name"])
        .current_dir(dir)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty());
    git.or_else(|| {
        ["USER", "USERNAME"]
            .iter()
            .find_map(|variable| std::env::var(variable).ok())
            .filter(|name| !name.trim().is_empty())
    })
}
