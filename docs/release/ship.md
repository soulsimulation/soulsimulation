# The page's part: ship.sh

How the page and its launcher are built, checked and switched on the host, and what stays there afterwards. Nobody needs this
to start a release: [releasing](../release.md).

## ship.sh

```sh
tools/world-launcher/deploy/ship.sh --label <version> --sha <full sha> [--dry-run | --no-switch] [--no-eyes] \
  [--from <step>] [--out <dir>] [--accept-host-codes <code,...>] [--unload-still <0|1>]
```

It ships the page and launcher: exactly the commit, from a clean tree. It asks nothing: ssh runs in batch mode. Before
the release is live, any failure stops the run and says what is live. Afterwards a failed check is recorded and the
later checks still run, so the owner decides with all the evidence.

| Option | Meaning |
|---|---|
| `--label <version>` | The release, such as `0.123`. Names the output folder and the backups (`pre-r0123-production-<time>`) |
| `--sha <full sha>` | The commit to ship. It must be HEAD of a clean tree and an ancestor of `origin/main` |
| `--dry-run` | Prints every step and its commands. Nothing remote is touched and nothing is written. Exits 1 when a guard would stop a real run |
| `--no-switch` | Every step for real except the backup and the activation, checked against the build that stays live. Stage skips `install.sh` (`SIM_RELEASE_NO_INSTALL=1`), so no unit file or timer changes. Result `staged` |
| `--no-eyes` | Skips the browser steps (probe-start, probe-check, walks, poster, stall), recorded as `skipped-no-eyes`; `ship/eyes.mjs` runs them on a GPU. `SHIP_PREACTIVATE_CMD`, when set, runs right before the activation and its failure stops the run with nothing changed. `SHIP_RELEASED_CMD` runs where the probe would be told the release is done; its failure is recorded (`released-hook`) and the run goes on |
| `--from <step>` | Resumes at `snapshot`, `stage`, `backup`, `probe-start`, `healthz`, `walks`, `poster`, `stall` or `cdn-walk`, with the same `--out` and mode. Activation always follows a fresh probe, so resume it `--from probe-start`. The guards run on every resume |
| `--out <dir>` | Output folder (default `$SHIP_OUT_ROOT/<label>`). A folder that already holds a run is refused without `--from` |
| `--accept-host-codes <code,...>` | The snapshot normally needs public healthz `hostOk`. With this list it passes while `hostOk` is false only if every `hostCodes` entry is listed, such as `halted` for a release that fixes a halted world. Recorded in `snapshot.json` |
| `--unload-still <0\|1>` | Right before the activation `1` writes and `0` removes the host's `<data>/launcher-settings.json` (`install.sh unload-still`): `1` lets still worlds leave memory. The new launcher reads it at its start; the conf is not touched. A refused activation puts the file back; every later stop says what it now holds and the command that reverts it. A code rollback leaves the file as it is: turn it off with the next release's `unload_still=0`, or on the host with `install.sh unload-still production 0` and a reload of the launcher's unit |

