//! File formats exactly as written by users, before validation.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::de::IgnoredAny;
use serde::Deserialize;
use serde_saphyr::Spanned;

/// The settings of a Fita project, `fita.yaml`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(title = "Fita project settings (fita.yaml)")]
pub(crate) struct RawSettings {
    /// Name of the project.
    pub name: String,
    /// Country packs the project uses, each written `name@version`, such as
    /// `es@0.1`.
    pub packs: Option<Vec<String>>,
    /// Whether rules compare values with their case, for every attribute
    /// that does not say otherwise. Missing means no.
    #[serde(default)]
    pub case_sensitive: bool,
    /// Largest group of records sharing the key of a rule that is compared
    /// pair by pair; larger groups are reported and left out. Missing means
    /// 5000.
    #[serde(default)]
    pub max_block_size: Option<u32>,
    /// Not used in fita 0.1: accepted with a warning.
    #[schemars(with = "Option<serde_json::Value>")]
    pub working_store: Option<IgnoredAny>,
}

/// A domain, such as customers or suppliers: `domains/<name>.yaml`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(title = "Fita domain (domains/*.yaml)")]
pub(crate) struct RawDomain {
    /// Name of the domain, used in commands such as `fita run customers`.
    pub name: String,
    /// Prefix of the golden record ids, such as `cus` for `cus_00001`.
    pub prefix: String,
    /// The attributes of a golden record.
    pub attributes: Vec<RawAttribute>,
}

/// One attribute of a domain.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Attribute")]
pub(crate) struct RawAttribute {
    /// Name of the attribute, used in mappings and rules.
    pub name: String,
    /// Type of the values: tax_id, company_name, person_name, address,
    /// phone, email, iban, bic, amount, date, code or text.
    #[serde(rename = "type")]
    pub attribute_type: String,
    /// Whether the values are personal data, kept out of logs and messages.
    #[serde(default)]
    pub personal: bool,
    /// Kinds the values must be, as the pack validator reports them.
    #[serde(default)]
    pub kinds: Vec<String>,
    /// Whether rules compare its values with their case, instead of the
    /// project's choice.
    pub case_sensitive: Option<bool>,
    /// Only for `code`: pads values of only digits with zeros on the left
    /// to this width, such as 5 for Spanish postcodes a spreadsheet saved
    /// as numbers.
    #[schemars(range(min = 1, max = 64))]
    pub pad: Option<u8>,
    /// What the attribute means to fita. `country`: its value is the
    /// country of the record, which picks the pack that normalizes it. A
    /// `code` attribute named `country` has this role without saying so.
    pub role: Option<RawRole>,
}

/// What an attribute means to fita.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "Role")]
pub(crate) enum RawRole {
    /// The country of the record.
    Country,
}

/// A source of records: `sources/<name>.yaml`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(title = "Fita source (sources/*.yaml)")]
pub(crate) struct RawSource {
    /// Name of the source, part of every record id, such as `crm/C-12`.
    pub name: String,
    /// Domain the records belong to.
    pub domain: String,
    /// Where and how to read the records.
    pub connector: RawConnector,
    /// Column with the id of each record in the source, or `_row` to number
    /// the rows (1, 2, …).
    pub key: String,
    /// Column with the date each record last changed, for `most_recent`.
    pub modified_at: Option<String>,
    /// Attribute of the domain -> column of the source, or columns to join
    /// such as `{ concat: [street_type, street, number], separator: " " }`.
    pub mapping: BTreeMap<String, RawMapping>,
    /// Pack whose country the records come from.
    #[serde(default)]
    pub pack: Option<String>,
    /// Not used in fita 0.1: accepted with a warning.
    #[schemars(with = "Option<serde_json::Value>")]
    pub schedule: Option<IgnoredAny>,
}

