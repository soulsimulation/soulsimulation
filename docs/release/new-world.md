# New world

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
the release's move (a fork [gets added kinds](../../v2/docs/runbook/deploy-and-roll-back.md#a-releases-library-entries)).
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
([restore](../../v2/docs/runbook/restore.md), step 5), and one whose support is not in the bucket needs the template it was made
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
