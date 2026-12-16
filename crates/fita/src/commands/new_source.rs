//! New sources, for `fita init --from` and `fita sources add`: a file or a
//! PostgreSQL URL each, read to suggest how its columns map to the domain.

use std::fs;
use std::io::{self, BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result};
use fita_config::schema::FileKind;
use fita_config::{Connector, DbSelect, Sheet};
use fita_connect::db::redacted;
use fita_engine::suggest::{suggest_mapping, MappingSuggestion, Sample, SAMPLE_ROWS};
use fita_normalize::{fold, PackSet};
use serde::Serialize;

use crate::failure;
use crate::out::outln;
use crate::ui::Ui;

/// File extensions read as delimited text.
const TEXT: [&str; 3] = ["csv", "tsv", "txt"];
/// File extensions read as a workbook.
const SHEETS: [&str; 4] = ["xlsx", "xlsm", "xls", "ods"];

/// Rows a PostgreSQL source fetches at a time, as a source file says when
/// it leaves `fetch_size` out.
const FETCH_SIZE: u32 = 5_000;
/// Longest a statement of the sample may run.
const STATEMENT_TIMEOUT: Duration = Duration::from_secs(300);

/// A source `--from` names, read and with its mapping suggested.
#[derive(Debug, Serialize)]
pub(crate) struct NewSource {
    /// Its name, from the file or table.
    pub name: String,
    /// Where it is read from: the path written in its file, or the URL
    /// without its password.
    pub origin: String,
    /// Rows read to suggest the mapping.
    pub sample_rows: usize,
    /// The columns of the source.
    #[serde(skip)]
    pub columns: Vec<String>,
    /// Whether the file was copied into `data/`, so `origin` is a path in
    /// the project.
    #[serde(skip)]
    pub copied: bool,
    /// The mapping.
    pub suggestion: MappingSuggestion,
    /// The connector as written in `sources/<name>.yaml`.
    #[serde(skip)]
    connector_yaml: String,
    /// The environment variable the URL must be in, for a URL with a
    /// password.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url_variable: Option<String>,
    /// What to put in `url_variable`: the URL with placeholders for the
    /// user and password.
    #[serde(skip)]
    url_template: Option<String>,
}

/// Where a source of `--from` is: a file, or a database.
enum Origin {
    File { path: PathBuf, sheet: bool },
    Postgres { url: String, select: DbSelect },
}

/// Reads every source of `--from`, copying files into `<project>/data/`
/// unless `copy` is false, and suggests their mappings with `packs`.
pub(crate) fn read_sources(
    project: &Path,
    from: &[String],
    copy: bool,
    packs: &PackSet,
) -> Result<Vec<NewSource>> {
    let mut sources: Vec<NewSource> = Vec::new();
    for argument in from {
        let taken: Vec<&str> = sources.iter().map(|source| source.name.as_str()).collect();
        let name = unique(&default_name(argument)?, &taken);
        let options = ReadOptions { copy, sheet: None };
        sources.push(read_source(project, argument, name, &options, packs)?);
    }
    Ok(sources)
}

/// How to read a new source.
pub(crate) struct ReadOptions {
    /// Copy a file into `<project>/data/`, or read it where it is.
    pub copy: bool,
    /// The sheet of a workbook, by name; the first with data when `None`.
    pub sheet: Option<String>,
}

/// The name a new source gets from `argument` when none is given: its
/// file name or table in `snake_case`.
pub(crate) fn default_name(argument: &str) -> Result<String> {
    Ok(source_name(argument, &origin(argument)?))
}

