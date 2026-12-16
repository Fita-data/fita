//! `fita sources add`: a new source in a project, with a suggested mapping.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result};
use fita_config::Project;
use fita_engine::suggest::NewAttribute;
use fita_normalize::PackSet;
use serde::Serialize;

use crate::cli::SourcesAddArgs;
use crate::commands::init::starter;
use crate::commands::new_source::{self, NewSource, ReadOptions};
use crate::failure;
use crate::out::outln;
use crate::ui::Ui;

#[derive(Serialize)]
struct Report<'a> {
    source: &'a NewSource,
    domain: &'a str,
    new_domain: bool,
    new_attributes: &'a [NewAttribute],
    files: Vec<String>,
}

pub fn run(args: &SourcesAddArgs, ui: &Ui) -> Result<ExitCode> {
    let dir = ui.project()?;
    let project = fita_config::load(&dir)?;
    let domain = chosen_domain(&project, args.domain.as_deref())?;
    let existing = project.domain(&domain);
    let name = match &args.name {
        Some(name) => name.clone(),
        None => new_source::default_name(&args.from)?,
    };
    if !starter::is_valid_name(&name) {
        return Err(failure::usage(
            "invalid_argument",
            format!("source name {name:?}: use letters, digits, _ and - only"),
        ));
    }
    if project.sources.iter().any(|source| source.name == name) {
        return Err(failure::usage(
            "invalid_argument",
            format!("source {name:?} already exists, use --name"),
        ));
    }
    let packs = PackSet::new(&project.packs, &fita_config::pack_functions())
        .map_err(|error| failure::usage("invalid_config", error.to_string()))?;
    let options = ReadOptions {
        copy: !args.no_copy,
        sheet: args.sheet.clone(),
    };
    let mut source = new_source::read_source(&dir, &args.from, name, &options, &packs)?;
    let mut undo = Undo::default();
    if source.copied {
        undo.created.push(dir.join(&source.origin));
    }
    let result = add(
        args,
        ui,
        &dir,
        &project,
        &domain,
        existing.is_some(),
        &mut source,
        &mut undo,
    );
    match result {
        Ok(Some((new_attributes, files))) => {
            if ui.json() {
                ui.print_json(&Report {
                    source: &source,
                    domain: &domain,
                    new_domain: existing.is_none(),
                    new_attributes: &new_attributes,
                    files,
                })?;
            } else {
                outln!("Added source {} to {domain}:", source.name);
                for file in &files {
                    outln!("  {file}");
                }
                outln!(
                    "Next: fita sources test {}{}",
                    source.name,
                    ui.project_flag(&dir)
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        Ok(None) => {
            undo.run();
            outln!("Nothing was added");
            Ok(ExitCode::SUCCESS)
        }
        Err(error) => {
            undo.run();
            Err(error)
        }
    }
}

/// The domain the source goes into: the one asked for, or the only one.
fn chosen_domain(project: &Project, asked: Option<&str>) -> Result<String> {
    if let Some(name) = asked {
        if !starter::is_valid_name(name) {
            return Err(failure::usage(
                "invalid_argument",
                format!("--domain {name:?}: use letters, digits, _ and - only"),
            ));
        }
        return Ok(name.to_string());
    }
    match project.domains.as_slice() {
        [only] => Ok(only.name.clone()),
        domains => {
            let names: Vec<&str> = domains.iter().map(|domain| domain.name.as_str()).collect();
            Err(failure::usage(
                "invalid_argument",
                format!(
                    "the project has several domains, choose one with --domain: {}",
                    names.join(", ")
                ),
            ))
        }
    }
}

/// What to take back if adding fails or is turned down.
#[derive(Default)]
struct Undo {
    /// Files written that did not exist.
    created: Vec<PathBuf>,
    /// Files changed, with what they had.
    changed: Vec<(PathBuf, String)>,
}

impl Undo {
    fn run(&self) {
        for path in &self.created {
            let _ = fs::remove_file(path);
        }
        for (path, text) in &self.changed {
            let _ = fs::write(path, text);
        }
    }

    fn write(&mut self, path: &Path, text: &str) -> Result<()> {
        match fs::read_to_string(path) {
            Ok(old) => self.changed.push((path.to_path_buf(), old)),
            Err(_) => self.created.push(path.to_path_buf()),
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("cannot create {}", parent.display()))?;
        }
        fs::write(path, text).with_context(|| format!("cannot write {}", path.display()))
    }
}

/// Shows the mapping, asks, and writes the files. `None` when the user
/// turns the mapping down; else the new attributes and the files written.
#[allow(clippy::too_many_arguments)]
fn add(
    args: &SourcesAddArgs,
    ui: &Ui,
    dir: &Path,
    project: &Project,
    domain: &str,
    domain_exists: bool,
    source: &mut NewSource,
    undo: &mut Undo,
) -> Result<Option<(Vec<NewAttribute>, Vec<String>)>> {
    if let Some(key) = &args.key {
        if !source.columns.contains(key) {
            let suggestion =
                fita_expr::closest_name(key, source.columns.iter().map(String::as_str))
                    .map(|close| format!(", did you mean {close:?}?"))
                    .unwrap_or_default();
            return Err(failure::usage(
                "invalid_argument",
                format!(
                    "--key {key:?}: no such column{suggestion}; columns are: {}",
                    source.columns.join(", ")
                ),
            ));
        }
        source.suggestion.key = Some(key.clone());
        source
            .suggestion
            .warnings
            .retain(|warning| !warning.contains("using the row number"));
    }
    let new_attributes = match project.domain(domain) {
        Some(existing) => source.suggestion.fit_to(existing),
        None => {
            let new = source.suggestion.fit_to_attributes(domain, &[]);
            // The source makes the domain: no warning for each attribute.
            source
                .suggestion
                .warnings
                .retain(|warning| !warning.contains("is new in domain"));
            new
        }
    };
    if source.suggestion.columns.is_empty() {
        return Err(failure::usage(
            "nothing_mapped",
            format!(
                "no column of {} maps to an attribute; write sources/{}.yaml by hand",
                source.origin, source.name
            ),
        ));
    }
    if !ui.json() {
        new_source::print_suggestion(ui, source);
    }
    if !new_source::confirm(args.yes)? {
        return Ok(None);
    }

    let mut files = Vec::new();
    let source_path = format!("sources/{}.yaml", source.name);
    undo.write(&dir.join(&source_path), &source.file(domain))?;
    files.push(source_path);
    if source.copied {
        files.push(source.origin.clone());
    }
    let domain_path = format!("domains/{domain}.yaml");
    if domain_exists {
        if !new_attributes.is_empty() {
            let path = dir.join(&domain_path);
            let text = fs::read_to_string(&path)
                .with_context(|| format!("cannot read {}", path.display()))?;
            let Some(changed) = with_attributes(&text, &new_attributes) else {
                return Err(failure::usage(
                    "invalid_config",
                    format!(
                        "{domain_path}: cannot find its list of attributes to add {}; add them by hand",
                        names(&new_attributes)
                    ),
                ));
            };
            undo.write(&path, &changed)?;
            files.push(domain_path);
        }
    } else {
        let taken: Vec<&str> = project
            .domains
            .iter()
            .map(|domain| domain.prefix.as_str())
            .collect();
        let prefix = starter::domain_prefix(domain, &taken);
        undo.write(
            &dir.join(&domain_path),
            &starter::domain_file(domain, &prefix, &new_attributes),
        )?;
        files.push(domain_path);
        let rules_path = format!("rules/{domain}.yaml");
        if !dir.join(&rules_path).exists() {
            let (rules, _) = starter::rules_file(domain, &new_attributes);
            undo.write(&dir.join(&rules_path), &rules)?;
            files.push(rules_path);
        }
    }
    // What was written must load.
    if let Err(error) = fita_config::load(dir) {
        return Err(failure::usage(
            "invalid_config",
            format!("the source would leave the project invalid, so it was not added: {error}"),
        ));
    }
    Ok(Some((new_attributes, files)))
}

fn names(attributes: &[NewAttribute]) -> String {
    let names: Vec<&str> = attributes.iter().map(|a| a.name.as_str()).collect();
    names.join(", ")
}

/// `text`, a domain file, with `attributes` added at the end of its
/// `attributes:` list, keeping every other line, comment and order as it
/// is. `None` if the list is not a block list under `attributes:`.
pub(crate) fn with_attributes(text: &str, attributes: &[NewAttribute]) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines
        .iter()
        .position(|line| line.trim_end() == "attributes:")?;
    // The items are the indented lines after it, up to the next key.
    let mut last_item = None;
    let mut indent = None;
    for (index, line) in lines.iter().enumerate().skip(start + 1) {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let spaces = line.len() - trimmed.len();
        if spaces == 0 && !trimmed.starts_with('-') {
            break;
        }
        if trimmed.starts_with("- ") && indent.is_none() {
            indent = Some(spaces);
        }
        last_item = Some(index);
    }
    let indent = " ".repeat(indent.unwrap_or(2));
    let insert_at = last_item.map_or(start + 1, |index| index + 1);
    let mut added: Vec<String> = attributes
        .iter()
        .map(|attribute| {
            let personal = if matches!(
                attribute.attribute_type,
                fita_normalize::AttributeType::Email
                    | fita_normalize::AttributeType::Phone
                    | fita_normalize::AttributeType::PersonName
            ) {
                ", personal: true"
            } else {
                ""
            };
            format!(
                "{indent}- {{ name: {}, type: {}{personal} }}",
                attribute.name,
                attribute.attribute_type.name()
            )
        })
        .collect();
    let mut result: Vec<String> = lines[..insert_at]
        .iter()
        .map(|line| line.to_string())
        .collect();
    result.append(&mut added);
    result.extend(lines[insert_at..].iter().map(|line| line.to_string()));
    let mut text_out = result.join("\n");
    if text.ends_with('\n') {
        text_out.push('\n');
    }
    Some(text_out)
}
