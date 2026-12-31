# A world restarting

Engine v2 O1 (#2730). Each world is its own process, `worldd@<world>.service`, with its own limits and its own
pinned build, restarted alone and for ever. `<world>` is `<lineage hex>-<zone scope hex>-<zone counter>`.

## How a world runs

- **The unit** is `v2/tools/ops/units/worldd@.service`. `Type=notify`: while it loads, the world says
  `EXTEND_TIMEOUT_USEC=30000000` at each load stage and while it applies its log (at most ten a second), so a long
  load runs as long as it makes progress, and a load with no progress for 30 s (`TimeoutStartSec`) is ended
  (`Result=timeout`) and restarted. Never raise `TimeoutStartSec` or add an override for a slow world: read its
  `start-up: <stage> at <ms>` lines in the journal for the stage that went 30 s without progress (#4013;
  `v2/tools/ops/x5-start-progress.sh` runs both cases under the unit). The world says READY=1 once it ticks, then
  WATCHDOG=1 twice a second while its clock is not wedged. No word for 5 s ends it: a process frozen whole. K7's own
  watchdog inside says a stall (no tick for 0.5 s) in the journal (`watchdog: stalled`) and in `health.json`
  (`stalled`: `now_ms` while it lasts, `ended`, `longest_ms`), and the world runs on: a busy host's pause never
  restarts a world. A world still loading owes no tick, so its start is no stall: one over 0.5 s is said once
  (`worldd: the clock began after N ms of loading`). Only a clock with no tick for 15 s, or that long in loading, is
  wedged: exit 86, `tick-stalled`, and a restart. A clock thread that ended by a panic waits for no limit: the
  process ends at once, exit 88, `clock-panicked`, the panic's words its last line. The auditor's fault lines (`worldd: audit: Fault { … }`) are
  printed on their own thread, so a slow journal never holds
  the clock on them; lines its queue has no room for are dropped and said (`worldd: audit: N fault lines dropped`),
  and `health.json`'s `audit` counts passes, slices cut at 2 ms, and lines queued, printed and dropped. A pass
  has one line for each fault name, the first found, ending `(N <name> this pass; also on <two more nodes>)` when there
  were more (souls#7956). A line that says what the pass before said is not printed again: a fault that stands is in the
  journal once after a start, and again when it changes (#11380). Timers a checkpoint carried on nodes since gone are cleared once as
  the world starts, one line each: `worldd: timer-orphan-cleared: timer <id> on <node>, a node not in the zone, …`.
- **A sunk body** (#5916). After each tick the world checks that no body on the open ground stands below what it
  stands on (the terrain, or the top of ground cover or of a low box): one more than 10 mm below is named once in
  the journal (`worldd: walk.body-sunk: <body> at (x, y, z) µm, <n> µm below what it stands on`) and counted in
  `health.json`'s `sunk` (`now`, `total`). Nothing moves it: it is an engine fault to report with the world's facts.
- **A slow edit** (#5216). A creator's edit is checked off the clock on one thread: its check, its plan with the
  build safety rule, and the walkers' maps. `health.json`'s `edit_check` has the last edit's time by stage
  (`last_us`: `basis`, `check`, `town`, `plan`, `places`, `maps`), the longest check, and the ground it was prepared
  from (`last_ground`: the squares of the open ground cut again and the buildings read again). An edit whose change
  cannot be cut alone has the whole open ground built again, seconds at Eden's size: `whole` counts them and says
  why the last one was (a water, a place's outline or ground cover changed, the ground itself, a building
  that cannot be read alone), and the journal has a line for
  each (`worldd: edit-check.ground-whole: …: <why>`). The thread takes at most 8 edits at once (`waiting` of `most`); one sent
  past that is refused `edit.checker-busy` at once and sent again by its sender (`refused_busy`). Nothing to do for
  one slow edit; a `whole.count` that keeps growing names the kind of edit to make cheaper.
- **The edit checker's ground, looked at** (#10130). At most once an hour, and only after edits or a load put down
  have changed ground, floors or buildings, a world compares the ground its edit checker keeps with one built whole
  from the same world. The journal has one line for each look, and `health.json`'s `edit_check.compared` counts the
  finished ones (`count`, `differ`, `last_ms`). `edit-check.town-compared`: the same, nothing to do.
  `edit-check.town-not-compared`: too little memory was left; the world asks again by itself.
  `edit-check.town-differs`: an engine fault. Edits may be allowed or refused by a ground that is not the world's, and
  the look mends nothing; the place is right again once an edit has that part, or the whole ground, built anew.
  Report the whole line, which names the first difference and mostly its place, with the edits before it. The next
  start builds the ground whole from the world's own record, which the fault doesn't touch. The walkers' ground mostly
  took the same part: look whether somebody walks through something there, or is stopped by nothing. If not, the world
  needn't be started again for this alone; if so, only an edit there or a start mends it. An edit wrongly allowed
  before stays as it was made. `WORLDD_TOWN_COMPARE_S` sets the seconds between two looks (0: never).
- **Was it planned?** [alerts.md](alerts.md#unplanned-restarts) says which restarts count as unplanned, what message
  each sends, and the read-only command that counts them since a release, with the reasons (#5640).
- **Exit 87, `disk-failed`.** The world's log or text store failed to write (`worldd: disk-failed: <reason>` in the
  journal), so it stopped rather than run on without a record of what happened. It restarts from its log, as after
  any exit. If it keeps coming back, check the disk (free space, read-only mount, errors) and the text store's
  folder. A record over the size limit (`record-size`) also exits 87: read the journal line for the reason before
  blaming the disk.
- **No thread to be had** (`threads.none`). When the machine gives a world no thread more, the world goes on: work that
  is shared out is done by the threads it has, and a connection that gets none is closed, said once, and made again by
  its gateway (`threads: connections are served again; <n> were closed`). A world that gets none as it starts asks for
  10 s, then ends with `threads.none: the machine gave no thread for …` and is started again as after any exit. Compare
  `TasksCurrent` with `TasksMax`, of the unit and of its slice.
- **A low disk** (`disk.low`, #2806 follow-up). Before the disk is full: under `WORLDD_DISK_LOW_BYTES` (1 GiB) or
  `WORLDD_DISK_LOW_PCT` (5 %) free, the world says `worldd: disk.low: …` once, with what it sheds, and `health.json`
  has `"disk":{"state":"low",…}`; `disk.low cleared` once it is back past both by a tenth. Nothing is refused. With
  a store, the compactor gives back the log's bytes the store holds once 1 MiB has passed every reader (the shipper
  moves its mark as often then, #10460); with none, nothing is shed and the line says so. What to do:
  [operations](../../../docs/operations.md) (low disk).
- **A world with no entries** (#9483). A start that finds no `entries/` in the world's folder never refuses. When
  `entries.before` holds exactly the set the world last served (`entries.served` keeps its digest), it puts that back and
  says it once: `worldd: entries.put-back`. Otherwise it moves nothing and runs without those kinds: it says `worldd:
  entries.missing: … <n> kinds it cannot make …`, and `health.json` has `"entries":{"state":"missing","kinds":<n>,
  "do":"…"}` with the command to run while the world is stopped. The field is gone at the first start with entries.
  This is decided: a world that stays down is worse than one with a hole. Its things of those kinds keep what the world
  has recorded of them, an act or edit that needs their rules is refused, and they are whole again with the entries.
- **A world turned to tiles in blocks, or back** (#10197). `health.json` has `"tiles":{"into":"…","state":"…","said":"…"}`
  in a world whose operator ever asked for it: `into` `blocks` or `one-piece`; `asked`, `begun`, `turning`, `turned` or `refused`, and why. Only an operator's
  command starts it: [the runbook](deploy-and-roll-back.md#a-worlds-tiles-in-blocks).
- **An entry file that can't be read** (#10016). The start passes it over, says `worldd: entries.unread: <file>: <why>`
  for each, and `health.json` has `"entries":{"state":"unread","files":<n>,"do":"…"}`. Its kind is as one of a world
  with no entries, above, and every other kind is served. Bring the file back from a backup while the world is stopped;
  the field is gone at the first start that reads them all.
- **An entry taken out on purpose.** What it kept from view stays so, and each start names such kinds
  (`worldd: entries.shown: …`). To show such a kind again, put an entry for it back into the stopped world's `entries/`,
  without the `closed` section and with no `audience` on its state fields, and start the world.
- **A world on an old library entry** (#7412). `health.json` has `"entries_held":[{"kind":"…","why":"…"}]` for each kind
  whose new entry the last deploy, or the last `entries take`, did not give the world. The world runs well on what it
  has. The reason says what holds it: a value on that many things, or an entry of the world's own that reads it; in a
  world made from a template also an entry somebody else changed (#10234), or a kind that would get another hash where the
  world has no text of its own or its rehearsal failed with it (#12025; the next release tries again). No such
  field: the world is on the release's entries, or a deploy or a rollback put its entries back, and then what it holds
  is asked again at the next stage. The list is the last stage's: after a deploy that staged and did not swap, or rolled
  back and left the entries, a start shows it until the next stage. A deploy or a rollback that put the world's entries
  back (#9512) removes it and says `entries: entries.held removed`: the world is then on its earlier entries, whole or
  for the kinds that rollback named.
- **A changed entry file in a world made from a template** (#10024). Such a world's `boot` names each entry file it was
  made with by its hash, and `entries.made/changes` each text a release put in its place since (#10234). A start that
  finds one that is neither, or gone, looks in the world's `entries.made/left/`, `entries.made/` and `entries.before`,
  the machine's templates and the ones set aside beside them: first for a text a release put there, by its hash and the
  last first, then for the bytes `boot` names. It puts the file back and says so: `worldd: entries.mended: <file>: …`.
  A file put back that a release had changed keeps the rule that stood for its kind (`entries.made/stood`), until the
  next release or an operator gives it another text. The changed file is kept in the world's `entries.damaged/`, under
  the time of that start.
  Nothing is to be done; the folder may be removed once somebody has looked at it. Without such a copy the start is
  refused, `served-fork-support-mismatch`, with the file's name: [restore](restore.md) the newest backup into a new folder,
  copy only the named files from its `entries/` into the stopped world, and start the world. A file from before a
  release goes by its own words: it shows again what that release closed, until a release changes it. A file a release
  added, which `boot` does not name, is never put back: changed by hand, it is served as it is, and no release changes it
  (`entries.changed-here`).
- **A full disk** (O10, #2806). The running world exits 87 at the first write the disk refuses; nothing unwritten
  was acknowledged. Its restart waits for room before it writes anything: `worldd: disk.full: <free> bytes free under
  the world, <need> to start (<short> short); the start waits for room` (`need` is 4 MiB and the largest checkpoint's
  size; stdout has `start-up: disk.full, waiting for room`), says the shortfall again each 10 s on stderr and stdout,
  and says progress to systemd meanwhile, so the unit never loops on it and the world is restarted once. The wait has
  no bound. Within half a second of room coming back it says `worldd: disk.full cleared` and starts; its time owed is
  paid at its first ticks, exactly. While it waits it does not listen: its gateway keeps intents and sends them once
  it does, or answers one `act.timed-out` at its deadline (`world.restarting` for a sync). Free space; nothing else is
  needed.
- **A clock that steps** (O10, #2806). A running world reads the wall clock once and then the steady clock, so a
  step moves nothing; the watchdog says it within a second (`worldd: clock.stepped: the machine's clock moved <ms>
  ms while the world ran …`) and `health.json` has `"clock":{"state":"stepped","ahead_ms":<ms>}` (how far the
  world's clock is ahead of the machine's; `steady` under a second). A restart that finds the machine's clock behind
  its last logged tick (the clock went back while it was down) once ticked nothing until the clock came round, and
  its watchdog ended it every 15 s (`tick-stalled`): now it says `worldd: clock.stepped: the machine's clock is <ms>
  ms behind the last logged tick …` and goes on from that tick, ahead of the machine's clock by the step. World time
  never goes back. The watchdog, the public stream and the sleep watch read the world's clock too, so a step never
  makes viewers late or a world sleep with a change due. A step forward
  while down is caught up exactly at the start, back to back (120 s took about 3 s in the test world). Nothing is
  needed; the offset closes at the world's next sleep longer than it.
- **A store that does not answer at the start** (R17). No read of the store ends a world's start. The claim and
  shipping, the history archive's open (its header, bundle index and public history) and the creator's record are
  read on their own threads after the world listens, each tried after 1, 2, 4 … s, then every 60 s, until the store
  answers. The journal says `worldd: <shipping | the archive | the creator's record> waits for the store: <fault>; try
  <n> unanswered, the next in <ms> ms`, and `health.json` has `"shipping"`, `"archive"` and `"creator"`, each
  `{"state":"degraded","fault":…,"tries":…,"next_try_ms":…}` while it waits and `current` once answered. The log on
  the disk is the truth: shipping catches up from it once the store answers, and the compactor keeps the whole log
  until it has. The archive writes nothing until the claim is held. While the creator's record waits, no one is the
  creator and edits are refused; its first try (two reads) holds the start for at most about 10 s. Only a fork's
  archive base is read before listening, tried the same way. A refusal of another kind (not `store-unreachable`) of
  the claim or of an unforked world's archive open (`restart-gap`, another writer's claim, a record that does not
  decode) ends the process by name, `worldd serve: <refusal>`, as before; the unit restarts it and a deploy's canary
  fails `canary.exited`.
- **`restart-gap` ends a start:** this folder is older than the store, which holds records the folder lacks. Start the
  world from its newest folder, or run `ops world-restore` ([restore.md](restore.md)) into a new, empty one. Never
  `world-aside` for this: it would move the newer history aside.
- **A degraded public stream** (R12). When the public stream cannot recover from the store (refused or out of reach
  after its patient tries), the world does not exit: it serves its Souls with no viewers (no `views/world.json`) and
  tries again after 1, 2, 4 … s, then every 60 s, until the store answers. The journal says `worldd: the public
  stream is degraded, no viewers: <fault>; try <n> refused, the next in <ms> ms` at each try, and `health.json` has
  `"stream":{"state":"degraded","fault":…,"tries":…,"next_try_ms":…}` (`serving` once it recovers). Fix the store or
  the fault named; no restart is needed. A degraded world does not sleep, and the records it makes meanwhile wait
  for the stream as below.
- **A public stream refused after it served** (#12077; a local fault, such as a full disk). The world goes on and opens
  the stream again from the disk after the same waits, for as long as it is refused; no restart is needed. The journal
  says `worldd: the public stream stopped, the world goes on: <fault>; it is opened again in <ms> ms`, `… is degraded, its
  viewers see the world stand still: …` at each refused try, and `… is back after <s> s: it goes on from record <n>, the
  first none of its parts held`. `health.json` says `degraded` meanwhile, `views/world.json` stays, and the page says that
  it waits, then that the stream is not available. What happened in between is read from the world's log, so nothing is
  left out; a record the log no longer has is refused by name (`log-read`), never passed over. The waits begin at 1 s
  again only once the stream has served for 10 minutes. `"state":"stopped"` is left for a stream that cannot be tried
  again (its thread cannot start its own writer): a restart starts that one. A log that is refused its write too ends the
  world, and its unit starts it again (`disk-failed`).
- **A public stream this build cannot read** (#9486). A world whose public stream began on a later build, switched back
  to one that does not read that stream's format, is degraded as above with the fault `public-stream-format: baseline
  format <n>: this build reads 1 to <m>` (a build from before #9486 says `public-stream-record: baseline identity`). The
  store is not at fault and no later try reads it: after the second such refusal the stream is set aside and begun
  anew (next point), or move the world forward again. Nothing of its log is touched. A world whose stream began on the older
  build keeps that format until its next generation begins, and is served.
- **A public stream begun anew** (#9486). Some refusals no later try cures: the recovery chain is in a format the
  build does not read (a world switched back from a later build), the build works out another baseline or state than
  the chain holds, or the chain is damaged (`public-stream-format`, `public-stream-record`, `stream-recovery`,
  `stream-recovery-hash`). After two such refusals with the same words the start sets the stream aside and begins it
  again from the log. The refused chain is kept whole (of earlier sets only the first and the newest two, below):
  the spool becomes `<world>/stream-backup.aside-<n>/`, with the refusal in
  `set-aside.txt` and the pointer as it stood; the store keeps the chain, its head copied to
  `stream-set-aside/<stream>/<n>/head`. The journal says `worldd: the public stream is set aside and begins anew
  (time <n>): <fault>` once, and `health.json` has
  `"stream_anew":{"n":…,"state":"pending"|"begun"|"recovered","at_ms":…,"why":…}` from then on (the record is
  `<world>/stream-anew`). The log is read again from the engine's newest checkpoint; the world serves
  meanwhile. Of the sets kept, the first and the newest two stay and the ones between are removed as a new one is
  kept (`stream_anew.kept` lists them); remove one by hand once it has been looked at. Until the first generation
  nothing is published and viewers keep the old pointer. That generation begins past the log's end, at the world's next record, or after 10 still seconds (or when
  the world asks to sleep) at the end itself: an address no earlier generation has, so a cache that kept the old
  stream holds nothing under it. Viewers start again from its baseline. A stream refused again before any start
  recovered it is not set aside a second time within a day (`worldd: the public stream is not set aside:
  stream-anew-again`): the world stays degraded as above, and both chains are there to look at. One begun by a start
  that kept other things from view than this start does is (`hides` in the record). A build from before
  this rule that starts between the set-aside and the first generation refuses as it refused the stream (it finds
  the store's copy of the chain, or a pointer and no chain: `stream-recovery-missing`); after it, it finds an
  ordinary chain.
- **A public stream behind the world.** The stream writes each half second of the world as a part on its own thread:
  the part's files (its recovery objects, the chain's head, the part and its words, the pointer) are written, synced
  together with one wait on the disk, then named, each after the files it names (until late November 2026, four waits
  a part one after another; on a disk shared with other writers that put the stream minutes behind). Parts that have
  queued behind a slow disk are written together, up to sixteen steps, in two waits at most (until late December 2026 one
  for each 32 files, so four; on a Mac each file besides made the drive write out all it held). When that is slower than
  the world makes records (a disk busy under other
  writers, a recovery that takes minutes, a degraded stream), viewers see the world late, and the records wait for
  the stream: up to 64 MiB of them and one record more in memory, the rest in the log on the disk, where every record already is and
  which the compactor keeps until the stream has published it. The stream reads them from there, in order, once it
  has taken those in memory. Being behind by any time costs at most that memory, and nothing is dropped.
  `health.json` has `"stream_queue":{"queued":<records>,"queued_bytes":<bytes>,"in_log":<records>}`: `in_log` that
  stays above 0 is a stream behind the world. `"stream_behind_ms":<ms>` is how far: the wall time now less the one at
  which the newest world time the pointer names fell (about 0.4 to 1.1 s for a world that keeps up: a part is half a
  second, written 0.1 s after its end; a world clock stepped ahead of the machine's, `clock` in `health.json`, adds
  its step). `"stream_pause":{"now_ms":<ms>,"longest_ms":<ms>}` is how long nothing has been written though something
  waits, now and at the longest, from 5 s on; the log says each such pause and its end in one line. `"stream_io":{"parts":…,"part_syncs":…,"part_waits":…,"syncs":…,"waits":…,
  "bytes":…}` counts what the stream wrote and synced since the start (from December 2026 on the part writer's
  thread, `stream-files`, beside the stream's: it writes, syncs and names each part's files, the pointer, a new
  generation's baseline and seed, in the order the stream's thread cut them, while that thread cuts the next part;
  `"stream_files":{"queued":<steps>,"queued_bytes":<bytes>,"done":<steps>,"busy_ms":<ms>}` is what waits for it, at
  most 64 steps, and the wall time it has spent; old generations' folders are removed on the `stream-cleanup` thread;
  what the compactor may drop and what the pointer names are only what that thread has named): one wait a part, at most eight files
  synced (a part that starts a new generation, one in 240, writes its pointer after the generation's baseline,
  a few more; a part whose words had a removal applied while it was cut writes them, then the pointer, on their own:
  three). A part whose write is refused (`stream-write`: a full disk, say) stops the stream; the same process opens it
  again from the disk (#12077, below), and an opening removes the temporary files a write killed midway left. One wait is still the disk's time: at
  1,000 agents on a disk shared with heavy build writes (27 Nov 2026, about 2.5 GB a minute) it took about 0.2 s a
  part and the stream fell up to five minutes behind at the start of the load; on a disk the builds did not write
  to it kept within 1.3 s (p99), bound by the stream thread's processor time, not the disk. From 28 Nov 2026 a part
  takes about 0.36 s of that thread at 1,000 agents in even load (1.05 s before): it reads its records' sequences, the
  words' references and its deltas in place. On a disk others wrote up to 10 GB a minute to, the stream kept up within
  1.4 s at p90 and 12.8 s at p99 (117.6 s before), its worst moments in the minutes of heaviest writes.
  `STREAM_PROFILE=1` prints each stage's time, bytes, syncs and waits every 10 s to the journal, and in
  `structural-by` how many cuts were published by rows (`rows`) and why the others were worked out whole (`whole:…`).
  Before this (November 2026) every waiting record was held in memory: at 1,000 agents on a busy disk that was
  about 2 GB an hour.
- **A store that stalls after the stream serves** (R15). Viewers read the stream from the machine's disk. Each part,
  its words, its recovery objects and the chain's head are written there first: the parts under `views/`, the recovery
  chain in the spool `<world>/stream-backup/` (never served, because it holds the world's records). The store gets
  them from the backup thread, behind the stream, so a stall or refusal delays only the backup. The journal says
  `worldd: the public stream's backup is behind, viewers unaffected: <fault>; pass <n> refused, <k> objects wait, the
  next in <ms> ms`. `health.json` has `"stream_backup":{"state":"degraded",…,"behind":<k>,"behind_s":<s>}` while `stream` stays
  `serving`. The backup tries again after 1, 2, 4 … s, then every 60 s, for ever, and says `caught up` once the store
  holds the spool's head; a refused pass that put objects first waits 1 s again, since the store is answering. Nothing is dropped: the spool holds what the store lacks, bounded only by the disk, as the
  log is (`behind_bytes` says how much). Each object the store holds moves to `stream-backup/kept/` at once, so a
  refused pass resumes where it stopped and never sends the spool again, and a restart, even after a SIGKILL,
  recovers the chain from this disk (the spool's head, its objects and `kept/`) and serves viewers without waiting on
  the store, with the exact bytes they were shown; only a chain the machine did not write (no `stream-backup/`) is
  read from the store, and what it reads is kept. Do not delete `stream-backup/` on a running machine. A stop
  (SIGTERM) and a sleep give the backup up to 8 s and 3 s to catch up first. A stop also first writes the history's
  open window to the archive store (#5731). After the backup's drain it waits at most 2 s for that, within the stop's
  9.5 s, so an archiver that never opened or has stopped on an error costs the full 2 s. The journal then says
  `worldd: the history's last window is written before the stop`, or `… is not written before the stop`.
- **Old stream pieces left in the store** (#4954). Generations before the previous one are deleted from the store by
  their own thread (`stream-cleanup`, its own store client), handed over at the first rollover or restart at least 10
  minutes after they close, and deleted only once the store holds the current chain's head (a backup pass begun after
  the last rollover has finished current), so never while `stream_backup` is behind or fenced. A refused delete is
  tried again after its own back-off, 1, 2, 4 … s, then at least every 60 s, for ever, while the rest go on. A
  generation's record goes after its objects and every older generation's, so a restart still finds what waits. A copy
  whose delete was under way at a stop is in `stream-backup/deleting/`; the start queues it for the store again. The
  journal says `worldd: the stream's clean-up was refused, viewers unaffected: <fault>; …`. `health.json` has
  `"stream_cleanup":{"generations":n,"waiting":n,"retrying":n,"deleted":n,"refused":n}`: generations not read yet
  (about a thousand objects each), deletes in line, those retrying, and the deletes the store answered. A `waiting`
  that only grows means the store refuses every delete; `generations` that only grows means the backup is not
  current. Nothing else waits on either. Before 0.139 one refused delete switched the clean-up off until the world
  restarted.
- **A store that stalls or refuses after the archive opens.** A running history archiver never stops on a store that
  does not answer or refuses (`store-unreachable`; `store-error`, a 403 or a full disk): the write (or read) it is on
  is tried again after 1, 2, 4 … s, then every 60 s, until the store answers, and the parts that come meanwhile wait
  in order: up to 64 MiB of them in memory, the rest in the log on the disk, which the compactor keeps until they are
  archived and which the archiver reads on from once the store answers. An outage of any length costs at most that
  memory, and nothing is dropped. The journal says `worldd: the archive is behind, the world goes on: <fault>; try <n>
  unanswered, the next in <ms> ms`, then `the archive caught up`. `health.json` has
  `"archive":{"state":"behind","fault":…,"tries":…,"next_try_ms":…,"queued":<parts>,
  "queued_bytes":<bytes>,"in_log":<records>,"behind_s":<seconds>}` (`current` once answered; the counts are in every
  state, `in_log` the records left in the log for it; `behind_s` only while it is behind, how long it has been;
  `open_records` and `open_bytes`, also in every state, are the records of the archive's open object, kept in memory
  until they make 64 MiB or a day ends, and 0 while an archiver that ended waits to begin anew). A write whose answer
  was lost is read back: these bytes there are this write's.
- **An archiver that ends begins anew by itself, or says why not** (#9833). After a panic (`archiver-panicked`), a log
  it could not read (`log-read`, `log-io`) or a write whose condition failed (`precondition-failed`), it lets go of
  what it held and opens again after 1, 5 and 15 s, 1 and 5 minutes, then every 15 minutes, until it has passed the
  place where it ended. An open the store refuses is tried again after 1, 2, 4 … s, then every 60 s. It goes on from
  its closed objects and the log, as after a restart. Before each of these, before a refused call is tried again, and
  right before each write into the private archive (`archive/`), it asks whether the world still holds its claim; a
  store that does not say is one that refuses the write. So a first process that still runs once a second one has the
  claim (a move, a restored copy) begins no more writes there. One that was under way when the claim was taken can
  still land, until its time is up (5 s plus 1 s per MiB, about 69 s for the largest object): the gap is much smaller
  than before, not closed. It makes the public history again from its first part, and publishes nothing of the day it
  is in until it has caught up, so the days' lists of minutes never get shorter for viewers. Some things do for that
  time, as after a restart: the year's count of events, and a fork's list of events since its last closed object and
  the minute that object ends in. The journal says `worldd: the archiver ended, the world goes on: <fault>; …, it
  begins anew in <ms> ms`, then `the archive caught up`; `health.json` says `behind` meanwhile. Every other refusal
  says that the history does not fit together (`archive-gap`, `archive-missing`, `archive-hash`, `archive-crc`, a
  record this build does not read, `archive-source-mismatch`: the log's record of that number is not the one that is
  archived ([what to do](#an-archive-that-is-not-the-logs)), …) or that another process holds the claim (`claim-taken`). It ends the archiver for good with
  `"state":"stopped"` and its fault, nothing is written past it, and the log on the disk is no longer cut. A restart
  meets the same bytes, and a world that is no fork may end at its start on them: look at the named object first
  ([alerts.md](alerts.md), `archive`). `"faults"` and `"last_fault"` in `"archive"` count what held the archiver up
  since the world's start, and stay once it is `current`.
- **A world's writes wait for their answer by their size.** A write's body is sent once the connection's buffer holds
  it, so a large object's tail may still be on the wire while the answer is awaited: a world's store waits 5 s for a
  write's answer, plus 1 s per MiB sent. A small write that is not answered is still found within 5 s.
- **A read the store holds is sent again at 2 s.** The offsite bucket holds about one authenticated request in a
  hundred past 5 s, one request at a time, while the link itself answers in a tenth of a second (measured 25 Nov
  2026). A world's or the directory's read (an object, its head, a listing page) whose answer has not begun after
  2 s is sent once more on another connection, with the rest of its 5 s. A store that answers neither is still found
  within 5 s.
- **A move to a new machine needs `stream_backup` current, or the spool copied with the world's folder.** A world
  that recovers from the store alone (no `stream-backup/`) cuts no part where the store's chain ends. Its first cut,
  once the world has moved past the recovered cursor, starts a new generation whose baseline holds those records, so
  it does not cut a part again at an address viewers may hold. If the store was behind, the parts it lacked are a gap
  in the stream's history.
  **One case is left.** A generation's address is its baseline's digest, and the same records make the same baseline. So
  the new machine's generation has the address of one the lost machine had begun, with other parts after it, when all
  of this comes together: the machine is lost with its spool; the end of its log is lost too; the store's head still
  names the generation before; and the new machine begins its generation at the very record the lost one did. Mostly
  that takes a lost tail that rolled over just there. In two places it is likelier, as the first cut itself begins a
  generation: in the first seconds of a new world of 1,000 things or more (#10394), and in the seconds after a world's
  ground grew past 1.5 km a side (#10197), each until the backup has put the new generation's head.
  - **What one sees:** nothing in the journal or in `health.json`. A page that gets one of the lost machine's parts from
    a cache refuses it, takes the generation once more, and then stands still at what it could play. A page whose cache
    holds none of them is well.
  - **What ends it:** the world's next generation, after 240 parts (about 2 minutes of a busy world, longer where little
    happens). Those pages then go on by themselves.
  - **What an operator can do:** wait for that. There is no command that begins a generation by hand.
  - A mark of the machine in the baseline would close it. Every reader in use refuses a baseline with a field more, so
    that waits for the next change of the baseline's format.
- **`"stream_backup":{"state":"fenced"}`** means the store's chain head is another writer's: an older instance of
  this world still running beside a newer one (on this machine or another). The fenced one never writes over it
  and stops backing up for good; its viewers are unaffected. Stop the instance that should not be running. If the
  fenced one is the one that should run (the other is gone for good), unfence it: stop it, remove its confirmed and
  tried heads, and start it; its backup learns the store's head again and writes over it. Use the planned-stop
  wrapper so the gateway cannot wake the world while the spool is being repaired.

  ```sh
  bash v2/tools/ops/world-stop.sh <world>
  ```

  With the world stopped, remove the files named `head.confirmed` and `head.tried` from that world's
  `stream-backup/` folder. Then start it again.

  ```sh
  bash v2/tools/ops/world-start.sh <world>
  ```

  A spool with no confirmed head, or one written for another store (the stream's store moved to another bucket), is
  learned again the same way by itself; a store whose head is gone gets this writer's.
- **The launcher** (`supervisor launch <world>`, the unit's `ExecStart`) reads the world's pinned build from its
  directory record (W8). The store is the directory's: `DIRECTORY_STORE_URL` (or `DIRECTORY_STORE_*`) in
  `/etc/souls/secrets.env`, which the install's drop-in gives every worldd@, or the folder `$WORLDS_ROOT/directory` on a
  machine without one. W3b's placement and archive read the same store through `supervisor directory-get`. When the store is out of reach it uses this machine's cached
  copy (`$WORLDS_ROOT/cache/<world>`), so an unreachable store holds no world down. It checks that
  `$WORLDS_ROOT/builds/<hash>/worldd` hashes to the pin (SHA-256 of the file, `1220` in front), and runs it as
  `worldd serve --dir $WORLDS_ROOT/worlds/<world>`, the world folder `worldd seed` made and `place-world.sh` placed (C1).
- **Limits per world** go in `/etc/systemd/system/worldd@<world>.service.d/limits.conf`. Never write it by hand: to
  set a world's cap, add its slug to `v2/tools/ops/units/world-limits.json` (`"eden": { "memory_max": "4G",
  "memory_low": "2G", "start_within_s": 600 }`) and install a build (`install.sh apply`, on a machine with worlds `--machine-has-worlds`, [install.md](install.md#running-it)), which writes the file for each listed world placed
  on the machine (`world-limits.mjs`, slug to instance through the world-authority map) and runs `systemctl
  daemon-reload`; the cap applies at the world's next start, or at once with `memory-bounds.sh apply` (below). A
  world not listed keeps the unit's `MemoryMax=2G`. Each world's own `MemoryMax` is what ends a world that overruns, so
  only that world is killed and restarted; `souls.slice`'s 24 GB (14 GB until 24 Nov, 18 GB until 29 Nov) is a backstop sized never to be reached (24 Nov: a 3 GB
  slice cap ended Eden when a fourth world started), and its `MemoryLow` of 2 GB lets Eden's own `MemoryLow` count. To
  put the slice and the limits on a machine live, restarting nothing: `sudo bash v2/tools/ops/memory-bounds.sh apply`
  (it backs up what it replaces and prints the undo, `memory-bounds.sh undo <backup>`); `memory-bounds.sh check` reads
  the effective values back from systemd and the cgroup files. `start_within_s` is how long `deploy` waits for the world to
  serve (120 s when not listed). Once a build with this and #4069 is installed on production, the hand-added drop-ins
  `worldd@<Eden>.service.d/40-memory.conf` and `30-start-timeout.conf` can be removed (`systemctl daemon-reload`
  after): `limits.conf` carries Eden's 4 GB (it sorts after `40-memory.conf`, so it already wins), and worldd's start-up progress replaces the raised start timeout.
  There is never a `CPUQuota`: it throttles the clock and slows world time. `MemoryHigh` stays `infinity`: below the
  limit with no swap it throttles a leaking world to a crawl that never reaches the limit (one leak run with
  `MemoryHigh` at 75 % of the limit: no exit in 10 s, the neighbours' tick 99th percentile up 11 and 18 %), a world held slow instead of restarted.
  A world past `MemoryMax` is ended by the kernel (`oom-kill`) and restarted, or held after the third time in 30 minutes (#8105); file cache from log writes is reclaimed
  before that and never ends a world.
  A world runs with two allocator arenas (`MALLOC_ARENA_MAX=2` in `worldd@.service`), and 30 s after it first
  listens it gives back, once, the memory its start-up freed; its log says `memory: start-up memory given back:
  anonymous <before> MB before, <after> MB after, in <n> ms` (M2, #5482). Before this an idle world held about twice
  what it used. Since M3 (#5483) a world's allocator is jemalloc, which gives back a page left free for about ten
  seconds on its own background threads, busy or idle, so the two above and the give-back after a backlog of ticks that
  waited for the disk (`answers::TRIM`) no longer matter (glibc keeps only what C code allocates); `health.json` has `"memory":{"in_use_bytes":<n>,"held_bytes":<n>}`: held well above in use is memory
  kept, in use growing by more than the archive's `open_bytes` is a leak. A release does not install `worldd@.service` (its move ships only the directory's and the origin's
  units): the install does, on a machine with worlds by its [launcher step](install.md#the-launcher-alone), and a world takes the unit's environment at
  its next start.

## An archive that is not the log's

A world's archive holds its log's records again, packed and numbered. `archive-source-mismatch` says that one of them
is not the log's: the archive is of another life of the world, as after a restore that ended before the archive did.
The world runs, writes no history, and never cuts its log. A restart mends nothing. `ops` is the release's
(`/var/lib/souls/releases/<sha>/bin/ops`); it reads the store from `$WORLDD_STORE` or `$DIRECTORY_STORE_URL`, with the
settings the machine's worlds start with, and the world's store generation from its folder.

**Look.** `ops archive-compare <instance> --dir <the world's folder>` reads the archive and the shipped log from record 0
and compares them, record by record, as far as the archive reaches. It writes nothing and the world may run meanwhile; a
read-only key is enough. It reads as much as the world has ever logged, 16 pieces at once, and says once a minute
how far it is: reckon with two to three minutes for each day the world has run (9,400 pieces, about a day, took 137 s from
a stand-in store that answers after 0.14 s; not measured on a real world). It ends with 0 and `the archive's <n> closed
parts are the log's` (a fork's: records), or with 1 and why:

| it says | what to do |
|---|---|
| `archive-source-mismatch` | the first record that differs, and its object: make the archive again, below |
| `archive-hash`, `archive-crc`, `archive-missing`, `archive-gap` | an object is damaged or gone: the same |
| `archive-ahead` | the archive holds records the shipped log lacks. A running world: compare again a minute later. A stopped one: its last records may not have been shipped, and nothing else holds them, so keep both as they are and file an issue |
| `archive-remake-unfinished` | a remake was cut off: run it again. First make sure that none still runs |
| `log-ends-early` | a piece of the shipped log is missing: the log ends before its mark, the last record the world's directory record says is stored. Neither command goes on. Keep both as they are and file an issue |
| `archive-head-missing` | the archive has no head (or, a fork's, not its base), but objects of it or a copy put aside are there. When it names a copy: make the archive again by it, below. Else keep all of it as it is and file an issue |
| `archive-bad` | the archive's head, or the mark of a remake, cannot be read. Neither command goes on. Keep everything as it is and file an issue |
| `archive-older-epoch` | the archive also holds records of an older epoch, which this tool does not know. Keep it and file an issue |

On the machine of the worlds, start this and the remake below under a memory limit of its own, so that a peak ends this
command (`Killed`) and never a world, as root: `systemd-run --scope -p MemoryMax=1G -p MemorySwapMax=0 ops
archive-compare <instance> --dir <the world's folder>`. Without the second limit the command goes on in swap instead.

**Before a release** whose worlds look at their archive more strictly than the last one's, run it once for each world: one
that differs is found while it still runs as before.

**Make it again.** `bash v2/tools/ops/world-stop.sh <world>`, then `ops archive-remake <instance> --dir <the world's
folder>`, then `bash v2/tools/ops/world-start.sh <world>`. It first reads the whole shipped log, and changes nothing if
that ends before its mark. Then it copies the archive to `aside/archive-<generation>-<seconds>/` in the store and reads
each copy back, takes the old one away, packs the log into a new one and compares that. An archive that is the log's
already it leaves as it is. It reads the log up to four times, so it takes up to four times as long as a look, and the
world is stopped meanwhile. A request that the store does not answer it makes again, up to five times.

It holds the lock of the log in the world's folder all the while, so a world that runs is refused (`log-locked`), and so is
a second remake, and the world cannot start meanwhile. A folder without a log has no lock: that is refused too
(`log-missing`). `claim-taken` says that the world last ran from another folder: use that one, with the world stopped
there. `--without-lock` goes on without the lock and without that check, also with `--generation` in place of `--dir`:
then nothing here tells a running world for sure. A running world writes its directory record only with a checkpoint, at
most once in ten minutes; a remake that sees it written stops (`archive-world-runs`), but a shorter one passes over it.
So first make sure that the world is stopped on every machine.

One run at a time. Cut off at any place, it is finished by running it again; when only the connection dropped, first make
sure that the run has ended on the machine. Without the lock a second run takes over, and the first stops
(`archive-remake-other`). If the archive that is there by then is ahead of the log, the next run takes nothing away
(`archive-ahead`, above).

**An archive without its head or its base** (`archive-head-missing`), as a remake that was disturbed can leave it. With the
world stopped and no remake running: `ops archive-remake <instance> --dir <the world's folder> --from-copy <label>`, the
label one of those it named (`archive-<generation>-<seconds>`). It takes only the archive's identity from that copy and the
records from the shipped log, and first puts what is left of the archive aside too. Its last line names both copies, and
says when what was left reaches past the log's end: then nothing else holds that. Then compare.

The world's start then makes its public history from the new archive. The copy under `aside/` stays: it may be the only
place that holds the records of the other life, and the last line says so when it reached past the log. Delete it only on
the owner's word.

The drill is part of `cargo test -p ops --test world_restore` (its step A5): a restored world is given another last
record in its archive, its archiver ends by name, a remake while it serves is refused, and after the one that follows its
stop it archives on.

## The machine is full

Every placed world stays in memory, so the directory asks the machine before it makes a new one (#5491,
`v2/crates/directoryd/src/worlds/list/fit.rs`). At each new create it reads its own slice's live numbers
(`memory.stat` `anon`, `memory.max`, `pids.current`, `pids.max`) and refuses the create when
`anon × 5/4 + (pending + 1) × new_bytes × 5/4 + reserve` is over `memory.max`, or `pids.current + (pending + 1) × 45`
is over `pids.max`; `pending` is every account's creates still being placed. Site owners are held to it too. A file
that cannot be read, or a cap of `max`, is not checked. The directory's start log names the numbers it read, or
`fit: not readable, creates are not checked`.

With more than one machine (#6540), the machines fill in the machines list's order: a new world goes to the first
machine marked accepting that has room by the same rule, `pending` counting that machine's own creates still being
placed; another machine's numbers come from its host agent's `facts`, and a machine whose agent does not answer is
passed over. Its machine is written once, at placement, in the world's row and the map of placed worlds, and a world on
another machine gets its route on this one (this machine's host agent's `route`: that machine's name, its gateway at
that machine's listed address), so it is reached at the one address. Only when no machine has room is the create
refused.

- **The maker** reads one line on the page: `Every machine is full. Try again later.` (`world-limit-machine`, a 429).
- **The owner** is told by the watcher's `full` trouble (#6378), not by this refusal: a machine full while another has
  room says new worlds go to the next machine; every machine full says to add a machine.
- **What to do:** add a machine to the machines list, or archive a world nobody uses, which frees its memory; more room comes from the scaling plan
  ([scaling](../../../docs/architecture/scaling.md)), not from raising these numbers. The guard stops a crash; it is
  not the plan for more worlds.
- **Settings** (the directory's environment): `DIRECTORYD_FIT_NEW_BYTES` (a new world, default 1 GiB),
  `DIRECTORYD_FIT_RESERVE_BYTES` (kept free, default 2 GiB), `DIRECTORYD_SLICE` (the slice's folder, default
  `/sys/fs/cgroup/souls.slice`).

## Held only when no retry can help

There is no start limit (`StartLimitIntervalSec=0`) and no breaker. Every failure is retried, the delay growing from
100 ms over 10 restarts to 29 s and staying there, for ever. A pin naming a build that is not on the machine fails
`build.missing` (exit 78) and is retried like any other failure: put the build on the machine
(`$WORLDS_ROOT/builds/<hash>/worldd`) and the world serves at its next try, within 29 s. A planned stop or restart
(`systemctl restart`) is no failure.

There are two exceptions. The first (#7783) is a launch that no retry can fix. The directory may answer that it holds no record of the
world (`pin.missing: record-missing`), or the world is archived, by its row in the world list or by its fence on this
machine, or that fence is there and bad.
Either way the launcher writes `exit held: <reason>` and exits 76, and the unit does not restart it
(`RestartPreventExitStatus=75 76`). The world is `held`, and the watcher's look lists it as trouble with that reason.
Before #7783 such worlds looped every 29 s for ever. Bring one back by fixing the reason, for example by pinning it
(`supervisor pin`) or restoring its record, then `bash v2/tools/ops/world-start.sh <world>`. A store that is out of
reach with no cached copy is still `pin.missing` (exit 77) and is retried.

A launch that cannot learn whether the world is archived starts nothing and is retried: a world list that does not read,
settings of the store that are wrong, or a folder of fences that cannot be looked into. It exits 80, `archive.unread` in
the restart record, and its journal has the reason: `launch: archive.unread: <reason>`. Mend that, and every world that
waited starts at its next try, within 29 s. It is not started meanwhile, because it might be archived; a store out of
reach is the one exception, as before: this machine's fence and its cached pin decide then. A world whose accepted
handoff is just being finished starts: its row says whether it is archived.

The second (#8105) is a world the kernel killed for memory three times within 30 minutes. It would take memory and
processor time from every other world for as long as it looped, so its next launch is refused the same way:
`exit held: oom-kill: killed for memory 3 times within 30 min`, exit 76, state `held`.

- **What counts:** only an end systemd itself gives as the unit's result `oom-kill`. A crash, a wedged clock, a stop
  that ran out of time, a release's restart and a planned stop never count, and each world is judged by its own record
  alone. A kill because the whole `souls.slice` was full has the same result and counts too.
- **It lasts:** the hold is in the world's restart record on disk, so it outlives a reboot, a release and a plain
  `systemctl start`: each of those runs the launcher once, which exits 76 again and starts no world.
- **It is told:** the kills as they come, then the hold once, with its reason; the daily message names the world and why
  until it is let go.
- **Let it go:** `bash v2/tools/ops/world-start.sh <world>`. It clears the hold (`supervisor unhold <world>`, the line
  `unheld` in the record) and starts the world; its kills are counted afresh, so one that still leaks is held again
  after three more. On a machine without these scripts: `supervisor unhold <world>`, then `systemctl start worldd@<world>`. A release leaves a held world on the build it had (`left as it is: not serving before the move`):
  to bring it back on a newer build, pin that build first (`supervisor pin <world> <hash>`).

`v2/tools/ops/o1-hold.sh` runs all of this under a real systemd, as an unprivileged user on Linux.

## Words that do not read (`text-corrupt`)

A world keeps its words in `log.text/text`, and the list of the hidden and the erased ones in `log.text/removed`. Up to
and including 0.197, a start that finds one of the two damaged ends, exit 1. The unit tries again for ever
(`restart-loop`), and no try can succeed: the file stays as it is. The last line of each try in
`journalctl -u worldd@<world>` names the file and the byte: `worldd serve: the text store: text-corrupt: text: the
record at byte 8421 does not check`; `removed:` in the place of `text:` for the list. A later release starts such a
world and mends its files by itself ([restore-stores.md](restore-stores.md), #9986). Where a record's length is
damaged so that it points past the end of the file, 0.197 says nothing: it starts without the words from there on
(#9956), and this section does not help.

As root on its machine, from a checkout of `main` in which `cargo build --release -p ops` has run:

```sh
bash v2/tools/ops/world-words.sh <world>
```

Both files only grow and each record keeps its place, so the backup's copy is an earlier beginning of the same file. The
command stops the world, reads that copy from the bucket, puts after it what the world's own file has beyond the copy's
end, and starts the world. It writes nothing to the bucket, and says what is lost and where the damaged file is kept. It
reads the world's whole log on the way, so an old world takes minutes and, meanwhile, the room of its log.

- **What is lost:** nothing, when the damaged byte lies within the copy. Past its end, the words from the damaged one
  on: they were said after the last copy, which is at most 270 s old while `backup` in `health.json` says `current`.
  What was erased or hidden stays so. The next words said take the places of the lost ones: an old event in the history
  can show a newer sentence. Where the lost one was hidden or erased, the new one in its place is not read either, and
  an erased one's words are deleted at the next start.
- **A second damaged place** is named by the next start: run it again.
- **When it says that the world could not be read from the bucket,** nothing has changed and the world stays stopped. The
  line above names the reason: mend that and run it again. At `backup-sealed`, check first that the file
  `SOULS_BACKUP_KEY_FILE` names is the key the backups were made with: a wrong key gives the same line, `--no-copy` then
  gives up words that the backup has, and the world's next save replaces that copy. With the right key it is a copy that
  does not read:
- **When it says that the copy does not read either,** nothing has changed and the world stays stopped. For `text:` run
  it again with `--no-copy`: the world comes back without the words from the damaged one on, and the kept file still has
  them. For `removed:` it refuses that, and also a damaged place past the copy's end, because words that were erased or
  hidden would be read again: keep the world stopped and file an issue with the line.
- **When the command is cut off** (a lost connection), the world may stand stopped, and a `words-mend.…` folder with
  people's words is left in `/var/lib/souls`. Run it again: that is safe, for the file is replaced in one step. The
  folder that was left may hold the only file with the lost words, so it goes when the other does:
- **Afterwards** remove the folder it names (`words-mend.…`, root's alone: people's words are in it), once the world has
  run for a day and `backup` in its `health.json` says `current`.

## The health record

A world that cannot start writes nothing, so the supervisor keeps its own, in `$WORLDS_ROOT/health/`:
`<world>.log` (the restart record: `start`, `ready`, `exit <what>`, `stop`, `unheld`, with times in ms) and `<world>.json`.

```text
bash v2/tools/ops/world-health.sh <world>
```

It runs `/usr/local/lib/souls/supervisor health <world>` with `WORLDS_ROOT=/var/lib/souls/worlds`; without a world's
name, `supervisor health` prints every world's record. A planned stop and start: `bash v2/tools/ops/world-stop.sh
<world>`, `bash v2/tools/ops/world-start.sh <world>`.

`state` is `running`, `starting`, `restarting`, `stopped`, `held` (refused for good, not restarted, #7783, #8105), or
`restart-loop`: started five times in five minutes and not serving. `count` is its starts in the last five minutes, `failures` its failures since it last served,
`last_exit` how it last ended (`build.missing`, `build.mismatch`, `pin.missing`, `tick-stalled`, `clock-panicked`, `oom-kill`,
`watchdog`, ...) and `next_try` when the next start is due (ms; systemd's own timer decides, this is its schedule).
Turning `restart-loop` into a message to a person is O15's.

| last exit | what to do |
|---|---|
| `build.missing` | the pinned build is not on this machine: stage it (O18), or pin one that is (O7) |
| `build.mismatch` | `builds/<hash>/worldd` is not that build: put the right file there |
| `pin.missing` | the store out of reach and no cached copy: retried until the store answers |
| `held: …` | refused for good, not restarted (#7783): no record of the world in the directory, or it is archived; fix that, then start it |
| `held: oom-kill: …` | killed for memory three times within 30 minutes, not restarted (#8105): find what grew, then `world-start.sh` lets it go |
| `oom-kill` | the world passed its `MemoryMax`: read its last lines in `journalctl -u worldd@<world>` |
| `tick-stalled`, `watchdog` | the clock was wedged, no tick for 15 s: K7's record of the stalled tick is in the journal |
| `clock-panicked` | a fault in the engine ended the clock thread: its words and place are the run's last line in the journal; report them. Retried like any other failure, 100 ms later at first and 29 s at most |

A world is served under its own header, `<world>/header` (K16), the one its log names, never one the build rebuilds;
`header.kinds` beside it keeps each pinned kind's owner. When a build pins a kind at another revision, the start's
`header:` line in `journalctl -u worldd@<world>` lists each kind taken at the world's revision, those the world cannot
make until it is reseeded, and those with no definition here. A start that refuses its header says why:

| refusal | what to do |
|---|---|
| `header-missing` | no `header` file, and the log names another header than this build's: restore the folder's `header` and `header.kinds` from its backup, or reseed the world |
| `header-mismatch` | the `header` file is not the header the log names: restore it from the backup (never hand-edit it), or reseed |
| `world-identity-mismatch` | the `header` (or the folder) is another world's: the folder holds files of two worlds; restore it from this world's backup |
| `text-corrupt` | 0.197 and before: the file of its words is damaged; [one command](#words-that-do-not-read-text-corrupt) brings the world back |

## The runs (O1's proof)

`v2/tools/ops/o1-leak.sh`, `o1-builds.sh` and `o1-crashloop.sh`, as root on a disposable Linux machine with cgroup v2
and systemd 254 or later, never one that runs worlds. Build first (`cargo build --release -p worldd -p supervisor`
and `cargo build -p worldd`), then `O1_BIN=<the cargo target folder> bash v2/tools/ops/o1-leak.sh`. Each prints a
table, two repeats, and exits non-zero when a row misses its bar.
