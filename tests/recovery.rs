use score_intervals::{Error, Event, Interval, Rules, Series, Session, Spec};

type Span = (u64, u64);

fn specification(length: u64, step: u64, min_duration: u64, min_gap: u64) -> Result<Spec, Error> {
    Spec::new(
        Series {
            id: 41,
            revision: 9,
            channel: 2,
            length,
            step,
        },
        Rules {
            version: 12,
            start_threshold: 0.75,
            end_threshold: 0.25,
            min_duration,
            min_gap,
        },
    )
}

fn bounds(interval: Interval) -> Span {
    (interval.start(), interval.end())
}

fn spans(intervals: &[Interval]) -> Vec<Span> {
    intervals.iter().copied().map(bounds).collect()
}

fn unpadded(events: &[Event]) -> Vec<Span> {
    events
        .iter()
        .map(|event| {
            assert_eq!(event.padded(), event.core());
            bounds(event.core())
        })
        .collect()
}

fn assert_open_at(session: &Session, spec: Spec, index: u64) {
    assert_eq!(session.spec(), spec);
    assert_eq!(session.next_index(), index);
    assert!(!session.is_finished());
    assert!(session.selection().is_none());
}

#[test]
fn a_late_invalid_score_preserves_the_possible_end_and_prior_output() -> Result<(), Error> {
    let spec = specification(39, 4, 0, 1)?;
    for confirm_gap in [true, false] {
        let mut session = Session::retaining(spec, 0)?;
        let early = session.push(spec, 0, &[1.0, 0.0, 0.0, 1.0, 0.0])?;
        assert_eq!(unpadded(&early), [(0, 4)]);

        // The valid prefix of this rejected block could close two more events.
        for position in [4, 2, 0] {
            for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.5, 1.5] {
                let mut block = [0.0, 1.0, 0.0, 0.0, 1.0];
                block[position] = invalid;
                assert!(session.push(spec, 5, &block).is_err());
                assert_open_at(&session, spec, 5);
            }
        }
        assert!(session.finish(spec).is_err());
        assert_open_at(&session, spec, 5);

        // Only the first replacement score determines whether the gap at 16 survives.
        let first = if confirm_gap { 0.0 } else { 0.75 };
        let corrected = session.push(spec, 5, &[first, 1.0, 0.0, 0.0, 1.0])?;
        let expected: &[Span] = if confirm_gap {
            &[(12, 16), (24, 28)]
        } else {
            &[(12, 28)]
        };
        assert_eq!(unpadded(&corrected), expected);
        assert_open_at(&session, spec, 10);
        assert_eq!(unpadded(&session.finish(spec)?), [(36, 39)]);

        let mut all = vec![(0, 4)];
        all.extend_from_slice(expected);
        all.push((36, 39));
        let saved = session.selection().expect("completed selection");
        assert_eq!(saved.spec(), spec);
        assert_eq!(spans(saved.intervals()), all);
    }
    Ok(())
}

#[test]
fn rejected_addresses_and_premature_finish_leave_the_series_open() -> Result<(), Error> {
    let spec = specification(34, 7, 0, 0)?;
    let mut session = Session::new(spec, 0)?;
    assert!(session.push(spec, 0, &[0.0, 1.0])?.is_empty());

    assert!(session.push(spec, 3, &[1.0, 0.0]).is_err());
    assert!(session.push(spec, 0, &[0.0, 1.0]).is_err());
    assert!(session.push(spec, 1, &[1.0, 0.0]).is_err());
    assert!(session.push(spec, 2, &[0.0, 1.0, 0.0, 1.0]).is_err());
    assert!(session.push(spec, u64::MAX, &[0.0, 1.0]).is_err());
    assert!(session.push(spec, 3, &[]).is_err());
    assert!(session.push(spec, 2, &[])?.is_empty());
    assert!(session.finish(spec).is_err());
    assert_open_at(&session, spec, 2);

    let events = session.push(spec, 2, &[0.0, 1.0, 0.0])?;
    assert_eq!(unpadded(&events), [(7, 14), (21, 28)]);
    assert!(session.push(spec, 5, &[])?.is_empty());
    assert_open_at(&session, spec, 5);
    assert!(session.finish(spec)?.is_empty());
    assert!(session.is_finished());
    assert!(session.finish(spec).is_err());
    assert!(session.push(spec, 5, &[]).is_err());
    assert!(session.push(spec, 5, &[1.0]).is_err());
    assert!(session.is_finished());
    assert_eq!(session.next_index(), 5);
    assert!(session.selection().is_none());
    Ok(())
}

fn reject_foreign_spec(spec: Spec, foreign: Spec) -> Result<(), Error> {
    assert_ne!(spec, foreign);
    assert_eq!(spec.score_count(), foreign.score_count());
    let mut session = Session::retaining(spec, 0)?;
    let tail = [0.0, 1.0, 0.0];
    assert!(session.push(spec, 0, &[0.0, 1.0])?.is_empty());
    assert!(session.push(foreign, 2, &[]).is_err());
    assert!(session.push(foreign, 2, &tail).is_err());
    assert_open_at(&session, spec, 2);

    let events = session.push(spec, 2, &tail)?;
    assert_eq!(unpadded(&events), [(7, 14), (21, 28)]);
    assert!(session.finish(foreign).is_err());
    assert_open_at(&session, spec, 5);
    assert!(session.finish(spec)?.is_empty());
    let saved = session.selection().expect("completed selection");
    assert_eq!(saved.spec(), spec);
    assert_eq!(spans(saved.intervals()), [(7, 14), (21, 28)]);
    Ok(())
}

