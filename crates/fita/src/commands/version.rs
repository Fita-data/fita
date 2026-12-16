//! `fita version`: the version, the build and the bundled packs.

use std::process::ExitCode;

use anyhow::Result;
use serde::Serialize;

use crate::out::outln;
use crate::ui::Ui;

#[derive(Serialize)]
struct Version {
    version: &'static str,
    /// `unknown` in a local build.
    commit: &'static str,
    /// `unknown` in a local build.
    date: &'static str,
    target: &'static str,
    packs: Vec<Pack>,
}

#[derive(Serialize)]
struct Pack {
    name: String,
    version: String,
}

pub fn run(ui: &Ui) -> Result<ExitCode> {
    let version = Version {
        version: env!("CARGO_PKG_VERSION"),
        commit: env!("FITA_COMMIT"),
        date: env!("FITA_DATE"),
        target: env!("FITA_TARGET"),
        packs: fita_config::bundled_packs()
            .into_iter()
            .map(|pack| Pack {
                name: pack.name,
                version: pack.version,
            })
            .collect(),
    };
    if ui.json() {
        ui.print_json(&version)?;
        return Ok(ExitCode::SUCCESS);
    }
    outln!("fita {}", crate::cli::VERSION);
    outln!("target: {}", version.target);
    let packs: Vec<String> = version
        .packs
        .iter()
        .map(|pack| format!("{} {}", pack.name, pack.version))
        .collect();
    outln!("bundled packs: {}", packs.join(", "));
    Ok(ExitCode::SUCCESS)
}
