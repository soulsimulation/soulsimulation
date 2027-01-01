# Browser end-to-end checks

Markdown scenarios in `e2e/scenarios/` drive the app in headless Chromium from an explicit browser cache, never a
signed-in browser profile. `e2e/config.mjs` holds the paths, the client fixture's reserved ports and the attempt cap.

Install Chromium into the workspace cache first:

```sh
PLAYWRIGHT_BROWSERS_PATH="$PWD/.e2e/browsers" pnpm --filter @souls/web exec playwright install chromium
```

On Ubuntu 20.04, set `PLAYWRIGHT_HOST_PLATFORM_OVERRIDE=ubuntu22.04-x64` (as `.github/workflows/timed-run.yml` does)
before Playwright installs or launches Chromium.

## Local smoke

`local-smoke.md` is the quick proof that the app works: one command starts the new engine's local world with the page
in front of it, as on soul.game, makes one world on New world, pairs and joins one Soul, opens the world, and checks
that the Soul is drawn with no console errors and no failed requests. Any agent, laptop, cloud session or CI runner can
run it; after the builds it takes a few minutes, most of it the page waiting for its first frames under software GL.

```sh
pnpm install --frozen-lockfile
pnpm assets:pull --set web,runtime
PLAYWRIGHT_BROWSERS_PATH="$PWD/.e2e/browsers" pnpm --filter @souls/web exec playwright install chromium
node e2e/local-smoke.mjs --build                 # any free block of ports; or --port 9950, or E2E_PORT=9950
node e2e/local-smoke.mjs --port 9950 --clip      # also one uncut, real-speed clip of the whole run
```

