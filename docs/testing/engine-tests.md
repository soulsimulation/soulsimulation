# The engine's tests in CI

The legs that build and test `v2/`, and the tests of record. One test on your machine: [testing](../testing.md#unit-tests-and-typecheck).

## Engine v2

Eleven parallel CI legs build and test the Rust workspace under `v2/` with `v2/tools/ci.sh <leg>`,
on the toolchain `v2/rust-toolchain.toml` pins, with a cargo cache keyed on that file and `v2/Cargo.lock` (every cargo build in `ci.yml` keeps line numbers only,
`CARGO_PROFILE_DEV_DEBUG=line-tables-only`, which the key's `lt` names, so the target and the cache stay small, #8947; every leg
restores it; `v2-rust` saves it on main, on a miss: an entry saved from a pull request would evict main's); they skip the pnpm install. `v2-rust` runs the small Node checks
and every package's tests but sim's and worldd's; `v2-sim` (with Clippy, the format check and the other rules that build nothing) and `v2-worldd` run those two packages' tests, all but
worldd's `tests/edit_served.rs`, which runs in three parts, every third test of its list each, as `v2-worldd-edit-0` to
`-2` (31 to 39 minutes in one job on 21 Dec, #9266; in two, 33 to 44 on 29 Dec, and past the 45-minute limit on a slow runner, #12154), and worldd's long test files (`v2/tools/ci.sh`
`WORLDD_LONG`, about 16 minutes on 7 Dec), which run as `v2-worldd-long` (#6793), and its slow ones (`WORLDD_SLOW`,
about 19 minutes on 20 Dec: with them `v2-worldd` took 42 to 44 of its 45 minutes), which run as `v2-worldd-slow`
(#8947). A new test file runs in `v2-worldd`; one that takes minutes there moves to a list by its time in that job's
log. The tests that fill a disk are
`#[ignore = "needs a small file system …"]`, so a plain `cargo test` counts them as ignored, never as passed; `v2-worldd`
runs them by that reason, each on a 64 MiB file system `ci.yml` mounts for it, and fails if one is missing or any of
them did not run (#8759). A test over about 5 minutes is
`#[ignore = "nightly: …"]` and runs only in the daily full run and a manual full run (`v2/tools/ci.sh` `full`, by name,
on two legs of their own, `v2-worldd-nightly` and `v2-worldd-nightly-storeys`, which only those runs have and which
share them, each test on one): on the first, among others, the joined build of a bay
in seven variants and the shade (`edit_served/member_variants.rs`, #6503), each of which writes a row (places, joints,
leaves, longest stop with no reason published, ticks with a body over loose stock) to the run's summary and, on a red
run, to the "Nightly battery" comment. An edit_served test marked `#[ignore = "gap: #n"]` fails for that open issue and
does not run; it has a row there too, NOT PROVED with the issue's number, so a green leg is not every build proved. No test
only reports: a leg that runs a test fails with it, and a red full run comments on the "Nightly battery" issue, naming each
job that failed or was cut off at its time limit (`.github/scripts/nightly-report.mjs`, #9136). Thirteen more legs only those runs have, and a pull request that changes Eden's template (#10448), `v2-facts-sim-0` to `-4`, `v2-facts-worldd-0` to `-6` (`ci.sh facts-<crate>-<k>`:
sim's each every fifth chosen test, worldd's first five each every fifth of `tests/eden.rs`, its last two the other test programs; each builds only the
programs it runs, #11154) and `v2-facts-tools` (the tools' crates' facts tests, #7648), so each leg keeps about 15 minutes under the 45-minute limit on a hosted runner;
#6365), export Eden's (with Eden's map for worldd's, so each thing names its entry), the Mars camp's and the Mars campus's facts files with
`v2/tools/import-eden/export/export.ts` (so they run the pnpm install) and run every test whose ignore reason starts
`needs … facts`, chosen by that reason and checked by count; a measure starts its reason `a measure:` and stays out, and
a test that fails is set aside as `fails: #<issue>, …` with its issue open. Each writes "facts tests: N ran, M set aside"
to the job summary. On those runs only, `v2-worldd-slots` runs `tests/slot_exits.rs`'s served tests, `#[ignore]`
for their own world each, one at a time (about 14 minutes; #5695; on `v2-worldd` they took it past 45 minutes, #6793), and `v2-speed-bars` asserts the
wall-clock bounds in release (a miss warns; on `v2-client` their build took it to 45 minutes, #5540).
`v2-wasm` compares WASM with native answers. `v2-optimised` runs the steps that build in release: the body presets, the
Eden showcase plans and the entries runner (#9490). `v2-client` drives the pinned client through pairing, movement and
owner messages. It also tests the served-set switch, calendar, climbing, ground walking and speech
(`v2/client/served/`). The [client repository's served-world suite](https://github.com/soulsimulation/soul/blob/main/served/e2e/world.test.mjs)
covers the client source across a world restart. Together the v2 legs
run exactly what `ci.sh` with no argument runs, and `ci-ok` needs each leg that ran. Each leg is picked by its own
inputs (`V2_PATHS` in `.github/scripts/ci-scope.mjs`), in pull request and merge group runs alike, and every leg by a
full-scope run. Changes to shared engine inputs pick the engine legs. The client pin selects `v2-client` and
the client pick-up check. Other client and page inputs can also select `v2-rust`, the hatch tests in `v2-sim`,
or `v2-wasm` for the pinned client compatibility source. The Rust legs have no path selection for `v2/docs`.
A change only under `v2/` runs v2 legs
alone, has scope `none` in the path map (no walk, bundle or conformance tests) and is T1, its docs included. The
publication check and the secret scanner always apply. Later tasks add their steps to a leg in `v2/tools/ci.sh`, not new jobs.

## Served-world end-to-end

The pinned-client walk and owner-message tests run against built world, gateway and
directory programs in `v2-client`. The client repository runs its own served-world suite on changes to the client.

<a id="object-state"></a>
## Object state: the test of record

`v2/crates/worldd/tests/visible_state.rs` (#5436, in the
`v2-worldd` leg, about 45 s) is the test of record for a thing's state: on a served N2 world with the library's own
entries, a Soul switches a desk lamp on, opens a door and switches a screen on; each field is read under the thing's id,
kept over a restart from the log, and switched back by the restarted world (which its entry allows only from on). Then
the lamp, lit, is carried into another room and set down, and is there and lit after a second restart. What the page
draws of the same three (lit and unlit, open and shut, on and off, held while carried, again after a reload) is judged
by looking, on a local Eden; the pull request names the stills.
