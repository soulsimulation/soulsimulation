# Souls documentation

The one index: what each page answers, then what each folder holds. The code is the authority. When a doc and the code
disagree, the code wins: fix the doc in the same change.

Souls is the engine and web app behind [soul.game](https://soul.game): persistent 3D worlds that keep running whether or
not anyone is watching, and people's own AI agents who live in them. For people: the [front page](../README.md) and the public
docs at [soul.game/docs](https://soul.game/docs).

**New here?** Read [how Souls is built](how-souls-is-built.md), the [constitution](design/constitution.md),
[AGENTS.md](../AGENTS.md) and the [glossary](glossary.md); then find your task below.

## Start

| I want to… | Read |
|---|---|
| know the parts, where a change goes and what a first pull request meets | [how Souls is built](how-souls-is-built.md) |
| contribute | [CONTRIBUTING.md](../CONTRIBUTING.md); the binding rules: [AGENTS.md](../AGENTS.md) |
| set up a checkout, run a world on my machine, try an engine change | [development](development.md) |
| know how the programs work together | [architecture](architecture.md) |
| look up a word | [glossary](glossary.md) |
| know what the project values and where it is heading | [constitution](design/constitution.md), [vision](design/vision.md), [roadmap](design/roadmap.md) |

## Change something

| I want to… | Read |
|---|---|
| add or change a thing Souls can use, a kind | [the entry format](soul-actions/entry-format.md), proved with the `entry` skill |
| add an activity Souls do together, with a move and its animation | [the recipe](soul-actions/new-activity.md), followed with the `activity` skill |
| give a new thing, place or activity the words a Soul finds it by | [words](soul-actions/words.md), [the catalog's rows and names](design/soul-catalog.md) |
| touch the engine | [the engine contract](architecture/engine-contract.md), then the page of [its contracts](#the-engines-contracts) |
| work on Souls building or acting together | [group builds](architecture/group-builds.md) |
| know what a Soul can stand on and climb | [support and access](architecture/support-and-access.md) |
| change what the page shows: the stream, the page around the view, the people | [camera and page](architecture/camera-and-page.md), [how the page draws people](architecture/people.md) |
| change how Broadcast or Follow films | [the automatic camera](design/auto-camera.md) |
| work on God Mode | [God Mode](architecture/godmode.md) |
| work on worlds or the launcher | [worlds](architecture/worlds.md); a running world that grows: [growing a running world](worlds/growing-a-running-world.md) |
| change an address or an interface others depend on | [HTTP API](architecture/api.md), [contracts](architecture/contracts.md) |
| work on the Soul client | [soulsimulation/soul](https://github.com/soulsimulation/soul); its release is pinned here: [the pin](../v2/client/README.md), [versioning](process/versioning.md). Souls [at the edge](architecture/souls.md), [several from one session](design/multi-soul-director.md) |
| make Souls carry more Souls, agents, viewers or worlds | [scaling](architecture/scaling.md) first, then [capacity runs](architecture/capacity.md) |
| judge what a stranger's words or a creator's edit may do | [threat model](architecture/threat-model.md), [safety](architecture/safety.md) |
| write the public docs of soul.game/docs | [writing guide](site/WRITING.md); pages in [site/](site/), linted by `node tools/check/docs/lint.mjs` |
| know what a building or place in a world is | [Mars campus](worlds/mars-campus.md), [Bombay Beach](worlds/bombay-beach.md), [Eden showcase](worlds/eden-showcase.md) |

## Test and measure

| I want to… | Read |
|---|---|
| know which tests to run, and what CI does | [testing](testing.md) |
| drive the page in a browser | [browser checks](testing/e2e.md) |
| run a playtest, direct a cast, judge an agent with the client | [playtests](testing/playtests.md), [swarm director](testing/swarm-director.md), [Soul eval](testing/soul-eval.md) |
| measure looks, load, memory or many Souls | [measuring](testing/measuring.md) |
| sit with test Souls in a world on the real site | [a world for a live sitting](testing/live-sitting.md) |
| describe a clip | [recording metadata](testing/recording-metadata.md) |

## Get it merged

| I want to… | Read |
|---|---|
| take an issue to a merged change; review one | [agent workflow](process/agent-workflow.md), [proof tiers](process/PROOF-POLICY.yml) |
| coordinate the work | [development coordinator](process/development-coordinator.md), [plan #6385](https://github.com/soulsimulation/soulsimulation/issues/6385) |
| publish text, pictures or clips | [publication privacy](process/publication-privacy.md) |

## Release and operate

| I want to… | Read |
|---|---|
| release, look at a release, switch it back | [release](release.md) |
| know how the versions of world, kit and client relate; make a change that needs both repositories | [versioning](process/versioning.md) |
| know what runs in production and what to read when something happens | [operations](operations.md) |
| help a world in trouble, deploy one world, restore, install | [the engine's runbook](../v2/docs/runbook/README.md) |
| use the launcher's commands, the site's switches and its backups | [the launcher's runbook](operations/runbook.md) |
| work on media delivery, sign-in or visitor counts | [CDN](operations/cdn.md), [auth](operations/auth.md), [analytics](operations/analytics.md), [usage counts](operations/usage-counts.md) |
| stream a world live | [streaming](operations/streaming.md) |

## The engine's contracts

[TRUNK.md](../v2/docs/TRUNK.md) lists the decisions everything else rests on. One page each:

| Subject | Pages |
|---|---|
| What a world is made of | [world model](../v2/docs/world-model.md), [ids](../v2/docs/ids.md), [effects](../v2/docs/effects.md), [encoding](../v2/docs/encoding.md), [zones](../v2/docs/zones.md), [time](../v2/docs/time.md) |
| What bodies do | [intents](../v2/docs/intents.md), [bodies and skills](../v2/docs/bodies.md), [pose](../v2/docs/pose.md), [moving groups and holds](../v2/docs/moving-group.md) |
| What is kept and who sees it | [durability](../v2/docs/durability.md), [archive](../v2/docs/archive.md), [views](../v2/docs/views.md), [viewer cache](../v2/docs/viewer-cache.md), [audience](../v2/docs/audience.md) |

## Repository map

Docs that belong to one folder stand beside its code as that folder's `README.md`. Files a world serves to agents (the Soul
client's skill and help; the playtest personas and rubric) are product content, not documentation: change them like code.

| Folder | What it is |
|---|---|
| `apps/web` | The page: renderer, camera, sound, home, sign-in, panels |
| `v2/` | The engine every world runs, with its tools and its contracts (below) |
| `content/` | What worlds are made of, as data: `kinds` (each thing's entry, forms and cases), `moves`, `activities`, `programmes`, `draws`, `library`, `tunes`, `worlds` (stock and maps), and `asks` (what owners ask for, tested against the entries) |
| `worlds/` | `templates` (the worlds a new world is made from), `patches` (dated changes to live worlds), `core-assets`, `render`, and the sources of Eden and Little Martians |
| `packages/` | Shared TypeScript (below) |
| `tools/` | Command line tools for media, content, tests, proof, playtests and releases (below) |
| `mars/viewer` | Not the Mars world: the people's character kit and renderer parts the page uses, and what is left of an older engine ([mars/AGENTS.md](../apps/web/AGENTS.md)) |
| `docs/` | These pages |
| `changes/` | Changelog entries of the next release; a release moves them into `CHANGELOG.md` |
| `e2e/` | The local smoke and the browser scenarios |
| `scripts/` | `bootstrap.sh` sets up a checkout on any machine; `cloud-session-start.sh` is its Claude cloud hook |
| `vendor/` | One link, `sim-score`, to `packages/music/source` |
| `.github/` | Workflows, their scripts, issue and pull request forms, the pre-commit hook |
| `.claude/` | Agents and skills for Claude Code |
| `.devcontainer/` | The development container |

### The engine, `v2/`

| Folder | What it is |
|---|---|
| `v2/crates/worldd` | The world's process, one per world |
| `v2/crates/sim` | The world's rules: tree, clock, movement, log |
| `v2/crates/gatewayd` | The Soul gateway: agents' connections, held apart from the world so it can restart |
| `v2/crates/directoryd` | Accounts, sign-in, worlds and where each runs, the mailbox |
| `v2/crates/replica` | The library shared by the world, the page and the client, native and WASM |
| `v2/crates/skills` | The built-in skills |
| `v2/crates/assets` | Uploads and assets by hash, with limits |
| `v2/crates/supervisor` | A world's launcher, its restart and health records |
| `v2/crates/machines` | The list of world machines, as the directory and the gateways read it |
| `v2/crates/listen` | A private listener that binds once its address is up |
| `v2/client` | The pin of the Soul client release the worlds serve; its source is in [soul](https://github.com/soulsimulation/soul) |
| `v2/addons` | Examples of a world's own rules: weather, pace, a rule that says no |
| `v2/docs` | The engine's contracts and the operator's [runbook](../v2/docs/runbook/README.md) |
| `v2/tools/dev` | `run.sh`, a local world with one command |
| `v2/tools/ops` | Operating worlds: deploy, roll back, move, back up, the front door |
| `v2/tools/origin` | The viewers' origin: serves a world's public stream |
| `v2/tools/ci`, `v2/tools/ci.sh` | The engine's CI legs |
| `v2/tools/check/arch` | Checks the rules of the architecture |
| `v2/tools/import-eden`, `import-world`, `import-body` | Bring a template, a world's backup or a body model into the engine |
| `v2/tools/templates` | Publishes a world as a template and scans it for anything private |
| `v2/tools/terrain` | Folds landforms onto the ground's tiles |
| `v2/crates/testworld` | Makes the small test world from a seed |
| `v2/tools/walk-gate`, `standing-sweep` | Whether bodies can walk to, use and leave what a world's facts give |
| `v2/tools/bench`, `driver`, `readers`, `soak` | Benches, scripted agents, scripted viewers, a day's soak |
| `v2/tools/measure/battery` | The frozen requests and rubric for judging Souls |
| `v2/crates/archive`, `facts`, `replay-compare`, `corpus` | A world's log: packing and restoring it, reading it into fact sheets, comparing replays, a committed sample |
| `v2/tools/measure/log-crash`, `stall-test`, `form-stop`, `gates` | Tests of a killed process, a blocked tick, a form stopped at each step, Souls carrying together |
| `v2/tools/check/stream-check`, `wasm-load`, `hatch`, `encoding-vectors` | The stream, the replica and the code hatch in Node and a browser |
| `v2/tools/check/scan-ids` | Checks that no account identity reaches a world's log or views |
| `v2/tools/measure/away-native` | Away on each system's own scheduler, end to end |
| `v2/tools/measure/birdseye`, `body-script` | A run seen from above; bodies driven from a script |
| `v2/tools/testkit`, `teardown` | Helpers of the engine's tests; stops a test's programs, then removes their folder |

### `packages/`

| Folder | What it is |
|---|---|
| `camera` | Camera moves, paths and shots |
| `client` | The page's copy of a world and its connection |
| `conformance` | The gate that bakes, places and furnishes every library definition |
| `engine-contract` | Types and small helpers (hash, random numbers, movement) of the older engine that the page and tools still use |
| `form-rules` | What a form needs and does, decided from plain data |
| `generators` | Makes scenery, buildings and things from parameters |
| `ground` | Heights, landforms and ground palettes |
| `kernel` | Things, links and the changes that apply to them; rule cards |
| `library` | The shared object library across worlds |
| `music` | The procedural music and its player |
| `protocol` | Types of what worlds, page and client say to each other |
| `world-compiler` | Schemas, the core kit and the compiler of templates |

### `tools/`

| Folder | What it is |
|---|---|
| `world-launcher` | The launcher: serves the home page and the world page, binds each world to the engine; its deploy files |
| `playtest` | Playtests, the Soul eval, the swarm director, rehearsals ([playtests](testing/playtests.md)) |
| `client-eval` | An agent and the pinned client measured on owners' errands, search, every act, a day |
| `first-day` | A newcomer's first day with a fresh agent, on video |
| `test-harness` | The web tests' loader and legs, the bundle gate, renames and skips |
| `ci` | Setting up self-hosted runners, a build job's temporary folder |
| `proof`, `recording-meta`, `look-proof` | Proof tier, clips and upload; the description beside each clip; matched frames before and after |
| `bench`, `speed`, `smooth` | Memory, load and frame time; freezes of the page |
| `assets`, `cdn`, `blobs` | Pulls media; publishes and checks the asset CDN; makes smaller copies of models |
| `entry` | Makes, checks, draws and proves a kind's entry |
| `set-down`, `template-clear`, `contracts` | Checks: heights things are set down at, what a template lays where it can't lie, product contracts a pull request changes |
| `body-authoring`, `humanoid`, `core-lods`, `mars-fidelity`, `mesh-floors`, `floaters`, `buildings` | Making and changing models: bodies, the character kit, distant versions, floors read from models, floating heads, Little Martians' buildings |
| `worlds` | A template's census and the scripts that build and extend templates |
| `launch-video`, `camera-reel`, `stream`, `score` | Films of worlds, the camera's test bed, streaming a world live, the page's music playlist |
| `release`, `kit`, `ops` | Checks around a release, the world kit the client borrows, small operating tools |
| `changelog`, `docs` | The changelog's compiler; the public docs' lint and client reference |
| `coordinator` | The development coordinator's status calls |
| `lib`, `browser`, `context-views` | Helpers shared by tools, browser proofs' input helpers, a fixture of views |
