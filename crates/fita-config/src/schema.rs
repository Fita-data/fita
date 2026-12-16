//! JSON Schema of every project file, generated from the types the loader
//! reads, so the schema and the loader never disagree. Editors use it for
//! completion and hover help through the `yaml-language-server` comment that
//! `fita init` writes at the top of each file.

use schemars::{generate::SchemaSettings, JsonSchema};
use serde_json::Value;

use crate::raw::{RawDecisions, RawDomain, RawRules, RawSettings, RawSource};

/// Version of the project format the schemas describe, and their folder.
pub const SCHEMA_VERSION: &str = "0.1";

/// Where the published schemas live, by tag of the fita repository.
pub const SCHEMA_BASE_URL: &str =
    "https://raw.githubusercontent.com/Fita-data/fita/v0.1.0/schemas/0.1";

/// The kinds of project files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    /// `fita.yaml`.
    Settings,
    /// `domains/*.yaml`.
    Domain,
    /// `sources/*.yaml`.
    Source,
    /// `rules/*.yaml`.
    Rules,
    /// `decisions/*.yaml`.
    Decisions,
}

impl FileKind {
    /// Every kind, in the order of a project.
    pub const ALL: [FileKind; 5] = [
        FileKind::Settings,
        FileKind::Domain,
        FileKind::Source,
        FileKind::Rules,
        FileKind::Decisions,
    ];

    /// The name of the schema, such as `rules`.
    pub fn name(self) -> &'static str {
        match self {
            FileKind::Settings => "fita",
            FileKind::Domain => "domain",
            FileKind::Source => "source",
            FileKind::Rules => "rules",
            FileKind::Decisions => "decisions",
        }
    }

    /// The file name of the schema, such as `rules.schema.json`.
    pub fn file_name(self) -> String {
        format!("{}.schema.json", self.name())
    }

    /// The published URL of the schema.
    pub fn url(self) -> String {
        format!("{SCHEMA_BASE_URL}/{}", self.file_name())
    }

    /// The first line `fita` writes in a file of this kind, which editors
    /// with the YAML language server read to find the schema.
    pub fn header(self) -> String {
        format!("# yaml-language-server: $schema={}", self.url())
    }

    /// The JSON Schema of files of this kind.
    pub fn schema(self) -> Value {
        let mut schema = match self {
            FileKind::Settings => generate::<RawSettings>(),
            FileKind::Domain => generate::<RawDomain>(),
            FileKind::Source => generate::<RawSource>(),
            FileKind::Rules => generate::<RawRules>(),
            FileKind::Decisions => generate::<RawDecisions>(),
        };
        if let Value::Object(map) = &mut schema {
            map.insert("$id".into(), Value::String(self.url()));
        }
        schema
    }
}

fn generate<T: JsonSchema>() -> Value {
    let generator = SchemaSettings::draft2020_12().into_generator();
    generator.into_root_schema_for::<T>().to_value()
}
