# What a release run does, job by job

Open this when a job of `release.yml` is red, or before you change one. How to start a run and go on after a red check:
[releasing](../release.md).

## The checks a release head must pass

They are the names in [`release-checks.txt`](../../v2/tools/ops/release/release-checks.txt), beside the script that reads
it. `release.sh checks` refuses a head where any of them has
no successful run, one line per check by name (`refused: release.missing-check: <name> has not passed at <sha>`). Both
preflights take the script and its list from the commit the workflow runs at, whatever the pinned head's tree holds.
The merge queue's green `ci` run at the head counts for `ci-ok` and the v2 legs (0.133 R13): a
pull request enters the queue only with `ci-ok` green at its own head, which needs every v2 leg its paths select, the
queue's run checks that the combined code compiles, and the queued commit lands on main as itself. Main's own push run
is often cancelled by the next merge and runs no leg its paths do not select, so a merged fix needs no re-run. Plainly:
the v2 legs' tests ran on each pull request's own head, not on the tree that ships; the merge queue only compiled
that tree (`cargo check`).
The check says so itself and names the legs it only counted; a full `ci` run on that commit is what runs their tests.
`scrub-guard` and `gitleaks` must still pass at the head (the queue runs them).

The bundle is built before any release too (#6367): `ci`'s `release-bundle` job, under `ci-ok`, runs the release
job's own install (`v2/tools/ops/release/prepare.sh`, the file `release-v2.yml` runs) and `release.sh bundle` without
cargo (`v2/tools/ops/release/bundle-check.sh`: the programs and the WASM are empty stand-ins), on every change that can
move it (`ci-scope.mjs` `BUNDLE_PATHS`) and on the daily run. An import the install set lacks fails there.

## The jobs, in the order they run

`release.yml` runs in the `release` concurrency group, one release at a time.

1. **preflight.** Main only; the inputs are sane; the tag `v<version>` does not exist; the pin or [the freeze](../release.md#release-freeze);
   `tools/changelog/compile.mjs --check`; with `v2`, the engine's checks at the head, so a refusal stops both releases
   before anything moves.
2. **v2.** `release-v2.yml` with `part=stage`. Its job `preflight` reads the nightly and the client's pin and checks the
   head again; its job `release` [builds](engine.md#build-once) the engine once and [stages](engine.md#stage) it on the machine by hash; its job
   `kit` builds the world kit for the commit (`kit.yml`) and, in a real release, publishes it.
3. **v2-move.** `release-v2.yml` with `part=move`: its job `release` again, without the build. Eden's reseed when asked
   (its pre-check alone in a dry run); the read-only plans (the front door, first in the summary, with any of its install's own checks that would refuse, run read only,
   as a warning; the owner's mailbox,
   the kept inbox, the Eden alias, each world's library entries); then, in a real release, [the move](engine.md#the-move) by canary (one
   world, every other world, the gateway, the page's body files, the served client, the directory, the viewers' origin
   and the connector, last the front door); [New world](new-world.md#new-world) on this build (every template republished and dry-run forked,
   check only in a dry run); and the news entry once every world runs the build.
   Then its job **front-check** reads the site from outside ([`v2/tools/ops/front-check.mjs`](../../v2/tools/ops/front-check.mjs),
   #6339): every listed world's agent paths (`proxy/front-paths.json`), every file `soulClient.files` names and the
   skill's version, a Soul's feedback and reports, the connector's card, and the rest of its points; its output is in
   the summary. A `PROBLEM` fails that job by name and nothing moves back: the worlds stay on the release and the
   release stays published. A world the front door has no line for, reached through the launcher's relay, passes with
   a line saying so. A dry run reads `agents`, `files` and `directory` only and never fails.
4. **ship** and **eyes**, side by side, once v2-move has passed, so the new page is walked against the origin, gateway
   and worlds it was built for; nothing in the run moves an engine after that, so no page moves under the checks. **ship** (the `production` environment) pulls media, builds the Mars web overlay and
   the changelog page with this release's section, waits up to 20 minutes for
   the eyes' probe, then runs [ship.sh](ship.md#shipsh) with `--no-eyes` (and `--no-switch` in a dry run).
   **eyes** (a `souls-timed` runner with a hardware GPU, never SwiftShader) runs `ship/eyes.mjs --gpu hardware`: the
   probe, walks, poster and stall. Before the probe, `tools/release/probe-creator.mjs` signs the look's test person in
   by ticket and pairs the client the site serves as the creator of `release-look`, the checks' own standing world; the
   probe places a barrel there about once a second across the activation, reads the world back (lost, duplicates) and
   takes them away. A release never edits a person's world. Edits that were not placed measure nothing (#9551): the verdict says `edits not measured`, with the
   reason, and eyes fails, as for any failed check. The two meet by commit status on the sha (`release/ship`,
   `release/eyes`; the words in the head of [`ship/handover.mjs`](../../tools/world-launcher/deploy/ship/handover.mjs));
   nothing goes live unless the probe said `ready` within the last 3 minutes, and ship waits up to 45 minutes for the
   verdict and fails closed without a pass. When ship stopped for "no eyes", cancel that run before the next
   dispatch: an eyes job still waiting for its runner holds the `release` group.
5. **eden-check**, **controls** and **look**, once ship has passed. eden-check reads `/w/eden/`: it answers and names
   the build it should. controls clicks every main header control on every moved world's page on the GPU runner, and
   fails on any console error or 4xx/5xx from the page's own origin. look is [the look](after.md#the-look) at the real address.
6. **first-day**, in a real release, after the look ([post-checks](after.md#post-checks)); it gates no other job.
7. **publish.** Real releases only, once ship, v2-move, eyes, eden-check, controls and look passed: compiles `changes/` into
   `CHANGELOG.md` (the fragments the released commit holds; later ones wait), tags `v<version>` on the sha, creates the
   GitHub Release and opens the changelog commit as a pull
   request (`release/changelog-<version>`; the ruleset refuses a direct push to main). It needs a review and `merge:ready`.
8. **feed**, after publish, and alone for `feed_only` (the retry): the release's item in the site's feed, naming the
   client the worlds serve (#6352, #6353). The feed takes one item a day (UTC): when
   today's is there already, nothing is posted, and the summary says from when `feed_only` works. It serves no
   release item whose changelog entry the served page lacks.

**Built by the release run:** the engine in `release-v2.yml`'s job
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
`rollback-v2.yml` takes it back. Between the move and the activation the live page reads the new origin, so the origin
keeps answering what the page before it reads.
