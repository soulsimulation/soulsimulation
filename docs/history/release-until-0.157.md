# What still holds of the release page until 0.157

### The eyes

The GitHub runner has no GPU, so Chrome draws WebGL in SwiftShader, and the browser bars measure the emulator, not the
release (#1438). The first 0.121 dry run on the runner drew the stall page at about 2.7 fps, with 8 gaps over 1 s; the
laptop drew about 2300 frames with a 200 ms worst gap against the same live build. Phone arrivals took 15 to 43 s
there against 2 to 3 s. The same laptop with `--disable-gpu` and SwiftShader fails stall the same way. So the probe,
the walks, the poster and the stall run on a GPU workstation, over plain HTTPS, with exactly ship.sh's commands and
`checks.mjs`'s bars. They need no ssh.

They run in the workflow's **eyes** job on a `souls-timed` runner (`eyes=gpu-runner`, the default), or on a workstation
(`eyes=laptop`). In 0.127 the workstation was throttled: live soul.game and a blank page both drew at 3 to 5 fps, so
stall failed a healthy build. The runner has an NVIDIA GPU; there `eyes.mjs --gpu hardware` launches Playwright's own
Chromium (Ubuntu 22.04 build, installed in the job's per-run directory) with each flag set of
[`ship/browser.mjs`](../../tools/world-launcher/deploy/ship/browser.mjs) `GPU_CANDIDATES` in turn, reads its WebGL renderer,
logs `gl renderer: <vendor> / <renderer> (hardware, <flags>)`, and gives every check the first hardware one
(`SHIP_GPU`), with `--disable-software-rasterizer`. No hardware renderer fails eyes; SwiftShader is never used. The
probe's god folder comes from the `SIM_PROBE_GOD_JSON` secret of the `production` environment, so the job runs in that
environment (environment secrets reach no job outside it; it is limited to `main`). It reads only that secret, writes it
in its per-run directory, which it removes at the end, and holds `statuses: write` for `release/eyes` and `actions: read` for the run. If its setup fails
before eyes answers, it posts `release/eyes` failure, so the ship job stops instead of waiting; an eyes job that starts after its run's ship already stopped exits at once. When the ship job stops for "no eyes", cancel that run (`gh run cancel <id>`) before dispatching again: a queued eyes job holds the `release` concurrency group. Its artifact
`eyes-<label>` holds `gl.json`, `eyes-result.json` and the verdicts that pass the publication check. `eyes_only=true`
runs `eyes.mjs --checks-only --gpu hardware`: the walks, poster and stall against the live build, with no run, probe or
secret.

`ship/eyes.mjs --sha <sha> [--run <id>]` and the ship job meet through commit statuses on the release sha
([`ship/handover.mjs`](../../tools/world-launcher/deploy/ship/handover.mjs)). Every description carries the run id, so a
status from an earlier run or attempt never counts (`<run>` is `<run id>.<attempt>`, since a re-run keeps the id):

| Who | Context | State and description | Meaning |
|---|---|---|---|
| job | `release/ship` | pending `run=<run> mode=<ship\|no-switch> waiting-for-eyes` | about to run ship.sh `--no-eyes` |
| eyes | `release/eyes` | pending `run=<run> ready` | the probe is watching (expecting `we-<sha12>`, or the live build for a dry run) |
| job | `release/ship` | success `run=<run> released`, or failure `run=<run> stopped: …` | activated (or skipped it, `--no-switch`), or stopped before |
| eyes | `release/eyes` | success `run=<run> pass`, or failure `run=<run> fail: <checks>` | the verdict |

While it waits, eyes re-posts `ready` every minute and fails at once if its probe exits. Right before the activation,
ship.sh's `SHIP_PREACTIVATE_CMD` checks that the newest `release/eyes` status for the attempt is `ready` and under
3 minutes old; otherwise nothing goes live. If the `released` status cannot be posted after a real
activation, the job records it, retries once and goes on; it never reports that as "before the release". Status
details are reduced to `[A-Za-z0-9 ()=.,:_-]`, so no path or stack trace reaches GitHub; a failed probe names the bar
items it missed, such as `probe(noBuild=2)`.

Eyes refuses a run whose head is not `--sha` (for a pinned-sha release, whose title does not name it), or that is not
`release.yml`. It skips an earlier run's or attempt's
waiting status and keeps looking. A failure, an interrupt or a crash posts
`fail`, never `pass`, and lets the probe stop and remove its edits first. A ship that stops before the release fails eyes without walks. Outputs, `probe/report.json`
included, go to `.local/ship/<label>-eyes/` (on the runner, the job's per-run directory), with the bar alone in `probe-bar.json`. With `eyes=runner`, the run's
artifact carries `probe-bar.json` too.

### Rollback without ssh

```sh
gh workflow run rollback.yml --ref main -f build=<we-previous> -f from=<we-live> [-f dry_run=true]
```

[`rollback.yml`](../../.github/workflows/rollback.yml) runs in the `production` environment, in its own
`rollback` concurrency group, so it never queues behind a release's verdict wait. It runs [`deploy/rollback.sh`](../../tools/world-launcher/deploy/rollback.sh), which does exactly what
ship.sh's `ROLLBACK.txt` says: the previous release's own `activate.sh production <dir> --reload`, then public healthz
on that build with every registered world. It refuses, changing nothing (exit 80), unless the live build is `from`,
the host's `production.previous` is `build`, and `releases/<build>` is staged. When the host is already on `build` it
only verifies. It never touches a backup, a database, the registry, auth or host settings, and it deletes nothing.
A code rollback leaves `<data>/launcher-settings.json` as it is: builds before 0.130 ignore it, and any later 0.130+ build obeys it.

The site's public changelog page (`<base>/changelog`, currently `https://soul.game/changelog`) is `CHANGELOG.md`
rendered into the web build (`apps/web/changelog.html`, `apps/web/src/changelog-page.ts`). So that the page shows the
release being shipped, the ship job first compiles the shipped fragments into a copy outside the tree
(`tools/changelog/compile.mjs --out`) and the build renders that copy (`SIM_CHANGELOG_FILE`); the tree stays exactly
HEAD. Publish then writes the same section, with the same date from preflight, into the committed `CHANGELOG.md`.
Beside it, the release owner writes the release proof manifest (`compile.mjs --proof-manifest release-proofs.json --range v<previous>..<sha> --version <v>`: each merged PR with a proof clip, its clip and meta links, tier and author) and attaches it to the GitHub Release (`gh release upload v<v> release-proofs.json`); it never changes the changelog.

Configuration lives in GitHub, never in the repository; preflight names whatever is missing:

| Name | Kind | Purpose |
|---|---|---|
| `MODAL_TOKEN_ID`, `MODAL_TOKEN_SECRET` | repository secrets | the remote gate (`gate.yml`) |
| `SIM_DEPLOY_HOST`, `SIM_DEPLOY_USER` | variables (or secrets) | SSH target of the production host |
| `DEPLOY_SSH_KEY`, `SIM_DEPLOY_KNOWN_HOSTS` | `production` environment secrets | SSH key and the host's known-hosts entry |
| `SIM_PROBE_GOD_JSON` | `production` environment secret | god file of the release-probe world; the ship job refuses to run without it |
| `SIM_ORIGIN` | optional variable | public origin, default `https://soul.game` |
| `MODAL_CLIENT_VERSION` | optional variable | pip pin for the Modal client |

Outside the workflow, the scripts read the same variables from the environment or from an untracked `deploy.env` at
the repository root (copy [`deploy.env.example`](../../deploy.env.example); the environment wins). Loaders:
`tools/world-launcher/deploy/deploy-env.{sh,mjs}`.

## ship.sh

```sh
tools/world-launcher/deploy/ship.sh --label <version> --sha <full sha> [--dry-run | --no-switch] [--from <step>] [--out <dir>] [--accept-host-codes <code,...>] [--unload-still <0|1>]
```

It asks nothing: ssh runs in batch mode, and it never prompts. Before the release is live, any failure stops the run.
Afterwards, a failed check is recorded and the later checks still run, so the owner decides with all the evidence.

| Option | Meaning |
|---|---|
| `--label <version>` | The release, such as `0.123`. Names the output folder and the backups (`pre-r0123-production-<time>`). |
| `--sha <full sha>` | The commit to ship. It must be HEAD of a clean tree and an ancestor of `origin/main`. |
| `--dry-run` | Prints every step and its commands. Nothing remote is touched and nothing is written. Exits 1 when a guard would stop a real run. |
| `--no-switch` | Runs every step for real except the backup and the activation: snapshot, stage, rehearse, the probe (expecting the live build), healthz of the live build, walks, poster, stall and cdn-walk. Nothing goes live, so there is nothing to back up or roll back. `host-activate.sh` never runs, and stage skips `install.sh` (`SIM_RELEASE_NO_INSTALL=1`), so no unit file or timer changes. A resume keeps the mode its run started in (`STEPS.txt`). Receipts are checked when `SHIP_RECEIPTS` is set and never required. `ship-result.json` says `rehearsed` (or `rehearsed-with-failures`); exit 0 only when every step passed |
| `--no-eyes` | Skips the browser steps (probe-start, probe-check, walks, poster, stall), recording each as `skipped-no-eyes` in `STEPS.txt`; a GPU runner or workstation runs them with [`ship/eyes.mjs`](#the-eyes). `SHIP_PROBE_CLI` is then not required. `SHIP_PREACTIVATE_CMD`, when set, runs right before the activation (or its `--no-switch` skip) and its failure stops the run with nothing changed. `SHIP_RELEASED_CMD` runs where the probe would be told the release is done; its failure is recorded as `released-hook` and the run goes on. The mode in `STEPS.txt` gains `-no-eyes`, and a resume keeps it |
| `--from <step>` | Resumes at `snapshot`, `stage`, `rehearse`, `backup`, `probe-start`, `healthz`, `walks`, `poster`, `stall` or `cdn-walk`, with the same `--out`. Activation always follows a fresh probe, so resume it `--from probe-start`. The guards run on every resume. |
| `--out <dir>` | Output folder (default `$SHIP_OUT_ROOT/<label>`). A folder that already holds a run is refused without `--from`. |
| `--accept-host-codes <code,...>` | The snapshot normally needs public healthz `hostOk`. With this list it passes while `hostOk` is false only if every `hostCodes` entry is listed, such as `halted` for a release that fixes a halted world. The list is printed and recorded in `snapshot.json` (`acceptedHostCodes`); any other code still refuses, and the drift checks compare `hostCodes` too. |
| `--unload-still <0\|1>` | Right before the activation, after the drift check and the pre-activation check, `1` writes and `0` removes the host's `<data>/launcher-settings.json` (`install.sh unload-still`). The reload starts a new launcher, and it reads the file. The conf is not touched. `install.sh` refuses, and the run stops with nothing activated, when the conf sets `--unload-still` itself or reads another `--data`. Every stop after the write says what the file now holds and prints the command that reverts it. A refused activation (exit 80, or 82) puts the file back as it was. After the activation, the healthz step checks that the new launcher logged `unload-still N (...)`; a missing line is the named warning `unload-still-log` (a `::warning::` annotation and a line in `POSTLIVE.txt`). It is never a failed check, so the release still publishes, and never a rollback. The journal is read from a minute before the activation. ship.sh reads the old file before writing, and fails closed (`nothing changed`) when it cannot. `--dry-run` and `--no-switch` only say what they would write. |

There is no host option. The host and operator paths come from the environment or the untracked `deploy.env`:

| Variable | Default | Used for |
|---|---|---|
| `SIM_DEPLOY_HOST`, `SIM_DEPLOY_USER` | none / `root` | SSH target of the production host. ship.sh's own lines, the dry-run plan and `ROLLBACK.txt` never name it. Tools tee'd into `ship.log` can (`release.sh` prints its upload target, ssh its errors), so keep `ship.log` private |
| `SHIP_RECEIPTS` | none; required | Folder holding the publishable `release-receipt.json` (`ship-receipt.mjs --public`), or the gate's `receipt.json` and `ship-receipt.json`, for this commit |
| `SHIP_EXCEPTIONS` | none | An [accepted-exceptions](#accepted-exceptions) file: the preflight then passes a blocked gate whose every blocker it covers |
| `SHIP_PROBE_CLI` | none; required | God folder of the [release-probe world](#the-release-probe-world) |
| `PLAYWRIGHT_BROWSERS_PATH` | none; required | Browsers folder. Preflight checks that it actually holds a Chromium executable |
| `SHIP_ORIGIN` | `https://soul.game` | Public origin |
| `SHIP_WALK_SLUGS` | `eden mars-college-2026 mars-college-2027` | Worlds for the walks and the cdn-walk |
| `SHIP_PROBE_PAGE`, `SHIP_POSTER_PAGE` | `/w/eden/` | Pages for the probe, and for the poster and stall |
| `SHIP_OUT_ROOT` | `.local/ship` | Parent of the output folder |
| `SHIP_PROBE_READY_S` | `600` | How long to wait for the probe to be ready |
| `SHIP_HOST_MEMINFO` | `/proc/meminfo` | The host's memory figures for the rehearsal's cap (a test seam) |
| `SHIP_HOST_ROOT`, `SHIP_HOST_DATA`, `SHIP_HOST_CONF`, `SHIP_HOST_UNIT`, `SHIP_HOST_TMP` | `/srv/sim-worlds`, `/srv/sim-worlds-data/production`, `/etc/sim-worlds/production.conf`, `sim-worlds@production`, `/tmp` | Paths on the host, passed to its scripts as arguments |
| `SIM_PREBUILT_WEB_ROOT`, `MARS_WEB_SRC` | see [release.sh](#releasesh) | Read by `release.sh` |

| Step | What it does | On failure |
|---|---|---|
| preflight | Local guards: the host is set, the tree is clean, HEAD is `--sha`, the commit is on `origin/main`, the gate and ship receipts are clean for it (or blocked only by [accepted exceptions](#accepted-exceptions)), the probe folder and Chromium exist, every tool is present | Refused; nothing remote ran |
| snapshot | Public healthz and read-only host metadata: stage link, config hash, registry identity, every database by name (`body-collections.sqlite` too), keeper. Writes `ROLLBACK.txt` | Stops |
| stage | `release.sh production --no-activate` at base `/`; verifies the manifest locally and on the host; compares the host with the snapshot | Stops |
| rehearse | `ship/host-rehearse.sh` on the host: boots a copy of every world's database with the staged tree (`boot-rehearsal.mjs`, 1200 ticks, fake minds, memory-capped scope, read-only on production; no database content leaves the host). The copies live in a `mktemp -d` directory of the run's own under `SHIP_HOST_TMP`, removed with everything in it when the run ends; nothing else is deleted. The scope keeps 3 GB free (the launcher's wake floor is 2.5 GB) and the rehearsal has `oom_score_adj` 1000. Every registered world must pass (an unreadable result is a stop, never a pass); a fork other than Eden's, or an unregistered data directory, is approximate and reported only. A boot over 60 s is flagged slow. Writes `rehearse.json`; the activation requires a passing one for this build | Stops |
| backup | Row-verified compact copy of every database, `quick_check` on each, the same filenames as the snapshot | Stops |
| probe-start | Starts `release-probe.mjs` and waits for `<out>/probe/ready` | Stops |
| activate | Checks that the snapshot and backup are under an hour old and that nothing drifted, then runs `ship/host-activate.sh` on the host: one `activate.sh --reload`, one refresh of host health with the timer's own oneshot (`systemctl start sim-worlds-health@<stage>.service`, so a code recorded before the activation can't fail it), and a health check | Stops and reports the host's exit (below) |
| probe-check | Reads the probe's exit | 3 stops (the release rolled back: a watched page ended on another build). Anything else is recorded and the run continues. A watched page that answered an error when the probe started (a world that is down until this release fixes it) is retried every 5 s and marked when it first loads; one that never loads, or never names a build, is `notLoaded` or `noBuild` in `probe/report.json`: exit 1, never a rollback. A page the new engine runs opens no world socket: its build is the site's (`/__sim/healthz`), and its v2 stream must advance from its mark to the end with no reader error, else `streamStuck` (exit 1). A socket that closed and never resumed is named in the bar (`notResumedAt`, carried in the eyes' `probe-bar.json`). A watcher's error pages before it is watched are reported as `errorPagesBeforeReady`, not counted against the release; fresh arrivals always count |
| healthz | Public healthz reports this build, every world and `hostOk` | Stops |
| walks | `ship/walk.mjs` on desktop and phone at dpr 1 and 2, then `checks.mjs walks` | Recorded |
| poster | `ship/poster.mjs` three times, `poster-count.py`, `checks.mjs poster` | Recorded |
| stall | `ship/stall.mjs` four times, `checks.mjs stall` | Recorded |
| cdn-walk | `tools/cdn/cdn-walk.mjs` on the same worlds | Recorded |

The output folder holds `STEPS.txt`, `ship.log`, `POSTLIVE.txt` (each post-live check and its exit), each step's logs and
`ship-result.json`: `live`, `live-with-failures` or `stopped`. The exit is 0 only when every step passed. `ROLLBACK.txt`
has the manual rollback, with the host as `$SIM_DEPLOY_HOST`.

The activation's stop reports what the host's exit says, and `ship-result.json`'s detail names that exit:

| Exit | What happened | What is live |
|---|---|---|
| 80 | A guard on the host refused | The previous build; nothing changed (with `--unload-still`, ship.sh first puts `launcher-settings.json` back as it was, and says so) |
| 81 | The activation or its health check failed; the rollback returned success | The previous build; confirm with healthz |
| 82 | The activation failed; the stage link is on the previous build, because `activate.sh` rolled back or never moved it | The previous build by the link; confirm with healthz |
| 90 | The activation failed and the rollback failed | Unknown; act now |
| 91 | The activation failed and the stage link is neither build; no further change | Unknown; read the link and healthz |
| other | ssh dropped or the script died; the host may have rolled back or be rolling back | Unknown; read the link and healthz |

`--from snapshot` keeps the earlier `snapshot.json` beside the new one and refuses once this commit is live, so it can't
name the candidate as the previous build or overwrite `ROLLBACK.txt`. A resume from there takes a fresh backup and probe too.

**A keeper change blocks the next release.** `--reload` keeps the old keeper running, so after a release that changes
`keeper.mjs` the next `ship.sh` refuses (`keeper source differs`, `keeper, source or active build drifted`) until a planned
`--restart`. That is the safe failure. **`SHIP_HOST_DATA` is only partly honoured:** it reaches the snapshot and the activation,
but `compact-backup.sh` has its own hard-coded data path.

## release.sh

```sh
tools/world-launcher/deploy/release.sh [staging|production|legacy] [--no-activate] [--restart|--reload]
tools/world-launcher/deploy/release.sh [staging|production|legacy] --local <absolute dir>   # assemble only
```

It runs from a clean checkout (`git status --porcelain --untracked-files=no` empty) and:

1. **Assembles** `we-<sha12>` (or `we-<sha12>-root` for `legacy`) in `.lane/release/<build>`: `git archive HEAD`
   (committed files only, so no `.env`, data or keys), `BUILD`, and the web app built with `--base /worlds/` (`/` for
   legacy). An earlier local copy is moved aside, never deleted.
2. **Checks the build**: every asset URL is under the base; with the CDN on, the bundle carries the CDN origin and a
   `cdn-manifest-*.json`; the Eden experience pin (`VITE_EDEN_EXPERIENCE_WORLD_IDS`) is compiled in. Hashed assets get
   `.br`/`.gz` siblings (`precompress.mjs`).
3. **Adds the Mars web assets** from `MARS_WEB_SRC` (default `.lane/mars-web`; `tools/playtest/arena/assets-overlay.mjs
   <dir>` builds one from the public site). `/modular` is linked to the commit's own `mars/viewer/public/modular`.
   For `legacy` it writes `FILES.sha256` over every file.
4. **Writes `RELEASE-MANIFEST.json`** (`release-manifest.mjs snapshot`): every file, symlink and mode.
5. **Uploads** to the host with `rsync --link-dest` against the stage's current release. A directory that already
   holds the same build is reused only when its manifest matches and `release-manifest.mjs verify` passes; a partial
   or different upload is refused, never overwritten. Use a new commit instead.
6. **Installs** (`install.sh`, idempotent; not for legacy) and the server's Linux dependencies
   (`pnpm install --frozen-lockfile --filter @souls/server...`) as the `simworlds` user.
7. **Activates** with `activate.sh` unless `--no-activate` (legacy is never activated by release.sh).
   Production refuses to activate without `/etc/sim-worlds/production-auth.env` ([auth](../operations/auth.md)).

release.sh never prunes local or remote releases. Focused check: `node --test tools/test-harness/release-no-delete.test.mjs`.

| Variable | Default | Effect |
|---|---|---|
| `SIM_DEPLOY_HOST`, `SIM_DEPLOY_USER` | none / `root` | SSH target of the production host |
| `SIM_WORLDS_BASE` | `/worlds` | Production path prefix |
| `SIM_RELEASE_NO_INSTALL` | `0` | `1` stages without `install.sh` (units, timers, `daemon-reload`); dependencies are still installed. `ship.sh --no-switch` sets it |
| `SIM_ASSETS_CDN_ENABLED` | `1` | `0` builds without the asset CDN for one release; other values are refused |
| `SIM_ASSETS_CDN_ORIGIN` | `https://cdn.soul.game` | CDN origin compiled into the build |
| `VITE_EDEN_EXPERIENCE_WORLD_IDS` | the qualified Eden world id | Worlds that get the Eden experience; empty disables the check |
| `SIM_GOATCOUNTER` | site default | Visitor counter code or URL; `off` disables ([analytics](../operations/analytics.md)) |
| `SIM_GOD_UPLOADS_CDN` | `1` | Route god uploads through the CDN Worker |
| `SIM_PREBUILT_WEB_ROOT` | unset | Use web builds made elsewhere (below) |
| `MARS_WEB_SRC` | `.lane/mars-web` | Mars web asset overlay |

**Prebuilt web.** With `SIM_PREBUILT_WEB_ROOT` set to a directory holding `<build>/dist` and `<build>/WEB-BUILD.json`
for both builds, release.sh installs those instead of running Vite (`prebuilt-web.mjs install`). The receipt must
match the full source SHA, build id, base path, CDN flag and origin and the Eden pin; every artifact hash is checked
before and after copying. `modal-web-build.py` produces such builds on Modal.

## Activation and handover

`activate.sh <stage> <release dir> [--restart|--reload]` runs on the host as root (release.sh calls it over SSH). It
moves the stage link `/srv/sim-worlds/<stage>` to the new release, keeping the old one as `<stage>.previous`, then
either reloads or restarts the unit:

- **Reload** (the running unit is the keeper and the release carries the same `keeper.mjs`, or `--reload`):
  `systemctl reload` sends SIGHUP and the keeper hands the worlds over to the new launcher without closing the port.
- **Restart** (first install, a changed `keeper.mjs` without `--reload`, or `--restart`): every world restarts.

The handover:

1. **prepare**: the running launcher finishes any world creation, holds new boots and registry writes, and lists its
   running worlds.
2. **start**: the new launcher starts and adopts those worlds; it proxies to them and boots nothing yet.
3. **switch**: new connections go to the new launcher. The old one answers what still reaches it with
   `Connection: close`, so each connection ends cleanly after its next response. The launcher keeps idle connections
   130 s, longer than the reverse proxy's idle timeout, so the proxy closes them, never the launcher mid-request.
4. **take over**: one world at a time, the old launcher stops the world (it saves a snapshot and exits), then the new
   launcher boots it on the same data. Requests and viewer sockets for that world wait; they do not fail. A world
   never has two writers.
   - **pre-warm**: before the stop, the new launcher starts the world's next process in standby (`SIM_STANDBY=1`,
     the former server’s `src/standby.ts`): it loads its code and waits for SIGUSR2 without opening its database or port. The
     pause is then the stop plus opening the data. A world is pre-warmed only when the unit's cgroup and the host both
     have room (768 MB by default, `SIM_PREWARM_NEED_MB`); otherwise it boots cold. `SIM_PREWARM=0` turns it off.
   - **canary**: the first world (not an old-world fork) moves first and must answer `/v1/config`. If it cannot,
     nothing else moves: the old launcher serves again, the new one exits and `keeper.json` says `rolled-back`.
     `SIM_HANDOVER_CANARY=0` turns it off.
5. **exit**: the old launcher finishes its last responses and exits.

After the handover activate.sh waits up to 60 s for `http://<loopback>:<port><base>/__sim/healthz` to report the new
build, then requires every world in `<data>/worlds.json` to answer `<base>/w/<slug>/v1/config` within 90 s. On a
canary roll-back it moves the link back and exits 1. On any other failure it moves the link back to
`<stage>.previous` and reloads (or restarts) again, which runs the same handover in reverse; a failed reverse reload
falls back to a restart. The keeper records its pid, sha, the active build and the last handover per world in
`<data>/keeper.json`.

**Reload with a changed keeper.** `--reload` hands over even when the release carries a new `keeper.mjs`: the
running keeper stays and runs the new launcher (no canary until the new keeper is installed). `keeper.json` then
still names the old keeper, so keep passing `--reload` until a planned `--restart` at a quiet time. A change to the
unit file or to `/etc/sim-worlds/<stage>.conf` (port, data, caps) also needs `--restart`.

**Restarts without refused connections.** The optional `deploy/sim-worlds@.socket` lets systemd hold the port, so
during a restart new connections wait in the socket backlog instead of being refused. Its header has the commands to
switch it on (one last restart).

**What a viewer sees.** The page and API never get a refused connection. Each world's viewer socket drops once while
that world moves and reconnects by itself; "Reconnecting…" appears only after 3 s (`apps/web/src/viewer-arrival.ts`).
The page tries again 50 to 150 ms after the 1001 close, and the launcher holds that upgrade until the new world
answers, so the pause is the world's boot: 3.6 to 5.1 s on 0.123, 4.17 and 4.18 (#1583). The release probe's bar is
6500 ms. Each drop carries both parts (`retryMs`, `heldMs`), and the probe's report keeps the probe machine's load.
The new process answers while it is still running the ticks owed for the pause: its god layer's first perception pass
runs in slices then, as on a running world. Run whole, it held `/healthz` and every welcome for about 0.9 s on Eden 2026
(#2501). Its places pass (the door-safety index, a new day's places) runs in slices then too; whole, it held the
viewer's upgrade about 0.3 s on Eden 2026 whenever it landed just after listen (R14). The standby also bakes the god
world's terrain tiles from its stored ground, which the boot's first reconcile otherwise bakes inside the pause
(about 0.23 s on Eden 2026). The former handover reconnect test handed Eden 2026 over between two pools
and held the bar. `node tools/world-launcher/deploy/reload-local.mjs` runs a whole reload on this machine (keeper,
launcher, an Eden 2026 world, the release probe in headless Chrome, one SIGHUP) and prints the probe's bar.
A page running the previous bundle reloads at once only if the protocol changed; otherwise it keeps running and never
reloads by itself (#2368); its next page load takes the new bundle (`useSouls.ts`).
A page on a new-engine world reads no welcome: it reloads when a stream generation's baseline names a format (its
field 1) its bundle does not list, showing "A new version of this world is out: reloading." first, at most once a
minute per format (`apps/web/src/v2-engine/stream-format.ts`). A release that raises the format ships the page that
reads it before the worlds that write it; one that only adds fields an older page ignores keeps the number.

## Rollback

- **Automatic:** activate.sh puts `<stage>.previous` back on a failed handover, health check or world boot.
- **By hand:** run the command ship.sh wrote to `ROLLBACK.txt`, which is of the form

  ```sh
  ssh "$SIM_DEPLOY_USER@$SIM_DEPLOY_HOST" bash <previous>/tools/world-launcher/deploy/activate.sh production <previous> --reload
  ```

  Do not move the stage link yourself first: activate.sh records `<stage>.previous` only when the link still points
  at the old release.
- A code rollback leaves `<data>/launcher-settings.json` (`--unload-still`) as it is: builds before 0.130 ignore it, and a
  later 0.130+ build obeys it. Change it with `install.sh unload-still production <0|1>` or the next release's `unload_still`.
- Rollback changes code only. World databases keep every accepted event; never restore an older database to make old
  code run. Restoring data is a separate, deliberate operation ([disaster recovery](../operations/disaster-recovery.md)).

## Retention

Nothing is pruned automatically. `tools/world-launcher/deploy/retention.sh --host "$SIM_DEPLOY_USER@$SIM_DEPLOY_HOST"` lists what
keep-N would delete on the host: routine compact backups beyond the newest 10 per stage (other backup names are never
touched) and legacy releases beyond the newest 5, always keeping every release a link points at or a process uses.
Dry run is the default; `--apply` deletes and should be run only after reading the dry-run list. `--keep-backups` and
`--keep-releases` change the numbers (at least 3 and 2). Test: `tools/world-launcher/deploy/retention.test.sh`.

## Measuring a handover

`deploy/swap-probe.mjs --origin http://<loopback>:<port> --base /worlds --slugs a,b --out probe.json [--posts]` GETs the
homepage and each world every 100 ms, holds one viewer socket per world, and reports refused connections, 5xx, the
longest error run, the slowest request and each socket's downtime. `--posts` adds a POST per world, which catches a
connection closed under a request. Run it through a reverse proxy with production-like transport settings to see
what a visitor would.
