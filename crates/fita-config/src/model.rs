//! Validated project types.

use std::collections::BTreeMap;
use std::path::PathBuf;

use fita_core::{RecordView, Strategy};
use fita_expr::{CaseSensitive, Expr, Key};
use fita_normalize::{AttributeSpec, AttributeType, PackConfig};

use crate::decisions::DecisionSet;
use crate::Issue;

/// Separator used by the CSV connector when none is configured.
pub const DEFAULT_CSV_SEPARATOR: u8 = b',';

/// Encodings `connector.encoding` accepts, by their WHATWG names. The CSV
/// reader of `fita-connect` reads the same ones.
pub const ENCODINGS: [&str; 7] = [
    "utf-8",
    "windows-1252",
    "iso-8859-1",
    "iso-8859-15",
    "utf-16le",
    "utf-16be",
    "macintosh",
];

/// Row of the column names when a source does not say.
pub const DEFAULT_HEADER_ROW: u64 = 1;

/// The rule name links made by manual `accept` decisions carry in golden
/// records and run summaries. No rule of a project may use it.
pub const MANUAL_RULE: &str = "manual";

/// A loaded and validated project.
#[derive(Debug, Clone)]
pub struct Project {
    /// Project folder.
    pub root: PathBuf,
    /// Project name from `fita.yaml`.
    pub name: String,
    /// Domains, sorted by name.
    pub domains: Vec<Domain>,
    /// Sources, sorted by name.
    pub sources: Vec<Source>,
    /// Matching and survivorship rules, at most one set per domain.
    pub rules: Vec<RuleSet>,
    /// Manual decisions, at most one set per domain. They win over every
    /// rule on the next run.
    pub decisions: Vec<DecisionSet>,
    /// Packs listed in `fita.yaml`. Without a `packs` key, the one pack
    /// bundled with `fita-pack`, with a warning.
    pub packs: Vec<PackConfig>,
    /// The countries of the packs, to read the country of each record.
    pub countries: crate::Countries,
    /// Things that are valid but ignored for now, such as rule functions that
    /// are not supported yet.
    pub warnings: Vec<Issue>,
    /// Hash of the project files, such as `sha256:3f…`, to tell which
    /// configuration a run used. See [`config_hash`](crate::config_hash).
    pub config_hash: String,
    /// Largest group of records sharing a rule's key that is compared pair
    /// by pair, from `max_block_size` in `fita.yaml`.
    pub max_block_size: usize,
}

impl Project {
    /// Returns the domain called `name`.
    pub fn domain(&self, name: &str) -> Option<&Domain> {
        self.domains.iter().find(|domain| domain.name == name)
    }

    /// Returns the sources of `domain`, sorted by name.
    pub fn sources_of(&self, domain: &str) -> Vec<&Source> {
        self.sources
            .iter()
            .filter(|source| source.domain == domain)
            .collect()
    }

    /// Returns the rule set of `domain`, if it has one.
    pub fn rules_of(&self, domain: &str) -> Option<&RuleSet> {
        self.rules.iter().find(|rules| rules.domain == domain)
    }

    /// Returns the manual decisions of `domain`, if it has any.
    pub fn decisions_of(&self, domain: &str) -> Option<&DecisionSet> {
        self.decisions
            .iter()
            .find(|decisions| decisions.domain == domain)
    }
}

/// A domain, such as customers or suppliers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Domain {
    /// Domain name.
    pub name: String,
    /// Prefix of the public ids of its golden records, such as `cus`.
    pub prefix: String,
    /// Attributes in the order they are declared.
    pub attributes: Vec<Attribute>,
    /// Attributes derived from them, such as `legal_name.core`, in the order
    /// of their parents. They exist because their parents do.
    pub derived: Vec<Attribute>,
}

impl Domain {
    /// The attribute whose value is the country of a record, if any.
    pub fn country_attribute(&self) -> Option<&Attribute> {
        self.attributes
            .iter()
            .find(|attribute| attribute.is_country)
    }

    /// Returns the attribute called `name`, declared or derived.
    pub fn attribute(&self, name: &str) -> Option<&Attribute> {
        self.all_attributes()
            .find(|attribute| attribute.name == name)
    }

    /// Whether `--mask-personal` masks `value` of `attribute`: the values
    /// of a `personal` attribute and of the attributes derived from one,
    /// except those that only say what kind of value it is, such as
    /// `phone.kind` or `email.is_free`.
    pub fn masks(&self, attribute: &str, value: &str) -> bool {
        let Some(found) = self.attribute(attribute) else {
            return false;
        };
        if found.derived_from.is_some()
            && (attribute.ends_with(".kind") || value == "true" || value == "false")
        {
            return false;
        }
        found.personal
            || found
                .derived_from
                .as_deref()
                .and_then(|parent| self.attribute(parent))
                .is_some_and(|parent| parent.personal)
    }

