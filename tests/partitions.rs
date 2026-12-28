use score_intervals::{Interval, Rules, Series, Session, Spec};

type Span = (u64, u64);

const BAND: Rules = Rules {
    version: 1,
    start_threshold: 0.75,
    end_threshold: 0.25,
    min_duration: 0,
    min_gap: 0,
};

// Group the high scores by the evidence between each pair. A gap exists
// exactly when the first and last low scores in the intervening range
// are far enough apart. A prefix can prove a gap but cannot prove EOF.
fn reference_cores(spec: Spec, scores: &[f32], complete: bool) -> Vec<Span> {
    let rules = spec.rules();
    let position = |i: usize| i as u64 * spec.series().step;
    let mut highs = (0..scores.len())
        .filter(|&i| scores[i] >= rules.start_threshold)
        .peekable();
    let mut marks = Vec::new();
    while let Some(i) = highs.next() {
        let next = highs.peek().copied().unwrap_or(scores.len());
        let mut lows = (i + 1..next).filter(|&j| scores[j] < rules.end_threshold);
        let end = lows.next().and_then(|first| {
            let last = lows.next_back().unwrap_or(first);
            (position(last) - position(first) >= rules.min_gap).then_some(position(first))
        });
        marks.push((position(i), end));
    }

    marks
        .split_inclusive(|mark| mark.1.is_some())
        .filter_map(|group| {
            let start = group.first()?.0;
            let end = group
                .last()?
                .1
                .or(complete.then_some(spec.series().length))?;
            (end - start > rules.min_duration).then_some((start, end))
        })
        .collect()
}

// Assign each unit of the short series to its unique nearest surviving
// event within reach. A tie leaves the unit free.
fn reference_padding(cores: &[Span], length: u64, padding: u64) -> Vec<Span> {
    cores
        .iter()
        .map(|&core| {
            let mut owned = (0..length).filter(|&x| {
                let distance = |(start, end): Span| x.abs_diff(x.clamp(start, end - 1));
                let d = distance(core);
                d <= padding
                    && cores
                        .iter()
                        .all(|&other| other == core || distance(other) > d)
            });
            let first = owned.next().expect("each event owns its core");
            (first, owned.next_back().unwrap_or(first) + 1)
        })
        .collect()
}

fn bounds(interval: Interval) -> Span {
    (interval.start(), interval.end())
}

fn check_partitions(length: u64, step: u64, scores: &[f32], rules: Rules, padding: u64) {
    let series = Series {
        id: 9,
        revision: 4,
        channel: 1,
        length,
        step,
    };
    let spec = Spec::new(series, rules).unwrap();
    let cores = reference_cores(spec, scores, true);
    let padded = reference_padding(&cores, length, padding);
    let whole = spec.select(scores).unwrap();
    let actual: Vec<_> = whole.intervals().iter().copied().map(bounds).collect();
    assert_eq!(actual, cores, "{spec:?}, scores {scores:?}");
    let adjusted: Vec<_> = whole
        .padded(padding)
        .unwrap()
        .into_iter()
        .map(bounds)
        .collect();
    assert_eq!(
        adjusted, padded,
        "{spec:?}, scores {scores:?}, pad {padding}"
    );
    let expected: Vec<_> = cores.into_iter().zip(padded).collect();

    // Each bit selects one of the interior boundaries as a block end.
    let partitions = 1usize << scores.len().saturating_sub(1);
    for cuts in 0..partitions {
        let mut stream = Session::new(spec, padding).unwrap();
        let mut retained = Session::retaining(spec, padding).unwrap();
        let mut events = Vec::new();
        let mut first = 0;
        for end in 1..=scores.len() {
            if end < scores.len() && cuts & (1 << (end - 1)) == 0 {
                continue;
            }
            let block = &scores[first..end];
            let output = stream.push(spec, first as u64, block).unwrap();
            assert_eq!(output, retained.push(spec, first as u64, block).unwrap());
            events.extend(output);
            assert_eq!(stream.next_index(), end as u64);
            assert!(retained.selection().is_none());

            let confirmed = reference_cores(spec, &scores[..end], false);
            assert!(events.len() <= confirmed.len(), "premature event at {end}");
            if padding == 0 {
                assert_eq!(events.len(), confirmed.len(), "delayed event at {end}");
            }
            first = end;
        }

        let final_events = stream.finish(spec).unwrap();
        assert_eq!(final_events, retained.finish(spec).unwrap());
        events.extend(final_events);
        let observed: Vec<_> = events
            .iter()
            .map(|event| (bounds(event.core()), bounds(event.padded())))
            .collect();
        assert_eq!(
            observed, expected,
            "{spec:?}, scores {scores:?}, pad {padding}, cuts {cuts:b}"
        );
        assert!(stream.selection().is_none());
        assert_eq!(retained.selection().unwrap().intervals(), whole.intervals());
    }
}

#[test]
fn every_partition_across_low_middle_and_high_scores() {
    let levels = [0.125, BAND.end_threshold, BAND.start_threshold];
    check_partitions(0, 3, &[], BAND, 0);
    for n in 1..=5 {
        for mut code in 0..levels.len().pow(n) {
            let scores: Vec<_> = (0..n)
                .map(|_| {
                    let value = levels[code % levels.len()];
                    code /= levels.len();
                    value
                })
                .collect();
            let length = u64::from(n) * 3 - 1;
            for (min_gap, min_duration, pad) in [
                (0, 0, 0),
                (0, 2, 3),
                (1, 0, 0),
                (3, 0, 2),
                (4, 2, 0),
                (6, 0, 1),
                (7, 0, 3),
            ] {
                let rules = Rules {
                    min_duration,
                    min_gap,
                    ..BAND
                };
                check_partitions(length, 3, &scores, rules, pad);
            }
        }
    }
}

#[test]
fn equal_thresholds_and_adjacent_scores() {
    for threshold in [0.125_f32, 0.625, 1.0] {
        let below = f32::from_bits(threshold.to_bits() - 1);
        let rules = Rules {
            start_threshold: threshold,
            end_threshold: threshold,
            ..BAND
        };
        let scores = [below, threshold, below, threshold, below];
        check_partitions(18, 4, &scores, rules, 3);
        check_partitions(
            18,
            4,
            &scores,
            Rules {
                min_gap: 1,
                ..rules
            },
            0,
        );
    }
}

#[test]
fn a_partial_last_step_changes_which_neighbors_share_padding() {
    let scores = [0.9, 0.1, 0.9];
    for min_duration in [4, 5] {
        let rules = Rules {
            start_threshold: 0.7,
            end_threshold: 0.3,
            min_duration,
            ..BAND
        };
        check_partitions(17, 6, &scores, rules, 4);
    }

    // The same prefix leaves two possible right edges for the first event.
    let rules = Rules {
        min_duration: 5,
        ..BAND
    };
    for last in [0.125, 0.875] {
        let scores = [0.875, 0.75, 0.125, 0.75, last];
        check_partitions(23, 5, &scores, rules, 4);
    }
}
