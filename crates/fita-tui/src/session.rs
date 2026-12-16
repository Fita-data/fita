//! The state of a review session and what each key does to it. Nothing
//! here touches the terminal or the files: a key gives an [`Action`], the
//! caller carries it out and tells the session how it went.

use std::collections::BTreeSet;

use fita_core::Verdict;

use crate::pair::PairView;

/// A key the session understands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// A printable character.
    Char(char),
    /// Left arrow.
    Left,
    /// Right arrow.
    Right,
    /// Enter.
    Enter,
    /// Escape.
    Esc,
    /// Backspace.
    Backspace,
    /// Control and C.
    Interrupt,
}

/// What the caller must do after a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Nothing more: the screen changed or not.
    None,
    /// Write a decision about pair `pair` (an index in the pairs).
    Decide {
        /// The pair.
        pair: usize,
        /// Same entity or not.
        verdict: Verdict,
        /// The note written with `n`, if any.
        note: Option<String>,
    },
    /// Take back the decision about pair `pair`.
    Undo {
        /// The pair.
        pair: usize,
    },
    /// Show the full explanation of pair `pair`.
    Explain {
        /// The pair.
        pair: usize,
    },
    /// End the session.
    Quit,
}

/// Order of the pairs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Order {
    /// Highest confidence first, then by rule, then by pair id.
    #[default]
    Confidence,
    /// By rule, then highest confidence, then by pair id.
    Rule,
    /// By the sources of the two records, then highest confidence, then by
    /// pair id.
    Source,
}

/// What the screen shows on top of the pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    /// The pair.
    Browse,
    /// Writing the note of the next decision.
    Note(String),
    /// Writing a filter.
    Filter(String),
    /// The keys.
    Help,
    /// The full explanation of the pair, as lines.
    Explain(Vec<String>),
    /// A decision that cannot be written, and why.
    Blocked(String),
}

/// How a message of the status bar reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// Plain information.
    Info,
    /// Something to notice.
    Warning,
}

/// The decision state of a pair in this session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Waiting.
    Pending,
    /// Decided in this session.
    Decided(Verdict),
}

/// What a session did, for the summary at the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tally {
    /// Pairs accepted.
    pub accepted: usize,
    /// Pairs rejected.
    pub rejected: usize,
    /// Pairs skipped and still pending.
    pub skipped: usize,
    /// Pairs still pending, skipped or not.
    pub pending: usize,
}

/// A review session over the pairs of a domain.
#[derive(Debug, Clone)]
pub struct ReviewSession {
    domain: String,
    pairs: Vec<PairView>,
    states: Vec<State>,
    order: Order,
    /// The pairs shown, in order: indices in `pairs`.
    visible: Vec<usize>,
    /// Position in `visible`.
    cursor: usize,
    filter: String,
    skipped: BTreeSet<usize>,
    /// Pairs decided in this session, the last one last.
    history: Vec<usize>,
    note: Option<String>,
    mode: Mode,
    normalized: bool,
    show_personal: bool,
    status: Option<(String, Tone)>,
}

impl ReviewSession {
    /// A session over `pairs` of `domain`, in `order`. Personal values are
    /// masked unless `show_personal`.
    pub fn new(domain: &str, pairs: Vec<PairView>, order: Order, show_personal: bool) -> Self {
        let states = vec![State::Pending; pairs.len()];
        let mut session = Self {
            domain: domain.to_string(),
            pairs,
            states,
            order,
            visible: Vec::new(),
            cursor: 0,
            filter: String::new(),
            skipped: BTreeSet::new(),
            history: Vec::new(),
            note: None,
            mode: Mode::Browse,
            normalized: false,
            show_personal,
            status: None,
        };
        session.arrange();
        if show_personal {
            session.status = Some(("personal data shown".into(), Tone::Warning));
        }
        session
    }

    /// The domain.
    pub fn domain(&self) -> &str {
        &self.domain
    }

    /// Every pair of the session.
    pub fn pairs(&self) -> &[PairView] {
        &self.pairs
    }

    /// The index of the pair on screen, if any is.
    pub fn current(&self) -> Option<usize> {
        self.visible.get(self.cursor).copied()
    }

    /// The pair on screen, if any is.
    pub fn current_pair(&self) -> Option<&PairView> {
        self.current().map(|index| &self.pairs[index])
    }

