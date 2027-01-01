//! One process runs a real world (Engine v2 C1, #3365): `worldd seed` makes a world folder from a loader's facts
//! file, and `worldd serve` runs it behind the gateway, as `supervisor launch` starts it.
//!
//! **The world folder** (`seed` writes it; everything after is the world's own):
//!
//! - `world.json`: `{"format": "souls/world/1", "name", "souls": [[counter, x mm, z mm], ...], "souls_scope",
//!   "entry": [x mm, z mm]}`. The name is the world's instance name, `<lineage hex>-<zone scope hex>-<zone counter>`
//!   (`worldd@<name>`); the entry is where Souls' bodies are born (C3), `seed`'s `--at`, unless `"arrival": "<place>"`
//!   (`seed --arrival`, `worldd arrival`) names a place of the facts: then they are born round the middle of its
//!   outline, facing it (Eden: `place-region-campus-quad`, round the quad's fountain). With
//!   `"creator": "<32 hex>-<n>"` (`seed --creator`, G7b #3477) the world takes that creator's edit intents (G1b),
//!   checked against its own kinds. `world.kinds` keeps the unchanged pinned kinds text and explicit
//!   `# souls-boot-body <full place kind>` and `# souls-boot-activity <full place kind> <full activity pin>`
//!   lines for the creator's local checks of the existing boot registrations and admissions, and the one
//!   `# souls-things-hold <plain name>` line that says what every kind of things may hold, a floor. A fork's is
//!   written at the fork from its template and kept by each start: a kind its header pins that a later build makes by
//!   another revision is served from its line there, never made again by that build's rules (#7715, [`fork_kinds`]).
//!   `activities.json`
//!   (written at each start, [`served_activities`]): the activities as this start serves them, which the gateway
//!   hands its clients with the entries.
//! - `facts.json`: the facts file N1's exporter wrote (`v2/tools/import-eden`, or X6's `v2/tools/import-world` for a
//!   live world). The world as built is read from it at each start: its rules and the walkers' town.
//! - `header`: the world's header (K16), as the seed built it: the one its log's parts name. Every start serves the
//!   world under it, never under one rebuilt from the build's code ([`own_header`], [`adopt`]). `header.kinds`: the
//!   owner of each kind it pins, `<full pin> <owner>` a line.
//! - `stock.json` and `library/<name>.json` (#4837, `seed --stock`): what the world's containers hold and the libraries
//!   their yields carry by reference (`worldd::stock`), read at each start: a take from a stocked shelf makes a book
//!   with its title and first page. A world with none takes as before.
//! - `entries/`: the Soul Actions entries (`souls-entry/1`), one file each, read into the checkers' rules by kind.
//!   An entry whose `roles` name two or more roles is also an activity kind (C30, [`activity_kinds`]).
//!   `moves.json`, when there, is each move's reach (`{<move>: {reach_mm}}`).
//! - `entries.shown`: what each kind the world has had keeps from view, so that what was hidden stays hidden
//!   ([`worldd::closed::kept`]). Written by each start.
//! - `log`: K4's log. Its first record is the import's part (`seed_parts`: its first few, for a large ground), every node and link the loader committed, so the log
//!   holds the world from empty and a stream written from it draws the whole world. Once compacted (`compactor`,
//!   #3837), the bytes before `log.cut` are a hole and the log is read from the cut.
//! - `checkpoints/`: K5's, taken by K18c's rule; a start resumes from the newest that verifies.
//! - `facts.courses`: the facts as a start uses them (punts' moorings, rides' courses, entries' kinds), kept by the
//!   first start and keyed by the facts' and entries' SHA-256; a later start with the same reads it instead of cutting
//!   a town for them (S5, [`courses_cached`]). Deleting it only makes the next start slower.
//! - `tokens`: the gateway's tokens file, `<grant> <sha-256 hex>` per Soul, never a token. `souls.tokens` (mode 0600)
//!   holds the Souls' tokens themselves, for a local client; it is never copied off the machine.
//! - `log.text/`: K16's text store, every word said in the world (O20b, #3523).
//! - `views/`: V1's stream of the zone's root (full, everyone), written by its off-clock canonical public observer, and
//!   `views/world.json`, `{"stream": "views/<its folder>/", "history": "history/"}`, both relative to the world's
//!   folder, which the page reads for `?world=` and pairing for the Soul's `history` (R16b, #3480). With a store,
//!   only public archive bundles/indexes are mirrored into `history/`; private bases/source remain in the Store.
//!   `history/live` is mutable public navigation metadata binding the instance/lineage to that exact full public stream.
//! - `gateway.sock`: the gateway's local socket (I1's framing, `answers::serve`), unless `--socket` or
//!   `$WORLDD_SOCKET` names another (a placed world's: a socket's path is at most 108 bytes, and a world folder's
//!   name is 67). `health.json`: O4's.
//!
//! **A start** restores the newest checkpoint, reads the log from that checkpoint's place only (#2803), builds the
//! towns and the views' hub from the checkpoint and the records after it (#3837), gives those records back, then hands
//! the log to K18's loop (`answers::start`), which restores the same checkpoint and replays the same records. Readers
//! that start before the checkpoint (the public stream from its own cursor, the shipper and the archive from the cut)
//! read the log from the disk a batch at a time, so no start holds the whole log and its time does not grow with the
//! world's age. With a store, the shipper is still handed every record from the cut before the world listens, held
//! until its claim answers: what the compactor keeps (the oldest checkpoint, the slowest reader, 64 MiB). With no
//! checkpoint the log is read and replayed from record 0; a compacted log with none that verifies
//! is refused (`log-compacted-past-checkpoint`). It prints `worldd:
//! started at tick <n> state <hash>`: after a SIGKILL that hash is the last logged tick's (K18's A3), bodies included.
//! Each record the loop syncs comes back on [`answers::Config::synced`] and goes to the public observer, off the clock
//! thread. No body stands on a first start; after it, each body the log has stands where the log last had it.
//! `world.json`'s Souls are their tokens' grants (`souls.tokens`), born as any Soul is. No start waits for its public
//! stream (#8398): its first flush finishes after the world listens, its health `stream` `recovering` until it
//! serves: with no pointer yet on a fresh world or while a stalled store holds it, and while a long history is rebuilt
//! with a pointer that names the stream still being written.
//!
//! **Joins and leaves** (C3, #3367): no Soul stands in the world until it acts. A Soul's first intent, sent with
//! its token through the gateway, births its body by K10 (`answers::Join`): a `souls:body` node on the open ground by
//! the world's entry (`world.json`'s `entry`), linked to its Soul. `life:join` names it
//! (words 1 and 2: its name and description); `life:leave` retires it. A restart stands each body where the log last
//! had it, and its Soul finds it again by its link. A token the directory pairs later is added to `tokens` and the
//! gateway reads the file again: no restart. An owner's retire, or a name or description saved on the Soul's page,
//! reaches the world by the directory's Souls file (W11b, `worldd::directory`), `tokens.souls` beside `tokens` unless
//! `--directory <file>` names another: read at the start and whenever it changes, it retires the body or names it.
//!
//! **Seats** (C17, #3453). A start registers the seats the world's entries declare on its things for the gateway's sit,
//! lie and rise and a form's sit ([`places`]): every slot admitting a body that a thing's kind's entry declares is a
//! seat (a sofa's three, a bed's two; C19, #3457), its point carried up the tree onto the floor a body stands on.
//! It prints `places to sit or lie: <n> registered on <things> things; <all> body slots declared; <left> with no floor;
//! <bare> on things with no slots of their own; <beyond> past a thing's own slots; <moved> stand points moved to clear
//! ground`: every declared slot is registered or counted under one reason (#4092). A thing that borrows another kind's
//! entry sits at its own slots of those numbers, so the entry's seats its def has no slot for are not offered (a Mars
//! toilet whose def bakes no slots, a one-seat tier naming the two-seat `eden:bench`); each such thing is printed
//! before the line, `body slot not on the thing: <thing> slot <n> of <entry>; its own slots: <n>|none`. A stand point a body cannot stand on is moved to the nearest clear ground
//! within a form's reach (C15's rule), so a rise sets the body down where it can stand. So is one in a doorway's
//! clearance, where the spot tables never stop a walker (a bed beside its room's door): moved to the nearest place out
//! of it, no nearer the seat, so a walk to the seat ends within the sit's or the lie's reach.
//!
//! **Off the machine** (O3b, #3458), when `--store <store>`, `$WORLDD_STORE` or the directory's `$DIRECTORY_STORE_URL`
//! names a store (O3c, #3529: the offsite bucket, `s3:https://<host>/<bucket>[/<prefix>]` with its keys in `AWS_*`, or
//! O9's folder store, `folder:<path>` or a path; `supervisor::bucket`): the world is claimed under `--machine <name>` (`$WORLDD_MACHINE`, default
//! `local`), its build pinned on a first claim. Each record on the disk and each checkpoint is shipped by O3's
//! shipper under that claim. A restart claims again ([`shipping::take_over`], as the ops tool's restart): the claim
//! starts at the directory's mark plus one, and the shipper takes the log's records from there. A fork's archive
//! binds its captured private K5 base and all physical records, validated inputs included; its immutable ranges
//! continue across restart and Store-only restore. Legacy archives retain part-only numbering. The validated
//! header, immutable public bundles and mutable public indices are mirrored under the existing `history/` export.
//! Private base/source/head/ranges never enter that export; an immutable key may be reused only for identical bytes
//! ([`Again`]).
//!
//! **Activities** (C30, #3556): the engine's acts (C2) run with the conversation's kind (E26,
//! `replica/fixtures/activities/conversation.diag`) and an activity kind for each entry whose `roles` name two or
//! more roles, `<entry kind>_activity`; each is pinned in the header and the open ground takes it as a child, so an
//! offer or a proposal on the ground (where bodies are born) makes its node there. The entry's own thing takes it as a
//! child too (B10, #4239): one offered or proposed at the thing is the thing's, and each member holds its role's link
//! (the entry's link of the role's name) on the thing while it is a member (`sim::activity`). Its entry's slots that admit a
//! thing are its slots, numbered as the entry numbers them, so a carry's load rides its first (0.135 C4,
//! `content/kinds/construction/carry.json`). A start prints `activities: <plain names>`.
//! **Its creator** (G1e, #3532): with a store, the world's one creator is the one its record in the directory names
//! (the list's row for its lineage and zone, then that name's record, `directoryd::worlds::list::creator_of`), read
//! at the start and again every 30 s. Only that creator's edits are taken, each judged by G2's rule on the town before
//! it commits (`answers`'s edit checker); every other actor's, and every edit while the record names none, is refused
//! `edit.not-the-creator`. Without a store, only an explicit `world.json` creator may edit a standalone seeded world.
//!
//! Not here: a G9 fork as a seed (a fork's checkpoint has no facts file for the walkers' town).

// The process reads the wall clock once for the stream's anchor (V1 rule 5); the engine never does.
#![allow(clippy::disallowed_methods)]

mod adopt;
mod again;
mod build;
mod handover;
mod latest;
mod off_machine;
mod past_uploads;
mod seed;

pub(crate) use adopt::*;
use again::*;
pub use build::*;
pub(crate) use handover::*;
use latest::*;
use off_machine::*;
pub use seed::*;
use std::collections::BTreeMap;
use std::io::Write as _;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
#[cfg(test)]
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};

use archive::{Archiver, Base as ArchiveBase, Shared};
use directoryd::accounts::principal_text;
use directoryd::directory::Directory;
use directoryd::directory::store::{Object, Store, Tag, When};
use directoryd::worlds::list::creator_of as directory_creator_of;
use replica::activity::ActivityKind;
use replica::apply::Replica;
use replica::bodies::{Class, Family, Resource};
use replica::edit::World as Editing;
use replica::effects::{Effect, Header, Refusal, fixture_bytes};
use replica::encode::{Name, Value, decode, encode, from_hex, to_hex};
use replica::ids::{Id, Scope, sha256};
use replica::pose::{Frame, Vec3};
use replica::rules::json::{self, Value as Json};
use replica::stream;
use replica::time::{Mapping, TimeEffect};
#[cfg(test)]
use replica::views::Redactions;
use replica::views::{Key, Level};
use replica::world_model::{Audience, parse_kinds, plain};
use sim::links::Doors;
use sim::log::{FileStore, Log};
use sim::recorder;
use sim::slots::PlaceAt;
use sim::walk::town::Town;
use supervisor::bucket::{Generation, Patient, Under, patiently};
use worldd::activity_kinds::{activity_kinds, served_activities};
use worldd::answers::{self, Config, Join};
use worldd::bodies::{Bodies, Placed};
use worldd::boot::boot_of;
use worldd::buildsafe::Creator;
use worldd::checkers::Rules;
use worldd::measures;
use worldd::shipping::{self, Item, Shipper, Wall};
use worldd::view_out;
use worldd::view_out::History as _;
#[cfg(test)]
use worldd::view_out::Writer;
#[cfg(test)]
use worldd::views::Tier;

type R<T> = Result<T, String>;

/// The log's epoch.
pub(crate) const EPOCH: u64 = 1;

/// When `serve` began (#3672): its start-up stages print their elapsed time from here. Unset outside `serve`, so
/// `seed` and template checks print nothing.
static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
/// Whether the world has said `listening`: from then on a stage is said through [`worldd::said`], never waiting (#5634),
/// as the public stream's first flush is now (#8398) and a stdout nothing reads must not hold its thread.
static LISTENED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// One start-up stage's elapsed-time stamp (#3672), only while `serve` starts; each is progress (#4013).
fn stamp(stage: &str) {
    if let Some(t) = STARTED.get() {
        let line = format!("start-up: {stage} at {} ms", t.elapsed().as_millis());
        if LISTENED.load(std::sync::atomic::Ordering::Acquire) {
            worldd::said::out(line);
        } else {
            println!("{line}");
        }
        #[cfg(any(feature = "heap-count", feature = "heap-profile"))]
        crate::heap::stage(stage);
        crate::progress();
    }
}
/// M2 (#5482): how long after a world first listens it gives its start-up memory back.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
const GIVE_BACK_AFTER: std::time::Duration = std::time::Duration::from_secs(30);

/// M2 (#5482): a world gives back, once, the memory its start-up freed. glibc keeps memory a thread frees in that
/// thread's arena; a world's start frees about half of what it allocated, and an idle world held it for ever (farm box,
/// Eden content: 517-526 MB in use, 1,044-1,227 MB held). One `malloc_trim(0)` on its own thread, a little after the
/// world serves, returns those free pages to the system. It changes no world state and never runs on the clock's
/// thread, but while it walks an arena the clock's allocations in that arena wait for it, once: 36-48 ms on an idle
/// Eden on the farm box, longer for a bigger heap, which the clock's catch-up pays back. It says what the world held
/// before and after. Linux with glibc only; elsewhere it does nothing.
fn give_back_start_up_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    if let Err(e) = std::thread::Builder::new()
        .name("give-back".into())
        .spawn(|| {
            fn anon_kb() -> u64 {
                std::fs::read_to_string("/proc/self/status")
                    .ok()
                    .and_then(|s| {
                        s.lines()
                            .find_map(|l| l.strip_prefix("RssAnon:"))
                            .and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok())
                    })
                    .unwrap_or(0)
            }
            std::thread::sleep(GIVE_BACK_AFTER);
            let before = anon_kb();
            let t = std::time::Instant::now();
            // SAFETY: malloc_trim takes glibc's own arena locks and only returns free pages; it reads no Rust state.
            unsafe { libc::malloc_trim(0) };
            // After listening, so said without waiting on a stdout nothing reads (#5634, #8398).
            worldd::said::out(format!(
                "memory: start-up memory given back: anonymous {} MB before, {} MB after, in {} ms",
                before / 1024,
                anon_kb() / 1024,
                t.elapsed().as_millis()
            ));
        })
    {
        eprintln!("memory: start-up memory not given back: no thread: {e}");
    }
}

