# score-intervals

Convert a sequence of scores into exact, non-overlapping event intervals.
Feed the whole sequence or send it in consecutive blocks. Boundaries stay
on the original integer grid, including the last partial step.

- **Correct a rejected block in place.** A bad index, changed series or
  invalid score leaves all accepted state intact.
- **Keep only the state you need.** Stream completed events with bounded
  state, or retain the original intervals to adjust padding later.
- **Share gaps without merging events.** Short events are removed before
  neighbors divide the available space.

This Rust crate has no third-party dependencies. It requires Rust 1.85 or
later. No registry release has been published.

## Select events

A series of length 17 with a step of 6 has three cells of lengths 6, 6 and
5. A strict minimum of 4 keeps both high-scoring cells in this example.

```rust
use score_intervals::{Rules, Series, Spec};

fn main() -> Result<(), score_intervals::Error> {
    let series = Series {
        id: 8, revision: 1, channel: 0, length: 17, step: 6,
    };
    let rules = Rules {
        version: 1,
        start_threshold: 0.7, end_threshold: 0.3,
        min_duration: 4, min_gap: 0,
    };
    let spec = Spec::new(series, rules)?;
    let selection = spec.select(&[0.9, 0.1, 0.9])?;
    let original = selection.intervals();
    assert_eq!(original[1].duration(), 5);

    let expanded = selection.padded(4)?;
    assert_eq!(expanded[0].end(), 9);
    assert_eq!(expanded[1].start(), 9);
    assert_eq!(expanded[1].end(), 17);
    Ok(())
}
```

The originals are `[0, 6)` and `[12, 17)`. A strict minimum of 5 would
remove the second one. [Boundary rules](docs/boundaries.md) explain when
an event ends and how the gap is shared.

## Process blocks

Use `Session::new(spec, padding)` to keep constant internal state between
blocks. Choose `Session::retaining(spec, padding)` to store one original
interval per accepted event.
The same three scores can be split into two blocks.

```rust
use score_intervals::{Rules, Series, Session, Spec};

fn main() -> Result<(), score_intervals::Error> {
    let series = Series {
        id: 8, revision: 1, channel: 0, length: 17, step: 6,
    };
    let rules = Rules {
        version: 1,
        start_threshold: 0.7, end_threshold: 0.3,
        min_duration: 4, min_gap: 0,
    };
    let spec = Spec::new(series, rules)?;
    let mut session = Session::retaining(spec, 4)?;
    let mut events = session.push(spec, 0, &[0.9])?;

    // Score 1 is missing. The rejected call does not advance the cursor.
    assert!(session.push(spec, 2, &[0.9]).is_err());
    assert_eq!(session.next_index(), 1);
    events.extend(session.push(spec, 1, &[0.1, 0.9])?);
    events.extend(session.finish(spec)?);
    assert_eq!(events.len(), 2);

    let kept = session.selection().unwrap();
    assert_eq!(kept.padded(0)?, kept.intervals());
    Ok(())
}
```

Always collect the results of both `push` and `finish`. A returned event
is final. Successful completion also confirms that the series is complete.
Each block must supply the specification that belongs to its scores.
The sender is responsible for the accuracy of these identifiers.

A session rejects a changed series or policy, an unexpected score index
and any block containing a non-finite score or a score outside `[0, 1]`.
The entire block remains unconsumed. Padding is in whole positions and
can be at most `u64::MAX / 2`.

## Check a source checkout

Run `cargo test --locked` for unit tests, integration tests and examples
in the API documentation. The two README examples are standalone Rust
programs. See the contributing guide in the repository for the review
process.

## License

The crate uses [Apache-2.0](LICENSE). The repository's Graphvon materials
retain their separate MIT license.
