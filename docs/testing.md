# Testing

Souls has four layers of checks. Run the cheapest one that proves your change, and let the proof tier decide what a PR
needs.

| Layer | What | Where it runs |
|---|---|---|
| Unit and typecheck | `node --test` suites per package, `tsc` per package | your machine, CI |
| Gates | walk, crowd, bundle, controls, conformance | your machine (focused), CI, the release workflow (controls) |
| Browser e2e | the local smoke (`node e2e/local-smoke.mjs`), the browser scripts and Markdown scenarios | your machine, CI |
| Playtests | scripted or live agents play Souls in a local world, judged by what the world shows | a quiet machine |

All of them use isolated data directories, and all but a playtest with live seats use fake minds. Only the controls gate
opens production: it clicks, and never submits a form or signs in. What measures rather than checks is in
[measuring](testing/measuring.md).

| When | Open |
|---|---|
| you don't know which checks your change needs | [What to run when](#what-to-run-when) |
| a check on your pull request is red, missing or says "Full CI deferred" | <a id="ci-window"></a>[What CI runs](testing/ci.md#ci-window), on [main](testing/ci.md#ci-on-main), on [our own runners](testing/ci.md#self-hosted-runners)<a id="self-hosted-runners"></a> |
| CI says a test is gone: you renamed, removed or skipped one | <a id="renames"></a>[Renames](testing/ci.md#renames) |
| a `v2-…` leg is red, or you add a slow test to `v2/` | [the engine's tests in CI](testing/engine-tests.md) |
| you changed ground, a building, navigation or god builds, or the walk is red | <a id="walk-gate"></a>[Walk gate](testing/gates.md#walk-gate) |
| the page's bundle grew, or `budget.mjs` is red | [Bundle gate](testing/gates.md#bundle-gate) |
| a crowd, a stair under load, or going back to the live release is red at night | <a id="crowd-gate"></a>[Crowd gate](testing/gates.md#crowd-gate), [the stair](testing/gates.md#the-stair-under-load), [going back](testing/gates.md#going-back-to-the-live-release) |
| a header control fails on the live page | <a id="controls-gate"></a>[Controls gate](testing/gates.md#controls-gate) |
| you changed a library def and its geometry budget or hash is refused | [Conformance](testing/gates.md#conformance) |
| you measure speed, load or frames (the wide runner, the look proof) | [measuring](testing/measuring.md) |
| you need a clip and this machine is busy | <a id="recording-a-proof-clip-on-a-gpu-runner"></a>[a proof clip on a GPU runner](testing/clip-runner.md) |

## What to run when

| Change | Run before the PR |
|---|---|
| Docs, tools only | links resolve; the tool's own tests if it has them |
| Launcher, tools or package logic | `node --test` on touched files, `tsc -p` of touched packages |
| Engine v2 (`v2/`) | `v2/tools/ci.sh quick` before each push; the touched crate's or client's tests |
| Anything that can move geometry, navigation or god builds | add the walk gate |
| Web app | `pnpm --filter @souls/web build`, the bundle gate, the local smoke, an uncut clip of the changed journey |
| Library defs, generators, compiler | `library.test.ts` and `catalogue-checks.test.ts` (budgets and holds), conformance, plus a supplement when a revision changes |
| Soul behaviour, navigation, the shared protocol | the above plus a scenario playtest with two repeats per arm |
| Release head | a green full run of CI on main, then the release workflow ([the release](release.md)) |

Don't re-run a check that passed on the same tree.

## Rules for checks

- **Required checks** (main's ruleset): `ci-ok`, `gitleaks`, `path-guard`, `scrub-guard`, `proof-ok` and `fragment`.
  `proof-ok` and `fragment` can only pass.
- **Objects are tested when they change.** A kind's case files run when that kind is added or edited, when the
  rules that read it change, and nightly. Keep case files to a small sample per kind.

## Unit tests and typecheck

Every world runs on the new engine, `v2/` (Rust: `worldd`, `gatewayd`, `directoryd`, the page's replica). Its checks:

```sh
v2/tools/ci.sh quick                         # before each push of a v2/ change: format, Clippy, the small checks
(cd v2 && cargo test -p gatewayd)            # one crate's tests
(cd v2 && cargo test -p worldd --test <file>)  # one test file
```

`v2/tools/ci.sh <leg>` runs one CI leg as CI does ([CI window](testing/ci.md#ci-window)). The rest of the repository is TypeScript
and JavaScript:

```sh
pnpm typecheck                               # every package (tsc --noEmit)
pnpm lint                                    # oxlint over the whole repository, a few rules (.oxlintrc.json); advice, in under a second
node --test tools/world-launcher/agents-relay.test.mjs   # one file
node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/world/WorldEntityLayer.water.test.ts   # one web file, as CI runs it
pnpm test:mars                               # the tests of the renderer: src/people, src/things and src/replay of apps/web
pnpm test:client                             # the client-eval suite
pnpm test                                    # everything (slow; prefer the focused forms)
```

The Pip authoring example's renderer test is manual, not part of CI: it needs pulled media and loads renderer code
with parameter properties, so run `node --experimental-transform-types --test tools/make/body-authoring/robot/robot.test.mjs`
when you change `tools/make/body-authoring/robot/` or the humanoid renderer it fits.

Web unit tests (`apps/web/src`, `apps/web/test`) run in CI through `tools/test-harness/web-suite.sh`, all of them, with
the web loader: it gives the page a `location` and stands in for Vite's `import.meta.glob`. Without it, some layer tests
fail at import under a bare `node --test`; that is not a failure of the code. CI runs the suite in four parallel legs,
`web-0` to `web-3` (`web-suite.sh <leg>`), split by measured seconds per file as the launcher legs are
(`.github/scripts/test-legs.mjs`, #8363); with no leg the script runs everything.

`pretest` checks that the media the tests read is in place (`pnpm assets:pull` fixes it). Server tests run with
`--test-concurrency=1`. Prefer `node --test` on the files you touched while iterating; the full suite belongs to CI.

### Pre-push quick check

Before pushing a `v2/` change, run `v2/tools/ci.sh quick`
(about a minute warm): `cargo fmt --check`, the `no-kind-names` rule and Clippy with warnings as errors on the crates
the branch changed against its merge base with `origin/main` (uncommitted and untracked files included;
`V2_QUICK_BASE` names another base). A change to the workspace `Cargo.toml`, `Cargo.lock`, `clippy.toml` or the
toolchain file lints the whole workspace. It is not a CI leg and replaces none: it exists so a three-second rule
never costs a CI run. A crate whose dependents break is still CI's catch.

## Browser e2e

The quick proof that the app works is the local smoke: one command boots an isolated instance, opens a world in headless
Chromium and checks that a person is drawn with no console errors and no failed requests.

```sh
PLAYWRIGHT_BROWSERS_PATH="$PWD/.e2e/browsers" pnpm --filter @souls/web exec playwright install chromium   # once
node e2e/local-smoke.mjs --build                 # any free port; --port N or E2E_PORT=N to choose; --clip for a video
```

[testing/e2e.md](testing/e2e.md#local-smoke) has its checks, output and exit codes, the browser scripts of
`apps/web/test`, which [browser channel](testing/e2e.md#browser-channel) to launch, the scenarios in `e2e/scenarios/`
and custom journeys with owned attempts.

## Playtests and the swarm director

- [testing/playtests.md](testing/playtests.md): scenarios, batteries and rehearsals play Souls in a local world; how to
  run them and how to judge them.
- [testing/soul-eval.md](testing/soul-eval.md): how well an agent drives one Soul through the client, instruction by
  instruction.
- [testing/swarm-director.md](testing/swarm-director.md): `node tools/playtest/playtest.mjs direct <cast>` directs
  several scripted Souls from a cast file.
- [testing/recording-metadata.md](testing/recording-metadata.md): what every recording tool writes beside its clip.

## Proof tiers

A PR's tier comes from the paths it changes, mapped in [process/PROOF-POLICY.yml](process/PROOF-POLICY.yml);
`node tools/proof/tier.mjs` prints the tier of your diff, and a `tier:Tn` label can raise it. In short: T0 (docs,
tools) needs lint; T1 (logic) focused tests and typecheck; T2 (visible behaviour) adds an uncut real-speed clip on a
fake-mind world; T3 (Soul behaviour, navigation, the shared protocol) adds a scenario playtest; T4 is the release head. A task ends at merge; its capability is done when it has been walked on the real URL
with real input ([agent workflow](process/agent-workflow.md)).
