# Rollback

Code rolls back; data never does. So a release writes nothing the engine before it refuses to start on: what is new is
read in one release and written in the next, or is left out by the older engine. Every night shows it (`v2-goes-back`,
[testing.md](../testing/gates.md#going-back-to-the-live-release)), and a release stands on that run. Never restore an older
database to make old code run; restoring data is a separate, deliberate operation
([which page](../operations.md#what-happened-which-page)).

## The page and launcher

```sh
gh workflow run rollback.yml --ref main -f build=<we-previous> -f from=<we-live> [-f dry_run=true]
```

A failed ship's summary prints this command. [`rollback.yml`](../../.github/workflows/rollback.yml) runs in its own
`rollback` concurrency group, so it never queues behind a release's verdict wait. It runs
[`deploy/rollback.sh`](../../tools/world-launcher/deploy/rollback.sh): the previous release's own `activate.sh production
<dir> --reload`, then public healthz on that build with every registered world. It refuses, changing nothing (exit 80),
unless the live build is `from`, the host's `production.previous` is `build`, and `releases/<build>` is staged. When the
host is already on `build` it only verifies. It never touches a backup, a database, the registry, auth or host settings,
and it deletes nothing.

A failed handover, health check or world's answer puts `<stage>.previous` back by itself. By hand, with ssh, run the
command ship.sh wrote to `ROLLBACK.txt`; do not move the stage link yourself first: activate.sh records
`<stage>.previous` only when the link still points at the old release.

<a id="a-rollback"></a>
## The engine

```sh
gh workflow run rollback-v2.yml --ref main -f to=<good build> -f from=<live build> -f worlds="<world> ..."  # the dry run (default)
gh workflow run rollback-v2.yml --ref main -f to=<good build> -f from=<live build> -f worlds="<world> ..." -f dry_run=false
```

A reseed's undo is `-f reseed=<label> -f dry_run=false`.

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
build that reads its stream ([world-restarting.md](../../v2/docs/runbook/world-restarting.md)). `from` must be a build some staged release brought
(`rollback.from-unknown`), and `to` must be on the machine. Code rolls back; data never does. The gateway goes back by
running `gateway-upgrade` with its old build ([gateway-upgrade.md](../../v2/docs/runbook/gateway-upgrade.md)).

<a id="messages-that-wait"></a>**Messages that wait (#2753).** A gateway from before messages waited for their Soul (0.208 and older) never tells the
directory that a message was given to a client that lets it go after 15 minutes, so one that is not answered stays open and
is given again each time that Soul's client connects. Leave the newer gateway in place unless the fault is its own. No
workflow takes the directory back; one from before closes every open message older than 15 minutes as `expired` at its
first read, so what owners left overnight is gone. Take it back last, and only for a fault of its own.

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
rollback ([deploy-and-roll-back.md](../../v2/docs/runbook/deploy-and-roll-back.md)), but for one case in a fork, below.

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

## Builds that must stay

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