#[test]
fn equal_score_counts_do_not_establish_identity_or_policy() -> Result<(), Error> {
    let spec = specification(34, 7, 0, 0)?;
    let series = spec.series();
    let rules = spec.rules();
    for changed in [
        Series { id: 42, ..series },
        Series {
            revision: 10,
            ..series
        },
        Series {
            channel: 3,
            ..series
        },
        Series {
            length: 35,
            ..series
        },
        Series { step: 8, ..series },
    ] {
        reject_foreign_spec(spec, Spec::new(changed, rules)?)?;
    }
    for changed in [
        Rules {
            version: 13,
            ..rules
        },
        Rules {
            start_threshold: 0.875,
            ..rules
        },
        Rules {
            end_threshold: 0.125,
            ..rules
        },
        Rules {
            min_duration: 1,
            ..rules
        },
        Rules {
            min_gap: 1,
            ..rules
        },
    ] {
        reject_foreign_spec(spec, Spec::new(series, changed)?)?;
    }
    Ok(())
}

#[test]
fn the_last_partial_step_decides_whether_the_first_event_has_a_neighbor() -> Result<(), Error> {
    let spec = specification(27, 5, 5, 0)?;
    for last in [0.0, 1.0] {
        let mut live = Session::new(spec, 4)?;
        let mut saved = Session::retaining(spec, 4)?;
        for session in [&mut live, &mut saved] {
            let prefix = [0.0, 1.0, 1.0, 0.0, 1.0];
            assert!(session.push(spec, 0, &prefix)?.is_empty());
            assert!(session.push(spec, 5, &[1.0, 0.0]).is_err());
            assert_open_at(session, spec, 5);
        }

        let mut output = live.push(spec, 5, &[last])?;
        assert_eq!(saved.push(spec, 5, &[last])?, output);
        assert_open_at(&saved, spec, 6);
        let tail = live.finish(spec)?;
        assert_eq!(saved.finish(spec)?, tail);
        output.extend(tail);

        let actual: Vec<_> = output
            .iter()
            .map(|event| (bounds(event.core()), bounds(event.padded())))
            .collect();
        if last == 0.0 {
            assert_eq!(actual, [((5, 15), (1, 19))]);
        } else {
            assert_eq!(actual, [((5, 15), (1, 17)), ((20, 27), (18, 27))]);
        }
        assert!(live.selection().is_none());
        let selection = saved.selection().expect("completed selection");
        assert_eq!(
            selection.padded(4)?,
            output
                .iter()
                .map(|event| event.padded())
                .collect::<Vec<_>>()
        );
    }
    Ok(())
}

#[test]
fn rejected_neighbors_do_not_affect_saved_intervals_or_repeated_padding() -> Result<(), Error> {
    let spec = specification(19, 2, 2, 0)?;
    let mut session = Session::retaining(spec, 5)?;
    assert!(session.push(spec, 0, &[0.0, 1.0, 1.0, 0.0])?.is_empty());

    // The first three scores would give the pending event a false neighbor.
    let bad = [1.0, 1.0, 0.0, 0.0, 1.0, f32::NAN];
    assert!(session.push(spec, 4, &bad).is_err());
    assert_open_at(&session, spec, 4);
    let mut events = session.push(spec, 4, &[1.0, 0.0, 0.0, 1.0, 1.0, 0.0])?;
    events.extend(session.finish(spec)?);
    assert_eq!(events.len(), 2);
    assert_eq!(bounds(events[0].padded()), (0, 10));
    assert_eq!(bounds(events[1].padded()), (10, 19));
    assert!(session.finish(spec).is_err());
    assert!(session.push(spec, 10, &[]).is_err());

    let selection = session.selection().expect("completed selection");
    let original = [(2, 6), (14, 18)];
    assert_eq!(spans(selection.intervals()), original);
    assert_eq!(spans(&selection.padded(0)?), original);
    assert_eq!(spans(&selection.padded(1)?), [(1, 7), (13, 19)]);
    assert!(selection.padded(u64::MAX).is_err());
    assert_eq!(spans(&selection.padded(4)?), [(0, 10), (10, 19)]);
    assert_eq!(spans(&selection.padded(0)?), original);
    assert_eq!(spans(selection.intervals()), original);
    Ok(())
}

#[test]
fn large_coordinates_keep_the_last_position_and_never_wrap_padding() -> Result<(), Error> {
    let step = (1_u64 << 53) + 3;
    let spec = specification(step + 1, step, 0, 0)?;
    let selection = spec.select(&[0.0, 1.0])?;
    assert_eq!(spans(selection.intervals()), [(step, step + 1)]);
    assert_eq!(selection.intervals()[0].duration(), 1);

    let max_padding = u64::MAX / 2;
    let step = max_padding + 3;
    let spec = specification(u64::MAX, step, 0, 0)?;
    assert_eq!(spec.score_count(), 2);
    let selection = spec.select(&[0.0, 1.0])?;
    assert_eq!(spans(selection.intervals()), [(step, u64::MAX)]);
    assert_eq!(selection.intervals()[0].duration(), max_padding - 2);
    assert_eq!(spans(&selection.padded(max_padding)?), [(3, u64::MAX)]);
    assert!(selection.padded(max_padding + 1).is_err());
    assert!(Session::new(spec, max_padding + 1).is_err());
    assert!(Session::retaining(spec, u64::MAX).is_err());
    Ok(())
}
