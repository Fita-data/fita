//! Paints a [`ReviewSession`] on a frame. It reads the session and never
//! changes it.

use fita_core::{mask_personal, Verdict};
use fita_engine::explain_text::condition_line;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};
use ratatui::Frame;

use crate::pair::{Golden, PairView};
use crate::session::{Mode, ReviewSession, State, Tone};

/// Smallest terminal the screen fits in.
pub const MIN_WIDTH: u16 = 80;
/// Smallest terminal the screen fits in.
pub const MIN_HEIGHT: u16 = 24;

/// Golden records from this size make a merge worth a second look.
const LARGE_MERGE: usize = 50;

const SAME: Style = Style::new().fg(Color::Green);
const DIFFERENT: Style = Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD);
const MUTED: Style = Style::new().fg(Color::DarkGray);
const WARNING: Style = Style::new().fg(Color::Yellow);
const BOLD: Style = Style::new().add_modifier(Modifier::BOLD);

/// Paints `session` on `frame`.
pub fn draw(frame: &mut Frame<'_>, session: &ReviewSession) {
    let area = frame.area();
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        let text = Paragraph::new("make the terminal at least 80×24")
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true });
        frame.render_widget(text, area);
        return;
    }
    let tally = session.tally();
    let (position, shown) = session.position();
    let counter = if shown == 0 {
        format!(" {} pending ", tally.pending)
    } else {
        format!(" {position} of {shown} · {} pending ", tally.pending)
    };
    let outer = Block::default()
        .borders(Borders::ALL)
        .title(format!(" fita · {} · review ", session.domain()))
        .title(Line::from(counter).alignment(Alignment::Right));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    let [body, status, keys] = Layout::vertical([
        Constraint::Min(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(inner);
    match session.current_pair() {
        Some(pair) => draw_pair(frame, body, session, pair),
        None if session.pairs().is_empty() => draw_nothing(frame, body, session.domain()),
        None => {
            let text = Paragraph::new(format!(
                "No pair matches the filter {:?}. Press / and Enter to clear it.",
                session.filter()
            ));
            frame.render_widget(text, body);
        }
    }
    frame.render_widget(status_line(session), status);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("[a]", BOLD),
            Span::raw(" same  "),
            Span::styled("[r]", BOLD),
            Span::raw(" different  "),
            Span::styled("[s]", BOLD),
            Span::raw(" skip  "),
            Span::styled("[n]", BOLD),
            Span::raw(" note  "),
            Span::styled("[u]", BOLD),
            Span::raw(" undo  "),
            Span::styled("[e]", BOLD),
            Span::raw(" explain  "),
            Span::styled("[?]", BOLD),
            Span::raw(" help  "),
            Span::styled("[q]", BOLD),
            Span::raw(" quit"),
        ])),
        keys,
    );

    match session.mode() {
        Mode::Help => popup(frame, area, " Keys ", help_lines()),
        Mode::Explain(lines) => popup(
            frame,
            area,
            " Explain · Esc to close ",
            lines.iter().map(|line| Line::raw(line.clone())).collect(),
        ),
        Mode::Blocked(reason) => popup(
            frame,
            area,
            " Cannot decide ",
            vec![
                Line::raw(reason.clone()),
                Line::raw(""),
                Line::styled(
                    "Nothing was written. Esc to go back; u undoes a decision of this session.",
                    MUTED,
                ),
            ],
        ),
        _ => {}
    }
}

fn draw_nothing(frame: &mut Frame<'_>, area: Rect, domain: &str) {
    let lines = vec![
        Line::raw(""),
        Line::styled("Nothing to review", BOLD),
        Line::raw(""),
        Line::raw(format!(
            "Every pair of the last run is decided. After changing rules or decisions, run: fita run {domain}"
        )),
    ];
    frame.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
        area,
    );
}

fn draw_pair(frame: &mut Frame<'_>, area: Rect, session: &ReviewSession, pair: &PairView) {
    let [header, records, why] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(3),
        Constraint::Length(4),
    ])
    .areas(area);

    let mut first = vec![
        Span::raw("Rule: "),
        Span::styled(pair.item.rule.clone(), BOLD),
        Span::raw(format!("   confidence {:.2}", pair.item.confidence)),
        Span::styled(format!("   {}", pair.id), MUTED),
    ];
    if let Some(index) = session.current() {
        if let State::Decided(verdict) = session.state(index) {
            let word = match verdict {
                Verdict::Accept => "   accepted",
                Verdict::Reject => "   rejected",
            };
            first.push(Span::styled(word, SAME.add_modifier(Modifier::BOLD)));
        }
    }
    let mut header_lines = vec![Line::from(first)];
    if let Some(rule) = &pair.item.never_merge {
        header_lines.push(Line::styled(
            format!("Kept apart by the never_merge rule {rule}: accepting overrides it"),
            WARNING,
        ));
    }
    frame.render_widget(
        Paragraph::new(header_lines).block(Block::default().borders(Borders::BOTTOM)),
        header,
    );

    let [left, right] =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(records);
    let width = pair
        .rows
        .iter()
        .map(|row| row.name.chars().count())
        .max()
        .unwrap_or(0);
    let (normalized, personal) = (session.normalized(), session.show_personal());
    let side = |left_side: bool| {
        let key = if left_side {
            pair.item.pair.left()
        } else {
            pair.item.pair.right()
        };
        let mut lines = vec![Line::styled(key.to_string(), BOLD)];
        for row in &pair.rows {
            let (l, r) = row.shown(normalized, personal);
            let value = if left_side { l } else { r };
            let style = match (&row.left, &row.right) {
                _ if value.is_none() => MUTED,
                _ if row.same() => SAME,
                (Some(_), Some(_)) => DIFFERENT,
                _ => Style::new(),
            };
            lines.push(Line::from(vec![
                Span::styled(format!("{:width$} ", row.name), MUTED),
                Span::styled(value.unwrap_or_else(|| "—".into()), style),
            ]));
        }
        Paragraph::new(lines).wrap(Wrap { trim: false })
    };
    frame.render_widget(
        side(true).block(Block::default().borders(Borders::RIGHT)),
        left,
    );
    frame.render_widget(side(false), right);

    let traces: Vec<String> = pair
        .why
        .iter()
        .map(|trace| {
            let mut trace = trace.clone();
            if !personal && pair.personal(&trace.attribute) {
                for side in [&mut trace.left, &mut trace.right] {
                    side.value = side.value.as_deref().map(mask_personal);
                }
            }
            condition_line(&trace)
        })
        .collect();
    let mut why_lines = vec![Line::from(vec![
        Span::styled("Why: ", BOLD),
        Span::raw(if traces.is_empty() {
            "the rule is no longer in the project".to_string()
        } else {
            traces.join(" · ")
        }),
    ])];
    why_lines.push(join_line(&pair.golden));
    frame.render_widget(
        Paragraph::new(why_lines)
            .wrap(Wrap { trim: true })
            .block(Block::default().borders(Borders::TOP | Borders::BOTTOM)),
        why,
    );
}

