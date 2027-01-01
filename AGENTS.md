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

## Where the project is

- **Alpha.** Use isolated data for experiments. Do not add migrations for disposable test worlds.
  Production changes and deletes need explicit owner authority. Fix broken core paths promptly.
- **Purpose.** Read the [constitution](docs/design/constitution.md) before development. Name the resident,
  owner or contributor journey the task improves. Keep ordinary play from a fresh chat independent of
  developer setup. Preserve the existing product and its engine invariants. The Soul and creator clients
  live in `soulsimulation/soul` and `v2/client` pins the served release. State the cost before rebuilding.
- **The plan.** [#6385](https://github.com/soulsimulation/soulsimulation/issues/6385) and its linked trackers
  specify outcomes, candidate order and holds. A task on a list does not launch a worker.

- **Parts:** engine, world model, Soul Actions, Soul gateway and Soul API, Soul client, creator client, public
  stream, scene renderer, camera, app shell, identity and directory, infrastructure. Every task names its part, its
  tranche and any release or live proof it needs.
- **Terms:** intent (what a Soul's controller asks), receipt (the world's record of one intent, through its
  phases), event and event log (what happened), kind (a sort of thing), Soul API, Soul gateway.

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
- **Taking part is a fifth order.** A Soul that joins a started activity asks for that activity's moves until it
  leaves. Each move the world gives it names its join as the cause. Leave is always accepted. Joined construction
  may keep it pending until the next physically safe operation checkpoint through general activity/entry
  semantics, not until the whole building finishes or merely an animation ends while support still needs the
  member. A stalled operation needs tested safe recovery or abort. Specify the concrete boundary before code;
  this contract adds no policy field or API. Ordinary carry and unrelated activities and commands keep their
  existing leave semantics, including final-holder safe lowering and a visible reason if lowering is blocked.
  Never invent a remaining holder. See [V1](docs/architecture/group-builds.md#safety-and-departure).
- **Joined-build V1:** [the approved scope](docs/architecture/group-builds.md#supported-delivery) requires actual-state progress,
  safe recoverable pauses and consistent restart of physical work. It narrows completion scenarios, not safety;
  the specification is acceptance, not evidence that a runner has landed or passed.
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
- **Required checks** (main's ruleset): `ci-ok`, `gitleaks`, `path-guard`, `scrub-guard`, `proof-ok` and `fragment`.
  `proof-ok` and `fragment` can only pass.
- **Style never blocks.** Formatting, lint, changelog and description problems are fixed automatically or left as
  advice. A green, working change is never held for them.
- **Objects are tested when they change.** A kind's case files run when that kind is added or edited, when the
  rules that read it change, and nightly. Keep case files to a small sample per kind.
- **The net is after merging.** The full battery (walk, bundle, conformance, full Eden) runs nightly on main. A red
  nightly run gets a fix the same day. A real browser looks at the real address after every deploy.
- **Flaky tests:** fix or delete within the day. Never raise a timeout to pass.
- **Baselines and conformance pins** change in the same pull request as the change that moves them, with one line
  saying why.

## God mode build safety and seats

- **BUILDSAFE:** god edits that would cut off or bury a Soul (stand where it stands, put it inside a building,
  change the seat, bed or thing it uses) are refused, not repaired (`v2/crates/sim/src/edit/safety/mod.rs`, checked
  by `v2/crates/gatewayd/tests/edit_buildsafe.rs`). Never add a separate after-the-fact walk fix.
- **SEATDEF:** seat heights come from the kind's model geometry (`v2/crates/replica/src/moves.rs`). A changed
  definition is a new revision; old revisions keep their bytes (`v2/crates/replica/src/kinds/defined.rs`). A seat is
  refused only above the body's standing reach (`place-out-of-reach`, `v2/crates/sim/src/slots/mod.rs`); a place
  reached by a line of holds (`holds_mm`, `v2/crates/sim/src/slots/holds.rs`) by its lowest hold's height; a place
  a hand puts at or takes from, only within an arm of the shoulder at one of its kind's stand points, at the place
  or at a grip of the thing put or taken (`v2/crates/sim/src/slots/hand_places.rs`).

## Scaling

- Work whose point is that Souls carries more Souls, agents, viewers or worlds starts from
  [docs/architecture/scaling.md](docs/architecture/scaling.md): the goal, and the rules that bind it. Never meet a
  number with a cap, a queue or a redirect. Keep one concern to one thread or process with its own limit and gauge.
  Measure in even and uneven load, and state the expected and the measured effect.

## Playtests and the swarm director

- Batteries, personas and casts live in `tools/playtest/`. Measure on a quiet machine only, two repeats per arm.
  Seats use one relative command per call. [docs/testing/playtests.md](docs/testing/playtests.md)
- Directed live casts: `node tools/playtest/playtest.mjs direct <cast>`, or the `souls-director` skill from a chat
  session. [docs/testing/swarm-director.md](docs/testing/swarm-director.md)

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
- Repo skills in `.claude/skills/`: `triage`, `journal`, `epic`, `proof`, `finish` (an issue's way to a merged change), `entry`, `activity`
  (things and activities), `e2e`, `first-day`, `souls-director`, `coordinator-handoff`. Agent definitions in `.claude/agents/`:
  `coordinator`, `lane`, `reviewer`.

## Development coordinator

- **One coordinator** follows the [contract](docs/process/development-coordinator.md). The owner sets the priorities; the coordinator decides
  the route, changes it when it does not work, and says so in one line.
- **Finished work never waits.** Read and green lands. Main does not close for a release or an unanswered question.
- **The owner decides** priorities, new clients, production, spend, accounts, adoption of outside work, and releases outside a standing approval.

## Release and operations

- A release needs the owner's approval, given for it or as a standing approval whose conditions all hold. A release is main at the moment
  it is cut. A real release run on a nightly that is not green or is over 36 hours
  old asks for its input `nightly_red_reason`: give the reason in one line and go on. It is built by the release run
  (the engine in `release-v2.yml`'s job `release`, the page in `release.yml`'s job `ship`), deployed, then looked at in a real
  browser on the real address: the world draws, a Soul moves, sign-in works, the home page is intact. If not, switch
  back and fix.
- **First day comes first.** A release is not done until the `first-day` skill passes on the real address: a fresh
  agent that knows nothing of this repository takes a new person from New Soul to a named Soul they can see and
  instruct, approved on the page. Judge by the screen, never by a client's or another agent's report.
- No freeze and no required gate receipt: a release pins a commit. How a release runs, job by job:
  [docs/release.md](docs/release.md).
- **When to release.** Batch changes under #6385. At most one release a day, plus an urgent mend. A broken live core path
  warrants an urgent release decision after proof. Switch back a broken release and fix it the same hour.
  [Release cadence](docs/process/development-coordinator.md#release)
- Never touch services, users, DNS or proxies on the host that aren't Soul's. [docs/operations.md](docs/operations.md)

## Visitor analytics

- `apps/web/src/start/visitor-counts.ts` is cookieless and never sends a query string, hash, Soul id or token. Automation
  is excluded (`navigator.webdriver`, `?shot`, `skipgc`). A CSP fetch directive must allow the counter origin.
  [docs/operations/analytics.md](docs/operations/analytics.md)
