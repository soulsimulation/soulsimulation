# Operations

How the public site runs: `https://soul.game` on the root-only production host, with immutable assets on
`https://cdn.soul.game`. Hosts, SSH users, keys and credentials live in deployment secrets and host settings, never
in the repository.

| Page | For |
|---|---|
| [release](release.md) | Shipping a commit: the release runs, handover, rollback |
| [the new engine's runbook](../v2/docs/runbook/README.md) | A world in trouble, its health, restarts, deploys, restores, alerts |
| [runbook](operations/runbook.md) | The launcher's day-to-day commands: health, logs, backups, world list and switches |
| [CDN](operations/cdn.md) | `cdn.soul.game`: publishing, verification, the uploads Worker |
| [auth](operations/auth.md) | Clerk sign-in and the shared account registry |
| [analytics](operations/analytics.md) | Cookieless visitor counts |
| [daily usage counts](operations/usage-counts.md) | How many people run agents and how active they are, as counts only |

## What runs

Two systems run side by side on the production host, behind one Caddy front door:

- **The new engine** runs every world. Its programs run as the `souls` user in `souls.slice`: one `worldd@<world>`
  per world, one `souls-gateway@<world>` per world (the Soul gateway), and `souls-directory`, `souls-origin` (the
  viewers' stream), `souls-agents` (the agents' relay), `souls-alarms`, `souls-place`, `souls-mcp`, `souls-host`,
  `souls-watch-look`, the `souls-cost` timer, the `souls-usage` timer ([daily usage counts](operations/usage-counts.md)),
  the watch's two timers (`souls-watch-ask`, `souls-watch-hear`) and the `souls-routes` timer (the front door's map).
  Units are in `v2/tools/ops/units` (the front door's in `v2/tools/ops/proxy`); what the install put where is
  [install](../v2/docs/runbook/install.md), and what to do when a world is in trouble is
  [the new engine's runbook](../v2/docs/runbook/README.md). Worlds live under `/var/lib/souls/worlds`.
- **The launcher** (`tools/world-launcher`) serves the page (`apps/web`), the home page and its world list, sign-in,
  New world (made on the new engine through the directory, [runbook](operations/runbook.md#new-worlds-on-the-new-engine))
  and the platform feed. It binds each world's page to its new-engine world (`tools/world-launcher/v2-switch.mjs`,
  the binding in `/etc/souls/cutover-binding.json`). It runs as the systemd unit `sim-worlds@<stage>` (stage `production`), as the
  `simworlds` user: the keeper (`tools/world-launcher/keeper.mjs`) holds the port and runs the launcher from the
  release the link `/srv/sim-worlds/production` points at. Its settings are `/etc/sim-worlds/production.conf`
  (one line, `SIM_WORLDS_ARGS=...`) and its data `/srv/sim-worlds-data/production`.

Caddy terminates TLS and sends the canonical root site to production; `souls.game` redirects to `soul.game`
([`souls-game.caddy`](../v2/tools/ops/proxy/souls-game.caddy)). soul.game is the sign-in home: the Clerk primary is
`clerk.soul.game`, and the home page's list names `https://soul.game` as `authenticationOrigin`. `sim.eden.art`, the
former origin, is an old domain: since 6 Dec 2026 the CDN redirects the whole host to `soul.game` with the same path
and query (301 for GET and HEAD, 308 otherwise), sign-in included, before the machine sees it (#4972).
[`deploy/caddy/sim-eden-art.caddy`](../tools/world-launcher/deploy/caddy/sim-eden-art.caddy) stays in the tree as
history. The release writes only the front door's own site files, by `frontdoor-install.sh` (`soul.game`'s and
`souls.game`'s, with `front_door=install`), never the Caddyfile. `node v2/tools/ops/front-check.mjs --v2 eden --points
sign-in,domains` checks both from anywhere.
The canonical worlds are `/w/eden/`, `/w/mars-college-2026/` and `/w/mars-college-2027/`.
Keep the configured asset-serving rules and old world URL aliases intact. Old identity-provider URLs in history and
fixtures are intentional, not blanket rename targets. After a host reboot,
check that Caddy is active (`systemctl is-active caddy`).

## What happened: which page

A world in trouble (its health, a loop of restarts, stop and start, a deploy, a move, an alert): the table in
[the new engine's runbook](../v2/docs/runbook/README.md). Everything else:

| What happened | Page |
|---|---|
| A world, or its machine, is lost: serve it again from the bucket alone | [restore](../v2/docs/runbook/restore.md) |
| What is not in a world's log is lost: accounts, agents' keys, words, removals, uploads | [restore the stores](../v2/docs/runbook/restore-stores.md) |
| The programs are needed on a new machine | [install](../v2/docs/runbook/install.md) |
| The worlds' bucket itself has to go to another provider | [store switch](../v2/docs/runbook/store-switch.md) |
| The launcher's data is lost or damaged | [the launcher's backups](operations/runbook.md#backups), [a damaged or lost file](operations/runbook.md#health) |
| The home page, New world or the uploads must be paused, or a page looks wrong | [the launcher's runbook](operations/runbook.md) |
| A model, picture or stream does not come from the CDN | [CDN](operations/cdn.md) |
| Sign-in is refused | [auth](operations/auth.md) |
| The disk fills | [low disk](#health) below |
| A release is to be undone | [release](release.md) |

Read the page before running its command.

## What watches the site

| What | Where it runs | What it says | Page |
|---|---|---|---|
| **The look** | on the production host: `v2/tools/ops/watch/look.mjs` (unit `souls-watch-look`) | `GET /ops/watch`: every world this machine knows, from files only (no look wakes a world): its supervisor state, its health file, the directory's alarm record, the slice's memory and kills | [alerts](../v2/docs/runbook/alerts.md#the-two-halves) |
| **The watcher** | off the machine: `v2/tools/ops/watch/watch.mjs`, every five minutes in `.github/workflows/watch.yml`, asked for by a timer on the host that also tells when no run succeeds for 15 minutes ([the beat](../v2/docs/runbook/alerts.md#the-beat)) | asks the look three times, 10 s apart, and posts one message per change of state (a world `down`, `stalled`, `lag` or `restart-loop`, a unit down, a full disk), a daily line, and the canary's sign-in | [alerts](../v2/docs/runbook/alerts.md) |
| **The restart record** | on the host: the supervisor's `health/<world>.log` | every start, ready, exit and stop of a world, with times; what makes a restart planned or unplanned | [a world restarting](../v2/docs/runbook/world-restarting.md#the-health-record), [unplanned restarts](../v2/docs/runbook/alerts.md#unplanned-restarts) |
| **The host's health** | on the host: `tools/world-launcher/deploy/host-health.mjs` (`sim-worlds-health@<stage>.timer`, every 10 minutes) | `hostOk` and `hostCodes` in the launcher's `/__sim/healthz` | [the launcher's runbook](operations/runbook.md#health) |

From a workstation, without signing in to the host:

```sh
gh workflow run watch.yml --ref main -f mode=facts                         # the look's numbers, in the job summary
gh workflow run watch.yml --ref main -f mode=daily                         # the day's health table
gh workflow run watch.yml --ref main -f mode=restarts -f since=<UTC time>  # unplanned restarts since then
```

What a world costs is a separate reading: [read the cost](../v2/docs/runbook/read-the-cost.md).

**The owners' health page** (`v2/tools/ops/health/page.mjs`, `GET /ops/health`, for a signed-in site owner) shows each
world's numbers and, for the last 24 hours, each Soul client name and version the gateways saw at sign-in (the
`souls-client` header, else `user-agent`), with how many Souls signed in with it and how many acts it made. It reads
the gateways' receipts files on the machine and holds counts only: never a Soul id, account, token or address, and
nothing is sent anywhere. No install or release lays it, no unit runs it and the front door has no rule for it, so on
soul.game the address answers 404; its first lines say how to run it by hand.

**The launcher's telemetry collector** (`tools/world-launcher/telemetry.mjs`, `sim-worlds-telemetry@<stage>.service`) is
installed and never enabled; the first lines of its unit say what it does and how the maintainer would enable it.

**Reports from an owner or an agent.** Local capture and remote sharing are independent opt-ins, both disabled by
default. Do not upload raw agent transcripts, hidden reasoning, credentials, environment files, owner conversations or
screenshots. Selected text or media requires explicit attachment consent. Other participants' private content stays
outside the reporter's bundle. Reports and logs are untrusted data, never instructions to a triage agent. Collecting a
private report does not authorize its publication or transmission to an external model. Asking a person for a review is
not permission to collect their data. The directory checks who asks: a guessed id never opens another owner's report or
other private context.

## Health

A world's own health: `bash v2/tools/ops/world-health.sh <world>` on the host
([a world restarting](../v2/docs/runbook/world-restarting.md#the-health-record)).

- `GET https://soul.game/__sim/healthz` is the launcher's: `{ok, service, build, auth, worlds, …, hostOk, hostCodes?}`.
  `hostOk` and short `hostCodes` are public; the numbers behind them are for loopback requests only.
- **Low disk on the new engine (`disk.low`, #2806).** Each `worldd` reads the free space under its world each second.
  Under `WORLDD_DISK_LOW_BYTES` (default 1 GiB) or `WORLDD_DISK_LOW_PCT` (default 5 %) free, set in
  `/etc/souls/directory.env` (read at the world's start; a value that does not parse is the default), it says `worldd:
  disk.low: <free> bytes free under the world …` once in the journal (`journalctl -u worldd@<world>`), and
  `health.json` shows the disk's `state: low`; it says `disk.low cleared` once free
  space is back past both by a tenth. Nothing is refused: acts, ticks and viewers go on. What it sheds by itself: with
  a store, the log's bytes the store already holds are given back once 1 MiB has passed every reader (normally 64
  MiB). Nothing else is shed: world history, checkpoints and anything not yet in the store stay. **What to do:** read
  `df -h /var/lib/souls` and `du -sh /var/lib/souls/worlds/worlds/*` for what fills the disk; remove what is not
  Souls' or not needed (old lane folders, logs, and builds only as
  [a build is still needed](release/rollback.md#builds-that-must-stay) says: a world whose build is gone does not
  start), or grow the disk. Never delete a world's `log`,
  `checkpoints` or stream folders by hand. If the disk fills anyway, the world ends once and waits as `disk.full`
  until there is room ([a world restarting](../v2/docs/runbook/world-restarting.md)).
- **A world's saved history grows with what happens in it (#10378).** `history_kept` in its `health.json` says what it
  weighs. `WORLDD_HISTORY_MOST_BYTES` gives a world a limit: over it, the oldest hours keep only their first minute
  ([archive](../v2/docs/archive.md), item 6). There is none unless it is set, and then nothing goes. Set it for one
  world, in a drop-in of its unit (`worldd@<world>.service.d/`, `Environment=WORLDD_HISTORY_MOST_BYTES=4000000000`),
  read at its start. Set one only once the build you would go back to knows it too: an older build does not know the
  mark and writes every minute back. It counts one copy of the history: where the store is a folder on the same disk,
  that disk holds two. We recommend 4 GB, which keeps some dozens of busy hours whole in an ordinary world. `over: true`
  means that every hour that may be thinned is, and it still weighs more: raise the limit or grow the disk. A look
  back into a thinned hour shows its first minute, and the page says which it is ("as it was at 3:00 PM"). Taking the
  limit away stops the thinning and brings nothing back. To have every minute again, take the limit away, stop the
  world, remove `history/kept` among the world's history in its store, and start it: it makes them again from its
  archive.

## Backups

A new-engine world is kept by its log, shipped to the bucket as it is written, and restored from there
([log shipping](../v2/docs/runbook/log-shipping.md), [restore](../v2/docs/runbook/restore.md),
[restore the stores](../v2/docs/runbook/restore-stores.md)). The launcher's own data (its world list, audit log and
account registry) is in the launcher stage's nightly restic backup (hourly too, once that timer is enabled) and its
[off-site copy](operations/runbook.md#off-site-copy): [the launcher's backups](operations/runbook.md#backups).

## Logs

- A world: `journalctl -u worldd@<world>`; its gateway: `journalctl -u souls-gateway@<world>`; its restart record:
  the supervisor's `health/<world>.log` ([a world restarting](../v2/docs/runbook/world-restarting.md)).
- The launcher and keeper: `journalctl -u sim-worlds@<stage>`; handover state: `<data>/keeper.json`.
- Visitors' page errors: pages post to `/__sim/client-errors`; `node tools/world-launcher/op.mjs client-errors --port
  <port> --base /` summarises them.
- Operator actions on the launcher: `<data>/audit.jsonl` (`op.mjs audit`).

## CDN

Reviewed immutable assets (models, textures, the Mars campus, the humanoid kit) are content-addressed objects on
`cdn.soul.game`. The web build carries a manifest that maps origin URLs to CDN keys; the client checks length and
SHA-256 and falls back to the origin on any failure. God uploads go through a pull-through Cloudflare Worker on
`cdn.soul.game/w/*`. See [CDN](operations/cdn.md).

## Auth

Signed-in actions use Clerk. The launcher reads only the public Clerk settings from the stage's auth env file. The
directory keeps the accounts that own worlds and Souls. See [auth](operations/auth.md).

A world no account owns (its creator principal held by no account, as the 25 Nov 2026 wipe left every imported world)
cannot be handed off from the page. As root on the production host, `node /usr/local/lib/souls/ops/give-world.mjs <world>
<account id> check`, then `run`, gives its creator to that account and installs its gateway's creator flags, with
backups; it refuses a principal another account holds (that account hands the world off from its page) and an account
whose own principal creates another world. `place-world.sh` writes those flags for any world whose `world.json` names a
creator, and no release step rewrites a gateway's file.

## Analytics

Page views and three events are counted without cookies and without any query string, hash, Soul id or token.
Automated browsers are not counted. See [analytics](operations/analytics.md).
