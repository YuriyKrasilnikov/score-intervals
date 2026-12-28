use crate::{Error, Event, Interval, Spec, detection::Detector, padding::Padding};

fn check_padding(padding: u64) -> Result<(), Error> {
    if padding > u64::MAX / 2 {
        return Err(Error::ExcessivePadding);
    }
    Ok(())
}

/// Accepted intervals and the specification that produced them.
///
/// This value owns its intervals and holds no reference to the scores.
/// Padding can change independently of the selection rules.
#[derive(Clone, Debug, PartialEq)]
pub struct Selection {
    spec: Spec,
    intervals: Vec<Interval>,
}

impl Selection {
    /// The series and rules used to select these intervals.
    pub const fn spec(&self) -> Spec {
        self.spec
    }

    /// The original, unpadded intervals in chronological order.
    pub fn intervals(&self) -> &[Interval] {
        &self.intervals
    }

    /// Extend each side by up to `padding` positions without overlap.
    ///
    /// Each neighbor takes at most half of the gap, rounded down.
    /// The outer edges stay within the series. The original intervals
    /// are unchanged. Padding must be at most `u64::MAX / 2`.
    pub fn padded(&self, padding: u64) -> Result<Vec<Interval>, Error> {
        check_padding(padding)?;
        let mut edges = Padding::new(self.spec.series().length, padding);
        let mut output = Vec::with_capacity(self.intervals.len());
        for &core in &self.intervals {
            if let Some(event) = edges.push(core) {
                output.push(event.padded());
            }
        }
        if let Some(last) = edges.finish() {
            output.push(last.padded());
        }
        Ok(output)
    }
}

impl Spec {
    /// Select intervals from exactly [`Self::score_count`] scores.
    ///
    /// All values must be finite and in `[0, 1]`. A possible but
    /// unconfirmed end leaves the event open to the true series length.
    pub fn select(self, scores: &[f32]) -> Result<Selection, Error> {
        let mut session = Session::new(self, 0)?;
        let mut intervals = Vec::new();
        session.consume(self, 0, scores, |event| intervals.push(event.core()))?;
        intervals.extend(session.finish(self)?.into_iter().map(Event::core));
        Ok(Selection {
            spec: self,
            intervals,
        })
    }
}

/// Ordered block input for one finite series.
///
/// A successful [`Self::push`] emits only final events. An accepted block may
/// emit nothing. Always call [`Self::finish`] to certify completeness and
/// collect any remaining events. Errors leave all accepted state intact.
///
/// [`Self::new`] keeps constant state between blocks. [`Self::retaining`]
/// also keeps one original interval per accepted event. Neither stores scores.
///
/// ```
/// use score_intervals::{Error, Rules, Series, Session, Spec};
///
/// # fn main() -> Result<(), Error> {
/// let series = Series { id: 4, revision: 2, channel: 1, length: 11, step: 4 };
/// let rules = Rules {
///     version: 1, start_threshold: 0.7, end_threshold: 0.3,
///     min_duration: 0, min_gap: 0,
/// };
/// let spec = Spec::new(series, rules)?;
/// let mut session = Session::retaining(spec, 1)?;
/// assert!(session.push(spec, 0, &[0.9])?.is_empty());
/// assert_eq!(session.push(spec, 1, &[0.1, f32::NAN]),
///            Err(Error::InvalidScore { index: 2 }));
/// assert_eq!(session.next_index(), 1);
/// let mut events = session.push(spec, 1, &[0.1, 0.9])?;
/// events.extend(session.finish(spec)?);
/// assert_eq!(events.len(), 2);
/// assert_eq!(events[0].padded().end(), 5);
/// assert_eq!(events[1].core().end(), 11);
/// let original = session.selection().unwrap();
/// assert_eq!(original.padded(2)?[0].end(), 6);
/// # Ok(())
/// # }
/// ```
#[derive(Debug)]
pub struct Session {
    spec: Spec,
    next: u64,
    detector: Detector,
    edges: Padding,
    retained: Option<Selection>,
    finished: bool,
}

impl Session {
    /// Start with bounded state. Padding must not exceed `u64::MAX / 2`.
    pub fn new(spec: Spec, padding: u64) -> Result<Self, Error> {
        check_padding(padding)?;
        Ok(Self {
            spec,
            next: 0,
            detector: Detector::default(),
            edges: Padding::new(spec.series().length, padding),
            retained: None,
            finished: false,
        })
    }

