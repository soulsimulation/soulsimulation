# The cut-over: worlds of the old engine on the new one

Engine v2 X7 (#2836). Eden moved to the new engine in November 2026, and every other world after it. This page keeps
what is still true: how the launcher answers a moved world, and how a world starts fresh on a new build. The commands
of the switch itself went once no world was left on the old engine (#12300).

## What the launcher does for a moved world

`/etc/souls/cutover.env` names Eden for the reseed below: `SLUG=eden` and `WORLD=<the new system's Eden>`, as
`place-world.sh` placed it.

Before starting the old launcher, install its operator-owned `/etc/souls/cutover-binding.json`:

```json
{"oldWorldId":"<stable old registry worldId>","canonicalSlug":"eden","routesFile":"/var/lib/souls/routes/worlds.json","clientDir":"/usr/local/lib/souls/client"}
```

While Eden is routed (#4177), the launcher writes `v2Stream` (the route's `stream`) into the world page's inline config,
and `v2Bodies` when the binding names it: the same-origin directory serving the v2 body catalogue (`bodies.json`). Rollback
removes both. With an optional absolute `staticDir` (the directory the v2 origin serves as `<stream>static/`), the old world's
read-only views published there before 0.134 (`scene.json`, `snapshot.json`, `items.json`, `platforms.json`,
`config.json`, `kernel.json`, then `manifest.json`) are kept, and the page's reads of them are answered from those
files. So is the page's read of that scene's capture (`/v1/scenes/<the published scene's hash>`): the old world keeps a
scene's capture only once one of its takes carried it, so a world nobody watched since its scene last changed would
answer 404, and the page would stop at "World layout could not be prepared". `/v1/config` answers the routed world's page config (the launcher's `movedConfig`: every field an old world's config gives, from the launcher's sign-in, the registry and the route, never from the old process) beside the served client's `soulClient`; the launcher-built page inlines the same config. The page loads the replica (`replica.js`, `replica_bg.wasm`) that
the launcher serves from `clientDir` for the routed world, by version: the page's config names
`v2Replica`, `/w/<world>/v2/replica/<version>/replica.js` (the version is the first 16 hex of sha256 over both files), and
the current version's two files answer `public, max-age=31536000, immutable`, so viewers and the CDN keep the 2 MB wasm;
any other version, and the plain `/replica.js` and `/replica_bg.wasm` the Soul client's upgrade reads, answer `no-store`. God edits made on v2 after the switch are not in those files;
the page draws them from the stream (`apps/web/src/v2-engine/creator-kinds.ts`), and a world with none of those files is
drawn from its stream alone (`v2-engine/source/stream-scene.ts`, 0.135 W2; a world's own defs ride the import since #4588).
The launcher's user must be able to write `staticDir`.
The snapshot's wire forms the page asks first (`?defs=ref&cols=1`, `&v=<key>`) get the published plain snapshot.

**No old process for a moved world (0.134 D2b).** While a world is routed (switched), the launcher never starts, wakes,
keeps alive or loads by alarm its old process, and a handover from the previous launcher releases that process and starts
none (`children.mjs` `refuse`, code `new-engine`); one still running from before the switch is stopped within 30 s. Every
request of the world is answered by the launcher: its page is the launcher's own (the inline config with its stream, as
for a world with no old twin), a crawler's too; each view from the published files, else 404 `world.new-engine` (the page
draws it from its stream); `/v1/me` with its sign-in; `/v1/world/visitors` as a world without travel (`available:
false`); `/v1/world/seq` from the published snapshot (else seq 0); `/v1/world/context` (Explore's places) from the published snapshot
too: each thing at the world's root, the ones with an authored meaning listed and every one found by a search (those
with an authored meaning first, then by how the title matches: `cutover.mjs` `searchPlaces`), paged as the old process
pages them, and with nothing published a listing with no places; Explore's place pictures (25 Nov) as the
world's kept picture of the place as it is now, a small WebP served immutable at `/w/<slug>/v1/world/context/shot/<sha>.webp`,
else `unavailable` with `draw: 'page'`, and the page draws that place itself from what it shows (kept in the browser per
build). The kept pictures are made ahead of visitors (#5038): a minute after the launcher starts (a release) and every
ten minutes after (a world's published places changed), a moved world with places that have no kept picture gets one
drawing run on the host, `tools/world-launcher/place-shots.mjs` in its own process with its own headless browser at the
lowest CPU priority, one run at a time for all worlds, ended after 45 minutes (what it drew is kept), and only with 2 GB
beyond the worlds' memory floor free; the places Explore lists come first. A picture is keyed by the place and how
pictures are drawn, never the build, so it survives releases. `/__sim/launcher` shows the run (`placeShots`);
`SIM_PLACE_SHOTS_DRAW=0` turns it off. By hand, from a machine with a GPU: `tools/world-launcher/deploy/place-shots.sh`
(`--dry-run` first) fetches the host's kept pictures, has the world's public page draw each place still missing, and
copies the pictures and then their index to `<launcher data>/place-shots/<slug>/` (the host from `SIM_DEPLOY_HOST`, as
ship.sh); a second run draws nothing. The launcher logs, once per world and index, how many places have no kept picture; writes 409; the rest, its old socket among them, 404 `world.new-engine`. Turned back (`--back`), the world is
an old one again and its process starts on demand.

### One world's old page, on and off (B3-1)

One command switches a world's old page (`apps/web`, as the launcher serves it) to the new engine, and `--back` switches
it back. It writes the binding above, makes the static folder, names the body-assets folder and sets the world's
`canonical` flag in the routes file; a running launcher reads the binding again when it changes (once a second), so no
restart. It never starts or touches a v2 world, the front door or a store.

```sh
node tools/world-launcher/v2-switch.mjs --slug <world> --stream /s/<stream>/ --routes <abs routes.json> \
  --client <abs client dir> --static <abs static dir> --bodies <abs body-assets dir> [--old-world <id>] [--port <launcher port>]
node tools/world-launcher/v2-switch.mjs --back [--slug <world>] [--port <launcher port>]
```

Several worlds (W1, 0.133): one binding file binds a list, `{"schema":"souls/cutover-binding/2","worlds":[<one world's
binding>, …]}`. Eden's one-world file above is read as it is, and stays that form while it binds one world. `--slug`
names the world a run switches: a world not yet bound is added, with the first world's routes, client and bodies folders
unless given, and its own `--static` folder (two worlds never share one). `--back --slug <world>` turns back that world
only. With several bound, `--slug` is required. Each switched world's page names its own route's stream and its own
body path, and publishes into its own static folder. `--stream` is the world's full stream path, from its seed's
`views/world.json`. The launcher's `/__sim/op/cutover` then answers `{configured, worlds: [one world's answer, …]}`.

- `--binding` names the binding file (default as the launcher: `SOULS_CUTOVER_BINDING`, else `/etc/souls/cutover-binding.json`).
- `--old-world` is the world's registry id (default `<slug>-1`, which is what a world without its own id has).
- `--client` holds at least `replica.js` and `replica_bg.wasm` (v2's `target/wasm-load/pkg`), matching the v2 world's
  build. Without the release's `soul-client.json`, the routed `/v1/config` answers 503 and the page uses its inline config.
- `--bodies` is a built body-assets folder (`V2_BODY_ASSETS`, with `bodies.json`). The launcher serves it at
  `/w/<world>/v2/bodies/` while routed, and that is the page's `v2Bodies` unless the binding names another. A release
  sets it itself on every bound world that names no catalogue: the install's `/usr/local/lib/souls/web/assets/bodies`
  (`release.sh bodies binding`, [release.md](release.md)).
- `--stream` must reach the v2 origin on the page's origin (the front door's `/s/` route). A release sets the file's
  site-wide `streamOriginDefault` (`release.sh stream binding`, #6530), so every world's page then reads that stream
  through `https://stream.soul.game` ([cdn.md](../../docs/operations/cdn.md), "The stream hostname").
- With `--port`, it reads the world's page afterwards and prints the `v2Stream` and `v2Bodies` the page carries.

While routed the page also names where its owner's box reaches (B3-2b): `v2Gateway`, the world's agent socket path
(the binding's `v2Gateway`, else `/w/<world>/v2/ws`, which the front door sends to the agents' relay) and
`v2Directory`, `/` (the front door sends `/v1/account/*` to the directory). The box exchanges the page's own sign-in
there: Clerk on the stages, the same provider the directory verifies with its `--issuer` and `--parties`.

Run with only `--binding` (or nothing), it switches the bound world on again. `--back` clears only the flag: the next page
names neither field, the published files are removed, the body folder is no longer served and the old world answers.

A world with no old twin (D2, 0.134): every world the first binding's routes file routes to the new engine (`canonical`,
not `archived`) that no binding binds and the launcher's registry does not hold. The launcher starts no process for it.
It serves its page at `/w/<world>/` itself (the old page with the same v2 fields, its stream and history from its route,
its body path and gateway as above), its client and bodies from the first binding's folders, refuses its old writes
(409 `world.new-engine`), and answers its other old routes 404 `world.new-engine` (the page draws from the stream alone).
Its agents' paths are answered as the front door answers a moved world's (26 Nov; a created world has no caddy line):
`/w/<world>/v1/bootstrap` (and `views/world.json`) from its route, as the v2 origin builds it, and its gateway's
`/w/<world>/v2/(ws|creator-token|creator-upload|creator-edit|creator-helper|entries|kinds|uploads/<hash>)` passed to
the gatewayd its route names, at `/v2/<path>`.
`/__sim/worlds.json` lists it under its directory label (`GET /v1/worlds`, asked at most every 10 s), not when the
directory marks it unlisted, and not until the directory has answered once. `/__sim/op/cutover` names these worlds in `routeOnly`; read
it before a release, since a routed test world would be listed.