/// Reads the source `argument` as `name`, copying a file into
/// `<project>/data/` if asked, and suggests its mapping with `packs`.
pub(crate) fn read_source(
    project: &Path,
    argument: &str,
    name: String,
    options: &ReadOptions,
    packs: &PackSet,
) -> Result<NewSource> {
    let copy = options.copy;
    {
        let origin = origin(argument)?;
        let (connector, connector_yaml, shown, url_variable, url_template) = match origin {
            Origin::File { path, sheet } => {
                let written = if copy {
                    let target = copy_into(project, &path)?;
                    let relative = target
                        .strip_prefix(project)
                        .unwrap_or(&target)
                        .to_string_lossy()
                        .replace('\\', "/");
                    (target, relative)
                } else {
                    let absolute = fs::canonicalize(&path)
                        .with_context(|| format!("cannot read {}", path.display()))?;
                    let shown = absolute.to_string_lossy().into_owned();
                    (absolute, shown)
                };
                let (read_from, written_path) = written;
                let connector = if sheet {
                    Connector::Xlsx {
                        path: read_from,
                        sheet: options.sheet.clone().map(Sheet::Name),
                        header_row: None,
                        range: None,
                    }
                } else {
                    Connector::Csv {
                        path: read_from,
                        separator: None,
                        encoding: None,
                        header_row: 1,
                        quote: None,
                    }
                };
                let kind = if sheet { "xlsx" } else { "csv" };
                let mut yaml = format!(
                    "connector:\n  type: {kind}\n  path: {}\n",
                    yaml_text(&written_path)
                );
                if let (true, Some(name)) = (sheet, &options.sheet) {
                    yaml.push_str(&format!("  sheet: {}\n", yaml_text(name)));
                }
                (connector, yaml, written_path, None, None)
            }
            Origin::Postgres { url, select } => {
                let (written_url, variable) = if fita_config::has_literal_password(&url) {
                    let variable =
                        format!("FITA_{}_URL", name.to_ascii_uppercase().replace('-', "_"));
                    (format!("${{{variable}}}"), Some(variable))
                } else {
                    (url.clone(), None)
                };
                let select_yaml = match &select {
                    DbSelect::Table(table) => format!("  table: {}\n", yaml_text(table)),
                    DbSelect::Query(query) => format!("  query: {}\n", yaml_text(query)),
                };
                let yaml = format!(
                    "connector:\n  type: postgres\n  url: {}\n{select_yaml}",
                    yaml_text(&written_url)
                );
                let connector = Connector::Postgres {
                    url: url.clone(),
                    select,
                    fetch_size: FETCH_SIZE,
                    statement_timeout: STATEMENT_TIMEOUT,
                };
                let template = variable.as_ref().map(|_| url_template(&url));
                (connector, yaml, redacted(&url), variable, template)
            }
        };
        // `shown` has no password: the argument may have one written in it.
        let mut reader = fita_engine::open_connector(&connector, None, Some(SAMPLE_ROWS as u64))
            .with_context(|| format!("cannot read {shown}"))?;
        let sample = Sample::read(reader.as_mut(), SAMPLE_ROWS)
            .with_context(|| format!("cannot read {shown}"))?;
        if sample.columns.is_empty() {
            return Err(failure::runtime(
                "source_unreadable",
                format!("{shown} has no columns to map"),
            ));
        }
        let suggestion = suggest_mapping(&sample, packs);
        let copied = copy && !matches!(connector, Connector::Postgres { .. });
        Ok(NewSource {
            name,
            origin: shown,
            copied,
            columns: sample.columns,
            sample_rows: sample.rows.len(),
            suggestion,
            connector_yaml,
            url_variable,
            url_template,
        })
    }
}

impl NewSource {
    /// `sources/<name>.yaml`, mapping to the attributes of `domain`.
    pub(crate) fn file(&self, domain: &str) -> String {
        let suggestion = &self.suggestion;
        let mut text = format!(
            "{}\nname: {}\ndomain: {domain}\n{}",
            FileKind::Source.header(),
            self.name,
            self.connector_yaml
        );
        let key = suggestion.key.as_deref().unwrap_or(fita_config::ROW_KEY);
        text.push_str(&format!("key: {}\n", yaml_text(key)));
        if let Some(column) = &suggestion.modified_at {
            text.push_str(&format!("modified_at: {}\n", yaml_text(column)));
        }
        text.push_str("mapping:\n");
        for column in &suggestion.columns {
            text.push_str(&format!(
                "  {}: {}\n",
                column.attribute,
                yaml_text(&column.column)
            ));
        }
        text
    }
}

