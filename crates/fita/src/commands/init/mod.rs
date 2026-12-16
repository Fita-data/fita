pub(crate) mod starter;

use std::fs;
use std::path::Path;
use std::process::ExitCode;

use anyhow::{Context, Result};
use serde::Serialize;

use fita_config::schema::FileKind;
use fita_config::{bundled_packs, check_together, listed_pack_names, BundledPack};
use fita_engine::suggest::NewAttribute;
use fita_normalize::PackSet;

use crate::cli::{InitArgs, Output};
use crate::demo;
use crate::failure;
use crate::out::outln;
use crate::ui::Ui;

use super::new_source::{self, NewSource};

const SETTINGS: &str = "fita.yaml";

/// Written into every new project so run results stay out of git.
const GITIGNORE: &str = "# Data written by fita run\n.fita/\n";

#[derive(Serialize)]
struct Report<'a> {
    project: &'a Path,
    demo: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    domain: Option<&'a str>,
    files: Vec<String>,
    #[serde(skip_serializing_if = "<[NewSource]>::is_empty")]
    sources: &'a [NewSource],
    #[serde(skip_serializing_if = "Vec::is_empty")]
    warnings: Vec<String>,
}

pub fn run(args: &InitArgs, ui: &Ui) -> Result<ExitCode> {
    ensure_empty(&args.dir)?;
    if !starter::is_valid_name(&args.domain) {
        return Err(failure::usage(
            "invalid_argument",
            format!(
                "--domain {:?}: use letters, digits, _ and - only",
                args.domain
            ),
        ));
    }
    // Without --pack, the demo brings the packs its settings list, if any.
    let names = match demo_settings() {
        Some(settings) if args.demo && args.packs.is_empty() => listed_pack_names(settings)
            .map_err(anyhow::Error::msg)?
            .unwrap_or_default(),
        _ => args.packs.clone(),
    };
    let packs = chosen_packs(&names)?;
    let created = !args.dir.exists();
    let result = if args.demo {
        write_demo(args, &packs)
    } else {
        write_project(args, ui, &packs)
    };
    match result {
        Ok(Some(written)) => {
            print_written(args, ui, &written)?;
            Ok(ExitCode::SUCCESS)
        }
        Ok(None) => {
            undo(&args.dir, created);
            outln!(
                "Nothing was created; run fita init again to change the mapping by hand afterwards"
            );
            Ok(ExitCode::SUCCESS)
        }
        Err(error) => {
            undo(&args.dir, created);
            Err(error)
        }
    }
}

/// What `init` wrote.
struct Written {
    files: Vec<String>,
    domain: Option<String>,
    sources: Vec<NewSource>,
    rules: usize,
    warnings: Vec<String>,
}

/// Writes the demo project.
fn write_demo(args: &InitArgs, packs: &[BundledPack]) -> Result<Option<Written>> {
    let packs_line = packs_line(packs);
    let mut files: Vec<(String, String)> = demo::FILES
        .iter()
        .map(|(path, content)| (path.to_string(), content.to_string()))
        .collect();
    // The demo keeps its own settings, listing its packs if it does not.
    if let Some((_, settings)) = files.iter_mut().find(|(path, _)| path == SETTINGS) {
        if !lists_packs(settings) {
            settings.push_str(&packs_line);
        }
    }
    files.extend(base_files(packs));
    write_files(&args.dir, &files)?;
    Ok(Some(Written {
        files: files.into_iter().map(|(path, _)| path).collect(),
        domain: None,
        sources: Vec::new(),
        rules: 0,
        warnings: Vec::new(),
    }))
}

/// Writes a new project: its settings and packs, then the domain, the
/// sources of `--from` and the starter rules. `None` when the user turns
/// the suggested mapping down.
fn write_project(args: &InitArgs, ui: &Ui, packs: &[BundledPack]) -> Result<Option<Written>> {
    let name = args.name.clone().unwrap_or_else(|| project_name(&args.dir));
    let settings = format!(
        "{}\nname: {}\n{}",
        FileKind::Settings.header(),
        serde_json::to_string(&name)?,
        packs_line(packs)
    );
    let prefix = starter::domain_prefix(&args.domain, &[]);
    let domain_path = format!("domains/{}.yaml", args.domain);
    let mut files: Vec<(String, String)> = vec![(SETTINGS.to_string(), settings)];
    files.extend(base_files(packs));
    // A first domain, so the project loads to read the sources with its
    // packs; it is written again below with the attributes found.
    files.push((
        domain_path.clone(),
        starter::domain_file(&args.domain, &prefix, &starter::default_attributes()),
    ));
    write_files(&args.dir, &files)?;
    files.pop();

    let mut sources = Vec::new();
    let mut attributes: Vec<NewAttribute> = Vec::new();
    if args.from.is_empty() {
        attributes = starter::default_attributes();
    } else {
        // The project so far gives the packs that check the sample values.
        let base = fita_config::load(&args.dir).map_err(|error| {
            failure::runtime(
                "internal_error",
                format!("the new project does not load: {error}"),
            )
        })?;
        let pack_set = PackSet::new(&base.packs, &fita_config::pack_functions())
            .map_err(|error| failure::runtime("internal_error", error.to_string()))?;
        sources = new_source::read_sources(&args.dir, &args.from, !args.no_copy, &pack_set)?;
        for source in &mut sources {
            let new = source
                .suggestion
                .fit_to_attributes(&args.domain, &attributes);
            if attributes.is_empty() {
                // The first source makes the domain: no warning for it.
                source
                    .suggestion
                    .warnings
                    .retain(|warning| !warning.contains("is new in domain"));
            }
            attributes.extend(new);
        }
        if attributes.is_empty() {
            return Err(failure::usage(
                "nothing_mapped",
                "no column of the sources maps to an attribute; write the mapping by hand with fita init and sources/*.yaml",
            ));
        }
        if ui.output == Output::Text {
            for source in &sources {
                new_source::print_suggestion(ui, source);
            }
        }
        if !new_source::confirm(args.yes)? {
            return Ok(None);
        }
    }

    let mut written: Vec<(String, String)> = vec![(
        domain_path,
        starter::domain_file(&args.domain, &prefix, &attributes),
    )];
    for source in &sources {
        written.push((
            format!("sources/{}.yaml", source.name),
            source.file(&args.domain),
        ));
    }
    let (rules, rule_count) = starter::rules_file(&args.domain, &attributes);
    written.push((format!("rules/{}.yaml", args.domain), rules));
    write_files(&args.dir, &written)?;

    // What was written must load: a failure here is a bug of init.
    let project = fita_config::load(&args.dir).map_err(|error| {
        failure::runtime(
            "internal_error",
            format!("the new project does not load, please report it: {error}"),
        )
    })?;
    files.extend(written);
    let mut paths: Vec<String> = files.into_iter().map(|(path, _)| path).collect();
    for source in &sources {
        if source.copied {
            paths.push(source.origin.clone());
        }
    }
    Ok(Some(Written {
        files: paths,
        domain: Some(args.domain.clone()),
        sources,
        rules: rule_count,
        // The suggestion already said why a source numbers its rows.
        warnings: project
            .warnings
            .iter()
            .map(ToString::to_string)
            .filter(|warning| !warning.contains(": key: _row:"))
            .collect(),
    }))
}

