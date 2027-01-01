# AGENTS.md

Rules for anyone changing this repository, human or agent (Claude Code, Codex, Cursor, …). `CLAUDE.md` imports this
file. Keep it short: every rule here binds; detail lives in the linked docs.

## What this is

This repository is `soulsimulation/soulsimulation` (renamed from `soulsimulation/souls` on 13 Dec 2026; GitHub redirects the old name). The product keeps its name: Souls.

Souls, the engine and web app behind soul.game: persistent worlds, Souls driven by their owners' own agents at the
edge, and god mode for world creators. The engine is `v2/` (`worldd`, `gatewayd`, `directoryd`); the site is the
launcher (`tools/world-launcher`). The page and its renderer are `apps/web` (its invariants:
[apps/web/AGENTS.md](apps/web/AGENTS.md)). The old engine runs nowhere; what the page still takes from it stands in
`apps/web/src/old-worlds`, `packages/client` and `packages/engine-contract`, and in the small functions
[apps/web/AGENTS.md](apps/web/AGENTS.md) names. **Code wins over docs**; fix a doc you find wrong. Start at
[docs/README.md](docs/README.md).

## Open this page when

The sections linked here bind like the rules on this page, for whoever does the work and whoever reads it. All other questions: [docs/README.md](docs/README.md).