/// Where and how to read the records of a source.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Connector")]
pub(crate) struct RawConnector {
    /// Kind of source: `csv`, `xlsx` or `postgres`.
    #[serde(rename = "type")]
    pub kind: String,
    /// File to read, relative to the project folder.
    pub path: Option<String>,
    /// Sheet of an `xlsx` workbook: its name, or its position from 1. The
    /// first sheet with data when left out.
    pub sheet: Option<RawSheet>,
    /// Cells of an `xlsx` sheet to read, such as `A3:K2000`.
    pub range: Option<String>,
    /// Character between the fields of a CSV file, such as `;`. Detected
    /// when left out.
    pub separator: Option<String>,
    /// Text encoding of a CSV file, such as `windows-1252`. Detected when
    /// left out.
    pub encoding: Option<String>,
    /// Row with the column names, from 1. For a CSV file, 1 when left out;
    /// for a workbook, the first row with two or more values.
    pub header_row: Option<u64>,
    /// Quote character of a CSV file. `"` when left out.
    pub quote: Option<String>,
    /// PostgreSQL connection URL. Its password, if any, must be an
    /// environment variable: `postgres://reader:${FITA_ERP_PASSWORD}@host/db`
    /// or the whole URL as `${FITA_ERP_URL}`.
    pub url: Option<String>,
    /// PostgreSQL table to read, as `schema.table` or `table` (in `public`).
    pub table: Option<String>,
    /// PostgreSQL query to read instead of a table. Starts with `select` or
    /// `with`.
    pub query: Option<String>,
    /// PostgreSQL rows fetched at a time. 5000 when left out.
    #[schemars(range(min = 1))]
    pub fetch_size: Option<u32>,
    /// Longest a PostgreSQL statement may run, such as `300s` or `10m`.
    /// `300s` when left out.
    pub statement_timeout: Option<String>,
}

/// Where an attribute comes from. Deserialized by hand, so a mistake in a
/// `concat` says which key is wrong instead of matching no variant.
#[derive(Debug, JsonSchema)]
#[serde(untagged)]
#[schemars(rename = "Mapping")]
pub(crate) enum RawMapping {
    /// One column.
    Column(String),
    /// Several columns joined, skipping the empty ones.
    Concat(RawConcat),
}

impl<'de> Deserialize<'de> for RawMapping {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;

        impl<'de> serde::de::Visitor<'de> for Visitor {
            type Value = RawMapping;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a column name or { concat: [columns], separator: \" \" }")
            }

            fn visit_str<E: serde::de::Error>(self, column: &str) -> Result<RawMapping, E> {
                Ok(RawMapping::Column(column.to_string()))
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                map: A,
            ) -> Result<RawMapping, A::Error> {
                RawConcat::deserialize(serde::de::value::MapAccessDeserializer::new(map))
                    .map(RawMapping::Concat)
            }
        }

        deserializer.deserialize_any(Visitor)
    }
}

/// Columns joined into one value.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Concat")]
pub(crate) struct RawConcat {
    /// The columns, in order.
    pub concat: Vec<String>,
    /// What goes between two values. A space when left out.
    pub separator: Option<String>,
}

/// A sheet by position or by name.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
#[schemars(rename = "Sheet")]
pub(crate) enum RawSheet {
    /// Position of the sheet, from 1.
    Index(u64),
    /// Name of the sheet, exactly as in the workbook.
    Name(String),
}

/// The matching rules and survivorship of a domain: `rules/<domain>.yaml`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(title = "Fita rules (rules/*.yaml)")]
pub(crate) struct RawRules {
    /// Domain the rules are for.
    pub domain: String,
    /// Version of the rules, for your own tracking.
    pub version: Option<u64>,
    /// Rules in order: the first rule that matches a pair decides.
    // Each rule keeps its place, to point whole-rule messages at it.
    #[serde(default)]
    #[schemars(with = "Vec<RawRule>")]
    pub rules: Vec<Spanned<RawRule>>,
    /// Attribute -> strategies to choose its value, tried in order, such as
    /// `[source(billing, crm), most_recent]`. Strategies are
    /// `source(a, b, ...)`, `most_recent`, `most_frequent`, `valid`,
    /// `longest` and `first_non_empty`, also the last resort.
    #[serde(default)]
    #[schemars(with = "BTreeMap<String, Vec<EntrySchema>>")]
    pub survivorship: BTreeMap<String, Vec<Spanned<RawEntry>>>,
    /// Not used in fita 0.1: accepted with a warning.
    #[schemars(with = "Option<serde_json::Value>")]
    pub blocking: Option<IgnoredAny>,
    /// Not used in fita 0.1: accepted with a warning.
    #[schemars(with = "Option<serde_json::Value>")]
    pub model: Option<IgnoredAny>,
}

/// One matching rule.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Rule")]
pub(crate) struct RawRule {
    /// Name of the rule, shown in every link it makes.
    pub name: String,
    /// Conditions that must all hold, such as `[equal(tax_id), valid(tax_id)]`.
    #[schemars(with = "Vec<EntrySchema>")]
    pub when: Vec<Spanned<RawEntry>>,
    /// Confidence of a link made by the rule, from 0 to 1.
    pub confidence: Option<f64>,
    /// `merge` (the default), `review` or `never_merge`.
    pub action: Option<String>,
    /// What a `never_merge` rule does when a merge rule disagrees with it:
    /// `review` or `keep_apart`.
    pub on_conflict: Option<String>,
}