    /// Also retain the unpadded selection for use after completion.
    pub fn retaining(spec: Spec, padding: u64) -> Result<Self, Error> {
        let mut session = Self::new(spec, padding)?;
        session.retained = Some(Selection {
            spec,
            intervals: Vec::new(),
        });
        Ok(session)
    }

    /// The required series, grid, and rule revision.
    pub const fn spec(&self) -> Spec {
        self.spec
    }

    /// The absolute index of the next required score.
    pub const fn next_index(&self) -> u64 {
        self.next
    }

    /// Whether the entire input has been successfully finalized.
    pub const fn is_finished(&self) -> bool {
        self.finished
    }

    /// Return the retained original intervals only after successful completion.
    /// A session constructed by [`Self::new`] always returns `None`.
    pub fn selection(&self) -> Option<&Selection> {
        if self.finished {
            self.retained.as_ref()
        } else {
            None
        }
    }

    /// Check and consume a complete block beginning at `first_index`.
    ///
    /// The supplied specification must match the one used to open the session.
    /// A correctly addressed empty block has no effect. If a block is
    /// rejected while the session is open, submit the corrected block at
    /// [`Self::next_index`]. A finished session accepts no further input.
    ///
    /// With zero padding, events are returned as soon as their ends are
    /// confirmed. With padding, the last accepted event may be held until
    /// its next accepted neighbor is known or the series ends.
    pub fn push(
        &mut self,
        spec: Spec,
        first_index: u64,
        scores: &[f32],
    ) -> Result<Vec<Event>, Error> {
        let mut output = Vec::new();
        self.consume(spec, first_index, scores, |event| output.push(event))?;
        Ok(output)
    }

    /// Complete a fully received series and return its remaining events.
    ///
    /// A short series produces [`Error::Incomplete`] and stays open. After
    /// success any further push or finish returns [`Error::Finished`].
    pub fn finish(&mut self, spec: Spec) -> Result<Vec<Event>, Error> {
        self.check_spec(spec)?;
        if self.next != spec.score_count() {
            return Err(Error::Incomplete {
                expected: spec.score_count(),
                received: self.next,
            });
        }

        let mut output = Vec::new();
        if let Some(core) = self.detector.finish(spec.series().length, spec.rules()) {
            output.extend(self.accept(core));
        }
        output.extend(self.edges.finish());
        self.finished = true;
        Ok(output)
    }

    fn check_spec(&self, spec: Spec) -> Result<(), Error> {
        if self.finished {
            return Err(Error::Finished);
        }
        if self.spec.series() != spec.series() {
            return Err(Error::SeriesMismatch);
        }
        if self.spec.rules() != spec.rules() {
            return Err(Error::RulesMismatch);
        }
        Ok(())
    }

    fn consume(
        &mut self,
        spec: Spec,
        first: u64,
        scores: &[f32],
        mut emit: impl FnMut(Event),
    ) -> Result<(), Error> {
        self.check_spec(spec)?;
        if first != self.next {
            return Err(Error::UnexpectedIndex {
                expected: self.next,
                received: first,
            });
        }
        let remaining = spec.score_count() - first;
        if scores.len() as u64 > remaining {
            return Err(Error::ExcessScores {
                remaining,
                received: scores.len(),
            });
        }

        // Even an invalid final value must leave earlier scores in this
        // block available for retry, including any events they would close.
        if let Some(offset) = scores.iter().position(|p| !(0.0..=1.0).contains(p)) {
            return Err(Error::InvalidScore {
                index: first + offset as u64,
            });
        }
        for &value in scores {
            // Only multiply indices of existing cells. The exclusive end
            // of a partial final cell may overflow if rounded up to a step.
            let position = self.next * spec.series().step;
            self.next += 1;
            if let Some(core) = self.detector.observe(position, value, spec.rules()) {
                if let Some(event) = self.accept(core) {
                    emit(event);
                }
            }
        }
        Ok(())
    }

    fn accept(&mut self, core: Interval) -> Option<Event> {
        if let Some(kept) = self.retained.as_mut() {
            kept.intervals.push(core);
        }
        self.edges.push(core)
    }
}
