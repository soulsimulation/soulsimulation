# Restoring a world from the archive alone

Engine v2 O12 (#2807), contract T11 ([durability.md](../durability.md) rules 1, 3, 5, 7 and 8). A world outlives its
machine with nothing but the bucket and the directory: another machine holding only the build and the bucket's
credentials serves it again, in seconds, with at most 10 s of acknowledged acts lost. Code: `restore_world` in
`v2/tools/ops/src/world.rs` (the command), `v2/tools/ops/src/restore.rs` (`ops restore`, one run of the drill) and
`v2/tools/ops/o12-restore.sh` (the four runs). It reads what O3 ships ([log-shipping.md](log-shipping.md)).

**Step 0, the premise.** The directory is objects in the same bucket (W8), not a service on the lost machine, and the
build and the bucket's credentials come from the deploy, not from the lost machine's disk. A key kept only on the host
opens nothing.

Not here: noticing the loss and failing over unasked; pointing the world's public name at the new machine (the
owner's step, outside the restore's time); what is not in the log (accounts, token hashes, uploads:
[restore-stores.md](restore-stores.md)).

## The one command

Two commands, one for each kind of world:

- **A placed world** (one `worldd serve` runs: Eden, a created world): `bash v2/tools/ops/world-restore.sh <slug> --to
  <data root>` (`--help` prints its use), which runs `ops world-restore <instance> --to <folder> --from <support>
  --store <store>` (`v2/tools/ops/src/world_restore.rs`, #6590). It writes the world's folder and starts nothing.
- **The drill's world** (O9's scripted `ops world`, below): `ops world target <data folder> <bucket> <t0> <machine>
  --restore`, which the drill runs for you; steps 1 to 5 below are its.

### A placed world

`ops world-restore` is read-only on the bucket (every write is refused by the tool itself, so a read-only key is
enough) and claims nothing:

