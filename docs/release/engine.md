# The engine's part

The code is [`v2/tools/ops/release/release.sh`](../../v2/tools/ops/release/release.sh), whose head lists its commands; the
workflows are [`release-v2.yml`](../../.github/workflows/release-v2.yml) and
[`rollback-v2.yml`](../../.github/workflows/rollback-v2.yml). A release is built once on a GitHub runner, staged on the
machine by hash, moved world by world behind a canary, and rolled back by a workflow. Called by `release.yml`, it runs
in that run's turn on the machine (a concurrency group of its own), always against `production`; its own tag, Release
and changelog steps are skipped, and `release.yml`'s publish makes them once.

## Build once

At the release's commit: the world process (`worldd`), the gateway (`gatewayd`), the bodies
the page loads (`assets/bodies/`, as `page.tar`; the page itself is `release.yml`'s) and the served client (not
built here since K36b, #6094: the `soul` release that
`v2/client/release.json` names by version and hash, fetched and checked by `v2/client/pin.mjs served`: `eden.mjs`,
`skill.md`, `instructions.md`, the daemon's library and `soul-client.json` with this repository's `minVersion`, as
`client.tar`; the run needs `SOUL_READ_TOKEN` while that repository is internal), the directory
(`directoryd`), the viewers' origin (its files as the install places them, `install.sh origin`, as `origin.tar`) and
their two unit files (`souls-directory.service`, `souls-origin.service`, as `units.tar`; the unit files a release does
not lay are in it too, and the move ends with `warn: release.units-differ` naming those that differ here), with the tools that move
them (`deploy`, `gateway-upgrade`), `publish-template` and the placement scripts (`ops/`, [New world](new-world.md#new-world)), and the
front door's files (`proxy.tar`: `frontdoor-install.sh` and the files of `v2/tools/ops/proxy` it reads, #6558).
`manifest.json` names each artifact by its hash: the SHA-256 multihash (`1220` and 64 hex), as O1 names a build,
and each served file by name, version, hash and length (`served`). The bundle is the run's artifact.
The launcher (`supervisor`) and three of the unit files a release does not lay (`worldd@`, `souls-gateway@`,
`souls-agents`) go with it under `launcher/`, with a list of their own (`files.json`; #9982). `manifest.json` does
not name them. If the launcher cannot be built or bundled, the release warns (`release.launcher`) and goes on.

## Stage

The bundle goes to the machine over ssh; each artifact lands at `$WORLDS_ROOT/builds/<hash>/<name>`
(`/var/lib/souls/worlds`) only if its bytes hash to the manifest's, and `worldd schemas` must run there first (a
binary built against a newer system library than the machine's does not start: `release.will-not-start`). The
release's record (manifest, tools, `release.sh`) is `/var/lib/souls/releases/<sha>/`, with `world-aside` among its
tools and, under `reseed/`, Eden's reseed, its undo, the kinds at the commit and Eden's stock with its libraries
(`reseed/stock`: `stock.json`, `library/`; the reseed seeds with them, #4837). It prints the staged files'
hashes against the manifest's. Last, the launcher's files go to `launcher/` in the release's record, if their bytes
are their list's and the program starts on the machine; else it warns and goes on (#9982). No step of a release
reads them. A dry run stops here: builds by hash are inert until a pin names one.

## Reseed

The input `reseed`. When this build cannot read Eden's store (`header-mismatch`), `reseed=fresh` starts
Eden fresh on it before the move ([reseed and binding](../../v2/docs/runbook/reseed-and-binding.md#a-fresh-world-on-a-new-build)): `release.sh reseed
<sha> check`, then `run`; a dry run runs only the check. A label resumes a reseed that stopped; `fresh` refuses,
naming the label to resume, when Eden is already pinned to this build or a reseed to it is not undone. Eden is
the canary of the move that follows. The label and the undo line reach the summary even when it stops. Its undo
is `rollback-v2.yml -f reseed=<label> -f dry_run=false`, which takes a turn in the `release` group. Store calls
retry a dropped connection, a stall or a 5xx with back-off (world-aside's `tried`).

## What a start reads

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

## The move

The canary world (input `canary`, default the first awake world by name) by `deploy`: rehearsal, pin,
restart, the canary watch, a rollback by itself on a fault; a sleeping canary is woken for it. Then every other
world, one at a time, by `deploy --leave-asleep`: a world asleep is pinned and given its entries, not started
(`MovedAsleep`, counted apart in the move's output), and runs the build at its next wake (#6586); then the gateway by
`gateway-upgrade` (never in the same step as a world's deploy: the step lock), after `mailbox apply` gave the
owner's messages their settings where missing (the mailbox key, made once; `--mailbox-key` in `directory.args`;
`--mailbox <directory> --mailbox-key` in each `gateway-<world>.env`; a rerun restarts a gateway or the directory
that had already moved when its file changed) and `inbox apply` gave each gateway without it `--inbox-dir <the
folder of its --tokens>/inbox` (words kept for an away Soul, #6535; `inbox plan` in the summary); then the page's body files (`/usr/local/lib/souls/web`);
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
[alerts](../../v2/docs/runbook/alerts.md)), the look the same way: its files (`watch.tar`, `install.sh watch`) in
`/usr/local/lib/souls/watch` and `souls-watch-look.service`, which must answer `401` to `/ops/watch` without its
token, else `release.watch-unhealthy`; elsewhere the move says the look is not installed and goes on.
Then `mailbox check`: one owner's message, for a Soul's grant that nobody holds (nothing reads it), sent
through each world's gateway with a view token minted from the install's view key, must be accepted; any refusal
(`no-mailbox`, `not-taken`, unreachable) stops the release with `release.mailbox-unreachable`. A message to a Soul waits
until it is answered (#2753), so the check closes its own at the directory, with the gateway's mailbox key; one it cannot
close stops the release by the same name. A check stopped on the way leaves one message at most, and the next check
closes it before it sends. A world whose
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
After it the chat-app connector (`souls-mcp`, [runbook/mcp.md](../../v2/docs/runbook/mcp.md)) moves as the directory does, but its
failure is only a warning (`release.mcp-unhealthy`); then the front door.
A failed deploy stops the release: worlds before it keep the new build, worlds after it the old. The one exception
is a world other than the canary whose rehearsal failed (`NotDeployed { why: "rehearsal.…" }`) or whose log's
records could not be counted (`deploy.records-uncounted`), so never pinned or restarted: it keeps its build, is named, and the other worlds move; the move then stops with
`release.deploy-failed: <worlds> kept their build` before the gateway, and a rerun deploys only those. Each world's probe
enters and retires its own unpaired operator body through K10/C3 and requires an ordinary committed action,
so a release never drives a user's Soul
([deploy-and-roll-back.md](../../v2/docs/runbook/deploy-and-roll-back.md#what-a-deploy-does)). Each step is done
once per release (`releases/<sha>/moved/`), so a second dispatch of the same commit moves nothing again.

## The front door

No other step installs its file (`/etc/caddy/sites/soul-game.caddy`, #6558). Before the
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
`compare` compares again and prints that command
(`sudo bash /usr/local/lib/souls/proxy/frontdoor-install.sh`); when the files differ the plan's section, first in
the move's summary, begins with it, and the run carries it as a warning;
`install` (`release.yml`'s default since the owner's yes, #6004) runs it, which checks first, changes nothing on a failed check and puts the file before back on a failed
check after the write (done once per release, `moved/front-door`). Its failure is `warn: release.front-door: <the
script's last line>` in the move's output and summary, never the release's stop: the worlds have moved by then, and
the launcher relays a world's agent paths through a stale front door (#6553). When the connector's move ended
in its warning, the install (which asks the connector first) is not run, and the warning names the connector's
reason. The script's full output, which names the machine's addresses, stays on the machine
(`releases/<sha>/front-door.out`); a rerun of the move retries it. Nobody installs the front door by hand.
The install also puts [`souls-game.caddy`](../../v2/tools/ops/proxy/souls-game.caddy) in place (souls.game answers 301 for
GET and HEAD, 308 for every other method; #4972), and changes nothing for souls.game while another file Caddy imports
has a site for that name.

## The body catalogue

`release.sh bodies`: before the deploys, each world's folder gets the page's `bodies.json`
(the body files the bundle built, `assets/bodies/`) when it has none, or when the release's admits every body its
own does; its deploy's restart reads it (worldd reads `bodies.json` only at start), so `wear` admits the presets.
A fork keeps its own (its boot pins it), and so does a world whose catalogue has a body the release's lacks (a Soul
wearing it could not start). After the page moves, each world of the launcher's cutover binding that names no
catalogue gets `bodiesDir` `/usr/local/lib/souls/web/assets/bodies`, served at `/w/<slug>/v2/bodies/` and named in
its page's `v2Bodies` ([the binding](../../v2/docs/runbook/reseed-and-binding.md)); the launcher reads the binding again within a second.

## The library entries

Before the move `entries plan` lists for each world which of its entries this release changes and which change is refused
and why; just before each world's deploy the changes are staged beside its own entries, and the deploy swaps them in
([a release's library entries](../../v2/docs/runbook/deploy-and-roll-back.md#a-releases-library-entries)).

## Publish, for the engine alone

When `release-v2.yml` runs alone, and only when every world runs the release: one news entry in `/var/lib/souls/news.jsonl`, keyed by its
link (`<origin>/changelog#v<version>`); the tag `v<version>` at the sha and its GitHub Release; the changelog's
section through a pull request (`release/changelog-<version>`), as `publish.yml`. Each is skipped when already
there, so a second dispatch adds no section, tag or entry; a tag at another commit is refused
(`release.tag-elsewhere`). `release.yml` tags the same `v<version>` line, so the preflight refuses a
version already tagged at another commit before anything is staged: whichever workflow ships a version first owns
its tag.
The viewers' origin serves the news entry in the feed (`/v1/feed`) on its next read.

## What a run prints

A run's log and summary are public, so a command run on the machine (`release.sh remote`) prints no world, folder, host,
address or port of it: a world is `[world]`, a path its last name, and lines about worlds that then read the same are
one line with its count. Each line as it was is in `release-log.txt` beside `placement.json` on the machine (readable
by its owner only, the last 20,000 lines).
