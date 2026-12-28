//! Turn scores on a fixed grid into exact, non-overlapping events.
//!
//! A score describes one step, which may be shorter at the end of a series.
//! All coordinates, durations and padding use the original integer units.
//! A block address counts scores starting at zero.
//!
//! # Reuse the same events with different padding
//!
//! ```
//! use score_intervals::{Rules, Series, Spec};
//!
//! # fn main() -> Result<(), score_intervals::Error> {
//! let series = Series { id: 8, revision: 1, channel: 0, length: 17, step: 6 };
//! let rules = Rules {
//!     version: 1, start_threshold: 0.7, end_threshold: 0.3,
//!     min_duration: 4, min_gap: 0,
//! };
//! let spec = Spec::new(series, rules)?;
//! let events = spec.select(&[0.9, 0.1, 0.9])?;
//! assert_eq!(events.intervals()[1].duration(), 5);
//! let padded = events.padded(4)?;
//! assert_eq!(padded[0].end(), 9);
//! assert_eq!(padded[1].start(), 9);
//! assert_eq!(padded[1].end(), 17);
//! # Ok(())
//! # }
//! ```
//!
//! Use [`Session`] for ordered blocks. Changing the thresholds requires
//! the scores again. Changing padding only needs a [`Selection`].
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod detection;
mod padding;
mod session;
mod spec;

pub use session::{Selection, Session};
pub use spec::{Error, Rules, Series, Spec};

/// A nonempty interval `[start, end)` on the declared series.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interval {
    start: u64,
    end: u64,
}

impl Interval {
    /// First included position.
    pub const fn start(self) -> u64 {
        self.start
    }

    /// First position after the interval.
    pub const fn end(self) -> u64 {
        self.end
    }

    /// Number of positions in this interval.
    pub const fn duration(self) -> u64 {
        self.end - self.start
    }
}

/// An accepted event with its original boundaries and final display interval.
///
/// Both ranges remain stable after emission. Two padded ranges can touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    core: Interval,
    padded: Interval,
}

impl Event {
    /// Original interval after minimum-duration filtering.
    pub const fn core(self) -> Interval {
        self.core
    }

    /// Interval extended within the space available on each side.
    pub const fn padded(self) -> Interval {
        self.padded
    }
}
