# The gates: walk, crowd, bundle, controls, conformance

Open the one your change can move, or the one that is red. Which change needs which: [testing](../testing.md#what-to-run-when).

## Walk gate

Walkability is a release invariant (#7805). `v2/tools/walk-gate` judges each committed template's world
(`worlds/templates`) as `worldd serve` judges it at its start, by the engine's own rules: the walk map from the
world's entry, the seats and beds it places, the body classes that can take each, and the walk points no body
reaches. Height admission uses the standard build's standing reach and the same `sim::slots::check_place_reach`
predicate as a real slot take; a possible line of holds is judged by its lowest hold, so success does not assert
that the whole climb is usable. Moving slots are judged at their engine-defined boarding stops. Per place (a root
thing: a building, a bench on the lawn) it counts things sealed off from the entry, forms with no place to stand, things no walk can end at, floating root things, seats and beds no body can use, and ones more than 1 m below the ground they are taken from (a boat under a high deck); one-way
places are counted too, and are 0 by construction (the walk map crosses every link both ways). The gate fails when any
place is worse than `v2/tools/walk-gate/baseline/`, naming the place and what is new.

```sh
node v2/tools/walk-gate/walk.mjs                            # export, walk and compare every template (about 3 minutes)
node v2/tools/walk-gate/walk.mjs --template mars-camp,pond-village
node v2/tools/walk-gate/walk.mjs --write                    # accept a deliberate change as the new baseline
node --test v2/tools/walk-gate/walk-gate.test.mjs           # the gate, and the faults it plants
```

It needs cargo and the workspace's packages (the facts are the repository's own export). It runs on a pull
request that changes a file under `worlds/templates/` (job `v2-walk`, about 7 minutes), on the nightly's `facts-sim-2`
leg (`v2/tools/ci.sh`, step `walk-gate`). A baseline change, better or
worse, is in the same pull request as the change that moves it, with one line saying why. A change of Eden's own template
also runs every test that reads its facts (the jobs `v2-facts-*`, up to half an hour side by side).

## Crowd gate

`v2/tools/bench/crowd-gate/run.sh [--fast]` serves Eden in lockstep in one process, with standard, medium and
large bodies (5 : 5 : 1), and runs four scenes of ten world-minutes (`mingle-24`, `event-60`, `indoors-12`, and
`gather-50`: 10, 35 and 5 bodies all called to one place, twice) over three
seeds (`--fast`: one). It prints a table per scene against absolute bars (answers, stalls, stuck orders, bodies too
close at rest and walking, walked length, sunk or off-ground bodies, the same digest twice) and one line,
`crowd-gate: PASS` or `crowd-gate: FAIL`, and writes `.local/crowd-gate/crowd-gate.json`. It needs Eden's facts
(`node v2/tools/import-eden/export/export.ts --map content/worlds/eden/map.json`), so it is a local and nightly
command, not part of a pull request's `ci`.
The bars live in `v2/crates/worldd/tests/acts/crowd_gate.rs`; one changes only with one line saying why.

Every night (`v2-crowd-gate`, a leg of its own) it runs three seeds; the table is in the run's summary and the report is
the run's artifact `crowd-gate-<run>`. The leg does not fail for a bar that main misses already: it lists it as missed.
It fails when the run did not finish, a scene or a bar is missing, the world had a fault, or a figure is over its limit in
`v2/tools/bench/crowd-gate/limits.json` (`check.mjs`). A limit is what the three worst of many recorded seeds
give together on one commit of main: the run is deterministic, but any change to the walk sends every body another way,
as another seed does. Bodies too close at rest in `event-60` are rare, about one pair in two seeds, so three seeds say
little of them: that bar is counted over twenty, and its limit is set by hand with its reason beside it, not from the
three worst. How long such pairs stood so is reported, with no limit yet. Most of them are a pause in passing. Those
where neither has an order left stay so until the next one, so they have a bar of their own from the same runs, and none
is allowed. The first bar in `event-60` is
counted over the same twenty. It has four figures, for they are not equally bad: walks that never got an answer (none is
allowed, in any scene; a walk whose time is not up when the run ends is not counted), how many seconds too late the late ones
came, all together, how late the latest one alone was, and Souls who were told but did not get 5 m away at the end. Its
limits are set by hand, but in `indoors-12`, where nobody is late. The leg's runs go side by side, four at a time.
A limit is never under the bar itself, so a bar main meets fails the leg only when it is missed.
A change that makes a figure better records new limits in the same pull request (`check.mjs --record`). Every bar is
read in world time from the log, so the machine's speed moves none of them; the tick's wall time (`tick p99`) does
depend on the machine, and nothing judges it.

- A walking or crowd pull request quotes the gate's table before and after the change.
- A walking issue is filed only for a gate FAIL, or for a Soul stuck on a real or served world.

## Going back to the live release

A release that goes wrong is taken back by putting the engine before it back; the worlds stay as the new one wrote them.
So every night `v2-goes-back-0` to `-4` (`v2/tools/ci.sh goes-back-<k>`, #11651) run the served tests and keep each world
they leave, and start every one of them on the live release's engine, from its world kit (`v2/tools/live-worldd.sh`: the
repository's latest release, no version in the code). A world has to start, run on for two seconds and let somebody walk
0.4 m, or get up where everybody sits or lies. One that engine refuses and this build goes on with is red, by the name of
the test that made it, with the engine's last words (`v2/crates/worldd/tests/edit_served/goes_back.rs`); so is a run in
which nobody walks anywhere. A change that writes something new into a world needs nothing here but the served test it
has anyway. What no served test does is not seen, and a value the live engine reads as something else is seen only where
the world then stops or nobody can walk.

## The stair under load

Every night (on `v2-worldd-nightly`) `i9251_a_hundred_seeds_of_the_stair` (`v2/crates/sim/tests/turns.rs`) has a hundred
walkers change places over one stair while one more stands on it, a hundred times. The run's summary says how many of
the ten thousand arrive and how many rest by the stair's ends; the leg fails under 9800. Every pull request runs ten of
the seeds, as a guard against a collapse only (950 of a thousand): ten seeds swing by some tens with any change to the
walk.

## Bundle gate

`tools/test-harness/bundle-budget/` measures the web build's code chunks (keyed by name without the content hash, raw
and gzip) against the reviewed `baseline.json`. It fails when a chunk or the total grows by 10 % or more beyond a small
slack, or when a large new chunk appears.

```sh
node tools/test-harness/bundle-budget/budget.mjs --build --check     # build apps/web, compare, exit 1 on offenders
node tools/test-harness/bundle-budget/budget.mjs --build --write     # accept a deliberate change
```

The gate never writes the baseline; only a reviewed commit does.

When the baseline follows a change:

- A pull request that changes the size of a file noticeably updates that file's line itself, and says why in one line.
- The total moves together with the lines. A total left behind says nothing about the page.
- A saving lowers the baseline at once, so that nobody uses up the room unseen.
- A line or the total goes up only to what the joined page measures, with a maintainer's yes. It is never raised as room
  to fill.
- When two branches clash in the baseline, build the joined page and measure again. Adding up the two is wrong.

The comparison runs in the CI job `types-web`, on the build it already makes, so growth fails `ci-ok` on the
PR that causes it. A PR that changes only the baseline or the budget tool also selects
`types-web`.

## Controls gate

`tools/test-harness/e2e-controls/controls.mjs` opens every moved world's page (`/w/<slug>/` whose config carries
`v2Stream`) in headless Chromium and clicks each main header control. Time: the header's one time control is the pill
(it must read "Live", with no other time control beside it); every time control is pressed in the panel it opens: Pause
(the pill reads "Earlier · <clock>" and the clock holds), Play (it runs), Back 1 min (it must land about 60 s earlier
on the same page, never "could not be loaded"), Back again, From the start, Link to this moment (the button says
"Copied"; the link opened in a new tab must show that moment) and Return to live (the pill reads "Live"). Then the
Broadcast menu, the sound switch, Explore, its places, following a Soul from
Explore (a world whose Explore lists no Soul passes that step with "no Soul listed in Explore: nothing to follow"),
New Soul (the dialog opens; nothing is submitted) and Sign in (a sign-in form must appear). A world fails on a
failed step, any console error, or any 4xx/5xx answered by the page's own origin; the `ALLOW` list in the script is
empty. Two kinds of 404 pass. One is a file of the world's own (`/w/<slug>/v2/uploads/1220…`) that its creator took away:
a moment of the past still asks for it. The world as it is now is asked who names the file, on a page of its own opened
live, 170 s at most in all. Nobody names it: a note. Somebody does, or nobody could be asked: the step fails
(`settleUploads`). The other 404 that passes: a world still for days has no history index for those days, and the page's walk asks for each on its way back to
the newest day that has one (v2/docs/archive.md rule 8): such a 404 passes when the page found an index on the nearest
day it read below it with every day between read, the day is not after the world's own today, and the world had no
public event that day (its `history/everyone/events/<day>` is not there). A day index missing for a day with public
events, past the world's first day (no index found below) or after its today still fails (`walkBackMiss`).
A moment of the past that comes only after the old limit (25 s, 45 s in the link's tab), while the page
said it was loading, passes with a note too. Notes are in the log, in `summary.json` (`notes`) and in the run's warnings.
A world whose `load` step fails has nothing to click: its remaining steps are not run and
are reported as `skipped-after-load-failure`, which fails the world as a failed step does. A page that loses its WebGL
context (`webglcontextlost` on a connected canvas) that the page did not release itself (a page's own
`WEBGL_lose_context.loseContext()`, as when the arrival light ends, is not a loss; #7106) fails its world with one line, "the GPU runner lost the WebGL
context (<slug>, during "<step>")", in place of the step timeouts that follow (the rest are
`skipped-after-webgl-context-lost`): a runner fault, not a code fault; in the release it is also the job's error
annotation. Site probes: `POST /v1/account/view-token` with no token is 401, `GET /w/<slug>/v1/me` is
401, `/mars-assets/static-manifest.json` is 200. It only clicks: it never submits a form or signs in, so run it against
production any time:

```sh
node tools/test-harness/e2e-controls/controls.mjs                       # production, every moved world
node tools/test-harness/e2e-controls/controls.mjs --slugs eden --origin https://soul.game --out .local/e2e-controls/now
```

It writes `<out>/<slug>/verdict.json`, one screenshot per step and `<out>/summary.json` (default out
`.local/e2e-controls/<time>`), and exits 1 on any failure. Playwright comes from `apps/web` (`SHIP_PLAYWRIGHT_FROM`
points elsewhere; `SHIP_GPU=<label>` launches with that hardware GL renderer). In a release it is the `controls` job of
`release.yml`, on a `souls-timed` runner's GPU as the eyes job (a hardware renderer or nothing: on a hosted runner's
SwiftShader the page draws at about 2 fps and the walk never finished), after the activation and the engine move,
and `publish` needs it: a failure publishes nothing and the summary gives the rollback. `eyes_only=true` runs it alone
against the live site.

## Conformance

`packages/conformance` bakes, places and furnishes every core library def revision at its parameter endpoints and
checks its geometry budgets. Known failures are pinned by exact def hash in `packages/conformance/conformance/*.json`.
A change that alters a def revision fails until a new supplement in that folder re-pins its documented tuples, in the
same change, with the reason in its note and in the folder's README. Never edit an older supplement.

```sh
pnpm --filter @souls/conformance test
node packages/conformance/bin/conformance.mjs --shard 1/4 --out .local/conformance-1.json   # bounded sweep
```
