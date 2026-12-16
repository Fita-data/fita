//! Where the time of a decision comes from, so tests can fix it.

use jiff::Timestamp;

/// Tells the time.
pub trait Clock {
    /// The current time.
    fn now(&self) -> Timestamp;
}

/// The clock of the system.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        Timestamp::now()
    }
}