The Souls on a new-engine world's card (26 Nov): `/__sim/worlds.json` gives every world the new engine runs, moved or
with no old twin, the `souls` of its row in `GET /v1/worlds`, and no `entities` ("things"): the registry's figures are
the old engine's. The directory reads that count from the world's `health.json` (worldd's `souls`, the Souls embodied
as its last tick left them, written every 2 s) under `DIRECTORYD_WORLDS_ROOT` (the unit's
`/var/lib/souls/worlds/worlds`), at most every 30 s, outside its lock; a world with no such file on that machine, or
one not written for 2 minutes (not running there now), lists `souls: null`, and its card shows no number. The homepage
keeps the list's order (featured, then the most Souls, then the newest); it no longer re-sorts by "things".
`activities` (#6808) takes the same path: the started joint activities with two or more members in the world's public
copy, counted by worldd's public stream every 10 s of world time into `health.json`, `null` under the same rules.

Locally (fake minds; never against production): a launcher started with `SOULS_CUTOVER_BINDING=<abs file>`, a v2 world
from `worldd seed` and `worldd serve`, `v2/tools/origin/origin.mjs` serving its stream, and Caddy on one port sending
`/s/*` to the origin (`handle_path`) and everything else to the launcher.

The launcher reads `cutover-binding.json` through `/etc/souls`, which the install makes and keeps 751 (it can enter, not list); give the file mode 644 (check: `runuser -u simworlds -- test -r /etc/souls/cutover-binding.json`).

Today's launcher runs as `simworlds`, outside the Souls group, and reads `routesFile` on every Eden write: the install keeps `/var/lib/souls` at 751 and `routes/` at 755 so it can (check: `runuser -u simworlds -- test -r /var/lib/souls/routes/worlds.json`). Unreadable, Eden's writes answer `cutover.activation-unavailable`. Use the resolved old registry identity, including existing aliases, rather than assuming the public slug is the
database identity. The installed client must be the release's matching served bundle. `SOULS_CUTOVER_BINDING` may
name a different binding file. The launcher looks at it once a second and keeps a copy of the last valid one in its own
data (`cutover-binding.json.kept`): a binding damaged or lost later is answered from that copy, also at the next start,
until the file is good again (`docs/operations/runbook.md`, #9991). An invalid binding with no valid copy refuses launcher
startup. With neither a file nor a copy, ordinary old operation stays enabled until a binding is written. Once configured, missing or damaged activation
metadata refuses bound-world mutations by name; unrelated worlds and read-only sockets continue.

## A fresh Eden on a new build (0.132)

A build whose header differs from the one Eden's log was written under cannot read that log (`worldd serve:
header-mismatch`), so release-v2's rehearsal refuses it. Pre-release, Eden starts fresh instead, under the same world
name, so its name, routes, gateway and pairing stay as they are. From 0.133 it is a release step: `release.yml -f
reseed=fresh` (or `release-v2.yml -f reseed=fresh`) runs it on the host after the stage and before the move, its
pre-check first (a dry run runs only that), and `rollback-v2.yml -f reseed=<label> -f dry_run=false` undoes it; by
hand, `bash v2/tools/ops/cutover/reseed-eden.sh <sha> check`, then `run` (root on the host, before release-v2;
`reseed-eden-undo.sh <label> check|run` undoes it). A release staged from 0.133 carries the scripts and the kinds at
its commit. Every store call retries a dropped connection or a 5xx with back-off before it refuses. It sets the
world's folder aside, seeds the same facts with the release's `worldd` on a fresh **store generation** (#4954), pins
it, and leaves the world stopped for release-v2 to start. The store generation is the fresh folder's `generation` file:
it names the reseed's label, and every program that reads the world's record (`worldd serve`, the launcher's pin,
`deploy`) puts the world's own objects (record, checkpoints, log parts, stream recovery, history) under `g/<label>/` in
the directory's bucket (`supervisor::bucket::Generation`). So the fresh world starts on an empty place and nothing in
the bucket moves: the old world's objects stay at their keys, which the old folder, set aside, still names. The undo is
the folder put back, its record, pin and history with it, exactly as they were. Before #4954 a reseed copied every
object of the world aside first (`world-aside`, about 36,500 for Eden), which took hours on a slow store with the world
down; an undo of such a reseed (its receipt says `bucket=moved`) still moves them back. The check refuses unless the
installed supervisor (`install-v2`) and the release's `worldd` and `deploy` read the `generation` file. Limits: Back in
time on the fresh world starts at the reseed (the old world's history stays whole where it was and returns with the
undo), and a world on a fresh generation never runs a build from before #4954, which would claim the old world's
record and stop on a restart gap at every start: `release.sh rollback` refuses such a build for it
(`rollback.generation`) and the launcher refuses to start it (`build.mismatch`). A run that stopped at its pin says
`resume <label>`, and the resume pins the fresh record.

Any other moved world starts fresh from its own kept facts the same way, by hand, with `bash
v2/tools/ops/cutover/reseed-world.sh <world> <sha> check`, then `run` (0.133; `<world>` is its folder's name under
`/var/lib/souls/worlds/worlds/`, root on the host, with release `<sha>` staged). That is how an importer fix reaches a
world already seeded (Chiba's entrance, mars-college-2026), so the release may be the build the world is on already.
It has the same steps and the same safety as Eden's (receipt first, folder aside, a fresh store generation, nothing
moved or deleted, `resume <label>`), and brings the world back running if it was. `reseed-eden-undo.sh <label>` undoes it: it reads
the world from the receipt. Re-seeding a world needs Gene's yes; `reseed-world.test.mjs` runs it on stand-ins.

## Eden's old residents as Souls (25 Nov)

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
