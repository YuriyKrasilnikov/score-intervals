use super::{Event, Interval};

/// Receives ordered, non-overlapping intervals that passed the duration check.
#[derive(Debug)]
pub(super) struct Padding {
    length: u64,
    padding: u64,
    // The left edge is settled. The right edge still depends on the next interval.
    pending: Option<(Interval, u64)>,
}

impl Padding {
    pub(super) fn new(length: u64, padding: u64) -> Self {
        Self {
            length,
            padding,
            pending: None,
        }
    }

    pub(super) fn push(&mut self, core: Interval) -> Option<Event> {
        if self.padding == 0 {
            return Some(Event { core, padded: core });
        }

        let Some((previous, start)) = self.pending else {
            self.pending = Some((core, core.start.saturating_sub(self.padding)));
            return None;
        };

        // Both sides take the same amount, leaving an odd middle position free.
        let share = self.padding.min((core.start - previous.end) / 2);
        self.pending = Some((core, core.start - share));
        Some(Event {
            core: previous,
            padded: Interval {
                start,
                end: previous.end + share,
            },
        })
    }

    pub(super) fn finish(&mut self) -> Option<Event> {
        let (core, start) = self.pending.take()?;
        let end = core.end + self.padding.min(self.length - core.end);
        Some(Event {
            core,
            padded: Interval { start, end },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Event, Interval, Padding};

    fn interval(start: u64, end: u64) -> Interval {
        Interval { start, end }
    }

    fn event(core: Interval, start: u64, end: u64) -> Event {
        Event {
            core,
            padded: interval(start, end),
        }
    }

    #[test]
    fn zero_padding_emits_each_interval_immediately() {
        let mut padding = Padding::new(25, 0);
        for core in [interval(2, 7), interval(9, 25)] {
            assert_eq!(padding.push(core), Some(Event { core, padded: core }));
        }
        assert_eq!(padding.finish(), None);
    }

    #[test]
    fn each_gap_is_shared_by_its_own_neighbors() {
        let mut padding = Padding::new(48, 5);
        let a = interval(2, 7);
        let b = interval(13, 15);
        let c = interval(22, 24);
        let d = interval(36, 37);
        let e = interval(38, 45);

        assert_eq!(padding.push(a), None);
        assert_eq!(padding.push(b), Some(event(a, 0, 10)));
        assert_eq!(padding.push(c), Some(event(b, 10, 18)));
        assert_eq!(padding.push(d), Some(event(c, 19, 29)));
        assert_eq!(padding.push(e), Some(event(d, 31, 37)));
        assert_eq!(padding.finish(), Some(event(e, 38, 48)));
        assert_eq!(padding.finish(), None);
    }

    #[test]
    fn final_interval_uses_only_the_remaining_length() {
        let length = u64::MAX - 4;
        let amount = u64::MAX / 2;
        let core = interval(u64::MAX - 10, u64::MAX - 6);
        let mut padding = Padding::new(length, amount);

        assert_eq!(padding.push(core), None);
        assert_eq!(padding.finish(), Some(event(core, amount - 9, length)));
    }
}