/// What an argument of `--from` is.
fn origin(argument: &str) -> Result<Origin> {
    if let Some(rest) = argument
        .strip_prefix("postgres://")
        .or_else(|| argument.strip_prefix("postgresql://"))
    {
        let scheme = &argument[..argument.len() - rest.len()];
        return postgres_origin(scheme, rest, argument);
    }
    if argument.contains("://") {
        return Err(failure::usage(
            "invalid_argument",
            format!("--from {argument:?}: only files and postgres:// URLs can be read"),
        ));
    }
    let path = PathBuf::from(argument);
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let sheet = if TEXT.contains(&extension.as_str()) {
        false
    } else if SHEETS.contains(&extension.as_str()) {
        true
    } else {
        return Err(failure::usage(
            "invalid_argument",
            format!(
                "--from {argument:?}: files must be .{} or .{}",
                TEXT.join(", ."),
                SHEETS.join(", .")
            ),
        ));
    };
    if !path.is_file() {
        return Err(failure::usage(
            "invalid_argument",
            format!("--from {argument:?}: no such file"),
        ));
    }
    Ok(Origin::File { path, sheet })
}

/// A PostgreSQL URL with `?table=schema.table` or `?query=…`.
fn postgres_origin(scheme: &str, rest: &str, argument: &str) -> Result<Origin> {
    let (address, query) = rest.split_once('?').unwrap_or((rest, ""));
    let mut select = None;
    let mut kept = Vec::new();
    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        match key {
            "table" => select = Some(DbSelect::Table(percent_decode(value))),
            "query" => select = Some(DbSelect::Query(percent_decode(value))),
            _ => kept.push(pair),
        }
    }
    let Some(select) = select else {
        return Err(failure::usage(
            "invalid_argument",
            format!(
                "--from {}: add ?table=schema.table or ?query=… to say what to read",
                redacted(argument)
            ),
        ));
    };
    let mut url = format!("{scheme}{address}");
    if !kept.is_empty() {
        url.push('?');
        url.push_str(&kept.join("&"));
    }
    Ok(Origin::Postgres { url, select })
}

/// `url` with `<user>:<password>` in place of its user and password and
/// without them in its parameters, to show what to export: it connects
/// once they are filled in, and shows nothing secret.
fn url_template(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return redacted(url);
    };
    let (address, query) = rest.split_once('?').unwrap_or((rest, ""));
    let host = address.rsplit_once('@').map_or(address, |(_, host)| host);
    let kept: Vec<&str> = query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .filter(|pair| {
            let key = pair.split_once('=').map_or(*pair, |(key, _)| key);
            !matches!(key, "user" | "password")
        })
        .collect();
    let mut template = format!("{scheme}://<user>:<password>@{host}");
    if !kept.is_empty() {
        template.push('?');
        template.push_str(&kept.join("&"));
    }
    template
}

/// `%XX` and `+` of a URL query value decoded.
fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => decoded.push(b' '),
            b'%' if index + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(byte) => {
                        decoded.push(byte);
                        index += 3;
                        continue;
                    }
                    Err(_) => decoded.push(b'%'),
                }
            }
            byte => decoded.push(byte),
        }
        index += 1;
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

/// The name of a source: its file name without extension, or its table, in
/// lower case with `_` for anything but letters and digits.
fn source_name(argument: &str, origin: &Origin) -> String {
    let raw = match origin {
        Origin::File { path, .. } => path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default(),
        Origin::Postgres {
            select: DbSelect::Table(table),
            ..
        } => table.rsplit('.').next().unwrap_or(table).to_string(),
        Origin::Postgres { .. } => argument
            .rsplit('/')
            .next()
            .and_then(|last| last.split('?').next())
            .unwrap_or_default()
            .to_string(),
    };
    let mut name = String::new();
    for c in fold(&raw).chars() {
        if c.is_ascii_alphanumeric() {
            name.push(c.to_ascii_lowercase());
        } else if !name.ends_with('_') {
            name.push('_');
        }
    }
    let name = name.trim_matches('_').to_string();
    if name.is_empty() {
        "source".to_string()
    } else {
        name
    }
}

