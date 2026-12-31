# Releasing Soul

A release takes one commit on main to soul.game: the engine (`v2/`: the worlds' `worldd`, `gatewayd`, `directoryd`
and the viewers' origin) and the page with its launcher (`tools/world-launcher`). One dispatch of `release.yml` does
both; it calls `release-v2.yml` for the engine. This page is the path that run takes, in the order its jobs run. The
text it replaced, with the old server's steps in full (`release.sh`, the handover, the gate receipt, the freeze):
[release until 0.157](history/release-until-0.157.md). The engine's own steps and the checks a release head must
pass: [v2/docs/release.md](../v2/docs/release.md). How the version lines relate: [versioning](process/versioning.md).

## Release owner

The development coordinator is the release owner. A release needs the maintainer's approval,
given for it or as a standing approval whose conditions all hold. The coordinator dispatches the approved release, reads
its summary, rolls back on failure and makes the [post-checks](#post-checks). Production deletes still need the
maintainer's explicit yes. If a permission classifier refuses a step, the coordinator reports the exact step, the
workaround it tried and the exact command for the maintainer to run; it never hands back silently. One owner holds an
active release head; lanes and the repo steward don't deploy.

## When to release

Batch releases under [#6385](https://github.com/soulsimulation/soulsimulation/issues/6385).
An urgent core fix warrants a prompt release decision with proof. At most one release a day, plus an urgent mend of a broken core path. The release's
own checks and the look on the real address are the gate; a release that breaks a core path is switched back and
fixed the same hour. What a train must show on soul.game is the list of boxes on its proof issue. See
[release cadence](process/development-coordinator.md#release).

## Current production topology

The canonical site is `https://soul.game`, built and launched at base `/`; `souls.game` redirects to it. Internal
service and data names stay `sim-*`. Every listed world runs the engine's `worldd`, behind `gatewayd` and
`directoryd`; the launcher serves the page. There is one host and no second stage.

## The release head

- **A pinned commit.** The input `sha` pins the head: a full sha on main, newer than the last release tag
  (`tools/world-launcher/deploy/ship/release-pin.mjs check`). Every job uses it while main keeps merging. Without
  it a run takes main's HEAD.
- <a id="release-freeze"></a>**No freeze.** The repository variable `RELEASE_FREEZE` is read only when the input
  `sha` is empty (a run then refuses unless main's HEAD is the commit it names). Pin the sha instead.
- **The nightly.** A release is main at a green nightly (`ci.yml`'s daily full-scope run on main, 06:23 UTC), or its
  summary says why not. `release-v2.yml`'s preflight prints the last completed full run's result, commit and age (the
  daily one, or one by hand with no PR; scheduled runs that stood down for it are skipped and counted, #8017; one
  started by hand and cancelled by hand, with nothing red in any attempt, is passed over while a newer one is going, #11358); a release reads it once, at its start, and its second part judges
  that same run's age again; a real run stops when it is not `success` or is over 36 hours old, unless `-f nightly_red_reason=<why>` is given, and
  that reason is then the first line of the summary (a dry run says what a real run would do and goes on; #6397).
- **The checks at the head.** `v2/tools/ops/release/release.sh checks` refuses a head where `ci-ok`, the seven v2
  CI legs, `scrub-guard` or `gitleaks` has not passed. The merge queue's green `ci` run at the head counts, so a
  merged fix needs no run of its own on main ([the list](../v2/docs/release.md#the-checks-a-release-head-must-pass)).
- **The client.** Worlds serve the `soulsimulation/soul` release that `v2/client/release.json` pins. To change it,
  tag the release in soul, then `node v2/client/pin.mjs pin <x.y.z>` and `node v2/client/pin.mjs check`, and merge
  the new pin; the next release bundles it ([the Soul client](../v2/client/README.md)).

### The checks a release head must pass

`release-v2.yml` refuses a head where any of these has no successful run, one line per check by name
(`refused: release.missing-check: <name> has not passed at <sha>`). The list is read from between the markers below;
change it here. The merge queue's green `ci` run at the head counts for `ci-ok` and the v2 legs (0.133 R13): a
pull request enters the queue only with `ci-ok` green at its own head, which needs every v2 leg its paths select, the
queue's run checks that the combined code compiles, and the queued commit lands on main as itself. Main's own push run
is often cancelled by the next merge and runs no leg its paths do not select, so a merged fix needs no re-run. Plainly:
the v2 legs' tests ran on each pull request's own head, not on the tree that ships; the merge queue only compiled
that tree (`cargo check`).
The check says so itself and names the legs it only counted; a full `ci` run on that commit is what runs their tests.
`scrub-guard` and `gitleaks` must still pass at the head (the queue runs them).


The bundle is built before any release too (#6367): `ci`'s `release-bundle` job, under `ci-ok`, runs the release
job's own install (`tools/ops/release/prepare.sh`, the file `release-v2.yml` runs) and `release.sh bundle` without
cargo (`tools/ops/release/bundle-check.sh`: the programs and the WASM are empty stand-ins), on every change that can
move it (`ci-scope.mjs` `BUNDLE_PATHS`) and on the daily run. An import the install set lacks fails there.

## The release workflow

```sh
gh workflow run release.yml --ref main -f version=<v> -f sha=<full sha>                    # dry run: nothing goes live
gh workflow run release.yml --ref main -f version=<v> -f sha=<full sha> -f dry_run=false   # the release
```

Add `-f reseed=fresh` when the new build cannot read Eden's store. The inputs:

| Input | Default | Meaning |
|---|---|---|
| `version` | required | The release, such as `0.158`: the changelog section, the tag `v<version>` and the news entry |
| `sha` | main's HEAD | The pinned head (above) |
| `dry_run` | true | Build, stage and check against the live build; nothing moves or goes live, nothing is published |
| `date` | today (UTC) | The changelog date; give a real ship the date of its dry run of the same head, or stage refuses |
| `v2` | true | Also release the engine (the jobs `v2` and `v2-move`); `false` releases the page alone |
| `reseed` | none | `fresh`, or a label to resume: Eden's reseed on this build before the move (`rollback-v2.yml -f reseed=<label> -f dry_run=false` undoes it) |
| `eyes` | `gpu-runner` | Where the browser checks run: the `eyes` job on a `souls-timed` GPU runner, a GPU workstation (`laptop`), or the hosted runner (`runner`, no GPU) |
| `accept_host_codes`, `unload_still` | none | Passed to ship.sh (`--accept-host-codes`, such as `halted`; `--unload-still 0\|1`) |
| `feed_only` | false | Post the feed item of a release already live and tagged, and stop (the job `feed`) |
| `eyes_only` | false | Run the walks, poster, stall, header controls and the look against the live build, and stop |
| `go_on_from` | none | The id of a red run whose page is live: check it again and publish ([below](#going-on-after-a-red-check)) |
| `look_origin` | `SIM_ORIGIN` | With `eyes_only`: the address [the look](#the-look) reads, signed out only |

`release-v2.yml` can also be dispatched alone, for the engine with no page release; it then makes its own tag,
GitHub Release and changelog (`-f target=production -f dry_run=false`; [v2/docs/release.md](../v2/docs/release.md)).

### The jobs, in the order they run

`release.yml` runs in the `release` concurrency group, one release at a time.

1. **preflight.** Main only; the inputs are sane; the tag `v<version>` does not exist; the pin or the freeze (above);
   `tools/changelog/compile.mjs --check`; with `v2`, the engine's checks at the head (main's
   copy of `v2/tools/ops/release/release.sh checks`), so a refusal stops both releases before anything moves.
2. **v2.** `release-v2.yml` with `part=stage`. Its job `preflight` checks the head again; its job `release` builds
   `worldd`, `gatewayd`, `directoryd`, the ops tools, the templates tool and the page's WASM (`replica`), prepares the
   body assets, bundles them with the pinned client (`release.sh bundle`) and stages the bundle on the machine by hash.
3. **v2-move.** `release-v2.yml` with `part=move`: its job `release` again, without the build. Eden's reseed when asked
   (its pre-check alone in a dry run); the read-only plans (the front door, first in the summary, with any of its install's own checks that would refuse, run read only,
   as a warning; the owner's mailbox,
   the kept inbox, the Eden alias, each world's library entries); then, in a real release, the move by canary (one
   world, every other world, the gateway, the directory and the viewers' origin, the connector, last the front door:
   installed (`front_door=install`, release.yml's default since the owner's yes, #6004: checked through the front door,
   the file before put back on a failed check, `unchanged` with no reload when it is already the release's), or only
   compared with `front_door=compare`; a failure only a warning;
   [v2/docs/release.md](../v2/docs/release.md)); New world on this build (every template republished and dry-run forked,
   check only in a dry run); and the news entry once every world runs the build.
   Then its job **front-check** reads the site from outside ([`v2/tools/ops/front-check.mjs`](../v2/tools/ops/front-check.mjs),
   #6339): every listed world's agent paths (`proxy/front-paths.json`), every file `soulClient.files` names and the
   skill's version, a Soul's feedback and reports, the connector's card, and the rest of its points; its output is in
   the summary. A `PROBLEM` fails that job by name and nothing moves back: the worlds stay on the release and the
   release stays published. A world the front door has no line for, reached through the launcher's relay, passes with
   a line saying so. A dry run reads `agents`, `files` and `directory` only and never fails.
4. **ship** and **eyes**, side by side, once v2-move has passed, so the new page is walked against the origin, gateway
   and worlds it was built for. **ship** (the `production` environment) pulls media, builds the Mars web overlay and
   the changelog page with this release's section, waits up to 20 minutes for
   the eyes' probe, then runs [ship.sh](#shipsh) with `--no-eyes` (and `--no-switch` in a dry run). After the
   activation and healthz the release is live; its `release` item, naming the client the worlds serve (#6352), goes
   to the site feed only once publish has tagged it (the job `feed`, #6353), and the feed serves no release item whose changelog entry the served page lacks.
   **eyes** (a `souls-timed` runner with a hardware GPU, never SwiftShader) runs `ship/eyes.mjs --gpu hardware`: the
   probe, walks, poster and stall. Before the probe, `tools/release/probe-creator.mjs` signs the look's test person in
   by ticket and pairs the client the site serves as the creator of `release-look`, the checks' own standing world; the
   probe places a barrel there about once a second across the activation, reads the world back (lost, duplicates) and
   takes them away. Edits that were not placed measure nothing (#9551): the verdict says `edits not measured`, with the
   reason, and eyes fails, as for any failed check. The two meet by commit status on the sha (`release/ship`, `release/eyes`);
   ship waits up to 45 minutes for the verdict and fails closed without a pass.
5. **eden-check**, **controls** and **look**, once ship has passed. eden-check reads `/w/eden/`: it answers and names
   the build it should. controls clicks every main header control on every moved world's page on the GPU runner, and
   fails on any console error or 4xx/5xx from the page's own origin. look is [the look](#the-look) at the real address.
6. **publish.** Real releases only, once ship, v2-move, eden-check, controls and look passed: compiles `changes/` into
   `CHANGELOG.md`, tags `v<version>` on the sha, creates the GitHub Release and opens the changelog commit as a pull
   request (`release/changelog-<version>`; the ruleset refuses a direct push to main).

The job `feed` runs after publish, and alone for `feed_only` (the retry). The feed takes one item a day (UTC): when
today's is there already, nothing is posted, and the summary says from when `feed_only` works. **Built by the release run:** the engine in `release-v2.yml`'s job
`release`, the page in `release.yml`'s job `ship` (`tools/world-launcher/deploy/release.sh`, inside ship.sh's stage).
A re-run of either builds again; the page's second build of one commit, version and date is the same bytes, so stage
reuses the folder the first one left on the host and refuses one that differs.

**A dry run** builds and stages both, runs the reseed's pre-check and the plans, stages the page with `--no-switch`
and walks the live page. It moves nothing, takes no backup and publishes nothing, so it never sees the
new page against the new origin; `tools/world-launcher/release-order.test.mjs` checks the order instead. Its browser
checks (probe, walks, poster, stall) measure the live build, and every verdict says so: "live <build>, not the
candidate <build>" (#7655), in the eyes log, `eyes-result.json`, the posted status and both jobs' summaries. A dry
run's failing check is evidence about the live build, never about the candidate.

**If ship stops after v2-move,** the engine stays moved under the page that stayed live; the summary says so, and
`rollback-v2.yml` takes it back.

### Going on after a red check

When the page is live and a browser check, the header controls, Eden's page or the look ended red, nothing is tagged
or published. A re-run of that run can't pass, since `ship` refuses a commit that is live already. Read why it was red.
If the release should stay, one command goes on (the red `ship` prints it too):

```sh
gh workflow run release.yml --ref main -f version=<v> -f go_on_from=<the red run's id> -f dry_run=false
```

It takes the commit from that run and stages and moves nothing. The walks, poster, stall, header controls, eden-check
and the look run again on the live build. Once all are green, publish and feed follow, in this run. first-day runs
after the look, as in a real ship. When a check is red again, nothing is published: give the same command with the
same run id, or roll back. Right before the tag, publish reads once more that the site still serves this build. The
changelog gets that run's day (UTC); `-f date=` changes it.

One file is main's in such a run, the look's own script (`tools/release/look.mjs`), so that a look that was red by its own
fault can be mended first. What it looks at, and what is tagged and published, stays the release's commit; the job prints
both. Main is read when the command is given: after a mend give it anew, a re-run of the older run keeps the older script.

preflight refuses, with the reason, whatever these checks can't make up for (`ship/go-on.mjs`): the site serves another
build, the engine's move or a step of ship.sh did not pass, the probe failed (it watches edits while the page switches,
so nobody can repeat it), or the tag is there already.

Don't go on when the engine was taken back since that run (`rollback-v2.yml`): no check here sees it.

## The engine's part

Engine v2 O18 (#2811). A release of the new system is one commit: built once on a GitHub runner, staged on the machine
by hash, moved world by world behind a canary, and rolled back by a workflow. No step needs a shell on the machine.
Today's system still ships by [docs/release.md](release.md); what carries over from it: HEAD of a clean
tree, a dry run by default, the freeze, a rollback that refuses unless the live build is the one named, data never
rolled back, and the changelog, tag and one news item written once.

The code is [`v2/tools/ops/release/release.sh`](../v2/tools/ops/release/release.sh); the workflows are
[`release-v2.yml`](../.github/workflows/release-v2.yml) and [`rollback-v2.yml`](../.github/workflows/rollback-v2.yml).
How a world's pin moves and comes back: [deploy-and-roll-back.md](../v2/docs/runbook/deploy-and-roll-back.md) (O7); the
gateway: [gateway-upgrade.md](../v2/docs/runbook/gateway-upgrade.md) (O16); the machine's layout: [install.md](../v2/docs/runbook/install.md)
(O17).

```sh
gh workflow run release-v2.yml --ref main -f version=<v> -f sha=<full sha>                 # the dry run (default)
gh workflow run release-v2.yml --ref main -f version=<v> -f sha=<full sha> -f dry_run=false
```

`sha` (default: main's HEAD, under `RELEASE_FREEZE` as today's release) is a full sha on main; the
checks above passed at it.


`release.yml` calls this workflow twice (`v2=true` by default) so one dispatch takes a sha through both releases
([docs/release.md](#a-patch-release-in-one-run)): `part=stage` (its **v2** job) builds and stages
under ship's own conditions, and `part=move` (**v2-move**) runs right after it, before today's ship and its eyes
start (#5829: the new page is walked against the origin, gateway and worlds it was built for): the reseed when asked,
then the move and the news entry. `release.yml`'s preflight runs the checks above first, so a
refusal stops both releases before anything moves. Called, it runs in `release.yml`'s turn on the machine (a
concurrency group of its own), always against `production`; its own tag, Release and changelog steps are skipped,
and `release.yml`'s publish makes them once, after both releases passed and Eden's page answers.

### Build once

At that commit: the world process (`worldd`), the gateway (`gatewayd`), the bodies
the page loads (`assets/bodies/`, as `page.tar`; the page itself is `release.yml`'s) and the served client (not
built here since K36b, #6094: the `soul` release that
`v2/client/release.json` names by version and hash, fetched and checked by `v2/client/pin.mjs served`: `eden.mjs`,
`skill.md`, `instructions.md`, the daemon's library and `soul-client.json` with this repository's `minVersion`, as
`client.tar`; the run needs `SOUL_READ_TOKEN` while that repository is internal), the directory
(`directoryd`), the viewers' origin (its files as the install places them, `install.sh origin`, as `origin.tar`) and
their two unit files (`souls-directory.service`, `souls-origin.service`, as `units.tar`; the unit files a release does
not lay are in it too, and the move ends with `warn: release.units-differ` naming those that differ here), with the tools that move
them (`deploy`, `gateway-upgrade`), `publish-template` and the placement scripts (`ops/`, New world below), and the
front door's files (`proxy.tar`: `frontdoor-install.sh` and what it reads from `v2/tools/ops/proxy`, #6558).
`manifest.json` names each artifact by its hash: the SHA-256 multihash (`1220` and 64 hex), as O1 names a build,
and each served file by name, version, hash and length (`served`). The bundle is the run's artifact.
The launcher (`supervisor`) and three of the unit files a release does not lay (`worldd@`, `souls-gateway@`,
`souls-agents`) go with it under `launcher/`, with a list of their own (`files.json`; #9982). `manifest.json` does
not name them. If the launcher cannot be built or bundled, the release warns (`release.launcher`) and goes on.

### Stage

The bundle goes to the machine over ssh; each artifact lands at `$WORLDS_ROOT/builds/<hash>/<name>`
(`/var/lib/souls/worlds`) only if its bytes hash to the manifest's, and `worldd schemas` must run there first (a
binary built against a newer system library than the machine's does not start: `release.will-not-start`). The
release's record (manifest, tools, `release.sh`) is `/var/lib/souls/releases/<sha>/`, with `world-aside` among its
tools and, under `reseed/`, Eden's reseed, its undo, the kinds at the commit and Eden's stock with its libraries
(`reseed/stock`: `stock.json`, `library/`; the reseed seeds with them, #4837). It prints the staged files'
hashes against the manifest's. Last, the launcher's files go to `launcher/` in the release's record, if their bytes
are their list's and the program starts on the machine; else it warns and goes on (#9982). No step of a release
reads them. A dry run stops here: builds by hash are inert until a pin names one.

### Reseed

When this build cannot read Eden's store (`header-mismatch`), `reseed=fresh` starts
Eden fresh on it before the move ([cutover.md](../v2/docs/runbook/reseed-and-binding.md#a-fresh-eden-on-a-new-build-0132)): `release.sh reseed
<sha> check`, then `run`; a dry run runs only the check. A label resumes a reseed that stopped; `fresh` refuses,
naming the label to resume, when Eden is already pinned to this build or a reseed to it is not undone. Eden is
the canary of the move that follows. The label and the undo line reach the summary even when it stops. Its undo
is `rollback-v2.yml -f reseed=<label> -f dry_run=false`, which takes a turn in the `release` group. Store calls
retry a dropped connection, a stall or a 5xx with back-off (world-aside's `tried`).

### What a start reads

`release.sh reads`. Read only, in a dry run too, and asked again by the move before it
changes anything: could every world that runs or sleeps, and the directory, start again? A world whose start cannot
read a file its settings name is down on every build, and a rehearsal, run without those settings, passes. It is
asked in a throw-away unit with the real unit's user, settings files, credentials and start line, as systemd
resolves them, drop-ins included; a unit systemd holds as broken, or whose required settings file is not there, is a
`no`. A `no` refuses `release.unreadable` and restarts nothing; one that cannot be asked is `warn: release.reads`.
`/etc/souls/reads-check.txt` on the machine says which and what, never a value. Not asked: a world that does not
run and does not sleep, one whose row is archived or that restarts in a loop (the move leaves both), and one whose
unit an operator masked and that does not run (counted: nothing starts it). A masked one that runs is a `no`. A
commit whose `release.sh` is older than the question is released without it.
**When a `no` is wrong** (the note's reason is not true of that unit) no new cut is needed: run the same release
again with `-f reads_anyway_reason="<why, one line>"` (`release.yml` or `release-v2.yml`; by hand
`RELEASE_READS_ANYWAY`). The log then says how many could not start again and the reason, as a warning, and the
release goes on. When it is right, mend the file or the unit first: that world would stay down on every build.

### The move

The canary world (input `canary`, default the first awake world by name) by `deploy`: rehearsal, pin,
restart, the canary watch, a rollback by itself on a fault; a sleeping canary is woken for it. Then every other
world, one at a time, by `deploy --leave-asleep`: a world asleep is pinned and given its entries, not started
(`MovedAsleep`, counted apart in the move's output), and runs the build at its next wake (#6586); then the gateway by
`gateway-upgrade` (never in the same step as a world's deploy: the step lock), after `mailbox apply` gave the
owner's messages their settings where missing (the mailbox key, made once; `--mailbox-key` in `directory.args`;
`--mailbox <directory> --mailbox-key` in each `gateway-<world>.env`; a rerun restarts a gateway or the directory
that had already moved when its file changed) and `inbox apply` gave each gateway without it `--inbox-dir <the
folder of its --tokens>/inbox` (words kept for an away Soul, #6535; `inbox plan` in the summary); then the page (`/usr/local/lib/souls/web`);
then the served client (`/usr/local/lib/souls/client`, which a world's address answers from, `v2/client/served/serve.mjs`);
last the directory (`souls-directory`), then the viewers' origin (`souls-origin`). For each, the release's program
(`/usr/local/lib/souls/directoryd`, the folder `/usr/local/lib/souls/origin`) and unit file go in beside the old ones
and are renamed over them (`systemctl daemon-reload` when the unit file changed), the unit is restarted once (a
blip of a second or two; the page tries again), and it must answer as healthy within 30 s: the directory `401` to
`POST /v1/account/session` without a token, the origin `200` for the first world's stream pointer
(`/w/<world>/<views/world.json stream>pointer`, or `/v1/feed` when no world has a stream). When it does not, its
previous program and unit go back, it is restarted on them, and the release stops with
`release.directory-unhealthy` or `release.origin-unhealthy`, saying what the previous one answers.
Then, on a machine whose operator installed the watcher's look (`/etc/souls/watch.env`,
[alerts](../v2/docs/runbook/alerts.md)), the look the same way: its files (`watch.tar`, `install.sh watch`) in
`/usr/local/lib/souls/watch` and `souls-watch-look.service`, which must answer `401` to `/ops/watch` without its
token, else `release.watch-unhealthy`; elsewhere the move says the look is not installed and goes on.
Then `mailbox check`: one owner's message, for a grant no Soul holds (nothing reads it; it expires unread), sent
through each world's gateway with a view token minted from the install's view key, must be accepted; any refusal
(`no-mailbox`, `not-taken`, unreachable) stops the release with `release.mailbox-unreachable`. A world whose
`worldd@` unit is disabled was stopped on purpose and the move leaves it stopped, so its gateway is not asked.
A world whose archive fence is set (`/etc/souls/placement-data/archived/<world>`: archived, or being archived,
#7498) is left as it is too, running or not: both its units test the fence before they start, so a deploy could only
fail. The move names it, checks the fence again just before each world's deploy, does not upgrade its gateway or ask
it here, and `news` does not wait for it.
A world that does not serve before the move (#7527: its socket, asked as the canary watch asks it, does not answer
within 10 s) is dead on any build: 0.164's move deployed one, and the old build did not serve it either. It is left
as it is, never deployed, its gateway not upgraded or asked here, named in the move's output, the step summary (a
warning) and `news`' output as `left as it is: not serving before the move`, and `news` announces the release
without it. A world that served before the move and fails after it still stops the release. A dead canary refuses
the move (`release.canary-not-serving`); name another.
A world asleep (#6586: its unit inactive, last exit 75) is not asked whether it serves (its socket is closed while it
sleeps): it is deployed `--leave-asleep` as above. The mailbox check after the move asks awake worlds and the
canary, asleep or not, and fails when it asked no gateway at all.
A failed deploy stops the release: worlds before it keep the new build, worlds after it the old. The one exception
is a world other than the canary whose rehearsal failed (`NotDeployed { why: "rehearsal.…" }`) or whose log's
records could not be counted (`deploy.records-uncounted`), so never pinned or restarted: it keeps its build, is named, and the other worlds move; the move then stops with
`release.deploy-failed: <worlds> kept their build` before the gateway, and a rerun deploys only those. Each world's probe
enters and retires its own unpaired operator body through K10/C3 and requires an ordinary committed action,
so a release never drives a user's Soul
([deploy-and-roll-back.md](../v2/docs/runbook/deploy-and-roll-back.md#what-a-deploy-does)). Each step is done
once per release (`releases/<sha>/moved/`), so a second dispatch of the same commit moves nothing again.

### The front door

Its file (#6558), (`/etc/caddy/sites/soul-game.caddy`) no other step installs. Before the
move, dry run or not, `release.sh front-door plan <sha>` renders the release's file from the `proxy.tar` it staged
(`frontdoor-install.sh render`) and compares it with the live one, read only: `front-door: same`, or
`front-door: differs` with the path families of `front-paths.json` the live file lacks and how many world lines
differ, and how many folders the live file serves files from that the release's does not (naming a `/mars-assets`
rule among them, #7079: the release's file leaves `/mars-assets` to the blobs folder and the launcher, both written
by the release), then the one root command that installs it. Another Caddy file that serves `/mars-assets` from a
folder no release writes is named on a line of its own: installing the front door does not change it. It never
prints a line of either file or a folder: the live one holds the
machine's port and proxy ranges, and the run's log is public. Its section leads the move's summary. Last of the
move, after the connector, `proxy.tar` goes to `/usr/local/lib/souls/proxy`, then by the input `front_door`:
`compare` (the default until the owner says otherwise) compares again and prints that command
(`sudo bash /usr/local/lib/souls/proxy/frontdoor-install.sh`); when the files differ the plan's section, first in
the move's summary, begins with it, and the run carries it as a warning;
`install` runs it, which checks first, changes nothing on a failed check and puts the file before back on a failed
check after the write (done once per release, `moved/front-door`). Its failure is `warn: release.front-door: <the
script's last line>` in the move's output and summary, never the release's stop: the worlds have moved by then, and
today's launcher relays a world's agent paths through a stale front door (#6553). When the connector's move ended
in its warning, the install (which asks the connector first) is not run, and the warning names the connector's
reason. The script's full output, which names the machine's addresses, stays on the machine
(`releases/<sha>/front-door.out`); a rerun of the move retries it. Nobody installs the front door by hand.

### The body catalogue

`release.sh bodies`: before the deploys, each world's folder gets the page's `bodies.json`
(the body files the bundle built, `assets/bodies/`) when it has none, or when the release's admits every body its
own does; its deploy's restart reads it (worldd reads `bodies.json` only at start), so `wear` admits the presets.
A fork keeps its own (its boot pins it), and so does a world whose catalogue has a body the release's lacks (a Soul
wearing it could not start). After the page moves, each world of the launcher's cutover binding that names no
catalogue gets `bodiesDir` `/usr/local/lib/souls/web/assets/bodies`, served at `/w/<slug>/v2/bodies/` and named in
its page's `v2Bodies` ([cutover.md](../v2/docs/runbook/reseed-and-binding.md)); the launcher reads the binding again within a second.

### New world

`release.sh placement` (#5047, #5051): the placement initializer forks a template of the catalogue
(`/usr/local/lib/souls/templates`) with the library's `worldd`, which must hash to `/etc/souls/placement.json`'s
`build`, and `worldd` forks only a template published on its own build. So after the move, each template there (a
folder with a `template` file: `eden-2026`, `mars-camp`) is seeded again from what it carries (facts, entries,
moves, entry point, body catalogue) by the release's `worldd`, published by its `publish-template` and dry-run
forked by its `worldd`, all in `.templates.next` beside the catalogue, never in it (the directory lists every folder
in it holding a `template` file; a dot-named one is refused, `release.placement-stray`). The repository's own
templates are made the same way, from the repository instead of the catalogue: each `worlds/templates/<name>/`
holding a `facts.json` and its `entry.json` (`pond-village`, #6606, and
`empty`, E105: open flat grass 200 m across, its entry point at the middle, no things and no bodies; `genesis.json` beside them is its source, exported with
`node v2/tools/import-eden/export/export.ts --template worlds/templates/empty/genesis.json --out
worlds/templates/empty/facts.json`) is carried in the bundle's `templates/`, seeded with the release's whole kind
library (`reseed/kinds`, content/kinds at its commit) as its entries, published and dry-run forked, and goes into
the catalogue whether or not one was there, so the New world dialog offers it (`Empty plain`, first). A kind added
to the library reaches every empty world made after the next release in its template, and one made before it by
the release's move (a fork gets added kinds, above).
`eden-2026` (#9562) and `mars-camp` (#11825) take their facts from the repository: `bundle` exports them from their
old-format genesis with their world's map, which names what each thing is (`EXPORTED` in `release.sh`; 12.7 MB and
1.9 MB, never committed), `placement` adds the release's kinds, keeps the catalogue's entry point, moves and bodies,
and prints, in a check too, what a new world starts with before and after. A release cut without a template's
`EXPORTED` line makes it again from the catalogue's facts, by then the repository's; with `.aside/<name>.own` copied
back over `templates/<name>` first, it makes the old one again, on its own build. The first of each, as the release
before it was exported made it, is kept for good in `templates/.aside/<name>.own`; `.aside/<name>` holds only the last
release's. Any other template in the catalogue is made again from its own facts and entries, as it was.
`rollback-v2.yml` leaves the templates alone, as below. **Going back to a release from before #9562** (its own
`release.sh`, 0.197 or older): first let this release's placement finish (`release.sh placement <sha> run` until it
says so), then remove the older release's mark, `releases/<its sha>/moved/placement`, or it says "already done" and changes nothing; run
its placement; and see that `souls-directory.service` answers, since that script does not start one a killed run
had stopped. None of this writes a world that exists: a world made from
a template has its own copy of it. A template whose facts the release carries is not made when neither the repository,
the catalogue nor `.aside/` has an entry point for it (`warn: release.template-entry`), and if it is in the catalogue
the whole placement waits. One made again from the catalogue's own facts has its entry point at 0, 0 when the catalogue
has no `entry.json` for it. A dry run stops there and changes nothing. A real release then renames into place, back to back: the release's `worldd` and `ops/` in the
library (the previous kept as `.worldd.prev`, `.ops.prev`), the pin (`.placement.json.prev`) and each template (the
previous under `templates/.aside/<name>`); a file is renamed over the live one, so it is never missing. Each rename is
first written to `.placement.renaming` in the library, and so is each service before it is stopped: after a run that
was killed, the next puts everything back from that list, says so, starts what that run had stopped, and does the
placement again. Until then new worlds stay paused, and a check says so with the command that ends it (`warn:
release.placement-paused`). No run ends well, "already done" too, before the directory answers.
`move`, `placement run`, `rollback` and a reseed hold `/var/lib/souls/worlds/release.lock` from first to last (`flock`,
let go when the run ends or dies): a command that works on a world asks `flock -n -s <the file> true` first (it exits
1 while a release runs) and looks for `.placement.renaming` (a run that died in the pause); a second release is
refused (`release.running`). So is any of them, a rollback too, while a `placement check` or such a command is at
work (an archive: some minutes), and a check while a release is. `fuser -v /var/lib/souls/worlds/release.lock` says
who has it. The lock ends with the run, not with a program a killed run leaves at work: after one was killed in
`move`, see that no `deploy` of it still runs (`pgrep -a deploy`) before the next.
**No template is replaced before every world can do without it** (#9562): a restore needs a world's support
([restore](../v2/docs/runbook/restore.md), step 5), and one whose support is not in the bucket needs the template it was made
from. So `ops support-ship`, carried in the bundle, puts each world's in the bucket before the first world moves and
again just before new worlds are paused, and its `--check` then asks for every world. A world made between that and
the pause is seen by the list of worlds and asked for in the pause, a minute for each call; with none made, nothing
is asked in it. If one has none that fits, or the
bucket cannot be asked, the whole placement waits (`worldd`, `ops/`, pin and templates stay together: `worldd` forks
only its own build's templates): `warn: release.placement-waits` says how many worlds and why, never which (the log is
public; `/etc/souls/support-check.txt` on the machine names them), new worlds are made as before, the release goes on,
and `release.sh placement <sha> run` does it later. The run's summary warns of it. A template in the catalogue that
cannot be made again, having no entry point, holds the placement too. A world with nothing to ship (its folder is broken) is named by
the operator, one instance a line, in `/etc/souls/support-missing`; only the worlds named there may be missing, and
one named there that is not is counted in the log and named in `support-check.txt`, so its line is taken out. A copy in the
bucket that does not fit or does not open is replaced and the old one kept: the log counts them, and
`/etc/souls/support-replaced.txt` names each and where the old one lies. A release from before this
carries no `ops` and goes on without the call. Nothing
creates meanwhile: while `.placement.renaming` stands, the host agent (`souls-host.service`, which places the
directory's creates, #6591) refuses new placement and archive requests (`host-worlds-paused`) and goes on with the
rest, writing tokens among it; the placement it is running finishes first (up to 300 s), and after the renames it
restarts once, on the new `ops/` (#9694). Whoever asks for a new world reads that new worlds are paused for some
minutes, and the same click makes the world afterwards. An agent from before that is stopped for the renames instead
(it drains on stop, up to 300 s; the release lays its unit from `units.tar` first). An operator's placement in flight
(`souls-place.service`) is waited for (`release.placement-busy` after 300 s; a host
agent systemd failed for its start limit is reset and started again with it), and the directory, which reads the catalogue (each template's name, lineage and zone) only at its
start and would take a create under the old lineage, is down from just before the renames until just after, when
that catalogue changed (a republished template has a fresh lineage). It must then answer `401` as above; if it does
not, or a rename fails, every rename goes back (`release.placement-directory-unhealthy`, `-swap`). The directory reaches this
machine's worlds only through that host agent: a machine with no `/etc/souls/host.key`, or whose agent was never
started and does not start now, is refused `release.host-agent-missing`. Any failure
before the renames (`release.template-seed`, `-publish`, `-fork`) fails the job and leaves the previous templates,
`worldd` and pin. A dry run asks the bucket too, writing nothing there, whether the run would wait for a world's
support (`warn: release.placement-waits: a run now would wait`), and names those worlds in `/etc/souls/support-ahead.txt`: a
world whose support is only not there yet is none of them, for the run ships it. Done once per release
(`moved/placement`). `rollback-v2.yml` moves worlds only: the library, the pin and the templates stay on the release,
the previous ones beside them for a hand put-back.

### Publish, for the engine alone

Only when every world runs the release: one news entry in `/var/lib/souls/news.jsonl`, keyed by its
link (`<origin>/changelog#v<version>`); the tag `v<version>` at the sha and its GitHub Release; the changelog's
section through a pull request (`release/changelog-<version>`), as `publish.yml`. Each is skipped when already
there, so a second dispatch adds no section, tag or entry; a tag at another commit is refused
(`release.tag-elsewhere`). Today's `release.yml` tags the same `v<version>` line, so the preflight refuses a
version already tagged at another commit before anything is staged: whichever workflow ships a version first owns
its tag (0.131 is `release.yml`'s, which carries the cut-over fence; the first v2 release is 0.132 or later).
The viewers' origin serves the entry in the feed (`/v1/feed`, today's shape) on its next read, and the page the
release moved carries the changelog with this release's section compiled in (`/changelog`, `/changelog.md`), both
from `v2/tools/origin/site.mjs` (O23).

### What a run prints

A run's log and summary are public, so a command run on the machine (`release.sh remote`) prints no world, folder, host,
address or port of it: a world is `[world]`, a path its last name, and lines about worlds that then read the same are
one line with its count. Each line as it was is in `release-log.txt` beside `placement.json` on the machine (readable
by its owner only, the last 20,000 lines).

## ship.sh

```sh
tools/world-launcher/deploy/ship.sh --label <version> --sha <full sha> [--dry-run | --no-switch] [--no-eyes] [--from <step>]
```

It ships the page and launcher: exactly the commit, from a clean tree, with no prompt. Its steps, in order:
**preflight** (local guards), **snapshot** (public healthz and read-only host metadata; writes `ROLLBACK.txt`),
**stage** (`release.sh production --no-activate`), **backup** (row-verified copies; not in a dry run), **probe-start**, **activate** (one `activate.sh --reload`; not in a dry run),
**probe-check**, **healthz**, **walks**, **poster**, **stall** and **cdn-walk**. With `--no-eyes` the probe, walks,
poster and stall are the eyes job's. Before the release is live any failure stops the run; after it, a failed check is
recorded and the rest still run. `ship-result.json` says `live`, `live-with-failures`, `stopped` or (no-switch)
`staged` (`staged-with-failures`). Options, environment and the activation's exit codes:
[history](history/release-until-0.157.md#shipsh). Tests: `node --test tools/world-launcher/ship-root.test.mjs`.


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

### release.sh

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
   Production refuses to activate without `/etc/sim-worlds/production-auth.env` ([auth](operations/auth.md)).

release.sh never prunes local or remote releases. Focused check: `node --test tools/test-harness/release-no-delete.test.mjs`.

| Variable | Default | Effect |
|---|---|---|
| `SIM_DEPLOY_HOST`, `SIM_DEPLOY_USER` | none / `root` | SSH target of the production host |
| `SIM_WORLDS_BASE` | `/worlds` | Production path prefix |
| `SIM_RELEASE_NO_INSTALL` | `0` | `1` stages without `install.sh` (units, timers, `daemon-reload`); dependencies are still installed. `ship.sh --no-switch` sets it |
| `SIM_ASSETS_CDN_ENABLED` | `1` | `0` builds without the asset CDN for one release; other values are refused |
| `SIM_ASSETS_CDN_ORIGIN` | `https://cdn.soul.game` | CDN origin compiled into the build |
| `VITE_EDEN_EXPERIENCE_WORLD_IDS` | the qualified Eden world id | Worlds that get the Eden experience; empty disables the check |
| `SIM_GOATCOUNTER` | site default | Visitor counter code or URL; `off` disables ([analytics](operations/analytics.md)) |
| `SIM_GOD_UPLOADS_CDN` | `1` | Route god uploads through the CDN Worker |
| `SIM_PREBUILT_WEB_ROOT` | unset | Use web builds made elsewhere (below) |
| `MARS_WEB_SRC` | `.lane/mars-web` | Mars web asset overlay |

**Prebuilt web.** With `SIM_PREBUILT_WEB_ROOT` set to a directory holding `<build>/dist` and `<build>/WEB-BUILD.json`
for both builds, release.sh installs those instead of running Vite (`prebuilt-web.mjs install`). The receipt must
match the full source SHA, build id, base path, CDN flag and origin and the Eden pin; every artifact hash is checked
before and after copying. `modal-web-build.py` produces such builds on Modal.

### Activation and handover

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

### Measuring a handover

`deploy/swap-probe.mjs --origin http://<loopback>:<port> --base /worlds --slugs a,b --out probe.json [--posts]` GETs the
homepage and each world every 100 ms, holds one viewer socket per world, and reports refused connections, 5xx, the
longest error run, the slowest request and each socket's downtime. `--posts` adds a POST per world, which catches a
connection closed under a request. Run it through a reverse proxy with production-like transport settings to see
what a visitor would.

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
[`ship/browser.mjs`](../tools/world-launcher/deploy/ship/browser.mjs) `GPU_CANDIDATES` in turn, reads its WebGL renderer,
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
([`ship/handover.mjs`](../tools/world-launcher/deploy/ship/handover.mjs)). Every description carries the run id, so a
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

## The look

The release looks at the real address itself, after every deploy and in every dry run: the job `look`
([`tools/release/look.mjs`](../tools/release/look.mjs), #7383), in headless Chromium on a `souls-timed` runner's GPU (#7960: the hosted runner's software drawing spent most of its time to Live linking shaders). Its summary is
one table, a row per step with its seconds; a failed step fails the job by name, and publish waits for it.

- **Signed out:** the home page draws (its hero and the listed worlds), the world is up (#8040: its public stream's
  pointer, written by the world itself, reaches now; the look waits up to 180 s for it, its own row and seconds, so a
  look that starts while the release restarts the worlds does not spend the draw's time on the start), a world draws
  (`/w/eden/` says Live within 120 s and its stream advances), a Soul moves on it, and Sign in's first step answers (the provider's form opens). A world whose
  Souls all stand still makes "a Soul moves" `unproved`, not failed: the first day's walk is then the check.
- **Signed in, the scripted first day:** the marked test person is signed in with a one-time sign-in token from the
  provider (Clerk's `POST /v1/sign_in_tokens`; no password, no mail). A fake agent (the client the world serves,
  `BRAIN_MODE=fake`, no model) runs `pair`; the page's own Approve on the card approves it; the Soul is seen on the
  page; it is told to walk and the page sees it move; at the end it is retired as the page's Retire does, also when a
  step failed. It needs `CLERK_SECRET_KEY` (production environment secret) and `SIM_FIRST_DAY_USER` (the test person's
  provider user id, a variable); without them the first day is `not set up`, named in the table, and does not fail.
- **Issue checks, in the same sign-in** (#7741), each under its issue number in the table and on one line below the
  verdict: the Soul's look is set from words through the served client and the page draws it changed (#7548); the Soul
  climbs Eden's ladder and the page has it on the holds (#7454); a click on God in a world the test person owns is timed
  from the click to a usable panel, as `tools/release/god-open-time.mjs` times it, against #7516's bar: the
  standing world `release-look` the test person keeps for it (`STANDING_WORLD` in `tools/release/made-worlds.mjs`, which
  no clean-up archives), never another of its worlds, and `unproved` when the test person does not own it (#8017). Each runs
  whatever the walk and the others gave (skipped only with no sign-in or no Soul in the world); a failed one is a
  warning and fails nothing: these are open issues' checks, not the release's. Together they add about 2 minutes to
  the look (at most about 8). #6535's kept words (a whisper to a stopped Soul, read in `pending` ten minutes later) is
  not one of them: its ten-minute wait and two more pairings would double the look for a check that is needed once.
- **A wrong address:** `gh workflow run release.yml --ref main -f version=<v> -f eyes_only=true -f
  look_origin=https://wrong.invalid` looks there, signed out only (a sign-in token is never sent anywhere but
  `SIM_ORIGIN`), and fails with each step named.

By hand: `node tools/release/look.mjs [--origin <url>] [--out <dir>] [--first-day ticket | --first-day
test-person:<name>]` (the first only where the key is, a job in the production environment; the second is a local
world's dev sign-in). The standing world of #8017 is made once by `gh workflow run first-day.yml --ref main -f
what=standing-world` (a production change: the coordinator's yes first).

## Post-checks

The naive-agent first day is the release's own now (#8027): a real ship runs `first-day.yml` after its look (job
`first-day`, which gates nothing), a fresh agent that knows nothing of this repository, which the look's fake agent is
not, with the test person signed in by the look's ticket. Its stills are the run's artifact and its verdict the run's
summary; look at the stills. `gh workflow run first-day.yml --ref main` runs it alone; `-f what=post-check` runs
[`tools/release/post-check.mjs`](../tools/release/post-check.mjs) (Eden, then a new world, made and archived), and
`-f what=approve -f names=<Name>,<Name>` approves those pending Soul cards for a run whose Souls are the test person's.
`-f what=retire-leftovers` retires every live Soul the test person owns, for good, through the page's own Retire
([`tools/release/retire-leftovers.mjs`](../tools/release/retire-leftovers.mjs)), and lists them: by hand only, when no
release, film or day run is using one. It then archives the check worlds (`first-day-*`, `walk-*`, `god-walk-*`,
`recovery-release-*`) the test person still holds, and asks again for each one named in `-f names=` (a world whose archive
is pending is off the account's list, and only a completed archive frees one of its five worlds); never `release-look`,
never a film's world. Each world and its answer are in the run's summary (#8195).
`-f what=film` and `-f what=rack-bay` run a shoot ([`tools/playtest/films`](../tools/playtest/films/README.md)) or the
rack-bay stage with the test person as the world's owner (#8029; worlds that stay: the coordinator's yes first).
No check signs in by hand or keeps a signed-in browser profile: the ticket's key never leaves GitHub. The naive agent
needs the repository secret `CLAUDE_CODE_OAUTH_TOKEN`; without it the walk says `not set up`. A check
leaves no world running that was not running before the release: every world holds about 1.9 GB from its start, even
empty, and on 28 Nov the five a post-check or a first-day run had made and only unlisted (walk-0148 to walk-0151,
fd-god-a) were 9.5 GB of the 19.9 GB the worlds held, until the memory limit ended a world every 35 s (#5492).

0. **Before the release**, the worlds running on the machine: `tools/release/running-worlds.mjs`, run there as root
   (`node - list` with this checkout's copy on its input), into `.local/release-<v>/worlds-before.json`.
1. **Eden:** `post-check.mjs eden` (`what: post-check`): the home page, Eden draws, stream requests 200, and no God
   Mode: the test person is not Eden's god, so the page offers none and the check records `godButton` and expects it
   false (#8206). God Mode is checked in a world the test person owns: step 2's new world and the release look's
   `release-look` (#8017).
2. **New world, God Mode for its maker:** `post-check.mjs newworld <out> walk-<run>` (`what: post-check`): made from the home page's New world (Eden village), it draws, its maker sees God Mode; then the check
   **archives the world it made**, also when a step failed, and passes only when the directory says `archived` and the
   world is off the account's list. The archive is the creator's own (`POST /v1/worlds/archive`, as God Mode's Forsake
   world sends it), carried out by the placement oneshot [`v2/tools/ops/archive-world.mjs`](../v2/tools/ops/archive-world.mjs):
   both units stopped, all data kept, restorable by an operator ([world archive](../v2/docs/runbook/world-archive.md)).
   Why archive and not one standing `release-walk` world: the step proves what a person does, making a world, from
   the button to its first frame and its maker's God Mode; a reset of a standing world would prove a different path,
   and that world would hold its 1.9 GB between releases. A leftover from an earlier check is archived with
   `post-check.mjs archive <out> <name>`.
3. **First day:** a `--site` run archives every world its account made during the run (the account's worlds before
   and after, each new one archived through the same route), also when it stops half way or is interrupted; a world
   it could not archive fails the run (`aborted`) and is named in `report.json`'s `archived`.
4. **Last, the worlds running again:** the same command into `.local/release-<v>/worlds-after.json`, then `node tools/release/running-worlds.mjs compare .local/release-<v>/worlds-before.json
   .local/release-<v>/worlds-after.json`. It fails with `release.extra-world: <name> (<instance>)` for each world
   running now that was not before; archive it (step 2's `archive`) and compare again. A world fewer (one the release
   skipped, disabled) is not a failure.

## Rollback

Code rolls back; data never does. So a release writes nothing the engine before it refuses to start on: what is new is
read in one release and written in the next, or is left out by the older engine. Every night shows it (`v2-goes-back`,
[testing.md](testing.md#going-back-to-the-live-release)), and a release stands on that run.

- **The page and launcher:** `gh workflow run rollback.yml --ref main -f build=<we-previous> -f from=<we-live>
  [-f dry_run=true]`, the command a failed ship's summary prints. It refuses, changing nothing, unless the live build
  is `from` and `build` is the previous one ([history](history/release-until-0.157.md#rollback-without-ssh)).
- **The engine:** `gh workflow run rollback-v2.yml --ref main -f to=<good build> -f from=<live build> -f
  worlds="<world> ..." -f dry_run=false`; a reseed's undo is `-f reseed=<label> -f dry_run=false`. Without
  `dry_run=false` either only looks
  ([a rollback](../v2/docs/release.md#a-rollback)).

### Rollback without ssh

```sh
gh workflow run rollback.yml --ref main -f build=<we-previous> -f from=<we-live> [-f dry_run=true]
```

[`rollback.yml`](../.github/workflows/rollback.yml) runs in the `production` environment, in its own
`rollback` concurrency group, so it never queues behind a release's verdict wait. It runs [`deploy/rollback.sh`](../tools/world-launcher/deploy/rollback.sh), which does exactly what
ship.sh's `ROLLBACK.txt` says: the previous release's own `activate.sh production <dir> --reload`, then public healthz
on that build with every registered world. It refuses, changing nothing (exit 80), unless the live build is `from`,
the host's `production.previous` is `build`, and `releases/<build>` is staged. When the host is already on `build` it
only verifies. It never touches a backup, a database, the registry, auth or host settings, and it deletes nothing.
A code rollback leaves `<data>/launcher-settings.json` as it is: builds before 0.130 ignore it, and any later 0.130+ build obeys it.

### The page by hand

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
  code run. Restoring data is a separate, deliberate operation ([disaster recovery](operations/disaster-recovery.md)).

### A rollback

```sh
gh workflow run rollback-v2.yml --ref main -f to=<good build> -f from=<live build> -f worlds="<world> ..."  # the dry run (default)
gh workflow run rollback-v2.yml --ref main -f to=<good build> -f from=<live build> -f worlds="<world> ..." -f dry_run=false
```

The dry run asks the machine whether both builds are there and which build each world is pinned to, says so for each
world, and changes nothing. It doesn't ask whether the old build can read a world: only the rollback itself does, and it
leaves a world it can't take back as it is. Its last line is the command of the real rollback, but for the worlds' names,
which the public log never shows: put in the same ones.

Each world goes back by `deploy rollback`: its pin must be `from` (`rollback.wrong-from` otherwise, changing nothing),
the old build must read every schema the new one writes (`rollback.schema-unread`) and every format it keeps
this world in (`rollback.kept-unread`: such a world is named and stays, the others go back), then the pin goes back, the
world restarts and the probe must be answered. A switch back to a build that does not read the public stream format the
new one writes is never refused for it: the rollback's output says `public view: down for a world whose stream the
new build began …` (`worldd schemas` names the formats, #9486) and goes on. Such a world has no viewers until it runs a
build that reads its stream ([world-restarting.md](../v2/docs/runbook/world-restarting.md)). `from` must be a build some staged release brought
(`rollback.from-unknown`), and `to` must be on the machine. Code rolls back; data never does. The gateway goes back by
running `gateway-upgrade` with its old build ([gateway-upgrade.md](../v2/docs/runbook/gateway-upgrade.md)).

**A run that ends with status 3 is not a failed rollback of every world.** The worlds go back one after the other, and
one that cannot does not stop the rest. The run's last lines name the worlds that did not go back whole, each by what its
pin then says:

- `rollback.stayed`: still pinned to `from`. It was refused before its pin moved and nothing of it was touched.
- `rollback.not-serving`: pinned to `to`, but the old build did not start or did not answer the probe. **It may be
  standing still.** On the machine, `world-health.sh <world>` says whether it runs and why it last ended, and `deploy
  <world> <from>` takes it forward again. The rest of the release's worlds need nothing.
- `rollback.pin-unknown`: pinned to neither, or its pin could not be read: `deploy pinned <world>`.

A world made by a build of checkpoint format 2 (`worldd schemas`) stays (`rollback.kept-unread`) for any build from before
that format; a world from before goes back. The gateway and the served client from before
cannot read such a world, so nobody can join it through them: leave those two on the new release, unless the fault is
theirs. If the new build is so broken that the world cannot run on it, it stands still until a mended build is out: no
older one can take it.

The entries the old build cannot read are put back on the way, from the world's `entries.before` or the old release's
library, within 300 s; what is put back, what is held and why is in the rollback's output, and none of it stops the
rollback ([deploy-and-roll-back.md](../v2/docs/runbook/deploy-and-roll-back.md)), but for one case in a fork, below.

A fork whose entries a release changed (#10234) keeps them on the way back to a build that starts with them (it says so
itself: `worldd entries unread` prints `entries-fit`, and `entries-fit-roles` where it also starts with entries whose roles
a release changed, #12025), but for the kinds that build cannot read, as any world. A build from
before that knows no entries of a fork but those it was made with and would not start (`served-fork-support-mismatch`): the
fork gets all of those back, from its `entries.made/`, whatever that build says or does. They are ready before it is
asked anything, so nothing it does, and no limit, can keep them back. If they cannot be made ready (a full disk, a lost
file), the rollback of that world is refused before anything is changed (`entries.made-not-ready`). The rollback names each (`put back <kind> ... (from
what the world was made with)`), and what the release had in their place is kept in `entries.made/left/`: the next release
changes them again, and knows by it what the world's things hold.

A fork that has taken the release's added kinds (#6802) does not start on a build from before #6802: once the new
build has written a record (the first tick's definitions are one), the deploy keeps the release's entries, and an
older build refuses a fork whose `entries/` holds a file its `boot` does not name (`served-fork-support-mismatch`).
Such a world goes back only with its `entries.before` put back by hand while it is stopped, and its added kinds stay
defined in its history with no entry to give them rules. A fork that has not started on the new build rolls back as
before.

### Builds that must stay

No release or rollback removes a build from the machine. A world whose build is gone does not start (`build.missing`), a
sleeping one not at its next wake. Nothing in a world's folder names its build: the pin is in the directory's record.
Whoever makes room by hand under `$WORLDS_ROOT/builds/` keeps every `<hash>` that one of these names, and removes nothing
when one of them cannot be read:

- `deploy pinned <world>`, for **every** folder in `$WORLDS_ROOT/worlds/`: awake, asleep, stopped or archived;
- an archived world's receipt (`archives/<world>` in the placement's folder): `build`, and `accepted` and `wrote`
  where it has them;
- `build` in `/etc/souls/placement.json`: what the next new world is pinned to;
- `manifest.json` of the release in place and of the one a rollback would go to, every hash in it (the gateway, the page
  and the client are kept under `builds/` too);
- a reseed's receipt in `$WORLDS_ROOT/aside/` (`old=`), as long as its undo may be wanted, and `$WORLDS_ROOT/deploys/<world>`
  for a world deployed by hand.

## The served client without a release

The worlds on the machine answer their client addresses from one folder, `/usr/local/lib/souls/client`, read on each
request, so a new Soul client can take its place there and no world, gateway or page restarts (K43,
[soul-repository.md](design/soul-repository.md#4-the-soul-release)). `client-ship.yml` does it:

```
gh workflow run client-ship.yml --ref main -f version=<x.y.z>                                  # a dry run: every check, nothing changed
gh workflow run client-ship.yml --ref main -f version=<x.y.z> -f dry_run=false
gh workflow run client-ship.yml --ref main -f version=<the one before> -f step=back -f dry_run=false
```

**What it serves.** Only the client the pin on main names (`v2/client/release.json`), taken by its hash; `version` must
be that one, and above the client served now. The folder then holds what a release of that pin would have put there:
the pin's window, and the Souls release and protocol the folder named before. The oldest client the worlds accept stays
as it is: that moves only with a Souls release.

**It stops, with nothing changed,** when the version is not the pin's; when a release, an install or a rollback runs or
waits, or anything holds `release.lock` on the machine (the job takes that lock itself, without waiting, and holds it
from its first look at the folder until its last check, so a release that starts meanwhile is refused); when the
release the worlds run has no tag `v<release>` yet, or the client's kit is not in it (such a client goes out with the
next release); and when the file, the folder's release, client, protocol or oldest accepted client is not the one
expected. Once the client is switched a world must name it, else the folder before is put back. `ship.no-answer` is the
one stop that leaves it open: the connection broke, so look at what the site serves first.

**A run the machine broke off** between the two renames (it went down in that instant) leaves no served folder: the
site names no client, and `client.previous` holds the one before. The next real run sees that, puts it back under the
same lock, says so and goes on; a dry run only says it (`ship.broken-off`). Was it a release's move that broke off, it
changes nothing (`ship.live-unknown`): that release has to be finished.

**One step back** goes to the client the last such run replaced, under the same Souls release (kept as
`client.previous`), and only while the pin lists it by the same hash. It helps homes that have not taken the later
client yet. A client never goes back by itself, so a home that has taken it keeps it: for those only a newer client
helps. The pin stays as it is, so the next Souls release serves the later client again unless the pin changes first.

**What it leaves alone.** The chat-app connector ([runbook/mcp.md](../v2/docs/runbook/mcp.md)) runs a copy of its own, which only a
release replaces: chat-app users keep the old client, and the last line of every run says so. A release started on a
commit from before the pin moved puts the earlier client back.

The parts: `v2/tools/ops/release/client-ship.mjs` decides on the runner and sends the file; `v2/client/served/switch.mjs
--live` switches the folder on the machine. The job has a concurrency group of its own: in `release`, a run that comes
to wait would take the place of a release already waiting.

## The changelog page and the proof manifest

The site's public changelog page (`<base>/changelog`, currently `https://soul.game/changelog`) is `CHANGELOG.md`
rendered into the web build (`apps/web/changelog.html`, `apps/web/src/changelog-page.ts`). So that the page shows the
release being shipped, the ship job first compiles the shipped fragments into a copy outside the tree
(`tools/changelog/compile.mjs --out`) and the build renders that copy (`SIM_CHANGELOG_FILE`); the tree stays exactly
HEAD. Publish then writes the same section, with the same date from preflight, into the committed `CHANGELOG.md`.
Beside it, the release owner writes the release proof manifest (`compile.mjs --proof-manifest release-proofs.json --range v<previous>..<sha> --version <v>`: each merged PR with a proof clip, its clip and meta links, tier and author) and attaches it to the GitHub Release (`gh release upload v<v> release-proofs.json`); it never changes the changelog.

## Retention

Nothing is pruned automatically. `tools/world-launcher/deploy/retention.sh --host "$SIM_DEPLOY_USER@$SIM_DEPLOY_HOST"` lists what
keep-N would delete on the host: routine compact backups beyond the newest 10 per stage (other backup names are never
touched) and legacy releases beyond the newest 5, always keeping every release a link points at or a process uses.
Dry run is the default; `--apply` deletes and should be run only after reading the dry-run list. `--keep-backups` and
`--keep-releases` change the numbers (at least 3 and 2). Test: `tools/world-launcher/deploy/retention.test.sh`.

## Configuration

Configuration lives in GitHub, never in the repository; preflight names whatever is missing.

| Name | Kind | Purpose |
|---|---|---|
| `SIM_DEPLOY_HOST`, `SIM_DEPLOY_USER` | variables (or secrets) | SSH target of the production host, masked in every log |
| `DEPLOY_SSH_KEY`, `SIM_DEPLOY_KNOWN_HOSTS` | `production` environment secrets | SSH key and the host's known-hosts entry |
| `CLERK_SECRET_KEY` | `production` environment secret | Mints the one-time sign-in token of the look's test person, and of the eyes' probe's creator; without it the scripted first day is `not set up` and the probe fails, its edits not measured |
| `SIM_FIRST_DAY_USER` | `production` environment variable (or secret) | The marked test person's provider user id, for [the look](#the-look)'s first day |
| `SOUL_READ_TOKEN` | secret | Reads the pinned client's release while `soulsimulation/soul` is internal |
| `MERGE_TRAIN_TOKEN` | secret | Opens the changelog pull request so `ci` runs on it |
| `SIM_ORIGIN` | optional variable | Public origin, default `https://soul.game` |

Outside the workflow, the scripts read the same variables from the environment or an untracked `deploy.env`
(copy [`deploy.env.example`](../deploy.env.example)). The run's public artifacts hold only files that pass
`tools/proof/publication.mjs`; `ship.log` can name the host and never leaves the runner.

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
the repository root (copy [`deploy.env.example`](../deploy.env.example); the environment wins). Loaders:
`tools/world-launcher/deploy/deploy-env.{sh,mjs}`.

The workflows run in the GitHub environment `production`, the only choice of the input `target`. They need
`DEPLOY_SSH_KEY` and `SIM_DEPLOY_KNOWN_HOSTS` (secrets) and `SIM_DEPLOY_HOST` and `SIM_DEPLOY_USER` (variables or
secrets), as `install-v2.yml`; the machine is one O17's install made. When one has no value, the job stops before it
does anything and names it.

## Proving it without a machine

[`scratch.sh`](../v2/tools/ops/release/scratch.sh) makes a throwaway machine in one folder (two Eden worlds seeded by
`worldd seed`, placed as `place-world.sh` places them and served by `worldd serve` from their pins, their gateways,
and a `systemctl` that plays systemd's part), and is release.sh's transport for it:

```sh
cd v2 && cargo build --release -p worldd -p gatewayd -p supervisor -p directoryd
cargo build --release -p ops --bin deploy --bin gateway-upgrade
bash tools/ops/install.sh bundle <install> target/release <page folder>  # the body files: tools/ops/release/bodies.ts
bash tools/ops/release/scratch.sh up <dir> <install> <eden facts.json> ../content/kinds
export RELEASE_SSH="bash tools/ops/release/scratch.sh ssh" RELEASE_TARGET=<dir>
bash tools/ops/release/release.sh bundle <out> <sha> <version> <bins> <page folder> client
bash tools/ops/release/release.sh remote stage <out>
bash tools/ops/release/release.sh remote move <sha>
bash tools/ops/release/scratch.sh down <dir>
```

The facts file is N1's export (`v2/tools/import-eden`). `<bins>` holds `worldd`, `gatewayd`, `directoryd`,
`deploy` and `gateway-upgrade`; `scratch.sh build <dir> <label> [plant|mute]` makes a `worldd` that runs the machine's, or one that
dies when served (`plant`), or one that never serves (`mute`).

## Known limits

- `rollback-v2.yml` has never been dispatched. The rollback and the undo it runs were run on a scratch
  machine; its look (`rollback check`) only with stand-ins.
- `install.sh apply` with an older bundle writes its own page, directoryd, origin and their units over released ones.
- The scratch machine runs no directory and no origin (`scratch.sh` sets `RELEASE_SERVICES` empty), so its move skips
  them; `release.test.mjs` proves that step with stand-ins for `systemctl` and `curl`.