/// Manual decisions on pairs of records: `decisions/<domain>.yaml`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(title = "Fita decisions (decisions/*.yaml)")]
pub(crate) struct RawDecisions {
    /// Domain the decisions are for.
    pub domain: String,
    /// The decisions. They win over every rule.
    // Each decision keeps its place, to point errors at it.
    #[serde(default)]
    #[schemars(with = "Vec<RawDecision>")]
    pub decisions: Vec<Spanned<RawDecision>>,
}

/// One decision on a pair of records.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Decision")]
pub(crate) struct RawDecision {
    /// A record, written `source/id`, such as `crm/C-4`.
    pub left: String,
    /// The other record.
    pub right: String,
    /// `accept` or `reject`.
    pub verdict: String,
    /// The rule that sent the pair to review, if any.
    pub rule: Option<String>,
    /// When it was decided, in RFC 3339, such as `2026-03-05T12:00:00Z`.
    pub at: Option<String>,
    /// Why, in the words of the person who decided.
    pub note: Option<String>,
    /// Who decided, such as `Ana Ejemplo`.
    pub by: Option<String>,
}

/// One entry of a `when` list or of a survivorship list. Lists keep each
/// entry's place in the file (`Spanned`), for error positions and to rebuild
/// calls YAML split at their commas. The place is kept around the whole enum
/// because serde loses it inside the variants of an untagged enum.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub(crate) enum RawEntry {
    /// A text such as `equal(tax_id)` or `most_recent`.
    Text(String),
    /// An `any: [...]` block. Not supported yet, so its content is not kept.
    Any {
        #[allow(dead_code)]
        any: IgnoredAny,
    },
    /// A number, a boolean or null, which YAML reads from plain words such
    /// as `08001` or `true`. An error, unless it is a piece of a call that
    /// YAML split at its commas; then it is read back from the file.
    Scalar(Scalar),
    /// Anything else, such as a list or a map. Always an error.
    Other(IgnoredAny),
}

/// A condition of a rule or a survivorship strategy.
// A text, or a number or boolean that is a piece of a call YAML split at its
// commas, or an `any:` block (not supported in 0.1).
#[derive(JsonSchema)]
#[serde(untagged)]
#[schemars(rename = "Entry")]
#[allow(dead_code)]
pub(crate) enum EntrySchema {
    /// A condition or strategy, such as `equal(tax_id)` or `most_recent`.
    Text(String),
    /// A piece of a call, such as `08001` in `in_list(cp, 08001, 08002)`.
    Number(f64),
    /// A piece of a call read as a boolean.
    Boolean(bool),
    /// Not supported in 0.1.
    Any {
        /// Conditions of which one must hold.
        any: Vec<serde_json::Value>,
    },
}

/// Marks a YAML value that is a number, a boolean or null, without keeping
/// it: what the user wrote is read from the file instead, as YAML may have
/// changed it (`08001` becomes 8001).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Scalar;

impl<'de> Deserialize<'de> for Scalar {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(ScalarVisitor)
    }
}

struct ScalarVisitor;

impl serde::de::Visitor<'_> for ScalarVisitor {
    type Value = Scalar;

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("a number, a boolean or null")
    }

    fn visit_bool<E>(self, _: bool) -> Result<Scalar, E> {
        Ok(Scalar)
    }

    fn visit_i64<E>(self, _: i64) -> Result<Scalar, E> {
        Ok(Scalar)
    }

    fn visit_u64<E>(self, _: u64) -> Result<Scalar, E> {
        Ok(Scalar)
    }

    fn visit_i128<E>(self, _: i128) -> Result<Scalar, E> {
        Ok(Scalar)
    }

    fn visit_u128<E>(self, _: u128) -> Result<Scalar, E> {
        Ok(Scalar)
    }

    fn visit_f64<E>(self, _: f64) -> Result<Scalar, E> {
        Ok(Scalar)
    }

    fn visit_unit<E>(self) -> Result<Scalar, E> {
        Ok(Scalar)
    }

    fn visit_none<E>(self) -> Result<Scalar, E> {
        Ok(Scalar)
    }
}
