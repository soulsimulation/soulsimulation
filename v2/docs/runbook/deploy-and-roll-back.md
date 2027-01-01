# Deploy and roll back one world

Engine v2 O7 (#2804). A new build reaches one world at a time, by that world's pin, and a bad one is taken back by
the machine, not a person. The code is `v2/crates/supervisor/src/deploy.rs`; the command is `deploy`
(`v2/tools/ops/src/deploy.rs`). How a world runs and restarts: [world-restarting.md](world-restarting.md).

## What a deploy does

1. **Rehearse on a scratch copy.** The world's folder (`$WORLDS_ROOT/worlds/<world>/`) is read, never written: its
   `world.json`, `facts.json`, `header` and the support its backup keeps (`SUPPORT` in
   `v2/crates/directoryd/src/backup.rs`: `boot`, `entries/`, `world.kinds` and the rest, those it has), and all but the
   last `--records` records of its `log` (the first it has, always), are copied to `$WORLDS_ROOT/rehearsals/<build>/`,
   with the checkpoints the copied log reaches, so the copy starts as the world would: from its newest checkpoint and
   the log after it. A compacted log is read and copied from its cut. Such a world, and one made through New world (a
   fork of a template), starts only from a checkpoint: when it keeps none that early, its copy reaches the oldest its log
   still reaches. Nothing is copied when the disk has no room for the copy and 1 GiB beside it (`rehearsal.no-room`).
   The copy of a build that passes is removed. A refused one's stays until that build is rehearsed again, in a release on
   the next world, so the refusal ends with the last three lines the build said there (`the copy said: ...`); a
   release's public log leaves them out, and `release-log.txt` on the machine has them. The new build is started
   on that copy as the launcher starts it, `worldd serve --dir <scratch> --socket <scratch>/gateway.sock`, with
   `WORLDD_REHEARSAL=1` (its output goes to `<scratch>/worldd.err`) and otherwise only `PATH`, `HOME`, `TMPDIR`,
   `LANG`, `LC_ALL`, `TZ`, `RUST_LOG` and `RUST_BACKTRACE` from the deploy's environment: no store, backup, socket,
   pin or service-manager settings reach it, so it never claims the live world or writes its archive, whatever build
   it is. It must serve within the world's start bound
   (below). It is then fed the intents the last records took (I4's answered rows), one tick's group at a time, and must give every
   one a named end, then answer the probe (below). The copy first catches its clock up from where its copied log
   ends to now, which on a quiet world can be hours of ticks, so the first group's answers have the start bound;
   each later group's have four times the probe's. A group is fed only once the one before it has had its own
   answers or its wait has passed: an answer that comes late still counts, but never for a later group (0.177: a
   dance's late end let a push-up be fed before the light it should follow had ended, so the push-up never ended). The
   last group waits for every answer still owed, four times the probe's plus the 10 s a world keeps an act open before
   it ends it `act.timed-out` (a creator's edit, undo or redo 8 s, inside its client's 10 s wait; a move can run
   longer: its deadline is its route's time), within the start bound (0.147.0: Eden's window ended on a god's edit that took about
   7 s to check). There an act the copy has accepted has as long as the copy says it has left, and a tick's wait on top,
   within the start bound (a sit in a copy of Eden had not ended after 18 s); one never answered gets
   no more time. One accepted that by the copy's word lasts past the start bound (a Soul's ten minutes of song) can end in
   no rehearsal: once the wait is over it is named as still going, and the world is not refused for it (#11995). An intent left with no end is named in the refusal: its Soul, verb, target and sequence, the copy's
   last answer for it and the world's. Invariants, not hashes: two builds fed the same intents need not
   write the same bytes. A failed rehearsal leaves the pin where it was. When the release staged library entries for
   the world (`<world>/entries.next`, `worldd entries stage`, [release.md](../../../docs/release.md)), the copy gets those
   instead of `entries/`, and after the pin they are swapped in just before the restart, in one step, so a deploy killed
   there leaves the world one whole set (the world's own kept as `entries.before`); a canary rollback puts the world's
   own back whole only when the new build wrote no record, and otherwise only the kinds the old build cannot read (below). While they change places `<world>/entries.swapping` says which set
   goes out and to what name. A deploy killed there leaves that note, and the next stage or deploy finishes the renaming
   by it: the world's own are `entries.before` again, never taken for the release's or removed. Where the folders do not
   hold what the note says, both refuse `entries.swap-unsettled` and move nothing: look at `entries`, `entries.next` and
   `entries.before`, put them right, and remove the note.
2. **Canary.** The pin in the world's directory record is set to the new build (one conditional write, W8) and the
   world is restarted (`systemctl restart --no-block worldd@<world>`). It must serve its socket within the world's start bound
   (a real world loads its facts and replays its log): `start_within_s` from `world-limits.json`, which the install
   writes into the world's `limits.conf` as `WORLD_START_WITHIN_S` (Eden 600 s), else 120 s, room for a start whose
   store is slow (R17). A world that hangs fails at that bound as `canary.not-serving`; one whose process ends while
   the canary waits (systemd's `NRestarts` rises) fails at once as `canary.exited`. It must then
   answer the probe within 2 s, every 0.5 s, for `--window-s` (default 60). The first miss is the fault, by name:
   `canary.not-serving` (it does not start, or dies), `canary.exited`, `canary.unanswered` (its clock does not tick),
   `canary.refused: <reason>` (it refuses the probe).
3. **Roll back on a fault, by itself.** Code rolls back, data never. If the new build wrote any record (the timeline
   says how many the log gained; a log that cannot be counted, or holds fewer than before, is taken as written to), the
   old build must read every schema the new one writes and every format it keeps a world in: its checkpoint's, that
   one's seed's (`carry`), its log's and its cut file's (each build prints them: `worldd schemas`; 0.197 and before
   print no such format and read the first of each). Checkpoint format 2, a ground in blocks, is asked of the world's own
   header and of its step (`tiles.step`): a world made before there were blocks holds none, whatever build it ran on
   since, and goes back, until its operator has turned it to blocks ([below](#a-worlds-tiles-in-blocks)). A world that
   was turned goes back only to a build that says `kept-reads turned 1`: the first builds with blocks know those made so
   and not those turned since. The same holds for stream format 4, a large ground in files, which only a world kept in blocks writes. Else the
   rollback is refused `rollback.schema-unread` or `rollback.kept-unread` and the world keeps running the new build: a
   person decides then. Otherwise the pin goes back, the world restarts, and the deploy ends when the old build answers
   the probe.

**A rollback puts back the entries the old build cannot read** (#9512). A build from before a release leaves out
every entry with a section it does not know (its start says `worldd: entry <kind> is left out of the kinds acts read
their fields from: entry-section-not-read: <section>`), so with the release's entries nothing of those kinds works on
it. Before the pin moves, the build being left (it reads both sets) runs `worldd entries back`:

1. The old build is asked which kinds it leaves out, on a scratch copy of the world
   (`$WORLDS_ROOT/rehearsals/<old build>b/`): by `worldd entries unread` where it has that command, else it is started
   there as a rehearsal starts it and its start names them. None: nothing more is done.
2. Only those kinds are taken back, each to an entry known to be what the old build served. A deploy that swaps a
   release's entries in writes beside the set it keeps which build served it (`entries.before.served`: the build
   served, the build that replaced it, the set's digest). `entries.before` is used only when that names the build the
   world goes back to: the set is whatever the last swap replaced, and after a release that brought the world no
   entries it is older than that build. Otherwise (no record: a set kept by an older deploy, a world made since) the
   entry comes from the library of the release that brought the old build (`deploy rollback --kinds`, which
   `release.sh rollback` passes while that release is still staged), and a kind whose entry there is the world's
   stays. A kind the old build names nothing of goes back too where its entry, by the same source, differs and lacks
   a key the world's entry has: an old build passes over a key it has no reader for without a word. Every other
   entry stays the release's.
3. The world's state must fit the earlier entry, by the rules an upgrade holds a change by, the other way round, and
   by the same names (`entries.state-removed`, `entries.slot-removed`, `entries.role-removed`, ...). A kind the old
   build reads as it is keeps the release's entry too while the world uses what only that entry has: a link of a type
   the earlier entry lacks (`entries.link-removed`), or a thing in a slot that only the release's forms take things
   out of (`entries.slot-unopened`). A kind the old build leaves out goes back all the same, since nothing of it could
   be used otherwise, and the timeline says `unserved: entries.<name>: <world>: <kind>: ...` for each such use. The
   world runs on while this is read: what a Soul does between then and the restart is not seen. The old build is then asked once more on the scratch copy with the mix.
   A world made from a template, where a release changed entries it was made with (#10234), needs those on a build from
   before that: it starts with no other. So they are made ready as `entries.back` before the old build is asked anything,
   and go in however the asking ends, late or not at all; nothing holds these, and only the other kinds wait for the old
   build. One that says it starts with the release's (`entries-fit`, from `worldd entries unread`; where a
   release changed an entry's roles also `entries-fit-roles`, #12025) is given them: the
   set that was ready goes again, and this world is as any other. Nothing is put back in such a world that its start
   would refuse: a kind with no such entry is `entries.no-earlier`.
4. After the pin and before the restart the mix takes the name `entries.before` and is swapped in, in one step
   (`entries.swapping`, as a deploy's swap): `entries/` is the release's set or the mix, whole, at every moment. The
   release's set is kept as `entries.next`. A sleeper gets its pin and its entries and stays asleep.

**A rollback killed after its pin is finished by running it again.** Before the pin moves the world's folder gets
`entries.rollback` (`<from> <to>`, what is ready for the entries and that set's digest); it goes once the world is
restarted. Only the set with that digest is ever swapped in by it, so a note that outlives its rollback moves nothing. The same
`deploy rollback <world> <to> --from <from>` then finds the world pinned to `<to>` already, swaps in what was ready
and restarts it. With another `--from`, or with no such note, it is refused `rollback.wrong-from` as before.

The timeline says `entries: <world>: put back <kind> <release's>..<earlier> (from ...)` for each kind put back and
`kept: entries.<name>: <world>: <kind>: <why>` for each that is held. **A kind held keeps the release's entry, and an
old build that leaves it out goes on doing so**: nothing of that kind can be used until the world is on a build that
reads it, or its entry is put right by hand with the world stopped (from the old release's `content/kinds`: after a put-back the
world's own set from before the release is gone, replaced by the mix). `entries.no-earlier` is a kind with no earlier entry anywhere
(one the release added), with the number of its things. A slot or role that only the release's entry has holds the
kind whether or not anything is in it.

**One thing stops a rollback before its pin: `rollback refused: entries.made-not-ready: <why>`.** A world made from a
template, where a release changed entries it was made with (#10234), whose way back could not be made ready (the disk is
full, a file of its `entries.made/` is missing or damaged, an earlier swap could not be settled), would not start on an old
build that does not say it starts with the release's. Nothing is changed and the world stays on the build it has, asleep
or awake. Mend what `<why>` names (free the disk; bring a missing file of `entries.made/` back from the world's newest
backup), then run the same rollback again.

Nothing else here stops one. If the check fails, the build being left is from before #9512, or it is not done within
its limit (`--entries-within-s`, 300 s), the timeline says `entries: not put back: <why>` and the code goes back as
before, with the entries the world has; where a set was ready by then (above), `entries: <why>: the set it had ready by
then goes in`. A deploy that rolls itself back after the new build wrote a record does the
same; one whose new build wrote nothing puts the world's own set back whole, as does a rollback of a world never
started on the release's set.

**A sleeping world is moved asleep** (#6586). With `--leave-asleep`, which a release passes for every world but its
canary, a world whose unit is inactive with last exit 75 ([sleep-and-wake.md](sleep-and-wake.md)) is rehearsed, pinned
and given the release's entries as any world, then neither restarted nor watched: the deploy ends `MovedAsleep` and
its next wake runs the new build. Whether it sleeps is asked after the pin and the swap, so a world an alarm started
meanwhile is restarted and watched as any awake one. A build a sleeper cannot start on shows at its next wake as a
failed start (the restart record and the watcher tell it); the canary and every awake world started on the same build.
The canary (the world `release.sh move` is given, else the first awake world) is restarted and watched asleep or not,
the checks after the move ask awake worlds, and `deploy rollback --leave-asleep` pins a sleeper back and starts nothing.

**The probe** owns one temporary operator body, separate from every user's Soul (O18d, #3575). Its unpaired
identity enters through ordinary C3/K10 `life:join`, then sends ordinary `eden:describe` to its own body. A sample
passes only with the exact actor and sequence, a successful receipt with an intent id and nonempty committed entry
references. A root-hash response alone, or a candidate refusing acts, fails. The ordinary admission, ownership and
geometry checks still apply. The operator is not paired or added to the user directory.

Every watch ends by retiring its body with ordinary `life:leave`, including failure and rollback. Before sending,
`deploy` atomically syncs its owned actor, monotonic sequence and pending phase to
`$WORLDS_ROOT/deploys/<world>.probe`; it clears that receipt only after verified retirement. A stable sibling
`<world>.probe.lock` prevents concurrent deployments from sharing the actor. If the operator process is interrupted,
the next watch recovers the same pending identity, confirms any uncertain birth through an idempotent join, and
retires it before starting a new sample. An unavailable or refusing candidate leaves the receipt named
`canary.probe-pending` until the rolled-back healthy endpoint can retire it. Do not delete a pending receipt to
silence that failure. Scratch rehearsal uses its own operator receipt and body on the copied world. That body lives
only in the scratch copy, so a scratch receipt left by a failed rehearsal whose copy is no longer served is dropped with
the copy, `rehearsal.probe-dropped` in the deploy's record, and the build rehearses fresh; a copy still served retires
its body first, as any watch does.

Agents' sockets are the gateway's (I1): they stay open through every restart, intents sent while the world is away
are answered `world.restarting`, and those the world had not answered are sent again when it is back. Every act the
bad build answered is in the log, which the old build reads on its start.

## A release's library entries

`release.sh entries`, `worldd entries`: a world's kinds come from its own folder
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
namespace overrides one, which is then not added. **A fork** (a world made from a template) has its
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
puts back the entries the old build cannot read or start with ([the engine's rollback](../../../docs/release/rollback.md#the-engine)); the release's others stay.

## A world's tiles in blocks

A world made before there were blocks keeps its ground in one piece, and every land edit writes all of it. One edit may write at most
16 MiB, so on such a world the ground stops growing there: `edit.too-large`. A world made since keeps its ground in blocks,
and an edit writes only the pieces it changes. No start changes a world from the one to the other (#10197). An operator
does it for one world, on the machine, with the installed `deploy` program:

- `deploy tiles <world>`: how it stands; changes nothing.
- `deploy tiles <world> --into-blocks`: turns it.
- `deploy tiles <world> --into-one-piece`: turns it back.
- `deploy tiles <world> --remove-copy`: takes away the copy the first turn left.

What to know before:

- **What it does.** The build the world is pinned to does it, so a build that can goes in first
  (`tiles.build-cannot`). It turns a scratch copy beside the running world, at the lowest priority and within the
  world's own memory limit; what it took is said. That is the copy's own figure, not what the world's start will hold: a
  world with 8.4 MB of ground took up to 475 MB there, and the process that served it held 1.4 to 1.6 GiB at most of the
  2 GiB a world has, before the turn too. So look at what the world holds now, and give it room first where that is
  close. Only then is the world asked and restarted once. That start tries the
  new form in memory, reads it back and compares every thing and every tile, and its first tick writes one record: field
  168 of the world's root. A checkpoint in the new form follows at once. The world is away for one restart and the compare
  on top; its last line says for how many seconds. Do it before land is laid that needs it, never while an edit is under
  way: like any restart it ends what could be undone.
- **What stays.** The world's id, address, Souls, things and every height, its log and its public history. The command
  compares them; nothing is moved or made anew.
- **Creators need a client that reads blocks**, one after 0.6.37: an older one is told `land.no-ground` when it shapes or
  lays land, until its owner runs `upgrade`. Souls on an older client go on as before.
- **Pages.** A world on at most 49 squares of 256 m gives its pages the stream it gave before, and one left open goes on.
  A larger one gives its ground in files of their own from the turn on: the client the world serves must be one after
  0.6.37, whose library every page reads it with, and whoever has the page open loads it again once after the turn, or
  sees no change of the land from then on.
- **When it goes wrong.** Before the record is written nothing of the world has changed: it serves as it was, and `deploy
  tiles <world>`, `tiles.step` in its folder and `health.json` (`tiles`) say why. A start killed on the way leaves the
  old world, or the turned one if the record was written; it is never tried again by itself, so ask again. If the record
  was written, the next start says `turned` once a checkpoint of the world so is on the disk, and `turning` until then: a
  world that stays there has a disk that takes no checkpoint, and no rollback is allowed before it is put right.
- **A machine that restarts after the ask**, or a `deploy tiles` that is ended there, leaves the ask in the world's folder,
  and the world's next start carries it out with nobody watching: no canary, and no second start without the ask if this
  one is slow. That start tries and compares as any other, and one that is cut off is not tried again. To see how it went:
  `deploy tiles <world>` says how the world stands, as do `tiles.step` and `health.json` (`tiles`); the start's own lines
  in the world's journal begin with `tiles: `. `asked` means that no start has taken it up yet, `turned` that it is done.
  Then look, as after any deploy, that the world serves and answers.
- **Which builds read it.** After the turn only builds whose `worldd schemas` says `kept-reads turned 1`. A rollback to
  any other is refused, `rollback.kept-unread`, and a deploy of one, `deploy.kept-unread`: the first builds with blocks
  too, which take such a world for one in one piece and refuse its land edits.
- **The way back** is `--into-one-piece`, and then the rollback. It loses nothing: what was done since stays, in the world
  and in its public history. It is refused, with nothing changed, once the ground is over 15 MiB or lies on more than 49
  squares of 256 m (`tiles.too-large` says how many tiles have to go first), and in a world that was made in blocks
  (`tiles.made-in-blocks`). An older build serves the world whole,
  but cannot read the land edits between the two turns: its archive and the public history stand still while it serves
  (`health.json`: `archive` is `stopped`), the log is kept uncut meanwhile, and a build that reads blocks brings both up
  to date once it serves again. So go back only for as long as it takes to mend the newer build.
- **The copy** is for a world that no build can serve after the turn: `before-blocks` in the world's folder holds it as it
  stood at that start. Nothing ships, serves or counts it; its owner and rights are the folder's. **By going back to it
  everything since the turn is lost:** what Souls did, said and made, every edit, who joined, and the public history.
  **It cannot be served where the world's log was ever cut** (the folder has a `log.cut`, as any world that ran for long):
  the store's log is ahead of the copy, a fresh `generation` begins at record 0, and the start ends with `restart-gap`.
  Then the copy is only there to read. Where the log was never cut: stop the world and set its folder aside whole; copy
  it; in the new one put what `before-blocks` holds in place of its own (not `copy.json`), take away `views`, `history`,
  `history.pending`, `stream-backup`, `tiles.step` and `before-blocks`, write a new `generation`, and pin the older build
  (`supervisor pin`): a fresh place holds no pin yet. Nobody has done this on a live world.
- **A copy from a store** is what it was that day: a restore of a day before the turn is a world in one piece, of a day
  after it one in blocks. The start writes `tiles.step` anew from what the world itself says.

## Commands

```sh
bash v2/tools/ops/world-deploy.sh <world>     # the installed worldd, staged and deployed; prints the undo
bash v2/tools/ops/world-rollback.sh <world>   # back to the build that deploy left
```

The wrappers call the `deploy` program as `deploy <world> <build hash> [--window-s 60] [--records 200]` and `deploy
rollback <world> <to hash> --from <hash>`. `deploy <world> <build hash> --rehearse-only` runs step 1 alone and stops:
it reads no pin, restarts nothing, takes no step lock and writes only under `$WORLDS_ROOT/rehearsals/`, so a staged
build can be rehearsed against every live world before a release moves any. It ends with
the kinds of the world that have words the build doesn't know, or `none` (`kinds with words this build doesn't know:
...`): that build refuses an act or a role with such a word, by its name. A build from before that line (0.201 and
older) never says it: for one of those `none` means not asked. `world-deploy.sh` takes the build from the install
(`/usr/local/lib/souls/worldd`, staged under its hash) and the build it leaves from the world's pin (`deploy pinned
<world>`), which it keeps in `$WORLDS_ROOT/deploys/<world>` for `world-rollback.sh`. The install puts `deploy` in
`/usr/local/lib/souls`. `release.sh` uses the same probe.

The world's socket is the placed world's `/var/lib/souls/run/<world>.sock` (`place-world.sh` gives it to the unit as
`WORLDD_SOCKET`), or `<world folder>/gateway.sock` on a machine with no `run/` beside `$WORLDS_ROOT`.

`deploy` prints the timeline (ms from its start), then `Kept`, `RolledBack { fault }`, `NotDeployed { why }` or
`Refused { why }`; it exits 0 only for `Kept`. `deploy rollback` takes a world back by hand, with the same schema check
(it assumes the build being left wrote records), and refuses `rollback.wrong-from`, changing nothing, unless the
world is pinned to `--from`; `rollback-v2.yml` runs it ([release.md](../../../docs/release.md)). Put the build on the machine first
(`$WORLDS_ROOT/builds/<hash>/worldd`, `supervisor hash <file>` for its hash).

## The proof run

`o7-run --dir <empty folder>` (`v2/tools/ops/src/run.rs`) runs it all on one machine with no systemd: it plays
systemd's part (`supervisor launch` again 100 ms after an exit; a restart is a kill). 100 agents act through
`gatewayd` throughout while three planted builds (`o7-plant`: dies at start, clock stalls, refuses every act, each
only when served, so each passes its rehearsal) are deployed and rolled back, a good build is kept, and a rollback to
a build that reads only an older schema is refused. It prints the timelines, socket counts and how every act ended.

## Known limits

- `deploy` against systemd has not been run on a Linux machine: it was proved on `scratch.sh`'s machine (O18, O18b).
  `o7-run`'s builds were renamed to `worldd serve`'s socket and log, and it has not been run again since.
- The canary watches the world through the probe; there is no auditor to watch yet.
- One rehearsal of a build at a time per machine: its scratch folder is named by the build alone.
