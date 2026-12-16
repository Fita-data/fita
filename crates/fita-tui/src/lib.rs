//! The review screen of `fita review <domain>`.
//!
//! [`ReviewSession`] holds the state and turns keys into [`Action`]s, with
//! no terminal and no files, so it is tested on its own. [`draw`] paints a
//! session. [`Desk`] carries out the actions; [`FileDesk`] writes decisions
//! to the project with the same service as `fita review accept`. [`run`]
//! ties them to the terminal.

mod desk;
mod draw;
mod pair;
mod session;

use std::io;

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use fita_engine::PairExplanation;

pub use desk::{Desk, FileDesk};
pub use draw::{draw, MIN_HEIGHT, MIN_WIDTH};
pub use pair::{load, AttributeRow, Golden, PairView};
pub use session::{Action, Key, Mode, Order, ReviewSession, State, Tally, Tone};

/// Restores the terminal when dropped, so it is restored on every way out:
/// the end of the session, an error or a panic (`ratatui::init` also
/// restores it before a panic is printed).
struct Restore;

impl Drop for Restore {
    fn drop(&mut self) {
        ratatui::restore();
    }
}

/// Runs `session` in the terminal until the person quits, carrying out
/// each action with `desk`. Returns what the session did.
pub fn run(session: &mut ReviewSession, desk: &mut dyn Desk) -> io::Result<Tally> {
    let mut terminal = ratatui::init();
    let _restore = Restore;
    loop {
        terminal.draw(|frame| draw(frame, session))?;
        let Event::Key(press) = event::read()? else {
            continue;
        };
        if press.kind != KeyEventKind::Press {
            continue;
        }
        let key = match press.code {
            KeyCode::Char('c') if press.modifiers.contains(KeyModifiers::CONTROL) => Key::Interrupt,
            KeyCode::Char(c) => Key::Char(c),
            KeyCode::Left => Key::Left,
            KeyCode::Right => Key::Right,
            KeyCode::Enter => Key::Enter,
            KeyCode::Esc => Key::Esc,
            KeyCode::Backspace => Key::Backspace,
            _ => continue,
        };
        if perform(session, desk, key) {
            break;
        }
    }
    Ok(session.tally())
}

/// Presses `key` in `session` and carries out its action with `desk`.
/// Returns whether the session ends.
pub fn perform(session: &mut ReviewSession, desk: &mut dyn Desk, key: Key) -> bool {
    match session.press(key) {
        Action::None => {}
        Action::Quit => return true,
        Action::Decide {
            pair,
            verdict,
            note,
        } => match desk.decide(&session.pairs()[pair], verdict, note) {
            Ok(warning) => {
                session.decided(pair, verdict);
                if let Some(warning) = warning {
                    session.say(&warning, Tone::Warning);
                }
            }
            Err(reason) => session.blocked(&reason),
        },
        Action::Undo { pair } => match desk.undo(&session.pairs()[pair]) {
            Ok(()) => session.undone(pair),
            Err(reason) => session.say(&reason, Tone::Warning),
        },
        Action::Explain { pair } => {
            let lines = desk.explain(&session.pairs()[pair], session.show_personal());
            session.explained(lines);
        }
    }
    false
}

/// A pair explained, as the lines of its panel: its warnings first.
pub(crate) fn explain_lines(explanation: &PairExplanation) -> Vec<String> {
    let mut lines: Vec<String> = explanation
        .warnings
        .iter()
        .map(|warning| format!("warning: {warning}"))
        .collect();
    lines.extend(fita_engine::explain_text::pair_lines(explanation));
    lines
}
