//! Passes the commit and date of the build to `fita --version`. Release builds
//! set `FITA_BUILD_COMMIT` and `FITA_BUILD_DATE`; a local build says `unknown`.
//! Git is never read here, so building from a source package works the same.

use std::env;

fn main() {
    for (input, output) in [
        ("FITA_BUILD_COMMIT", "FITA_COMMIT"),
        ("FITA_BUILD_DATE", "FITA_DATE"),
    ] {
        println!("cargo::rerun-if-env-changed={input}");
        let value = env::var(input)
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "unknown".to_string());
        println!("cargo::rustc-env={output}={}", value.trim());
    }
    let target = env::var("TARGET").unwrap_or_else(|_| "unknown".to_string());
    println!("cargo::rustc-env=FITA_TARGET={target}");
}
