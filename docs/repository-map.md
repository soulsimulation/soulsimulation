# Repository map

What each folder is. Where a kind of change goes is in [how Souls is built](how-souls-is-built.md); which document answers a
question, in [the documents' index](README.md); where a folder went that is no longer there, in
[development](development.md#a-path-that-is-gone).

Docs that belong to one folder stand beside its code as that folder's `README.md`. Files a world serves to agents (the Soul
client's skill and help; the playtest personas and rubric) are product content, not documentation: change them like code.

| Folder | What it is |
|---|---|
| `apps/web` | The page: renderer, camera, sound, home, sign-in, panels ([what lies where](../apps/web/README.md), [its rules](../apps/web/AGENTS.md)); the static files beside it, such as the people's character kit, in `public-assets` |
| `v2/` | The engine every world runs, with its tools and its contracts (below) |
| `content/` | What worlds are made of, as data: `kinds` (each thing's entry, forms and cases), `moves`, `activities`, `programmes`, `draws`, `library`, `tunes`, `worlds` (stock and maps), and `asks` (what owners ask for, tested against the entries) |
| `worlds/` | `templates` (the worlds a new world is made from), `patches` (dated changes to live worlds), `core-assets`, and the sources of Eden and Little Martians |
| `packages/` | Shared TypeScript (below) |
| `tools/` | Command line tools for media, content, tests, proof, playtests and releases (below) |
| `docs/` | The documents, by question in [their index](README.md) |
| `changes/` | Changelog entries of the next release; a release moves them into `CHANGELOG.md` |
| `e2e/` | The local smoke and the browser scenarios |
| `scripts/` | `bootstrap.sh` sets up a checkout on any machine; `cloud-session-start.sh` is its Claude cloud hook |
| `vendor/` | One link, `sim-score`, to `packages/music/source` |
| `.github/` | Workflows, their scripts, issue and pull request forms, the pre-commit hook |
| `.claude/` | Agents and skills for Claude Code |
| `.devcontainer/` | The development container |

## The engine, `v2/`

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
| `v2/crates/import-eden`, `v2/crates/testworld`, `v2/crates/archive` | Built with the engine: brings a template in, makes the small test world from a seed, packs and restores a world's log |
| `v2/tools/dev` | `run.sh`, a local world with one command |
| `v2/tools/ops` | Operating worlds: deploy, roll back, move, back up, the front door |
| `v2/tools/origin` | The viewers' origin: serves a world's public stream |
| `v2/tools/ci.sh` | The engine's CI legs; `quick` before a push |
| `v2/tools/check` | What CI and a developer check the engine with: the architecture's rules (`arch`), names of files that are gone (`no-dead-paths.mjs`), account identities in a log (`scan-ids`), a log read into fact sheets (`facts`), replays compared (`replay-compare`, `corpus`), places a body can reach and leave (`standing-sweep`), the stream, the replica and the code hatch in Node and a browser (`stream-check`, `wasm-load`, `hatch`, `encoding-vectors`), scripted viewers (`readers`), forms stopped at each step and Souls carrying together (`form-stop`, `gates`) |
| `v2/tools/measure` | Run by hand: the frozen requests and rubric for judging Souls (`battery`), scripted agents (`driver`), a day's soak (`soak`), a killed process and a blocked tick (`log-crash`, `stall-test`), a run seen from above (`birdseye`), Away on each system's own scheduler (`away-native`) |
| `v2/tools/bench` | Benches of the engine |
| `v2/tools/walk-gate` | Whether bodies can walk to, use and leave what a world's facts give |
| `v2/tools/import-eden`, `import-world`, `import-body`, `body-script` | Bring a template, a world's backup or a body model into the engine; bodies driven from a script |
| `v2/tools/templates`, `terrain` | Publishes a world as a template and scans it for anything private; folds landforms onto the ground's tiles |
| `v2/tools/testkit`, `teardown` | Helpers of the engine's tests; stops a test's programs, then removes their folder |

## `packages/`

| Folder | What it is |
|---|---|
| `camera` | Camera moves, paths and shots |
| `client` | Connection and state of the older engine's worlds, of which the page still uses parts; the copy of a world of today is `v2/crates/replica` |
| `conformance` | The gate that bakes, places and furnishes every library definition |
| `engine-contract` | Types and small helpers (hash, random numbers, movement) of the older engine that the page and tools still use |
| `form-rules` | What a form needs and does, decided from plain data |
| `generators` | Makes scenery, buildings and things from parameters |
| `ground` | Heights, landforms and ground palettes |
| `kernel` | Things, links and the changes that apply to them; rule cards |
| `library` | The shared object library across worlds |
| `music` | The procedural music; the page plays it through `apps/web/src/gen-mesh/music.ts` |
| `protocol` | Types of what worlds, page and client say to each other |
| `world-compiler` | Schemas, the core kit and the compiler of templates |

## `tools/`

| Folder | What it is |
|---|---|
| `world-launcher` | The launcher: serves the home page and the world page, binds each world to the engine; its deploy files |
| `playtest` | Playtests, the Soul eval, the swarm director, rehearsals, and the films made of them (`films`, `record`) ([playtests](testing/playtests.md)) |
| `client-eval` | An agent and the pinned client measured on owners' errands, search, every act, a day |
| `first-day` | A newcomer's first day with a fresh agent, on video |
| `test-harness` | The web tests' loader and legs, the bundle gate, renames and skips |
| `ci` | Setting up self-hosted runners, a build job's temporary folder |
| `proof` | Proof tier, clips and upload |
| `make` | Makes what the worlds ship: bodies (`body-authoring`, `humanoid`, `floaters`), distant versions (`core-lods`), floors read from models (`mesh-floors`), Little Martians' buildings (`mars-fidelity`, `buildings`), templates (`worlds`) |
| `film` | Films a world: planned films (`launch-video`), the camera's test bed (`camera-reel`), a world streamed live (`stream`), the description beside each clip (`recording-meta`) |
| `page` | Measures the page: load (`speed`), freezes (`smooth`), matched frames before and after (`look-proof`) |
| `bench` | Memory, capacity and frame time |
| `check` | Small checks: the public docs' lint (`docs`), heights things are set down at (`set-down`), what a template lays where it can't lie (`template-clear`), product contracts a pull request changes (`contracts`) |
| `assets`, `cdn`, `blobs` | Pulls media; publishes and checks the asset CDN; makes smaller copies of models |
| `entry` | Makes, checks, draws and proves a kind's entry |
| `score` | The page's music playlist |
| `release`, `kit`, `ops` | Checks around a release, the world kit the client borrows, small operating tools |
| `changelog` | The changelog's compiler |
| `coordinator` | The development coordinator's status calls |
| `lib` | Helpers shared by tools; `lib/browser` steers a page in browser proofs |