    /// The declared attributes, then the derived ones.
    pub fn all_attributes(&self) -> impl Iterator<Item = &Attribute> {
        self.attributes.iter().chain(&self.derived)
    }

    /// Returns the type of every attribute, keyed by attribute name.
    pub fn attribute_types(&self) -> BTreeMap<String, AttributeType> {
        self.attributes
            .iter()
            .map(|attribute| (attribute.name.clone(), attribute.attribute_type))
            .collect()
    }

    /// The attributes whose values rules compare with their case.
    pub fn case_sensitive(&self) -> CaseSensitive {
        CaseSensitive::new(
            self.attributes
                .iter()
                .filter(|attribute| attribute.case_sensitive)
                .map(|attribute| attribute.name.clone()),
        )
    }

    /// Returns what normalization expects of every attribute, keyed by name.
    pub fn attribute_specs(&self) -> BTreeMap<String, AttributeSpec> {
        self.attributes
            .iter()
            .map(|attribute| (attribute.name.clone(), attribute.spec()))
            .collect()
    }
}

/// An attribute of a domain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    /// Attribute name, chosen by the user.
    pub name: String,
    /// Type, which decides how values are normalized.
    pub attribute_type: AttributeType,
    /// Personal data that must never appear in logs.
    pub personal: bool,
    /// Kinds its values must be, such as `cif`. Empty accepts any kind.
    pub kinds: Vec<String>,
    /// Whether rules compare its values with their case, so `Madrid` and
    /// `MADRID` differ. Set in the domain, or else by the project.
    pub case_sensitive: bool,
    /// Width a `code` value of only digits is padded to with zeros on the
    /// left, to restore the zeros a spreadsheet dropped (`8001` -> `08001`).
    pub pad: Option<usize>,
    /// Whether its value is the country of the record (`role: country`, or
    /// a `code` attribute named `country`).
    pub is_country: bool,
    /// For a derived attribute such as `legal_name.core`, the attribute it
    /// derives from. `None` for the attributes a domain declares.
    pub derived_from: Option<String>,
}

impl Attribute {
    /// `value` padded with zeros on the left to [`Attribute::pad`], if it
    /// has only digits and is shorter; otherwise `None`.
    pub fn padded(&self, value: &str) -> Option<String> {
        let width = self.pad?;
        let digits = value.trim();
        (!digits.is_empty() && digits.len() < width && digits.bytes().all(|b| b.is_ascii_digit()))
            .then(|| format!("{digits:0>width$}"))
    }

    /// What normalization expects of this attribute.
    pub fn spec(&self) -> AttributeSpec {
        AttributeSpec {
            attribute_type: self.attribute_type,
            kinds: self.kinds.clone(),
        }
    }
}

/// A source of records for one domain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// Source name.
    pub name: String,
    /// The file it was read from, relative to the project, such as
    /// `sources/crm.yaml`.
    pub file: PathBuf,
    /// Domain its records belong to.
    pub domain: String,
    /// How to read it.
    pub connector: Connector,
    /// Column with the id of each record in the source.
    pub key: String,
    /// Optional column with the last modification time of each record.
    pub modified_at: Option<String>,
    /// Where each attribute comes from, keyed by attribute name.
    pub mapping: BTreeMap<String, Mapping>,
    /// Pack whose country the records come from: its home pack for every
    /// attribute type it extends, instead of the project's. Values that say
    /// their country still go to the pack that claims them.
    pub pack: Option<String>,
}

/// How to read a source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Connector {
    /// A delimited text file (CSV, TSV) with a header row.
    Csv {
        /// File path, already resolved against the project folder.
        path: PathBuf,
        /// Field separator byte. `None` detects it.
        separator: Option<u8>,
        /// Encoding by its WHATWG name. `None` detects it.
        encoding: Option<String>,
        /// Row of the column names, from 1.
        header_row: u64,
        /// Quote character. `None` means `"`.
        quote: Option<u8>,
    },
    /// A spreadsheet: `.xlsx`, `.xlsm`, `.xls` or `.ods`.
    Xlsx {
        /// File path, already resolved against the project folder.
        path: PathBuf,
        /// The sheet. `None` reads the first sheet with data.
        sheet: Option<Sheet>,
        /// Row of the column names, from 1. `None` takes the first row with
        /// two or more values.
        header_row: Option<u64>,
        /// Cells to read, such as `A3:K2000`.
        range: Option<String>,
    },
    /// A PostgreSQL table or query, read only.
    Postgres {
        /// Connection URL as written, with its `${VAR}` references, which
        /// are expanded when the source is read.
        url: String,
        /// What to read.
        select: DbSelect,
        /// Rows fetched at a time.
        fetch_size: u32,
        /// Longest a statement may run.
        statement_timeout: std::time::Duration,
    },
}

