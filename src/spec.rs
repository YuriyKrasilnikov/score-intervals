use std::fmt;

/// Identity and integer grid of one finite series.
///
/// The caller supplies trustworthy identifiers. Use a new revision when
/// the observations change, even if the grid stays the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Series {
    /// Identity of the series.
    pub id: u64,
    /// Version of the observations.
    pub revision: u64,
    /// Independent channel within this series.
    pub channel: u32,
    /// Exclusive end of the series, starting at zero.
    pub length: u64,
    /// Distance between successive scores. Must be positive.
    pub step: u64,
}

/// How scores become events. Durations use the same units as [`Series::length`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    /// Identity of the rule revision, checked along with all its parameters.
    pub version: u64,
    /// A score at or above this value starts or resumes an event.
    pub start_threshold: f32,
    /// A score strictly below this value marks a possible end.
    pub end_threshold: f32,
    /// Keep events strictly longer than this value, before padding.
    pub min_duration: u64,
    /// Required distance from the first low score to a confirming low score.
    ///
    /// A gap of zero closes immediately. An intermediate score neither
    /// confirms nor cancels a possible end. Reaching the start threshold
    /// cancels it. A confirmed gap closes the event at the first low score.
    pub min_gap: u64,
}

/// A validated combination of series, grid and rules.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spec {
    series: Series,
    rules: Rules,
}

impl Spec {
    /// Require a positive step and finite thresholds satisfying
    /// `0 <= end_threshold <= start_threshold <= 1`.
    pub fn new(series: Series, rules: Rules) -> Result<Self, Error> {
        if series.step == 0 {
            return Err(Error::ZeroStep);
        }
        if !(0.0..=1.0).contains(&rules.start_threshold)
            || !(0.0..=rules.start_threshold).contains(&rules.end_threshold)
        {
            return Err(Error::InvalidThresholds);
        }
        Ok(Self { series, rules })
    }

    /// Identity and grid bound to this specification.
    pub const fn series(self) -> Series {
        self.series
    }

    /// Selection policy bound to this specification.
    pub const fn rules(self) -> Rules {
        self.rules
    }

    /// Number of required scores, including a partial last step.
    pub const fn score_count(self) -> u64 {
        self.series.length.div_ceil(self.series.step)
    }
}

/// A rejected specification, block or operation.
///
/// A failed call on a session leaves the cursor and pending events unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// No positive score step was provided.
    ZeroStep,
    /// Thresholds are outside the unit interval, non-finite or reversed.
    InvalidThresholds,
    /// Twice the requested padding would exceed the coordinate range.
    ExcessivePadding,
    /// The supplied identity, revision, channel or grid differs.
    SeriesMismatch,
    /// The supplied rule revision or its parameters differ.
    RulesMismatch,
    /// The block skips or repeats an index.
    UnexpectedIndex {
        /// Next required score index.
        expected: u64,
        /// Starting index supplied by the caller.
        received: u64,
    },
    /// A block would extend beyond the expected series.
    ExcessScores {
        /// Number of scores still needed.
        remaining: u64,
        /// Length of the submitted block.
        received: usize,
    },
    /// A score was non-finite or outside the unit interval.
    InvalidScore {
        /// Absolute score index of the first invalid value in the block.
        index: u64,
    },
    /// More scores are required before completion.
    Incomplete {
        /// Total number of scores required.
        expected: u64,
        /// Number of accepted scores so far.
        received: u64,
    },
    /// The session has already completed successfully.
    Finished,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroStep => f.write_str("score step must be positive"),
            Self::InvalidThresholds => {
                f.write_str("expected 0 <= end threshold <= start threshold <= 1")
            }
            Self::ExcessivePadding => f.write_str("padding exceeds half the coordinate range"),
            Self::SeriesMismatch => f.write_str("series identity or grid changed"),
            Self::RulesMismatch => f.write_str("selection rules changed"),
            Self::UnexpectedIndex { expected, received } => {
                write!(f, "expected score index {expected}, received {received}")
            }
            Self::ExcessScores {
                remaining,
                received,
            } => write!(f, "block has {received} scores with {remaining} remaining"),
            Self::InvalidScore { index } => write!(
                f,
                "score at index {index} must be finite and between 0 and 1"
            ),
            Self::Incomplete { expected, received } => {
                write!(f, "received {received} of {expected} required scores")
            }
            Self::Finished => f.write_str("series already finished"),
        }
    }
}

impl std::error::Error for Error {}
