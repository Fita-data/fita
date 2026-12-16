//! The tables a dbt project reads, written to a folder: `<domain>_master`,
//! `<domain>_crossref` and `master_redirect`, as Parquet and, if asked, as
//! CSV, with a `README.txt` that says how to declare them.

use std::fs;
use std::path::{Path, PathBuf};

use crate::{csv, parquet, ExportError, Table};

/// Writes `tables` to `folder`, creating it if needed: `<name>.parquet`
/// each, `<name>.csv` too when `with_csv`, and `README.txt`. Returns the
/// files written.
pub fn write(
    folder: &Path,
    domain: &str,
    tables: &[&Table],
    with_csv: bool,
) -> Result<Vec<PathBuf>, ExportError> {
    fs::create_dir_all(folder).map_err(|source| ExportError::Io {
        path: folder.to_path_buf(),
        source,
    })?;
    let mut written = Vec::new();
    for table in tables {
        let path = folder.join(format!("{}.parquet", table.name));
        parquet::write(&path, table)?;
        written.push(path);
        if with_csv {
            let path = folder.join(format!("{}.csv", table.name));
            csv::write(&path, table)?;
            written.push(path);
        }
    }
    let path = folder.join("README.txt");
    fs::write(&path, readme(domain)).map_err(|source| ExportError::Io {
        path: path.clone(),
        source,
    })?;
    written.push(path);
    Ok(written)
}

/// How to declare the tables in dbt.
fn readme(domain: &str) -> String {
    format!(
        "\
Tables of the {domain} domain for dbt, written by fita export --format dbt.

{domain}_master.parquet
  One row per golden record: master_id, one column per attribute,
  member_count and updated_at. Derived attributes such as tax_id.kind are
  written as tax_id_kind, so SQL needs no quotes.
{domain}_crossref.parquet
  source, source_id, master_id, valid_from and valid_to. Current rows have
  no valid_to.
master_redirect.parquet
  old_master_id, new_master_id and redirected_at. new_master_id is always
  an id in use.

The fita-dbt package reads them as sources of a source named fita.

With DuckDB, declare them in models/sources.yml:

  sources:
    - name: fita
      meta:
        external_location: \"read_parquet('path/to/this/folder/{{name}}.parquet')\"
      tables:
        - name: {domain}_master
        - name: {domain}_crossref
        - name: master_redirect

With PostgreSQL, load the CSV files (fita export --format dbt --csv) into a
schema, for example with psql:

  \\copy fita.{domain}_master from '{domain}_master.csv' with (format csv, header)
  \\copy fita.{domain}_crossref from '{domain}_crossref.csv' with (format csv, header)
  \\copy fita.master_redirect from 'master_redirect.csv' with (format csv, header)

and declare the schema as the fita source.
"
    )
}