/// What accepting would join.
fn join_line(golden: &(Option<Golden>, Option<Golden>)) -> Line<'static> {
    let size = |golden: &Golden| {
        let word = if golden.records == 1 {
            "record"
        } else {
            "records"
        };
        format!("{} ({} {word})", golden.id, golden.records)
    };
    match golden {
        (Some(left), Some(right)) if left.id == right.id => Line::raw(format!(
            "Already in the same golden record {}: a decision tells the next run why",
            size(left)
        )),
        (Some(left), Some(right)) => {
            let mut spans = vec![Span::raw(format!(
                "Would join golden records {} and {}",
                size(left),
                size(right)
            ))];
            if left.records + right.records >= LARGE_MERGE {
                spans.push(Span::styled(
                    " · large merge",
                    WARNING.add_modifier(Modifier::BOLD),
                ));
            }
            Line::from(spans)
        }
        _ => Line::styled(
            "The golden records of the pair are not in the last run",
            MUTED,
        ),
    }
}

fn status_line(session: &ReviewSession) -> Paragraph<'static> {
    let line = match session.mode() {
        Mode::Note(text) => Line::from(vec![
            Span::styled("Note: ", BOLD),
            Span::raw(format!("{text}▏")),
            Span::styled("  Enter to keep · Esc to cancel", MUTED),
        ]),
        Mode::Filter(text) => Line::from(vec![
            Span::styled("Filter: ", BOLD),
            Span::raw(format!("{text}▏")),
            Span::styled("  rule or value · Enter to apply · Esc to cancel", MUTED),
        ]),
        _ => {
            let mut spans = Vec::new();
            if let Some((text, tone)) = session.status() {
                let style = match tone {
                    Tone::Info => Style::new(),
                    Tone::Warning => WARNING.add_modifier(Modifier::BOLD),
                };
                spans.push(Span::styled(text.to_string(), style));
            }
            if let Some(note) = session.note() {
                spans.push(Span::styled(format!("  note: {note}"), MUTED));
            }
            if !session.filter().is_empty() {
                spans.push(Span::styled(
                    format!("  filter: {}", session.filter()),
                    MUTED,
                ));
            }
            if session.show_personal() {
                spans.push(Span::styled("  personal data shown", WARNING));
            }
            Line::from(spans)
        }
    };
    Paragraph::new(line)
}

fn help_lines() -> Vec<Line<'static>> {
    let keys = [
        ("a  y", "same entity: they join on the next run"),
        ("r  x", "different entities: they stay apart"),
        ("s  →", "skip: the pair stays pending"),
        ("←", "back to the previous pair"),
        ("n", "write a note for the next decision"),
        ("u", "undo the last decision of this session"),
        ("e", "explain the pair: every rule on it"),
        ("/", "filter by rule or by text in the values"),
        ("v", "values as read or normalized"),
        ("m", "show or mask personal data"),
        ("?", "this help"),
        ("q  Esc", "quit; then run fita run to apply the decisions"),
    ];
    let mut lines: Vec<Line<'static>> = keys
        .iter()
        .map(|(key, what)| {
            Line::from(vec![
                Span::styled(format!("{key:8}"), BOLD),
                Span::raw(*what),
            ])
        })
        .collect();
    lines.push(Line::raw(""));
    lines.push(Line::styled(
        "Each decision is written at once to decisions/<domain>.yaml.",
        MUTED,
    ));
    lines
}

fn popup(frame: &mut Frame<'_>, area: Rect, title: &str, lines: Vec<Line<'static>>) {
    let width = area.width.saturating_sub(10).min(90);
    // Each line takes as many rows as it wraps into inside the borders.
    let room = usize::from(width.saturating_sub(2)).max(1);
    let rows: usize = lines
        .iter()
        .map(|line| line.width().div_ceil(room).max(1))
        .sum();
    let height = u16::try_from(rows + 2)
        .unwrap_or(u16::MAX)
        .min(area.height.saturating_sub(4));
    let rect = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    };
    frame.render_widget(Clear, rect);
    frame.render_widget(
        Paragraph::new(lines).wrap(Wrap { trim: false }).block(
            Block::default()
                .borders(Borders::ALL)
                .title(title.to_string()),
        ),
        rect,
    );
}
