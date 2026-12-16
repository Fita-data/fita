//! The screens at 100×30, as text: a pair, a refused decision, the help,
//! an empty queue and a terminal too small. Every value is made up.

mod common;

use common::*;
use fita_tui::{draw, perform, Key, Order, ReviewSession};
use ratatui::backend::TestBackend;
use ratatui::Terminal;

fn screen(session: &ReviewSession, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| draw(frame, session)).unwrap();
    let buffer = terminal.backend().buffer();
    let mut text = String::new();
    for y in 0..buffer.area.height {
        let mut line = String::new();
        for x in 0..buffer.area.width {
            line.push_str(buffer[(x, y)].symbol());
        }
        text.push_str(line.trim_end());
        text.push('\n');
    }
    text
}

fn session() -> ReviewSession {
    ReviewSession::new("customers", pairs(), Order::Confidence, false)
}

#[test]
fn a_pair_side_by_side_with_personal_values_masked() {
    let text = screen(&session(), 100, 30);
    assert!(text.contains("v***@l***.example"), "{text}");
    assert!(!text.contains("ventas@"), "{text}");
    assert_snapshot("pair", &text);
}

#[test]
fn a_refused_decision_shows_why() {
    let mut session = session();
    let refused = session.current_pair().unwrap().id.clone();
    let mut desk = FakeDesk {
        refuse: vec![refused],
        ..FakeDesk::default()
    };
    perform(&mut session, &mut desk, Key::Char('a'));
    let text = screen(&session, 100, 30);
    assert!(text.contains("Nothing was written"), "{text}");
    assert_snapshot("conflict", &text);
}

#[test]
fn the_help_lists_every_key() {
    let mut session = session();
    session.press(Key::Char('?'));
    let text = screen(&session, 100, 30);
    for key in [
        "a  y", "r  x", "s  →", "u ", "e ", "/ ", "v ", "m ", "q  Esc",
    ] {
        assert!(text.contains(key), "{key} missing:\n{text}");
    }
    assert_snapshot("help", &text);
}

#[test]
fn an_empty_queue_says_nothing_to_review() {
    let session = ReviewSession::new("customers", Vec::new(), Order::Confidence, false);
    let text = screen(&session, 100, 30);
    assert!(text.contains("Nothing to review"), "{text}");
    assert!(text.contains("fita run customers"), "{text}");
}

#[test]
fn a_small_terminal_asks_for_more_room() {
    let text = screen(&session(), 79, 30);
    assert!(text.contains("80×24"), "{text}");
    let text = screen(&session(), 80, 24);
    assert!(!text.contains("80×24"), "{text}");
}
