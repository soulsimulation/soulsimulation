# birdseye

Engine v2 V14 (#2659): a top-down picture of every body in a run, good enough to judge a thousand walkers by eye.

1. **A run, as a trace**: the `walkers` bench writes one (`v2/tools/bench/walkers/main.rs`), and so do two of sim's tests, with
   `CARRY_TRACE=<file>` (`v2/crates/sim/src/activity/carry/tests.rs`) and `SEATING_TRACE=<prefix>`
   (`v2/crates/sim/src/activity/seating/tests.rs`).
2. **The view**: open `view.html` in a browser and choose the trace (or drop it on the page), then press Play. It is
   one static file with a 2D canvas, no network and no library. It draws the raw samples at real speed: a dot per body,
   the outlines of the rooms and places, and floors as tabs, with the time shown. A body that has not moved 0.5 m from
   where it last made progress for 30 s is drawn red. A step longer than one tick's walking distance (plus 2 cm of
   rounding) is flagged on the canvas for 10 s and kept in the list on the right.

The trace is a throwaway, written for this view only: it is not T6's encoding, not a contract, and never served.
Little-endian: a `u32` header length, the header (JSON: tick, counts, units, the nodes with their floors, the outlines of
every room and named place), zero bytes to a multiple of four, then per tick `x[n]` and `z[n]` as `i16` centimetres and
`node[n]` as `u8`.
