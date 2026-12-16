//! `ReviewSession`: what each key does, undo, a refused decision, the
//! filter and the order. Every value is made up.

mod common;

use common::*;
use fita_core::Verdict;
use fita_tui::{perform, Action, Key, Mode, Order, ReviewSession, State};

fn session(order: Order) -> ReviewSession {
    ReviewSession::new("customers", pairs(), order, false)
}

fn ids(session: &ReviewSession) -> Vec<String> {
    let mut seen = Vec::new();
    let mut session = session.clone();
    for _ in 0..session.position().1 {
        seen.push(
            session.current_pair().unwrap().item.rule.clone()
                + "/"
                + &session.current_pair().unwrap().item.pair.left().id,
        );
        session.press(Key::Right);
    }
    seen
}

#[test]
fn pairs_go_by_confidence_then_rule_then_id() {
    let by_confidence = ids(&session(Order::Confidence));
    assert_eq!(by_confidence[0], "same_city/3");
    let by_rule = ids(&session(Order::Rule));
    assert_eq!(by_rule[0], "same_city/3");
    assert!(by_rule[1].starts_with("same_name/"));
    // Two pairs of one rule and confidence go by pair id, whatever their
    // order in the queue.
    let mut reversed = pairs();
    reversed.reverse();
    assert_eq!(
        ids(&ReviewSession::new(
            "customers",
            reversed,
            Order::Confidence,
            false
        )),
        by_confidence
    );
}

#[test]
fn a_and_r_decide_and_move_to_the_next_pending_pair() {
    let mut session = session(Order::Confidence);
    let mut desk = FakeDesk::default();
    let first = session.current().unwrap();
    assert!(!perform(&mut session, &mut desk, Key::Char('a')));
    assert_eq!(session.state(first), State::Decided(Verdict::Accept));
    let second = session.current().unwrap();
    assert_ne!(first, second);
    perform(&mut session, &mut desk, Key::Char('x'));
    assert_eq!(session.state(second), State::Decided(Verdict::Reject));
    let tally = session.tally();
    assert_eq!((tally.accepted, tally.rejected, tally.pending), (1, 1, 1));
    assert!(matches!(
        &desk.done[0],
        Done::Decided(_, Verdict::Accept, None)
    ));
}

#[test]
fn y_and_x_are_a_and_r() {
    let mut session = session(Order::Confidence);
    let pair = session.current().unwrap();
    assert!(matches!(
        session.press(Key::Char('y')),
        Action::Decide { verdict: Verdict::Accept, pair: p, .. } if p == pair
    ));
    assert!(matches!(
        session.press(Key::Char('x')),
        Action::Decide {
            verdict: Verdict::Reject,
            ..
        }
    ));
}

#[test]
fn skip_and_back_move_without_deciding() {
    let mut session = session(Order::Confidence);
    let first = session.current();
    session.press(Key::Char('s'));
    assert_eq!(session.position().0, 2);
    session.press(Key::Right);
    assert_eq!(session.position().0, 3);
    session.press(Key::Right);
    assert_eq!(session.position().0, 3, "stays on the last pair");
    session.press(Key::Left);
    session.press(Key::Left);
    assert_eq!(session.current(), first);
    // → on the last pair skips it too: the three were passed over.
    let tally = session.tally();
    assert_eq!((tally.skipped, tally.pending), (3, 3));
}

#[test]
fn a_note_goes_with_the_next_decision_only() {
    let mut session = session(Order::Confidence);
    let mut desk = FakeDesk::default();
    for key in [Key::Char('n')]
        .into_iter()
        .chain("same tax id".chars().map(Key::Char))
        .chain([Key::Backspace, Key::Char('d'), Key::Enter])
    {
        perform(&mut session, &mut desk, key);
    }
    assert_eq!(session.note(), Some("same tax id"));
    perform(&mut session, &mut desk, Key::Char('r'));
    perform(&mut session, &mut desk, Key::Char('r'));
    assert!(
        matches!(&desk.done[0], Done::Decided(_, Verdict::Reject, Some(note)) if note == "same tax id")
    );
    assert!(matches!(
        &desk.done[1],
        Done::Decided(_, Verdict::Reject, None)
    ));
}

#[test]
fn esc_drops_the_note_being_written() {
    let mut session = session(Order::Confidence);
    session.press(Key::Char('n'));
    session.press(Key::Char('x'));
    assert_eq!(session.mode(), &Mode::Note("x".into()));
    session.press(Key::Esc);
    assert_eq!(session.mode(), &Mode::Browse);
    assert_eq!(session.note(), None);
}

