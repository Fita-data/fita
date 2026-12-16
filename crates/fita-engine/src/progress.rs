//! How a run tells the caller where it is, so the command line can show
//! progress while library users and tests ignore it.

use std::fmt;

/// The steps of a run, in the order they happen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Phase {
    /// Reading the records of every source.
    Read,
    /// Normalizing and validating every value.
    Normalize,
    /// Comparing the records with the rules.
    Compare,
    /// Grouping the linked records into clusters.
    Cluster,
    /// Choosing the value of each attribute of each golden record.
    Survive,
    /// Saving the result under `.fita/`.
    Write,
}

impl Phase {
    /// Every phase, in order.
    pub const ALL: [Phase; 6] = [
        Phase::Read,
        Phase::Normalize,
        Phase::Compare,
        Phase::Cluster,
        Phase::Survive,
        Phase::Write,
    ];

    /// The name of the phase, as the summary and the progress bar show it.
    pub fn name(self) -> &'static str {
        match self {
            Phase::Read => "read",
            Phase::Normalize => "normalize",
            Phase::Compare => "compare",
            Phase::Cluster => "cluster",
            Phase::Survive => "survive",
            Phase::Write => "write",
        }
    }
}

impl fmt::Display for Phase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Receives the progress of a run. Every method has an empty default, so an
/// implementation only writes what it shows.
pub trait Progress: Sync {
    /// A phase starts. `total` is the number of items it will go through,
    /// when known.
    fn start(&self, _phase: Phase, _total: Option<u64>) {}
    /// `count` more items of the current phase are done.
    fn advance(&self, _count: u64) {}
    /// A phase ended after going through `count` items.
    fn finish(&self, _phase: Phase, _count: u64) {}
}

/// Progress that shows nothing.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoProgress;

impl Progress for NoProgress {}
