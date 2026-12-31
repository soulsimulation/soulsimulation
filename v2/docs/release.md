# Releasing Engine v2

Engine v2 O18 (#2811). A release of the new system is one commit: built once on a GitHub runner, staged on the machine
by hash, moved world by world behind a canary, and rolled back by a workflow. No step needs a shell on the machine.
Today's system still ships by [docs/release.md](../../docs/release.md); what carries over from it: HEAD of a clean
tree, a dry run by default, the freeze, a rollback that refuses unless the live build is the one named, data never
rolled back, and the changelog, tag and one news item written once.

The code is [`v2/tools/ops/release/release.sh`](../tools/ops/release/release.sh); the workflows are
[`release-v2.yml`](../../.github/workflows/release-v2.yml) and [`rollback-v2.yml`](../../.github/workflows/rollback-v2.yml).
How a world's pin moves and comes back: [deploy-and-roll-back.md](runbook/deploy-and-roll-back.md) (O7); the
gateway: [gateway-upgrade.md](runbook/gateway-upgrade.md) (O16); the machine's layout: [install.md](runbook/install.md)
(O17).

## The checks a release head must pass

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

<!-- release-checks -->
- `v2-rust`: one of the ten CI legs that together run `v2/tools/ci.sh` (`.github/scripts/ci-scope.mjs` `V2_LEGS`)
- `v2-sim`: another of those legs
- `v2-worldd`: another of those legs
- `v2-worldd-long`: another of those legs (worldd's long test files, ci.sh `WORLDD_LONG`)
- `v2-worldd-slow`: another of those legs (worldd's slow test files, ci.sh `WORLDD_SLOW`)
- `v2-worldd-edit-0`: another of those legs (one of the three parts of worldd's tests/edit_served.rs)
- `v2-worldd-edit-1`: another of those legs (the second part)
- `v2-worldd-edit-2`: another of those legs (the third part)
- `v2-wasm`: another of those legs
- `v2-client`: another of those legs
- `ci-ok`: the light set of every change (build and types, bundle, smoke, affected tests)
- `scrub-guard`: no device details, secrets or personal data in the tree
- `gitleaks`: no secrets
<!-- /release-checks -->

The bundle is built before any release too (#6367): `ci`'s `release-bundle` job, under `ci-ok`, runs the release
job's own install (`tools/ops/release/prepare.sh`, the file `release-v2.yml` runs) and `release.sh bundle` without
cargo (`tools/ops/release/bundle-check.sh`: the programs and the WASM are empty stand-ins), on every change that can
move it (`ci-scope.mjs` `BUNDLE_PATHS`) and on the daily run. An import the install set lacks fails there.

## A release

```sh
gh workflow run release-v2.yml --ref main -f version=<v> -f sha=<full sha>                 # the dry run (default)
gh workflow run release-v2.yml --ref main -f version=<v> -f sha=<full sha> -f dry_run=false
```

1. **Preflight.** `sha` (default: main's HEAD, under `RELEASE_FREEZE` as today's release) is a full sha on main; the
   checks above passed at it.
2. **Build once.** At that commit: the world process (`worldd`), the gateway (`gatewayd`), the bodies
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
3. **Stage.** The bundle goes to the machine over ssh; each artifact lands at `$WORLDS_ROOT/builds/<hash>/<name>`
   (`/var/lib/souls/worlds`) only if its bytes hash to the manifest's, and `worldd schemas` must run there first (a
   binary built against a newer system library than the machine's does not start: `release.will-not-start`). The
   release's record (manifest, tools, `release.sh`) is `/var/lib/souls/releases/<sha>/`, with `world-aside` among its
   tools and, under `reseed/`, Eden's reseed, its undo, the kinds at the commit and Eden's stock with its libraries
   (`reseed/stock`: `stock.json`, `library/`; the reseed seeds with them, #4837). It prints the staged files'
   hashes against the manifest's. Last, the launcher's files go to `launcher/` in the release's record, if their bytes
   are their list's and the program starts on the machine; else it warns and goes on (#9982). No step of a release
   reads them. A dry run stops here: builds by hash are inert until a pin names one.
   - **Reseed (input `reseed`).** When this build cannot read Eden's store (`header-mismatch`), `reseed=fresh` starts
     Eden fresh on it before the move ([cutover.md](cutover.md#a-fresh-eden-on-a-new-build-0132)): `release.sh reseed
     <sha> check`, then `run`; a dry run runs only the check. A label resumes a reseed that stopped; `fresh` refuses,
     naming the label to resume, when Eden is already pinned to this build or a reseed to it is not undone. Eden is
     the canary of the move that follows. The label and the undo line reach the summary even when it stops. Its undo
     is `rollback-v2.yml -f reseed=<label> -f dry_run=false`, which takes a turn in the `release` group. Store calls
     retry a dropped connection, a stall or a 5xx with back-off (world-aside's `tried`).
   - **What a start reads (`release.sh reads`).** Read only, in a dry run too, and asked again by the move before it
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
4. **Move.** The canary world (input `canary`, default the first awake world by name) by `deploy`: rehearsal, pin,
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
   [alerts](runbook/alerts.md)), the look the same way: its files (`watch.tar`, `install.sh watch`) in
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
   **The front door** (#6558), whose file (`/etc/caddy/sites/soul-game.caddy`) no other step installs. Before the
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
   A failed deploy stops the release: worlds before it keep the new build, worlds after it the old. The one exception
   is a world other than the canary whose rehearsal failed (`NotDeployed { why: "rehearsal.…" }`) or whose log's
   records could not be counted (`deploy.records-uncounted`), so never pinned or restarted: it keeps its build, is named, and the other worlds move; the move then stops with
   `release.deploy-failed: <worlds> kept their build` before the gateway, and a rerun deploys only those. Each world's probe
   enters and retires its own unpaired operator body through K10/C3 and requires an ordinary committed action,
   so a release never drives a user's Soul
   ([deploy-and-roll-back.md](runbook/deploy-and-roll-back.md#what-a-deploy-does)). Each step is done
   once per release (`releases/<sha>/moved/`), so a second dispatch of the same commit moves nothing again.
   **The body catalogue** (`release.sh bodies`): before the deploys, each world's folder gets the page's `bodies.json`
   (the body files the bundle built, `assets/bodies/`) when it has none, or when the release's admits every body its
   own does; its deploy's restart reads it (worldd reads `bodies.json` only at start), so `wear` admits the presets.
   A fork keeps its own (its boot pins it), and so does a world whose catalogue has a body the release's lacks (a Soul
   wearing it could not start). After the page moves, each world of the launcher's cutover binding that names no
   catalogue gets `bodiesDir` `/usr/local/lib/souls/web/assets/bodies`, served at `/w/<slug>/v2/bodies/` and named in
   its page's `v2Bodies` ([cutover.md](cutover.md)); the launcher reads the binding again within a second.
   **The library entries** (`release.sh entries`, `worldd entries`): a world's kinds come from its own folder
   (`<world>/entries/`, one `<kind>.json` each), which its seed wrote once and every start reads, so before this step
   a content fix reached only a world that was reseeded. Before the move, `entries plan` lists for each world which
   entries this release's `content/kinds` (staged as `reseed/kinds`) changes, and which change is refused and why; it
   changes nothing and its output is in the summary, dry run or not. In the move, just before each world's deploy,
   `entries stage` writes that world's whole entries with the changes (each repaired against its facts as a seed
   repairs them) as `<world>/entries.next`, never touching `entries/`. The deploy rehearses the new build on a copy of
   the folder with them and swaps them in between the pin and the restart (the world's own kept as
   `entries.before`), so only the new build ever reads them, and its one restart takes them under the world's own
   header (a changed entry's new revision is paired with the one the header pins). A deploy that fails before the pin
   leaves the world's own; one rolled back by its canary puts the world's own back only when the new build wrote
   nothing under the release's (data never rolls back), and the move removes what it staged. A change the world's
   state may no longer fit is held by name for that kind alone (a `kept:` line; the world keeps its own entry, and the
   release's other changes and added kinds are staged, #7412): a state field gone that a thing of the world carries, an
   entry the world keeps may read or not everyone may see, or one of a kind with roles (the plan reads the world's
   things to tell; what a thing is given between the plan and the restart stays on it, read by nothing), a new field
   whose number things hold an older value under, one retyped, an enum value gone, an int's range narrowed, a slot
   gone, renumbered or admitting less, a role gone, another owner. A world that would not
   build, would leave a pinned revision with no definition, or keeps no header is refused by name and nothing of it is
   staged (`entries.<name>`). A plan or stage that takes longer than `ENTRIES_WITHIN_S` (300 s; it reads the whole
   world from its disk) is stopped and says `not upgraded`: the world deploys on its own entries. An entry only
   the world has is kept. An entry only the release has is added to every world (#4954), so a new Soul Action reaches
   it with the release, no reseed: `entries plan` lists each as `add <kind>`, and the world's next start defines its
   kinds in the world's history at its first tick (`kinds defined: ...`, each a `souls:kind` node naming the pin; the
   entry stays in the world's entries), as a creator's kinds are, since the header a world's log names never changes;
   its log before them replays unchanged. A kind the header pins by another revision is not one of these: it is paired
   as before or stays unmade. The library's names are every world's: a world's own entry of the same name in its own
   namespace overrides one, which is then not added. **A fork** (a world made from a template, below) has its
   `boot` and its header written once, at the fork, and they name what it was made with: each entry file by its hash, each
   kind by the hash of its definition (#6802). It takes the release's changes too (#10234), but for one, a `kept:`
   line of the plan: `entries.changed-here`, where the entry in the world is neither the one it was made with nor one a
   release put there. A change may give a kind another hash (its places' numbers and what they admit, what it may hold,
   its roles; not its sizes, points, forms, words or looks): its line then ends `; its kind gets another hash` (#12025).
   The log goes on naming the old one, which each start takes from the world's `world.kinds` (an activity, whose hash is
   its roles', by the pin that text names it by) and reads by the entry the world has, so the log before replays
   unchanged. A world whose `world.kinds` lacks it keeps its entry, `entries.pin-changed`. Where a world's rehearsal fails and such entries were staged, the move stages it again with
   `--keep-hashes`, on its own entries of these and the release's others, says so (`once more on its own entries of ...`)
   and deploys it once more. The stage first keeps each entry the world was made with in `<world>/entries.made/` and
   lists there (`changes`) the hash of what it puts in its place; a start takes a file by `boot`'s hash or by that
   list. A kind added since the fork is mended the same way once a stage has found it byte for byte a release's own; that
   stage writes the list even where it changes nothing. In any world a change of who is told what is in a thing (an entry's
   `closed`) or of who is told one of its fields has a line of the plan of its own, `who is told what is in <kind>, of the
   past as well: was ..., now ...` and `who is told the <field> of <kind>, of the past as well: ...`, and a rollback says
   the same of what it puts back: each start makes the kept history again from the world's records and tells it by the entries the world has then. No
   entry is added of a kind the fork's header already pins by some revision. Its start takes an entry its `boot` does not
   name only as such an added kind's (`served-fork-support-mismatch` otherwise, as for a changed or missing entry, a
   changed header or `boot`), and defines it at its first tick as above. A creator's own kind
   of the same name (`namespace:name`) stays the world's: the release's is not defined beside it, and the start says
   `kinds.added-clash: <kind>: the world's creator defined it`. A later `rollback-v2.yml` first
   puts back the entries the old build cannot read or start with ("A rollback" below); the release's others stay.
   **New world** (`release.sh placement`, #5047, #5051): the placement initializer forks a template of the catalogue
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
   ([restore](runbook/restore.md), step 5), and one whose support is not in the bucket needs the template it was made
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
5. **Publish.** Only when every world runs the release: one news entry in `/var/lib/souls/news.jsonl`, keyed by its
   link (`<origin>/changelog#v<version>`); the tag `v<version>` at the sha and its GitHub Release; the changelog's
   section through a pull request (`release/changelog-<version>`), as `publish.yml`. Each is skipped when already
   there, so a second dispatch adds no section, tag or entry; a tag at another commit is refused
   (`release.tag-elsewhere`). Today's `release.yml` tags the same `v<version>` line, so the preflight refuses a
   version already tagged at another commit before anything is staged: whichever workflow ships a version first owns
   its tag (0.131 is `release.yml`'s, which carries the cut-over fence; the first v2 release is 0.132 or later).
   The viewers' origin serves the entry in the feed (`/v1/feed`, today's shape) on its next read, and the page the
   release moved carries the changelog with this release's section compiled in (`/changelog`, `/changelog.md`), both
   from `v2/tools/origin/site.mjs` (O23).

## Called by release.yml

`release.yml` calls this workflow twice (`v2=true` by default) so one dispatch takes a sha through both releases
([docs/release.md](../../docs/release.md#a-patch-release-in-one-run)): `part=stage` (its **v2** job) builds and stages
under ship's own conditions, and `part=move` (**v2-move**) runs right after it, before today's ship and its eyes
start (#5829: the new page is walked against the origin, gateway and worlds it was built for): the reseed when asked,
then the move and the news entry. `release.yml`'s preflight runs the checks above first, so a
refusal stops both releases before anything moves. Called, it runs in `release.yml`'s turn on the machine (a
concurrency group of its own), always against `production`; its own tag, Release and changelog steps are skipped,
and `release.yml`'s publish makes them once, after both releases passed and Eden's page answers.

## The served client without a release

The worlds on the machine answer their client addresses from one folder, `/usr/local/lib/souls/client`, read on each
request, so a new Soul client can take its place there and no world, gateway or page restarts (K43,
[soul-repository.md](../../docs/design/soul-repository.md#4-the-soul-release)). `client-ship.yml` does it:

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

**What it leaves alone.** The chat-app connector ([runbook/mcp.md](runbook/mcp.md)) runs a copy of its own, which only a
release replaces: chat-app users keep the old client, and the last line of every run says so. A release started on a
commit from before the pin moved puts the earlier client back.

The parts: `v2/tools/ops/release/client-ship.mjs` decides on the runner and sends the file; `v2/client/served/switch.mjs
--live` switches the folder on the machine. The job has a concurrency group of its own: in `release`, a run that comes
to wait would take the place of a release already waiting.

## What a run prints

A run's log and summary are public, so a command run on the machine (`release.sh remote`) prints no world, folder, host,
address or port of it: a world is `[world]`, a path its last name, and lines about worlds that then read the same are
one line with its count. Each line as it was is in `release-log.txt` beside `placement.json` on the machine (readable
by its owner only, the last 20,000 lines).

## A rollback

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
build that reads its stream ([world-restarting.md](runbook/world-restarting.md)). `from` must be a build some staged release brought
(`rollback.from-unknown`), and `to` must be on the machine. Code rolls back; data never does. The gateway goes back by
running `gateway-upgrade` with its old build ([gateway-upgrade.md](runbook/gateway-upgrade.md)).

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
rollback ([deploy-and-roll-back.md](runbook/deploy-and-roll-back.md)), but for one case in a fork, below.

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

## Configuration

The workflows run in the GitHub environment `production`, the only choice of the input `target`. They need
`DEPLOY_SSH_KEY` and `SIM_DEPLOY_KNOWN_HOSTS` (secrets) and `SIM_DEPLOY_HOST` and `SIM_DEPLOY_USER` (variables or
secrets), as `install-v2.yml`; the machine is one O17's install made. When one has no value, the job stops before it
does anything and names it.

## Proving it without a machine

[`scratch.sh`](../tools/ops/release/scratch.sh) makes a throwaway machine in one folder (two Eden worlds seeded by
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