/// `name`, or `name_2`, `name_3` if it is taken.
fn unique(name: &str, taken: &[&str]) -> String {
    if !taken.contains(&name) {
        return name.to_string();
    }
    (2..)
        .map(|number| format!("{name}_{number}"))
        .find(|candidate| !taken.contains(&candidate.as_str()))
        .unwrap_or_else(|| name.to_string())
}

/// Copies `path` into `<project>/data/`, with a number added to its name if
/// another file there has it. Returns where it was copied.
fn copy_into(project: &Path, path: &Path) -> Result<PathBuf> {
    let data = project.join("data");
    fs::create_dir_all(&data).with_context(|| format!("cannot create {}", data.display()))?;
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "source".to_string());
    let mut target = data.join(&file_name);
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let extension = path
        .extension()
        .map(|extension| format!(".{}", extension.to_string_lossy()))
        .unwrap_or_default();
    let mut number = 2;
    while target.exists() {
        target = data.join(format!("{stem}_{number}{extension}"));
        number += 1;
    }
    fs::copy(path, &target)
        .with_context(|| format!("cannot copy {} to {}", path.display(), target.display()))?;
    Ok(target)
}

/// `text` as a YAML scalar: as is when YAML reads it back as the same text,
/// else quoted.
pub(crate) fn yaml_text(text: &str) -> String {
    let plain = !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '/'))
        && text
            .chars()
            .next()
            .is_some_and(|c| c.is_alphabetic() || c == '_')
        && !matches!(
            text.to_ascii_lowercase().as_str(),
            "true" | "false" | "yes" | "no" | "on" | "off" | "null" | "y" | "n"
        );
    if plain {
        text.to_string()
    } else {
        // A JSON string is a YAML string.
        serde_json::to_string(text).unwrap_or_else(|_| format!("{text:?}"))
    }
}

/// The suggested mapping of one source, for people.
pub(crate) fn print_suggestion(ui: &Ui, source: &NewSource) {
    let suggestion = &source.suggestion;
    outln!(
        "Source {} ({}), {} row(s) read:",
        source.name,
        source.origin,
        source.sample_rows
    );
    let width = suggestion
        .columns
        .iter()
        .map(|column| column.column.chars().count())
        .max()
        .unwrap_or(0);
    for column in &suggestion.columns {
        outln!(
            "  {:width$}  -> {} ({}), {:.0}%: {}",
            column.column,
            column.attribute,
            column.attribute_type.name(),
            column.confidence * 100.0,
            column.reason
        );
    }
    if !suggestion.not_mapped.is_empty() {
        let left: Vec<String> = suggestion
            .not_mapped
            .iter()
            .map(|entry| format!("{} ({})", entry.column, entry.reason))
            .collect();
        outln!("  Not mapped: {}", left.join(", "));
    }
    outln!(
        "  Key: {}",
        suggestion.key.as_deref().unwrap_or("_row, the row number")
    );
    if let Some(column) = &suggestion.modified_at {
        outln!("  Date of change: {column}");
    }
    for warning in &suggestion.warnings {
        outln!("  {}", ui.warning(warning));
    }
    if let (Some(variable), Some(template)) = (&source.url_variable, &source.url_template) {
        outln!(
            "  The URL has a password, so the source reads it from {variable}: export {variable}='{template}' before fita run"
        );
    }
}

/// Asks to use the suggested mapping in a terminal, unless `--yes`.
/// Outside a terminal it is used.
pub(crate) fn confirm(yes: bool) -> Result<bool> {
    let stdin = io::stdin();
    if yes || !stdin.is_terminal() {
        return Ok(true);
    }
    eprint!("Use this mapping? [Y/n] ");
    io::stderr().flush()?;
    let mut answer = String::new();
    stdin.lock().read_line(&mut answer)?;
    let answer = answer.trim().to_ascii_lowercase();
    Ok(!matches!(answer.as_str(), "n" | "no"))
}