/// O10 (#2806): the room a start needs on its world's disk beyond a checkpoint (the largest one's size): the files it
/// writes before it listens and the log's first ticks. `$WORLDD_START_ROOM_BYTES` can only raise it (a test's forced
/// low room); a smaller value is read as this.
const START_ROOM: u64 = 4 << 20;

/// A waiting start says its shortfall again each this many half-second waits (10 s).
const SAY_EVERY: u64 = 20;

/// O10 (#2806): a start waits until its world's disk has room. A full disk ended the running world once
/// (`disk-failed`, exit 87: nothing unwritten is acknowledged) and then every start, at its first write (exit 1), and
/// the unit restarted it into the same full disk: 200 restarts in 36 s at its first delay, then one each 29 s, so a
/// world came back up to 29 s after the disk cleared. Now the one start waits, says `disk.full` by name with the
/// shortfall (on stderr, and as a start-up stamp on stdout, so a harness that reads only stdout sees why it has not
/// listened), says the shortfall again on both each [`SAY_EVERY`] waits, tells its service manager it makes progress,
/// and goes on within half a second of the room coming back; the world's time owed meanwhile is paid at its first
/// ticks, exactly (K7's catch-up). It never starts without the room and never removes anything to make it. A disk
/// whose room cannot be read is not waited for.
fn room_to_start(dir: &Path) {
    let checkpoint = std::fs::read_dir(dir.join("checkpoints"))
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok()?.metadata().ok())
        .map(|m| m.len())
        .max()
        .unwrap_or(0);
    let start_room = std::env::var("WORLDD_START_ROOM_BYTES")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map_or(START_ROOM, |v| v.max(START_ROOM));
    let need = start_room.saturating_add(checkpoint);
    // Each wait is half a second (five progress notices 100 ms apart): the waited time is counted, never read off
    // a clock.
    let mut waits: u64 = 0;
    loop {
        let Ok(s) = rustix::fs::statvfs(dir) else {
            return;
        };
        let free = s.f_bavail.saturating_mul(s.f_frsize);
        let waited_s = waits / 2;
        if free >= need {
            if waits > 0 {
                let _ = writeln!(
                    std::io::stderr(),
                    "worldd: disk.full cleared: {free} bytes free after {waited_s} s, the start goes on"
                );
            }
            return;
        }
        let short = need - free;
        if waits == 0 {
            let _ = writeln!(
                std::io::stderr(),
                "worldd: disk.full: {free} bytes free under the world, {need} to start ({short} short); the start \
                 waits for room"
            );
            stamp("disk.full, waiting for room");
        } else if waits.is_multiple_of(SAY_EVERY) {
            let line = format!(
                "disk.full: still {free} bytes free, {need} to start ({short} short) after {waited_s} s; the start \
                 waits for room"
            );
            let _ = writeln!(std::io::stderr(), "worldd: {line}");
            stamp(&line);
        }
        for _ in 0..5 {
            crate::progress();
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        waits += 1;
    }
}

/// How often the disk watch reads free space under the world.
const DISK_EVERY: std::time::Duration = std::time::Duration::from_secs(1);

/// `disk.low` (#2806 follow-up): the warning before `disk.full`. A thread of its own reads free space under the world
/// each [`DISK_EVERY`] (one `statvfs`, nothing else) against `$WORLDD_DISK_LOW_BYTES` and `$WORLDD_DISK_LOW_PCT`
/// (default 1 GiB and 5 %: under either is low), keeps it in `health.json` (`disk`), and says it once on entering
/// (`worldd: disk.low: …`) and once on leaving (`worldd: disk.low cleared: …`). Nothing is refused: acts and ticks
/// never read it. What is shed while low is the log's bytes a store already holds (the compactor, `sheds`); a world
/// with no store sheds nothing, and says so. A disk whose room cannot be read is said once and read again each second.
fn watch_disk(dir: PathBuf, sheds: bool) {
    let env = |k: &str, d: u64| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .unwrap_or(d)
    };
    let low_bytes = env("WORLDD_DISK_LOW_BYTES", worldd::measures::DISK_LOW_BYTES);
    let low_pct = env("WORLDD_DISK_LOW_PCT", worldd::measures::DISK_LOW_PCT).min(100);
    let started = std::thread::Builder::new()
        .name("disk-watch".into())
        .spawn(move || {
            let mut unread = false;
            loop {
                let s = match rustix::fs::statvfs(&dir) {
                    Ok(s) => {
                        unread = false;
                        s
                    }
                    Err(e) => {
                        // Said once; the last reading stays in `health.json`, and the watch tries again.
                        if !unread {
                            let _ = writeln!(
                                std::io::stderr(),
                                "worldd: the disk watch cannot read the room under the world: {e}; it tries again"
                            );
                            unread = true;
                        }
                        std::thread::sleep(DISK_EVERY);
                        continue;
                    }
                };
                let free = s.f_bavail.saturating_mul(s.f_frsize);
                let total = s.f_blocks.saturating_mul(s.f_frsize);
                let (low, changed) =
                    worldd::measures::DISK.reading(free, total, low_bytes, low_pct);
                if changed {
                    let pct = u128::from(free) * 100 / u128::from(total.max(1));
                    let shed = if sheds {
                        "the log's bytes the store already holds are given back sooner"
                    } else {
                        "nothing is safe to shed here (no store holds this world's log); free space on the disk"
                    };
                    let line = if low {
                        format!(
                            "worldd: disk.low: {free} bytes free under the world ({pct} %), under {low_bytes} bytes \
                             or {low_pct} %; the world runs on; {shed}"
                        )
                    } else {
                        format!("worldd: disk.low cleared: {free} bytes free under the world ({pct} %)")
                    };
                    let _ = writeln!(std::io::stderr(), "{line}");
                }
                std::thread::sleep(DISK_EVERY);
            }
        });
    if let Err(e) = started {
        let _ = writeln!(
            std::io::stderr(),
            "worldd: the disk watch did not start: {e}"
        );
    }
}

/// K5's checkpoint interval: one each 8 MiB of log (the bench constant, as `worldd fork`).
const EVERY: u64 = 8 << 20;
/// R12: the waits after each refused recovery of the public stream, ms; the last repeats until it serves.
const STREAM_RETRY_MS: [u64; 7] = [1_000, 2_000, 4_000, 8_000, 16_000, 32_000, 60_000];
/// #12077: a public stream refused after it served is opened again after the same waits. They begin at the first again
/// only once it has served this long: one refused each time soon after it is back is tried once a minute at the most.
const STREAM_SETTLED_MS: u64 = 10 * 60_000;

/// The wait after the `tries`th refusal ([`STREAM_RETRY_MS`]).
fn stream_wait(tries: u64) -> u64 {
    let last = STREAM_RETRY_MS.len() - 1;
    STREAM_RETRY_MS[usize::try_from(tries).map_or(last, |n| n.saturating_sub(1).min(last))]
}

/// R17: a start's claim or archive open refused for a reason other than a store that does not answer (R18: or the
/// shipper's refused push while the world runs). The process
/// ends with it by name (`worldd serve: <refusal>`, exit 1) as a refused start did before; the unit restarts it.
fn refused_at_start(e: Refusal) -> ! {
    // R18: a closed stderr cannot panic the thread that says it; #6395: after the lines still queued.
    let line = format!("worldd serve: {}", refusal(e));
    worldd::said::exit(1, vec![(worldd::said::To::Err, line)])
}

/// R18: the shipping thread (the claim, then the forwarding of records) or the shipper's own thread panicked. Before
/// the claim the world would serve unclaimed and its archive wait for ever (`held`); after it nothing would ship, the
/// marks would freeze, the log would grow for ever and acts with stakes would wait for ever. The process ends by name,
/// `worldd serve: shipping-panicked: <message>`, exit 1, and the unit restarts it.
fn shipping_panicked(panic: &(dyn std::any::Any + Send)) -> ! {
    let line = format!("worldd serve: shipping-panicked: {}", panic_said(panic));
    worldd::said::exit(1, vec![(worldd::said::To::Err, line)])
}

/// What a caught panic said; empty when it said no words.
fn panic_said(panic: &(dyn std::any::Any + Send)) -> String {
    panic
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_default()
}

/// R17: waits until the world's claim is held (`claimed`, set by the shipping thread), so the archive publishes
/// nothing for a world whose claim the store has not yet given.
fn held(claimed: &std::sync::atomic::AtomicBool) {
    while !claimed.load(std::sync::atomic::Ordering::SeqCst) {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// R17: one of the start's reads of the store, tried until the store answers. While it answers `store-unreachable`
/// (no answer in time, or a 5xx), `gauge` says `degraded` with the fault and the next try, after each of
/// [`STREAM_RETRY_MS`] (the last repeats), and the start's progress is said meanwhile: never an exit on a slow store,
/// so never a crash loop. Any other answer is `f`'s at once; `gauge` then says `current`, or `stopped` with the fault.
fn until_answered<T>(
    what: &str,
    gauge: &'static measures::Stream,
    mut f: impl FnMut() -> Result<T, Refusal>,
) -> Result<T, Refusal> {
    let mut tries = 0u64;
    // R18: every unanswered try the gauge is told of, the patient read's and this loop's, counted once.
    let unanswered = std::rc::Rc::new(std::cell::Cell::new(0u64));
    loop {
        // R18: `degraded` from a patient read's first unanswered try, so a long run of them (a rate-limited store)
        // names its fault in health.json, not only `recovering`.
        let counted = std::rc::Rc::clone(&unanswered);
        let tried = supervisor::bucket::waiting_says(
            move |e, wait| {
                counted.set(counted.get() + 1);
                gauge.degraded(&refusal(e.clone()), counted.get(), wait.as_millis() as u64);
            },
            &mut f,
        );
        match tried {
            Err(e) if e.name == "store-unreachable" => {
                tries += 1;
                // R18: a rate-limited store's `Retry-After`, when longer, bounded.
                let after = directoryd::directory::store::retry_after(&e)
                    .map_or(0, |d| d.as_millis() as u64);
                let wait =
                    STREAM_RETRY_MS[(tries as usize - 1).min(STREAM_RETRY_MS.len() - 1)].max(after);
                let fault = refusal(e);
                unanswered.set(unanswered.get() + 1);
                gauge.degraded(&fault, unanswered.get(), wait);
                let _ = writeln!(
                    std::io::stderr(),
                    "worldd: {what} waits for the store: {fault}; try {tries} unanswered, the next in {wait} ms"
                );
                for _ in 0..wait / 100 {
                    crate::progress();
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
            }
            Ok(v) => {
                gauge.current();
                if tries > 0 {
                    let _ = writeln!(
                        std::io::stderr(),
                        "worldd: {what}: the store answered after {tries} unanswered tries"
                    );
                }
                return Ok(v);
            }
            Err(e) => {
                gauge.stopped(&refusal(e.clone()));
                return Err(e);
            }
        }
    }
}
/// R15: how long a world going to sleep waits for its stream's backup, at most: under the sleep watch's 5 s wait for
/// the stream's answer (`sleep.rs` STREAM_WITHIN), with room for the sleeping pointer's own write.
const SLEEP_DRAIN: std::time::Duration = std::time::Duration::from_secs(3);

/// How long a start waits for its first `health.json` before it listens without it (#8398): a slow disk's sync and
/// rename take a second or two; a write that takes longer may never return.
const HEALTH_WITHIN: std::time::Duration = std::time::Duration::from_secs(5);

/// The stream writer's queue in the tier: deliveries it may fall behind by before it is handed a snapshot.
#[cfg(test)]
const BOUND: usize = 1 << 16;
/// Where the tz database is read (#8250): `$TZDIR`, else the system's.
fn tz_root() -> PathBuf {
    std::env::var_os("TZDIR").map_or_else(|| PathBuf::from("/usr/share/zoneinfo"), PathBuf::from)
}

/// Today's sky on the world's calendar (#8250), and whether it is only a stand-in (#8253). World time is the
/// machine's clock (µs from the Unix epoch, [`answers::now`]), so the civil origin is 0 and a day is 86,400 s; the
/// weather is seeded from the world's lineage. The offsets are those of the first of `zones` (in order: its row in
/// the directory, then `time_zone` in its `world.json`; each an IANA name, `None` when it names none, `Err` when it
/// could not be read) that the machine's tz database resolves. With none resolved they are New York's: the world's
/// own when nothing names a zone (Eden's, as always), a stand-in when a read failed or a named zone did not resolve
/// (said), which serves only a world node that holds no calendar yet, so a stored one is kept.
fn world_sky(
    lineage: Scope,
    zones: &[Result<Option<String>, String>],
) -> (sim::daylight::Config, bool) {
    use crate::time_zone::{NEW_YORK, UNTIL_YEAR, offsets, rule_of};
    let mut stand_in = false;
    let mut found = None;
    for zone in zones {
        let rule = match zone {
            Ok(None) => continue,
            Ok(Some(z)) => rule_of(&tz_root(), z).and_then(|r| offsets(&r, UNTIL_YEAR)),
            Err(e) => Err(e.clone()),
        };
        match rule {
            Ok(o) => {
                found = Some(o);
                break;
            }
            Err(e) => {
                eprintln!("worldd: the world's time zone: {e}");
                stand_in = true;
            }
        }
    }
    let stand_in = stand_in && found.is_none();
    if stand_in {
        eprintln!("worldd: New York's time stands in; a calendar the world holds is kept");
    }
    let offsets =
        found.unwrap_or_else(|| offsets(NEW_YORK, UNTIL_YEAR).expect("New York's rule is read"));
    let cal = replica::sky::Calendar {
        day_s: 86_400,
        origin: 0,
        offsets,
    };
    let mut seed = [0; 8];
    seed.copy_from_slice(&lineage.0[..8]);
    (
        sim::daylight::Config::today(cal, u64::from_le_bytes(seed)),
        stand_in,
    )
}

/// How often the world's record is read again for its creator (G1e).
const CREATOR_EVERY: std::time::Duration = std::time::Duration::from_secs(30);

/// Souls stand this far apart along x on a first start, mm.
const APART_MM: i64 = 2_000;

fn refusal(e: Refusal) -> String {
    format!("{}: {}", e.name, e.detail)
}

fn arg<'a>(args: &'a [String], name: &str) -> Option<&'a String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|k| args.get(k + 1))
}

fn io(path: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("{}: {e}", path.display())
}

/// Runs `writes` at the same time, each on a thread of its own, and waits for every one of them to end. Refused with the
/// first refusal in the list's order, whichever ended first: which one is named never depends on chance.
fn at_once(writes: Vec<Box<dyn FnOnce() -> R<()> + Send + '_>>) -> R<()> {
    std::thread::scope(|s| {
        let running: Vec<_> = writes
            .into_iter()
            .map(|w| std::thread::Builder::new().spawn_scoped(s, w))
            .collect();
        let ended: Vec<R<()>> = running
            .into_iter()
            .map(|t| match t {
                Ok(t) => t.join().unwrap_or_else(|_| Err("a write panicked".into())),
                Err(e) => Err(format!("a write got no thread: {e}")),
            })
            .collect();
        ended.into_iter().collect()
    })
}

/// `text` as `<dir>/<file>`, synced and renamed into place ([`view_out::write_whole`]); a refusal names the file.
fn synced_over(dir: &Path, file: &str, text: &str) -> R<()> {
    view_out::write_whole(&dir.join(file), text.as_bytes())
        .map_err(|e| format!("{file}: {}", refusal(e)))
}

/// Writes `text` to a temporary file and renames it over `path`.
fn renamed_over(path: &Path, text: &str) -> R<()> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(io(&tmp))?;
    std::fs::rename(&tmp, path).map_err(io(path))
}

