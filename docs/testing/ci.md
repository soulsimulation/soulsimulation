# What CI runs, and why it is red

Open this when a check of your pull request is red or missing, or before you change `ci.yml` or `ci-scope.mjs`. Which checks a
change needs before you push: [testing](../testing.md).

## CI window

**Every push to a ready (non-draft) pull request runs `ci` once, with no label**:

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
  it. The push to main that lands it runs its paths' light set; that and the daily full run are the net
  after merging.
- **`tools/playtest`'s own unit tests** run in the light `playtest` leg when a file under `tools/playtest`, a kind
  (`content/kinds`) or an activity's short file (`content/activities`) changes, and in the daily full run. Every `*.test.mjs` there is in it,
  or listed in `LEFT_OUT` in `.github/scripts/playtest-tests.mjs` with why (#6669; none is today).
- **`proof-ok` and `fragment` never block.** Both report success on every PR and merge group: no proof tier, journal
  entry, maintainer sign-off or changelog fragment is required. `fragment` logs a warning for a malformed fragment.
- **`contract` names the contracts a PR changes** (`.github/workflows/contracts.yml`, `tools/check/contracts/check.mjs`): one line
  per contract whose files it touches, with the owner lane; a warning, never a failure, when the description lacks `Contract: C<n>`.
- **The full battery runs daily at 06:23 UTC, not per change.** No `pull_request` or push run runs the `qualify` legs
  that `ci-scope.mjs` marks `heavy: true` (`packages`, which includes the walk, and `launcher-0` to `-2`). They run in the
  daily scheduled run on main (see [CI on main](#ci-on-main)) and in a manual run. The step summary lists the legs left to the
  daily run. The decision is `lightOnly` in `.github/scripts/ci-scope.mjs`.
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
  form-rules tests over `packages/form-rules/cases`. Only a change under `content/kinds/`, `content/activities/`,
  `packages/form-rules/` or `tools/entry/`, or to one of two files of the page that read the kinds, picks it; a full-scope diff (the lockfile, `.github/`, an unmapped path) does not (`pathsOnly` in
  `ci-scope.mjs`). The daily full run always runs it.
- **A change in a folder whose readers are known runs only the v2 legs that read it** (#9723): `apps/web/public-assets/`, worldd's own tests
  and `v2/tools/ops/` (`KNOWN_READERS` in `ci-scope.mjs`). Any other file runs what it did, and one no rule names runs every
  job. `ci-scope.test.mjs` looks for each reader in the code: when it names a new one, find the leg that runs it, then add
  that leg to the folder's or take the file off the list. The sim leg also leaves out the sim crate's tests and the hatch
  (`V2_SKIP`) when nothing they read changed (`NOT_SIM`). The daily full run runs every leg and step.
- **The decoder tests run in the `decoder` leg.** It builds the replica WASM package, sets `SOULS_REPLICA_PKG` and runs
  the two tests that skip without it (`canonical-appearance.test.mjs`, `creator-build.test.ts`), failing if either skips;
  only a change to `v2/crates/replica/`, `v2/Cargo.lock` or those tests' files picks it, and the daily full run (#5744).
- **The Little Martians model tools run in the `floaters` leg** (#8771). `tools/make/floaters` is an npm package outside the
  pnpm workspace: the leg installs it from its lock file with install scripts off, rebuilds the models from a made-up
  archive, bundles the preview page and runs the policy table. Only a change in that folder picks it, and the daily run.
- **The release bundle is built in the `release-bundle` job** (#6367): the release job's own install
  (`v2/tools/ops/release/prepare.sh`) and `release.sh bundle` with stand-ins for the cargo programs
  (`bundle-check.sh`), so an import the release's install set lacks fails its own PR. A change to what the bundle reads
  or installs picks it (`BUNDLE_PATHS` in `ci-scope.mjs`), and the daily full run; it is light, so drafts run it too.
- **Set down and template clear.** `set-down` (#9806) and `template-clear` (#10061) check, when a kind, a template or what
  makes a template's facts changes, that a thing can be set down and that a template lays nothing where it can't lie.
- **By hand**, `gh workflow run ci.yml --ref <branch> -f pr=<n>` runs a PR's path-scoped CI on its branch, on the branch's
  own `ci.yml`, heavy legs included. It tells you the result, but it doesn't count for the queue.

## Low-risk paths

When every file a PR changes sits under `tools/entry/`, `content/kinds/`,
`content/asks/`, `content/moves/`, `content/activities/`, `packages/form-rules/`, `docs/`, `changes/`, or is a root `*.md` other than
`AGENTS.md` and `CLAUDE.md`, CI skips the smoke, `packages` (the walk) and `types-web` (the
bundle). It runs `repo`, `soul-tools` (the tools' own tests), `kinds` (the
entry tests and the form-rules tests). A change under `content/kinds/` also runs `client-cli`, which pins a hash of
Eden's exported facts (#11205). A change under `packages/form-rules/src/` also
keeps `types-web` and the `web-*` legs, because `apps/web` imports it. One file outside the list, or an empty or unreadable diff,
and the usual path map decides; a changelog fragment beside other files selects nothing itself. `content/kinds` and `content/moves` also run
the v2 legs, which load them. The list is
`LOW_RISK` in `.github/scripts/ci-scope.mjs`. The push to main after a merge selects the same light set.

To merge, label the PR `merge:ready` for the merge train. One the train would not hold
([what it holds](../process/agent-workflow.md#the-merge-train)) can also be enqueued directly: `gh pr merge <n> --squash` (add
`--auto` to enqueue once its checks are green). The decision is `windowFor` and `windowed` in
`.github/scripts/ci-scope.mjs`.

## CI on main

A push to main runs the light set its paths pick. Push runs
share one concurrency group, `ci-main`: the one under way finishes, and of those waiting GitHub keeps the newest (#9490),
so when merges land quickly some main commits get no run of their own. The full battery, every leg, runs once a day on main: the scheduled run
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
A release wants main's last full run green ([the release](../release.md)).

## Launcher test legs

The launcher's unit tests (V3-launcher-unit) run in three parallel CI legs, `launcher-0` to
`-2`, each file one at a time. `.github/scripts/test-legs.mjs` splits the directory listing by the seconds per file
measured on one hosted run (`test-leg-durations.json`); a missing or stale entry only unbalances the legs, never drops
or repeats a file.

## The tools' tests

The job `soul-tools` runs the tools' own tests, one and a half to two minutes hosted. It is picked by its own paths
(`content`, `packages/form-rules`, and the page's code, `apps/web/src` and `apps/web/test`, which
the tools' tests import or read, #11205) and by every full-scope run, and a failure blocks through `ci-ok`.

**Every test file runs in some job** (#8840). `.github/scripts/tool-tests.test.mjs`, in the `repo` job, reads the commands
of the jobs and fails with the name of each `*.test.*` file that none of them runs. `soul-tools` also runs the tests in
the tools' folders that need no Rust, media, ffmpeg or browser (`TOOL_DIRS` in `.github/scripts/tool-tests.mjs`), and
`mars-engine` those beside the renderer's sources. The few too slow for a pull request (`SLOW`) run daily, in `packages`.
What only a person starts is listed by name with its reason (`BY_HAND` in `.github/scripts/tests-not-run.mjs`).

## Self-hosted runners

The `qualify` legs that `ci-scope.mjs` marks `heavy: true` (the legs
whose hosted median is over about 8 minutes: `packages`, `launcher-*`) run on the runners named by the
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