- **What it starts** (#6564): `tools/playtest/arena/new-engine/old-page.mjs --create` with the run's data under the
  run directory: `v2/tools/dev/run.sh` (world, gateway, directory with the dev sign-in, origin), the launcher (it serves the page, `apps/web`, and makes worlds through the
  directory), and the front door (`v2/tools/ops/proxy/soul-game.caddy`) on the port. run.sh alone serves no page at
  `/w/<slug>/`. Nothing runs on the old server. The run uses the port and the next seven; it refuses ports reserved
  in `e2e/config.mjs`, and ports in use. It needs `caddy` on `PATH` (or `CADDY`) and the engine's programs:
  `V2_BIN` and `V2_REPLICA_PKG` when set (CI builds them), else this engine version's shared build
  (`v2/tools/dev/engine-build.mjs`).
- **Checks**, step by step: run.sh is ready and the page answers healthy with the dev sign-in; New world as the test
  person Ada makes `smoke-hamlet` on the new engine; a Soul paired by Ada and named Ada joins it (no model runs: the
  script's commands are its only controller); a page whose code runs before `#root` is parsed (`main.css` held back)
  still mounts once and shows New Soul, with no page error; the world's canvas has a live WebGL context and draws
  Ada's figure (a skinned person rig, found through the page's residents) with no "could not be prepared" notice;
  Explore → "Ada" → Enter follows her into the frame. The first of these page checks fails on any page error; each
  later one on any console error, page error, failed request or HTTP error. Requests the page cancels itself
  (`net::ERR_ABORTED`, an AbortController superseding a fetch) are listed as `cancelledRequests` and don't fail it.
- **Output** in `.local/e2e/<UTC timestamp>/` (`--out` to choose): `summary.json` (status, commit, ports, run.sh's
  PID and world, the Soul, timings, every assertion, every error and failed request, teardown), `shots/2-world.png`,
  `3-person.png`, `start.log`, the programs' logs under `data/logs` and `data/world/logs` (kept on a failure), and
  with `--clip` `clip.mp4` (`clip.webm` without ffmpeg).
- **Teardown** always: it closes the browser, ends the Soul's client, stops every process group the start made
  (run.sh stops what it started), and records in the summary that run.sh is gone and every port of the run is free.
  The data dir is removed after a pass (`--keep-data` keeps it).
- **Exit** 0 pass, 1 a check failed, 2 a precondition is missing: the message names the command that fixes it
  (`--build` builds the web app and the viewer's static build when they are missing).
- **People need the served character kit.** Preflight checks the selected `--mars-web` directory, otherwise the
  `.lane/mars-web` overlay, otherwise `MARS_WEB_DIR` or the viewer build. It checks the kit manifest and
  character animation file before launch. A valid viewer build does not repair an incomplete selected overlay.
  Pass `--mars-web <complete-isolated-overlay>` to select an already prepared overlay without changing the shared
  pointer. The V7 helper shows how it combines shared static assets with this checkout's modular assets. `--build`
  builds viewer assets only when the viewer directory is selected. These local checks do not qualify a production-CDN
  web build on loopback; production CDN/CORS behavior requires its live origin.

- CI runs it on PRs that touch `apps/web`, `e2e`, `v2/` or `tools/playtest/arena/new-engine` (the `smoke` job in
  `.github/workflows/ci.yml`, which builds the engine's programs and gets `caddy` first).
- Use it as a PR's proof: upload `summary.json` and the screenshots (and the clip) with `node tools/proof/upload.mjs`.
  It is a scripted e2e, so it proves the page loads and draws; a T2 change still needs a clip of its own journey
  (the `proof` skill).

## A page that cannot start

`node apps/web/test/boot-failure.browser.mjs [--dist apps/web/dist] [--shots]` serves
a built app on 127.0.0.1 with forced faults (the entry missing at the host or the app CDN, the entry throwing, a needed
chunk missing, a style sheet or the stream reader's worker missing; a world page and the homepage; desktop and the
two-phase phone load) and checks that `index.html`'s boot watch shows its message with a working Try again, and that a slow load, a CDN-to-host fallback, a style sheet refused
once, or another module script failing still opens with no message. A file that only takes long (9, 11, 14 and 60 s) is
never called failed: after about 10 s a line says "Still loading", and goes by itself when the file comes. The CI `smoke` job runs it after the local smoke.

## The browser check scripts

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

## Browser channel

Scripts launch Playwright's own Chromium with `channel: 'chromium'` (the full build in new headless mode), never the
installed Google Chrome (`channel: 'chrome'` or an `executablePath` into Chrome.app). On macOS it draws WebGL on the
hardware GPU (ANGLE Metal); the bare default, the headless shell, falls back to SwiftShader, so always name the
channel. A run that hangs on real Chrome leaves a headless copy of Chrome.app alive; macOS then treats the user's
Chrome as open and shows no window. Install once per Playwright version in use:
`pnpm --filter @souls/web exec playwright install chromium`. `tools/test-harness/browser-channel.test.mjs`
fails on any new real-Chrome launch outside its short allowlist (renderers whose last fallback is Chrome).

## Client fixture scenarios (`e2e/scenarios/client-fixture-arrival.md`)

Scenarios are Markdown files with front matter (`id`, `tier`, `fixture`, `critical_path`) and numbered steps of
actions plus `expect`, `expect-url`, `expect-console` and `screenshot` lines. An agent runs them with the `e2e` repo
skill and writes screenshots, page text and a machine-readable summary under `.e2e/runs/` (gitignored); a scenario
with a `runner` in its front matter runs as that command instead.

`client-fixture-arrival.md` covers arrival, camera and selection, and leaving and re-entering an isolated world. No
program in this repository starts its fixture: whoever runs it sets the fixture up.

- The fixture is a private, test-flagged world started from a tracked genesis with fake minds, served on
  loopback port 7830. Read-only bundle proxies run on 7834 (candidate) and 7835 (control). Chrome is driven over
  CDP on 7838 with a scratch profile, and an optional phone observer uses 7839.
- Arrival is complete when the entity layer is active, the asset queue is empty, every selected LOD asset has
  loaded and a hardware WebGL renderer is in use.
- The scenario leaves through the fixture's `/healthz` page and checks that re-entry creates a new document with
  exactly one world canvas. This proves full-document navigation only, not same-document renderer cleanup.

Rules for fixture runs:

- Whoever boots the fixture records its process IDs and stops only those processes. Never kill a process just
  because it holds a port, and never point scenarios at production worlds or production data.
- Build the browser bundle under test from a committed tree and record its path and hash with the fixture.
- Re-run a passing scenario only after a source change. Performance A/B samples are planned measurements
  (see [the speed tools](../../tools/page/speed/README.md)), not repeated smoke attempts.

The browser checks of a release are separate; see [the release](../release.md).

## Custom journeys with owned attempts

`tools/proof/owned-attempt.mjs` enforces the lifecycle for new custom browser proofs. It boots its new-engine
fixture (`world.kind`: `native-page`; the old dev-world default went with #7806) and owns
its world children, fresh mutable data, a fresh persistent Chromium profile and video directory. It
accepts a world recipe, never an arbitrary running URL. Assets and an explicitly selected browser cache/executable
may be shared read-only. Build the served assets from the committed product source first.

Call `runOwnedAttempt` from a thin wrapper with private operational mappings, an ignored private ledger, the concrete agent identity,
product checkout, tracked driver module (`driver: {root, path}`), world recipe, explicit browser cache/executable,
and a predeclared cycle. Each production attempt requires a fresh Node process; the process-global guard rejects
reuse, even through another module URL. Wrappers must not preload driver modules; resource-free budget guards may run before the lifecycle. This
keeps relative driver imports fresh across committed repairs. The helper binds its own actual checkout and loaded source bytes; the product, helper and
driver checkouts must all be clean. A driver default export receives `{page, base, paths, signal, check, fixture,
arm, repeat}` and uses real input and named `check(key, ok, detail)` assertions. On a native page it also receives
`restartWorld(step, {reconnected})`: the world server is stopped and started on the same data with the page left
open (`v2/tools/dev/run.sh`'s SIGUSR1), then the driver's `reconnected` wait runs; the step is kept in the report's
`restarts`, request failures and server errors at the owned origin during it count as the restart's, and a restart
that fails ends the run as `proof.world-restart-failed` (`proof.page-reconnect-failed` when the page does not draw
the world again). Optional `prepare` runs against the
owned world before the browser; `beforeNavigation` installs observation and may return an owned cleanup function.
Imports must have no side effects. Preparation, observation setup, the journey and cleanup are bounded; drivers
should honor the signal and stop their own asynchronous work when cancelled.
The dev-world adapter (`tools/playtest/dev-world.mjs`) starts the new engine's `v2/tools/dev/run.sh` (#7780); a
relative genesis template resolves within the checkout.
The owner handles SIGINT, SIGTERM and SIGHUP through finalization, including repeated signals during cleanup;
the browser library's independent signal-exit handlers are disabled so they cannot skip world or ledger cleanup.

An interrupted, locked ledger is never edited into a finalized result. After exact owned teardown, an explicitly
reviewed recovery can pin its original ledger/evidence hashes in an `owned-proof-budget/1` history file. The separate
`imported-attempt-budget.mjs` guard verifies those immutable inputs and the unchanged planned slots inside the
existing exclusive ledger lock, before any world/data/browser creation. An optional external check is advisory. It
counts every new recorded status, and refuses a fourth total try per slot. It also requires a fresh evidence-bound
review declaration before a third total try. Pass `importedBudget: {historyFile, historyHash, thirdReview}` and
the identical imported `history` to `runOwnedAttempt`; current source heads and the owner are verified under the
lock. The replacement ledger pins that import identity and refuses later calls that omit or change it.
A stale external preflight cannot bypass a newly consumed try. The original ledger/lock remain untouched. This is an explicit diagnosed recovery, never an
automatic per-commit reset or a way to repeat a passing scenario.

The cycle has an explicit `id`, `fix: {root, from, to, paths, scope}`, pinned `arms: {baseline: {root, head},
candidate: {root, head}}` and ordered `plan: [{arm, repeat}, ...]`. Declare both repeats per arm before measurement.
Each passing slot advances to the next planned measurement. A failure pins that slot: changing repeat/sample IDs
cannot skip it, and all tries, including boot aborts, consume its three-attempt repair ceiling. Every retry needs
a relevant committed change (`repair`, with the same change fields plus a concrete `hypothesis`). A commit alone
does not reset counters. A completed passing plan cannot rerun without an explicitly named new corrective cycle
and a relevant material change. Keep historical capture count and hashed original evidence in `history`; capture
ordinals remain cumulative across cycles, separately from corrective repair-attempt numbers.

Before attempt three, supply a fresh `review` with the independent **agent** identity (not the shared GitHub
account), `evidenceOnly: true`, time after the preceding attempt, both preceding immutable `reportHash` values,
the current source identities, a different concrete hypothesis, and `change: {path, line}` in the actual committed
repair. Only `decision: 'TRY'` proceeds; missing, stale, self, source-mismatched or `ESCALATE` reviews stop. The
ledger pins the implementing identity. Never remove a lock or edit a failed record to manufacture another try.

Private reports retain screenshots, accessibility, console, world-log tail, explanation, source identities,
capture/repair numbering and teardown results without overwrite. Boot abort, interruption, evidence failure and
cleanup failure cannot qualify. A world crash stays a failure even when browser assertions pass. A crash leaves
in-flight ownership visible; failed cleanup retains the lock for explicit diagnosis. A browser launch still pending
at cancellation also retains ownership; any late context is closed and gets a separate immutable cleanup record,
without changing the failed attempt's verdict. These records contain local
operational mappings: publish only a separately sanitized summary and manually inspected media, checked with the
publication checker. `createTestRunner` is injection-only and always produces **unqualified** reports. Tests of
the helper are not feature/browser acceptance; clip duration, audio, framing, native resolution, product criteria,
quiet-machine measurements and independent product review remain the proof author's responsibilities.

### Native customer-page camera proof

For the built apps/web customer page over a fresh native world, use the `native-page` recipe of
`tools/proof/owned-attempt.mjs` with the committed `tools/proof/drivers/camera-native-page.mjs` driver. The private
wrapper supplies a pinned product artifact receipt, explicit repository-owned browser cache/executable and
predeclared attempt slots; it cannot select a running world URL. See the
[camera capture protocol](../../tools/playtest/camera/README.md#owned-native-page-capture-prerequisite-cam-05a)
for artifact creation, ownership, full-frame calibration and limits. A prior product build remains separately
identified from the helper/driver source. Retain failed attempts and original video, inspect encoded desktop and
portrait frames, and report playback access separately. This capability proof does not qualify camera behavior.

The helper registers and monitors every service child. A child's death, a partial boot, a failed cleanup, a network or
console error that is not declared (`expectHttp(path, status, reason)`, at the owned origin) and a clip over the
journey's limit each fail the run; every record stays in the private report.