#[cfg(test)]
std::thread_local! {
    /// What a test does between [`own_folder`]'s look and its making, as another thread might.
    static BETWEEN: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
}

/// Whether `path` is a folder of its own, no link; one that is not there is made. A start and the archive's copies both
/// make `history`, on threads of their own: one made by the other meanwhile is judged by the same look.
fn own_folder(path: &Path) -> std::io::Result<bool> {
    let own = |m: std::fs::Metadata| m.is_dir() && !m.file_type().is_symlink();
    match std::fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        seen => return seen.map(own),
    }
    #[cfg(test)]
    if let Some(other) = BETWEEN.take() {
        other();
    }
    match std::fs::create_dir(path) {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            std::fs::symlink_metadata(path).map(own)
        }
        made => made.map(|()| true),
    }
}

/// Public navigation only: the same restored header/root as the live writer, beside the history export.
fn public_history_live(dir: &Path, name: &str, header: &Header, key: &Key) -> R<()> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        || key.node != header.zone
        || key.level != Level::Full
        || key.audience != Audience::Everyone
    {
        return Err("history-live-invalid".into());
    }
    let history = dir.join("history");
    if !matches!(own_folder(&history), Ok(true)) {
        return Err("history-live-export".into());
    }
    for path in [history.join("live"), history.join("live.tmp")] {
        match std::fs::symlink_metadata(path) {
            Ok(m) if m.is_file() && !m.file_type().is_symlink() => {}
            Ok(_) => return Err("history-live-export".into()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err("history-live-export".into()),
        }
    }
    let bytes = format!(
        "{{\"format\":\"souls/history-live/1\",\"world\":\"{name}\",\"lineage\":\"{}\",\"stream\":\"../views/{}/\"}}\n",
        to_hex(&header.lineage.0),
        stream::dir(header, key)
    );
    view_out::write_whole(&history.join("live"), bytes.as_bytes())
        .map_err(|_| "history-live-export".to_owned())
}

/// How often a running world's open event index is written, at most (R16b): a question sees acts this old.
const VIEWS_EVERY: std::time::Duration = std::time::Duration::from_secs(5);

/// #10267: how long an older copy of the open minute stays once the day's index names a newer one: a page keeps the
/// index it has 5 s (`history-keep.ts`), then gives one read of a bundle 30 s at most (`history-worker.ts`).
const OLDER_KEPT: std::time::Duration = std::time::Duration::from_secs(60);

/// How often some of what is due to go is removed, at most ([`older_go`]): each removal waits for the store, and the parts
/// that come meanwhile wait for it.
const OLDER_EVERY: std::time::Duration = std::time::Duration::from_secs(1);

/// How often a world's saved history is weighed, and a step taken where it weighs more than it may ([`thinned`]).
const WEIGHED_EVERY: std::time::Duration = std::time::Duration::from_secs(10);

/// #10378: the most the world's saved minutes and the files of large grounds may weigh before the oldest hours keep only
/// their first minute, `$WORLDD_HISTORY_MOST_BYTES`. No limit unless one is set: then nothing goes. A value that is not a
/// number of bytes above 0 sets none, and is said once.
fn history_most() -> Option<u64> {
    let said = std::env::var("WORLDD_HISTORY_MOST_BYTES").ok()?;
    let most = said.trim().parse::<u64>().ok().filter(|n| *n > 0);
    if most.is_none() {
        let _ = writeln!(
            std::io::stderr(),
            "worldd: WORLDD_HISTORY_MOST_BYTES is no number of bytes above 0: the public history has no limit"
        );
    }
    most
}

/// Exact public keys only: private archive/source/checkpoint objects never enter the export tree.
fn history_public_key(key: &str) -> bool {
    let number = |s: &str| {
        !s.is_empty()
            && s.strip_prefix('-')
                .unwrap_or(s)
                .bytes()
                .all(|c| c.is_ascii_digit())
            && s.parse::<i64>().is_ok()
    };
    let hash = |s: &str| {
        s.len() == 64
            && s.bytes()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    };
    let p: Vec<_> = key.split('/').collect();
    match p.as_slice() {
        ["header"] => true,
        ["bundles", day, "index"] => number(day),
        ["bundles", day, name] => {
            number(day)
                && (number(name)
                    || name
                        .rsplit_once('-')
                        .is_some_and(|(start, digest)| number(start) && hash(digest)))
        }
        ["history", "everyone", "events", day] => number(day),
        ["history", "everyone", "events", day, hour] => {
            number(day) && hour.parse::<u8>().is_ok_and(|h| h < 24)
        }
        ["history", "everyone", "counts", "day" | "year", value] => number(value),
        // A file of a large ground that a bundle names (#10197).
        ["history", "f", name] => name.strip_prefix("1220").is_some_and(hash),
        _ => false,
    }
}
/// Whether `key` is a day's list of minutes, its bundle index.
fn is_days_list(key: &str) -> bool {
    key.starts_with("bundles/") && key.ends_with("/index")
}
fn history_mutable_key(key: &str) -> bool {
    history_public_key(key)
        && key != "header"
        && (!key.starts_with("bundles/")
            || key.ends_with("/index")
            || key
                .rsplit('/')
                .next()
                .is_some_and(|n| n.parse::<i64>().is_ok()))
        && !key.starts_with(archive::GROUNDS)
}
/// The first word of [`Pending`]'s first line while the file lists every key whose public copy may differ from the
/// store's; the line goes on with the starts since the last whole copy and that copy's time (Unix seconds). A file
/// without it, or none, is no such list: the next start copies every public key, as every start did before #5485.
const PENDING_FORMAT: &str = "souls/history-pending/2";
/// How many bytes [`Pending`]'s file grows by its appends before it is written again with only what is still pending:
/// about 250 keys, so a start reads at most that many placed keys again (a few views' writes a minute; one more whole
/// write of a small file each few minutes).
const PENDING_MOST: u64 = 16 << 10;
/// Every this many starts, and once the last whole copy is [`PENDING_AGE_S`] old, a start copies every public key
/// again: it heals what no list can show (an export file changed by hand, an older worldd killed between a store write
/// and its copy) at a sixteenth of the old cost.
const PENDING_STARTS: u64 = 16;
const PENDING_AGE_S: u64 = 7 * 24 * 3600;
/// #10197: the most files of large grounds whose copy failed that are copied again at one writing of a day's index.
const GROUNDS_AGAIN: usize = 16;
/// The refusal of a large ground's file that is not what its name says ([`Again::check`]).
const GROUND_DIFFERS: &str = "history-ground";

