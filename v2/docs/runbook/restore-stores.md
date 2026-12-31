# What is not in the log: backed up, and restored

Engine v2 O20 (#2812). A world's log reaches the bucket as O3's pieces and comes back with O12's restore
([restore.md](restore.md)). Everything else a machine keeps (accounts, pairings and their token hashes, the owner's
mailbox, words, removals, uploads) is listed in `v2/tools/ops/stores.json`, shipped to the same bucket and restored
from it alone. Code: `v2/crates/directoryd/src/backup.rs` (the list, the copies, the shipper) and
`v2/tools/ops/backup/` (the restore and the drill).

## The stores (Step 0)

Each has one owning program; the list says how each is copied.

| store | owner | path under the data folder | copy | ships |
|---|---|---|---|---|
| accounts (W1); the owner's mailbox (R13, #2753) and the prayers to a world's creator (G11, #3335) are tables in it | directoryd | `directory/accounts.sqlite` | SQLite's online backup, through the owner (it holds the file exclusively: `Store::backup`) | each 270 s, when changed |
| pairing, with each paired Soul's token hash (W2) | directoryd | `directory/pairing.sqlite` | SQLite's online backup | each 270 s, when changed |
| the gateway's tokens file (W2) | directoryd | `directory/gateway-tokens` | as it is (written whole, renamed) | each 270 s, when changed |
| words and uploads: the text store (K16, V1b) | worldd | `worlds/<world>/log.text/` | `text`, then `uploads/`, then `removed`, in that order | each 270 s, when changed |
| the removal list (K16) | worldd | `worlds/<world>/log.text/removed` | as it is (append-only); the longer copy wins | within a second of a change |
| a creator's uploads (#3697) | gatewayd | `worlds/<world>/uploads/` | every file (each written once and renamed), shipped by the world's shipper | each 270 s, when changed |
| the world's facts and `world.json` (#7797): an imported world's facts were exported once from the old engine's database and exist nowhere else | ops (written when the world is placed or reseeded) | `worlds/<world>/facts.json`, `worlds/<world>/world.json` | as they are, shipped by the world's shipper; `ops world-restore` keeps them over the support folder's | each 270 s, when changed (a reseed's new facts ship once the world starts on them) |
| the store generation label (#4954) | ops (a reseed) | `worlds/<world>/generation` | as it is, keyed outside every generation, so a restore reads it first (#6752) | each 270 s, when changed |
| usage, health history (O21) | ops | `ops/usage.sqlite`, `ops/health-history/` | online backup; every file | each 270 s, when changed |

The log and its checkpoints are listed too, as `o3`: O3 ships them. A task that adds a store adds a line;
`cargo test -p backup` makes a data folder with every program's own open calls and fails on any file no line covers.

**The copy.** SQLite's online backup, never a file copy. A folder is listed before and after its files are read, and
read again when it changed meanwhile; one that cannot be read is a failure of that store, never an empty folder, and
nothing is sent. Each copy is sealed (AES-256-GCM, the object's key bound in) under a key derived from the recovery
passphrase, and put at `store/<name>` (a world's at `store/worlds/<world>/<name>`) in the world's bucket, beside O3's
`part/` pieces. The bucket holds the newest copy of each store. Of a world's support it also keeps every one the world
has had, at `store/worlds/<world>/supports/<epoch>-<record>-<hash>`: the epoch of the claim that shipped it, how many
records the world's log had when it came into force, and the hash of the copy (under `supports/g/<label>/` for a world
with a store generation of its own). Each is written once, when it changed, and nothing takes one away. One weighs 2.4
MB for an empty world and 14.5 MB for one as large as Eden (12.6 MB of it `facts.courses`, which is new with each
build), and a world makes one at its first start under each release. A world with no store ships only its newest. The
shape is today's offsite target's: an S3-compatible bucket and its key pair (`BACKUP_OFFSITE_URL`, `BACKUP_S3_KEY_ID`,
`BACKUP_S3_SECRET`; W8's S3 client reads them as `DIRECTORY_STORE_*`).

**The recovery key** is a passphrase kept off the machine: the maintainer's password manager and the repository
secret `BACKUP_RECOVERY_PASSWORD`, as today's ([operations.md](../../../docs/operations/runbook.md#off-site-copy)). A
machine that ships holds a file with it (`SOULS_BACKUP_KEY_FILE`, root only); a machine that restores is given it
from the secret, never from the lost machine's disk.

**Erased words in the bucket.** An erasure ships within a second (the removal list), and a restore opens the text
store, which finishes every erasure the list names (K16 rule 6) before anything reads it. The words' own copy in
the bucket still holds an erased sentence until the next copy of the text store replaces it: at most 270 s after
the erasure, plus however long the bucket keeps a replaced object if versioning is on (keep it off, or expire
replaced objects within a day).

## Restoring

O12's one command ([restore.md](restore.md#the-one-command)) restores a world's own stores as part of its fetch step
(`backup::restore_world`, the key from `SOULS_BACKUP_KEY_FILE`; a world with no copies in the bucket needs no key).
The machine's own stores (the directory's accounts, pairing, gateway tokens, the world list and its records, the
placement backup, the operator's usage and health history: every line with no `<world>` in its path) come back with
one read-only command (#7781), before directoryd starts. Build the `ops` binary with
`cargo build --release -p ops` from `v2/` at the release's commit. Then run this from the repository root:

```sh
SOULS_BACKUP_KEY_FILE=<key-file> v2/target/release/ops stores-restore <data-folder> --store <bucket>
```

`<key-file>` holds the recovery passphrase on its first line. Use the machine's data folder for `<data-folder>`
(`/var/lib/souls` on a host). It must be absent or empty, or the command refuses `restore-folder-not-empty`.
Pass `<bucket>` with `--store` or set `SOULS_BACKUP_URL`. The value is `folder:<path>` or the offsite bucket's
URL, with its keys read from `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY`. A read-only key is enough.
The command refuses writes and deletes with `restore-read-only`. It prints one line per store and starts no
services. Then start directoryd on the
restored files: `--store <data-folder>/directory/accounts.sqlite --pairing <data-folder>/directory/pairing.sqlite
--gateway-tokens <data-folder>/directory/gateway-tokens`, with
`DIRECTORYD_WORLD_STORE=<data-folder>/worlds/directory`. `cargo test -p ops --test stores_restore` checks that
after a stand-in machine ships its stores and is lost, directoryd signs the same person into the restored account
and lists the same world. The bucket stays byte for byte unchanged. Restoring a text store ends by opening it and
applying its removal list again. The loss limit is five minutes of writes.

## Every world's support in the bucket

A world ships its own support, facts and `world.json` when it runs (`stores.json`: `support`, `facts`, `world-json`).
One that is archived, asleep or held does not, and neither does one that last started on a build from before #9580:
until then, this machine may hold the only copy of what its restore needs. `ops support-ship` looks at every world of
the machine, with the settings the worlds have (`WORLDS_ROOT`, `SOULS_BACKUP_URL`, `SOULS_BACKUP_KEY_FILE`, `AWS_*`,
`DIRECTORY_STORE_*`):

**On a real machine only with a build that has both #9706 and the claim check that came after it (#9580).** One with #9706
alone says `fits` for a reseeded world that would not come back, and a folder a world has left can replace its backup.

```sh
v2/target/release/ops support-ship --check   # writes nothing: one line a world, and how much would go
v2/target/release/ops support-ship   # puts what is missing into the bucket, reads each copy back, then the same lines
```

- One line a world, by the first of these that is so:

  | line | what it means | what to do |
  |---|---|---|
  | `missing <world>: not in the bucket` | support, facts or `world.json` is not there, or the `generation` of a world whose log lies under a label (one reseeded since #4954) | run it without `--check` |
  | `missing <world>: there but does not fit` | the bucket has another copy, or one that does not open | a running world ships its own within minutes; else see the next points |
  | `missing <world>: nothing left to ship` | the folder is gone or broken, and the bucket holds no whole copy | the line says what is wrong with the folder; with no `boot` in it, it is damaged or was made without one (with Souls in its seed, or before worlds kept one), and no start writes one |
  | `missing <world>: could not be judged` | a fault of this one world | the line names it |
  | `log-missing <world>: <why>` | the three are there, but the store holds no record of the world, a log that does not read, or one that ends before the folder's (a stop up to and including 0.197 ships no last piece, and neither does a kill: up to the last ten seconds are then in the folder alone) | start the world with its store and let it ship (`shipping` in its `health.json`) |
  | `fits <world>` | the three and the log are there, to the end of the folder's: it comes back without this machine | |
  | `unread <world>: <why>` | the bucket or the store gave no answer | run it again |

- The exit is 0 when every world fits, 1 when some are missing or lack their log, 3 when it could not ask (one `unread`
  world is enough, and so is a passphrase that opens nothing) or refused, 2 for wrong use. Worlds that the world list
  places on another machine are not looked at; the last line counts them.
- Who holds a world's claim is told by the token in its folder (`claim`), which each start with a store writes. 0.197 and
  before claim and do not write it. So a world that last ran on one of those, after a later build, has an old token when
  it sleeps: the line says that another holds its claim, and only the bucket's copy is judged, in a release too. Its next
  start on a later build mends that. A folder with no such file (restored, or only ever run by those) goes by its row in
  the world list.
- `fits` says nothing of the Souls' words or the gateway's uploads: a world ships those itself when it runs.
- The log is looked at from the world's newest checkpoint on, each piece read, as a restore reads it. The checkpoint
  itself is only seen to be there. Only a restore into an empty folder shows that a world comes back.
- By hand no copy is ever replaced. A release (`--in-release`) replaces one that differs or does not open, for a world
  that does not run and whose folder is whole. The older copy is put aside in the bucket first, and a line says where:
  `replaced <world>: support, ... is kept at aside/support-ship/<hash>/<key>`. It is not replaced when it has a file
  the folder lacks and `boot` does not name (`library`, `hatches`, `births.json`, `stock.json`, `header.kinds`,
  `world.kinds`): the folder may have lost it, and the line names it. The list of the kinds it holds (`entries.held`)
  comes and goes with releases and is no such file. Damage inside such a file is not found.
- A world made from a template whose entries a release changed (#10234) is whole only with `entries.made/`, which is part of
  its support. A copy without it, from a tool of before that, does not fit (`a file boot names differs`): a restore takes
  the newest copy that fits, with the entries the world was made with, or refuses, and leaves nothing. A copy a build from
  before that ships after a rollback lacks `entries.made/left/`, what the release had put in. A world restored from it
  is whole, but a kind whose things still hold a value of that release's is held at the next one
  (`entries.state-number-held`): it stays on the world's entry.
- To bring an older copy back, copy the object `aside/support-ship/<hash>/<key>` over `<key>` in the bucket, as it is:
  it is sealed for that key. The world must not run, for a running one ships its folder's again.
- Each line and the last one say how many supports the bucket keeps beside the newest, and how large they are: `its
  supports kept: <n>, <bytes> bytes`. It is a count and judges nothing: `not counted` when the bucket does not let them be
  read, and always with `--in-release`, which does not ask. This command writes none of those; a world does, at its start.
- `--in-release` does not look at the logs. A world whose three copies fit is `support-fits` there, never `fits`.
- It writes only where nothing lies, deletes nothing, and stops, starts and locks no world. It can be run again after it
  was stopped halfway, and beside another run. It refuses while a release runs, and stops before it writes when more
  than 1,000 MB would go (`--most-mb <n>` allows more).
- A seeded (imported) world's `boot` is not renewed when a release changes entries, so an entry that was damaged and
  still reads as one is not found: the line says how many entries differ from the seed's.

Check: `node --test tools/ops/support-ship.test.mjs`, from `v2/` after the build its head names.

## The programs ship their own stores (O20b, #3523)

`worldd serve` keeps its words in `<world folder>/log.text/` and ships them, keyed by the world's lineage as O12's
restore reads them. How the directory's copies stand is in `backup.json` beside its account store, for the watcher
([alerts.md](alerts.md), #9853). directoryd ships the stores it was started with (`--store`, `--pairing`, `--gateway-tokens`, at
whatever paths they are given) and hands over the account store's copy itself. Each runs the shipper on a thread of
its own, once a second, never on the tick. The list, the seal and the shipper live in `directoryd::backup`; the
restore stays in `v2/tools/ops/backup/`.

| setting | what |
|---|---|
| `SOULS_BACKUP_URL` | the bucket: `s3:https://<host>/<bucket>[/<prefix>]`, the form of `BACKUP_OFFSITE_URL`, or `folder:<path>`, a folder standing in for it |
| `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` (`AWS_DEFAULT_REGION`, default `auto`) | the bucket's keys, as the host's backup settings hold them |
| `SOULS_BACKUP_KEY_FILE` | the recovery passphrase's file (root only) |
| `SOULS_BACKUP_SHIP_S` | a drill's or a test's shorter interval; never longer than the list's |

Each program says once at start what it ships and where (`<program>: backup: shipping text, removals, world-tokens,
world-soul-notices, uploads, facts, world-json, generation to the offsite bucket` for a world), or `<program>: backup: no bucket (SOULS_BACKUP_URL is not set); its stores are not shipped`, and then
runs as before. A bucket set without a key file refuses the start.

A copy that fails is said (`backup: not shipped, ...: <store> (<n> s behind): <why>`, and again every ten minutes). It
holds no other store up, and is tried again after 1 s, then less and less often, up to a minute apart, until it goes
through; `backup: shipping again: <store> (<n> s behind)` then follows. Up to and including 0.197 a copy that failed once
was not tried again until its file changed or the program restarted, though the log said it was.

A damaged file of a world's words or of its removal list is never saved over a whole copy. The shipper reads each of
them through once it has changed. A damaged place is mended from the copy saved before, in what is saved and in the file
on the disk, and `backup: text: 1 damaged place(s) in its file on the disk` says so. Words that no copy holds are
missing from what is saved. `backup: not shipped, ...: text-corrupt` means that nothing is saved until the file is
mended: the removal list is damaged where the saved copy does not mend it, or the saved copy is damaged too. Keep both,
and put a whole one in its place while the world is stopped.

A world starts on damaged files (#9986; up to and including 0.197 it refused with `text-corrupt`). A damaged sentence is
lost by itself, and is read as an unknown one. Its bytes stay in `log.text/text.damaged-<byte>`, on this machine only,
and go when it is erased or its author's words are. A damaged entry of the removal list may have hidden any word, so
every word said before is held back, not deleted; the entry's bytes stay in `log.text/removed.damaged-<byte>`. The world
says `worldd: kept words: <n> lost …, <n> held back …`, and `health.json` has it as `kept_words`. When the saved copy has
what is missing, the next save puts it back and shows again what was held back: both numbers fall to 0 and nothing is to
be done. A sentence that no copy has stays `lost`, and nobody can do anything about it. When words stay held back, the
copy does not have the entry: put a whole `log.text/removed` from an older copy in place while the world is stopped, or
leave the words hidden. Whatever was hidden after that older copy was taken is shown again from the start until the
first save puts it back: to be sure, hide it again with `worldd remove-words` before the world starts. `damaged` counts
the places found damaged under the running world that its saved copy does not mend: start the world again, and it goes
on as above.

A file of them that ends too early, but where a record does, reads as a whole one. So the first time after a start the
world compares it with the copy saved last before it saves anything: what only the copy has is put back at the end of
the file, `backup: not shipped, …: text-short: <n> record(s) were missing` says so, and a second later everything is
saved. Until then such a sentence is read as an unknown one. A removal of all that somebody said does not find it either:
ask for that removal again after a `text-short` line. `text-waits` means that the words wait for the removal list, which
is compared first; the line about `removals` says why that did not go through. A world at its first start compares
nothing: the copy there can be that of a world that had its name before.

`backup-sealed` in such a line means that the saved copy does not open. As it cannot be compared, nothing of that store is
saved, also when its files on the disk are whole. See first that the file `SOULS_BACKUP_KEY_FILE` names holds the
passphrase that the copies were made with; the world reads that file at its start, so restart it after correcting it. If
the lines name both stores, suspect the passphrase; if only one, that object. If the passphrase is right, the copy is
damaged: move that object (`store/worlds/<world>/text`, or `removals`) to `aside/store/worlds/<world>/` in the bucket.
The next look, at most a minute later, saves the files as they are. Delete the object put aside once that save has gone
through and nobody needs it to look into the damage: words that are erased later are still in it.

Before going back to 0.197 or older after such a start, wait until a save has gone through (`lost` and `held_back` are
0, or stay as they are after `backup: text: … damaged place(s)`): the older build does not mend, and saves the file as
it stands over the whole copy. It also goes on hiding whatever was held back, even once the list is mended, for those
entries stay in the list: nothing is lost by that, and this build shows them again. Do not show one of them there while
words are held back: that build shows it for good.

A world with a store (`--store`, `WORLDD_STORE` or `DIRECTORY_STORE_URL`) writes its backup only while it holds the
world's claim there: before each write it reads the world's record. `claim-taken` in that line means that another
process has claimed the world since, and this one writes nothing more. `claim-unread` means that the store does not
answer: the backup waits for it, the list of erased words too. A world with a bucket and no store has no claim. It ships
all the same, and says `backup: WARNING: this world has no store` at its start; a directory whose store is set by
`DIRECTORY_STORE_ENDPOINT` alone gives its worlds none, so set `DIRECTORY_STORE_URL`. `backup` in the world's
`health.json` says how it stands: `state` is `current`, `behind` (the bucket or a file fails), `claim-taken`,
`claim-unread`, `no-store` or `off` (no bucket), with `stores_behind` and `behind_s`, the longest in seconds;
`starting` until its first look at the stores has ended. `last_pass_s` is how long ago the last look ended: 0 to 3 is
right, and one that grows is a thread that hangs or has panicked, whose `state` is then an old one. A claim
that was taken shows at the world's next change of a store, for only then is it asked.

`behind` for good with one store, and `backup: not shipped, ...: supports (...)` in the journal: the bucket does not let
the world list its keys. The newest copy of every store still ships, `support` too, and a restore works from it. Only the
older supports are not kept. Give the bucket's key the right to list.

Not yet: O20's drill still runs its own stand-in machine-a. The next step is to make machine-a start `directoryd
--test-sign-in --pairing ... --gateway-tokens ...` and `worldd serve` on a seeded world, with `SOULS_BACKUP_URL=folder:
<bucket>`, and to write through them: sign-ins and pairings over HTTP, words over the world's socket. The tests
`cargo test -p directoryd --test backup` and `cargo test -p worldd --test serve o20b` show that both programs ship and
that the copies read back.

## The drill

```sh
bash v2/tools/ops/backup/o20-drill.sh     # two runs, seeds 1 and 2
```

Machine-a keeps the account store, pairing and its tokens file and a world's text store, each opened by its owner's
code. It signs a person in each second, pairs an agent each 5 s, says a sentence each quarter second, erases one
each 3 s and uploads a file each 10 s, printing each write once acknowledged, and ships the listed stores to a
folder store standing in for the offsite bucket. At a random second from 280 to 560 (after the first full copy at
270 s, up to one whole interval past it) it is killed (SIGKILL) and its data folder deleted. Machine-b, holding only
the bucket and the passphrase, restores, then checks every acknowledged write with the owners' code: an account
signs in as itself; a paired agent's token is accepted by the gateway's tokens file with no new approval; a sentence
reads; an erased one is refused `removed`; an upload's bytes have the hash acknowledged. It counts every write that
did not come back and the oldest one's age at the loss. No host, bucket or service is touched; a real scratch bucket
instead, never production's bucket or keys.

## The first measurement (19 Nov 2026, a laptop, the folder store)

| seed | kill at (s) | restore (ms) | bytes restored | accounts sign in | agents reconnect | sentences read | erased stay erased | uploads by hash | writes acked | writes lost | lost window (s) | bar |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 341 | 190 | 383,452 | 243/308 | 49/62 | 874/1,129 | 102/102 | 24/30 | 1,733 | 339 | 70.61 | met |
| 2 | 319 | 414 | 372,691 | 239/284 | 48/57 | 866/1,041 | 94/94 | 23/28 | 1,598 | 234 | 48.93 | met |

Every write lost was acknowledged after the last copy of its store (70.65 s and 48.96 s before the loss); every
write before it came back. No file on machine-b fell outside the list. The removal list shipped 103 and 95 times, its
last copy 1.05 s and 2.43 s before the loss, and no erased sentence read again.

## Created-world placement and authority (W3b)

`world-directory` backs up the durable create intents, immutable name/creator records, world claims and list under
`worlds/directory/`. `placement-backup` copies the private data-only receipt/authority mirror under
`directory/placement-backup/`. Each placed world's token hashes and K10 notices are covered alongside its own log;
the pairing SQL contains the authoritative per-world grants, devices and hashes, and republishes these derived files
when directoryd starts. No placement mirror contains raw tokens.

Restore the directory/pairing and world stores first and preserve the original placed instance, lineage and zone.
Restore the known trusted installed configuration/catalogue separately under root ownership; do not copy a writable
mirror wholesale into the protected live registry. For each restored request, enqueue only its original 64-hex
request identity in the fixed placement inbox. The same initializer compares the mirror receipt to the durable
request, immutable name, creator, template lineage and trusted catalogue/build. It restores only that verified
identity's bounded port, configures the existing units, probes native and advancing public stream readiness, installs
only that world's authority row, refreshes routing and writes a new protected ready receipt. A mismatch refuses;
existing world data is retained. Imported aliases remain explicit operator configuration.

This also recovers an interrupted placement with the same request identity. Each try forks into a folder of its own,
`creating/<request>.try-<n>`, and only a whole fork is renamed to `creating/<request>`; a cut one is kept and the next
try forks again: eight tries at once, then one a minute. `placement-fork-incomplete` means such a pause, or a cut
`creating/<request>` that a placed world may stand on (a ready receipt, a folder under `worlds/`, an authority row, or
one of them unreadable), which an operator inspects. The `.try-<n>` folders can go once the world is placed. A route
refresh failure leaves the protected request pending and can be retried without replacing its world or touching another
route, including preview Eden.

`authority.json.before`, beside `authority.json`, is the map's last whole state, renewed by each placement. When the map
is cut, gone or emptied, the next placement takes that copy and keeps the damaged file as `authority.json.damaged`. Two
refusals leave everything as it is, for an operator: `placement-authority-damaged`, when there is no whole copy or it
lacks a world of this machine (a ready receipt, or a folder under `worlds/`, that it doesn't name), and
`placement-authority-missing`, when there is neither map nor copy and other worlds, or ready receipts, are here. Write the map anew from the
receipts in `status/`, the mirror in `directory/placement-backup/` and the imported worlds' own registration.

`placement-world-missing` means that a world was placed (its row, or its mirrored receipt, says so) and its folder under
`worlds/` is gone. It is never forked anew. Restore its folder from the backup, then ask for the placement again. If that
says `placed identity or public support differs`, the template was published anew since: the placement compares the world
with the fork it was placed from, and that one is gone too. Move `creating/<request>` aside, make it again with the
restored world's own `world.json`, `facts.json` and `boot` and an empty folder `checkpoints`, all owned by `souls`, and
ask once more. The world's data are not touched.

`placement-no-room` means that the disk lacks room for the fork, its copy and 256 MiB more. No fork was begun.
