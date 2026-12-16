//! Loads `sources/*.yaml`: where each source is read from and how its
//! columns map to the attributes of its domain.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use fita_normalize::{PackConfig, PackSet};

use super::{Loader, SETTINGS_FILE, SOURCES_DIR};
use crate::db::{has_literal_password, is_select};
use crate::model::{
    Connector, DbSelect, Domain, Mapping, Sheet, Source, DEFAULT_FETCH_SIZE, DEFAULT_HEADER_ROW,
    DEFAULT_STATEMENT_TIMEOUT, ROW_KEY,
};
use crate::raw::{RawConnector, RawMapping, RawSheet, RawSource};
use crate::rules::is_valid_name;

impl Loader<'_> {
    pub(super) fn load_sources(&mut self, domains: &[Domain], packs: &[PackConfig]) -> Vec<Source> {
        let files: Vec<(PathBuf, String, RawSource)> = self.read_folder(SOURCES_DIR);
        let mut sources = Vec::new();
        let mut names = BTreeSet::new();
        for (path, _, raw) in files {
            if !is_valid_name(&raw.name) {
                self.error(&path, format!("invalid source name {:?}", raw.name));
            } else if !names.insert(raw.name.clone()) {
                self.error(
                    &path,
                    format!("source {:?} is defined more than once", raw.name),
                );
            }
            if let Some(source) = self.source(&path, raw, domains, packs) {
                sources.push(source);
            }
        }
        sources.sort_by(|a, b| a.name.cmp(&b.name));
        sources
    }

    pub(super) fn source(
        &mut self,
        path: &Path,
        raw: RawSource,
        domains: &[Domain],
        packs: &[PackConfig],
    ) -> Option<Source> {
        if raw.schedule.is_some() {
            self.unsupported(path, "schedule");
        }
        let domain = domains.iter().find(|domain| domain.name == raw.domain);
        if domain.is_none() {
            self.error(path, format!("unknown domain {:?}", raw.domain));
        }
        if raw.key.trim().is_empty() {
            self.error(path, "key must name the column with the record id");
        }
        if raw
            .modified_at
            .as_deref()
            .is_some_and(|c| c.trim().is_empty())
        {
            self.error(path, "modified_at must name a column or be left out");
        }
        if raw.mapping.is_empty() {
            self.error(path, "mapping must map at least one attribute to a column");
        }
        if raw.key == ROW_KEY {
            self.warning_coded(
                path,
                "row_order_ids",
                "key: _row: ids depend on row order, so a row added or removed above changes the ids below; use a key column if the source has one",
            );
        }
        let mut mapping = BTreeMap::new();
        for (attribute, raw_mapping) in raw.mapping {
            if let Some(domain) = domain {
                match domain.attribute(&attribute) {
                    None => self.error(
                        path,
                        format!(
                            "attribute {attribute:?} does not exist in domain {:?}",
                            domain.name
                        ),
                    ),
                    Some(found) => {
                        if let Some(parent) = &found.derived_from {
                            self.error(
                                path,
                                format!(
                                    "{attribute} is derived from {parent} when fita normalizes it; map {parent} instead"
                                ),
                            );
                        }
                    }
                }
            }
            let resolved = match raw_mapping {
                RawMapping::Column(column) => Mapping::Column(column),
                RawMapping::Concat(concat) => {
                    if concat.concat.is_empty() {
                        self.error(
                            path,
                            format!("attribute {attribute:?}: concat needs at least one column"),
                        );
                    }
                    Mapping::Concat {
                        columns: concat.concat,
                        separator: concat.separator.unwrap_or_else(|| " ".to_string()),
                    }
                }
            };
            if resolved
                .columns()
                .iter()
                .any(|column| column.trim().is_empty())
            {
                self.error(
                    path,
                    format!("attribute {attribute:?} is mapped to an empty column"),
                );
            }
            mapping.insert(attribute, resolved);
        }
        if let Some(pack) = &raw.pack {
            if !packs.iter().any(|listed| &listed.name == pack) {
                let listed: Vec<&str> = packs.iter().map(|listed| listed.name.as_str()).collect();
                self.error(
                    path,
                    format!(
                        "pack {pack:?} is not a pack of the project, which has: {}",
                        if listed.is_empty() {
                            "none".to_string()
                        } else {
                            listed.join(", ")
                        }
                    ),
                );
            }
        }
        let connector = self.connector(path, raw.connector)?;
        Some(Source {
            file: path.to_path_buf(),
            name: raw.name,
            domain: raw.domain,
            connector,
            key: raw.key,
            modified_at: raw.modified_at,
            mapping,
            pack: raw.pack,
        })
    }

    /// Warns about a pack that extends a type after another one, has no
    /// claim and is the pack of no source: it would never run for that type.
    pub(super) fn check_claimless(&mut self, packs: &PackSet, sources: &[Source]) {
        for (attribute_type, pack) in packs.claimless() {
            if sources
                .iter()
                .any(|source| source.pack.as_ref() == Some(&pack))
            {
                continue;
            }
            self.warning(
                Path::new(SETTINGS_FILE),
                format!(
                    "pack {pack:?} never runs for {attribute_type}: another pack comes first and it has no claim; give a source `pack: {pack}` or list it first"
                ),
            );
        }
    }

    pub(super) fn connector(&mut self, path: &Path, raw: RawConnector) -> Option<Connector> {
        match raw.kind.as_str() {
            "csv" => self.csv_connector(path, raw),
            "xlsx" => self.xlsx_connector(path, raw),
            "postgres" => self.postgres_connector(path, raw),
            other => {
                self.error(
                    path,
                    format!("connector type {other:?} is not supported, use csv, xlsx or postgres"),
                );
                None
            }
        }
    }

    /// Keys of another connector type, each an error.
    fn foreign_keys(&mut self, path: &Path, kind: &str, keys: &[(&str, bool)]) -> bool {
        let mut found = false;
        for (key, present) in keys {
            if *present {
                self.error(path, format!("{key} is not a setting of {kind} connector"));
                found = true;
            }
        }
        found
    }

    fn xlsx_connector(&mut self, path: &Path, raw: RawConnector) -> Option<Connector> {
        if self.foreign_keys(
            path,
            "an xlsx",
            &[
                ("separator", raw.separator.is_some()),
                ("encoding", raw.encoding.is_some()),
                ("quote", raw.quote.is_some()),
                ("url", raw.url.is_some()),
                ("table", raw.table.is_some()),
                ("query", raw.query.is_some()),
                ("fetch_size", raw.fetch_size.is_some()),
                ("statement_timeout", raw.statement_timeout.is_some()),
            ],
        ) {
            return None;
        }
        let Some(file) = raw.path.filter(|file| !file.trim().is_empty()) else {
            self.error(path, "an xlsx connector needs a path");
            return None;
        };
        let extension = Path::new(&file)
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase);
        if !matches!(extension.as_deref(), Some("xlsx" | "xlsm" | "xls" | "ods")) {
            self.error(
                path,
                format!("{file:?} is not a workbook: an xlsx connector reads .xlsx, .xlsm, .xls and .ods files"),
            );
            return None;
        }
        let sheet = match raw.sheet {
            None => None,
            Some(RawSheet::Index(0)) => {
                self.error(path, "sheet counts from 1");
                return None;
            }
            Some(RawSheet::Index(index)) => Some(Sheet::Index(index)),
            Some(RawSheet::Name(name)) => Some(Sheet::Name(name)),
        };
        if raw.header_row == Some(0) {
            self.error(path, "header_row counts from 1");
            return None;
        }
        if let Some(range) = &raw.range {
            if !is_cell_range(range) {
                self.error(
                    path,
                    format!("range {range:?} must be written like A3:K2000"),
                );
                return None;
            }
        }
        Some(Connector::Xlsx {
            path: self.root.join(file),
            sheet,
            header_row: raw.header_row,
            range: raw.range,
        })
    }

    fn postgres_connector(&mut self, path: &Path, raw: RawConnector) -> Option<Connector> {
        if self.foreign_keys(
            path,
            "a postgres",
            &[
                ("path", raw.path.is_some()),
                ("separator", raw.separator.is_some()),
                ("encoding", raw.encoding.is_some()),
                ("header_row", raw.header_row.is_some()),
                ("quote", raw.quote.is_some()),
                ("sheet", raw.sheet.is_some()),
                ("range", raw.range.is_some()),
            ],
        ) {
            return None;
        }
        let Some(url) = raw.url.filter(|url| !url.trim().is_empty()) else {
            self.error(
                path,
                "a postgres connector needs a url, such as url: ${FITA_ERP_URL}",
            );
            return None;
        };
        if url.contains("${secret:") {
            self.errors.push(
                crate::Issue::new(
                    path,
                    "${secret:name} is not supported in fita 0.1; name an environment variable, such as ${FITA_ERP_URL}",
                )
                .with_code("unsupported_secret"),
            );
            return None;
        }
        if has_literal_password(&url) {
            self.error(
                path,
                "never write passwords in project files; use ${VAR}, such as url: postgres://reader:${FITA_ERP_PASSWORD}@host/db",
            );
            return None;
        }
        let is_reference = url.trim().starts_with("${");
        if !is_reference && !(url.starts_with("postgres://") || url.starts_with("postgresql://")) {
            self.error(
                path,
                "url must start with postgres:// or postgresql://, or be a ${VAR}",
            );
            return None;
        }
        let select = match (raw.table, raw.query) {
            (Some(_), Some(_)) => {
                self.error(path, "give a table or a query, not both");
                return None;
            }
            (None, None) => {
                self.error(path, "a postgres connector needs a table or a query");
                return None;
            }
            (Some(table), None) => {
                let parts: Vec<&str> = table.split('.').collect();
                if parts.len() > 2 || parts.iter().any(|part| part.trim().is_empty()) {
                    self.error(
                        path,
                        format!("table {table:?} must be written as schema.table or table"),
                    );
                    return None;
                }
                DbSelect::Table(table)
            }
            (None, Some(query)) => {
                if !is_select(&query) {
                    self.error(
                        path,
                        "a query must start with select or with: fita only reads",
                    );
                    return None;
                }
                DbSelect::Query(query)
            }
        };
        if raw.fetch_size == Some(0) {
            self.error(path, "fetch_size must be 1 or more");
            return None;
        }
        let statement_timeout = match raw.statement_timeout.as_deref() {
            None => DEFAULT_STATEMENT_TIMEOUT,
            Some(text) => match text.trim().parse::<jiff::SignedDuration>() {
                Ok(duration) if duration.is_positive() => duration.unsigned_abs(),
                _ => {
                    self.error(
                        path,
                        format!(
                            "statement_timeout {text:?} must be a duration such as 300s or 10m"
                        ),
                    );
                    return None;
                }
            },
        };
        Some(Connector::Postgres {
            url,
            select,
            fetch_size: raw.fetch_size.unwrap_or(DEFAULT_FETCH_SIZE),
            statement_timeout,
        })
    }

    fn csv_connector(&mut self, path: &Path, raw: RawConnector) -> Option<Connector> {
        if self.foreign_keys(
            path,
            "a csv",
            &[
                ("sheet", raw.sheet.is_some()),
                ("range", raw.range.is_some()),
                ("url", raw.url.is_some()),
                ("table", raw.table.is_some()),
                ("query", raw.query.is_some()),
                ("fetch_size", raw.fetch_size.is_some()),
                ("statement_timeout", raw.statement_timeout.is_some()),
            ],
        ) {
            return None;
        }
        let Some(file) = raw.path.filter(|file| !file.trim().is_empty()) else {
            self.error(path, "a csv connector needs a path");
            return None;
        };
        let separator = match raw.separator.as_deref() {
            None => None,
            Some("\\t") => Some(b'\t'),
            Some(text) => match text.as_bytes() {
                [byte] if byte.is_ascii() && *byte != b'"' && *byte != b'\n' => Some(*byte),
                _ => {
                    self.error(
                        path,
                        format!("separator {text:?} must be a single ASCII character"),
                    );
                    return None;
                }
            },
        };
        let quote = match raw.quote.as_deref() {
            None => None,
            Some(text) => match text.as_bytes() {
                [byte] if byte.is_ascii() && *byte != b'\n' && Some(*byte) != separator => {
                    Some(*byte)
                }
                _ => {
                    self.error(
                        path,
                        format!("quote {text:?} must be a single ASCII character other than the separator"),
                    );
                    return None;
                }
            },
        };
        if let Some(encoding) = &raw.encoding {
            let known = crate::model::ENCODINGS;
            if !known.contains(&encoding.trim().to_ascii_lowercase().as_str()) {
                self.error(
                    path,
                    format!(
                        "unknown encoding {encoding:?}, use one of: {}",
                        known.join(", ")
                    ),
                );
                return None;
            }
        }
        if raw.header_row == Some(0) {
            self.error(path, "header_row counts from 1");
            return None;
        }
        Some(Connector::Csv {
            path: self.root.join(file),
            separator,
            encoding: raw.encoding,
            header_row: raw.header_row.unwrap_or(DEFAULT_HEADER_ROW),
            quote,
        })
    }
}

/// Whether `text` is a range of cells like `A3:K2000`, top left first.
fn is_cell_range(text: &str) -> bool {
    fn cell(text: &str) -> Option<(u64, u64)> {
        let split = text.find(|c: char| c.is_ascii_digit())?;
        let (letters, digits) = text.split_at(split);
        if letters.is_empty()
            || letters.len() > 3
            || !letters.chars().all(|c| c.is_ascii_alphabetic())
        {
            return None;
        }
        let column = letters
            .to_ascii_uppercase()
            .bytes()
            .fold(0u64, |column, letter| {
                column * 26 + u64::from(letter - b'A') + 1
            });
        let row: u64 = digits.parse().ok()?;
        (row >= 1).then_some((row, column))
    }
    let Some((start, end)) = text.trim().split_once(':') else {
        return false;
    };
    match (cell(start.trim()), cell(end.trim())) {
        (Some((first_row, first_column)), Some((last_row, last_column))) => {
            first_row <= last_row && first_column <= last_column
        }
        _ => false,
    }
}
