//! The report of `fita diagnose`: a [`Diagnosis`] as one HTML file, with
//! its styles, charts and font inside, that opens without a server or
//! internet and reads without JavaScript.

mod i18n;
mod svg;

use askama::Template;
use fita_core::diagnosis::{Diagnosis, Severity};
use jiff::Timestamp;

pub use i18n::{headline, Lang};

/// Largest report, in bytes. A larger one loses examples until it fits.
pub const MAX_BYTES: usize = 2 * 1024 * 1024;

/// The design tokens of the brand, as CSS variables.
const TOKENS: &str = include_str!("../assets/tokens.css");
/// The styles of the report.
const STYLES: &str = include_str!("../assets/report.css");
/// Sora, latin subset, weights 400 to 600, under the SIL Open Font
/// License 1.1 (`assets/OFL.txt`).
const FONT: &[u8] = include_bytes!("../assets/sora-latin.woff2");
/// Hides values on screen, sorts tables and opens every example list. The
/// report reads the same without it.
const SCRIPT: &str = include_str!("../assets/report.js");

/// Why a report could not be made.
#[derive(Debug, thiserror::Error)]
pub enum ReportError {
    /// The template failed.
    #[error("cannot render the report: {0}")]
    Render(String),
}

/// How to render.
#[derive(Debug, Clone)]
pub struct RenderOptions {
    /// Language of the page.
    pub lang: Lang,
    /// When the report is made, for the footer.
    pub generated_at: Timestamp,
    /// Version of fita, for the footer.
    pub version: String,
}

/// `diagnosis` as an HTML page. When the page would pass [`MAX_BYTES`],
/// examples are dropped from the end of each finding until it fits.
pub fn render(diagnosis: &Diagnosis, options: &RenderOptions) -> Result<String, ReportError> {
    let mut html = page(diagnosis, options)?;
    let mut trimmed = diagnosis.clone();
    while html.len() > MAX_BYTES {
        let most = trimmed
            .findings
            .iter()
            .map(|finding| finding.examples.len())
            .max()
            .unwrap_or(0);
        if most == 0 {
            break;
        }
        for finding in &mut trimmed.findings {
            finding.examples.truncate((most / 2).max(1).min(most - 1));
        }
        html = page(&trimmed, options)?;
    }
    Ok(html)
}

