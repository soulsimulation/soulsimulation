# The archive and history bundles

Engine v2 V3 (#2712), contract T7 in [TRUNK.md](TRUNK.md): the log is what is kept for ever, and everything else is
a view of it. This page fixes how the sealed log becomes objects in a private bucket, how the public history a
browser plays is packed from them, and what that costs in object writes. Code: `v2/crates/archive` (packer, restore
tool, write count) and `v2/crates/replica/src/history` (the bundle and day-index formats). Checks:
`v2/crates/archive/tests/archive.rs`. Seeking, the event index and the coarse levels are V4's (#2713), below; checks
`v2/crates/archive/tests/seek.rs`. The page's history, scrub bar and links to a moment are V9's (#2719,
`apps/web/src/v2-engine/history.ts`); `cargo run -p archive -- pack` archives a stream-check run's log into a folder it serves. Not
here: ten-second shipping (O3, [log shipping](runbook/log-shipping.md)), serving a restored world (O12,
[restore](runbook/restore.md)), removal (W7, [audience.md](audience.md)). Search by Soul (W6, #2825) and the corpus
check (V18, #2759) were not built.

## Forked worlds and checkpoint-based archives

A filtered fork starts with a real K5 checkpoint, often at a high effect sequence and with a pinned root other than
`souls:place`. Its archive does not pretend to start at sequence zero. On first publication, the server captures
its original sealed record-zero fork checkpoint before pruning can start. It validates CRC, hashes, full header
identity, that every kind in it is one the header pins or the world defines itself (#9805), the exact initial K4
boundary, and canonical replay agreement with the newest engine checkpoint and complete log. Missing required
original source refuses by name; the engine still restores its newest checkpoint. Those exact original bytes are stored privately as `archive/base/<SHA-256>`. The head's optional field
5 binds that object. A legacy constructor explicitly refuses a based head; legacy heads and format-1 bundles
retain their existing encoding and aligned windows.

For a based head, record numbers are physical K4 record numbers. Validated K12 input records are retained alongside
the original Parts, and replay skips inputs using the existing canonical replay rule. A missing local prefix may
be recovered only from validated O3 shipping records with their actual takeover boundaries. Missing source or a
changed duplicate is refused by name. Restart always uses the original archived base, even when the engine has a
newer ordinary checkpoint. Store-only restore needs the private base, manifests and objects, not the local world.

Based objects use `archive/obj/<epoch>-<first>-<SHA-256>`. Each closed range has an immutable manifest at
`archive/range/<epoch>-<first>-<object SHA-256>`, linked to its predecessor; only the head advances with CAS.
Header, base, ranges and source objects are create-only and an existing key is accepted only for identical bytes.
This prevents a crash between object publication and head CAS from overwriting source on retry.

Based public bundles use format 3 (#8923; format 2 carried whole-projection digests and is refused by name,
`history-format`, and made again from the archive): format-1 fields 2–6 retain their header/start/length/live
snapshot/view meaning, and field 7 carries an authorized observation chain. Its digests are
`replica::stream::public::digest`: each keyed field's rows in 256 buckets by id, each field hashed from its bucket
hashes, the digest the SHA-256 of field 1, field 7 and the field hashes, so the archiver hashes again only the buckets an effect changed. Its version-1 fields are: header hash (2), initial
public projection (3), physical record/effect-offset cursor (4), rows (5), terminal projection digest (6), terminal
cursor (7), and original private-base digest (8). Each row binds the genuine physical cursor, effect sequence and
world time, prior/result public digests, and the existing public projection delta. A node's row over 64 KB that changed
only in some rows of one field, as a ground dug in one tile, is told in the delta as those rows (`FIELD_ROWS`), so a
minute of many digs holds their tiles and not the ground again for each. The producer validates each
whole canonical Part first. The projection retains authorized carry/flight state and real opaque parent references;
it never publishes private flight identity, private arrived bookkeeping or private fields. References and genuine
Sampled records are scrubbed before hashing. A private-only change emits no observation row or private timestamp. The same existing
text Store is opened once before archive replay; its current redaction list is checked at each publication boundary.
A changed list rebuilds only derived public bundles/indices from the original private base and records, using new
hash-addressed bundle keys. Store-only rebuild accepts that same authoritative list; no removal metadata is added
to the archive and immutable cached objects are never rewritten.

The reader validates the whole observation chain: after each row it hashes again only the buckets of the rows that one
changed and compares the digest with the row's, and after the last it hashes the whole state once from its values. It
keeps carry context internally across Return/Settle/Arrive and
idempotent arrivals, and returns the same live public history state and sampled-motion API as before. Its hash is
of that returned state. The native reader and the existing WASM `historyAt` caller use the same `state_at` path;
there is no second transfer or movement implementation.

Based windows are rolling sixty-second windows anchored at the first genuine public observation, so an initial
observation at 59.5 seconds belongs to [59.5,119.5), not an overlapping shortened aligned window. A seek before that
observation returns `history-none`; the existing previous-day search covers windows crossing midnight. Bundles
are immutable at `bundles/<day>/<start>-<SHA-256>`. Extending an open window produces a new key and CAS-replaces only
that start's row in the day index. Older cached indices still name exact unchanged bytes for sixty seconds: then the
copy that no index names goes, in the store and in the world's folder (a page keeps an index for five seconds and gives
a read thirty). They go at most sixteen at a time, on the thread that saves. One that the folder's own index still names
stays until the newer index is placed there. A copy that cannot be deleted is said once and tried again, and the next
start removes what a stop left.
A minute, once begun, is never opened again: a record that is a tick older than the one before it stands in the minute
that is open. Replaying the same base and source rebuilds the same bundle and event/count index hashes.

The server mirrors only the validated header, bundles, bundle day indices, the files of large grounds and
`history/everyone` event/count objects into the existing world `history/` export, using atomic writes and refusing symlink traversal. The public
pointer names `history/`, resolved by the existing configured world history URL. Private base, checkpoint, source,
range, head and input objects remain private. This export does not add a proxy route or a storage lifecycle.

A file system cannot hold a day's event index at `events/<day>` and its split hours at `events/<day>/<hour>`. Once a
day has a split hour, its index sits in the day's directory as `events/<day>/day`; an index placed earlier as a file
moves there. The viewers' origin serves it at the day's URL, so readers fetch the same keys. A copy the mirror cannot
place is skipped: the store holds it, `health.json` counts it (`history_export`: `faults`, `last`), and each key is
logged once. A file of a large ground is written once and never again, so one that was skipped is copied again as a
day's index is written, sixteen at most each time (#10197). Bytes that fail their check (header, index, bundle, event
or count) are still refused, so a corrupt archive stops the start; a ground's file that does is skipped with one line,
and a page that looks for that square of the past finds none.

A served world places its copies on a thread of its own (#8031), so the archiver's next store write never waits for
the last one's copy: a key written again before its copy is placed waits once, with its newest bytes, and stays in
`history.pending` until they are placed. `health.json` says what waits (`history_copies`: `waiting`, `waiting_bytes`).
A day's index sorts its day's waiting bundles: one is dropped when a newer one it names waits too, and those it names
are placed before it, so the directory's index never names a bundle whose copy still waits. The waiting copies keep at
most 64 MiB in memory (#9795), the day indexes aside: past it a key waits without its bytes, which the thread reads
from the store at its turn, and `waiting_in_store` counts those: above 0, the directory does not keep up with the
world.
The folder store (one machine, no object store) locks each key on its own, so a slow write of one key never holds
up another's, as in an object store.

## The objects

All keys are under the world's prefix. Every value is T0's deterministic CBOR ([encoding.md](encoding.md)); a key or
a store path inside a value is a byte string, since text in v2 is always a name.

| Key | Holds | Written |
|---|---|---|
| `archive/obj/<epoch>-<first record>` | An **archive object**: deflate (RFC 1951) of `{1: format, 2: T6 header bytes, 3: first record, 4: [record, ...]}`, then the CRC-32C of the compressed bytes, little-endian | Once, create-only (`If-None-Match: *`); never changed |
| `archive/day/<day>` | A **manifest**: `{1: format, 2: world day, 3: [[key, epoch, first record, records, SHA-256], ...], 4: previous day's manifest}` | Each time its day gains an object, over the version it read (`If-Match`) |
| `archive/head` | The **head**: `{1: format, 2: root id, 3: root kind, 4: newest manifest}` | When a new day's first object is written |
| `bundles/<day>/<start µs>` | A **bundle**, deflated (RFC 1951): `{1: format, 2: header hash, 3: start µs, 4: length µs, 5: snapshot, 6: view}` | Once, create-only, when its window closes |
| `history/f/<hash>` | A file of a large ground ([viewer-cache.md](viewer-cache.md), rule 7): a sheet or a square, by the hash of what it holds | Once, before the first bundle that names it; kept as long as the world's archive |
| `bundles/<day>/index` | A **day index**: `{1: format, 2: day, 3: [[start µs, key, SHA-256 before deflate], ...]}` (4: rule 6, thinned; 6: rule 6, unsure) | When the day closes, and at shutdown; empty, ahead of its first bundle, when the day before is first written, so the day after a day with a bundle has an index from its first minute, still or not. A day after a still day has none until its first bundle |
| `history/everyone/events/<day>` | A **day of the event index** (V4): `{1: format, 2: day, 4: [kind, ...], 5: [[at µs, kind number, node, actor], ...], 6: [split hour, ...]}`, the rows of its hours that have no object of their own | When a later day's event arrives, and at shutdown |
| `history/everyone/events/<day>/<hour>` | An **hour of the event index** (V4), an hour of 1,000 events or more: as a day's, with `3: hour` | When a later hour's event arrives, and at shutdown |
| `history/everyone/counts/day/<day>` | A **day's counts** (V4): `{1: format, 2: 1, 3: day, 4: [kind, ...], 5: [[ten-minute slot, kind number, count], ...]}` | When a later day's event arrives, and at shutdown |
| `history/everyone/counts/year/<year>` | A **year's counts** (V4), 365 world days: as a day's, `2: 2`, a slot a day | With each day's counts |

1. **Records are K4's, as stored:** each is one tick's T6 part, which names its header by hash
   ([effects.md](effects.md) rule 7). K4's log file holds the epoch and its salt, not the T6 header, so each object
   carries the header's stored bytes once: an object is read and replayed with nothing else.
2. **An object closes** at 64 MiB of records (some minutes of the busy load below), when a record falls in a new world
   day, or at shutdown. A packer that starts on a world already archived reads the head and the newest manifest and
   goes on after its newest object of this epoch; records it already holds are passed over, and a gap is refused.
   The bundles and the event index are fed every record from the log's first: a log the compactor cut (#3837) starts
   past record 0, so at the start they are first brought to the cut from this epoch's closed objects, one at a time,
   each checked, and published as a log never cut publishes them (`Archiver::resume_public`, #6761).
3. **The packer runs off the clock thread** (`Archiver::spawn`), handed each record once it is under K4's durable
   mark, as R3's view tier is. The objects are the archive; manifests, head, bundles and indexes can all be made
   again from them.
4. **Restore** reads the head, follows the manifests back to the first day, fetches every object, checks its SHA-256
   against its manifest and its CRC-32C, checks that records run on without a gap in each epoch, starts the tree at
   the root the head names, and replays every record with K5's `replay`. No local file is read.

## Bundles

5. **The history level** is the root's public view at R3's `sampled` level (T7 rule 3: a moving node's samples
   thinned to one a world second). R3 builds no separate history level, so bundles pack this view as it arrives.
   Size at the `record` load (100 bodies moving, ten steps a tick): 6,000 records and 1.1 MB a one-minute bundle,
   one record per moving body a second, about 180 bytes each, before deflate (18 kB a world second).
6. **A bundle is one minute of world time** (windows on minute boundaries; five until V4, which shortened them so a
   seek fetches at most a minute of view, rule 13), with the public snapshot at its
   start: `{1: [[id, node], ...], 2: [[id, link], ...]}` in T6's state layout, nodes and links whose audience is
   everyone, every reference passed through the redaction list. What is in a closed container is in neither, by the
   rule of the event index (rule 9, #8861, `replica::history::shown`): a thing put inside is removed where it lands,
   by the world and with no event; one taken out is made where it lands; an entry at a thing inside, or a link to one,
   is not told. A link a node in the open owns to a thing goes with it and is made again, by the world, where the thing
   comes out; a thing in flight whose old place or destination goes inside is first put back where it was (#8938).
   A leave is told only when the copy has the place it goes to, and a link only when the copy has its ends. A thing
   whose leave was not told is shown where it was until it lands; if the copy has its holder in flight then, that
   flight is put back first; a link such a thing owns, lost meanwhile, is made again when it lands (#8954).
   A link that a thing in flight carries to a thing gone inside meanwhile ends when the first lands (#3915).
   With a closed kind the bundler keeps the whole world beside the public's copy, to know what comes out.
   **A minute whose bundle would hold more than one may inflate to (144 MiB) is left out** (`Bundler::fitting`): no
   index names it, or, in the run that saved its beginning, only that. The minutes around it are as ever, each with the
   whole public state at its start, so a seek into it finds the minute before. `health.json` counts it
   (`history_export`) and the log says it once. One that an older build stored is passed over at a start, and the remake
   removes it; a damaged bundle still stops the start.
   A window with no public record writes no bundle, so
   **a still world writes nothing.** A bundle is a view: its format may change, and bundles are made again from the
   archive (`rebuild_bundles`, given the world's closed kinds, as the archive tool's `record` and `restore` take
   one); the archive's format is the one kept. A world makes its bundles again at each start with the index (rule 9),
   and a window the remake no longer writes is gone after it (#8939): once the run has passed a window, a bundle the
   last run left there that it did not write again leaves its day's index and then the store (`Shelf::drop_stale`;
   a fork's open, which makes every window again, drops them all at once). A served world's export copy goes with
   it. A bundle that is made again and that the store has as it was made is neither sent nor read back (#10008): the
   store's list, which a start reads anyway, gives each object's size and ETag, and the ETag of an object put in one
   piece is the MD5 of its bytes. Any other ETag, or a list without them (the folder store's), and the bundle is
   written if none is there, else read and compared. **A bundle is stored deflated** (#3284,
   `bundle_stored`): its snapshot repeats in every bundle and is most of a quiet minute's bytes, and deflates to about
   a twentieth. The day index names the SHA-256 of the bytes before deflate, so a reader inflates (to a limit) and
   then checks, and a bundle made again is equal by what it holds, not by how it was compressed. Measured below
   (rule 14).
   **A large ground is not in its bundles (#10197).** A bundle holds the public state at its start, a fork's twice, as
   its snapshot and its baseline. With a ground of 4 km a side that was 86 MB in every minute in which something
   happened, and a fork's 172 MB, more than a bundle may inflate to. A ground in more than 49 squares of 256 m, in a world that
   keeps tiles in blocks, stands there as its sheets' names, as in the viewers' stream, and a land edit as the new
   names (`replica::stream::named`). In the minute in which a world made before is turned to blocks its ground stands
   whole up to that entry and by its names after it, and the other way round when it is turned back. The sheets and squares are files of their own, `history/f/<hash>`, stored once
   each. One that a start reads and finds damaged in the store is removed there, and the start's remake writes it again (a
   fork's at its next start). A start reads those its export directory lacks or that are pending, and every one at each
   16th start or a week after it last did. They go only with the minutes that need them (below), or with the world's
   whole archive. Every other world's bundles are as they were, byte for byte, and a bundle from before, its ground in
   it, is read as ever.
   **What a day's index says while a start makes the history again (#12168).** It keeps the rows that are there, each until
   it is made again or the run has passed it, so a moment is answered as it was before the start. Where rows may be
   missing, its key 6 says so, `[[from µs, to µs], ...]`, or `[from µs]` for on without an end: from each minute that the
   store has and no row names to the next row, until the run has passed it; and on the last day from its last row on, for
   a world that was killed had more in its log than it had saved. A reader asked for such a time says that it is not
   there yet, never the row before it. Until the run has taken all that the world had saved, no open minute is
   published: half made, it would take the place of the whole one. Then no index has key 6, and each is what a run on an
   empty store writes. A build that does not know the key reads the rows as ever.
   **The latest minutes come first.** Meanwhile a second maker (`v2/crates/archive/src/live.rs`,
   `v2/crates/worldd/src/serve/latest.rs`) goes on from one of the world's two checkpoints on a thread of its own, reads
   the log after it and then follows the log, so its work does not grow with the world's age. It begins twelve
   seconds after it is asked, when what the start itself needs of memory has passed its most, and its copies of the world
   share what does not differ. It begins only where the memory limits of the world's group leave room for it beside the most
   the world has taken since its start, and ends where little is left: until there is room the latest minutes wait for the
   run, late and never wrong. Its minutes are the run's
   own, under the same keys. They are stored only when the first of them is no later than the newest minute that the store
   has and an index names, oldest first, each day named before anything of the next is stored: **between two minutes in the
   store none is ever lacking unsaid**, since a run that is killed leaves no word of it. Once they are, the last day's
   index is unsure from the time on before which everything is stored, a few seconds ago in a world where things happen,
   and not from its last row on. **It never says more than is stored**, so it stays true when the second maker, the
   archiver or the process ends there, for whatever reason, and nobody has to take it back. Where no checkpoint is old
   enough (the world stood still since before both, or the store lagged behind them), the latest minutes wait for the run,
   as does all when it fails; what it had stored by then stays.
   The world listens before its archiver has the claim and the store's answers, and until then nobody knows what the
   indexes lack. So before it listens it writes key 6 into the copies in its `history/` folder, for every time they name
   no minute for and for their last minute, and each is the store's again once that says what is missing.
   **The oldest hours may be thinned (#10378).** Without a limit every minute stays for good. A world given one
   (`WORLDD_HISTORY_MOST_BYTES`, [operations](../../docs/operations.md)) keeps every minute until its bundles and its
   ground's files weigh more than it, each file counted as 16 KiB at least; then the oldest hour keeps its first
   minute only, then the next (`Shelf::thin`, `v2/crates/archive/src/thin.rs`). The hour of the newest minute and the
   one before it stay whole. When no hour is left to thin nothing more goes, and `health.json` says so.
   A minute that stays needs no other: it holds the public state at its start. A ground's file goes when no minute that
   stays needs it, from the first minute that named it to the last, and only after those minutes are gone.
   The order: `history/kept`, the mark, says before which world time only the first minute of each hour is kept; then
   the day's index is written without the others, its key 4 saying the same for that day; a minute later their bundles
   go, a few at a time and at most once a second, and a minute after those the files. A folder that did not take that
   index (a full disk) is given it again each minute, and keeps the minutes it names until a minute after it has. The archiver's thread does it, never
   the clock's, one hour at a time, after it has asked for the world's claim. Every start goes by the mark as it makes
   the history again, so it finishes what an end in the middle left and brings nothing back. The archive's objects and
   the event index are never thinned: with the mark removed, a start makes every minute again, byte for byte.
   A fork's history is its own: it is made from the fork's checkpoint, never from its parent's minutes.
   **The uploads the past needs.** A minute shows a creator's kind by its record, which names its model by hash; the
   file itself is in the world's `uploads` folder, not in the bundle, and a replay asks for it by that hash. So the
   archiver notes each upload a definition ever named while it makes the history again at a start (`past.rs`; no stored
   minute is read), and the world writes the names to `<world>/uploads.past`, with the time, by the machine's clock, up
   to which they are all there (`replica::history::uploads`): within five seconds of a new name, else once a minute. The
   gateway removes no file named there unless the creator says so ([install](runbook/install.md)). A world that never
   recorded a history writes an empty list. The file is made again at each start and is in no backup. An uploaded
   picture that a thing shows by its address, in words, is not among the names. An upload that was
   removed before stays away, and its thing is drawn without its model, until the same bytes are sent again.
7. **No words.** A record holds text by reference only (`{21: id}`, T8 and K4), so objects and bundles do too. Words
   reach a viewer beside a reference, at delivery ([audience.md](audience.md) rule 8), never from history. The check
   decodes every object, record and bundle, refuses a reference with words beside it, and searches the bytes for every
   word the world's text store holds.

## Seeking, the event index and the coarse levels

8. **A seek** (`archive::seek`, applied by `replica::history::seek::state_at`, which builds for WASM) gives the public
   state at world time `t`: it reads the day's bundle index, takes the last bundle that starts at or before `t` (a
   day with none, or with no index after a still day, sends it to the day before, back to the newest day that has
   one: a year at most, never before day 0; in a thinned hour that is the hour's first minute, and the index's key 4
   says that more happened after it; a time its key 6 names is refused), inflates it, checks it by the SHA-256 the index names,
   and applies the bundle's records up to `t` on its snapshot. Two requests, nothing kept between seeks. The state is
   the history level's: motion samples less than a second apart are thinned (rule 5).
9. **The event index** is a view, keyed by audience; only the public audience's (`everyone`) is built. Each public
   named event (T6) is a row `[time, kind, node, actor]`, the kind being the event's name and the actor `[1, Soul]`,
   `[2, creator]` (a principal id, never an account id) or `[3]` the world. No fields, so no text reference and no
   words. An effect for another audience, or whose node or actor is redacted, gives no row. It is split by hour: an
   hour of 1,000 events or more is an object of its own, and a day's object holds the rest and names those hours, so
   a quiet world writes one object a day for it and a busy one an object an hour. A creator's edit names what it did
   (`sim::edit` `events_of`, #5006 row 14): `souls:placed` one a thing (its row's node the parent it was placed in),
   `souls:moved`, `souls:changed` and `souls:removed`; an undo `souls:undone` and a redo `souls:redone`. With the actor
   `[2, creator]` they are the rows God Mode's edit log reads (`apps/web/src/v2-engine/edit-log.ts`), only the days
   and split hours whose counts (rule 10) count one of them.
   Its creator is told of an edit kept out of them, while the world keeps it for undo, by the world itself (#8862,
   `v2/docs/intents.md` rule 15), never here.
   A thing that changes holder has a row under itself (#8801, `part_rows`), read from the change, since a set-down's
   record names no event and a crew's events are at the crew: `souls:taken` (into its actor's hand), `souls:given`
   (into another's), `souls:lifted` (by a crew), `souls:set-down`, `souls:put` (into a place of a thing) or
   `souls:made` (by a Soul or a creator). A crew's carry has one row for each carrier, at one time. A take's row
   stands in place of its `souls:effect` row. No row says where a thing came from.
   Nothing is said of a thing that is private, or in a private thing or a closed container, as the world stood at that
   moment (#8837, `Unseen`). It is one rule for every row: those of named events, a creator's edits and an act's events
   among them, and those of a change of holder. A row is left out when the node it names is out of sight, or
   when all that its event changed is (a thing placed in a closed container, whose row would name the container). What
   the container itself does is told. The entry that moves a thing is judged where it puts it, and one that removes a
   thing where it was. A leave to the thing itself or to a node under it is refused by the tree (`tree-cycle`,
   #8977). Only the random histories of the archive's tests ever wrote a lone one. A log that holds one is not kept
   working: replaying it through the tree, as the archive tool does before it writes rows, is refused at that leave.
   The history walk still judges such a leave where the thing was, and a walk up the containers ends at a node it has
   passed: a record that puts a thing inside itself is out of sight (#8907). That guard stays only as a defence, so
   that a walk never loops. The counts (rule 10) are made of the same
   rows, so they leave out the same.
   Where a thing was is read from the log; which kinds are closed containers is not. The log pins a kind by its hash,
   not its entry's words, so every world makes its index again at each start, from part 0 (a fork from its base), and
   goes by the world's kinds as they are now: a kind that has stopped being a closed container has its old hidden
   moves told, and one that has become one has its old open moves left out. After the remake, every file of the index
   is one it wrote or is blank (#8870): a file the last run left whose span the remake has reached, and that it did not
   write, holds no rows now and is written empty (`Archiver::blank_unwritten`; a fork's open does the same).
10. **The coarse levels** count those events by kind: per ten minutes for a day (144 slots) and per day for a year of
    365 world days. A day's timeline is drawn from its counts; scrubbing reads them while the handle moves and seeks
    on release (V9).
11. **All of it is made again** from the archive (`rebuild_views`), equal by SHA-256 to what the archiver stored.
12. **Measured** by `cargo run -p archive --release -- seek` (`seek_bench.rs`), a world of 1,000 bodies and 9,000
    things recorded for a world day into W8's in-memory store: in the first minute of each hour every body moves
    (the busiest load: 1,000 samples a world second at the history level), the rest of the hour ten bodies step each
    ten seconds, and a Soul speaks each minute. The reference link, declared before the run: 20 Mbit/s, 50 ms a round
    trip, two round trips to open the connection and one a request, no cache; a bundle goes as stored (deflated) and a
    day index deflated in transit, as V1's compression carries it; the apply, inflating included, is timed natively
    on a laptop.

    | 100 seeks, cold | Ready to draw p50 / p95 / max | Bytes a seek on the wire, mean / p95 (stored p95) | Apply p95 |
    |---|---|---|---|
    | Random moments of the day | 0.359 / 0.370 / 1.051 s | 218,762 / 211,024 (286,598) | 0.086 s |
    | Random moments of its busy minutes | 1.047 / 1.243 / 1.537 s | 991,004 / 989,738 (1,065,312) | 0.637 s |

    Step 0 at the busy load: a one-minute bundle is 13,198,180 bytes before deflate (snapshot 2,887,769 of 11,101
    public nodes; view 10,310,411, 60,000 records), 909,423 stored and on the wire (its snapshot alone 148,575). Index sizes for that day: the event index
    73,127 bytes in one object (1,439 events, 51 bytes each), the ten-minute counts 719 bytes, the bundles' day
    index 136,517 bytes. A day's timeline reads 719 bytes, or 73,846 with every event as a marker. A modelled year at
    this load: event index 26.7 MB, day counts 0.26 MB, year counts at most 10 kB, bundles' day indexes 49.8 MB. At
    the target's 5,000 acts a minute, each a named event: 366 MB of event index a day (15 MB an hour), 133.6 GB a year;
    a day's counts stay at 144 slots a kind, so the timeline does not grow with the acts.
13. **Why one minute, not five with ten-second ranges:** at the busiest load the view grows 172 kB a world second
    (10.3 MB a one-minute bundle, before deflate) and the snapshot is 2.9 MB; a seek into a five-minute bundle through
    ranges reads on average 150 s of view, over 25 MB. One-minute bundles cost 34,560 more writes a busy month
    (below) and need no range support from the cache.
14. **Stored bytes** (#3284), from the same run: each bundle deflated at rest against its bytes before deflate, as V3
    and V4 stored them.

    | Bundles of the busy day | Bundles | Before (CBOR) | Stored (deflated) | Share |
    |---|---|---|---|---|
    | Quiet minutes | 1,416 | 4,109,292,922 | 212,447,766 | 0.052 |
    | Busy minutes (every body moving) | 24 | 327,703,120 | 22,352,933 | 0.068 |
    | The day | 1,440 | 4,436,996,042 | 234,800,699 | 0.053 |
    | A modelled year (365 such days) | | 1,620 GB | 86 GB | |

    Deflating runs in the packer, off the clock thread (rule 3); a seek inflates in its apply (rule 12). Writes are
    unchanged: one put a bundle.

## The write sum

R2 charges $4.50 a million writes (class A operations; read on 16 Nov 2026,
<https://developers.cloudflare.com/r2/pricing/>). $2 is 444,444 writes a month. O3's designed
shipping, one write each ten seconds, is 259,200 ($1.17), which leaves about 185,000 for everything here.

Counted by `cargo run -p archive --release -- count` (W8's in-memory store), on the busiest scripted load there is
when it was counted (I10's driver, #2693, came later): the benches' world of 1,000 bodies and 10,000 things, with K5's restart load,
100 bodies taking a step each 50 ms tick and one of them speaking every minute. The busy hour is scaled by 720 hours;
the quiet world, one act an hour, is counted over a day (its objects close by the day) and scaled by 30, with O3's
ships counted as each ten seconds in which it made records. Both runs include building the world and a closing
flush, so both overstate.

| World | Counted | A month | O3 | Writes a month | Cost |
|---|---|---|---|---|---|
| Busy | an hour: 19 objects, 19 manifests, 1 head, 60 bundles, 1 index, 3 event index and counts = 103 | 74,160 | 259,200 | 333,360 | $1.500 |
| Quiet | a day: 2 objects, 2 manifests, 2 heads, 25 bundles, 2 indexes, 6 event index and counts = 39 | 1,170 | 750 (25 a day) | 1,920 | $0.0086 |
| Still | 0 | 0 | 0 | 0 | $0 |

What a busy hour writes: objects (one per 64 MiB of records), a manifest rewrite per object, sixty one-minute bundles
(twelve five-minute ones until V4), a day index at the day's close, a head per day, and V4's event index and counts
(an object a day, or an hour once an hour has 1,000 events, and the day's and the year's counts).

## Running it against a store

`record` and `restore` take the store from `ARCHIVE_STORE_ENDPOINT`, `_BUCKET`, `_REGION` (default `auto`),
`_ACCESS_KEY_ID`, `_SECRET_ACCESS_KEY` and `_PREFIX`: W8's S3 client, path-style, SigV4. Use a local S3-compatible
stand-in or a scratch bucket, never production's. From `v2/`:

```sh
cargo run -p archive --release -- record ../.local/archive-run/world   # prints "recorded state hash=..."
rm -rf ../.local/archive-run/world                                     # the local disk wiped
cargo run -p archive --release -- restore <recorded state hash>        # the restore log, both hashes, bundles
```

## The corpus

`v2/tools/check/corpus/entries/1` is entry one, and the only one, of V18's recording corpus: one archive object (`segment.hex`) and one bundle
(`bundle.hex`) as hex text (the path guard refuses binary files), and `entry.txt` naming the build, the schema's
hash, the kinds (pinned by hash in their names), the root, the state hash the object replays to and the bundle's
SHA-256. Written by `cargo run -p archive -- corpus <dir>` from a scripted world; decoded by the test above.