/// `packs: [...]` for fita.yaml.
fn packs_line(packs: &[BundledPack]) -> String {
    let entries: Vec<&str> = packs.iter().map(|pack| pack.entry.as_str()).collect();
    format!("packs: [{}]\n", entries.join(", "))
}

/// The files of the packs, and `.gitignore`.
fn base_files(packs: &[BundledPack]) -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = packs
        .iter()
        .flat_map(|pack| {
            pack.files
                .iter()
                .map(|(path, content)| (path.clone(), content.to_string()))
        })
        .collect();
    files.push((".gitignore".to_string(), GITIGNORE.to_string()));
    files
}

fn write_files(dir: &Path, files: &[(String, String)]) -> Result<()> {
    for folder in ["domains", "sources", "rules"] {
        create_dir(&dir.join(folder))?;
    }
    for (path, content) in files {
        let full = dir.join(path);
        if let Some(parent) = full.parent() {
            create_dir(parent)?;
        }
        fs::write(&full, content).with_context(|| format!("cannot write {}", full.display()))?;
    }
    Ok(())
}

/// Takes back what init wrote: the folder if init created it, else what is
/// in it, which init checked was empty.
fn undo(dir: &Path, created: bool) {
    if created {
        let _ = fs::remove_dir_all(dir);
        return;
    }
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let _ = if path.is_dir() {
                fs::remove_dir_all(&path)
            } else {
                fs::remove_file(&path)
            };
        }
    }
}

/// The closing message, or the JSON report.
fn print_written(args: &InitArgs, ui: &Ui, written: &Written) -> Result<()> {
    match ui.output {
        Output::Json => ui.print_json(&Report {
            project: &args.dir,
            demo: args.demo,
            domain: written.domain.as_deref(),
            files: written.files.clone(),
            sources: &written.sources,
            warnings: written.warnings.clone(),
        })?,
        Output::Text => {
            let project = args.dir.display();
            if args.demo {
                outln!("Created demo project in {project}");
                outln!("Next: fita validate --project {project}");
                return Ok(());
            }
            let domain = written.domain.as_deref().unwrap_or("customers");
            outln!("Created project in {project}:");
            outln!("  domains/{domain}.yaml");
            for source in &written.sources {
                outln!("  sources/{}.yaml, from {}", source.name, source.origin);
            }
            outln!(
                "  rules/{domain}.yaml with {} starter rule(s)",
                written.rules
            );
            for warning in &written.warnings {
                outln!("{}", ui.warning(warning));
            }
            if written.sources.is_empty() {
                outln!("Next: add a source in sources/, then:");
            } else {
                outln!("Next:");
            }
            outln!("  fita run {domain} --project {project}");
            outln!("  fita review {domain} --project {project}");
            outln!("  fita diagnose {domain} --project {project}");
        }
    }
    Ok(())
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
            return Err(failure::usage(
                "invalid_argument",
                format!(
                    "choose the packs of the project with --pack, from: {}",
                    available()
                ),
            ));
        }
        return Ok(bundled.clone());
    }
    let mut chosen = Vec::new();
    for name in names {
        let Some(pack) = bundled.iter().find(|pack| &pack.name == name) else {
            return Err(failure::usage(
                "unknown_pack",
                format!(
                    "there is no bundled pack {name:?}, choose from: {}",
                    available()
                ),
            ));
        };
        if !chosen.contains(pack) {
            chosen.push(pack.clone());
        }
    }
    if let Err(problem) = check_together(&chosen) {
        return Err(failure::usage(
            "invalid_argument",
            format!("these packs cannot be used together: {problem}"),
        ));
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
        return Err(failure::usage(
            "project_exists",
            format!("{} exists and is not a folder", dir.display()),
        ));
    }
    let mut entries =
        fs::read_dir(dir).with_context(|| format!("cannot read {}", dir.display()))?;
    if entries.next().is_some() {
        return Err(failure::usage(
            "project_exists",
            format!("{} is not empty, choose a new folder", dir.display()),
        ));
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
