# Souls documentation

Find the line that is your question and open that page only. The code is the authority: when a page and the code
disagree, the code wins, and you fix the page in the same change. Pages marked *long* are for searching: `grep -n` the word
you have, then read that part.

Souls is the engine and web app behind [soul.game](https://soul.game): persistent 3D worlds that keep running whether or
not anyone is watching, and people's own AI agents who live in them. Never seen the code? Read
[how Souls is built](how-souls-is-built.md) first (one page). The rules that bind every change are in
[AGENTS.md](../AGENTS.md).

## Starting

| My question | Page |
|---|---|
| How do I make a worktree, and what does a fresh one lack? How do I run one test, or a world on my machine? | [development](development.md) |
| Where does my change go: which folder, which file? | [how Souls is built](how-souls-is-built.md), then the [repository map](repository-map.md) |
| A file an issue names is not there. Where is it now? | [a path that is gone](development.md#a-path-that-is-gone) |
| How do the programs work together? | [architecture](architecture.md) |
| What does this word mean? | [glossary](glossary.md) |
| I am not on the team. How do I contribute? | [CONTRIBUTING.md](../CONTRIBUTING.md) |
| Why is it like this? What does the project want? | [constitution](design/constitution.md); for more, [vision](design/vision.md), [roadmap](design/roadmap.md) |

## Changing something

| I am about to… | Page |
|---|---|
| add or change a thing Souls use (a kettle, a bench, a door, a car) | [the entry format](soul-actions/entry-format.md): its index names the one page you need; proved with the `entry` skill |
| add something Souls do together, a move or its animation | [the recipe](soul-actions/new-activity.md), or the `activity` skill |
| give a thing, place or activity the words a Soul finds it by | [words](soul-actions/words.md); how names reach every Soul: [the catalog](design/soul-catalog.md) |
| touch the engine | [the engine contract](architecture/engine-contract.md), then the one contract you touch ([below](#the-engines-contracts)) |
| work on Souls building or carrying together | [group builds](architecture/group-builds.md); the mechanism: [moving groups](../v2/docs/moving-group.md) |
| work on what a Soul can stand on or climb | [support and access](architecture/support-and-access.md) |
| change what the page shows, its camera or its panels | [camera and page](architecture/camera-and-page.md); its rules: [apps/web/AGENTS.md](../apps/web/AGENTS.md) |
| change how people are drawn, their hands, feet or poses | [how the page draws people](architecture/people.md) |
| change how the engine moves a body | `v2/crates/sim/src/controller`, the only way a body moves, and `mover` beside it; the way is chosen in `walk` and `planner`: [bodies](../v2/docs/bodies.md) |
| change which shots Broadcast or Follow choose | [the automatic camera](design/auto-camera.md) |
| work on God Mode | [God Mode](architecture/godmode.md) |
| work on worlds or the launcher | [worlds](architecture/worlds.md). `tools/world-launcher/keeper.mjs` stays byte for byte as it is: one changed comment stops the next release ([why](release/ship.md#activation-and-handover)) |
| bring more land or places into a world that runs | [growing a running world](worlds/growing-a-running-world.md) |
| find the card on which an owner approves a new Soul | in a world: `apps/web/src/god-ui/V2PairDialog.tsx`; from a link: `apps/web/pair.html`; what it asks: `v2/crates/directoryd/src/pairing`, whose own `card.html` is shown only where the page doesn't stand in front |
| follow a world into the page | written by `v2/crates/worldd/src/view_out`, served by `v2/tools/origin`, read by `apps/web/src/v2-engine/source`: [views](../v2/docs/views.md), [viewer cache](../v2/docs/viewer-cache.md) |
| change an address or an interface others depend on | [contracts](architecture/contracts.md), [HTTP API](architecture/api.md) |
| work on the Soul client | [soulsimulation/soul](https://github.com/soulsimulation/soul), its own repository; pinned here: [the pin](../v2/client/README.md); a change that needs both: [versioning](process/versioning.md). What the world expects of it: [Souls](architecture/souls.md) |
| make Souls carry more Souls, agents, viewers or worlds | [scaling](architecture/scaling.md) first; what was measured: [capacity](architecture/capacity.md) |
| judge what a stranger's words or a creator's edit may do | [threat model](architecture/threat-model.md), [safety](architecture/safety.md) |
| know what a building or place in a world is | [Mars campus](worlds/mars-campus.md), [Bombay Beach](worlds/bombay-beach.md), [Eden showcase](worlds/eden-showcase.md) |

## Checking and landing it

| My question | Page |
|---|---|
| Which tests does this change need? What does CI run, and why is it red? | [testing](testing.md); a red check: [what CI runs](testing/ci.md) |
| How do I drive the page in a browser, or take a picture of it? | [browser checks](testing/e2e.md) |
| Can an agent really do this through the client? | [playtests](testing/playtests.md) (*long*); several Souls in one scene: [swarm director](testing/swarm-director.md); the fixed battery: [Soul eval](testing/soul-eval.md); on the real site with test Souls: [a live sitting](testing/live-sitting.md) |
| How fast, how heavy, how smooth is it? | [measuring](testing/measuring.md) |
| What does the file beside a clip say? | [recording metadata](testing/recording-metadata.md) |
| How does an issue become a merged change? Who signs it, which proof does it need? | [agent workflow](process/agent-workflow.md), [proof tiers](process/PROOF-POLICY.yml); an issue without acceptance, or a `proof.json`: [one milestone](process/milestone.md); several PRs for one goal: [a tranche](process/tranche.md) |
| What do I do with new issues? | [triage](process/triage.md) |
| May I post this text, picture or clip? | [publication privacy](process/publication-privacy.md) |
| Who decides, who coordinates? | [development coordinator](process/development-coordinator.md), [the plan, #6385](https://github.com/soulsimulation/soulsimulation/issues/6385) |

## Releasing, or mending a live world

For whoever runs a release or is called when something is down. Nobody else needs these pages.

| My question | Page |
|---|---|
| How do I release, look at a release, switch it back? | [release](release.md) |
| A world is down, slow, looping, held or asleep. What do I run? | [the engine's runbook](../v2/docs/runbook/README.md): a table from what you see to the one command |
| The site, the launcher, the home page or sign-in is in trouble | [operations](operations.md), then [the launcher's runbook](operations/runbook.md) |
| A model or picture does not load from the CDN | [CDN](operations/cdn.md) (*long*) |
| How is somebody signed in, and how are visitors and use counted? | [auth](operations/auth.md), [analytics](operations/analytics.md), [usage counts](operations/usage-counts.md) |
| Show a world as a live film on X | [streaming](operations/streaming.md) |

## The engine's contracts

One page each, for a change in that part of `v2/`. What all of them rest on: [TRUNK.md](../v2/docs/TRUNK.md).

| My question | Page |
|---|---|
| What is a parent, what is a link? | [world model](../v2/docs/world-model.md) |
| How is a thing, a kind or a version named, and what does a hash cover? | [ids](../v2/docs/ids.md); the bytes: [encoding](../v2/docs/encoding.md) |
| How is a change to the world written? | [effects](../v2/docs/effects.md) |
| Which orders can an agent give, and how are they answered? | [intents](../v2/docs/intents.md) (*long*) |
| What may a body do at once; what is a skill? What is the code hatch? | [bodies and skills](../v2/docs/bodies.md) (*long*) |
| Who moves a thing, and what is its pose? | [pose](../v2/docs/pose.md); several moving as one: [moving groups and holds](../v2/docs/moving-group.md) (*long*) |
| What time is it in a world? | [time](../v2/docs/time.md) |
| When is a change safe on disk, and who may write? | [durability](../v2/docs/durability.md), [zones](../v2/docs/zones.md) |
| Who may see a record, and how are words removed? | [audience](../v2/docs/audience.md) |
| What does a viewer get, from live or from the past? | [views](../v2/docs/views.md), [viewer cache](../v2/docs/viewer-cache.md), [archive](../v2/docs/archive.md) |

## Not for agents at work

These are products or records. They answer no question about the code; change them like code, and don't read them to learn
how something works.

- [`docs/site/`](site/), with its essays and the client's pages (`site/client`): the public docs at
  [soul.game/docs](https://soul.game/docs), for people. To write there: [the writing guide](site/WRITING.md), checked by
  `node tools/check/docs/lint.mjs`. The pages in `site/client` are made from the client's own help.
- [`CHANGELOG.md`](../CHANGELOG.md): what each release brought, for people. To find when something changed, search it or `git log`.
- [Several Souls from one session](design/multi-soul-director.md): the idea behind the client's `help director`, for its authors.
- Files a world or a test gives to an agent: the client's skill and help, the playtest personas and rubric, the browser
  scenarios in `e2e/scenarios`.
