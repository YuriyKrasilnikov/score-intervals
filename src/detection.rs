//! Track an event across consecutive scores on the original integer grid.

use crate::{Interval, Rules};

#[derive(Debug)]
struct Active {
    start: u64,
    first_low: Option<u64>,
}

#[derive(Debug, Default)]
pub(super) struct Detector {
    active: Option<Active>,
}

impl Detector {
    /// Observe a validated score at the start of its cell, in increasing order.
    pub(super) fn observe(&mut self, position: u64, value: f32, rules: Rules) -> Option<Interval> {
        if value >= rules.start_threshold {
            let event = self.active.get_or_insert(Active {
                start: position,
                first_low: None,
            });
            event.first_low = None;
            return None;
        }

        // Scores between the thresholds leave a possible end undecided.
        if value >= rules.end_threshold {
            return None;
        }

        let first_low = *self.active.as_mut()?.first_low.get_or_insert(position);
        // A zero gap confirms immediately. Measuring elapsed distance avoids
        // constructing a deadline beyond the largest representable position.
        if position - first_low < rules.min_gap {
            return None;
        }
        self.close(first_low, rules.min_duration)
    }

    /// An unconfirmed gap remains part of the event through the real end.
    pub(super) fn finish(&mut self, length: u64, rules: Rules) -> Option<Interval> {
        self.close(length, rules.min_duration)
    }

    fn close(&mut self, end: u64, min_duration: u64) -> Option<Interval> {
        let start = self.active.take()?.start;
        (end - start > min_duration).then_some(Interval { start, end })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: Rules = Rules {
        version: 1,
        start_threshold: 0.75,
        end_threshold: 0.25,
        min_duration: 0,
        min_gap: 0,
    };

    #[test]
    fn upper_equality_opens_and_lower_equality_keeps_the_event_open() {
        let mut detector = Detector::default();
        let below_start = f32::from_bits(RULES.start_threshold.to_bits() - 1);
        let below_end = f32::from_bits(RULES.end_threshold.to_bits() - 1);
        assert_eq!(detector.observe(0, below_start, RULES), None);
        assert_eq!(detector.observe(4, RULES.start_threshold, RULES), None);
        assert_eq!(detector.observe(8, RULES.end_threshold, RULES), None);
        assert_eq!(
            detector.observe(12, below_end, RULES),
            Some(Interval { start: 4, end: 12 })
        );
        assert_eq!(detector.finish(13, RULES), None);
    }

    #[test]
    fn a_positive_gap_shorter_than_a_step_still_needs_a_second_low_score() {
        let rules = Rules {
            min_gap: 1,
            ..RULES
        };
        let mut detector = Detector::default();
        assert_eq!(detector.observe(0, 1.0, rules), None);
        assert_eq!(detector.observe(3, 0.0, rules), None);
        assert_eq!(detector.observe(6, rules.start_threshold, rules), None);
        assert_eq!(
            detector.finish(7, rules),
            Some(Interval { start: 0, end: 7 })
        );
    }

    #[test]
    fn the_end_of_input_cannot_confirm_a_pending_gap() {
        let rules = Rules {
            min_gap: 3,
            ..RULES
        };
        let mut detector = Detector::default();
        assert_eq!(detector.observe(0, 1.0, rules), None);
        assert_eq!(detector.observe(3, 0.0, rules), None);
        assert_eq!(detector.observe(6, rules.end_threshold, rules), None);
        assert_eq!(
            detector.finish(9, rules),
            Some(Interval { start: 0, end: 9 })
        );
    }

    #[test]
    fn only_a_low_score_can_confirm_the_first_low_position() {
        for min_gap in [4, 8] {
            let rules = Rules { min_gap, ..RULES };
            let mut detector = Detector::default();
            assert_eq!(detector.observe(0, 1.0, rules), None);
            assert_eq!(detector.observe(4, 0.0, rules), None);
            assert_eq!(detector.observe(8, 0.5, rules), None);
            assert_eq!(
                detector.observe(12, 0.0, rules),
                Some(Interval { start: 0, end: 4 })
            );
        }
    }

    #[test]
    fn a_cancelled_gap_cannot_shorten_a_later_gap() {
        let rules = Rules {
            min_gap: 2,
            ..RULES
        };
        let mut detector = Detector::default();
        assert_eq!(detector.observe(0, 0.9, rules), None);
        assert_eq!(detector.observe(2, 0.1, rules), None);
        assert_eq!(detector.observe(4, 0.75, rules), None);
        assert_eq!(detector.observe(6, 0.1, rules), None);
        assert_eq!(
            detector.observe(8, 0.1, rules),
            Some(Interval { start: 0, end: 6 })
        );
    }

    #[test]
    fn a_discarded_event_does_not_extend_the_next_one() {
        let rules = Rules {
            min_duration: 5,
            ..RULES
        };
        let mut detector = Detector::default();
        assert_eq!(detector.observe(0, 1.0, rules), None);
        assert_eq!(detector.observe(5, 0.0, rules), None);
        assert_eq!(detector.observe(10, 1.0, rules), None);
        assert_eq!(detector.observe(15, 0.5, rules), None);
        assert_eq!(
            detector.finish(16, rules),
            Some(Interval { start: 10, end: 16 })
        );
    }

    #[test]
    fn partial_last_cell_uses_the_same_strict_minimum() {
        let rules = Rules {
            min_duration: 4,
            ..RULES
        };
        let mut detector = Detector::default();
        assert_eq!(detector.observe(0, 1.0, rules), None);
        assert_eq!(
            detector.observe(5, 0.0, rules),
            Some(Interval { start: 0, end: 5 })
        );
        assert_eq!(detector.observe(10, 1.0, rules), None);
        assert_eq!(detector.finish(14, rules), None);
    }

    #[test]
    fn equal_thresholds_include_both_extremes() {
        for threshold in [0.0, 1.0] {
            let rules = Rules {
                start_threshold: threshold,
                end_threshold: threshold,
                ..RULES
            };
            let mut detector = Detector::default();
            assert_eq!(detector.observe(0, threshold, rules), None);
            assert_eq!(detector.observe(1, threshold, rules), None);
            assert_eq!(
                detector.finish(2, rules),
                Some(Interval { start: 0, end: 2 })
            );
        }
    }

    #[test]
    fn distances_at_the_coordinate_limit_do_not_wrap() {
        let rules = Rules {
            min_gap: u64::MAX,
            min_duration: u64::MAX - 1,
            ..RULES
        };
        let mut detector = Detector::default();
        assert_eq!(detector.observe(0, 1.0, rules), None);
        assert_eq!(detector.observe(1 << 63, 0.0, rules), None);
        assert_eq!(
            detector.finish(u64::MAX, rules),
            Some(Interval {
                start: 0,
                end: u64::MAX
            })
        );

        let mut detector = Detector::default();
        assert_eq!(detector.observe(0, 0.0, rules), None);
        assert_eq!(detector.observe(u64::MAX - 1, 1.0, rules), None);
        assert_eq!(detector.finish(u64::MAX, rules), None);
    }
}
