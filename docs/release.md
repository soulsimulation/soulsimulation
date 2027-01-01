# Releasing Soul

A release takes one commit on main to soul.game: the engine (`v2/`: the worlds' `worldd`, `gatewayd`, `directoryd`
and the viewers' origin) and the page with its launcher (`tools/world-launcher`). One dispatch of `release.yml` does
both; it calls `release-v2.yml` for the engine. No step of the workflow needs a shell on the machine; a release that
changes a unit file no release lays ends with `warn: release.units-differ`, and putting that in place does
([install](../v2/docs/runbook/install.md#the-launcher-alone), then a restart of its services). This page says when, from which
commit, how to start a run and how to go on after a red check. How one world's build moves and
comes back: [deploy and roll back](../v2/docs/runbook/deploy-and-roll-back.md); the gateway's:
[gateway upgrade](../v2/docs/runbook/gateway-upgrade.md); the machine's layout: [install](../v2/docs/runbook/install.md).
How the version lines relate: [versioning](process/versioning.md).

| When | Open |
|---|---|
| a live release is broken: switch the page, the engine or a reseed back | <a id="a-rollback"></a>[Rollback](release/rollback.md) |
| you make room on the machine | [builds that must stay](release/rollback.md#builds-that-must-stay), [retention](release/ship.md#retention) |
| a job is red, or you ask what a job does and in which order | [the jobs](release/jobs.md#the-jobs-in-the-order-they-run) |
| the run says `release.missing-check` | [the checks a release head must pass](release/jobs.md#the-checks-a-release-head-must-pass) |
| it is live: what is looked at by itself, and what you look at by hand | <a id="the-look"></a>[The look](release/after.md#the-look), <a id="post-checks"></a>[Post-checks](release/after.md#post-checks); [a world for a live sitting](testing/live-sitting.md) |
| the engine's job stopped or warned | [the engine's part](release/engine.md): [what a start reads](release/engine.md#what-a-start-reads) (`release.unreadable`), [the move](release/engine.md#the-move), [the front door](release/engine.md#the-front-door), [reseed](release/engine.md#reseed), bodies, library entries |
| New world or a template fails after the move | [New world](release/new-world.md) |
| ship or eyes stopped, or you work on `ship.sh` | [ship.sh](release/ship.md), [activation and handover](release/ship.md#activation-and-handover), [the eyes](release/ship.md#the-eyes) |
| a new Soul client is to go out without a release | <a id="the-served-client-without-a-release"></a>[The served client without a release](release/client.md) |
| preflight names a missing variable or secret (also Eyes' browser) | [Configuration](release/setup.md#configuration) |
| you change `release.sh` and have no machine to try it on | [Proving it without a machine](release/setup.md#proving-it-without-a-machine) |

## Rules for every release

- A release needs the owner's approval, given for it or as a standing approval whose conditions all hold. A release is main at the moment
  it is cut. A real release run on a nightly that is not green or is over 36 hours
  old asks for its input `nightly_red_reason`: give the reason in one line and go on. It is built by the release run
  (the engine in `release-v2.yml`'s job `release`, the page in `release.yml`'s job `ship`), deployed, then looked at in a real
  browser on the real address: the world draws, a Soul moves, sign-in works, the home page is intact. If not, switch
  back and fix.
- **First day comes first.** A release is not done until the `first-day` skill passes on the real address: a fresh
  agent that knows nothing of this repository takes a new person from New Soul to a named Soul they can see and
  instruct, approved on the page. Judge by the screen, never by a client's or another agent's report.
- No freeze and no required gate receipt: a release pins a commit. How a release runs, job by job:
  [jobs](release/jobs.md).
- **When to release.** Batch changes under #6385. At most one release a day, plus an urgent mend. A broken live core path
  warrants an urgent release decision after proof. Switch back a broken release and fix it the same hour.
  [Release cadence](process/development-coordinator.md#release)

## Release owner

The development coordinator is the release owner. A release needs the maintainer's approval,
given for it or as a standing approval whose conditions all hold. The coordinator dispatches the approved release, reads
its summary, rolls back on failure and makes the [post-checks](release/after.md#post-checks). Production deletes still need the
maintainer's explicit yes. If a permission classifier refuses a step, the coordinator reports the exact step, the
workaround it tried and the exact command for the maintainer to run; it never hands back silently. One owner holds an
active release head; lanes and the repo steward don't deploy.

## When to release

Batch releases under [#6385](https://github.com/soulsimulation/soulsimulation/issues/6385).
An urgent core fix warrants a prompt release decision with proof. At most one release a day, plus an urgent mend of a broken core path. The release's
own checks and the look on the real address are the gate; a release that breaks a core path is switched back and
fixed the same hour. What a train must show on soul.game is the list of boxes on its proof issue. The conditions of the
standing approval: [release cadence](process/development-coordinator.md#release).

## Current production topology

The canonical site is `https://soul.game`, built and launched at base `/`; `souls.game` redirects to it. Internal
service and data names stay `sim-*`. Every listed world runs the engine's `worldd`, behind `gatewayd` and
`directoryd`; the launcher serves the page. There is one host and no second stage.

## The release head

- **A pinned commit.** The input `sha` pins the head: a full sha on main, newer than the last release tag
  (`tools/world-launcher/deploy/ship/release-pin.mjs check`). Every job uses it while main keeps merging. Without
  it a run takes main's HEAD.
- <a id="release-freeze"></a>**No freeze.** The repository variable `RELEASE_FREEZE` is read only when the input
  `sha` is empty (a run then refuses unless main's HEAD is the commit it names). Pin the sha instead: while the variable
  is set, the merge train merges and enqueues nothing.
- **The nightly.** A release is main at a green nightly (`ci.yml`'s daily full-scope run on main, 06:23 UTC), or its
  summary says why not. `release-v2.yml`'s preflight prints the last completed full run's result, commit and age (the
  daily one, or one by hand with no PR; scheduled runs that stood down for it are skipped and counted, #8017; one
  started by hand and cancelled by hand, with nothing red in any attempt, is passed over while a newer one is going, #11358); a release reads it once, at its start, and its second part judges
  that same run's age again; a real run stops when it is not `success` or is over 36 hours old, unless `-f nightly_red_reason=<why>` is given, and
  that reason is then the first line of the summary (a dry run says what a real run would do and goes on; #6397).
- **The checks at the head**: [what each must have passed](release/jobs.md#the-checks-a-release-head-must-pass).
- **The client.** Worlds serve the `soulsimulation/soul` release that `v2/client/release.json` pins. To change it,
  tag the release in soul, then `node v2/client/pin.mjs pin <x.y.z>` and `node v2/client/pin.mjs check`, and merge
  the new pin; the next release bundles it ([the Soul client](../v2/client/README.md)). When soul has a newer release
  than the head's pin and the pin holds no `hold`, a real run stops and names both versions; a dry run says so and goes
  on (`pin.mjs stale --release`, [versioning](process/versioning.md#keeping-the-pins-in-step)).

## The release workflow

```sh
gh workflow run release.yml --ref main -f version=<v> -f sha=<full sha>                    # dry run: nothing goes live
gh workflow run release.yml --ref main -f version=<v> -f sha=<full sha> -f dry_run=false   # the release
```

<a id="a-patch-release-in-one-run"></a>A patch is the same two commands with a version such as `0.204.1` and the sha of
the merged fix. Add `-f reseed=fresh` when the new build cannot read Eden's store. The inputs:

| Input | Default | Meaning |
|---|---|---|
| `version` | required | The release, such as `0.158`: the changelog section, the tag `v<version>` and the news entry |
| `sha` | main's HEAD | The pinned head (above) |
| `dry_run` | true | Build, stage and check against the live build; nothing moves or goes live, nothing is published |
| `date` | today (UTC) | The changelog date; give a real ship the date of its dry run of the same head, or stage refuses |
| `v2` | true | Also release the engine (the jobs `v2` and `v2-move`); `false` releases the page alone |
| `reseed` | none | `fresh`, or a label to resume: Eden's reseed on this build before the move (`rollback-v2.yml -f reseed=<label> -f dry_run=false` undoes it) |
| `nightly_red_reason` | none | Why this release goes out on a nightly that is not green or is over 36 hours old; empty, a real run stops there |
| `reads_anyway_reason` | none | Why it goes on although a world or the directory could not start again ([what a start reads](release/engine.md#what-a-start-reads)); empty, it stops there |
| `front_door` | `install` | The move installs [the front door](release/engine.md#the-front-door)'s file; `compare` only says whether the live one differs |
| `eyes` | `gpu-runner` | Where the browser checks run: the `eyes` job on a `souls-timed` GPU runner, a GPU workstation (`laptop`), or the hosted runner (`runner`, no GPU) |
| `accept_host_codes`, `unload_still` | none | Passed to ship.sh (`--accept-host-codes`, such as `halted`; `--unload-still 0\|1`) |
| `feed_only` | false | Post the feed item of a release already live and tagged, and stop (the job `feed`) |
| `eyes_only` | false | Run the walks, poster, stall, header controls and the look against the live build, and stop |
| `go_on_from` | none | The id of a red run whose page is live: check it again and publish ([below](#going-on-after-a-red-check)) |
| `look_origin` | `SIM_ORIGIN` | With `eyes_only`: the address [the look](release/after.md#the-look) reads, signed out only |

`release-v2.yml` can also be dispatched alone, for the engine with no page release; it then makes its own tag,
GitHub Release and changelog. There `front_door` is `compare` unless given, and `canary` names the first world to move:

```sh
gh workflow run release-v2.yml --ref main -f version=<v> -f sha=<full sha>                 # the dry run (default)
gh workflow run release-v2.yml --ref main -f version=<v> -f sha=<full sha> -f dry_run=false
```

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
