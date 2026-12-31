# Testing

Souls has five layers of checks. Run the cheapest one that proves your change, and let the proof tier decide what a PR
needs.

| Layer | What | Where it runs |
|---|---|---|
| Unit and typecheck | `node --test` suites per package, `tsc` per package | your machine, CI |
| Gates | walk, bundle, conformance | your machine (focused), CI, the remote gate |
| Browser e2e | the local smoke (`node e2e/local-smoke.mjs`) and Markdown scenarios against an isolated client fixture | your machine, CI |
| Remote gate | the complete suite for a release head: CI's result at the exact commit for the steps CI runs, Modal for the rest | the release workflow |
| Playtests | coding agents play Souls and gods in a fake-mind world, reviewed by agents | a quiet machine or a cloud session |

All of them use fake minds and isolated data directories. None touches production.

## Unit tests and typecheck

Every world runs on the new engine, `v2/` (Rust: `worldd`, `gatewayd`, `directoryd`, the page's replica). Its checks:

```sh
v2/tools/ci.sh quick                         # before each push of a v2/ change: format, Clippy, the small checks
(cd v2 && cargo test -p gatewayd)            # one crate's tests
(cd v2 && cargo test -p worldd --test <file>)  # one test file
```

`v2/tools/ci.sh <leg>` runs one CI leg as CI does ([CI window](#ci-window)). The rest of the repository is TypeScript
and JavaScript:

```sh
pnpm typecheck                               # every package (tsc --noEmit)
node --test tools/world-launcher/agents-relay.test.mjs   # one file
node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/WorldEntityLayer.water.test.ts   # one web file, as CI runs it
pnpm test:mars                               # the legacy Mars runtime's regression suite (mars/viewer/engine)
pnpm test:client                             # the client-eval suite (the legacy client's tests no longer run, #1754)
pnpm test                                    # everything (slow; prefer the focused forms)
```

The Pip authoring example's renderer test is manual, not part of CI: it needs pulled media and loads renderer code
with parameter properties, so run `node --experimental-transform-types --test tools/body-authoring/robot/robot.test.mjs`
when you change `tools/body-authoring/robot/` or the humanoid renderer it fits.

Web unit tests (`apps/web/src`, `apps/web/test`) run in CI through `tools/test-harness/web-suite.sh`, all of them, with
the web loader: it gives the page a `location` and stands in for Vite's `import.meta.glob`. Without it, some layer tests
fail at import under a bare `node --test`; that is not a failure of the code. CI runs the suite in four parallel legs,
`web-0` to `web-3` (`web-suite.sh <leg>`), split by measured seconds per file as the launcher legs are
(`.github/scripts/test-legs.mjs`, #8363); with no leg the script runs everything, as the remote gate does.

`pretest` checks that the media the tests read is in place (`pnpm assets:pull` fixes it). Server tests run with
`--test-concurrency=1`. Prefer `node --test` on the files you touched while iterating; the full suite belongs to CI
and the remote gate.

### The Soul client file

`tools/world-launcher/soul/eden.mjs` is served and copied as one file, so `inline.mjs` inlines the client's modules
(the `MODULES` it lists: `soul/*.mjs` and `packages/form-rules/src/rules.ts`) into generated blocks of it. **A pull
request does not carry the rebuilt file.** Edit the module (or eden.mjs's own code outside the blocks) and leave the
blocks as they are, so two PRs that change form rules never collide on eden.mjs. Who builds it:

- **CI**: every `qualify` job runs `node tools/world-launcher/soul/inline.mjs` before its checks, so PR, merge-group
  and main runs test the client built from that head. A module that cannot be inlined fails the job, and the launcher
  test `inline: inline.mjs builds eden.mjs from its modules` checks the same locally.
- **Main**: `eden-sync.yml` runs after each push to main that touches a module. When the committed copy is stale it
  opens one pull request carrying only the rebuilt file (branch `bot/eden-sync-<sha>`, labelled `merge:ready`), so
  checkouts, tools and local worlds that read eden.mjs from git catch up within a queue cycle.
- **Stamp**: the same sync pull request stamps the client when it changed since the last release
  (`release-client.mjs stamp`), and release.yml refuses a head whose copy is stale or unstamped (`release-client.mjs
  check`), so the client a world serves
  (`/eden.mjs`, and `upgrade` on users' machines) always matches the rules the release runs.

Locally, run `node tools/world-launcher/soul/inline.mjs` before running tests that load eden.mjs after a module
change. Then leave the rebuilt blocks out of your commit: `git checkout tools/world-launcher/soul/eden.mjs` when you
did not edit eden.mjs's own code, or `git add -p` it when you did. `inline.mjs --check` says whether a copy is
current.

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
node --test v2/tools/walk-gate/walk-gate.test.mjs           # the gate, and the faults it plants (V3-walk, nightly)
```

It needs cargo and the workspace's packages (the facts are the repository's own export). It runs on a pull
request that changes a file under `worlds/templates/` (job `v2-walk`, about 7 minutes), on the nightly's `facts-sim-2`
leg (`v2/tools/ci.sh`, step `walk-gate`) and as the release gate's V3-walk. A baseline change, better or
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

The comparison runs in two places: the CI job `types-web`, on the build it already makes, so growth fails `ci-ok` on the
PR that causes it; and V3-bundle in the release gate. A PR that changes only the baseline or the budget tool also selects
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

## Browser e2e

The quick proof that the app works is the local smoke: one command boots an isolated instance (fake minds, dev
sign-in, a data dir under `.local/e2e/`) on a free port, opens the world list and one world in headless Chromium,
checks that a person is drawn with no console errors and no failed requests, writes `summary.json` and screenshots
under `.local/e2e/<timestamp>/`, and stops everything it started.

```sh
PLAYWRIGHT_BROWSERS_PATH="$PWD/.e2e/browsers" pnpm --filter @souls/web exec playwright install chromium   # once
node e2e/local-smoke.mjs --build                 # any free port; --port N or E2E_PORT=N to choose; --clip for a video
```

[testing/e2e.md](testing/e2e.md#local-smoke) has its checks, output and exit codes. The other scenarios in
`e2e/scenarios/` drive an isolated client fixture and write a proof bundle under `.e2e/runs/`; the `e2e` repo skill
runs and authors them.

A page that cannot start (#5604): `node apps/web/test/boot-failure.browser.mjs [--dist apps/web/dist] [--shots]` serves
a built app on 127.0.0.1 with forced faults (the entry missing at the host or the app CDN, the entry throwing, a needed
chunk missing; a world page and the homepage; desktop and the two-phase phone load) and checks that `index.html`'s boot
watch shows its message with a working Try again, and that a slow load, a CDN-to-host fallback, or another module
script failing still opens with no message. The CI `smoke` job runs it after the local smoke.

The check scripts in `apps/web/test` that are not `node --test` files (`*.cpu.mjs`, `*.browser.mjs`, `*.fake0.mjs`)
are listed in `tools/test-harness/web-checks.json` (#6363): `cpu` is run by the web leg (`tools/test-harness/web-suite.sh`,
after the unit tests, one at a time with the web loader; a non-zero exit or a line starting `skip:` fails it), `browser`
by the `smoke` job, and `unrun` names, for each script no job runs yet, the issue that will run or delete it. A new
script goes in one of the three in the same pull request: `tools/test-harness/web-checks.test.mjs` fails on a script
in that folder that is in none of them. Run one by hand with `node --import=./tools/test-harness/web-loader.mjs
apps/web/test/<file>`.

The `browser` scripts other than `boot-failure.browser.mjs` (which runs on every smoke) run nightly, and on a manual
full run of `ci`, in the smoke job's step "Browser checks (nightly)" (#6560): `node tools/test-harness/web-browser-checks.mjs
--except boot-failure.browser.mjs` runs each from the repository root with no arguments and a three-minute limit,
prints one line per script and fails on a non-zero exit, a `skip:` line or a script past its limit. A new browser
script must run that way: no arguments, no world of its own beyond the built page (`apps/web/dist`), Playwright from
`apps/web/package.json`.

### Browser channel

Scripts launch Playwright's own Chromium with `channel: 'chromium'` (the full build in new headless mode), never the
installed Google Chrome (`channel: 'chrome'` or an `executablePath` into Chrome.app). On macOS it draws WebGL on the
hardware GPU (ANGLE Metal); the bare default, the headless shell, falls back to SwiftShader, so always name the
channel. A run that hangs on real Chrome leaves a headless copy of Chrome.app alive; macOS then treats the user's
Chrome as open and shows no window. Install once per Playwright version in use:
`pnpm --filter @souls/web exec playwright install chromium`. `tools/test-harness/browser-channel.test.mjs`
fails on any new real-Chrome launch outside its short allowlist (renderers whose last fallback is Chrome).

## CI window

Since 0.132 (task F1), **every push to a ready (non-draft) pull request runs `ci` once, with no label**:

- **A ready PR** runs `scope`, `repo`, the light `qualify` legs its paths pick and the browser `smoke`, plus the
  separate `security` (gitleaks, path-guard, scrub-guard), `proof` and `changelog` workflows. Labels start no run.
- **A draft** runs `scope` and `repo` only. When its paths select heavier jobs, `ci-ok` fails as "Full CI deferred"
  until it is marked ready for review, which starts a full run. Docs or tools-only drafts are never deferred.
- **The merge queue runs no test again; it compiles the group.** A PR enters only with its required checks green at
  its head, so a `merge_group` run of `ci` skips `scope`, `repo`, `qualify` and `smoke`. Two PRs green alone can still
  combine into code that does not build, so `group-check` compiles the combined code: `cargo check --workspace
  --all-targets --locked` of `v2/` and `tsc --noEmit -p apps/web`, each only when the group changed what it builds
  from (`groupChecks` in `.github/scripts/ci-scope.mjs`). It runs on the runner the repository variable
  `GROUP_CHECK_RUNNER` names, with its toolchain and cargo target kept there, else on a hosted one, and `ci-ok` waits for
  it. The push to main that lands it runs its paths' light set; that, the daily full run and the remote gate are the net
  after merging.
- **`tools/playtest`'s own unit tests** run in the light `playtest` leg when a file under `tools/playtest`, a kind
  (`content/kinds`) or an activity's short file (`content/activities`) changes, and in the daily full run; the few over a minute each run in `playtest-nightly`, daily only. Every `*.test.mjs` there is
  in one of the two, or listed in `LEFT_OUT` in `.github/scripts/playtest-tests.mjs` with why (#6669).
- **`proof-ok` and `fragment` never block.** Both report success on every PR and merge group: no proof tier, journal
  entry, maintainer sign-off or changelog fragment is required. `fragment` logs a warning for a malformed fragment.
- **`contract` names the contracts a PR changes** (`.github/workflows/contracts.yml`, `tools/contracts/check.mjs`): one line
  per contract whose files it touches, with the owner lane; a warning, never a failure, when the description lacks `Contract: C<n>`.
- **The full battery runs daily at 06:23 UTC and before each release, not per change** (Gene, 18 Nov: startup mode,
  merge no slower than lanes implement). No `pull_request` or push run runs the `qualify` legs that `ci-scope.mjs`
  marks `heavy: true` (`packages`, which includes the walk, the `launcher-*` legs, the server shards and the
  `soul-actions-*` legs). They run in the daily scheduled run on main (see CI on main below), in a manual run, and in
  the remote gate before every release. The step summary lists the legs left to the daily run. The decision is
  `lightOnly` in `.github/scripts/ci-scope.mjs`.
- **The launcher and the release tools have light legs (#6362).** `launcher-fast` runs on every change under
  `tools/world-launcher/` (and every full-scope diff): the launcher test files measured under 10 s, `launcher.test.mjs`,
  `cutover.test.mjs` and `create-new-engine.test.mjs`, and any launcher test file the change touches, itself or through
  its source of the same name (`launcherFastFiles` in `ci-scope.mjs`), one at a time, within 10 minutes. A file with no
  measured time runs there only when the change touches it. Runs that keep the `launcher-*` legs leave it out.
  `ops-tools` runs `tools/release`, `tools/ci`, `v2/tools/ops/release` and `v2/tools/ops/proxy`'s tests when those
  folders or the release workflows change, and in the daily run.
- **`ci-ok` says what nothing checked.** The scope job outputs `unscoped`: the changed files no job of this run checks
  (a heavy leg left to the daily run does not count; Markdown, `docs/`, `changes/` and images are left out; the repo
  job's tests count for their sources). `ci-ok` prints them under "changed and checked by nothing", and fails when there
  are some and no qualify job or smoke ran.
- **Kinds' case files run only when they can change.** The `kinds` leg runs `tools/entry/*.test.mjs` and the
  form-rules tests over `packages/form-rules/cases`. Only a change under `content/kinds/`, `packages/form-rules/` or
  `tools/entry/` picks it; a full-scope diff (the lockfile, `.github/`, an unmapped path) does not (`pathsOnly` in
  `ci-scope.mjs`). The daily full run always runs it.
- **A change in a folder whose readers are known runs only the v2 legs that read it** (#9723): `mars/`, worldd's own tests
  and `v2/tools/ops/` (`KNOWN_READERS` in `ci-scope.mjs`). Any other file runs what it did, and one no rule names runs every
  job. `ci-scope.test.mjs` looks for each reader in the code: when it names a new one, find the leg that runs it, then add
  that leg to the folder's or take the file off the list. The sim leg also leaves out the sim crate's tests and the hatch
  (`V2_SKIP`) when nothing they read changed (`NOT_SIM`). The daily full run runs every leg and step.
- **The decoder tests run in the `decoder` leg.** It builds the replica WASM package, sets `SOULS_REPLICA_PKG` and runs
  the two tests that skip without it (`canonical-appearance.test.mjs`, `creator-build.test.ts`), failing if either skips;
  only a change to `v2/crates/replica/`, `v2/Cargo.lock` or those tests' files picks it, and the daily full run (#5744).
- **The Little Martians model tools run in the `floaters` leg** (#8771). `tools/floaters` is an npm package outside the
  pnpm workspace: the leg installs it from its lock file with install scripts off, rebuilds the models from a made-up
  archive, bundles the preview page and runs the policy table. Only a change in that folder picks it, and the daily run.
- **The release bundle is built in the `release-bundle` job** (#6367): the release job's own install
  (`v2/tools/ops/release/prepare.sh`) and `release.sh bundle` with stand-ins for the cargo programs
  (`bundle-check.sh`), so an import the release's install set lacks fails its own PR. A change to what the bundle reads
  or installs picks it (`BUNDLE_PATHS` in `ci-scope.mjs`), and the daily full run; it is light, so drafts run it too.
- **By hand**, `gh workflow run ci.yml --ref <branch> -f pr=<n>` runs a PR's path-scoped CI on its branch, on the branch's
  own `ci.yml`, heavy legs included. It tells you the result, but it doesn't count for the queue.

**Low-risk paths.** When every file a PR or a merge group changes sits under `tools/entry/`, `content/kinds/`,
`content/asks/`, `content/moves/`, `packages/form-rules/`, `docs/`, `changes/`, or is a root `*.md` other than
`AGENTS.md` and `CLAUDE.md`, CI skips the server shards, `latency`, the smoke, `packages` (the walk) and `types-web` (the
bundle). It runs `repo`, `soul-tools` (the one launcher test that reads `content/kinds`, among others), `kinds` (the
entry tests and the form-rules tests). A change under `content/kinds/` also runs `client-cli`, which pins a hash of
Eden's exported facts (#11205). A change under `packages/form-rules/src/` also
keeps `types-web` and the `web-*` legs, because `apps/web` imports it. One file outside the list, or an empty or unreadable diff,
and the usual path map decides; a changelog fragment beside other files selects nothing itself (since 21 Nov; before,
it read as an unmapped path and every PR with a fragment ran every job). `content/kinds` and `content/moves` also run
the v2 legs, which load them. The list is
`LOW_RISK` in `.github/scripts/ci-scope.mjs`. The push to main after a merge selects the same light set.

To merge, enqueue the PR: `gh pr merge <n> --squash` (add `--auto` to enqueue once its checks are green), or label it
`merge:ready` for the merge train, which does the same. The decision is `windowFor` and `windowed` in
`.github/scripts/ci-scope.mjs`.

**CI on main.** A push to main runs the light set its paths pick. Push runs
share one concurrency group, `ci-main`, and a newer push cancels an older one still running, so when merges land
quickly only the newest main commit is tested. The full battery, every leg, runs once a day on main: the scheduled run
at 06:23 UTC (`schedule` in `ci.yml`), in its own group, `ci-daily`, which nothing cancels. A manual run
(`gh workflow run ci.yml --ref main`) is full scope too. Main's CI blocks nothing: the merge queue doesn't read it. A
red daily run gets a same-day fix lane: a red full run (daily, or manual with no `pr`) posts one comment on the open
issue titled "Nightly battery", one line for each failing test, those main's last red run did not have first
(`nightly-report` in `ci.yml`, `.github/scripts/nightly-report.mjs`). The schedule's two later times stand down after a
green full run; after a red one, one more full run goes ahead if main has moved (`release-nightly.mjs` `standDown`). Each
full run also builds a bay five times and the shade once through real clients (job `client-builds`,
`tools/playtest/rack-bay/nightly.mjs`, #9120): four released Soul clients with fake minds on a local world each send
`look`, one `join`, wait, and one `leave`. A run fails on an empty place, a missing joint, a client error or more than
six minutes, and writes a row with its time, client errors and refusals by code to the run's summary. It also runs one local
world with ten Souls for 75 minutes and fails when a process's memory keeps climbing, naming it, or when the world's
history archive was not running all through (job `memory-flat`, `tools/bench/memory-flat/run.mjs`, #8111, #9795). The daily run on
main, red or green, keeps one comment on the "Nightly battery" issue up to date: every bay build of the night, those of
the engine alone and those of the real clients, in one table, and for how many nights in a row all of them passed
(#6503). A build set aside as a known gap makes a night not clean. GitHub starts the scheduled run hours late (between 14:44 and 18:29 UTC, 22 to
28 Nov). The later scheduled times are backups: such a run cancels itself within a minute when the day's full run is
green or still going, or after two red ones, and its page says "No result" and why. A job that a cancel stopped is
reported as no result, never as a failure; one stopped at its time limit is a failure. The merge train's `mainCiState` (used only when the
merge queue is off) reads the newest completed full run, daily or manual, and a red light push after it still counts.
The release gate's CI evidence takes the fullest successful run at the exact candidate: a daily or manual run on main,
then a push, then a merge group. A candidate with only a light run there leaves the heavy steps to the remote gate,
which runs everything before a release. Until 18 Nov a push covered by a full merge-group run ran the marker job
`merge-group-covered` instead; `ci.yml` no longer has it, and readers accept the marker only on those older runs
(`.github/scripts/ci-main.mjs`).

**Launcher test legs.** The launcher's unit tests (V3-launcher-unit) run in three parallel CI legs, `launcher-0` to
`-2`, each file one at a time. `.github/scripts/test-legs.mjs` splits the directory listing by the seconds per file
measured on one hosted run (`test-leg-durations.json`); a missing or stale entry only unbalances the legs, never drops
or repeats a file. The old engine's Soul Action test legs were retired in #2839.

**The job `soul-tools`** runs the tools' own tests, one and a half to two minutes hosted. It is picked by its own paths
(`tools/world-launcher/soul`, `content`, `packages/form-rules`, and the page's code, `apps/web/src` and `apps/web/test`, which
the tools' tests import or read, #11205) and by every full-scope run, and a failure blocks through `ci-ok`.

**Every test file runs in some job** (#8840). `.github/scripts/tool-tests.test.mjs`, in the `repo` job, reads the commands
of the jobs and fails with the name of each `*.test.*` file that none of them runs. `soul-tools` also runs the tests in
the tools' folders that need no Rust, media, ffmpeg or browser (`TOOL_DIRS` in `.github/scripts/tool-tests.mjs`), and
`mars-engine` those beside the renderer's sources. The few too slow for a pull request (`SLOW`) run daily, in `packages`.
What only a person starts is listed by name with its reason (`BY_HAND` in `.github/scripts/tests-not-run.mjs`).

**Engine v2 (`v2/`).** Ten parallel CI legs build and test the Rust workspace under `v2/` with `v2/tools/ci.sh <leg>`,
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
`v2-wasm` compares WASM with native answers. `v2-client` drives the pinned client through pairing, movement and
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
strict tiers for the core (`v2/crates/sim`, `replica`, `skills` T3; `v2/web` T2) are written in
`docs/process/PROOF-POLICY.yml` and switched on at the cut-over by X8 (#2839). The publication check and the secret
scanner always apply. Later tasks add their steps to a leg in `v2/tools/ci.sh`, not new jobs.

<a id="pre-push-quick-check"></a>**Pre-push quick check.** Before pushing a `v2/` change, run `v2/tools/ci.sh quick`
(about a minute warm): `cargo fmt --check`, the `no-kind-names` rule and Clippy with warnings as errors on the crates
the branch changed against its merge base with `origin/main` (uncommitted and untracked files included;
`V2_QUICK_BASE` names another base). A change to the workspace `Cargo.toml`, `Cargo.lock`, `clippy.toml` or the
toolchain file lints the whole workspace. It is not a CI leg and replaces none: it exists so a three-second rule
never costs a CI run. A crate whose dependents break is still CI's catch.

**Served-world end-to-end.** The pinned-client walk and owner-message tests run against built world, gateway and
directory programs in `v2-client`. The client repository runs its own served-world suite on changes to the client.

<a id="object-state"></a>**Object state: the test of record.** `v2/crates/worldd/tests/visible_state.rs` (#5436, in the
`v2-worldd` leg, about 45 s) is the test of record for a thing's state: on a served N2 world with the library's own
entries, a Soul switches a desk lamp on, opens a door and switches a screen on; each field is read under the thing's id,
kept over a restart from the log, and switched back by the restarted world (which its entry allows only from on). Then
the lamp, lit, is carried into another room and set down, and is there and lit after a second restart. What the page
draws of the same three (lit and unlit, open and shut, on and off, held while carried, again after a reload) is judged
by looking, on a local Eden on the old page; the pull request names the stills.

**Self-hosted runners.** The `qualify` legs that `ci-scope.mjs` marks `heavy: true` (the server shards and the legs
whose hosted median is over about 8 minutes: `packages`, `launcher-*`, `soul-actions-*`) run on the runners named by the
repository variable `CI_HEAVY_RUNNER` when it is set (one label, such as `souls-ci`, or a JSON array of labels). Every
other leg, and every leg while the variable is unset, runs on GitHub-hosted runners, so one run uses both pools at
once. The browser `smoke` leg and the `mars-engine` leg always stay GitHub-hosted: `mars-engine` has a wall-clock budget that a
loaded shared host misses (#1162). One runner instance takes one job at a time, so routing is only worth it with several
instances online; a leg moves between pools by its flag, and `ci-scope.test.mjs` pins the split. `tools/ci/setup-runners.sh` sets them up on one Linux host, run there as root: N instances, each a
systemd service under one dedicated unprivileged user, with the label, and Playwright's Chromium system packages when
the OS has them (not Ubuntu 20.04). It is idempotent, takes the registration token as an argument and names no host;
its header shows the one-line invocation from a workstation. The steward sets and clears `CI_HEAVY_RUNNER`. These jobs
run a change from a fork on hosted machines, whatever the variables say (`workflow-pipes.test.mjs` holds every workflow
to that). What it changes in the workflows themselves is read before its checks are approved.

**Wide runner (D5).** One more timed instance, `souls-wide-1` with the label `souls-wide`, runs on the timed-runner host.
Its service is pinned (systemd `CPUAffinity=`) to the union of the CPUs of `souls-timed-3` to `souls-timed-6`: 12
physical cores, so the world gets 6, the launcher 1 and the load drivers 5. It is for the gates only: V7 (5,000 viewers)
and H1 at 5,000 or more. Dispatch `timed-run.yml` with `runner=souls-wide` and a core plan, for example
`-f runner=souls-wide -f cores=world=6,launcher=1 -f command=viewers -f args='--viewers 5000,10000'`. It takes the split
commands, which need a core plan there, and `settled`. Viewer arms above 2,000 are refused on every other runner.
- **Soft mutex.** The wide instance shares its CPUs with four narrow ones, and the start gate keeps them apart. Each run
  waits up to 5 minutes for its own CPUs to go quiet and then refuses. On `souls-wide` the gate also refuses while any
  one of its CPUs is over half busy, so a wide job does not start on top of a narrow one.
- **If they race.** A narrow job's gate sees only its own CPUs, and a wide run leaves some of them nearly idle (most of
  the world's cores), so a narrow job can start during a wide run. Both then run on shared cores and neither timing
  counts; repeat the wide run. For a gate run, keep narrow jobs off those four: remove their `souls-timed` label for the
  run and add it back after (`gh api -X DELETE repos/soulsimulation/soulsimulation/actions/runners/<id>/labels/souls-timed`, then
  `gh api -X POST repos/soulsimulation/soulsimulation/actions/runners/<id>/labels -f 'labels[]=souls-timed'`; the ids come from
  `gh api repos/soulsimulation/soulsimulation/actions/runners`).
- **Set up or change it** with `tools/ci/setup-runners.sh --count 1 --prefix souls-wide --label souls-wide --cpus-from
  souls-timed-3,souls-timed-4,souls-timed-5,souls-timed-6`, run as root on the host. Run it with `--dry-run` first: that
  prints the CPUs it read from each instance and every step, and changes nothing.
- **Remove it.** On the host, in its install directory: `sudo ./svc.sh stop && sudo ./svc.sh uninstall`. Then delete its
  `<unit>.d` drop-in under `/etc/systemd/system`, run `sudo systemctl daemon-reload` and delete the directory. Finally,
  delete the runner on GitHub (`gh api -X DELETE repos/soulsimulation/soulsimulation/actions/runners/<id>`).

## Renames

A pull request that removes or renames a test of the page, the packages, the launcher, `client-eval` or
`tools/test-harness` declares it in `tools/test-harness/renames.json`, so no test disappears unsaid (#1462). CI's `repo`
job runs `.github/scripts/gate-renames.mjs`, which reads the literal titles of `test()`, `it()`, `describe()`, `suite()`
and `t.test()` in each changed test file at the merge base and at the head.

- **A rename** has `step` (the suite, `fileStep` in the script), `from`, `to` (an id or a list), `reason` and `pr`. An id
  is `ancestors > title`, with the package first for V3-packages.
- **A removal** has `removed: true` in place of `to` (#5539). The reason is required.
- **A suite title** that is gone needs entries for the tests under it.
- **A new unconditional `skip` or `todo`** needs its `tools/test-harness/quarantine.json` entry.

Titles built at run time are listed as unchecked, and so are the literal titles gone from a suite whose changed files build
titles at run time: they may still run. A regex literal with a quote or backtick can mislead the reader for that file. To
check a branch: `node .github/scripts/gate-renames.mjs --base origin/main`.

## Capacity qualification workflow

The manual capacity-qualification workflow and the benches it ran (the meetup, slopes, load and settled benches in
`tools/bench/capacity/`) were removed in #6562: they started old-engine worlds, which no longer run. Its control
script, `.github/scripts/capacity-qualify.mjs`, stays for the ref check and scrubbing that the timed-run workflow
(`timed-run.yml`) imports.

## A hundred worlds at once (#2301)

The hundred-world and co-location benches were retired with v1 (0.134 D3). Their results remain in #2301 and #2451.

## The 0.132 check (F5)

`node tools/release/check-0132.mjs` checks 0.132's "Done when" lines 2 to 4 on a local Eden on the new engine. Eden runs
behind the local front door (`v2/tools/ops/proxy/soul-game.caddy` with the run's addresses) and is switched with
`tools/world-launcher/v2-switch.mjs`. Local only, fake minds, its own folder under `.local/check-0132/`.

```sh
node tools/release/check-0132.mjs --bin <release worldd, gatewayd, directoryd, driver> --pkg <replica wasm package> \
  --card <v2/web build> [--mars-web <mars/viewer/dist/client>] [--facts <eden facts>] [--agents 100] [--seconds 600] \
  [--only 2,3,4] [--keep]
```

- **2.** A fresh agent pairs at `/pair` (the served client, approved in a real browser) and then walks, sits, lies,
  takes, carries, puts down, says and gestures. Each step must show on the old page within 2 s. One uncut clip of the
  page goes to `clip/`.
- **3.** `--agents` seeded Souls are driven by the driver (`loads.mjs mix-<n>-even-every4`, `--trace`). It counts:
  - intents never answered;
  - acts not answered within 10 s;
  - pairs of bodies closer than 0.3 m in two chunks running, sampled on the page.
- **4.** A browser smoke of home, sign-in, sound, music and the camera.

It prints a pass/fail table and writes `report.json` and `table.md`. Exit 0 when every line passes. The browser uses
the first of the proof recorder's GPU flag sets (ANGLE Metal on macOS; ANGLE Vulkan, ANGLE GL-EGL, EGL on Linux) whose
`WEBGL_debug_renderer_info` names a hardware renderer; with none, or `--gl soft`, lines 3 and 4 run on SwiftShader and
line 2 is not reported.

On the shared build machine, with its GPU, one command provisions everything in the run's own directory (node 22,
pnpm install, media, the old page and the character set, Playwright's Chromium, the release builds and replica's WASM,
the new page, caddy), runs the check and removes the run's world folders and checkout after:

```sh
gh workflow run timed-run.yml --ref main -f command=check-0132 -f ref=main -f args='--agents 100 --seconds 600 --only 2,3,4'
gh run download <run-id> -D .local/check-0132-<run-id>   # report.json, table.md, check.log, clip/*.webm
```

The table is also in the run's summary.

## Away on each OS's own scheduler (#5891)

`away-native.yml` runs `v2/tools/away-native/native.mjs` on hosted Linux, Windows and macOS runners: `away on` installs
the real job (systemd user timer, Task Scheduler task, launchd agent), an owner message is served by a turn the job
starts, an idle stretch (60 minutes for the proof) starts no turn while the job keeps firing, and `away off` removes the
job and nothing fires after. The Soul's daemon is a stand-in on the Soul's socket and the harness calls no model. The
tool refuses to run outside CI, because it installs a real OS job. Restart and logout survival on macOS needs a real Mac.

```sh
gh workflow run away-native.yml --ref main -f idle_minutes=60
```

## Memory over hours (#8107)

`node tools/bench/memory-flat/run.mjs --out <folder>` (Linux) runs one local world on Eden's template with everything
that serves it, 20 scripted Souls, two real Soul clients, two hosted ones and one open page for two hours, with a world
restart at minute 60, and reads each process's memory every 15 s: the world's own bytes in use less its archive's open
object (kept until it makes 64 MiB, then written), proportional set size with swapped pages for the others. The table
gives each process at minute 20 and at the end, and its slope: the least-squares line of the 5-minute medians; the
world with that object too, not judged. A process passes under 5 MB an hour and within 10 % of minute 20. A run whose
archive is not `current` from its first minutes on fails, for a world without an archiver is about 220 MB smaller, and
so does one whose open object passes 64 MiB, for a buffer past its limit is a leak. `slope.mjs <folder>` makes the
table again from a run's samples, also while it runs. Pin it to cores of its own (`taskset -c`): the
file has the machine's load beside every reading.

`--snapshots <minute>,<minute>` keeps heap snapshots, and `heap.mjs <snapshot>` names their largest holders. A run that is
judged takes none: a Node process is two to three times its size from its first snapshot on.

`client.mjs` measures one real Soul client, one after another for each client source named, idle or with `--busy <n>`
scripted Souls around it.

## The page with many Souls (#8116)

`node tools/bench/capacity/page/page.mjs` measures the world's page in a real browser with 12, 50, 200 and 500 Souls
walking in a local Eden, seeded and served as soul.game serves one (fake minds). It opens the page as a desktop, as a
laptop (the processor slowed twice) and as a phone (slowed four times), with the free view and with the live director
(`--cameras free,follow` adds one Soul's own link), and writes when the loading card lifts, how long bodies stand as
plain figures after it, how many bodies a frame poses, frame times, long tasks, draws, triangles, memory, the time until the
first Soul moves and a processor profile by source file, with the owner's bars marked. It needs a graphics card: a software
renderer ends the run.

The Souls first walk in from where they are seeded, for up to `--gather-sec` (900). `--hour` (12:00) is the time of day
the page shows: lamps cost at night. A page that does not arrive in five minutes is a result: its row says so, with a
picture and a profile of the wait, and a page slowed as much or more is not waited for again at that size. `--out` is a
fresh folder each time.

```sh
pnpm --filter @souls/web exec vite build --sourcemap   # names in the profile; a plain build works too
CUDA_VISIBLE_DEVICES=0 node tools/bench/capacity/page/page.mjs --out .local/page-bench
node tools/bench/capacity/page/page.mjs --souls 50 --repeats 4 --ab 'off=some=0;on=some=1'   # one change, before and after
```

## Look proof: matched frames and frame time (#9590)

`node tools/look-proof/look-proof.mjs` takes a before and an after frame of a world from fixed cameras, with the look
switch off and on, puts them side by side with labels, and prints what a frame costs on each side. It is run by hand on
a machine with a graphics card; it is not part of `ci`.

```sh
export PLAYWRIGHT_BROWSERS_PATH=<folder>                       # only if Chromium is not in Playwright's usual place
(cd apps/web && SIM_ASSETS_CDN_ENABLED=1 node node_modules/vite/bin/vite.js build)    # your branch's page, a few seconds
node tools/look-proof/look-proof.mjs --dist apps/web/dist --set day,guard --out .local/look
node tools/look-proof/look-proof.mjs --dist apps/web/dist --view glassclose --hour 16:40 \
  --values 'soft={"glass":{}}' --values 'strong={"glass":{}}'     # before, soft and strong side by side
node tools/look-proof/look-proof.mjs --set quick --before-only  # the page as released, one column
node tools/look-proof/compare.mjs .local/look-a .local/look-b   # how far two runs are apart, frame by frame
```

`--set` is `quick`, `day`, `close`, `glass`, `dusk`, `night`, `dome` (its eight cameras), `all` (at 12:00, 16:40 and
22:30) or `guard` (Eden's town and its library, which a look for another world must not change). `--view`, `--hour`,
`--tier full|phone`, `--weather`, or `--eye x,y,z --at x,y,z --fov 45`, choose more exactly; `--help` lists the rest. `--out`
gets one picture per frame, a sheet per view, `sheet-all` and `run.json`.

**A branch before its release.** With `--dist` the tool opens the world's real address and answers for the page itself:
the document and every file the build holds come from the local build, through the browser's request interception. The
world's config and clock are taken from the page the site sent; the stream, the replica and the models come from the
real servers, as for any visitor. There is no local world, server or port. Each page is a fresh browser context with no
stored state, so nobody is signed in. `--dist-before` compares two builds.

**One moment, many runs.** `--keep <dir>` saves what the page loads (its document, the world's state, kinds, models) into a
folder while a run goes on as usual; `--kept <dir>` answers later runs from there. Every clock of the page and its workers
then stands at the moment that was kept, so each run shows the same world, on any machine, and the live world is visited
once. Model files that the folder lacks still come from their real address; anything else it lacks is answered "not
there" and named. Nothing is sent and no socket is opened. It works with `--dist` as well as with the page as released.

**One page, both sides.** Where the page can flip the look (`window.__soulsLookNext`), both frames and all timings come
from one page load, off and on in turn. `--reload` loads a page for each side: slower, and the only way to see what the
look does at a page's start.

**What holds still.** The page's clock is held for every frame, landed on the same instant in every run, and the camera's
position, direction and field of view are pinned at each draw. The canvas is read in the frame that drew it, never
through the browser's screenshot. A frame is kept once two in a row are the same picture; one that never settles is
named. Within one page the dome's frames are the same to the byte with an empty look; in Eden a speck of the live world
can still change (26 pixels were seen once). Between two runs of one build the camera does not shift by a pixel; what
differs is how far the clouds (and their shadows) have drifted, a fraction of a cloud, and what the live world itself
moves: Souls, Eden's balloons and boats.

**What the times show.** `frame` is one frame from start to drawn, with the frame limit off: the page's script and then
the graphics card, one after the other, where a screen lets them overlap; it holds about a millisecond of the
measurement's own. `GPU` is the graphics card's own time for that frame, the number to hold against a budget. `script`
is the page's code. Each repeat times off, then on; the table gives the median of the repeats, the median change with its
smallest and largest, and the machine's load average before and after. They are one machine and one run each. They do not
show a first link of shaders, loading, memory, a hot laptop or a phone (`--tier phone` is the phone's page on this
machine). When other work is running, trust the change more than the two numbers, and not even the change when its
smallest and largest have different signs.

`--lock <folder>` makes runs that share the folder take turns: one browser at a time. A lock whose run was killed goes
stale after ten minutes. Read every frame before you publish it, and never commit one.

## Away at scale (#5888)

`node v2/tools/bench/away-scale/away-scale.mjs` measures Away with many Souls in one home: one daemon per Soul, at 5, 20
and 50 Souls, under even (`uniform`) and uneven (`event`) owner load from `tools/bench/capacity/profiles/`. Each arm has
its own fake-mind world (`worldd gateway-link`, `gatewayd --mailbox`, `directoryd`) and home. Away is switched on
through the client, with no OS job. The dispatcher runs once a tick, in its own process, as the job's launcher would.
The harness is a stub that reads each claimed Soul's brief, confirms and acks its wakes, and exits.

The table puts each arm's numbers beside the bench's `EXPECTED`:

- each daemon's memory and CPU, and the world's three programs' memory. RSS counts node's own file-backed pages, which
  every daemon shares, once per process, so a sum of RSS overstates what the daemons hold. On Linux the table also
  gives each daemon's proportional share (PSS) and private anonymous memory, and report.json a bare `node` beside them;
- the dispatcher's start to the harness's spawn, and its own peak memory;
- each owner message's send to the turn that served it;
- the prompt's and the briefs' bytes.

`--plan` prints the arms and their schedules without starting anything. On a timed runner:

```sh
gh workflow run timed-run.yml --ref main -f command=away-scale -f ref=main -f repeats=2 -f args='--souls 5,20,50 --shapes uniform,event'
gh run download <run-id> -D .local/away-scale-<run-id>   # report.json, table.md, bench.log
```

## Engine builds on your machine

A local world (`v2/tools/dev/run.sh`, and everything that starts one: `old-page.mjs`, `world.mjs`, the playtest,
proof and test-harness tools) runs this engine version's shared build, not its own: `v2/tools/dev/engine-build.mjs`
builds the release programs and replica's WASM package once per version (the tree hash of `v2/` and `content/` as they
are on disk) into `.local/engine-builds/<key>/` beside the main checkout, publishes it with one rename, and clones it
into a checkout's `v2/target` (`release/`, `wasm-load/pkg/`), where every tool looks. A fresh worktree that does not
change `v2/` builds nothing; one that does builds once, through `sccache` (one cache, `.local/sccache`, 20 GB; without
sccache it says so and builds plainly), and shares the result. Cargo judges a source file by its time alone, so before
it compiles, engine-build gives the time now to every file whose content differs from what the build folder was last
compiled from (`engine-build.compiled`): a file put back with an old time is still built (#7626). `run.sh` first looks for a published kit
of the same version and puts its programs into that folder (`v2/tools/dev/ready.mjs`,
[a first copy without a build](development.md#a-first-copy-without-a-build)); the kit's WASM package lacks the `vectors`
exports. `v2/tools/ci.sh` builds its own; `v2/tools/encoding-vectors/run.mjs`, `v2/tools/bench/replica-equal` and
`v2/tools/import-body/refresh-metadata.mjs`, run by hand, stop with an error without them and need a build. Run `node v2/tools/dev/engine-build.mjs` alone to
fetch a checkout's build for a tool that does not start a world (a bench). V2_BIN and V2_REPLICA_PKG still name
other builds; in CI (`CI` set) nothing is shared and the builds are as before.

## Playtests and the swarm director

- [testing/playtests.md](testing/playtests.md): batteries, personas and casts play Souls and gods as coding-agent
  seats in a fake-mind world; Reviewer and Developer passes produce findings and scorecards. Measure on a quiet
  machine, two repeats per arm. [testing/playtests-cloud.md](testing/playtests-cloud.md) runs them in a cloud session.
- [testing/swarm-director.md](testing/swarm-director.md): `node tools/playtest/playtest.mjs direct <cast>` directs
  several Souls live from a cast file; the `souls-director` skill does it from a chat session.
- How to run and judge them: [process/playtest-method.md](process/playtest-method.md).

## What to run when

| Change | Run before the PR |
|---|---|
| Docs, tools only | links resolve; the tool's own tests if it has them |
| Launcher, tools or package logic | `node --test` on touched files, `tsc -p` of touched packages |
| Engine v2 (`v2/`) | `v2/tools/ci.sh quick` before each push; the touched crate's or client's tests |
| Anything that can move geometry, navigation or god builds | add the walk gate |
| Web app | `pnpm --filter @souls/web build`, the bundle gate, the local smoke, an uncut clip of the changed journey |
| Library defs, generators, compiler | `library.test.ts` and `catalogue-checks.test.ts` (budgets and holds), conformance, plus a supplement when a revision changes |
| Soul behaviour, navigation, engines | the above plus a scenario playtest with two repeats per arm |
| Release head | the remote gate, then the release workflow (live walks and cdn-walk) |

Don't re-run a check that passed on the same tree.

## Proof tiers

A PR's tier comes from the paths it changes, mapped in [process/PROOF-POLICY.yml](process/PROOF-POLICY.yml);
`node tools/proof/tier.mjs` prints the tier of your diff, and a `tier:Tn` label can raise it. In short: T0 (docs,
tools) needs lint; T1 (logic) focused tests and typecheck; T2 (visible behaviour) adds an uncut real-speed clip on a
fake-mind world; T3 (Soul behaviour, navigation, engines) adds a scenario playtest, a reviewer pass and maintainer
sign-off; T4 is the release head. A task ends at merge; its capability is done when it has been walked on the real URL
with real input ([agent lifecycle](process/agent-lifecycle.md)).

### Recording a proof clip on a GPU runner

When the local machine is busy, record the clip on a `souls-timed` runner with its GPU: write a clip kit in
`tools/proof/clips/<kit>/` (`kit.json` with the template, viewport and any `localStorage` such as
`{"sim.dev": "admin"}`, and `steps.mjs`), push it to an `agent/` branch, then dispatch the timed run from that branch.
The runner brings up the ref's old page on a new-engine world of the template
(`tools/playtest/arena/new-engine/old-page.mjs`, built in the job); `_shared/cast.mjs` pairs the kit's Souls through
the new client, names them and joins them, and its `walk`, `actOn` and `find` act by words in a Soul's own copy. The
ride kits board by the ride's `board` form, waiting while it is away on its course (`_shared/ride.mjs`). A kit whose
verbs have no new-engine form yet (the television, the core ferris wheel) carries `skip` in its kit.json, saying why
and what is missing, and the runner refuses it by name:

```bash
gh workflow run timed-run.yml --ref agent/<kit-branch> -f command=clip -f ref=agent/<pr-branch> -f args='--kit <kit>'
gh run download <run-id> -D .e2e/clip-<run-id>
node tools/proof/upload.mjs --pr <n> .e2e/clip-<run-id>/clip/<kit>-desktop.mp4
```

The kit and the recorder come from the workflow's branch, the app from `ref`. The recorder runs with
`SIM_PROOF_GPU=hardware`: it fails (exit 5) rather than fall back to SwiftShader, and the log and the sidecar's `gl`
name the renderer. The log also prints the clip's frame timing (frames, mean fps, largest gap) beside the take's wall
clock. The job holds no write token, so the clip comes back as the run's artifact and `upload.mjs` attaches it.

A carry page survey (`runOwnedAttempt` with `tools/proof/drivers/carry-native-page.mjs`, #5418) runs wholly on the
farm machine: world, page and a headless browser, in a farm lane checkout of the tool beside one of the product with
its natives, replica and page built there. On Linux `launchArgs` (`tools/playtest/lib/platform.mjs`) draws on the
graphics card through ANGLE over EGL when an NVIDIA card is found and on SwiftShader otherwise (a caller asking for
`swiftshader` keeps it; macOS is unchanged); the run records the WebGL renderer in `browserProvenance.gl`. It counts
the distinct pictures in its own film (`node tools/proof/distinct-pictures.mjs <film> [from to]`) and fails under 15 a
second over the seconds in which the picture moves: a film drawn slower cannot show whether a climb or a carry is
smooth. A ledger moved to another machine with its evidence records the move once (`ledgerMove`); its earlier records
keep their paths and are read at the new place.

