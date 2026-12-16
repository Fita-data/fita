//! The charts of the report as inline SVG, written by hand: a bar chart
//! and the overlap matrix. Each has a `<title>` and a `<desc>`, and the
//! page shows the same numbers in a table below.

use std::fmt::Write;

/// Escapes `text` for XML and HTML.
pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// Horizontal bars, one per `(label, value)`, scaled to the largest.
pub(crate) fn bars(id: &str, title: &str, desc: &str, rows: &[(String, u64)]) -> String {
    const ROW: u32 = 24;
    const LABEL: u32 = 90;
    const WIDTH: u32 = 420;
    let bar_width = WIDTH - LABEL - 60;
    let height = ROW * rows.len().max(1) as u32 + 8;
    let max = rows
        .iter()
        .map(|(_, value)| *value)
        .max()
        .unwrap_or(0)
        .max(1);
    let mut svg = String::new();
    let _ = write!(
        svg,
        r#"<svg role="img" aria-labelledby="{id}-t {id}-d" viewBox="0 0 {WIDTH} {height}" width="100%" style="max-width:{WIDTH}px"><title id="{id}-t">{}</title><desc id="{id}-d">{}</desc>"#,
        escape(title),
        escape(desc)
    );
    for (index, (label, value)) in rows.iter().enumerate() {
        let y = index as u32 * ROW + 4;
        let width = ((*value as f64 / max as f64) * f64::from(bar_width)).round() as u32;
        let _ = write!(
            svg,
            r#"<text x="{}" y="{}" text-anchor="end">{}</text><rect x="{LABEL}" y="{y}" width="{bar_width}" height="16" fill="var(--grid)"/><rect x="{LABEL}" y="{y}" width="{}" height="16" fill="var(--brand)"/><text x="{}" y="{}">{value}</text>"#,
            LABEL - 8,
            y + 12,
            escape(label),
            width.max(1),
            LABEL + bar_width + 6,
            y + 12,
        );
    }
    svg.push_str("</svg>");
    svg
}

/// The overlap matrix: a square per pair of sources, darker for more
/// golden records, with the number written in it.
pub(crate) fn matrix(
    id: &str,
    title: &str,
    desc: &str,
    sources: &[String],
    cells: &[Vec<u64>],
) -> String {
    const CELL: u32 = 56;
    const LABEL: u32 = 100;
    let size = sources.len() as u32;
    let width = LABEL + CELL * size.max(1) + 8;
    let height = 28 + CELL * size.max(1) + 8;
    let max = cells.iter().flatten().copied().max().unwrap_or(0).max(1);
    let mut svg = String::new();
    let _ = write!(
        svg,
        r#"<svg role="img" aria-labelledby="{id}-t {id}-d" viewBox="0 0 {width} {height}" width="100%" style="max-width:{width}px"><title id="{id}-t">{}</title><desc id="{id}-d">{}</desc>"#,
        escape(title),
        escape(desc)
    );
    for (column, source) in sources.iter().enumerate() {
        let _ = write!(
            svg,
            r#"<text x="{}" y="18" text-anchor="middle">{}</text>"#,
            LABEL + column as u32 * CELL + CELL / 2,
            escape(&short(source))
        );
    }
    for (row, source) in sources.iter().enumerate() {
        let y = 28 + row as u32 * CELL;
        let _ = write!(
            svg,
            r#"<text x="{}" y="{}" text-anchor="end">{}</text>"#,
            LABEL - 8,
            y + CELL / 2 + 4,
            escape(&short(source))
        );
        for (column, value) in cells.get(row).into_iter().flatten().enumerate() {
            let x = LABEL + column as u32 * CELL;
            let share = *value as f64 / max as f64;
            // Light cells get dark ink and dark ones light ink, so the
            // number always has contrast.
            let (fill, ink) = if share > 0.5 {
                ("var(--brand)", "var(--on-brand)")
            } else if *value > 0 {
                ("var(--band-muted)", "var(--ink)")
            } else {
                ("var(--grid)", "var(--ink)")
            };
            let _ = write!(
                svg,
                r#"<rect x="{x}" y="{y}" width="{}" height="{}" fill="{fill}"/><text x="{}" y="{}" text-anchor="middle" style="fill:{ink}">{value}</text>"#,
                CELL - 4,
                CELL - 4,
                x + (CELL - 4) / 2,
                y + (CELL - 4) / 2 + 4,
            );
        }
    }
    svg.push_str("</svg>");
    svg
}

/// A source name cut to fit under a column.
fn short(name: &str) -> String {
    if name.chars().count() <= 12 {
        name.to_string()
    } else {
        let cut: String = name.chars().take(11).collect();
        format!("{cut}…")
    }
}