/// Rows a PostgreSQL source fetches at a time when it does not say.
pub const DEFAULT_FETCH_SIZE: u32 = 5_000;
/// Longest a PostgreSQL statement may run when the source does not say.
pub const DEFAULT_STATEMENT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(300);

/// Where the value of an attribute comes from in a source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mapping {
    /// One column.
    Column(String),
    /// Several columns joined with `separator`, skipping the empty ones.
    Concat {
        /// The columns, in order.
        columns: Vec<String>,
        /// What goes between two values.
        separator: String,
    },
}

impl Mapping {
    /// The columns it reads.
    pub fn columns(&self) -> Vec<&str> {
        match self {
            Mapping::Column(column) => vec![column.as_str()],
            Mapping::Concat { columns, .. } => columns.iter().map(String::as_str).collect(),
        }
    }
}

/// The `key` that numbers the rows of a source (1, 2, …) instead of naming
/// a column.
pub const ROW_KEY: &str = "_row";

/// What a database source reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DbSelect {
    /// A table, as `schema.table` or `table`.
    Table(String),
    /// A query that starts with `select` or `with`.
    Query(String),
}

/// A sheet of a workbook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sheet {
    /// By name, exactly as in the workbook.
    Name(String),
    /// By position, from 1.
    Index(u64),
}

/// Matching and survivorship rules of a domain.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleSet {
    /// Domain the rules apply to.
    pub domain: String,
    /// Version number written by the user, if any.
    pub version: Option<u64>,
    /// Supported match rules, in the order they are declared.
    pub rules: Vec<MatchRule>,
    /// Supported survivorship strategies per attribute, in order.
    pub survivorship: BTreeMap<String, Vec<Strategy>>,
}

/// What a rule does with two records when its conditions hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RuleAction {
    /// Put the two records in the same golden record (`action: merge`, the
    /// default).
    #[default]
    Merge,
    /// Send the two records to the review queue instead of deciding them
    /// (`action: review`). A person accepts or rejects the pair, and that
    /// decision is applied on the next run, ahead of every rule.
    Review,
    /// Never put the two records in the same golden record, whatever other
    /// rules say and even through other records (`action: never_merge`).
    NeverMerge,
}

impl RuleAction {
    /// The word this action is written with in `action:`, used to talk
    /// about a rule without repeating "merge" for `review` too.
    pub fn word(self) -> &'static str {
        match self {
            RuleAction::Merge => "merge",
            RuleAction::Review => "review",
            RuleAction::NeverMerge => "never_merge",
        }
    }
}

/// What a `never_merge` rule does with a pair a merge rule matched and it
/// kept apart: the rules disagree, and the `never_merge` rule wins either
/// way until a person decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OnConflict {
    /// Send the pair to the review queue and warn (`on_conflict: review`,
    /// the default).
    #[default]
    Review,
    /// Keep the pair apart without asking anyone (`on_conflict:
    /// keep_apart`), for rules that state a fact, such as two valid and
    /// different tax ids. It also keeps pairs a `review` rule matched out of
    /// the queue, and wins over a `review` rule that disagrees with it.
    KeepApart,
}

/// A match rule: when every condition of its `when` holds for two records,
/// its action applies to them.
///
/// Until blocking is supported, the matcher finds the pairs to compare with
/// the `equal`, `prefix` and `suffix` conditions of merge and review rules,
/// so they need at least one; rules without one are skipped with a warning
/// when loading.
#[derive(Debug, Clone, PartialEq)]
pub struct MatchRule {
    /// Rule name.
    pub name: String,
    /// The conditions of `when`, all of which must hold, as parsed by
    /// `fita-expr`.
    pub condition: Expr,
    /// Confidence between 0 and 1. Merges with a higher confidence are made
    /// first.
    pub confidence: f64,
    /// What the rule does.
    pub action: RuleAction,
    /// For a `never_merge` rule, what happens when a merge rule disagrees
    /// with it. Other rules keep the default, which they never use.
    pub on_conflict: OnConflict,
    /// The attributes the rule compares with their case; the others are
    /// compared without.
    pub case_sensitive: CaseSensitive,
}

impl MatchRule {
    /// Attributes that must be equal, in the order they are written.
    pub fn attributes(&self) -> Vec<&str> {
        self.condition.equal_attributes()
    }

    /// Values both records must share, from `equal`, `prefix` and `suffix`:
    /// the matcher finds the pairs to compare with them.
    pub fn keys(&self) -> Vec<Key<'_>> {
        self.condition.keys()
    }

    /// Tells whether the conditions of this rule hold for `left` and `right`.
    pub fn matches(&self, left: &dyn RecordView, right: &dyn RecordView) -> bool {
        self.condition
            .evaluate_with(left, right, &self.case_sensitive)
    }
}
