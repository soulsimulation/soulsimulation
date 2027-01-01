# Runbook

The launcher's commands on production (`https://soul.game`): the page, the home page and its world list, sign-in, the
site switches and the launcher stage's backups. Every world runs on the new engine; a world's health, restarts,
deploys and restores are in [the new engine's runbook](../../v2/docs/runbook/README.md). Check the release owner's
approved runsheet before any mutation.

The commands run on the production host as root unless noted; from elsewhere, prefix them
with `ssh "$SIM_DEPLOY_USER@$SIM_DEPLOY_HOST"` (the same target the release scripts read from `deploy.env`). Stage names, paths and units are
described in [operations](../operations.md); releases are in [release](../release.md).

Paths below use the stage's release link, so they always run the live code:

```sh
R=/srv/sim-worlds/production
P=$(sed -n 's/.*--port \([0-9]*\).*/\1/p' /etc/sim-worlds/production.conf)
```

## Health

```sh
curl -fsS https://soul.game/__sim/healthz           # public: build, worlds, running, hostOk
curl -fsS http://127.0.0.1:$P/__sim/healthz            # loopback: also the host numbers
systemctl is-active sim-worlds@production caddy
systemctl list-timers 'sim-worlds-*'
```

A single response proves reachability only. `hostOk: false` comes with short `hostCodes`; the details are in
`<data>/host-health.json` and `host-health.log`.
A world's own health is the new engine's: `bash v2/tools/ops/world-health.sh <world>`.

**A damaged or lost file.** The launcher keeps a copy of the two files it starts from, in the stage's data folder:

- `worlds.json`, its list of worlds, is mended from `worlds.json.kept` at the start. The log says so (`registry: ... mended
  from its copy`), and the damaged list stays beside it as `worlds.json.damaged-<ms>`.
- The binding file (`/etc/souls/cutover-binding.json`) is not the launcher's to write. While it is damaged or lost, the last
  good one stays in force, also over a restart: the log says `cutover: ... the last valid one stays`, and `hostCodes` holds
  `binding-kept`. Put it back with `cp <data>/cutover-binding.json.kept /etc/souls/cutover-binding.json`; the launcher reads
  it within a second. To run with no binding on purpose, remove both and restart.

## Logs

```sh
journalctl -u sim-worlds@production -n 200 --no-pager          # keeper and launcher
cat /srv/sim-worlds-data/production/keeper.json                # active build, last handover
node $R/tools/world-launcher/op.mjs client-errors --port $P --base / [--world <slug>]
node $R/tools/world-launcher/op.mjs audit --port $P --base / [--slug <slug>]
```

## Restarting

- `systemctl reload sim-worlds@<stage>` hands over to a fresh launcher from the current release without closing the port
  (see [release](../release/ship.md#activation-and-handover)).
- `systemctl restart sim-worlds@<stage>` restarts the keeper and the launcher; needed after changing the unit or the stage's settings
  file. Neither stops a world: worlds are the new engine's units
  ([stop and start a world](../../v2/docs/runbook/world-restarting.md#held-only-when-no-retry-can-help)).

## World operations

`tools/world-launcher/op.mjs` talks to the launcher on loopback only (anything arriving through the reverse proxy is
refused). Every call is an audit row. These act on the launcher's own list. A world of the new engine that is not in it
is archived and restored by [its own command](../../v2/docs/runbook/world-archive.md).

| Command | Effect |
|---|---|
| `set-unlisted --slug <s> --unlisted true\|false` | Hide from or show in the public list (still served at its URL) |
| `set-claimable --slug <s> --claimable false` | A world without a god that nobody may claim |
| `archive-world --slug <s> [--reason]` / `list-archive` / `restore-world --id <id>` | Stop and move a world to `<data>/archive/`, or put it back; nothing is deleted. `unreadable: true` in the list: its record (`archived.json`) can't be read, and its data and name are kept |

All take `--port <port>` and `--base /`.

A moved world's static views (`v2-switch.mjs --static`) go in `/srv/sim-worlds-data/production/<slug>-static`, the
one folder the launcher unit lets it write; the switch refuses any other system folder (`v2-switch.static-not-writable`).
The log line `cutover: <slug>'s static views held in memory ... cutover.static-unwritable` means a binding names a folder
the launcher cannot write: the page still works from memory; switch again with the right `--static`.

### A world's new look, on or off

`sudo node /srv/sim-worlds/production/tools/world-launcher/look-switch.mjs <world> off` gives one world's page today's look
back, from its next load on, without a release or a restart; `on` turns the new one on where the page has values for the
world, `default` follows the page's own again, and with no argument it prints what is set. It writes
`/etc/souls/look-switch.json` (root only), which the launcher reads again within a second. A missing, empty or damaged file
means every page's own default, and a damaged one is one line in the log (`look switch: ... cannot be used`).
`off` and `default` work even when the server's lists of worlds are damaged, with a warning; `on` needs a world that is there.
Run one command at a time. A damaged file is kept beside it as `look-switch.json.damaged` when the command writes a new one.

### New worlds on the new engine

Where the launcher has a cutover binding (`/etc/souls/cutover-binding.json`, as on soul.game), the home page's **New
world** is made on the new engine for the signed-in person (0.135 W1): the directory's
create, then placement (`souls-host`) registers its route. `--no-create-on-new-engine` (or `SOULS_V2_CREATE=0`) in the
launcher's arguments turns New world off: a create then answers `503 world.old-engine` and makes nothing. `--creation off`
below pauses new worlds with a plain message and needs no restart.

### Pausing uploads or new worlds

Two site switches stop the two things that can fill the machine, at once and without a release (#2540). They are kept
in `<data>/worlds.json` (`site`), so they survive a restart and go into the backup; each change is an audit row.

```sh
node $R/tools/world-launcher/op.mjs set-site --port $P --base / --uploads off     # god assets, art media, bodies, world thumbnails
node $R/tools/world-launcher/op.mjs set-site --port $P --base / --creation off    # POST /__sim/worlds
node $R/tools/world-launcher/op.mjs set-site --port $P --base / --uploads on --creation on
curl -fsS http://127.0.0.1:$P/__sim/healthz | grep -o '"site":{[^}]*}'        # both switches
```

Off, a `POST` to an upload route is answered by the launcher `503 site.uploads-paused`, and a new world
`503 site.creation-paused`, each with `Retry-After: 600` and a plain message, so a god's build stops with a named,
retriable code. Reads of assets, art and thumbnails, acts, viewing and existing worlds are never refused. Sign-ups are
not paused here: pause them in the sign-in provider's dashboard ([auth](auth.md)).

The launcher answers `/v1/god/assets`, `/v1/art/media`, `/v1/edge/body/uploads` and world thumbnails itself. A creator's
upload to a new-engine world (`POST /w/<slug>/v2/creator-upload`) goes from the front door straight to the world's gateway,
which also has its own limit for each world ([install](../../v2/docs/runbook/install.md#what-it-makes)). The gateway asks
the launcher's `/__sim/healthz` at each such upload (`GATEWAYD_SITE` in its unit) and refuses it with the same code and
`Retry-After`; when it gets no answer it refuses `503 site.uploads-unread`, to be sent again in a minute. A gateway started
without `GATEWAYD_SITE` is not stopped by the switch: its log says at start `uploads: never paused by the site`.

## Backups

Nightly at 03:30 UTC `sim-worlds-backup@<stage>.service` runs `deploy/backup-restic.mjs backup <stage>` as
`simworlds`:

1. Copies `accounts.sqlite`, `forks/accounts.sqlite` and every `worlds/<slug>/sim.db` (the old engine's worlds) with SQLite's online backup API
   (consistent while worlds write) and runs `PRAGMA quick_check` on each copy.
2. Adds `worlds.json`, `audit.jsonl`, the uploaded assets in `worlds/assets`, the fork inputs (`forks/descriptors`,
   `forks/artifacts`) and an allowlist of the stage's non-secret host settings under `host-config/` (its
   `<stage>.conf`, memory drop-in, Caddy site and blobs snippet). Only new or changed files are copied into the
   staging mirror.
3. Takes one restic snapshot of the mirror, tagged with the stage.
4. Applies retention with `forget --prune` (`SIM_BACKUP_KEEP`, default 7 daily, 4 weekly, 6 monthly; `off` deletes
   nothing), then `check` reads a seventh of the data, so all of it is read once a week.
5. Copies the new snapshots to `SIM_BACKUP_OFFSITE` and applies the same retention there, when that is set.

The nightly retention has two rules, one per group of snapshots: the nightly rule above, and the newest 24 hourly
snapshots ([hourly run](#hourly-run)); the nightly rule never removes an hourly snapshot.

The run exits 1 if any database fails its check (the others are still snapshotted); host-health then reports it.
Until restic is set up (no binary, password file or repository) it falls back to dated full copies
(`deploy/backup.mjs`) and says so. The script never creates a repository: create it once with `restic init`.

Settings are in `/etc/sim-worlds/backup.env` (template: `deploy/backup.env.example`; every key has a default). The
repository password file (`RESTIC_PASSWORD_FILE`) is root:simworlds 0640 and must also be kept off the host: without it
the backups cannot be read.

```sh
set -a; . /etc/sim-worlds/backup.env; set +a
node $R/tools/world-launcher/deploy/backup-restic.mjs list [<stage>]
node $R/tools/world-launcher/deploy/backup-restic.mjs restore <stage> <latest|YYYY-MM-DD|id> <empty dir>
```

`restore <stage> YYYY-MM-DD` picks that day's newest snapshot, which may be an hourly one; to get that night's nightly
snapshot, use its id from `list`.

Restore refuses a non-empty directory, lays it out like `/srv/sim-worlds-data/<stage>` and quick-checks every
database (exit 1 if any is bad). Tests: `node --test tools/world-launcher/backup-restic.test.mjs` (skips without
restic).

**CDN purges** (behind the CDN, [cache rule](cdn.md#the-cache-rule)): parts, uploads and art are immutable for a year at
the edge, and the origin's later refusal never reaches copies already there. Purge by prefix `soul.game/w/<slug>/` where
the plan has it, otherwise purge everything:

- **When moderation vetoes a file**, purge its URLs (`/w/<slug>/assets/<sha>.<ext>`, `/w/<slug>/art/<sha>.<ext>`) and
  that world's parts and snapshot.
- **After a restore** of a world's data, purge that world: its snapshot key can repeat a key the edge already holds for
  other contents.

### Hourly run

`sim-worlds-backup-hourly@<stage>.service` runs `deploy/backup-restic.mjs backup-hourly <stage>` at minute 15 of each
hour, once its timer is enabled. It uses the same settings file and staging mirror as the nightly run, and both run
under one lock (`flock /srv/sim-worlds-backups/.lock-<stage>`), so they never overlap. Each run:

1. Skips each database whose file and write-ahead log are no newer than its copy in the mirror (a copy's time is when
   it began, so a write during a copy is caught the next hour), and copies and quick-checks the others.
2. Refreshes the small files, uploads and host settings as the nightly run does.
3. Takes one snapshot tagged `<stage>,hourly` (every database, so it restores the whole stage) and copies it to
   `SIM_BACKUP_OFFSITE`. No forget, prune or check: the nightly run keeps the newest 24 hourly snapshots
   (`SIM_BACKUP_KEEP_HOURLY`, default `--keep-hourly 24`) and checks the repository.

It never falls back to dated copies: without restic set up it exits 1. Its result is in `<data>/backup-hourly-last.json`
(the nightly one stays in `backup-last.json`). Once enabled, a dead disk loses at most about an hour (a day with the
nightly run alone). To enable it (the maintainer, once; `install.sh` never does), then do one restore drill from an
hourly snapshot:

```sh
systemctl enable --now sim-worlds-backup-hourly@production.timer
systemctl start sim-worlds-backup-hourly@production.service    # one run now
journalctl -u sim-worlds-backup-hourly@production -n 5          # "N/N changed databases ok (quick_check), M unchanged skipped"
```

To restore from an hourly snapshot, list them (hourly ones carry the `hourly` tag) and restore one by id, or `latest`,
into an empty directory, locally or from the off-site copy:

```sh
set -a; . /etc/sim-worlds/backup.env; set +a
node $R/tools/world-launcher/deploy/backup-restic.mjs list production            # <id>  <time>Z  <host>  production,hourly  ...
node $R/tools/world-launcher/deploy/backup-restic.mjs restore production <id> <empty dir>
RESTIC_REPOSITORY="$SIM_BACKUP_OFFSITE" node $R/tools/world-launcher/deploy/backup-restic.mjs restore production latest <empty dir>
```

Tests: `node --test tools/world-launcher/backup-hourly.test.mjs` (a local
directory stands in for the off-site bucket; skips without restic).

Release backups (`ship.sh` step `backup`) are separate: row-verified compact copies in
`/srv/sim-worlds-data/release-backups/pre-r<label>-<stage>-<date>-<time>-XXXXXX` (a random six-character suffix; older
copies have none). `deploy/retention.sh` lists and prunes old ones, newest first by the date and time in the name, dry
run by default ([release](../release/ship.md#retention)).

### Off-site copy

Production's snapshots are also copied each night to a private S3-compatible bucket the maintainer chose (#557). The
destination and its key pair are the repository secrets `BACKUP_OFFSITE_URL`, `BACKUP_S3_KEY_ID` and
`BACKUP_S3_SECRET`; the `offsite-backup` workflow writes them into the host's `/etc/sim-worlds/backup.env` as
`SIM_BACKUP_OFFSITE`, `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY` (root:simworlds 0640), and the nightly backup then
copies each new snapshot there and applies the same retention. Nobody needs ssh for any of it:

```sh
gh workflow run offsite-backup.yml --ref main                 # write the settings, copy now, check, restore drill
gh workflow run offsite-backup.yml --ref main -f configure=false -f copy=false            # a restore drill only
gh workflow run offsite-backup.yml --ref main -f configure=false -f copy=false -f drill=false -f recovery_key=true
```

The copy step copies without a new local snapshot and deletes nothing, then runs `restic check` on the off-site
repository. The drill restores the latest off-site snapshot into an empty temporary directory on the host (after a
free-disk check, never a production path), quick-checks every database and deletes the directory: it proves the
copy restores and its databases are whole, and starts no world (#6380; the new engine's restore drill is #6533). The
workflow prints counts and sizes only.

**The recovery key.** The restic password (`/etc/sim-worlds/restic.pass`) lives only on the host, and without a
password the off-site copy cannot be opened. The maintainer keeps his own: a password saved in his password manager
and also stored as the repository secret `BACKUP_RECOVERY_PASSWORD`; the workflow's `recovery_key` step adds it as a
second key of the off-site repository and checks that it opens it. GitHub never shows a secret again, so the password
manager is the copy that counts. To restore after losing the host, put that password in a file and point restic at
the bucket (`RESTIC_REPOSITORY=<the destination>`, `RESTIC_PASSWORD_FILE=<that file>`, the key pair in the
environment), then restore the stage data folder from it (`restic restore latest --target <empty folder>`).

Restore drills from the off-site copy: 14 Nov 2026, first copy and drill (9 snapshots, 445 MiB stored; 13 of 13
databases passed `quick_check`; one world booted healthy with fake minds).
Run one again after any change to the backup settings.

## Platform feed

Every client pulls site news from `<base>/v1/feed?after=<id>&limit=N` (public, cached 60 s, no credentials) when its agent
asks (`news`, `news --new`); nobody is subscribed. Post from the host: `op.mjs feed-post --port <port> --base / --kind
service|release|event --title "…" [--body …] [--url https://…] [--starts-at …] [--version <x.y.z>] [--replaces <id>]`.
A release names the client version it announces (`--version`, as the client's `version` reports it; the release
workflow posts it). At most one item a UTC day: a second is refused (`one-a-day`) unless it is a correction.
`<data>/feed.jsonl` is append-only: correct an item by posting one that replaces it. `op.mjs feed-stats` prints reads
per UTC day by client version (`x-soul-client`); no ids are kept.

## Old world addresses

`worlds.json` keeps each moved world's old slugs in `aliases`, and the old prefix (`/worlds`) in `legacyBases`. They
resolve to the one registered world (`tools/world-launcher/world-urls.mjs`). Requests for old home and world pages
receive a same-origin 308 to the canonical page. Old API requests (POST bodies and authorization included), event
streams and WebSocket upgrades are routed inside the launcher to the canonical path and never redirected, so an old
paired Soul or god folder can keep its stored address on this host name. Alias slugs stay reserved against new worlds.

To rename a slug (`tools/world-launcher/reslug.mjs`), first stop the launcher and every world process it started. Work
on a completed copy or a backup, never on a running registry, and as the service user that owns it, not as root: the
tool writes files of mode 0600 that the launcher must read. Keep `worlds.before-reslug.json` privately, never run
older code against the new registry, and check every setting keyed by slug. To go back, stop everything again and
restore the saved registry together with the previous build.

## After a reboot

Check `systemctl is-active caddy 'sim-worlds@*' souls-directory souls-origin souls-agents` and the timers;
then each world's state with `bash v2/tools/ops/world-health.sh <world>`
([a world restarting](../../v2/docs/runbook/world-restarting.md)). Caddy can start before the
network it binds to is ready on a host that also runs Docker; restart it if it is not active.