| You are about to do, or to review | Read first |
|---|---|
| a task in a fresh worktree; running one test | [A worktree for one task](docs/development.md#a-worktree-for-one-task), [One test](docs/development.md#one-test) |
| something Souls do, build or carry together; joining and leaving | [Rules that bind joined work](docs/architecture/group-builds.md#rules-that-bind-joined-work) |
| what a god edit may do to a Soul; a seat, a hold or a reach | [build safety and seats](docs/architecture/engine-contract.md#god-mode-build-safety-and-seats) |
| more Souls, agents, viewers or worlds at once; any cap, queue or redirect | [scaling](docs/architecture/scaling.md#in-short) |
| a playtest, or directing a cast of Souls | [playtests](docs/testing/playtests.md#rules) |
| a red check; which checks are required; a kind's case files | [what CI runs, and why it is red](docs/testing/ci.md), [rules for checks](docs/testing.md#rules-for-checks) |
| **switching a broken release back** | [rollback](docs/release/rollback.md) |
| a release; mending a live world | [rules for every release](docs/release.md#rules-for-every-release), then [operations](docs/operations.md) |
| the visitor counter or the page's CSP | [analytics](docs/operations/analytics.md#the-rule) |
| choosing or naming a task, its part, its tranche | [the plan and the parts](docs/process/agent-workflow.md#the-plan-and-the-parts-of-the-project) |
| sorting new issues; a goal of several pull requests | [triage](docs/process/triage.md), [tranche](docs/process/tranche.md) |
| handing out work, or landing it | [the coordinator's contract](docs/process/development-coordinator.md) |
| a word such as intent, receipt, event or kind, in code or text | [the terms](docs/glossary.md#the-terms-the-rules-use) |

## Where the project is

- **Alpha.** Use isolated data for experiments. Do not add migrations for disposable test worlds.
  Production changes and deletes need explicit owner authority. Fix broken core paths promptly.
- **Purpose.** Read the [constitution](docs/design/constitution.md) before development. Name the resident,
  owner or contributor journey the task improves. Keep ordinary play from a fresh chat independent of
  developer setup. Preserve the existing product and its engine invariants. The Soul and creator clients
  live in `soulsimulation/soul` and `v2/client` pins the served release. State the cost before rebuilding.

## Setup and everyday commands

- Node ≥ 22.18 runs TypeScript by type stripping: no `enum`, no parameter properties, no other non-erasable syntax.
  pnpm 10: `pnpm install --frozen-lockfile`, then `pnpm assets:pull` (media is not in git).
- Local world: `v2/tools/dev/run.sh --port <port> --dir .local/dev` (dev sign-in, no model, no page; needs `caddy`);
  with its page: `v2/tools/dev/run.sh --copy pond-village --page`. See [docs/development.md](docs/development.md).
- Before a PR: `pnpm typecheck` (or `tsc -p` for the packages you touched), `node --test` on the affected test files (of `apps/web` with
  `--import=./tools/test-harness/web-loader.mjs`), and the walk and bundle checks below when your change can affect them. What to run when:
  [docs/testing.md](docs/testing.md).

## Minds, money and data

- Local and test minds are **fake** (`BRAIN_MODE=fake`; anything else means live). Never run a live model unless the
  task is testing the models.
- The model budget is at most $1 per world per rolling 24 h, default $0.50, reserved before each provider call. Never
  raise it in code or tests.
- New worlds need a verified human owner. One god per world.
- Tests never use production data, production databases or ports of running services. Use an isolated `DATA_DIR`
  under an ignored path (`.local/`).
- Never commit secrets, `.env`, `deploy.env`, databases, run outputs or media. Never bypass the secret scanner or
  commit hooks (`--no-verify`).
- Never publish device details (personal paths, usernames, hosts, private IPs, SSH targets, local URLs, resource ids)
  in GitHub text, commits, proof or media. Run `node tools/proof/publication.mjs` on outgoing text/JSON; it cannot
  read pixels, audio or media metadata, so inspect those yourself. [Publication privacy](docs/process/publication-privacy.md)

## Engine invariants

- The engine core is deterministic: fixed tick, no `Date.now` or `Math.random` (randomness comes from the world RNG),
  named diagnostics. Kernel changes apply or are refused with a reason.
- Never bypass support, ownership or admission; never move through forbidden geometry, teleport or silently respawn.
  Renderers, pose adapters and cameras observe state and never own a second movement path.
- **A build never stands still.** Where a step of a joined build has stood for 60 seconds, the world finishes it: the
  part goes into its place or comes out, and whoever is in the way is moved aside. One general rule, up and down; in a
  build it goes before the line above.
- A local failure never stops the clock, the UI or unrelated actors; invariant corruption stays visible and contained.
- Skipped, `FIXME` and `TODO` checks count as unproved. Golden baselines change only with proof of an intended change.
- **No mechanism for one family.** Engine code names no kind and no part's role; what a kind needs, its entry says.
  A mechanism only racks could use is sent back in review. CI fails on a kind name in engine source.
- **General names.** A new fact, field, record or refusal is named for what it is (assembly, place, join point, open
  joins, holder, contact), never bay, beam or joist. Old names change when their code is touched.
- **Drawing follows the world's contacts.** Where the world says a hand or foot touches, the page puts it there. Each
  new visible action publishes its contacts. A page-side offset is a listed stand-in and never contradicts a world fact.
- **Racks first, never racks only.** Each design names one assembly that is not a rack and checks its rule on it.
- **Agents build from facts.** Every step is a published fact with its command; one only a test driver knows is a defect.
- Contract: [docs/architecture/engine-contract.md](docs/architecture/engine-contract.md).

## Checks

- **One check before merging:** `ci` on the pull request: build, plus the tests for the area the change touches.
  Before pushing a `v2/` change, run `v2/tools/ci.sh quick`. `ci` runs again on the merge group, where it only
  compiles the combined code (job `group-check`); no test runs twice.
- **Style never blocks.** Formatting, lint, changelog and description problems are fixed automatically or left as
  advice. A green, working change is never held for them.
- **The net is after merging.** The full battery (walk, bundle, conformance, full Eden) runs nightly on main. A red
  nightly run gets a fix the same day. A real browser looks at the real address after every deploy.
- **Flaky tests:** fix or delete within the day. Never raise a timeout to pass.
- **Baselines and conformance pins** change in the same pull request as the change that moves them, with one line
  saying why.

## How work is done

- **A lane owns one feature:** an issue that names its zone, one scene that proves it works, and a limit in agent-hours. The lane
  mends everything in the zone that the scene needs, in one go, and notes each find in that issue. Outside the zone it leaves a note,
  or mends it when that takes under 30 minutes and nobody holds the file. At the limit it stops and reports, finished or not.
- **One branch `agent/<issue>-<slug>` and one worktree per task.** Small pull requests. Unfinished work sits behind
  a flag. No status, brief or report files in the tree.
- **Pull requests.** Link the task, summarize the change and give evidence against acceptance. For a
  visible change inspect the served page and include a short, uncut, real-speed clip. Follow the
  [motion review](docs/design/constitution.md#reviewing-motion) for movement and timing.
- **Merging.** Every change to code, the engine core included, gets one fresh reader who did not write it; their GO on the
  final patch is the sign-off. Documents and data need none, with [a few exceptions](docs/process/agent-workflow.md#review).
  Resolve findings before merge. Policy changes and adoption of outside contributions remain with the project owner. Respect
  all required checks and [what the train holds](docs/process/agent-workflow.md#the-merge-train).
- **Completion.** A qualified implementation lands at merge. Deployment and live proof are separate.
  Tick a proof only with evidence for the criterion on the intended build. Keep missing checks visible.
  A feature is finished when somebody who did not build it has seen its scene work in main, and its lane has cleaned up.
- Repo skills in `.claude/skills/`: `proof`, `finish` (an issue's way to a merged change), `entry`, `activity`
  (things and activities), `e2e`, `first-day`, `souls-director`, `coordinator-handoff`. Agent definitions in `.claude/agents/`:
  `coordinator`, `lane`, `reviewer`.

## What the owner keeps

- **The owner decides** priorities, new clients, production, spend, accounts, adoption of outside work, and releases outside a standing approval.
- Never touch services, users, DNS or proxies on the host that aren't Soul's. [docs/operations.md](docs/operations.md)