1. **Fetch** as below (the directory record, the pointer, one checkpoint, the pieces after it), under the world's store
   generation (`--generation`, else the support folder's `generation` file, else the label the world's own stores
   last shipped: #6752).
2. **Check** the checkpoint as a served world's start reads it (its hashes and its seed), and that it names its place in
   the log at or before its record (the log's durable place when it was sealed, which may trail it: #7041).
3. **Write** `checkpoints/ckpt-<record>` and `log` in the shape the compactor leaves: the header, a hole to the place
   the log is kept from, then the records from there to the last shipped, at the offsets the lost log had, with
   `log.cut` naming the place and the archive's part number there. It is kept from where the compactor would have
   kept it: a fork's from the checkpoint's place (its archive numbers by record); any other world's from the part its
   archive's closed objects reach in the store, or the checkpoint's place if that is earlier, so the archive resumes
   with no gap (`archive-gap` would stop it, and the compactor with it); at the start the world brings its public
   history to that part from the archive's closed objects (#6761). A world whose oldest hours were thinned (#10378) and
   that is set back to before the time its mark names publishes only the first minute of each hour until it has passed
   that time. Its archive holds everything: to have every minute, remove the mark, `history/kept`
   among its history in the store, before it starts. An archive whose next part is past the shipped
   pieces' last, or a fork's whose next record is, is refused (`restore-archive-ahead`, naming both): the world would
   number new parts, a fork new records, that the archive already holds. If the world still runs, restore again a
   minute later. Then the operator checks the generation: rerun with `--generation` set to the label the world last
   shipped under (the store's newest for this world). If that is the label, the archive holds records the shipped log
   lacks (the last records may not have been shipped, or the store lost some); do not delete or move archive objects
   to get past it: file an issue with the refusal line and keep the store as it is (#7641). That reads the pieces
   from record 0, the one read beyond step 1, and it grows with the world's age; every record's place is worked out
   as the writer made it, and the checkpoint's must come out exactly. The log is read back by its own reader. With no
   checkpoint shipped, the whole log from record 0. A refused restore takes away what it wrote.
4. **`header`** from the pieces, and the world's own stores (`log.text/`, `tokens`, `tokens.souls`) by O20's restore
   from `$SOULS_BACKUP_URL`'s bucket (else the world's store), with the key `$SOULS_BACKUP_KEY_FILE` names.
5. **The support files** the release's bundle gives (`world.json`, `facts.json`, `entries/`, `boot`, `moves.json`,
   `bodies.json`, the stock, `hatches/`, ...) from `--from`: for a created world the wrapper makes it by `worldd fork`
   of its template under its lineage and creator, with the build the directory pins (it refuses another); for an
   imported world it is given by hand, as `--instance` and `--support` ("An imported world", below). The world's own
   `facts.json` and `world.json` are among its stores (#7797), shipped by its shipper when it is placed or reseeded:
   step 4 brings them back from the bucket and the support folder's copies are used only when the bucket holds none.
   **The rest of the support is the world's own too (#9580):** a world ships its `boot`, `entries/`, kinds texts,
   moves, bodies, stock and `hatches/` as one of its stores (`support`, one copy read together), at its first start
   on a build that does and whenever a file of it has changed. When the bucket holds it, the restore takes the whole
   support from the bucket and nothing from `--from`, so it no longer depends on the template as the catalogue holds
   it that day (each release makes `empty` and `pond-village` again with its own kinds). Beside the newest the bucket
   keeps every support the world has had, each under the claim and the record of its log from which it was in force
   (`supports/<epoch>-<record>-<hash>`). The restore takes the newest that is not past the end of the log it restores,
   that opens and that fits. `support: the world's own, from its stores: ...` names the one it took, and a line `...
   not used: ...` each one it passed over, and why. The copy under `support` is the newest kept one written again. When
   it is not, it is tried first, and its line says `its newest copy, not the same as <the kept one it goes before>`.
   Nothing in the bucket tells the two reasons apart. Either something that keeps none wrote it last (0.197 or before, a
   release for a world that sleeps, an operator): then it is the right one. Or the world was lost between its two
   writes: then `support` may be older than the kept one named, or from past the end of the log. If the world that comes
   back has the wrong entries, restore again from a copy of the bucket without that `support` object: the kept ones are
   then taken in their order. A restore with the program of 0.197 or before knows none of this: it
   needs `--from` or the wrapper's fork, whatever the bucket holds. A world that has not yet
   started on such a build still gets the template's fork, and `ops world-restore` then checks what the world's
   start checks first (the folder's `boot` names its facts, its header's kinds and its files, each by hash): a
   template that has changed since the world was made is refused (`restore-support-mismatch`) and nothing is left,
   where it used to say "restored" and the world's start refused. **The way back for such a world, by hand:** fork
   the template as the world's release made it, with that release's `worldd` (`worldd fork --from <template>/ckpt
   --template <template> --to <folder> --through <creator> --scope <lineage>`), then `world-restore.sh <slug> --to
   <data root> --instance <instance> --support <folder>`. The template is a kept copy of it. Only one the repository
   holds whole (`worlds/templates/<name>/facts.json`: `empty`, `pond-village`) can also be made again at that
   release's commit, by `worldd seed` of that folder with `content/kinds` as its entries and `publish-template`. The
   first `eden-2026`, as the release before #9562 made it, is kept whole on the machine, in
   `templates/.aside/eden-2026.own`: the template of a world made from it under the release that build is pinned to.
   Nothing else gives back an older `eden-2026` or a `mars-camp`: a release makes them again from what the machine's
   catalogue holds.
   **Which template (#9580):** the world's row in the directory's `world-list` can say two things. `template_hash`,
   `1220` and the SHA-256 of a `<template>/template` file, finds a kept copy: the one whose file has that hash. It
   says nothing against a template made again: each making gives a template a lineage of its own, so that file is
   another one every time, and the right template made again never has the row's hash. There `made_release` counts,
   the release whose commit and `worldd` to take. While a row has no `made_release`, take the release that was
   installed at the row's `made` (seconds since 1970), and for a world made close to a release try both. One that does
   not fit is refused (`restore-support-mismatch`) and nothing is left, so a wrong try costs only its time.
   If the template its release made does not fit either, the world's facts or header in the
   bucket are what is wrong: keep the bucket as it is and file an issue with the refusal's lines.
   A support given with `--support` is always used as given (`ops world-restore --from <folder> --from-only`).

#### An imported world

An imported world (Eden: seeded, not made from a template, so not in the world list) needs nothing from the lost
machine once it has started on a build that ships its support. Its start checks no `boot`, so no step here can tell a
right support from a wrong one: look at it before the world starts. Its `<instance>` is `<lineage>-<zone>` as the
store names its log, `part/<lineage>/<zone>/...` (under `g/<label>/` when it was reseeded), so it can be read there when
the machine is gone.

1. **Get what the bucket holds:** `ops world-restore <instance> --to <scratch> --store <store>`, with no `--from`. It
   prints `support: the world's own, from its stores` when the bucket holds the world's support, and the scratch folder
   then has it.
2. **Restore with it:** `world-restore.sh <name> --to <data root> --instance <instance> --support <scratch>`. The
   world comes back with the entries it had, byte for byte. That matters: at a release a world keeps its own entry of a
   kind when the library's change would not fit its state (`kept: entries...`).
3. **Keep the scratch folder until the restored world has run well:** it has run for a day; its Souls came back where
   they were, and act; and it has shipped its own support, whole (in its log since the start no `backup: not shipped`
   line without a later `backup: shipping again` for the same store). Not the same night. The world ships its folder's
   support at its first start, and that one is then the newest in the bucket, the one step 1 takes. The ones before it
   stay there (`supports/`), but no command here fetches one of them by name. So if the support turns out to
   be wrong, stop the world, move its folder away and do step 2 again, and its next start ships the right one again.
   **Do not run step 1 again, and never empty or start this folder:** the bucket's newest may already be the wrong one. A
   refusal `restore-folder-not-empty` means an earlier step 1 wrote here and ended; the folder is good if that run said
   `support: the world's own, from its stores`. If it is needed again, give it another folder. The folder holds the
   world's words and tokens: keep it on the machine, readable by root only, and remove it when the three things above
   are seen.

A step 1 that was cut off leaves the file `restore-unfinished` in its folder, and that folder may lack files. Step 2,
`worldd serve` and the backup refuse it by that name, and say how it stands and what to do:

- A restore still writes into it: wait for it to end.
- It was cut off: run step 1 again into a new, empty folder, and leave this one as it is until the world runs from the
  new one.
- A world runs in it, or seems to have run in it (a `worldd` up to and including 0.197 does not know the mark and starts
  the folder). Stop a world that runs, so that it ships its last hours, then run step 1 again into a new, empty folder.
  **Keep this folder:** it may hold hours that are nowhere else. Move what is in it aside only when somebody has compared
  the two.

A restore up to and including 0.197 leaves no mark: there a folder is good only if the run that wrote it ended with the
line `world-restore: <instance> records ...`.

**A seed only when there is nothing better:** the bucket holds no support of the world (step 1 prints `support: none
copied`), or a drill copy (below) of a second restore with it does not start. Seed the facts the bucket
holds on the world's build, as the release's reseed does (`worldd seed --facts <scratch>/facts.json ...`), and give that
folder with `--support`. A seed takes today's entry of every kind, also of those the world kept its own of: places a
Soul or a thing holds may then be gone or carry another number. So when step 1 did bring a support, compare first
(`diff -rq <seed>/entries <scratch>/entries`), and prefer the world's own file of each kind that differs.

**Who claims is decided by how the folder is started.** A drill copy is started with no store and no bucket:

    env -u SOULS_BACKUP_URL -u WORLDD_STORE -u DIRECTORY_STORE_URL /usr/local/lib/souls/worldd serve --dir <folder>

It claims nothing, ships nothing, and production's world is untouched. The three settings must go, because the shell
that ran the restore may have them: with either store setting the copy claims the world, and with `SOULS_BACKUP_URL`
alone it claims nothing but still ships every one of its stores at once, so its older words, tokens and support replace
those of a world that is running elsewhere. Look at what it says: `worldd: backup: no bucket (SOULS_BACKUP_URL is not
set); its stores are not shipped`, and no line `shipping: epoch ...`. If the first line is missing, or a `shipping:
epoch` line is there, stop it.
Started by its unit with the store, a restored folder takes the next epoch as any restart does (`shipping::take_over`),
and the store then refuses the old writer (`claim-taken`).
Lost and not restored: the gateway's `receipts/` (usage counts) and its kept inbox (words kept 24 hours); `history/`
and `views/` are rebuilt by the world. The gateway's `uploads/` come back with the world's own stores (#6752). Check: `cargo test -p ops --test world_restore` (a served world killed, its folder deleted, restored: the
same state hash, a new act answered, nothing written to the store, and the old writer refused once it is taken over)
and `node --test tools/ops/restore-after-release.test.mjs` (the support of a created and of an imported world after a
release).

1. **Fetch:** the directory record, the checkpoint pointer, one checkpoint and the pieces after it, not a world's
   whole life (`shipping::fetch`; each piece's CRC checked, a gap refused). Restore time depends on the checkpoint
   gap, not the world's age, except when the pointer is a fenced writer's (#7696): it is skipped and every piece is
   read from record 0.
2. **Check:** the checkpoint's records against their hashes and its tree against its root record's state hashes (K5;
   a checkpoint that fails is refused, never passed over), then the pieces replayed on it.
3. **Raise the epoch:** W8's claim, from the record's mark plus one. From here a returning old writer's record write
   is refused by the store (`claim-taken`), and readers ignore its later pieces (`superseded-epoch`).
4. **Ship again what the claim took over:** the fetched records from the claim's start (or from the piece the pointer
   resumes in, if later) are shipped under the new claim, the last one waiting for the mark, so a reader starting at
   the pointer finds them and the mark moves past them.
5. **Start:** an empty log at the next record, the clock at the tick after the last one a record names, every owed
   tick run back to back to reach now ([time.md](../time.md) rule 11). It prints `restored <records> <bytes fetched>
   <fetch ms> <check ms> <claim ms> <checkpoint hashes equal> <state hash>`, then `claimed` and `serving`; the
   gateway points at the new epoch and releases what it held.

## The drill

```sh
bash v2/tools/ops/o12-restore.sh     # four runs: even load twice, uneven load twice
```

Machine-a serves the scripted world (1,000 bodies, 9,000 things) under the agents through the gate and ships its log
(O3). At a random second from 30 to 60 it is killed (SIGKILL) and its data folder deleted; the clock starts. Machine-b
runs the one command. The clock stops at the first new act acknowledged. Then a returning machine-a is played three
ways: its directory record write on the version it last read, the gateway pointed back at its epoch, and an intent
stamped with its epoch sent to machine-b. Two processes on one machine stand in for two machines over one bucket, a
folder store with a lock (O9's): the drill touches no host, bucket or service. A real scratch bucket instead: never
production's bucket or keys.

The bars, declared before the run: serving within 10 minutes of the loss; at most 10 s of acknowledged acts missing,
counted; the shipped checkpoint's state hashes equal to its root record's; a returning A refused by its epoch, all
three ways. `cargo test -p ops` also checks that the restored state hash equals the lost writer's own at the last
shipped version.

### The drill for each template (#9580)

`.github/workflows/restore-drill.yml`, once a night and by hand (`gh workflow run restore-drill.yml`), on a hosted
runner: the same for a placed world, for each template a person can make a world from (`empty`, `pond-village`,
`mars-camp`, `eden-2026`), a job for each. Folders stand for the store and the bucket, and no machine is touched. The
worlds are made by releases as they were published, built from their tags: 0.196, which shipped no support, and the
newest. A Soul walks in each world and the machine is lost:

- **A:** made at the release, moved to main as a release moves a world that sleeps, started. It comes back with no template.
- **B:** made at main, then given a kind more by a release: lost before its next start, and lost after it.
- **C:** made at the release and never started on main, so its support is not in the bucket. The restore refuses, says
  why and leaves nothing. It comes back with the template its release published, and after `ops support-ship`.

Each time its `facts.json`, `world.json` and support are the lost ones byte for byte (for one made again from its
template, `world.kinds` and `facts.courses` only once it has started: each start writes them), each record of its log
is the lost one up to past the last walk and gives the same state, it starts, and the Soul walks the same way again. A
red night means that one of these worlds would not come back today. It is told in the one issue titled
`the nightly restore drill did not pass`, which a person closes. The steps are in
`v2/tools/ops/restore-after-release.test.mjs`, under "The drill". It says nothing of a real bucket's speed, nor of a
world as large and as old as the living Eden.

## The first measurement (19 Nov 2026, a laptop, the folder store)

| load | kill at (s) | fetch (s) | check (s) | claim (s) | first new act after the loss (s) | bytes fetched | records restored | acts acked, lost | lost window (s) | checkpoint hashes | archive (bytes) | a returning A | bar |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| even | 39.06 | 0.17 | 0.23 | 0.05 | 0.57 | 4,583,554 | 867 | 6,070, 18 | 0.20 | equal | 13,198,130 | refused three ways | met |
| even | 33.01 | 0.17 | 0.20 | 0.00 | 0.46 | 4,402,441 | 670 | 5,373, 376 | 3.95 | equal | 12,829,463 | refused three ways | met |
| uneven | 40.01 | 0.31 | 0.61 | 0.00 | 0.96 | 4,135,995 | 780 | 2,573, 43 | 0.89 | equal | 8,090,373 | refused three ways | met |
| uneven | 57.01 | 0.41 | 0.45 | 3.67 | 4.68 | 4,217,914 | 943 | 3,326, 286 | 7.50 | equal | 8,265,575 | refused three ways | met |

Bytes fetched are one checkpoint and the pieces after it, about the same in every run whatever the kill second: what
a restore reads does not grow with the world's age. The first new viewer file is not measured: the scripted world
writes no viewer stream.

## What would quietly break this

- **A restore that walks every piece from record 0:** its time grows with the world's age.
- **Claiming without shipping again what the claim took over:** the claim starts at the mark, which O3 moves only for
  an act that cannot be undone, so a reader at the pointer finds no piece under the new epoch and the restored
  history stops there.
- **A gateway that points at whatever serves last:** a returning A would take intents again. It points only up.
- **Credentials or the directory kept only on the world's machine:** the restore has nothing to read.