fn page(diagnosis: &Diagnosis, options: &RenderOptions) -> Result<String, ReportError> {
    let lang = options.lang;
    let t = lang.texts();
    let summary = &diagnosis.summary;
    let figures = vec![
        Figure {
            label: t.records,
            value: lang.number(summary.records),
        },
        Figure {
            label: t.golden,
            value: lang.number(summary.golden_records),
        },
        Figure {
            label: t.duplication,
            value: format!("{} %", summary.duplication_pct.round()),
        },
        Figure {
            label: t.critical,
            value: lang.number(summary.critical),
        },
    ];
    let cards = diagnosis
        .findings
        .iter()
        .map(|finding| Card {
            class: match finding.severity {
                Severity::Critical => "critical",
                Severity::Warning => "warning",
                Severity::Info => "info",
            },
            icon: match finding.severity {
                Severity::Critical => "▲",
                Severity::Warning => "◆",
                Severity::Info => "●",
            },
            label: i18n::severity(lang, finding.severity),
            code: finding.code.to_string(),
            title: i18n::title(lang, finding.code, &finding.title),
            count: lang.number(finding.count),
            affected: format!(
                "{} {}",
                lang.number(finding.affected_records),
                if finding.affected_records == 1 {
                    t.affected_one
                } else {
                    t.affected
                }
            ),
            examples: finding
                .examples
                .iter()
                .map(|example| Row {
                    subject: example.subject.clone(),
                    detail: example.detail.clone(),
                    records: example.records.join(", "),
                })
                .collect(),
        })
        .collect();
    let overlap = &diagnosis.overlap;
    let overlap_svg = svg::matrix(
        "overlap",
        t.overlap,
        t.overlap_desc,
        &overlap.sources,
        &overlap.matrix,
    );
    let overlap_rows = overlap
        .sources
        .iter()
        .zip(&overlap.matrix)
        .map(|(source, row)| {
            (
                source.clone(),
                row.iter().map(|n| lang.number(*n)).collect(),
            )
        })
        .collect();
    let size_rows: Vec<(String, u64)> = diagnosis
        .sizes
        .iter()
        .map(|size| (size.members.to_string(), size.golden_records))
        .collect();
    let sizes_svg = svg::bars("sizes", t.sizes, t.sizes_desc, &size_rows);
    let quality = diagnosis
        .quality
        .iter()
        .map(|row| {
            let share = |part: u64| {
                if row.records == 0 {
                    0
                } else {
                    (part as f64 / row.records as f64 * 100.0).round() as u64
                }
            };
            Quality {
                source: row.source.clone(),
                attribute: row.attribute.clone(),
                records: lang.number(row.records),
                empty: share(row.empty),
                valid: row.checked.then(|| share(row.valid)),
                in_rules: row.in_rules,
            }
        })
        .collect();
    let date = options.generated_at.strftime("%Y-%m-%d").to_string();
    let ran_at = diagnosis
        .ran_at
        .map(|at| at.strftime("%Y-%m-%d %H:%M UTC").to_string())
        .unwrap_or_default();
    let example_id = diagnosis
        .findings
        .iter()
        .flat_map(|finding| &finding.examples)
        .find(|example| example.subject.contains('_') && finding_is_master(&example.subject))
        .map(|example| example.subject.clone());
    let page = Page {
        t,
        lang: lang.code(),
        css: format!(
            "{TOKENS}@font-face{{font-family:\"Sora\";font-style:normal;font-weight:400 600;font-display:swap;src:url(data:font/woff2;base64,{}) format(\"woff2\");}}\n{STYLES}",
            base64(FONT)
        ),
        script: SCRIPT,
        project: diagnosis.project.clone(),
        domain: diagnosis.domain.clone(),
        run: diagnosis.run,
        ran_at,
        sources: diagnosis.sources.join(", "),
        figures,
        headline: headline(diagnosis, lang),
        masked: diagnosis.masked,
        rules_changed: diagnosis.rules_changed,
        cards,
        overlap_svg,
        overlap_sources: overlap.sources.clone(),
        overlap_rows,
        sizes_svg,
        size_rows: size_rows
            .into_iter()
            .map(|(members, count)| (members, lang.number(count)))
            .collect(),
        quality,
        review: diagnosis.finding("D_PENDING_REVIEW").is_some(),
        explain: example_id,
        date,
        version: options.version.clone(),
    };
    page.render()
        .map_err(|error| ReportError::Render(error.to_string()))
}

/// Whether `subject` looks like a golden record id, such as `cus_00012`.
fn finding_is_master(subject: &str) -> bool {
    subject.rsplit_once('_').is_some_and(|(prefix, number)| {
        !prefix.is_empty() && number.len() >= 5 && number.chars().all(|c| c.is_ascii_digit())
    })
}

/// `bytes` in standard base64 with padding.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (index, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if index <= chunk.len() {
                out.push(char::from(ALPHABET[((n >> shift) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

struct Figure {
    label: &'static str,
    value: String,
}

struct Card {
    class: &'static str,
    icon: &'static str,
    label: &'static str,
    code: String,
    title: String,
    count: String,
    affected: String,
    examples: Vec<Row>,
}

struct Row {
    subject: String,
    detail: String,
    records: String,
}

struct Quality {
    source: String,
    attribute: String,
    records: String,
    empty: u64,
    valid: Option<u64>,
    in_rules: bool,
}

#[derive(Template)]
#[template(path = "report.html")]
struct Page {
    t: &'static i18n::Texts,
    lang: &'static str,
    css: String,
    script: &'static str,
    project: String,
    domain: String,
    run: u64,
    ran_at: String,
    sources: String,
    figures: Vec<Figure>,
    headline: String,
    masked: bool,
    rules_changed: bool,
    cards: Vec<Card>,
    overlap_svg: String,
    overlap_sources: Vec<String>,
    overlap_rows: Vec<(String, Vec<String>)>,
    sizes_svg: String,
    size_rows: Vec<(String, String)>,
    quality: Vec<Quality>,
    review: bool,
    explain: Option<String>,
    date: String,
    version: String,
}
