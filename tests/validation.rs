use score_intervals::{Error, Rules, Series, Session, Spec};

const SERIES: Series = Series {
    id: 0,
    revision: 0,
    channel: 0,
    length: 7,
    step: 3,
};

const RULES: Rules = Rules {
    version: 0,
    start_threshold: 0.75,
    end_threshold: 0.25,
    min_duration: 0,
    min_gap: 0,
};

#[test]
fn reject_invalid_grids_and_thresholds_before_selection() {
    assert_eq!(
        Spec::new(Series { step: 0, ..SERIES }, RULES),
        Err(Error::ZeroStep)
    );
    for (end_threshold, start_threshold) in [
        (-0.01, 1.0),
        (0.0, 1.01),
        (0.5, 0.4),
        (f32::NAN, 0.9),
        (0.1, f32::NAN),
        (f32::NEG_INFINITY, 0.5),
        (0.5, f32::INFINITY),
    ] {
        let rules = Rules {
            end_threshold,
            start_threshold,
            ..RULES
        };
        assert_eq!(Spec::new(SERIES, rules), Err(Error::InvalidThresholds));
    }
}

#[test]
fn empty_and_incomplete_series_have_distinct_results() {
    let empty = Spec::new(
        Series {
            length: 0,
            ..SERIES
        },
        RULES,
    )
    .unwrap();
    assert_eq!(empty.score_count(), 0);
    assert!(empty.select(&[]).unwrap().intervals().is_empty());
    assert_eq!(
        empty.select(&[0.0]),
        Err(Error::ExcessScores {
            remaining: 0,
            received: 1
        })
    );

    let spec = Spec::new(SERIES, RULES).unwrap();
    assert_eq!(
        spec.select(&[]),
        Err(Error::Incomplete {
            expected: 3,
            received: 0
        })
    );
    assert!(spec.select(&[0.0; 3]).unwrap().intervals().is_empty());
    assert_eq!(
        spec.select(&[1.0, -0.1, f32::NAN]),
        Err(Error::InvalidScore { index: 1 })
    );
}

#[test]
fn report_the_expected_index_and_reject_partial_retries() {
    let spec = Spec::new(SERIES, RULES).unwrap();
    let mut input = Session::new(spec, 0).unwrap();
    assert!(input.push(spec, 0, &[1.0]).unwrap().is_empty());
    assert_eq!(
        input.push(spec, 2, &[1.0]),
        Err(Error::UnexpectedIndex {
            expected: 1,
            received: 2
        })
    );
    assert_eq!(
        input.push(spec, 1, &[0.0, f32::NAN]),
        Err(Error::InvalidScore { index: 2 })
    );
    assert_eq!(
        input.finish(spec),
        Err(Error::Incomplete {
            expected: 3,
            received: 1
        })
    );
    let events = input.push(spec, 1, &[0.0, 1.0]).unwrap();
    assert_eq!(events[0].core().end(), 3);
    assert_eq!(input.finish(spec).unwrap()[0].core().duration(), 1);
    assert_eq!(input.finish(spec), Err(Error::Finished));
}

#[test]
fn one_unit_of_gap_requires_another_low_score() {
    let spec = Spec::new(
        SERIES,
        Rules {
            min_gap: 1,
            ..RULES
        },
    )
    .unwrap();
    let closed = spec.select(&[1.0, 0.0, 0.0]).unwrap();
    let resumed = spec.select(&[1.0, 0.0, 1.0]).unwrap();
    assert_eq!(closed.intervals()[0].end(), 3);
    assert_eq!(resumed.intervals()[0].end(), 7);
    assert_eq!(resumed.intervals().len(), 1);
}
