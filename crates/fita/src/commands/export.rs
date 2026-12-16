//! `fita export`: csv, json and jsonl are written here, to a file or
//! stdout; parquet, xlsx and dbt by `fita-export`, to files.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result};
use fita_config::{Domain, Project};
use fita_core::{MasterRecord, Store};
use fita_export::tables;
use fita_store::FileStore;
use serde::Serialize;

use crate::cli::{ExportArgs, ExportFormat, Include, Output};
use crate::failure;
use crate::out::{self, outln};
use crate::ui::Ui;

/// Rows an Excel sheet holds after its header.
const XLSX_MAX_ROWS: usize = 1_048_575;

/// Separator between the entries of the CSV `members` and `links` columns.
const MEMBER_SEPARATOR: &str = " | ";

#[derive(Serialize)]
struct Report<'a> {
    domain: &'a str,
    records: usize,
    out: &'a Path,
    /// Every file written, `out` included.
    files: Vec<PathBuf>,
}

pub fn run(args: &ExportArgs, ui: &Ui) -> Result<ExitCode> {
    if args.csv && args.format != ExportFormat::Dbt {
        return Err(failure::usage(
            "invalid_argument",
            "--csv only goes with --format dbt; for CSV of the golden records use --format csv",
        ));
    }
    let binary = match args.format {
        ExportFormat::Parquet => Some("parquet"),
        ExportFormat::Xlsx => Some("xlsx"),
        ExportFormat::Dbt => Some("dbt"),
        _ => None,
    };
    if let Some(format) = binary {
        if args.out.is_none() || args.out.as_deref() == Some(Path::new("-")) {
            let what = if format == "dbt" {
                "a folder"
            } else {
                "a file"
            };
            return Err(failure::usage(
                "invalid_argument",
                format!("{format} needs --out with {what} to write"),
            ));
        }
    }
    let dir = ui.project()?;
    let project = fita_config::load(&dir)?;
    let domain = super::domain(&project, &args.domain)?;
    let store = FileStore::new(&dir);
    super::ensure_run(ui, &store, &dir, &domain.name, "golden records")?;
    let mut records = store.master_records(&domain.name)?;
    if args.mask_personal {
        tables::mask_masters(domain, &mut records);
    }

    let files = match (args.format, &args.out) {
        (ExportFormat::Parquet, Some(path)) => write_parquet(args, domain, &records, path)?,
        (ExportFormat::Xlsx, Some(path)) => {
            write_xlsx(args, &project, domain, &store, &records, path)?
        }
        (ExportFormat::Dbt, Some(path)) => write_dbt(args, domain, &store, &records, path)?,
        (format, out) => {
            let attributes = text_attributes(args, domain, &mut records);
            match out.as_deref().filter(|path| *path != Path::new("-")) {
                None => {
                    let mut stdout = BufWriter::new(out::Stdout);
                    write(&mut stdout, format, &attributes, &records)?;
                    stdout.flush()?;
                    return Ok(ExitCode::SUCCESS);
                }
                Some(path) => {
                    let file = File::create(path)
                        .with_context(|| format!("cannot create {}", path.display()))?;
                    let mut writer = BufWriter::new(file);
                    write(&mut writer, format, &attributes, &records)?;
                    writer
                        .flush()
                        .with_context(|| format!("cannot write {}", path.display()))?;
                    vec![path.to_path_buf()]
                }
            }
        }
    };
    let out = args.out.as_deref().unwrap_or(Path::new("-"));
    match ui.output {
        Output::Json => ui.print_json(&Report {
            domain: &domain.name,
            records: records.len(),
            out,
            files,
        })?,
        Output::Text => {
            outln!(
                "Wrote {} golden record(s) of {} to {}",
                records.len(),
                domain.name,
                out.display()
            );
            for file in files.iter().filter(|file| file.as_path() != out) {
                outln!("  {}", file.display());
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// The attributes of csv, json and jsonl: the declared ones, and the
/// derived ones with `--include derived`. Without it the derived values
/// are taken out of `records`, so json has the same.
fn text_attributes<'d>(
    args: &ExportArgs,
    domain: &'d Domain,
    records: &mut [MasterRecord],
) -> Vec<&'d str> {
    if args.include.contains(&Include::Derived) {
        return domain.all_attributes().map(|a| a.name.as_str()).collect();
    }
    for record in records {
        record
            .values
            .retain(|name, _| domain.derived.iter().all(|d| &d.name != name));
    }
    domain.attributes.iter().map(|a| a.name.as_str()).collect()
}

/// Every attribute, the derived ones included: parquet, xlsx and dbt are
/// new formats, so they have them all.
fn all_attributes(domain: &Domain) -> Vec<&str> {
    domain.all_attributes().map(|a| a.name.as_str()).collect()
}

/// `customers.parquet` and `members` give `customers.members.parquet`.
fn beside(path: &Path, what: &str) -> PathBuf {
    let stem = path.with_extension("");
    let mut name = stem.into_os_string();
    name.push(format!(".{what}.parquet"));
    PathBuf::from(name)
}

fn write_parquet(
    args: &ExportArgs,
    domain: &Domain,
    records: &[MasterRecord],
    path: &Path,
) -> Result<Vec<PathBuf>> {
    let attributes = all_attributes(domain);
    fita_export::parquet::write(path, &tables::golden("golden", &attributes, records))?;
    let mut files = vec![path.to_path_buf()];
    for include in &args.include {
        let (name, table) = match include {
            Include::Derived => continue,
            Include::Members => ("members", tables::members(records)),
            Include::Links => ("links", tables::links(records)),
            Include::Provenance => ("provenance", tables::provenance(&attributes, records)),
        };
        let file = beside(path, name);
        fita_export::parquet::write(&file, &table)?;
        files.push(file);
    }
    Ok(files)
}

fn write_xlsx(
    args: &ExportArgs,
    project: &Project,
    domain: &Domain,
    store: &FileStore,
    records: &[MasterRecord],
    path: &Path,
) -> Result<Vec<PathBuf>> {
    let attributes = all_attributes(domain);
    let golden = tables::golden("golden", &attributes, records);
    let members = tables::members_with_rule(records);
    let review_items = store.review_items(&domain.name)?;
    let in_review: HashSet<_> = review_items
        .iter()
        .flat_map(|item| [item.pair.left(), item.pair.right()])
        .collect();
    let normalized: HashMap<_, _> = store
        .normalized_records(&domain.name)?
        .into_iter()
        .filter(|record| in_review.contains(&record.key))
        .map(|record| (record.key.clone(), record))
        .collect();
    let declared: Vec<&str> = domain.attributes.iter().map(|a| a.name.as_str()).collect();
    let review = tables::review(
        domain,
        &declared,
        &review_items,
        &normalized,
        args.mask_personal,
    );
    let mut extra = Vec::new();
    if args.include.contains(&Include::Links) {
        extra.push(tables::links(records));
    }
    if args.include.contains(&Include::Provenance) {
        extra.push(tables::provenance(&attributes, records));
    }
    let history = store.id_history(&domain.name)?;
    let last = history.as_ref().and_then(|history| history.runs.last());
    let about = tables::about(&[
        ("project", project.name.clone()),
        ("domain", domain.name.clone()),
        (
            "run",
            last.map(|mark| mark.run.to_string()).unwrap_or_default(),
        ),
        (
            "ran_at",
            last.map(|mark| mark.at.to_string()).unwrap_or_default(),
        ),
        ("fita_version", env!("CARGO_PKG_VERSION").to_string()),
        ("golden_records", records.len().to_string()),
        (
            "source_records",
            records
                .iter()
                .map(|record| record.members.len())
                .sum::<usize>()
                .to_string(),
        ),
        (
            "links",
            records
                .iter()
                .map(|record| record.links.len())
                .sum::<usize>()
                .to_string(),
        ),
        ("pairs_in_review", review_items.len().to_string()),
        (
            "personal_values",
            if args.mask_personal {
                "masked"
            } else {
                "shown"
            }
            .to_string(),
        ),
    ]);
    let mut sheets = vec![&golden, &members, &review];
    sheets.extend(extra.iter());
    sheets.push(&about);
    if let Some(sheet) = sheets.iter().find(|sheet| sheet.rows.len() > XLSX_MAX_ROWS) {
        return Err(failure::usage(
            "invalid_argument",
            format!(
                "the {} sheet would have {} rows and Excel holds {XLSX_MAX_ROWS}; use --format parquet",
                sheet.name,
                sheet.rows.len()
            ),
        ));
    }
    fita_export::xlsx::write(path, &sheets)?;
    Ok(vec![path.to_path_buf()])
}

fn write_dbt(
    args: &ExportArgs,
    domain: &Domain,
    store: &FileStore,
    records: &[MasterRecord],
    folder: &Path,
) -> Result<Vec<PathBuf>> {
    let attributes = all_attributes(domain);
    let history = store.id_history(&domain.name)?;
    let updated_at = history
        .as_ref()
        .and_then(|history| history.runs.last())
        .map(|mark| mark.at);
    let master = tables::dbt_master(&domain.name, &attributes, records, updated_at);
    let crossref = tables::crossref(&domain.name, records, history.as_ref());
    let redirects = tables::redirects(history.as_ref());
    Ok(fita_export::dbt::write(
        folder,
        &domain.name,
        &[&master, &crossref, &redirects],
        args.csv,
    )?)
}

fn write(
    writer: &mut dyn Write,
    format: ExportFormat,
    attributes: &[&str],
    records: &[MasterRecord],
) -> Result<()> {
    match format {
        ExportFormat::Csv => write_csv(writer, attributes, records),
        ExportFormat::Json => {
            serde_json::to_writer_pretty(&mut *writer, records)?;
            writeln!(writer)?;
            Ok(())
        }
        ExportFormat::Jsonl => {
            for record in records {
                serde_json::to_writer(&mut *writer, record)?;
                writeln!(writer)?;
            }
            Ok(())
        }
        ExportFormat::Parquet | ExportFormat::Xlsx | ExportFormat::Dbt => Err(anyhow::anyhow!(
            "parquet, xlsx and dbt are written to files, not to a stream"
        )),
    }
}

/// One row per golden record: `master_id`, one column per attribute in the
/// order of the domain, `members` with the source records, and `links` with
/// the rule that joined each pair, such as `erp/7 + crm/C5 by same_name`.
fn write_csv(writer: &mut dyn Write, attributes: &[&str], records: &[MasterRecord]) -> Result<()> {
    let mut csv = csv::Writer::from_writer(writer);
    let mut header = vec!["master_id"];
    header.extend_from_slice(attributes);
    header.push("members");
    header.push("links");
    csv.write_record(&header)?;

    for record in records {
        let mut row = vec![record.id.to_string()];
        for attribute in attributes {
            let value = record.values.get(*attribute).map(|v| v.value.clone());
            row.push(value.unwrap_or_default());
        }
        let members: Vec<String> = record.members.iter().map(ToString::to_string).collect();
        row.push(members.join(MEMBER_SEPARATOR));
        let links: Vec<String> = record
            .links
            .iter()
            .map(|link| format!("{} + {} by {}", link.left, link.right, link.rule))
            .collect();
        row.push(links.join(MEMBER_SEPARATOR));
        csv.write_record(&row)?;
    }
    csv.flush()?;
    Ok(())
}