| Step | What it does | On failure |
|---|---|---|
| preflight | Local guards: the host is set, the tree is clean, HEAD is `--sha`, the commit is on `origin/main`, Chromium and every tool are present | Refused; nothing remote ran |
| snapshot | Public healthz and read-only host metadata: stage link, config hash, registry identity, every database by name, keeper. Writes `ROLLBACK.txt` | Stops |
| stage | `release.sh production --no-activate` ([below](#releasesh)) at base `/`; verifies the manifest locally and on the host; compares the host with the snapshot | Stops |
| backup | Row-verified compact copy of every database of the launcher, `quick_check` on each, the same filenames as the snapshot | Stops |
| probe-start | Starts `release-probe.mjs` and waits until it is ready | Stops |
| activate | Checks that the backup is fresh and that nothing drifted, then runs `ship/host-activate.sh` on the host: one `activate.sh --reload` and a health check | Stops and reports the host's exit (below) |
| probe-check | Reads the probe's exit | 3 stops (the release rolled back). Anything else is recorded |
| healthz | Public healthz reports this build, every world and `hostOk`; `/pair?code=TEST` is the pairing card | Stops; the card's failure is recorded |
| walks | `ship/walk.mjs` on desktop and phone at dpr 1 and 2, then `checks.mjs walks` | Recorded |
| poster | `ship/poster.mjs`, `poster-count.py`, `checks.mjs poster` | Recorded |
| stall | `ship/stall.mjs`, `checks.mjs stall` | Recorded |
| cdn-walk | `tools/cdn/cdn-walk.mjs` on the same worlds: the live pages load mapped assets from the CDN | Recorded |

The output folder holds `STEPS.txt`, `POSTLIVE.txt` (each check after the activation and its exit), `ROLLBACK.txt`, each
step's logs and `ship-result.json`: `live`, `live-with-failures`, `stopped` or (no-switch) `staged`,
`staged-with-failures`. The exit is 0 only when every step passed. `ship.log` can name the host and stays private.

The activation's stop reports what the host's exit says, and `ship-result.json`'s detail names that exit:

| Exit | What happened | What is live |
|---|---|---|
| 80 | A guard on the host refused | The previous build; nothing changed |
| 81 | The activation or its health check failed; the rollback returned success | The previous build; confirm with healthz |
| 82 | The activation failed; the stage link is on the previous build, because `activate.sh` rolled back or never moved it | The previous build by the link; confirm with healthz |
| 90 | The activation failed and the rollback failed | Unknown; act now |
| 91 | The activation failed and the stage link is neither build; no further change | Unknown; read the link and healthz |
| other | ssh dropped or the script died; the host may have rolled back or be rolling back | Unknown; read the link and healthz |

There is no host option. The host and operator paths come from the environment or an untracked `deploy.env`:

| Variable | Default | Used for |
|---|---|---|
| `SIM_DEPLOY_HOST`, `SIM_DEPLOY_USER` | none / `root` | SSH target of the production host |
| `SHIP_PROBE_CLI` | none; required without `--no-eyes` | The folder of the creator client the probe edits with |
| `PLAYWRIGHT_BROWSERS_PATH` | none; required | Browsers folder; it must hold a Chromium |
| `SHIP_ORIGIN` | `https://soul.game` | Public origin |
| `SHIP_WALK_SLUGS` | `eden mars-college-2026 mars-college-2027` | Worlds for the walks and the cdn-walk |
| `SHIP_PROBE_PAGE`, `SHIP_POSTER_PAGE` | `/w/eden/` | Pages for the probe, and for the poster and stall |
| `SHIP_OUT_ROOT` | `.local/ship` | Parent of the output folder |
| `SHIP_PROBE_READY_S` | `600` | How long to wait for the probe to be ready |
| `SHIP_HOST_ROOT`, `SHIP_HOST_DATA`, `SHIP_HOST_CONF`, `SHIP_HOST_UNIT`, `SHIP_HOST_TMP` | `/srv/sim-worlds`, `/srv/sim-worlds-data/production`, `/etc/sim-worlds/production.conf`, the `production` instance of `sim-worlds@.service`, `/tmp` | Paths on the host. `compact-backup.sh` has its own fixed data path |

Tests: `node --test tools/world-launcher/ship-root.test.mjs` (a fake host).

## release.sh

`tools/world-launcher/deploy/release.sh`, ship.sh's stage, takes a clean checkout and:

1. **Assembles** `we-<sha12>` in `.lane/release/<build>`: `git archive HEAD` (committed files only, so no `.env`, data or
   keys), the media git does not carry (`tools/assets/pull.mjs`), `BUILD`, and the web app built at the base.
2. **Checks the build**: every asset URL is under the base; with the CDN on, the bundle carries the CDN origin and a
   `cdn-manifest-*.json`; the Eden experience pin is compiled in. Hashed assets get `.br`/`.gz` siblings.
3. **Adds the Mars web assets** from `MARS_WEB_SRC` (default `.lane/mars-web`; `tools/playtest/arena/assets-overlay.mjs
   <dir>` builds one). `/modular` is linked to the commit's own `apps/web/public-assets/modular`.
4. **Writes `RELEASE-MANIFEST.json`**: every file, symlink and mode.
5. **Uploads** to the host. A directory that already holds the same build is reused only when its manifest matches and
   verifies; a partial or different upload is refused, never overwritten. Use a new commit instead.
6. **Installs** (`install.sh`, idempotent), the launcher's Linux dependencies as the `simworlds` user, and the Chromium
   the launcher draws pictures with (`drawing-step.sh`; a failure there only warns).
7. **Activates** with `activate.sh` unless `--no-activate`. Production refuses to activate without
   `/etc/sim-worlds/production-auth.env` ([auth](../operations/auth.md)).

It never prunes local or remote releases (`tools/test-harness/release-no-delete.test.mjs`). `SIM_ASSETS_CDN_ENABLED=0` builds one release without the asset CDN;
`SIM_PREBUILT_WEB_ROOT` installs a web build made elsewhere (`prebuilt-web.mjs`) instead of running Vite; its receipt
must match the commit, the base and the flags. The other options stand in the script's head.

## Activation and handover

`activate.sh <stage> <release dir> [--restart|--reload]` runs on the host as root. It moves the stage link
`/srv/sim-worlds/<stage>` to the new release, keeping the old one as `<stage>.previous`, then either reloads or
restarts the unit:

- **Reload** (the running unit is the keeper and the release carries the same `keeper.mjs`, or `--reload`): the keeper
  starts the new launcher and hands over without closing the port. The old launcher answers what still reaches it and
  exits after its last responses.
- **Restart** (first install, a changed `keeper.mjs` without `--reload`, or `--restart`).

The worlds run in units of their own and do not restart with the page. After the handover activate.sh waits up to 60 s
for the launcher's healthz to report the new build, then requires every world in `<data>/worlds.json` to answer
`<base>/w/<slug>/v1/config` within 90 s. On any failure it moves the link back to `<stage>.previous` and reloads again;
a failed reverse reload falls back to a restart. The keeper records its pid, sha, the active build and the last
handover in `<data>/keeper.json`.

**A keeper change blocks the next release.** `--reload` keeps the old keeper running, so after a release that changes
`keeper.mjs` the next `ship.sh` refuses (`keeper source differs`, `keeper, source or active build drifted`) until a planned
`--restart` at a quiet time. A change to the unit file or to `/etc/sim-worlds/<stage>.conf` (port, data, caps) also needs
`--restart`.

**An open page over a release.** A page running the previous bundle keeps running; its next load takes the new bundle.
It reloads by itself when a stream generation's baseline names a format (its
field 1) its bundle does not list, showing "A new version of this world is out: reloading." first, at most once a
minute per format (`apps/web/src/v2-engine/stream-format.ts`). A release that raises the format ships the page that
reads it before the worlds that write it; one that only adds fields an older page ignores keeps the number.

## The eyes

The hosted runner has no GPU, so Chrome draws WebGL in SwiftShader, and the browser bars would measure the emulator, not
the release (#1438). So the probe, the walks, the poster and the stall run on a GPU, over plain HTTPS, with exactly
ship.sh's commands and `checks.mjs`'s bars. They need no ssh. The job installs Playwright's own Chromium in a per-run
directory, tries each flag set of [`ship/browser.mjs`](../../tools/world-launcher/deploy/ship/browser.mjs) `GPU_CANDIDATES`
and takes the first hardware renderer; none fails eyes. A failure, an interrupt or a crash posts `fail`, never `pass`,
and lets the probe take its edits away first. The run's artifact
`eyes-<label>` holds `gl.json`, `eyes-result.json` and the verdicts that pass the publication check. With `eyes=laptop`, start it by hand on a GPU workstation right after the
dispatch (the run's summary prints the line):

```sh
node tools/world-launcher/deploy/ship/eyes.mjs --sha <head, 40 hex> --run <run id> --label <version>
```

## The first-load mirror

A release does not copy the page's first-load files to the CDN: pages load the host's own. Where a measurement shows a
slow first visit, `tools/cdn/mirror-first-load.mjs` copies them for the live build ([cdn.md](../operations/cdn.md)).

## The changelog page

The site's public changelog page (`<base>/changelog`, currently `https://soul.game/changelog`) is `CHANGELOG.md`
rendered into the web build (`apps/web/changelog.html`, `apps/web/src/build/changelog-page.ts`). So that the page shows the
release being shipped, the ship job first compiles the shipped fragments into a copy outside the tree
(`tools/changelog/compile.mjs --out`) and the build renders that copy (`SIM_CHANGELOG_FILE`); the tree stays exactly
HEAD. Publish then writes the same section, with the same date from preflight, into the committed `CHANGELOG.md`.

## Retention

Nothing is pruned automatically. `tools/world-launcher/deploy/retention.sh --host "$SIM_DEPLOY_USER@$SIM_DEPLOY_HOST"` lists what
keep-N would delete on the host: routine compact backups beyond the newest 10 per stage (other backup names are never
touched) and legacy releases beyond the newest 5, always keeping every release a link points at or a process uses.
Dry run is the default; `--apply` deletes, only after reading the dry-run list and with the owner's yes. `--keep-backups` and
`--keep-releases` change the numbers (at least 3 and 2). Test: `tools/world-launcher/deploy/retention.test.sh`.