/// Wall time in Unix seconds, for [`Pending`]'s age only (operations: never on a tick).
#[allow(clippy::disallowed_methods)]
fn unix_s() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
thread_local! {
    /// Staged kill: [`Again::put`] ends right after its store write, before its copy, as a process killed there would
    /// (tests only; the test then drops its `Again`, and what it held in memory with it).
    static KILLED_AFTER_STORE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Staged panics (#9833), by the export directory of the archiver they are for: how many places are passed before one
/// panics: one right before each of its store calls and, once it is open, one right after.
#[cfg(test)]
static STAGED_PANICS: std::sync::Mutex<std::collections::BTreeMap<PathBuf, u64>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

#[cfg(test)]
fn staged_panic(public: &Path) {
    let mut staged = STAGED_PANICS.lock().unwrap();
    match staged.get_mut(public) {
        Some(0) => {
            staged.remove(public);
            drop(staged);
            panic!("staged at a store call");
        }
        Some(left) => *left -= 1,
        None => {}
    }
}

/// Each write of a day's bundle index in the tests, in order: the archiver's export directory, the key and the start of
/// its last window (#9833).
#[cfg(test)]
static INDEXES: std::sync::Mutex<Vec<(PathBuf, String, i64)>> = std::sync::Mutex::new(Vec::new());

/// Where each record on the disk goes off the machine: the shipper, and the archiver (parts only, numbered among
/// the parts).
/// The most bytes of parts that wait in the archiver's channel. Past it the parts stay in the log on the disk, which the
/// compactor keeps until they are archived, and the archiver reads them from there once it has taken those queued: a
/// store out of reach for hours costs this much memory at most, never the log's rate times the outage.
const ARCHIVE_WINDOW: u64 = 64 << 20;

/// The most bytes of records that wait in the public stream's channel (#2803). Past it the records stay in the log on
/// the disk, where each already is before it is handed on and which the compactor keeps until the stream has published
/// them, and the stream reads them from there once it has taken those queued ([`stream_from_log`]). A stream that
/// falls behind the world (a slow disk under its syncs, a recovery that takes minutes) costs this much memory at
/// most, never the log's rate times how far it is behind: at 1,000 agents that was 32 MB a minute for the hour of the
/// soak. Nothing is dropped: the stream is handed every record, in order, from one place or the other.
const STREAM_WINDOW: u64 = 64 << 20;

/// The most bytes of records that wait in the shipper's channel (#10474). Past it they stay in the log on the disk,
/// which the compactor keeps from the shipper's mark on, and the shipper reads them from there once it has taken those
/// queued ([`ShipFeed`]): a store out of reach for hours costs this much memory at most.
const SHIP_WINDOW: u64 = 64 << 20;

/// The world's time zone as its row in the directory `spec` names it (#8253, `directoryd::worlds::list::time_zone_of`),
/// read once at the start (as the creator's first read is, R17): `None` when the row names none; `Err` when the store
/// does not answer, and [`world_sky`] then keeps the calendar the world holds.
fn directory_time_zone(spec: &str, lineage: [u8; 16], zone: Id) -> R<Option<String>> {
    let store = Patient::new(supervisor::bucket::Bucket::from_spec(spec).map_err(refusal)?);
    let z = directoryd::worlds::list::time_zone_of(&store, &lineage, zone)
        .map_err(|e| format!("not read from the directory: {}", refusal(e)))?;
    println!(
        "time zone: {}",
        z.as_deref().unwrap_or("none in the directory")
    );
    Ok(z)
}

/// The world's one creator, read from its record in the directory `spec` names (G1e, #3532) at the start, and again
/// each [`CREATOR_EVERY`] on a thread of its own: a change replaces it (there is never more than one), and a failed
/// read keeps the last.
fn creator(spec: &str, built: &Built) -> R<Arc<Creator>> {
    let bucket = supervisor::bucket::Bucket::from_spec(spec).map_err(refusal)?;
    let store = Arc::new(Patient::new(bucket));
    let roles = Arc::clone(&store);
    let (lineage, zone) = (built.header.lineage.0, built.header.zone);
    let read = Arc::new(move || directory_creator_of(&*store, &lineage, zone));
    let admission = Arc::clone(&read);
    // R17: one try at the start: the list and the name record, two reads of up to the client's 5 s each, so about 10 s
    // at most before listening. A store that does not answer starts the world with no creator known (edits fail
    // closed), `degraded` in health.json, and the creator's thread tries again until the store answers.
    let (first, waiting) = match read() {
        Ok(c) => {
            measures::CREATOR.current();
            (c, false)
        }
        Err(e) if e.name == "store-unreachable" => {
            let fault = refusal(e);
            measures::CREATOR.degraded(&fault, 1, STREAM_RETRY_MS[0]);
            eprintln!(
                "worldd: the creator's record waits for the store: {fault}; the world starts without it"
            );
            (None, true)
        }
        Err(e) => return Err(refusal(e)),
    };
    let creator = Creator::with_reader(
        (!waiting).then_some(first),
        Arc::new(move || admission().ok().flatten()),
    )
    // The site's operators, read from the same store, and only when one edits.
    .with_operators(Arc::new(move |principal| {
        directoryd::accounts::operators::operator_of(&*roles, principal)
            .map(|o| o.is_some())
            .map_err(|e| e.name)
    }));
    let creator = Arc::new(creator);
    let say = |c: Option<Id>| c.map_or_else(|| "none".to_owned(), principal_text);
    println!("creator: {}", say(first));
    let watched = Arc::clone(&creator);
    std::thread::Builder::new()
        .name("creator".into())
        .spawn(move || {
            if waiting
                && let Ok(c) = until_answered("the creator's record", &measures::CREATOR, || {
                    patiently(|| read())
                })
                && watched.set(c)
            {
                println!("creator: {}", say(c));
            }
            loop {
                std::thread::sleep(CREATOR_EVERY);
                match read() {
                    Ok(c) if watched.set(c) => println!("creator: {}", say(c)),
                    Ok(_) => {}
                    Err(e) => eprintln!("worldd: the creator's record: {}", refusal(e)),
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(creator)
}

/// `worldd serve --dir <world folder> [--socket <path>] [--checkpoint-every <bytes>] [--compact-after <bytes>]
/// [--store <store>] [--machine <name>] [--rate <num>/<den>]`: runs the world until killed. A checkpoint is taken each
/// `--checkpoint-every` bytes of log (default 8 MiB); the log is compacted once every reader has passed at least
/// `--compact-after` bytes of it (default 64 MiB, `compactor`). The clock's rate is world µs per real µs (default 1/1); a start whose rate differs from the
/// last logged applies a new mapping, and the mapping in force is on the zone root for every copy (E7b, #3516). With
/// `--sleep <alarm daemon's socket> [--world-name <name>]` (O2, the launcher's), a still world with nothing due for a
/// minute goes to sleep and exits 75 (`sleep.rs`); its name is its folder's unless given.
pub fn run(args: &[String]) -> i32 {
    crate::stopped::install(); // D6: a SIGTERM or SIGINT leaves one line naming it
    match serve(args) {
        Ok(()) => 0,
        Err(e) => {
            let _ = writeln!(std::io::stderr(), "worldd serve: {e}");
            1
        }
    }
}

fn serve(args: &[String]) -> R<()> {
    let _ = STARTED.set(std::time::Instant::now());
    stamp("launch");
    // A test's long load (#4013's A2): `$WORLDD_HOLD_LOAD_S` seconds of progress first. Only in a build with the
    // `hold-load` feature (v2/tools/ops/x5-start-progress.sh); a release build has no hold.
    #[cfg(feature = "hold-load")]
    for _ in 0..std::env::var("WORLDD_HOLD_LOAD_S").map_or(0, |s| s.parse::<u64>().unwrap_or(0)) {
        std::thread::sleep(std::time::Duration::from_secs(1));
        stamp("held");
    }
    let dir = PathBuf::from(arg(args, "--dir").ok_or(
        "usage: worldd serve --dir <world folder> [--socket <path>] [--checkpoint-every <bytes>] \
         [--compact-after <bytes>] [--store <store>] [--machine <name>] [--directory <file>] [--rate <num>/<den>] \
         [--sleep <alarm socket> [--world-name <name>]] [--addons]",
    )?);
    // A folder whose restore was cut off lacks files that no later check names (#9580): it is not started.
    directoryd::backup::finished(&dir).map_err(refusal)?;
    room_to_start(&dir);
    let socket = arg(args, "--socket")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("WORLDD_SOCKET").map(PathBuf::from))
        .unwrap_or_else(|| dir.join("gateway.sock"));
    let meta_path = dir.join("world.json");
    let meta = json::parse(&std::fs::read_to_string(&meta_path).map_err(io(&meta_path))?)?;
    if meta.get("format").and_then(Json::str) != Some("souls/world/1") {
        return Err("world.json is not souls/world/1".into());
    }
    let souls = souls(&meta)?;
    let catalogue = match std::fs::read_to_string(dir.join("bodies.json")) {
        Ok(text) => skills::wear::Catalogue::read(&text)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => skills::wear::Catalogue::default(),
        Err(e) => return Err(format!("body-catalogue: {e}")),
    };
    let mut born = born(&meta, &catalogue)?;
    // The body classes its catalogue admits, their grounds cut with the towns (S12).
    let classes: Vec<_> = catalogue.classes().collect();
    let facts = dir.join("facts.json");
    let mut kinds = Vec::new();
    // The first start on a release's entries: who uses what goes with them is asked once more.
    crate::entries_upgrade::again::at_start(&dir);
    let mut read = crate::missing_entries::put_back(&dir);
    // #10024: before a fork's entries are read and its support is checked, one that was changed is put back by its hash.
    if meta.get("fork") == Some(&Json::Bool(true)) && crate::entries_mend::at_start(&dir)? {
        read = supervisor::deploy::entries_digest(&dir.join("entries"));
    }
    let (mut unread, mut stood) = (Vec::new(), Vec::new());
    if dir.join("entries").is_dir() {
        entries_by(&dir.join("entries"), &mut kinds, &mut |p| {
            Ok(crate::missing_entries::text(p, &mut unread))
        })?;
        crate::missing_entries::tell(&unread);
        if meta.get("fork") == Some(&Json::Bool(true)) {
            stood = crate::entries_mend::stood(&dir, &mut kinds);
        }
    }
    let lost = {
        use worldd::closed::kept::Lost;
        let name = |(p, _): &(PathBuf, String)| Some(p.file_name()?.to_string_lossy().into_owned());
        match read {
            _ if !unread.is_empty() => Lost::Files(unread.iter().filter_map(name).collect()),
            None if kinds.is_empty() && crate::missing_entries::had(&dir) => Lost::Set,
            _ => Lost::Nothing,
        }
    };
    stamp("entries");
    let _ = COURSES_CACHE.set(dir.join("facts.courses"));
    // S5: a world's newest checkpoint is read while its facts are built, once (#5513): the engine takes what is read,
    // and the towns and the stream a frozen copy of its tree, which shares the nodes' fields with it.
    let restoring = {
        let d = dir.join("checkpoints");
        sim::threads::at_start("restore", move || match d.is_dir() {
            true => answers::restore(&d),
            false => Ok(None),
        })?
    };
    // The world's stock (#4837): one that does not read is said, and the world serves with none.
    let stock = worldd::stock::Data::read(&dir).unwrap_or_else(|e| {
        eprintln!("worldd: stock not read ({e}); a take carries nothing");
        None
    });
    let mut built = build_stocked(
        &std::fs::read_to_string(&facts).map_err(io(&facts))?,
        &kinds,
        stock.as_ref(),
        false,
    )?;
    built.catalogue = catalogue.clone();
    if stock.is_some() {
        println!(
            "stock: {} containers stocked, {} library words",
            built.stock.stocks.len(),
            built.stock.words.len()
        );
    }
    // A Soul's body runs its family's forms (E21, #2791): a wave or a bow on its own body.
    replica::kinds::entry::family_forms(&mut kinds, plain(&built.body_kind));
    let stored_header = if meta.get("fork") == Some(&Json::Bool(true)) {
        let header =
            replica::effects::Header::read(&std::fs::read(dir.join("header")).map_err(io(&dir))?)
                .map_err(refusal)?;
        if header.zone != built.root {
            return Err("served-fork-support-mismatch: the header is another world's".into());
        }
        fork_kinds(&dir, &header, &mut built)?;
        // Every kind the header pins is this build's by its exact pin, or kept by the fork's own kinds text (#7715),
        // so what `adopt` leaves new are the kinds the release's move added since the fork (#6802), which
        // `added_kinds` defines at the first tick.
        let _ = adopt(&mut built, header.clone(), &owners(&dir));
        Some(header)
    } else {
        None
    };
    let name = stored_header.as_ref().map_or_else(
        || instance(built.root),
        |h| {
            format!(
                "{}-{}-{}",
                to_hex(&h.lineage.0),
                to_hex(&h.zone.scope().0),
                h.zone.counter()
            )
        },
    );
    if meta.get("name").and_then(Json::str) != Some(name.as_str()) {
        return Err("world-identity-mismatch".into());
    }
    // #10197: what its operator asked of the world's tiles: the world is copied as it stands before anything writes it.
    let tiles = crate::turning::begin(&dir, &name);
    let moves = match std::fs::read_to_string(dir.join("moves.json")) {
        Ok(t) => json::parse(&t)?,
        Err(_) => Json::Obj(Vec::new()),
    };
    println!(
        "world {name}: {} entries, {} souls",
        kinds.len(),
        souls.len()
    );
    let names: Vec<&str> = built
        .activities
        .iter()
        .map(|a| plain(a.name.as_str()))
        .collect();
    println!("activities: {}", names.join(", "));
    // The newest checkpoint first, so the log is read from its place (K4b): only the records after it are read and
    // held, so a restart's read follows the log since the last checkpoint, never the world's age (#2803). A fork's
    // checkpoint is its authoritative base; any other world's is the one the engine resumes from.
    let engine_restored = restoring
        .join()
        .map_err(|_| "checkpoint-restore-panicked")?
        .map_err(refusal)?;
    let copy = |r: &sim::checkpoint::Restored| sim::checkpoint::Restored {
        tree: r.tree.frozen(),
        root: r.root.clone(),
        rejected: Vec::new(),
        blobs: Default::default(),
    };
    let (fork_restored, newest) = match &stored_header {
        Some(_) => (
            Some(
                engine_restored
                    .as_ref()
                    .map(copy)
                    .ok_or("served-fork-checkpoint-missing")?,
            ),
            None,
        ),
        None => (None, engine_restored.as_ref().map(copy)),
    };
    let place = fork_restored
        .as_ref()
        .or(newest.as_ref())
        .and_then(|r| r.root.log);
    let log_path = dir.join("log");
    let (log, found) = Log::open_at(FileStore::open(&log_path).map_err(refusal)?, EPOCH, place)
        .map_err(refusal)?;
    let store = log.close();
    // The log on the disk, for the readers that start before the checkpoint (the public stream, the shipper, the
    // archive): they read it a batch at a time, so nothing holds the whole log (#2803).
    let disk = OnDisk {
        path: log_path.clone(),
        first: sim::log::compact::read_cut(&log_path)
            .map_err(refusal)?
            .map_or(0, |c| c.at.record),
        end: found.first + found.records.len() as u64,
        at: place.filter(|a| a.record == found.first && a.offset == found.start as u64),
        // As the log's writer takes its first durable place from what it recovers (`Log::open_at`).
        tail: found.header.map(|_| sim::log::At {
            record: found.first + found.records.len() as u64,
            offset: found.end as u64,
            crc: found.last_crc,
        }),
    };
    // A start from the checkpoint's place does not read the log's cut: that it continues the chain is checked here,
    // one batch from it, so a bad cut is still refused at the start (`log-read`), not later by a reader that needs it.
    if let Some(cut) = sim::log::compact::read_cut(&log_path).map_err(refusal)?
        && cut.at.record < found.first
    {
        let (_, reached) = LogReader {
            path: log_path.clone(),
            at: Some(cut.at),
        }
        .batch(cut.at.record, cut.at.record + 1)
        .map_err(refusal)?;
        // Records follow the cut, so none read there means the cut's record does not check.
        if reached <= cut.at.record {
            return Err(format!(
                "log-cut-bad: the log's record {} at its cut does not check",
                cut.at.record
            ));
        }
    }
    stamp("log read from the checkpoint");
    // K16: a world is served under its own header, the one its log names, never one rebuilt from this build's code.
    // A fork's is its `header`, checked above against this build's kinds.
    if stored_header.is_none() {
        // Read from a checkpoint with no part after it (an idle world), the header is checked against the newest
        // part in the log before it, read from the disk a batch at a time: the log kept from its cut, which the
        // compactor bounds, as a start from the cut read it.
        let mut earlier = Vec::new();
        if found.records.iter().all(|b| recorder::is_input(b)) && found.first > disk.first {
            disk.each_from(disk.first, &mut |_, bytes| {
                if !recorder::is_input(bytes) {
                    earlier = vec![bytes.to_vec()];
                }
                Ok(true)
            })
            .map_err(refusal)?;
        }
        let named = if earlier.is_empty() {
            &found.records
        } else {
            &earlier
        };
        let (header, owners) = own_header(&dir, &built, named)?;
        // A checkpoint holds the import, whatever is left of the log.
        let reached = place.map_or(disk.end, |at| at.record.max(disk.end));
        worldd::seed_parts::all_there(&header, reached).map_err(refusal)?;
        let unknown = adopt(&mut built, header, &owners);
        crate::missing_entries::say(&dir, read.as_ref(), &unknown);
    }
    // A fork's checkpoint is its authoritative base. Seed all readers with that base, then replay only later
    // records; imported facts contribute registered geometry/definitions, never replacement world state.
    let started = if let Some(header) = stored_header {
        let restored = fork_restored.ok_or("served-fork-checkpoint-missing")?;
        if restored.root.version.lineage != header.lineage
            || restored.root.version.zone != header.zone
        {
            return Err("served-fork-checkpoint-mismatch".into());
        }
        stamp("checkpoint restore");
        let record = restored.root.record;
        let checkpoint = view_out::capture_checkpoint(
            &dir.join("checkpoints").join(format!("ckpt-{record:020}")),
            &restored.root,
        )
        .map_err(refusal)?;
        let mut initial = Replica::restored(
            header.clone(),
            restored.tree,
            restored.root.version.sequence,
        );
        initial
            .tree_for_seal()
            .set_carried_kinds(built.carried.clone());
        let mut live = initial.frozen();
        let needs_mapping = !initial
            .tree()
            .time()
            .iter()
            .any(|t| matches!(t, TimeEffect::Mapping(_)));
        let mut observer = None;
        let observed_real = answers::now();
        for (offset, bytes) in found.after(record).iter().enumerate() {
            crate::progress();
            if !recorder::is_input(bytes) {
                let part = replica::effects::Part::read(bytes).map_err(refusal)?;
                live.apply(&part).map_err(refusal)?;
                // Only a fully validated durable part may provide an observer before the checkpoint's first clock.
                if needs_mapping && observer.is_none() {
                    observer = first_stream_mapping(
                        &part,
                        &header,
                        record.max(found.first) + offset as u64,
                        observed_real,
                    );
                }
            }
        }
        stamp("log applied");
        built.header = header.clone();
        project_resting(&built, &mut live, &kinds)?;
        let doors = Doors::new(header, built.rules.clone(), live.tree().next());
        let towns = Town::with_planner_classes_on(
            live.tree().frozen(),
            built.ground,
            doors,
            sim::ground::START_THREADS,
            classes.iter().copied(),
        )
        .map_err(|e| format!("the fork's town: {e}"))?;
        stamp("town and planner");
        let resumed = initial.frozen();
        (
            initial,
            Some((resumed, record)),
            observer,
            Some(checkpoint),
            towns,
        )
    } else {
        let mut initial = Replica::start(built.header.stored()).map_err(refusal)?;
        initial
            .tree_for_seal()
            .set_carried_kinds(built.carried.clone());
        // The newest checkpoint that verifies (K5) is where the engine resumes (`answers::start`), so the towns and
        // the views' hub start from it too, with only the log after it applied: a restart's work follows the log
        // since the last checkpoint, never the world's age (#3837). Without one, the log from record 0.
        match newest {
            Some(r) => {
                if r.root.version.lineage != built.header.lineage
                    || r.root.version.zone != built.header.zone
                {
                    return Err("checkpoint-world-mismatch".into());
                }
                if found.first > r.root.record {
                    return Err(format!(
                        "log-compacted-past-checkpoint: the log is kept from record {}, the checkpoint is at {}",
                        found.first, r.root.record
                    ));
                }
                stamp("checkpoint restore");
                let record = r.root.record;
                let mut at =
                    Replica::restored(initial.header().clone(), r.tree, r.root.version.sequence);
                at.tree_for_seal().set_carried_kinds(built.carried.clone());
                let towns = recovered_towns(&built, &at, found.after(record), &classes, &kinds)?;
                (initial, Some((at, record)), None, None, towns)
            }
            None if found.first > 0 => {
                return Err(format!(
                    "log-compacted-past-checkpoint: the log is kept from record {} and no checkpoint verifies",
                    found.first
                ));
            }
            None => {
                let towns = recovered_towns(&built, &initial, &found.records, &classes, &kinds)?;
                (initial, None, None, None, towns)
            }
        }
    };
    // `resumed` is the engine's starting point (a checkpoint's tree and record) when it differs from the stream's.
    let (initial, resumed, stream_mapping, checkpoint, (mut town, mut planner)) = started;
    // #10197: tried on a copy in memory here, before the world is anyone's; the first tick writes it.
    let turn = tiles.settle(&built.header, &town.tree);
    stamp("tiles");
    // #9486: where a public stream begun anew reads the log from: the engine's own checkpoint, which the log is kept
    // from, not the world's first record, which a compacted log no longer holds.
    let stream_anew_from = resumed.as_ref().map(|(at, record)| (at.frozen(), *record));
    // New Soul Actions (#4954): the kinds the release's entries upgrade added since the header, defined in the world's
    // history at the first tick; before the activities are served and the rules handed to the engine. The town and the
    // planner commit the edits that change the ground (BUILDSAFE) under their doors' rules, made before: each takes the
    // rules as they are now, a changed added kind at the world's revision included.
    let mut define = added_kinds(&mut built, &town.tree, &kinds);
    let added = added_pins(&built, &town.tree, &define);
    {
        use worldd::closed::kept::{Lost, Read, start};
        let places = match lost {
            Lost::Nothing => Default::default(),
            _ => with_floors(&town.tree),
        };
        let read = Read {
            entries: &kinds,
            kinds: &own_kinds(&dir, &built, &town.tree),
            lost: &lost,
            stood: &stood,
            places: &places,
        };
        start(&dir, &read);
    }
    let kind_bindings = served_kind_bindings(
        &built,
        replica::kinds::defined::nodes(&town.tree)
            .into_iter()
            .map(|(_, full, bytes)| (full, bytes.is_empty()))
            .collect(),
        &define,
        &kinds,
    );
    // #7309: the activities a creator defined in the world, made as the entries' are, by the same reading; each pinned
    // by a definition of its own at the first tick when the world has none yet (a restart finds the one written then).
    // #7320: every revision's activity is known (one started under an older revision runs on after a restart); the
    // newest is the one served.
    let defined = worldd::activity_kinds::definitions(&town.tree);
    // #11180: a kind made in a newer version of the world stays; what of it is refused here is said once, where a
    // rehearsal keeps what its build says (`supervisor::deploy::newer_words_said`). Every revision's: a thing keeps the
    // acts of the one it was made of.
    let revisions = worldd::activity_kinds::revisions(&town.tree);
    let newer = worldd::activity_kinds::with_newer_words(&revisions);
    if !newer.is_empty() {
        eprintln!(
            "kinds with words this version doesn't know: {}",
            newer.join(", ")
        );
    }
    let made = worldd::activity_kinds::of_definitions(&revisions);
    let older: Vec<Name> = {
        let newest = worldd::activity_kinds::of_definitions(&defined);
        made.iter()
            .filter(|a| !newest.iter().any(|n| n.name == a.name))
            .map(|a| a.name.clone())
            .collect()
    };
    worldd::activity_kinds::admit(
        &mut built.rules.kinds,
        Some(&town.tree),
        &defined,
        &made,
        import_eden::GROUND,
    );
    for a in &made {
        if !built.header.kinds.contains(&a.name)
            && !replica::kinds::defined::defines(&town.tree, &a.name)
        {
            define.push(a.name.clone());
        }
    }
    if !made.is_empty() {
        println!(
            "activities defined in the world: {}",
            made.iter()
                .map(|a| plain(a.name.as_str()))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    built.activities.extend(made);
    known_kinds(&mut built, &town.tree)?;
    // #8951: the same of the kinds the world loaded, which its commits are checked by: they hold a kind under each
    // pin the world keeps. The entry a thing borrows by a name two pins share is the one the rules lent as they were
    // built, before those pins were added (#9050), so the commit lends its places as the write does.
    if let Some(line) = shared_line("loaded kinds", &built.rules) {
        println!("{line}");
    }
    town.doors.rules.clone_from(&built.rules);
    planner.doors.rules.clone_from(&built.rules);
    let base_record = resumed.as_ref().map_or(0, |(_, r)| *r);
    // The body classes' grounds were cut with the towns (S12), each once, the planner given a copy.
    stamp("body classes");
    // Made again after each edit, by the edit checker (#9127).
    let kept_ways = worldd::kept_ways::tell(&dir, &mut town);
    // The world's entry (C3): `world.json`'s `entry`, else the first place it lists for a Soul. The ground that holds
    // it is the main ground: a stand point or a restart is never put in ground no walk from there reaches.
    let int = |v: &Json| match v {
        Json::Int(n) => i64::try_from(*n).ok(),
        _ => None,
    };
    let entry = match meta.get("entry").and_then(Json::arr) {
        Some([x, z]) => int(x).zip(int(z)),
        _ => None,
    }
    .or_else(|| souls.first().map(|(_, x, z)| (*x, *z)))
    .map_or(Vec3::ZERO, |(x, z)| Vec3::new(x * 1000, 0, z * 1000));
    town.set_entry(entry);
    // Births by the world's arrival place (`world.json`'s `arrival`, the middle of a place its facts name), else the
    // entry. A named place the facts no longer hold never keeps the world from starting: its Souls arrive at the
    // entry, and the start says why.
    let arrived = match meta.get("arrival") {
        None => None,
        Some(_) => std::fs::read_to_string(&facts)
            .map_err(|e| e.to_string())
            .and_then(|text| arrival(&meta, &text))
            .unwrap_or_else(|e| {
                eprintln!("worldd: arrival-refused: {e}; Souls arrive at the entry");
                None
            }),
    };
    if let Some((x, z)) = arrived {
        println!(
            "worldd: Souls arrive at {} ({:.3},{:.3} m)",
            meta.get("arrival").and_then(Json::str).unwrap_or(""),
            x as f64 / 1000.0,
            z as f64 / 1000.0
        );
    }
    // The creator's own arrival place (#5006) comes first: an operator's `worldd arrival` is told it is overridden.
    if let Some((_, at)) = replica::arrival::point(&town.tree) {
        println!(
            "worldd: the world's creator names where Souls arrive ({:.3},{:.3} m): it overrides world.json's {} while \
             it names one",
            at.x as f64 / 1e6,
            at.z as f64 / 1e6,
            if arrived.is_some() {
                "arrival"
            } else {
                "entry"
            }
        );
    }
    let birth = arrived.map_or(entry, |(x, z)| Vec3::new(x * 1000, 0, z * 1000));
    match town.main_ground() {
        Some((held, dry)) => println!(
            "main ground: the entry's part holds {held} of {dry} dry pieces; the rest is sealed off from it"
        ),
        None => println!("main ground: no dry ground at the entry; no ground is sealed"),
    }
    stamp("main ground");
    let (places, things, all, left, moved) = worldd::places::register(&mut town, &kinds);
    stamp("places registered");
    // #7365: the forms whose walk point no body reaches, worked out once, published beside the entries and read by
    // the acts.
    // #7671: which body classes each place to sit or lie takes, published beside the entries so an agent knows before it walks.
    let place_classes = worldd::place_classes::PlaceClasses::of(&mut town, &kinds, &places);
    stamp("place classes judged");
    let mut no_reach = worldd::no_reach::NoReach::of(&mut town, &kinds);
    // #7681: a thing none of whose places any class can take: its sitting forms, by the place-classes fact.
    no_reach.places_none_take(&town.tree, &kinds, &places, &place_classes);
    let (unreached, no_place, sealed) = no_reach.counts();
    println!(
        "walk points no body reaches: {unreached} forms of things ({no_place} {}, {sealed} {})",
        worldd::no_reach::NO_PLACE,
        worldd::no_reach::NOT_REACHED
    );
    stamp("walk points judged");
    let (not_all, by_class) = place_classes.counts();
    println!(
        "places to sit or lie some body class cannot take: {not_all} ({})",
        by_class
            .iter()
            .map(|(size, n)| format!("{} {n}", size.name()))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let holds = worldd::places::holds(&town, &kinds);
    let runs = worldd::places::runs(&town, &kinds, &places);
    // A thing whose kind has a course of its own and that has none in the tree from where it stands (a world seeded before
    // its rides flew: Eden's launch balloon on soul.game; a boat put down before #11169) is given it at the first tick, and
    // a ride's trips end at home as a seeded one's.
    let given = worldd::places::rides_given(&town, &kinds);
    let trips = worldd::places::ride_trips(&town, &kinds, &places, &given);
    for (thing, _) in given.iter().filter(|(_, c)| c.is_some()) {
        println!(
            "ride given its course at the first tick: {}",
            replica::world_model::show(*thing)
        );
    }
    stamp("places to sit placed");
    for (thing, r) in &runs {
        // As a balloon's loop is printed (`worldd::courses`): where a client's own timetable can be checked.
        println!(
            "ride slot: {} slot {}, lap {} us from {} us, {} stops to get on and off at",
            replica::world_model::show(*thing),
            r.slot,
            r.course.load().map_or(0, |t| t.period),
            r.course.t0,
            r.stops.len()
        );
    }
    let closed_kinds = worldd::closed::Closed::of(&kinds);
    // The declared seats a thing's own shape has none of (#4092), each named, so the line accounts for every one.
    let not_on = not_on_things(&town.tree, &kinds);
    let count = |bare: bool| -> usize {
        not_on
            .iter()
            .filter(|t| t.own.is_empty() == bare)
            .map(|t| t.slots.len())
            .sum()
    };
    let (bare, beyond) = (count(true), count(false));
    for t in &not_on {
        let nums = |v: &[u64]| v.iter().map(u64::to_string).collect::<Vec<_>>().join(", ");
        println!(
            "body slot not on the thing: {} slot {} of {}; its own slots: {}",
            replica::world_model::show(t.thing),
            nums(&t.slots),
            t.entry,
            if t.own.is_empty() {
                "none".to_owned()
            } else {
                nums(&t.own)
            }
        );
    }
    println!(
        "places to sit or lie: {} registered on {} things; {all} body slots declared; {left} with no floor; {bare} on \
         things with no slots of their own; {beyond} past a thing's own slots; {moved} stand points moved to clear ground",
        places.len(),
        things
    );
    // The activities as served (after `adopt`, so by the header's pins), read before the entries become the rules.
    let served_from = kinds.clone();
    // The entries that name the places' slots in the place-classes fact, kept for the edits that judge it again.
    let slot_names = kinds.clone();
    let served_kinds: Vec<_> = built
        .activities
        .iter()
        .filter(|a| !older.contains(&a.name))
        .cloned()
        .collect();
    let served = served_activities(
        &[kinds.as_slice(), defined.as_slice()].concat(),
        &served_kinds,
        &worldd::moves::library().map_err(refusal)?,
    );
    // The world's one parsed kind library (M13, #5512): the checkers, the forms, the engine and the edit checker each
    // keep this copy, never their own.
    let rules = Rules {
        kinds: Arc::new(worldd::acts::pin_made(Json::Obj(kinds), &added)),
        moves,
    };
    // The joined-part rule the world checks every write on (B18, B20 #3356), read from its entries.
    let joined = sim::structure::Structure::from_entries(&rules.kinds);
    let (bays, standing, bearing) = joined.kinds();
    println!(
        "joined parts: bays [{}], standing [{}], bearing [{}]",
        bays.join(", "),
        standing.join(", "),
        bearing.join(", ")
    );
    // #8928: a plain name two of the entries' kinds hold is not found by it, so a write into a slot pinned under
    // another hash by one of them is not judged by kind: said once, as the rules are built.
    if let Some(line) = shared_line("kinds", joined.takes()) {
        println!("{line}");
    }
    let bucket = arg(args, "--store")
        .cloned()
        .or_else(|| std::env::var("WORLDD_STORE").ok())
        .or_else(|| std::env::var(directoryd::directory::s3::URL_ENV).ok())
        .filter(|s| !s.trim().is_empty());
    let creator = match &bucket {
        Some(spec) => Some(creator(spec, &built)?),
        None => None,
    };
    // #8253: the world's time zone as its row in the directory names it (the site's registry gives it), else its
    // world.json's; New York with neither.
    let zones = [
        bucket.as_deref().map_or(Ok(None), |spec| {
            directory_time_zone(spec, built.header.lineage.0, built.header.zone)
        }),
        Ok(meta.get("time_zone").and_then(Json::str).map(str::to_owned)),
    ];
    // K16's text store on the disk, `<dir>/log.text` beside the log as `gateway-link` keeps it (O20b, #3523): a
    // world's words outlive a restart, and O20's shipper has them to ship.
    let text = sim::text::Store::open_dir(
        &dir.join("log.text"),
        replica::ids::Minter::new(worldd::words::scope(built.header.lineage)),
    )
    .map_err(|e| format!("the text store: {}", refusal(e)))?;
    let text = Arc::new(text);
    worldd::words::tell(&text, 0);
    let first = resumed.is_none() && !answers::ticked(&found.records);
    let mend = worldd::words::mend(&text, first);
    // A removal of a person's words asked while the world runs, taken on a thread of its own (W7, `worldd::removal`).
    worldd::removal::watch(dir.clone(), Arc::clone(&text)).map_err(|e| e.to_string())?;
    let (mut off, with) = match &bucket {
        Some(spec) => {
            past_uploads::recording(&dir);
            let machine = arg(args, "--machine")
                .cloned()
                .or_else(|| std::env::var("WORLDD_MACHINE").ok())
                .unwrap_or_else(|| "local".to_owned());
            let parts_from = sim::log::compact::read_cut(&log_path)
                .map_err(refusal)?
                .map_or(0, |c| c.note);
            // R17: no read of the store here ends the world. The claim, the shipper and the archive open on their own
            // threads, tried until the store answers (`shipping` and `archive` in health.json); only a fork's archive
            // base is read before listening, tried the same way.
            let (off, with) = off_machine(
                spec,
                &machine,
                &built,
                &name,
                &dir,
                SourceContext {
                    log: &disk,
                    parts_from,
                    checkpoint: checkpoint.as_deref(),
                    text: Arc::clone(&text),
                    closed: closed_kinds.names(),
                    kept: worldd::view_out::keeps_new().then(|| closed_kinds.kept_names()),
                },
            )?;
            (Some(off), with)
        }
        None => {
            past_uploads::none(&dir);
            (None, directoryd::backup::With::default())
        }
    };
    let off_floors = off.as_ref().map(|o| (o.mark.clone(), o.floor.clone()));
    let (tx, synced) = channel();
    // #6893: how far the world got, records or none, passed on with the records (Handover::handed_to).
    let synced_to = Arc::new(std::sync::atomic::AtomicI64::new(i64::MIN));
    let mut looks = BTreeMap::new();
    imported_births(&dir, initial.header(), &catalogue, &mut born, &mut looks)?;
    let mut cfg = Config::new(built.header.lineage, EPOCH);
    // #6999: a served test's clock. `WORLDD_TEST_CLOCK=1` runs the world in lockstep, its ticks run only when the test
    // asks on `<socket>.clock` (`test_clock_listen`), so each act lands on a named tick and a run repeats. Only the served
    // tests set it; a world served without it runs on the machine's clock.
    let test_clock = std::env::var_os("WORLDD_TEST_CLOCK").is_some_and(|v| v == "1");
    cfg.lockstep = test_clock;
    if test_clock {
        eprintln!("worldd: on a test clock (WORLDD_TEST_CLOCK=1): ticks run only when a test asks");
    }
    // #11928: a free-running test that compares states tick by tick asks for every tick's.
    if std::env::var_os("WORLDD_STATE_EVERY_TICK").is_some_and(|v| v == "1") {
        cfg.state_every = 0;
    }
    // #5378: how long a Soul's client is away before it leaves its activities, ms (a test shortens it; 1 s at least).
    if let Some(ms) = std::env::var("WORLDD_GONE_AFTER_MS")
        .ok()
        .and_then(|s| s.parse::<i64>().ok())
        .filter(|ms| *ms >= 1_000)
    {
        cfg.gone_after = ms * 1000;
    }
    cfg.public_names = Arc::clone(&built.public_names);
    cfg.stocks = Arc::clone(&built.stock.stocks);
    cfg.library_words = Arc::clone(&built.stock.words);
    let every = arg(args, "--checkpoint-every").map_or(Ok(EVERY), |n| {
        n.parse::<u64>().map_err(|_| "--checkpoint-every <bytes>")
    })?;
    cfg.checkpoints = Some((dir.join("checkpoints"), every));
    cfg.first_checkpoint = off.as_ref().and_then(|o| o.origin.clone());
    cfg.restoring = Some(engine_restored);
    let compact_after = arg(args, "--compact-after")
        .map_or(Ok(crate::compactor::MIN_DEAD), |n| {
            n.parse::<u64>().map_err(|_| "--compact-after <bytes>")
        })?;
    cfg.health = Some(dir.join("health.json"));
    crate::missing_entries::keep(&dir, read.as_ref());
    crate::held_entries::tell(&dir);
    cfg.rate = Some(match arg(args, "--rate") {
        Some(r) => r
            .split_once('/')
            .and_then(|(n, d)| Some((n.trim().parse().ok()?, d.trim().parse().ok()?)))
            .ok_or("--rate <num>/<den>")?,
        None => (1, 1),
    });
    cfg.text = Some(Arc::clone(&text));
    let cfg_text = Some(Arc::clone(&text));
    // Gateway subscriptions have their own off-clock tier, apart from the filesystem stream below. Restore its
    // body, ownership and activity membership indexes before the answers thread can hand it any live part.
    let mut hub = worldd::views::subscription::Hub::with_words(text);
    hub.closed(&closed_kinds);
    hub.roles(
        built
            .activities
            .iter()
            .flat_map(|k| &k.roles)
            .filter_map(|r| r.link.as_ref()),
    );
    hub.seed(resumed.as_ref().map_or(initial.tree(), |(at, _)| at.tree()));
    let feed = worldd::views::served::start_with(hub).map_err(refusal)?;
    for bytes in found.after(base_record) {
        crate::progress();
        if !recorder::is_input(bytes) {
            feed.record(bytes.clone());
        }
    }
    feed.log_ends();
    // Every record read at the start is applied: they are given back now, never held for the world's life (#2803).
    drop(found);
    cfg.served = Some(feed.clone());
    worldd::views::served::listen(feed, &socket.with_extension("views")).map_err(refusal)?;
    // O20's shipper for the world's own stores (its words, uploads and removal list, its tokens, the gateway's uploads
    // and its store generation label: #6752), keyed by its lineage as O12's restore reads them back (O20b, #3523);
    // with no bucket set it says so once and ships nothing.
    let lineage = to_hex(&built.header.lineage.0);
    let stores = directoryd::backup::world_stores(&lineage).map_err(refusal)?;
    let strip = format!("worlds/{lineage}/");
    // #9580: with a store, only while this process holds the world's claim there.
    let claims = with.may.is_some();
    let set = |k: &str| std::env::var(k).is_ok_and(|v| !v.trim().is_empty());
    let ships = set(directoryd::backup::URL_ENV);
    let with = directoryd::backup::With {
        mend: Some(mend),
        standing: Some(Box::new(move |s| {
            measures::backup_passed(worldd::backup_claim::health(Some(s), claims));
        })),
        ..with
    };
    if ships {
        measures::backup_passed(worldd::backup_claim::STARTING.to_owned());
    } else {
        measures::WORLD_BACKUP.set_json(worldd::backup_claim::health(None, claims));
    }
    let backup = directoryd::backup::run("worldd", dir.clone(), stores, with, &strip)
        .map_err(|e| format!("refusing to start: {}", refusal(e)))?;
    println!("{backup}");
    if ships && !claims {
        eprintln!("{}", worldd::backup_claim::UNCLAIMED);
        if set("DIRECTORY_STORE_ENDPOINT") {
            eprintln!("{}", worldd::backup_claim::ENDPOINT);
        }
    }
    cfg.synced = Some(tx);
    cfg.synced_to = Some(Arc::clone(&synced_to));
    // #9464: the load the run before ended itself on, if it did: this start leaves it held.
    cfg.build = build_id();
    cfg.note = worldd::stalled::read(&dir);
    let work = cfg.work.clone();
    let mut noted = Some(dir.clone());
    // A failed log or text store ends the process by name; the unit restarts the world from its log (#4134).
    cfg.halted = Some(answers::exit_on_halt());
    // E6's day, night and weather on the world's calendar in its own zone, written at the first tick of a world whose
    // node holds none (C5) or holds another real-time calendar (#8250, `sim::daylight::settle`).
    let (sky, stand_in) = world_sky(built.header.lineage, &zones);
    (cfg.sky, cfg.sky_stand_in) = (Some(sky), stand_in);
    cfg.hatches = hatches(&dir.join("hatches"))?;
    // The engine's own acts (C2) and the activities they run (C30).
    cfg.engine = Some((built.rules.clone(), built.activities.clone()));
    cfg.laid = Arc::clone(&built.laid);
    cfg.judged = Arc::clone(&built.judged);
    cfg.define = define;
    if let Some((turn, watch)) = turn {
        cfg.turn = Some(turn);
        crate::turning::watch(watch);
    }
    // With a directory, its authoritative creator (including none) is always used; static metadata is only the
    // standalone seeded-world fallback. A lookup refused above ended the start; one the store did not answer (R17)
    // left no creator known until it does, so edits fail closed meanwhile.
    if let Some(c) = creator {
        cfg.edits = Some(Editing {
            // Not read: the checker takes the creator from `cfg.creator`.
            creator: built.header.zone,
            kinds: built.rules.kinds.clone(),
        });
        cfg.creator = Some(c);
    } else if let Some(c) = meta.get("creator").and_then(Json::str) {
        cfg.edits = Some(Editing {
            creator: creator_of(c)?,
            kinds: built.rules.kinds.clone(),
        });
    }
    let kind_bindings = kind_bindings.to_json();
    // The generated text attests this complete record. Older worldd regenerates the text without this annotation,
    // so rollback cannot leave a newer gateway serving a stale binding file. Mixed writes are withheld.
    built.kinds_text.push_str(&format!(
        "# souls-kind-bindings {}\n",
        to_hex(&sha256(kind_bindings.as_bytes()))
    ));
    // The activities as this start serves them, which the gateway hands out with the entries (`activities.json`).
    let served_path = dir.join(ACTIVITIES_FILE);
    let served = served.to_json();
    // The forms whose walk point no body reaches (#7365), which the gateway hands out after the entries too.
    let no_reach_path = dir.join(worldd::no_reach::FILE);
    let no_reached = no_reach.to_json().to_json();
    // How a deck of slides is read and the pictures one may show (#9218), which the gateway hands out after them too.
    let slides = worldd::slides::record()?;
    // Which body classes each place to sit or lie takes (#7671), which the gateway hands out after the entries too.
    // Kept by the world, which judges the places a god's edit touches again and writes it again (#7688).
    let place_classes = worldd::place_classes::Served {
        fact: place_classes,
        path: dir.join(worldd::place_classes::FILE),
        kinds: slot_names,
        dirty: false,
    };
    // The public stream this world serves, which the history page's Back to live names (#3661).
    let key = Key {
        node: built.header.zone,
        level: Level::Full,
        audience: Audience::Everyone,
    };
    // Each file whole or not at all: it may be read at any moment. They are written at the same time, so a slow disk
    // holds the start for the slowest of them, not for their sum (#8398). The kinds text names the bindings by their
    // hash, so those two are one write, in that order; no other of these files names another.
    at_once(vec![
        Box::new(|| {
            synced_over(&dir, "kind-bindings.json", &kind_bindings)?;
            // A fork's kept lines are its only copy of a pinned revision a later build makes otherwise.
            synced_over(&dir, KEPT_KINDS, &built.kinds_text)
        }),
        Box::new(|| renamed_over(&served_path, &served)),
        Box::new(|| renamed_over(&no_reach_path, &no_reached)),
        Box::new(|| synced_over(&dir, worldd::slides::FILE, &slides)),
        Box::new(|| place_classes.write().map_err(io(&place_classes.path))),
        Box::new(|| public_history_live(&dir, &name, &built.header, &key)),
    ])?;
    cfg.served_activities = Some((served_path, served_from));
    cfg.no_reach = Arc::new(no_reach);
    cfg.place_classes = Some(place_classes);
    cfg.kept_ways = Some(kept_ways);
    cfg.kept_edits = Some(dir.join(worldd::kept_edits::FILE));
    // #11555: what a creator's acts are tried in, each in a process of its own.
    cfg.tries = this_program().map(|program| worldd::tryout::Base {
        program,
        facts: facts.clone(),
        kept: dir.join(KEPT_KINDS),
        owners: dir.join("header.kinds"),
        moves: dir.join("moves.json"),
        header: built.header.stored().to_vec(),
        ground: built.ground,
        body: plain(&built.body_kind).to_owned(),
        activities: (built.activities.iter())
            .map(|a| a.name.as_str().to_owned())
            .collect(),
    });

    // The world's own paces (#8641), as `worldd pace` left them. Ones it cannot have never keep it from starting: it goes
    // at those its root says.
    cfg.paces = worldd::paces::wished(&meta).unwrap_or_else(|e| {
        eprintln!("worldd: paces-refused: {e}; the world keeps the paces it had");
        None
    });
    // The rules of its own (#10895), as `worldd addon` left them, where this server is started for them. A wish that does
    // not read asks for none.
    cfg.addons = (args.iter().any(|a| a == "--addons")).then(|| worldd::addons::Start {
        dir: dir.clone(),
        asked: worldd::addons::wishes(&meta),
    });
    let ground = built.ground;
    cfg.join = Some(Join {
        entry: (ground, birth),
        family: humanoid()?,
        kind: Name::new(&built.body_kind).ok_or("the body's kind")?,
        per_tick: 8,
    });
    // Every reach a birth or a creator's arrival is judged by starts from the town's own entry (#5006).
    cfg.main_entry = town.entry();
    cfg.wear = Some(answers::Wearing {
        catalogue,
        born,
        looks,
    });
    cfg.built_bodies = Some(Box::new(move |placed: &Placed, builds| {
        let b = bodies(
            town,
            planner,
            ground,
            entry,
            placed,
            places.clone(),
            runs.clone(),
            builds,
        )
        .map(|mut b| {
            // A balloon's trip ends when it is home again: what its start form set goes back.
            for (thing, ends) in &trips {
                b.slots.trip_ends(*thing, ends.clone());
            }
            for (thing, course) in &given {
                b.slots.give_course(*thing, course.clone());
            }
            // Each place a line of holds leads to is climbed to (#7373).
            for (thing, slot, line, grips) in &holds {
                b.slots.set_holds(*thing, *slot, line.clone());
                b.slots.set_grips(*thing, *slot, grips.clone());
            }
            b
        });
        stamp("places to sit registered");
        b
    }));
    // Capture and validate the public source before answers starts its K5 writer: normal pruning may remove an
    // eligible older checkpoint. The engine still starts from its newest restored state and unchanged clock.
    let views = dir.join("views");
    let stream_spec = bucket
        .as_deref()
        .map(str::to_owned)
        .unwrap_or_else(|| format!("folder:{}", dir.join(".stream-recovery-store").display()));
    // The world's own objects under the store generation its folder names (#4954), as the shipper's.
    let (stream_world, generation) = placed(&name, &dir)?;
    let stream_store = Patient::new(Generation::new(
        supervisor::bucket::Bucket::from_spec(&stream_spec)
            .map_err(refusal)?
            .for_world(),
        stream_world,
        generation.as_deref(),
    ));
    // R15: the stream's backup to the store, on its own thread with its own client.
    let backup_store = Generation::new(
        supervisor::bucket::Bucket::from_spec(&stream_spec)
            .map_err(refusal)?
            .for_world(),
        stream_world,
        generation.as_deref(),
    );
    // ... and its clean-up of old generations, on another thread with another client (#4954): a slow delete holds
    // back no put. It deletes under the same generation the backup puts under.
    let cleanup_store = Generation::new(
        supervisor::bucket::Bucket::from_spec(&stream_spec)
            .map_err(refusal)?
            .for_world(),
        stream_world,
        generation.as_deref(),
    );
    // ... and the store's identity, kept with the head its backup last confirmed there: a digest of its address (and
    // its generation's place), so a store moved to another bucket or place is learned again rather than fenced on.
    let backup_identity = replica::encode::to_hex(&replica::ids::sha256(
        generation
            .as_deref()
            .map_or_else(|| stream_spec.clone(), |g| format!("{stream_spec} g/{g}/"))
            .as_bytes(),
    ));
    if let Some(seed) = stream_mapping {
        println!(
            "stream: initial mapping from durable record {} effect {}",
            seed.record, seed.sequence
        );
    }
    let mut public_start = view_out::PublicStart {
        root: &views,
        header: &built.header,
        key,
        initial: initial.frozen(),
        // A normal world's stream keeps its own source, the world as built and the log from its own cursor; only a
        // fork's starts from the fork's checkpoint.
        record: if checkpoint.is_some() { base_record } else { 0 },
        checkpoint,
        text: cfg_text,
        names: Some(Arc::clone(&built.public_names)),
        clock_seed: stream_mapping.map(|s| s.mapping),
        history: Some(&disk),
    };
    public_start
        .earlier_legacy_checkpoint(&dir.join("checkpoints"))
        .map_err(refusal)?;
    // The source is chosen; the public stream opens on its own thread below, from these parts.
    let view_out::PublicStart {
        key,
        initial: stream_initial,
        record: stream_record,
        checkpoint: stream_checkpoint,
        text: stream_text,
        names: stream_names,
        clock_seed: stream_clock,
        ..
    } = public_start;
    stamp("before replay");
    #[cfg(debug_assertions)]
    test_part_barrier(&mut cfg);
    #[cfg(debug_assertions)]
    test_landing_held(&mut cfg);
    #[cfg(debug_assertions)]
    test_judging_held(&mut cfg);
    #[cfg(debug_assertions)]
    test_check_fails(&mut cfg);
    #[cfg(debug_assertions)]
    test_seat_delay(&mut cfg);
    #[cfg(feature = "log-stall")]
    let store = crate::log_stall::Stalling::new(store);
    let world = answers::start(initial.frozen(), rules, store, cfg).map_err(refusal)?;
    // #11928: a stop leaves the world's state in the log's last part.
    {
        let events = world.events.clone();
        crate::stopped::on_stop(move |_| {
            let (done, said) = std::sync::mpsc::channel();
            if events.send(answers::Event::Ending(done)).is_ok() {
                let _ = said.recv_timeout(std::time::Duration::from_millis(500));
            }
        });
    }
    // On a served test's clock the first tick runs now, as a world on the machine's clock runs it at once: the public
    // stream's first flush, which "listening" waits for, is its records (#6999).
    if test_clock {
        // After a restart that is the one after the last it stood at: tick 0 is past, and nothing would run.
        let run = |tick| {
            let (done, ran) = std::sync::mpsc::channel();
            let _ = world.events.send(answers::Event::RunTo { tick, done });
            ran.recv()
        };
        if let Ok(stands) = run(0)
            && world.beat.read().0 < 0
        {
            let _ = run(stands.tick + 1);
        }
    }
    stamp("replay");
    println!(
        "restart: checkpoint {:?}, {} records read, {} applied",
        world.restart.checkpoint, world.restart.read, world.restart.applied
    );
    // The log's compactor (#3837): the bytes every reader has passed go back to the disk.
    let stream_floor = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let (shipped, archive_floor) = off_floors.map_or((None, None), |(m, a)| (Some(m), a));
    // #5487: the sleep watch reads how far shipping has come.
    let ship_mark = shipped.clone();
    watch_disk(dir.clone(), shipped.is_some());
    crate::compactor::spawn(
        log_path.clone(),
        world.durable.clone(),
        crate::compactor::Floors {
            checkpoints: dir.join("checkpoints"),
            stream: Arc::clone(&stream_floor),
            shipped,
            archive: archive_floor,
        },
        compact_after,
    );
    let mut door = world.door();
    let counted = Arc::new(std::sync::atomic::AtomicU64::new(0));
    if test_clock {
        door.counted = Some(Arc::clone(&counted));
    }
    // The directory's word on the Souls (W11b): its file read now, before any intent is served, and again on a change.
    let told = arg(args, "--directory")
        .map(PathBuf::from)
        .unwrap_or_else(|| worldd::directory::beside(&dir.join("tokens")));
    let (answers, answered) = std::sync::mpsc::channel::<Vec<u8>>();
    sim::threads::at_start("directory-answers", move || {
        for frame in answered {
            eprintln!(
                "worldd: the directory's intent answered: {}",
                worldd::directory::show(&frame)
            );
        }
    })?;
    worldd::directory::watch(told, world.events.clone(), answers);
    // A served test's clock stops between its runs by design: no watchdog reads it as stalled (#6999).
    if !test_clock {
        crate::watchdog::watch(
            world.beat.clone(),
            world.clock_end.clone(),
            world.real,
            crate::watchdog::LIMIT_MS,
            (dir.clone(), build_id(), work),
        )?;
    }
    let views_dir = views.clone();
    // "Listening" means the world takes connections: its engine has started and its clock runs. A connection needs
    // nothing of the public stream, so no start waits for it (#8398): its first flush, synced files on a disk that
    // may stall for seconds each, finishes on its own thread. Until then `health.json`'s `stream` says `recovering`,
    // and a fresh world has no pointer yet (views/world.json), as a restart rebuilding a long history already did.
    measures::STREAM.recovering();
    let stream_header = built.header.clone();
    let stream_history = disk.clone();
    // What a closed container holds stays out of the public stream too (#3948).
    let stream_closed = closed_kinds.clone();
    let stream_hides = closed_kinds.digest();
    let (stream_tx, stream_rx) = channel::<(u64, Vec<u8>)>();
    // At most [`STREAM_WINDOW`] of records wait in that channel; past it they stay in the log for the stream to read.
    let stream_hand = Handover::gauged(STREAM_WINDOW, &measures::STREAM_QUEUE);
    let stream_handed = Arc::clone(&stream_hand);
    let archive_handed = off.as_ref().map(|o| Arc::clone(&o.handover));
    let mut stream_log = LogReader {
        path: disk.path.clone(),
        at: disk.tail,
    };
    // O2 (0.133 S3b): the sleep watch asks the public stream to say the world is still until its next due change.
    let (sleep_tx, sleep_rx) = channel::<crate::sleep::Ask>();
    // #5487: the public stream's backup, once started, which the sleep watch waits on before an alarm.
    let backup_drain: Arc<std::sync::Mutex<Option<view_out::BackupDrain>>> = Arc::default();
    let backup_set = Arc::clone(&backup_drain);
    // Shipping/archive delivery remains independent of a stopped public observer.
    std::thread::Builder::new()
        .name("synced".into())
        .spawn(move || {
            let mut hand = |s: answers::Synced| {
                if let Some(o) = &mut off {
                    o.take(s.record, &s.bytes, s.input);
                }
                stream_handed.hand(&stream_tx, s.record, s.record, s.bytes);
            };
            loop {
                // #6893: read before the channel is emptied, so every record sent before the answers thread said so
                // is handed first; then the stream is told the world got there.
                let to = synced_to.load(std::sync::atomic::Ordering::Acquire);
                match synced.recv_timeout(std::time::Duration::from_millis(10)) {
                    Ok(s) => hand(s),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                }
                while let Ok(s) = synced.try_recv() {
                    hand(s);
                }
                if to != i64::MIN {
                    // The first tick is on the disk, and with it what the note said (#9464).
                    if let Some(dir) = noted.take() {
                        worldd::stalled::remove(&dir);
                    }
                    stream_handed.handed_to(to);
                    if let Some(archive) = &archive_handed {
                        archive.handed_to(to);
                    }
                }
            }
        })
        .map_err(|e| e.to_string())?;
    // The public stream recovers its history on its own thread, as it already follows the world there: on a restarted
    // full-Eden fork that replay takes seconds, and the world serves meanwhile; records wait in `stream_rx` (#3746),
    // and past its window in the log.
    // The world's clock, not the machine's: a step of the machine's clock, or one a restart carried (O10), never makes
    // the stream cut a stretch early or hold one late.
    let world_clock = world.real;
    std::thread::Builder::new()
        .name("public-stream".into())
        .spawn(move || {
            view_out::io::count_here();
            let result = (|| -> Result<(), Refusal> {
                let spool = view_out::backup_beside(&views_dir);
                // #9486: whether the last try's refusal was of the chain (the open), not of the log read after it.
                let of_chain = std::cell::Cell::new(true);
                // #12077: the spool of the writer before, once one served: its backup and clean-up go on.
                let running = std::cell::RefCell::new(None::<view_out::BackupSpool>);
                let recover = |stream_history: &OnDisk| -> Result<_, Refusal> {
                    of_chain.set(true);
                    // #9486: a stream set aside and not yet begun starts from the engine's checkpoint.
                    let pending = view_out::Anew::read(&spool)
                        .is_some_and(|a| a.state == view_out::ANEW_PENDING);
                    let (initial, record, checkpoint) = match &stream_anew_from {
                        Some((at, record)) if pending => (at.frozen(), *record, None),
                        _ => (
                            stream_initial.frozen(),
                            stream_record,
                            stream_checkpoint.clone(),
                        ),
                    };
                    let start = view_out::PublicStart {
                        root: &views_dir,
                        header: &stream_header,
                        key,
                        initial,
                        record,
                        checkpoint,
                        text: stream_text.clone(),
                        names: stream_names.clone(),
                        clock_seed: stream_clock,
                        history: Some(stream_history),
                    };
                    let spooled = running.borrow().clone().unwrap_or_else(|| {
                        view_out::BackupSpool::new(
                            view_out::backup_beside(&views_dir),
                            backup_identity.clone(),
                        )
                    });
                    // Its recovery reads are the world's start: patient (#1960). Its recovery chain is written to the
                    // spool beside `views/` and backed up to the store behind the stream (R15).
                    let mut writer = patiently(|| {
                        view_out::PublicWriter::open_on(
                            start,
                            &stream_store,
                            stream_closed.clone(),
                            Some(spooled),
                        )
                    })?;
                    of_chain.set(false);
                    // Both the pointer and placement bootstrap resolve the existing strict public history export.
                    let history = "history/";
                    let pointer = format!(
                        "{{\"stream\":\"views/{}/\",\"history\":\"{history}\"}}\n",
                        stream::dir(&stream_header, &key)
                    );
                    view_out::write_whole(&views_dir.join("world.json"), pointer.as_bytes())?;
                    // Physical cursor includes input records; public effect versions are independently validated by
                    // the observer.
                    writer.bridge_to(stream_history.first)?;
                    stream_history.each_from(writer.source_cursor(), &mut |record, bytes| {
                        if record >= writer.source_cursor() {
                            writer.push(record, bytes)?;
                        }
                        Ok(true)
                    })?;
                    writer.flush()?;
                    // #9486: the log as this start found it is read: a stream begun anew begins past here.
                    writer.caught_up();
                    Ok(writer)
                };
                // R12: a refused recovery (the store out of reach or refusing, as a read past its cap did on 23 Nov)
                // never ends the world, which systemd would only start again into the same refusal. It stays up,
                // degraded: no public pointer, so no viewers; `health.json` names the fault; tried again with back-off
                // until the store answers. Records wait in `stream_rx` meanwhile, and past its window in the log.
                measures::STREAM.recovering();
                // #9486: a stream begun anew, now or before, is said in `health.json` while its record is kept.
                if let Some(a) = view_out::Anew::read(&spool) {
                    measures::STREAM_ANEW.set_json(a.json(&spool));
                }
                let mut tries = 0u64;
                // The last refusal, and whether this start has already set a stream aside or been told not to.
                let (mut last, mut anew) = (None::<String>, false);
                // ... and a stop (SIGTERM, SIGINT) gives it up to 8 s to hold the spool's head first, inside the
                // unit's 10 s stop timeout; best effort.
                // A stopping world cuts nothing new: the stream thread is asked to stop cutting first, the part writer
                // finishes what was cut, and the drain backs up what is spooled.
                let stopping = Arc::new((
                    std::sync::atomic::AtomicBool::new(false),
                    std::sync::atomic::AtomicBool::new(false),
                ));
                // Stopping: nothing more is cut or published; the process ends from the stop.
                let stand = || -> ! {
                    loop {
                        stopping.1.store(true, std::sync::atomic::Ordering::Release);
                        std::thread::park();
                    }
                };
                // The wait before a try, answering each ask to sleep meanwhile: a degraded stream writes no sleeping
                // pointer, so the world stays awake.
                let wait_out = |wait: u64, fault: &str| {
                    for _ in 0..wait / 100 {
                        if stopping.0.load(std::sync::atomic::Ordering::Acquire) {
                            stand();
                        }
                        if let Ok((_, answer)) =
                            sleep_rx.recv_timeout(std::time::Duration::from_millis(100))
                        {
                            let _ = answer.send(Err(format!("stream-degraded: {fault}")));
                        }
                    }
                };
                // #12077: when the stream was refused after it had served (steady ms), until it is back.
                let mut away = None::<u64>;
                let mut stores = Some((backup_store, cleanup_store));
                // Whether what the stream ends with is its last word: the world hands it nothing more.
                let over = std::cell::Cell::new(false);
                loop {
                    // What the log holds now: at the first opening, what this start found there.
                    let stream_history = match running.borrow().is_some() {
                        false => stream_history.clone(),
                        true => OnDisk {
                            first: sim::log::compact::read_cut(&stream_history.path)
                                .ok()
                                .flatten()
                                .map_or(stream_history.first, |c| c.at.record),
                            end: stream_hand.end().max(stream_history.end),
                            at: stream_log.at,
                            ..stream_history.clone()
                        },
                    };
                    let mut writer = loop {
                        match recover(&stream_history) {
                            Ok(w) => break w,
                            Err(e) => {
                                // #9486: a chain the build cannot continue, refused twice running with the same words (no
                                // later try reads it, and a restart finds it again), is set aside whole and the stream
                                // begins anew from the log: the world is not left without viewers for ever. Once a start.
                                let unread = of_chain.get() && view_out::cannot_continue(&e);
                                let fault = refusal(e);
                                if unread && !anew && last.as_deref() == Some(fault.as_str()) {
                                    anew = true;
                                    let pointer = views_dir
                                        .join(stream::dir(&stream_header, &key))
                                        .join(stream::POINTER);
                                    match view_out::set_aside(
                                        &spool,
                                        &pointer,
                                        &stream_header,
                                        &stream_store,
                                        &fault,
                                        &stream_hides,
                                        answers::now() / 1000,
                                    ) {
                                        Ok(a) => {
                                            measures::STREAM_ANEW.set_json(a.json(&spool));
                                            eprintln!(
                                                "worldd: the public stream is set aside and begins anew (time {}): {fault}; the refused chain is kept whole in {}",
                                                a.n,
                                                a.aside(&spool).file_name().unwrap_or_default().to_string_lossy()
                                            );
                                            continue;
                                        }
                                        Err(kept) => eprintln!(
                                            "worldd: the public stream is not set aside: {}",
                                            refusal(kept)
                                        ),
                                    }
                                }
                                last = Some(fault.clone());
                                tries += 1;
                                let wait = stream_wait(tries);
                                // Degraded before the pointer goes: the main thread's check of it reads both.
                                measures::STREAM.degraded(&fault, tries, wait);
                                // One that served keeps its pointer: what is published stays whole, and the page says that
                                // it waits for the world.
                                if away.is_none() {
                                    let _ = std::fs::remove_file(views_dir.join("world.json"));
                                }
                                eprintln!(
                                    "worldd: the public stream is degraded, {}: {fault}; try {tries} refused, the next in {wait} ms",
                                    match away {
                                        None => "no viewers",
                                        Some(_) => "its viewers see the world stand still",
                                    }
                                );
                                wait_out(wait, &fault);
                            }
                        }
                    };
                    // An ask made during the last try is as old as that try, its asker likely gone: answered no, never
                    // taken for a sleep the world would not make (the stream would stop with it).
                    while let Ok((_, answer)) = sleep_rx.try_recv() {
                        let _ = answer.send(Err("stream-recovering: asked before it served".to_owned()));
                    }
                    // #6893: until the world says how far it handed (`taken_to`, once the catch-up queued meanwhile is
                    // taken), an idle stays within what the recovered stream holds.
                    writer.reached_restored();
                    // #12077: every record from the first no published part holds is read from the log, those in the channel
                    // too, which is emptied (none is sent while any is left).
                    let reopened = running.borrow().is_some();
                    if reopened {
                        let from = writer.source_cursor();
                        stream_log.at = stream_log.at.filter(|a| a.record <= from);
                        if stream_hand.again_from(from, from) {
                            while stream_rx.try_recv().is_ok() {}
                        }
                    }
                    measures::STREAM.serving();
                    let served = measures::steady_us() / 1000;
                    if let Some(a) = view_out::Anew::read(&spool) {
                        measures::STREAM_ANEW.set_json(a.json(&spool));
                    }
                    if let Some(from) = away.take() {
                        eprintln!(
                            "worldd: the public stream is back after {:.1} s: it goes on from record {}, the first none of its parts held",
                            served.saturating_sub(from) as f64 / 1000.0,
                            writer.source_cursor()
                        );
                    } else if tries > 0 {
                        eprintln!("worldd: the public stream recovered after {tries} refused tries");
                    }
                    // R15: from here the store is the backup's: a stall or refusal delays only it, never a part.
                    if let Some((backup_store, cleanup_store)) = stores.take() {
                        measures::BACKUP.backup(&view_out::BackupState::Current);
                        writer.back_up(
                            backup_store,
                            cleanup_store,
                            Box::new(|state| measures::BACKUP.backup(&state)),
                        )?;
                        *backup_set.lock().unwrap_or_else(|p| p.into_inner()) = writer.drainer();
                    }
                    *running.borrow_mut() = writer.spool();
                    // From here each part's files are written, synced and named on a thread beside this one, in the order
                    // cut, while this one cuts the next (2 Dec: at 1,000 agents this thread was busy 98 % of its time, most
                    // of it waiting on those syncs, and viewers fell minutes behind). Its queue: `stream_files`.
                    writer.write_beside()?;
                    if !reopened {
                        worldd::stream_pause::watch(); // #11186: says when nothing is written though something waits
                    }
                    if !reopened && let Some(d) = writer.drainer() {
                        let stopping = Arc::clone(&stopping);
                        crate::stopped::on_stop(move |_| {
                            use std::sync::atomic::Ordering;
                            stopping.0.store(true, Ordering::Release);
                            let parked = std::time::Instant::now() + std::time::Duration::from_secs(1);
                            while !stopping.1.load(Ordering::Acquire) && std::time::Instant::now() < parked {
                                std::thread::sleep(std::time::Duration::from_millis(5));
                            }
                            let held = d.drain(std::time::Duration::from_secs(8));
                            eprintln!(
                                "worldd: the public stream's backup {} before the stop",
                                if held { "is current" } else { "is still behind" }
                            );
                        });
                    }
                    let published = |w: &view_out::PublicWriter<_>| {
                        stream_floor.store(w.durable_cursor(), std::sync::atomic::Ordering::Relaxed);
                        if let Some(at) = w.shown_wall_ms() {
                            measures::STREAM_SHOWN_WALL_MS.store(at, std::sync::atomic::Ordering::Relaxed);
                        }
                    };
                    published(&writer);
                    if !reopened {
                        stamp("public stream");
                    }
                    // Whether the last batch read from the log left more there: the next is read at once.
                    let mut reading = false;
                    let ended = (|| -> Result<(), Refusal> {
                        loop {
                            // Stopping (SIGTERM, SIGINT): nothing more is cut or published; the process ends from the stop.
                            if stopping.0.load(std::sync::atomic::Ordering::Acquire) {
                                // What was cut is written first, so the drain backs it up (best effort: the stop waits 1 s).
                                let _ = writer.wait_written();
                                stand();
                            }
                            let wait = std::time::Duration::from_millis(if reading { 0 } else { 20 });
                            match stream_rx.recv_timeout(wait) {
                                Ok((record, bytes)) => {
                                    stream_hand.took(bytes.len());
                                    if record >= writer.source_cursor() {
                                        writer.push(record, &bytes)?;
                                    }
                                    // What is already waiting first: a writer behind would cut a part a record (#3799).
                                    while let Ok((record, bytes)) = stream_rx.try_recv() {
                                        stream_hand.took(bytes.len());
                                        if record >= writer.source_cursor() {
                                            writer.push(record, &bytes)?;
                                        }
                                    }
                                }
                                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                                    over.set(true);
                                    // What was left in the log first; what it has is flushed whether or not that read.
                                    let left = (|| -> Result<(), Refusal> {
                                        while stream_from_log(&stream_hand, &mut stream_log, &mut |record, bytes| {
                                            if record >= writer.source_cursor() {
                                                writer.push(record, bytes)?;
                                            }
                                            Ok(())
                                        })? {}
                                        Ok(())
                                    })();
                                    writer.flush()?;
                                    writer.wait_written()?;
                                    return left;
                                }
                                // The channel is empty: what was sent before records were left in the log is taken, so
                                // those come next, a batch at a time (#2803).
                                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                                    reading = stream_from_log(&stream_hand, &mut stream_log, &mut |record, bytes| {
                                        if record >= writer.source_cursor() {
                                            writer.push(record, bytes)?;
                                        }
                                        Ok(())
                                    })?;
                                }
                            }
                            // Going to sleep (S4w, #2731): what is waiting first, then the pointer still until `due`; once
                            // written, the world exits and this thread with it. Refused (`stream-sleep`): it stays awake.
                            if let Ok((due, answer)) = sleep_rx.try_recv() {
                                // Each record handed is in the channel or left in the log: the channel is emptied, a batch of
                                // the log is read, and so on until neither holds one.
                                loop {
                                    while let Ok((record, bytes)) = stream_rx.try_recv() {
                                        stream_hand.took(bytes.len());
                                        if record >= writer.source_cursor() {
                                            writer.push(record, &bytes)?;
                                        }
                                    }
                                    if !stream_from_log(&stream_hand, &mut stream_log, &mut |record, bytes| {
                                        if record >= writer.source_cursor() {
                                            writer.push(record, bytes)?;
                                        }
                                        Ok(())
                                    })? {
                                        break;
                                    }
                                }
                                let slept = writer.sleep(world_clock.now_us(), due).map_err(refusal);
                                let done = slept.is_ok();
                                // R15: before the world exits to sleep, its backup is given a little time to hold the spool's
                                // head, so a move finds the store current; best effort, and well inside the sleep watch's own
                                // wait for this answer (`sleep.rs` STREAM_WITHIN, 5 s).
                                if done && let Some(d) = writer.drainer() {
                                    d.drain(SLEEP_DRAIN);
                                }
                                // The sleep is taken only when the watch hears it; one that gave up waiting stays awake, and so
                                // does the stream: its next idle writes the pointer without the sleep.
                                let heard = answer.send(slept).is_ok();
                                published(&writer);
                                if done && heard {
                                    return Ok(());
                                }
                            }
                            // #6893: how far the world got, once every record it handed is taken; idle stays within it.
                            if let Some(to) = stream_hand.taken_to() {
                                writer.reached(to);
                            }
                            writer.idle(world_clock.now_us())?;
                            published(&writer);
                            // #6808: the world list's `activities`, from this thread's copy every 10 s of world time.
                            if let Some(n) = writer.activities(world_clock.now_us()) {
                                measures::ACTIVITIES.set(Some(n));
                            }
                        }
                    })();
                    // #12077: refused after it served (a full disk's write, say): opened again from the disk, as a restart
                    // opens it, until it serves. The world never waits for it, and no restart is needed.
                    let e = match ended {
                        Err(e) if !over.get() => e,
                        last_word => return last_word,
                    };
                    let now = measures::steady_us() / 1000;
                    if now.saturating_sub(served) >= STREAM_SETTLED_MS {
                        tries = 0;
                    }
                    tries += 1;
                    let (fault, wait) = (refusal(e), stream_wait(tries));
                    measures::STREAM.degraded(&fault, tries, wait);
                    // Nothing counts the activities meanwhile: unknown, not the last count.
                    measures::ACTIVITIES.set(None);
                    eprintln!(
                        "worldd: the public stream stopped, the world goes on: {fault}; it is opened again in {wait} ms"
                    );
                    away = Some(now);
                    // Its chain is this build's own: it is never set aside here, only by a start that cannot read it.
                    (last, anew) = (None, true);
                    // Its part writer ends with it, before another writes the same files.
                    drop(writer);
                    wait_out(wait, &fault);
                }
            })();
            if let Err(e) = result {
                let fault = refusal(e);
                measures::STREAM.stopped(&fault);
                // Nothing counts the activities any more: unknown, not the last count.
                measures::ACTIVITIES.set(None);
                eprintln!("worldd: the public stream stopped, the world goes on: {fault}");
            }
        })
        .map_err(|e| e.to_string())?;
    // The clock runs: its first tick is done, after it reports the state this start resumes from (`worldd: started at
    // tick`). Without this a start could say listening before the clock had started.
    while world.beat.read().0 < 0 {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    // Whoever reads `health.json` once this world listens reads this run's: the run before's may say its stream serves,
    // with this one's still recovering (#8398). Written on its own thread since the engine started.
    // A disk that never answers does not keep the world from its people: it listens then, and says so.
    if let Some(m) = &world.measures
        && !m.health_begun(HEALTH_WITHIN)
    {
        eprintln!(
            "worldd: health.json is late: not written within {} ms; listening all the same, and until it is written it \
             may hold the run before's words",
            HEALTH_WITHIN.as_millis()
        );
    }
    let _ = std::fs::remove_file(&socket);
    let listener = UnixListener::bind(&socket).map_err(io(&socket))?;
    if test_clock {
        test_clock_listen(
            &socket.with_extension("clock"),
            world.events.clone(),
            counted,
        )?;
    }
    stamp("listening");
    println!("listening {}", socket.display());
    LISTENED.store(true, std::sync::atomic::Ordering::Release);
    crate::ready();
    give_back_start_up_memory();
    // A backlog of ticks that waited for the disk gives its memory back once answered (`answers::GiveBack`).
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    let _ = answers::TRIM.set(|| {
        // SAFETY: malloc_trim takes glibc's own arena locks and only returns free pages; it reads no Rust state.
        unsafe { libc::malloc_trim(0) };
    });
    // O2 (0.133 S3b): asleep when still and nothing is due for a minute (`sleep.rs`).
    if let Some(alarms) = arg(args, "--sleep") {
        let name = arg(args, "--world-name").cloned().unwrap_or_else(|| {
            dir.file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
        });
        crate::sleep::watch(
            name,
            PathBuf::from(alarms),
            Arc::clone(&world.quiet),
            world.durable.clone(),
            world.real,
            sleep_tx,
            STARTED.get().map_or(0, |t| {
                i64::try_from(t.elapsed().as_micros()).unwrap_or(i64::MAX)
            }),
            ship_mark,
            backup_drain,
        );
    }
    for stream in listener.incoming().flatten() {
        let door = door.clone();
        sim::threads::for_one("gateway", move || answers::serve(door, stream));
    }
    Ok(())
}

/// #8305: a debug build's slow edit checker, as the part barrier below is a debug build's: each seating's check (a
/// raise's or a set-in's end) returns `$WORLDD_TEST_SEAT_DELAY_MS` of real time later, so a test can show a world that
/// ticks faster than its checker answers. Unset (or beside the part barrier, which has the one hook), nothing is
/// installed; a release build has no such code.
#[cfg(debug_assertions)]
fn test_seat_delay(cfg: &mut Config) {
    if std::env::var_os("WORLDD_TEST_PART_BARRIER").is_some() {
        return;
    }
    let Some(ms) = std::env::var("WORLDD_TEST_SEAT_DELAY_MS")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
    else {
        return;
    };
    cfg.test_part_checked(move |ready, _| {
        if ready.step == worldd::assembly::Step::Seated {
            std::thread::sleep(std::time::Duration::from_millis(ms));
        }
    });
}

/// #9493: a debug build's held judgments of where a load may land: none of a landing comes back while the file
/// `$WORLDD_TEST_LANDING_HELD` is there, and none asked before a load goes down while it holds a word. So a test decides
/// when the world knows. Unset, nothing is installed; a release build has no such code.
#[cfg(debug_assertions)]
fn test_landing_held(cfg: &mut Config) {
    use worldd::assembly::Step;
    let Some(held) = std::env::var_os("WORLDD_TEST_LANDING_HELD").map(PathBuf::from) else {
        return;
    };
    cfg.test_part_checked(move |ready, _| {
        let waits = || match (ready.step, std::fs::read(&held)) {
            (Step::GenericLanding, Ok(_)) => true,
            (Step::Probe, Ok(word)) => !word.is_empty(),
            _ => false,
        };
        while waits() {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    });
}

/// #12300: a debug build's held judging: no place classes judged again after an edit come back while the file
/// `$WORLDD_TEST_JUDGING_HELD` is there, or, where it holds a number, before that many milliseconds. Unset, nothing is
/// installed; a release build has no such code.
#[cfg(debug_assertions)]
fn test_judging_held(cfg: &mut Config) {
    let Some(held) = std::env::var_os("WORLDD_TEST_JUDGING_HELD").map(PathBuf::from) else {
        return;
    };
    cfg.test_places_judged(move || {
        let began = std::time::Instant::now();
        while let Ok(most) = std::fs::read_to_string(&held) {
            if most
                .parse()
                .is_ok_and(|ms| began.elapsed() >= std::time::Duration::from_millis(ms))
            {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    });
}

/// #10427: a debug build's checks that fail: each job of the edit checker whose name begins with a line of the file
/// `$WORLDD_TEST_CHECK_FAILS`, while it is there. Unset, nothing is installed; a release build has no such code.
#[cfg(debug_assertions)]
fn test_check_fails(cfg: &mut Config) {
    let Some(file) = std::env::var_os("WORLDD_TEST_CHECK_FAILS").map(PathBuf::from) else {
        return;
    };
    cfg.test_check_begins(move |job| {
        let names = std::fs::read_to_string(&file).unwrap_or_default();
        let fails = names.lines().any(|n| !n.is_empty() && job.starts_with(n));
        assert!(!fails, "{job} fails, as the test asks");
    });
}

/// A debug build's deliberate crash cut, as the clock-step and shipping-panic test injections are.
/// The isolated test parent writes the exact [activity, intent, actor] request, observes successful
/// native preparation, then kills this process. There is deliberately no timeout that commits it.
#[cfg(debug_assertions)]
fn test_part_barrier(cfg: &mut Config) {
    let Some(dir) = std::env::var_os("WORLDD_TEST_PART_BARRIER").map(PathBuf::from) else {
        return;
    };
    cfg.test_part_checked(move |ready, maps_prepared| {
        if ready.step != worldd::assembly::Step::GenericLanding || !maps_prepared {
            return;
        }
        let Some((intent, actor)) = ready.by else {
            return;
        };
        let expected = Value::Array(vec![
            ready.activity.to_value(),
            intent.to_value(),
            actor.to_value(),
        ]);
        let bytes = loop {
            match std::fs::read(dir.join("request")) {
                Ok(bytes) => break bytes,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                Err(e) => panic!("part barrier request: {e}"),
            }
        };
        if decode(&bytes).expect("part barrier request encoding").value != expected {
            return;
        }
        let acknowledgment = encode(&Value::Map(BTreeMap::from([
            (
                1,
                Value::Text(Name::new("GenericLanding").expect("fixed test step")),
            ),
            (2, expected),
            (3, Value::Uint(1)), // successful PreparedMaps, before Event::Part
        ])))
        .expect("part barrier ack encoding");
        let mut ack = std::fs::File::create(dir.join("prepared.tmp")).expect("part barrier ack");
        ack.write_all(&acknowledgment)
            .expect("part barrier ack bytes");
        ack.sync_all().expect("part barrier ack durable");
        std::fs::rename(dir.join("prepared.tmp"), dir.join("prepared"))
            .expect("part barrier ack published");
        loop {
            std::thread::park();
        }
    });
}

/// How long a served test's clock waits for the intents a run names before it runs without them (#6999).
const TEST_CLOCK_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// #6999: a served test's clock, on its own socket beside the gateway's (only with `WORLDD_TEST_CLOCK=1`). Each request
/// is 16 bytes, big-endian: the tick to run to (`i64`) and how many intents the world must have been handed first
/// (`u64`, every intent the test sent, so none lands a tick late). The world runs every tick up to it, in lockstep,
/// then answers: the tick it stands at (`i64`), the state hash there (32 bytes), the intents it has been handed (`u64`),
/// and each answer frame sent since the last request (`u32` count, then each as a `u32` length and its bytes). The
/// test's waits are these runs, so a run of the test repeats tick for tick. An intent the gateway answers itself (a
/// refusal of its own) or holds back never reaches the world: the world waits [`TEST_CLOCK_WAIT`] for it, says so and
/// runs on.
fn test_clock_listen(
    path: &Path,
    events: std::sync::mpsc::Sender<answers::Event>,
    counted: Arc<std::sync::atomic::AtomicU64>,
) -> Result<(), String> {
    use std::io::Read as _;
    let _ = std::fs::remove_file(path);
    let listener = UnixListener::bind(path).map_err(io(path))?;
    sim::threads::at_start("test-clock", move || {
        for mut stream in listener.incoming().flatten() {
            loop {
                let mut ask = [0u8; 16];
                if stream.read_exact(&mut ask).is_err() {
                    break;
                }
                let tick = i64::from_be_bytes(ask[..8].try_into().unwrap_or([0; 8]));
                let after = u64::from_be_bytes(ask[8..].try_into().unwrap_or([0; 8]));
                // An intent the gateway answers itself or holds back never reaches the world: after `WAIT` the run
                // goes on, said here, and the reply's count lets the test take it as the new start.
                let asked = std::time::Instant::now();
                while counted.load(std::sync::atomic::Ordering::Acquire) < after {
                    if asked.elapsed() > TEST_CLOCK_WAIT {
                        eprintln!(
                            "test clock: {} of {after} intents reached the world in {} s; the run goes on",
                            counted.load(std::sync::atomic::Ordering::Acquire),
                            TEST_CLOCK_WAIT.as_secs()
                        );
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                let (done, ran) = std::sync::mpsc::channel();
                if events.send(answers::Event::RunTo { tick, done }).is_err() {
                    return;
                }
                let Ok(ran) = ran.recv() else { return };
                let mut out = ran.tick.to_be_bytes().to_vec();
                out.extend(ran.state);
                out.extend(
                    counted
                        .load(std::sync::atomic::Ordering::Acquire)
                        .to_be_bytes(),
                );
                out.extend((ran.answered.len() as u32).to_be_bytes());
                for f in &ran.answered {
                    out.extend((f.len() as u32).to_be_bytes());
                    out.extend(f);
                }
                if stream.write_all(&out).is_err() {
                    break;
                }
            }
        }
    })?;
    Ok(())
}

#[cfg(test)]
fn stream_writer(
    views: &Path,
    header: &Header,
    key: &Key,
    initial: &replica::effects::State,
    restored: bool,
    real: i64,
    mapping: Option<StreamMapping>,
) -> Result<Writer, String> {
    let anchor = (real, (real / 1000) as u64);
    if restored {
        match mapping {
            Some(seed) => {
                Writer::resume_with_mapping(views, header, key, anchor, initial, seed.mapping)
            }
            None => Writer::resume(views, header, key, anchor, initial),
        }
        .map_err(refusal)
    } else {
        Writer::create(views, header, key, anchor).map_err(refusal)
    }
}

#[derive(Clone, Copy)]
struct StreamMapping {
    mapping: Mapping,
    record: u64,
    sequence: u64,
}

/// Called only after the existing live-copy replay has validated this whole canonical part.
fn first_stream_mapping(
    part: &replica::effects::Part,
    header: &Header,
    record: u64,
    real: i64,
) -> Option<StreamMapping> {
    for effect in &part.effects {
        if effect.envelope.node == header.zone
            && effect.envelope.audience == Audience::Everyone
            && let replica::effects::Body::Time(time) = &effect.body
        {
            for t in time {
                if let TimeEffect::Mapping(mapping) = t
                    && mapping.real_us <= real
                {
                    return Some(StreamMapping {
                        mapping: *mapping,
                        record,
                        sequence: effect.envelope.sequence,
                    });
                }
            }
        }
    }
    None
}

#[cfg(test)]
fn replay_stream(tier: &Tier, found: &sim::log::Recovered, base_record: u64) {
    for (k, bytes) in found.records.iter().enumerate() {
        let record = found.first + k as u64;
        if record >= base_record && !recorder::is_input(bytes) {
            tier.offer(record, bytes.clone());
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod conversation_tests;

/// K16: the world's own header and its reconciliation with this build ([`own_header`], [`adopt`]).
#[cfg(test)]
mod header_tests;

/// S10c: the edit checker's lazy body snapshot (S10) in lockstep, on a world with bodies: the checker waits for the
/// bodies at a job's tick however long the tick takes, so a run fed the same inputs writes the same log.
#[cfg(test)]
#[path = "serve/s10c_lockstep/tests.rs"]
mod s10c_lockstep;

#[cfg(test)]
mod arrival_tests;