    /// The state of pair `index`.
    pub fn state(&self, index: usize) -> State {
        self.states[index]
    }

    /// Position of the pair on screen among the pairs shown, from 1, and
    /// how many are shown.
    pub fn position(&self) -> (usize, usize) {
        (self.cursor + 1, self.visible.len())
    }

    /// What the screen shows on top of the pair.
    pub fn mode(&self) -> &Mode {
        &self.mode
    }

    /// Whether values are shown normalized instead of as read.
    pub fn normalized(&self) -> bool {
        self.normalized
    }

    /// Whether personal values are shown.
    pub fn show_personal(&self) -> bool {
        self.show_personal
    }

    /// The filter in use; empty for none.
    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// The note that goes with the next decision.
    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    /// The message of the status bar.
    pub fn status(&self) -> Option<(&str, Tone)> {
        self.status
            .as_ref()
            .map(|(text, tone)| (text.as_str(), *tone))
    }

    /// The counts so far.
    pub fn tally(&self) -> Tally {
        let mut tally = Tally::default();
        for (index, state) in self.states.iter().enumerate() {
            match state {
                State::Decided(Verdict::Accept) => tally.accepted += 1,
                State::Decided(Verdict::Reject) => tally.rejected += 1,
                State::Pending => {
                    tally.pending += 1;
                    if self.skipped.contains(&index) {
                        tally.skipped += 1;
                    }
                }
            }
        }
        tally
    }

    /// What `key` does.
    pub fn press(&mut self, key: Key) -> Action {
        if key == Key::Interrupt {
            return Action::Quit;
        }
        match self.mode.clone() {
            Mode::Note(text) => self.edit(key, text, true),
            Mode::Filter(text) => self.edit(key, text, false),
            Mode::Help | Mode::Explain(_) | Mode::Blocked(_) => {
                if matches!(key, Key::Esc | Key::Enter | Key::Char('q' | '?' | 'e')) {
                    self.mode = Mode::Browse;
                }
                Action::None
            }
            Mode::Browse => self.browse(key),
        }
    }

    fn browse(&mut self, key: Key) -> Action {
        self.status = None;
        match key {
            Key::Char('a' | 'y') => self.decide(Verdict::Accept),
            Key::Char('r' | 'x') => self.decide(Verdict::Reject),
            Key::Char('s') | Key::Right => {
                if let Some(index) = self.current() {
                    if self.states[index] == State::Pending {
                        self.skipped.insert(index);
                    }
                }
                self.step(1);
                Action::None
            }
            Key::Left => {
                self.step(-1);
                Action::None
            }
            Key::Char('n') => {
                self.mode = Mode::Note(self.note.clone().unwrap_or_default());
                Action::None
            }
            Key::Char('/') => {
                self.mode = Mode::Filter(self.filter.clone());
                Action::None
            }
            Key::Char('u') => match self.history.last() {
                Some(&pair) => Action::Undo { pair },
                None => {
                    self.say("nothing to undo in this session", Tone::Info);
                    Action::None
                }
            },
            Key::Char('e') => match self.current() {
                Some(pair) => Action::Explain { pair },
                None => Action::None,
            },
            Key::Char('v') => {
                self.normalized = !self.normalized;
                let shown = if self.normalized {
                    "normalized"
                } else {
                    "as read"
                };
                self.say(&format!("values {shown}"), Tone::Info);
                Action::None
            }
            Key::Char('m') => {
                self.show_personal = !self.show_personal;
                if self.show_personal {
                    self.say("personal data shown", Tone::Warning);
                } else {
                    self.say("personal data masked", Tone::Info);
                }
                Action::None
            }
            Key::Char('?') => {
                self.mode = Mode::Help;
                Action::None
            }
            Key::Char('q') | Key::Esc => Action::Quit,
            _ => Action::None,
        }
    }

    fn decide(&mut self, verdict: Verdict) -> Action {
        let Some(pair) = self.current() else {
            return Action::None;
        };
        if let State::Decided(done) = self.states[pair] {
            let word = match done {
                Verdict::Accept => "accepted",
                Verdict::Reject => "rejected",
            };
            self.say(
                &format!("already {word} in this session; u undoes it"),
                Tone::Info,
            );
            return Action::None;
        }
        Action::Decide {
            pair,
            verdict,
            note: self.note.clone(),
        }
    }