#[test]
fn undo_takes_back_the_last_decision_and_shows_its_pair() {
    let mut session = session(Order::Confidence);
    let mut desk = FakeDesk::default();
    let first = session.current().unwrap();
    perform(&mut session, &mut desk, Key::Char('a'));
    perform(&mut session, &mut desk, Key::Char('u'));
    assert_eq!(session.state(first), State::Pending);
    assert_eq!(session.current(), Some(first));
    assert!(matches!(&desk.done[1], Done::Undone(_)));
    // Nothing left to undo.
    assert_eq!(session.press(Key::Char('u')), Action::None);
    assert_eq!(
        session.status().unwrap().0,
        "nothing to undo in this session"
    );
}

#[test]
fn a_refused_decision_says_why_and_changes_nothing() {
    let mut session = session(Order::Confidence);
    let pair = session.current_pair().unwrap().id.clone();
    let index = session.current().unwrap();
    let mut desk = FakeDesk {
        refuse: vec![pair],
        ..FakeDesk::default()
    };
    perform(&mut session, &mut desk, Key::Char('a'));
    assert!(matches!(session.mode(), Mode::Blocked(reason) if reason.contains("contradicts")));
    assert_eq!(session.state(index), State::Pending);
    assert!(desk.done.is_empty());
    perform(&mut session, &mut desk, Key::Esc);
    assert_eq!(session.mode(), &Mode::Browse);
    assert_eq!(session.current(), Some(index));
}

#[test]
fn a_decided_pair_is_not_decided_twice() {
    let mut session = session(Order::Confidence);
    let mut desk = FakeDesk::default();
    perform(&mut session, &mut desk, Key::Char('a'));
    session.press(Key::Left);
    assert_eq!(session.press(Key::Char('r')), Action::None);
    assert!(session.status().unwrap().0.starts_with("already accepted"));
}

#[test]
fn the_filter_keeps_pairs_by_rule_or_value() {
    let mut session = session(Order::Confidence);
    for key in [Key::Char('/')]
        .into_iter()
        .chain("ferreteria".chars().map(Key::Char))
        .chain([Key::Enter])
    {
        session.press(key);
    }
    assert_eq!(session.position(), (1, 1));
    assert_eq!(session.current_pair().unwrap().item.pair.left().id, "1");
    for key in [Key::Char('/')]
        .into_iter()
        .chain(std::iter::repeat_n(Key::Backspace, 20))
        .chain("SAME_NAME".chars().map(Key::Char))
        .chain([Key::Enter])
    {
        session.press(key);
    }
    assert_eq!(session.position().1, 2);
    session.press(Key::Char('/'));
    for _ in 0..20 {
        session.press(Key::Backspace);
    }
    session.press(Key::Char('z'));
    session.press(Key::Char('z'));
    session.press(Key::Enter);
    assert_eq!(session.position().1, 0);
    assert_eq!(session.current(), None);
}

#[test]
fn v_m_help_explain_and_quit() {
    let mut session = session(Order::Confidence);
    let mut desk = FakeDesk::default();
    assert!(!session.normalized());
    session.press(Key::Char('v'));
    assert!(session.normalized());
    assert!(!session.show_personal());
    session.press(Key::Char('m'));
    assert!(session.show_personal());
    assert_eq!(session.status().unwrap().0, "personal data shown");
    session.press(Key::Char('?'));
    assert_eq!(session.mode(), &Mode::Help);
    // In the help, a and q do not decide or quit: they close it.
    assert_eq!(session.press(Key::Char('a')), Action::None);
    assert_eq!(session.press(Key::Char('q')), Action::None);
    assert_eq!(session.mode(), &Mode::Browse);
    perform(&mut session, &mut desk, Key::Char('e'));
    assert!(matches!(session.mode(), Mode::Explain(lines) if lines[0].starts_with("billing/")));
    session.press(Key::Esc);
    assert_eq!(session.press(Key::Char('q')), Action::Quit);
    assert_eq!(session.press(Key::Interrupt), Action::Quit);
    assert_eq!(session.press(Key::Esc), Action::Quit);
}

#[test]
fn personal_values_are_masked_unless_shown() {
    let pair = &pairs()[0];
    let email = pair.rows.iter().find(|row| row.name == "email").unwrap();
    assert_eq!(
        email.shown(true, false).0.as_deref(),
        Some("v***@l***.example")
    );
    assert_eq!(
        email.shown(true, true).0.as_deref(),
        Some("ventas@lunaverde.example")
    );
    assert_eq!(
        email.shown(false, true).0.as_deref(),
        Some("ventas@lunaverde.example ")
    );
}
