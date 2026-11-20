use std::fs;
use std::path::Path;
use std::process::ExitCode;

use anyhow::{bail, Context, Result};
use serde::Serialize;

use fita_config::{bundled_packs, check_together, listed_pack_names, BundledPack};

use crate::cli::{InitArgs, Output};
use crate::demo;

const SETTINGS: &str = "fita.yaml";

/// Written into every new project so run results stay out of git.
const GITIGNORE: &str = "# Data written by fita run\n.fita/\n";

const EMPTY_DOMAIN: &str = "\
name: customers
prefix: cus
attributes:
  - { name: tax_id, type: tax_id }
  - { name: legal_name, type: company_name }
  - { name: email, type: email, personal: true }
  - { name: phone, type: phone, personal: true }
";

#[derive(Serialize)]
struct Report<'a> {
    project: &'a Path,
    demo: bool,
    files: Vec<&'a str>,
}

pub fn run(args: &InitArgs, output: Output) -> Result<ExitCode> {
    ensure_empty(&args.dir)?;
    // Without --pack, the demo brings the packs its settings list, if any.
    let names = match demo_settings() {
        Some(settings) if args.demo && args.packs.is_empty() => listed_pack_names(settings)
            .map_err(anyhow::Error::msg)?
            .unwrap_or_default(),
        _ => args.packs.clone(),
    };
    let packs = chosen_packs(&names)?;
    let entries: Vec<&str> = packs.iter().map(|pack| pack.entry.as_str()).collect();
    let packs_line = format!("packs: [{}]\n", entries.join(", "));

    let settings;
    let mut files: Vec<(&str, &str)> = if args.demo {
        let mut files: Vec<(&str, &str)> = demo::FILES.to_vec();
        // The demo keeps its own settings, listing its packs if it does not.
        if let Some((_, demo_settings)) = files.iter_mut().find(|(path, _)| *path == SETTINGS) {
            if !lists_packs(demo_settings) {
                settings = format!("{demo_settings}{packs_line}");
                *demo_settings = settings.as_str();
            }
        }
        files
    } else {
        settings = format!(
            "name: {}\n{packs_line}",
            serde_json::to_string(&project_name(&args.dir))?
        );
        vec![
            (SETTINGS, settings.as_str()),
            ("domains/customers.yaml", EMPTY_DOMAIN),
        ]
    };
    for pack in &packs {
        for (path, content) in &pack.files {
            files.push((path.as_str(), content));
        }
    }
    files.push((".gitignore", GITIGNORE));

    for folder in ["domains", "sources", "rules"] {
        create_dir(&args.dir.join(folder))?;
    }
    for (path, content) in &files {
        let full = args.dir.join(path);
        if let Some(parent) = full.parent() {
            create_dir(parent)?;
        }
        fs::write(&full, content).with_context(|| format!("cannot write {}", full.display()))?;
    }

    match output {
        Output::Json => super::print_json(&Report {
            project: &args.dir,
            demo: args.demo,
            files: files.iter().map(|(path, _)| *path).collect(),
        })?,
        Output::Text => {
            let kind = if args.demo { "demo project" } else { "project" };
            println!("Created {kind} in {}", args.dir.display());
            println!("Next: fita validate --project {}", args.dir.display());
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// The bundled packs named with `--pack`, or the only bundled pack when none
/// is named. Several bundled packs need a choice, as each is a country.
fn chosen_packs(names: &[String]) -> Result<Vec<BundledPack>> {
    let bundled = bundled_packs();
    let available = || {
        let names: Vec<&str> = bundled.iter().map(|pack| pack.name.as_str()).collect();
        names.join(", ")
    };
    if names.is_empty() {
        if bundled.len() > 1 {
            bail!(
                "choose the packs of the project with --pack, from: {}",
                available()
            );
        }
        return Ok(bundled.clone());
    }
    let mut chosen = Vec::new();
    for name in names {
        let Some(pack) = bundled.iter().find(|pack| &pack.name == name) else {
            bail!(
                "there is no bundled pack {name:?}, choose from: {}",
                available()
            );
        };
        if !chosen.contains(pack) {
            chosen.push(pack.clone());
        }
    }
    if let Err(problem) = check_together(&chosen) {
        bail!("these packs cannot be used together: {problem}");
    }
    Ok(chosen)
}

/// The settings of the demo, `examples/demo/fita.yaml`.
fn demo_settings() -> Option<&'static str> {
    demo::FILES
        .iter()
        .find(|(path, _)| *path == SETTINGS)
        .map(|(_, content)| *content)
}

/// Whether settings have a `packs` key, as a line that starts with it.
fn lists_packs(settings: &str) -> bool {
    settings
        .lines()
        .any(|line| line.starts_with("packs:") || line.starts_with("packs :"))
}

fn ensure_empty(dir: &Path) -> Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    if !dir.is_dir() {
        bail!("{} exists and is not a folder", dir.display());
    }
    let mut entries =
        fs::read_dir(dir).with_context(|| format!("cannot read {}", dir.display()))?;
    if entries.next().is_some() {
        bail!("{} is not empty, choose a new folder", dir.display());
    }
    Ok(())
}

fn create_dir(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))
}

/// Project name taken from the folder name.
fn project_name(dir: &Path) -> String {
    dir.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| "fita-project".to_string())
}