    /// Typing in the note or the filter line.
    fn edit(&mut self, key: Key, mut text: String, note: bool) -> Action {
        match key {
            Key::Char(c) => text.push(c),
            Key::Backspace => {
                text.pop();
            }
            Key::Esc => {
                self.mode = Mode::Browse;
                return Action::None;
            }
            Key::Enter => {
                self.mode = Mode::Browse;
                let text = text.trim().to_string();
                if note {
                    self.note = (!text.is_empty()).then_some(text);
                    if self.note.is_some() {
                        self.say("the note goes with the next decision", Tone::Info);
                    }
                } else {
                    self.filter = text.to_lowercase();
                    self.arrange();
                    if self.visible.is_empty() {
                        self.say(
                            "no pair matches the filter; / and Enter to clear it",
                            Tone::Warning,
                        );
                    }
                }
                return Action::None;
            }
            _ => {}
        }
        self.mode = if note {
            Mode::Note(text)
        } else {
            Mode::Filter(text)
        };
        Action::None
    }

    /// The decision about `pair` was written.
    pub fn decided(&mut self, pair: usize, verdict: Verdict) {
        self.states[pair] = State::Decided(verdict);
        self.skipped.remove(&pair);
        self.history.push(pair);
        self.note = None;
        let word = match verdict {
            Verdict::Accept => "accepted: same entity",
            Verdict::Reject => "rejected: different entities",
        };
        self.say(&format!("{} {word}", self.pairs[pair].id), Tone::Info);
        self.next_pending();
    }

    /// The decision about `pair` cannot be written, because of `reason`.
    pub fn blocked(&mut self, reason: &str) {
        self.mode = Mode::Blocked(reason.to_string());
    }

    /// The decision about `pair` was taken back.
    pub fn undone(&mut self, pair: usize) {
        self.states[pair] = State::Pending;
        if self.history.last() == Some(&pair) {
            self.history.pop();
        }
        if let Some(position) = self.visible.iter().position(|&index| index == pair) {
            self.cursor = position;
        }
        self.say(
            &format!("{} is pending again", self.pairs[pair].id),
            Tone::Info,
        );
    }

    /// Shows the full explanation of the pair on screen.
    pub fn explained(&mut self, lines: Vec<String>) {
        self.mode = Mode::Explain(lines);
    }

    /// Puts `text` in the status bar.
    pub fn say(&mut self, text: &str, tone: Tone) {
        self.status = Some((text.to_string(), tone));
    }

    /// Moves `by` pairs, staying inside the list.
    fn step(&mut self, by: isize) {
        if self.visible.is_empty() {
            return;
        }
        let last = self.visible.len() - 1;
        self.cursor = self.cursor.saturating_add_signed(by).min(last);
    }

    /// Moves to the next pending pair after the cursor, else the first
    /// pending one, else stays.
    fn next_pending(&mut self) {
        let count = self.visible.len();
        for offset in 1..=count {
            let position = (self.cursor + offset) % count;
            if self.states[self.visible[position]] == State::Pending {
                self.cursor = position;
                return;
            }
        }
    }

    /// Sorts and filters the pairs, keeping the pair on screen if it is
    /// still shown.
    fn arrange(&mut self) {
        let current = self.current();
        let mut visible: Vec<usize> = (0..self.pairs.len())
            .filter(|&index| self.pairs[index].matches(&self.filter))
            .collect();
        let pairs = &self.pairs;
        let by_confidence = |a: &PairView, b: &PairView| {
            b.item
                .confidence
                .partial_cmp(&a.item.confidence)
                .unwrap_or(std::cmp::Ordering::Equal)
        };
        visible.sort_by(|&a, &b| {
            let (a, b) = (&pairs[a], &pairs[b]);
            let first = match self.order {
                Order::Confidence => by_confidence(a, b).then(a.item.rule.cmp(&b.item.rule)),
                Order::Rule => a.item.rule.cmp(&b.item.rule).then(by_confidence(a, b)),
                Order::Source => {
                    let sources = |pair: &PairView| {
                        (
                            pair.item.pair.left().source.clone(),
                            pair.item.pair.right().source.clone(),
                        )
                    };
                    sources(a).cmp(&sources(b)).then(by_confidence(a, b))
                }
            };
            first.then(a.id.cmp(&b.id))
        });
        self.visible = visible;
        self.cursor = current
            .and_then(|index| self.visible.iter().position(|&shown| shown == index))
            .unwrap_or(0);
    }
}
