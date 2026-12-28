# Event boundaries

An interval includes its start and excludes its end. Both coordinates count
positions from zero on the original series. A score at index `i` describes the
positions starting at `i × step` up to the next step or the declared length,
whichever comes first. An empty series takes no scores.

## Decide when an event ends

An event starts when a score reaches the upper threshold. The first score
below the lower threshold marks a possible end. A low score confirms that end
when its distance from the first low score reaches the minimum gap. A score
between the thresholds leaves the decision open. A score at or above the
upper threshold cancels a possible end.

Only a confirmed end of the series closes a remaining event at the declared
length. Ending a block never has that effect.

## Keep decisions reversible

Reject an event whose real length is less than or equal to the minimum.
Only retained events share space. Each neighbor may use at most half the
gap, rounded down. An odd position left over stays free. Padding never
extends beyond either end of the series.

For a length of 17, step of 6 and scores `[0.9, 0.1, 0.9]`, take thresholds
of 0.7 and 0.3 with no gap delay. The two intervals are `[0, 6)` and
`[12, 17)`. A strict minimum of 5 removes the second. With a minimum of 4,
both survive and padding of 4 yields `[0, 9)` and `[9, 17)`. The shared
boundary does not reveal where either original event ended or began.

## Recover after rejection

A block starts at a zero-based score index. Its
identity, grid, rules, starting index, length and values must be valid
before any part takes effect. An empty block at the expected index of an
open series has no effect. Rejection preserves the pending interval and
all previously accepted input.

A premature request to finish leaves the series open. Successful completion
is final. A returned interval is stable, but only a successful finish proves
that the entire series was received.
