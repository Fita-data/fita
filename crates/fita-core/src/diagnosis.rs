//! The diagnosis of a domain, as `fita diagnose` reports it: plain data
//! that the engine fills and the report and `--output json` show.

use jiff::Timestamp;
use serde::Serialize;

/// How much a finding matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Data that is wrong or mixed up, to look at first.
    Critical,
    /// Something to check or decide.
    Warning,
    /// Worth knowing.
    Info,
}

/// One finding of a diagnosis.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Finding {
    /// Stable code, such as `D_SHARED_IDENTIFIER`.
    pub code: &'static str,
    /// How much it matters.
    pub severity: Severity,
    /// What it is, in a short English sentence.
    pub title: String,
    /// How many there are, in the unit of the finding (records, golden
    /// records, pairs or identifiers).
    pub count: u64,
    /// Source records it touches.
    pub affected_records: u64,
    /// The largest or first cases, at most `top`.
    pub examples: Vec<Example>,
}

/// One case of a finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Example {
    /// What it is about: a golden record id, a value, a rule.
    pub subject: String,
    /// What is wrong with it.
    pub detail: String,
    /// The source records involved, as `source/id`.
    pub records: Vec<String>,
}

/// The numbers at the top of the report.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Summary {
    /// Source records read.
    pub records: u64,
    /// Golden records: the distinct entities.
    pub golden_records: u64,
    /// Share of records that are duplicates, `1 − golden / records`, from
    /// 0 to 100.
    pub duplication_pct: f64,
    /// Findings of `critical` severity.
    pub critical: u64,
    /// Findings of `warning` severity.
    pub warnings: u64,
    /// Records that share a bank account with a record of another valid
    /// tax id.
    pub shared_bank_account: u64,
}

/// How the sources overlap.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Overlap {
    /// The sources, in the order of the matrix.
    pub sources: Vec<String>,
    /// Golden records with records of both sources; on the diagonal, the
    /// golden records with records of that source.
    pub matrix: Vec<Vec<u64>>,
    /// Golden records by how many sources they have records in: index 0
    /// is one source.
    pub by_source_count: Vec<u64>,
}

/// How many golden records have a number of members.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SizeCount {
    /// Members.
    pub members: u64,
    /// Golden records with that many.
    pub golden_records: u64,
}

/// The values of one attribute in one source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AttributeQuality {
    /// The source.
    pub source: String,
    /// The attribute.
    pub attribute: String,
    /// Records of the source.
    pub records: u64,
    /// Records without a value.
    pub empty: u64,
    /// Records whose value a pack validated without warnings.
    pub valid: u64,
    /// Whether a pack checks the attribute at all; without it `valid`
    /// means nothing.
    pub checked: bool,
    /// Whether a rule uses the attribute.
    pub in_rules: bool,
}

/// The diagnosis of a domain.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Diagnosis {
    /// Project name.
    pub project: String,
    /// Domain.
    pub domain: String,
    /// Number of the run diagnosed.
    pub run: u64,
    /// When it ran.
    pub ran_at: Option<Timestamp>,
    /// The sources of the domain.
    pub sources: Vec<String>,
    /// Whether the rules changed since the run.
    pub rules_changed: bool,
    /// Whether personal values are masked.
    pub masked: bool,
    /// The numbers at the top.
    pub summary: Summary,
    /// The summary in one English sentence, to paste in a chat.
    pub headline: String,
    /// The findings, the most severe first.
    pub findings: Vec<Finding>,
    /// How the sources overlap.
    pub overlap: Overlap,
    /// Golden records by number of members.
    pub sizes: Vec<SizeCount>,
    /// Empty and valid values by source and attribute.
    pub quality: Vec<AttributeQuality>,
}

impl Diagnosis {
    /// The finding with `code`, if there is one.
    pub fn finding(&self, code: &str) -> Option<&Finding> {
        self.findings.iter().find(|finding| finding.code == code)
    }

    /// Records that share a bank account with a record of another valid
    /// tax id, and the same for any identifier.
    pub fn shared(&self) -> (u64, u64) {
        let any = self
            .finding("D_SHARED_IDENTIFIER")
            .map_or(0, |finding| finding.affected_records);
        (self.summary.shared_bank_account, any)
    }
}

/// The summary in one sentence, such as «Your 3 sources hold 12,480
/// records for 9,102 distinct customers: 27 % are duplicates. 14 records
/// share a bank account with a different company.»
pub fn headline(diagnosis: &Diagnosis) -> String {
    let summary = &diagnosis.summary;
    let mut text = format!(
        "Your {} {} {} {} {} for {} distinct {}: {} % are duplicates.",
        diagnosis.sources.len(),
        plural(diagnosis.sources.len() as u64, "source", "sources"),
        if diagnosis.sources.len() == 1 {
            "holds"
        } else {
            "hold"
        },
        thousands(summary.records, ','),
        plural(summary.records, "record", "records"),
        thousands(summary.golden_records, ','),
        diagnosis.domain,
        summary.duplication_pct.round(),
    );
    let (bank, any) = diagnosis.shared();
    if bank > 0 {
        text.push_str(&format!(
            " {} {} a bank account with a different company.",
            thousands(bank, ','),
            plural(bank, "record shares", "records share")
        ));
    } else if any > 0 {
        text.push_str(&format!(
            " {} {} a phone, email or bank account with a different company.",
            thousands(any, ','),
            plural(any, "record shares", "records share")
        ));
    }
    text
}

/// `one` for 1 and `many` for any other number.
pub fn plural<'a>(count: u64, one: &'a str, many: &'a str) -> &'a str {
    if count == 1 {
        one
    } else {
        many
    }
}

/// `number` with `separator` between thousands, such as `12,480`.
pub fn thousands(number: u64, separator: char) -> String {
    let digits = number.to_string();
    let mut text = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(separator);
        }
        text.push(digit);
    }
    text
}
