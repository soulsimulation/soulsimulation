# The worlds' binding, a fresh start of a world, and Eden's residents

Every world moved from the old engine to this one in November 2026 (#2836), and the switch is over (#12300). This page
keeps what an operator still needs of it: the file that binds a world's page to its engine world, how the launcher
answers such a world, how a world starts fresh on a new build, and how Eden's old residents come back.

## The binding file

The launcher reads `/etc/souls/cutover-binding.json` (`SOULS_CUTOVER_BINDING` may name another; code:
[`cutover.mjs`](../../../tools/world-launcher/cutover.mjs)). It is the operator's file, one world's binding or a list,
`{"schema":"souls/cutover-binding/2","worlds":[<one world's binding>, …]}`:

```json
{"oldWorldId":"<the registry's stable worldId>","canonicalSlug":"eden","routesFile":"/var/lib/souls/routes/worlds.json","clientDir":"/usr/local/lib/souls/client"}
```

- `oldWorldId` is the world's id in the launcher's registry, existing aliases included; do not assume the public slug is
  the database identity. No two entries share a world, a slug or a `staticDir`.
- `routesFile` is the table of routes. A world is served from its engine world while its row there says `canonical` and
  is not `archived`. Every writer of the table takes the same lock, one at a time (`world-route-update-busy`). Which
  machine may write a world's own record is another rule: [one writer per zone](../durability.md#one-writer-per-zone).
- `clientDir` must be the release's matching served bundle.
- `staticDir` (optional) holds a world's read-only views published before 0.134, below.
- A release sets two fields itself where they are missing: `bodiesDir`, the page's body catalogue
  (`/usr/local/lib/souls/web/assets/bodies`, served at `/w/<slug>/v2/bodies/`; `release.sh bodies binding`), and the
  file's site-wide `streamOriginDefault` (`release.sh stream binding`, #6530), by which every world's page reads its
  stream through `https://stream.soul.game` ([cdn.md](../../../docs/operations/cdn.md), "The stream hostname").

[`v2-switch.mjs`](../../../tools/world-launcher/v2-switch.mjs) writes a binding and its options stand in its head; a
local world uses it ([development](../../../docs/development.md)).

The launcher looks at the file once a second and keeps a copy of the last valid one in its own
data (`cutover-binding.json.kept`): a binding damaged or lost later is answered from that copy, also at the next start,
until the file is good again ([the operator's runbook](../../../docs/operations/runbook.md), #9991). An invalid binding with no valid copy refuses launcher
startup. Missing or damaged activation metadata refuses bound-world mutations by name; unrelated worlds and read-only
sockets continue.

The launcher runs as `simworlds`, outside the Souls group. It reads the file through `/etc/souls`, which the install makes and keeps 751 (it can enter, not list); give the file mode 644 (check: `runuser -u simworlds -- test -r /etc/souls/cutover-binding.json`).
It reads `routesFile` on every write to a bound world: the install keeps `/var/lib/souls` at 751 and `routes/` at 755 so it can (check: `runuser -u simworlds -- test -r /var/lib/souls/routes/worlds.json`). Unreadable, those writes answer `cutover.activation-unavailable`.

## What the launcher answers for a world

The launcher runs no process for a world. It answers each request itself:

- **The page**, a crawler's too, is the launcher's own, with the world's facts in its inline config: `v2Stream` (the
  route's `stream`), `v2World`, `v2Bodies`, `v2Gateway` (the binding's, else `/w/<world>/v2/ws`, which the front door
  sends to the agents' relay) and `v2Directory`, `/` (the front door sends `/v1/account/*` to the directory).
  `/v1/config` answers the same config beside the served client's `soulClient`.
- **The replica** (`replica.js`, `replica_bg.wasm`) comes from `clientDir` by version: the page's config names
  `v2Replica`, `/w/<world>/v2/replica/<version>/replica.js` (the version is the first 16 hex of sha256 over both files), and
  the current version's two files answer `public, max-age=31536000, immutable`, so viewers and the CDN keep the 2 MB wasm;
  any other version, and the plain `/replica.js` and `/replica_bg.wasm` the Soul client's upgrade reads, answer `no-store`.
- **Old views.** A world with a `staticDir` keeps the views published there before 0.134 (`scene.json`,
  `snapshot.json`, `items.json`, `platforms.json`, `config.json`, `kernel.json`, then `manifest.json`), and the page's
  reads of them are answered from those files; the launcher's user must be able to write the folder. Any other world is
  drawn from its stream alone (`apps/web/src/v2-engine/source/stream-scene.ts`), and these reads are 404 `world.new-engine`.
- `/v1/me` with its sign-in; `/v1/world/seq` from the published snapshot (else seq 0); `/v1/world/context` (Explore's
  places) from the published snapshot too, and with nothing published a listing with no places.
- Writes of the old engine are 409 `world.new-engine`; everything else, its old socket among them, 404 `world.new-engine`.

**A world that no entry binds** (every world made on this engine): the launcher serves each row of the first binding's
routes file that is `canonical` and not `archived`, with the first binding's client and body folders. Its agents' paths
are answered as the front door answers a bound world's: `/w/<world>/v1/bootstrap` (and `views/world.json`) from its
route, and its gateway's
`/w/<world>/v2/(ws|creator-token|creator-upload|creator-edit|creator-helper|entries|kinds|uploads/<hash>)` passed to
the gatewayd its route names, at `/v2/<path>`.
`/__sim/worlds.json` lists it under its directory label (`GET /v1/worlds`, asked at most every 10 s), not when the
directory marks it unlisted, and not until the directory has answered once. `/__sim/op/cutover` (loopback) answers each
bound world and names these worlds in `routeOnly`; read it before a release, since a routed test world would be listed.

**The Souls on a world's card:** `/__sim/worlds.json` gives each world the `souls` of its row in `GET /v1/worlds`. The
directory reads that count from the world's `health.json` (worldd's `souls`, the Souls embodied
as its last tick left them, written every 2 s) under `DIRECTORYD_WORLDS_ROOT` (the unit's
`/var/lib/souls/worlds/worlds`), at most every 30 s, outside its lock; a world with no such file on that machine, or
one not written for 2 minutes (not running there now), lists `souls: null`, and its card shows no number.
`activities` (#6808) takes the same path: the started joint activities with two or more members in the world's public
copy, counted by worldd's public stream every 10 s of world time into `health.json`, `null` under the same rules.

**Explore's place pictures** are the
world's kept picture of the place as it is now, a small WebP served immutable at `/w/<slug>/v1/world/context/shot/<sha>.webp`,
else `unavailable` with `draw: 'page'`, and the page draws that place itself from what it shows (kept in the browser per
build). The kept pictures are made ahead of visitors (#5038): a minute after the launcher starts (a release) and every
ten minutes after (a world's published places changed), a bound world with places that have no kept picture gets one
drawing run on the host, `tools/world-launcher/place-shots.mjs` in its own process with its own headless browser at the
lowest CPU priority, one run at a time for all worlds, ended after 45 minutes (what it drew is kept), and only with 2 GB
beyond the worlds' memory floor free; the places Explore lists come first. A picture is keyed by the place and how
pictures are drawn, never the build, so it survives releases. `/__sim/launcher` shows the run (`placeShots`);
`SIM_PLACE_SHOTS_DRAW=0` turns it off. By hand, from a machine with a GPU: `tools/world-launcher/deploy/place-shots.sh`
(`--dry-run` first) fetches the host's kept pictures, has the world's public page draw each place still missing, and
copies the pictures and then their index to `<launcher data>/place-shots/<slug>/` (the host from `SIM_DEPLOY_HOST`, as
ship.sh); a second run draws nothing. The launcher logs, once per world and index, how many places have no kept picture.

## A fresh world on a new build

**Re-seeding a world needs Gene's yes.** `/etc/souls/cutover.env` names Eden for it: `SLUG=eden` and `WORLD=<Eden's
instance>`, as `place-world.sh` placed it. No person's Soul is lost by it: every Soul that is not the owner's own test
stays in the directory with its owner and its pairing.

A build whose header differs from the one Eden's log was written under cannot read that log (`worldd serve:
header-mismatch`), so a release's rehearsal refuses it. Pre-release, Eden starts fresh instead, under the same world
name, so its name, routes, gateway and pairing stay as they are. It is a release step
([the release's reseed](../../../docs/release/engine.md#reseed)): `release.yml -f
reseed=fresh` runs it on the host after the stage and before the move, its
pre-check first (a dry run runs only that), and `rollback-v2.yml -f reseed=<label> -f dry_run=false` undoes it; by
hand, `bash v2/tools/ops/cutover/reseed-eden.sh <sha> check`, then `run` (root on the host, before the move;
`reseed-eden-undo.sh <label> check|run` undoes it). It sets the
world's folder aside, seeds the same facts with the release's `worldd` on a fresh **store generation** (#4954), pins
it, and leaves the world stopped for the release to start. The store generation is the fresh folder's `generation` file:
it names the reseed's label, and every program that reads the world's record (`worldd serve`, the launcher's pin,
`deploy`) puts the world's own objects (record, checkpoints, log parts, stream recovery, history) under `g/<label>/` in
the directory's bucket (`supervisor::bucket::Generation`). So the fresh world starts on an empty place and nothing in
the bucket moves: the old world's objects stay at their keys, which the old folder, set aside, still names. The undo is
the folder put back, its record, pin and history with it, exactly as they were. An undo of a reseed from before #4954
(its receipt says `bucket=moved`) moves the world's objects back. The check refuses unless the
installed supervisor (`install-v2`) and the release's `worldd` and `deploy` read the `generation` file. Limits: Back in
time on the fresh world starts at the reseed (the old world's history stays whole where it was and returns with the
undo), and a world on a fresh generation never runs a build from before #4954, which would claim the old world's
record and stop on a restart gap at every start: `release.sh rollback` refuses such a build for it
(`rollback.generation`) and the launcher refuses to start it (`build.mismatch`). A run that stopped at its pin says
`resume <label>`, and the resume pins the fresh record.

Any other world with kept facts starts fresh from them the same way, by hand, with `bash
v2/tools/ops/cutover/reseed-world.sh <world> <sha> check`, then `run` (`<world>` is its folder's name under
`/var/lib/souls/worlds/worlds/`, root on the host, with release `<sha>` staged). That is how an importer fix reaches a
world already seeded, so the release may be the build the world is on already.
It has the same steps and the same safety as Eden's (receipt first, folder aside, a fresh store generation, nothing
moved or deleted, `resume <label>`), and brings the world back running if it was. `reseed-eden-undo.sh <label>` undoes it: it reads
the world from the receipt. `reseed-world.test.mjs` runs it on stand-ins.

## Eden's old residents as Souls

Eden's import listed its 22 resident Souls' bodies as things (`core/humanoid@1`, ids `h_<old Soul id>`): standing,
unnamed, owned by nobody. `import-eden` now leaves a Soul's body out of the tree (its facts may still list one), so a
world seeded on a build carrying that has none; `eden-residents.mjs` brings each resident back as a real, unpaired Soul
in the directory under its owner's account (found by sign-in from the old registry), with its saved name and
description, and writes `births.json` so its body is born in its old look when its agent first joins. Its owner pairs
it as any Soul brought over (`souls.mjs upgrade`, or `pair.mjs --soul <grant> --world eden-2026-1`, the old world's id
the import is keyed by). Root on the host, `W=/var/lib/souls/worlds/worlds/$(sed -n 's/^WORLD="\{0,1\}\([^"]*\)"\{0,1\}$/\1/p' /etc/souls/cutover.env)`:

| Step | Command |
| --- | --- |
| 1. Eden fresh on a build carrying the change, so the 22 bodies leave its tree (Gene's yes) | `release.yml -f reseed=fresh`, or `bash v2/tools/ops/cutover/reseed-eden.sh <sha> check`, then `run` |
| 2. The dry run: reads only, prints each resident and what it needs | `node /srv/sim-worlds/production/v2/tools/ops/cutover/eden-residents.mjs --facts $W/facts.json --old /srv/sim-worlds-data/production/worlds/eden-2026/sim.db --registry /srv/sim-worlds-data/production/accounts.sqlite --registry /srv/sim-worlds-data/production/forks/accounts.sqlite --store /var/lib/souls/directory/accounts.sqlite --world-dir $W` |
| 3. The same with `--apply`, the directory stopped; then the world restarted, so it reads `births.json` | `systemctl stop souls-directory && node … --apply; systemctl start souls-directory && systemctl restart worldd@$(basename $W)` |

A second `--apply` changes nothing. `--apply` refuses while the world may still hold the residents' old figures
(#5886): unless its folder has a store generation (step 1 ran), or `--figures-removed` says a creator edit removed
them; brought back beside them, each resident would stand twice, once as an orphan. A resident already brought over
with the switch keeps its id and gets its look. A resident whose owner has no sign-in in the old registry is listed
and never brought. Output names Souls, never people. Tested on a fake host (`eden-residents.test.mjs`).
