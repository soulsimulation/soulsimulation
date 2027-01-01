//! The world takes intents, commits them at the next tick and answers after that tick's sync (Engine v2 I4, #2687;
//! the durability contract, `v2/docs/durability.md`: an act is acknowledged once it is on the machine's disk).
//!
//! Three threads, so the clock never waits on a disk or a rule:
//!
//! - **The clock thread** ([`start`]) takes each intent as it arrives: a repeat gets its kept answer or
//!   `intent.stale-seq` (`sim::commit::acts`), an expired one ends `intent.expired`, and a fresh one gets an id
//!   minted from the world's lineage, a deadline on the due list and a place on the checkers' queue (I3). At each tick
//!   it commits the checks that came back (`sim::commit::commit`), ends the acts whose deadline has passed
//!   (`act.timed-out`), and writes one record: a T6 part of the tick's entries, whose field [`ANSWERED`] lists every
//!   intent answered in the tick with its answer. Every entry an intent causes names it as its cause, so its receipt
//!   is found by that index. The logged intent is the intent as received, which holds no free text (below).
//! - **The answers thread** ([`answer_loop`]) owns the log: it waits until the words the tick kept are on the disk
//!   (the clock queues them in K16's text store and never waits for its sync, #4134), appends the tick's record,
//!   waits until the record is on the disk, and only then sends that tick's answers. Answers leave in tick order, so a repeat answered from the
//!   kept table also waits for the sync of the tick that took it.
//! - **Checker threads** (`checkers`), as I3 left them.
//!
//! **A move** (a walk, a sit or a rise, I4b #3156) is taken the same way, but goes to the world's bodies
//! ([`crate::bodies`]) instead of the checkers. At the next tick it starts, or is refused by name, and writes an entry
//! ([`MOVE_STARTED`]); the bodies step to the tick's world time; when it ends it writes another ([`MOVE_ENDED`], with
//! how) and is answered: a receipt naming its entries when done, else a refusal naming how it ended
//! (`claim-taken`, `resource-held`, `out-of-reach`, ...). A gateway walk (C29) gets its planned route's time at its gait's
//! speed, plus a margin (never under the walking time) and crossings, from the tick its route is planned, with no total cap and never beyond the
//! intent's expiry. Its deadline is written as C20's entry and it receives C20's one progress answer in that tick
//! (W11, #4087); a form act whose list goes on to its next alternative gets one for each run it starts (#8276). A walk that makes no progress is the never-stuck ladder's (0.133 N1, `crate::unstick`): routed again,
//! still bodies stepped aside, a shoulder turn, then its order ended `goal-unreachable` at 15 s.
//! No move outlives its act: a walk still going at its act's deadline stops in that tick and ends `act.timed-out`; a
//! sit, a lie or a rise runs to its end (a seat is never left half taken) and is answered as it ended, `done` when the
//! body is seated (#9477); one not begun by then never begins; a walk a new move
//! replaces ends `claim-taken` in the tick the new move starts.
//!
//! **A restart** starts from the newest checkpoint that verifies, when the world takes them (K5, K18c #3176): its
//! tree, and its carry (each actor's last sequence and kept answers, the next intent id, every body's pose and seat,
//! the tick); the log is opened at the checkpoint's durable place (K4b) and only the records after it are replayed.
//! Without one it replays the whole log onto the world as built. Either way each record's entries are applied, the
//! receipts index and the kept answers are rebuilt from it, and new intent ids follow the last one minted. A repeat
//! after a restart gets the answer it had. An intent that was open at the kill was never answered: a tick's part lists
//! the acts taken since the last part that are still open ([`OPENED`]), and a restart keeps those its log never
//! answered. Sent again by the gateway, such an act is taken under the id it had (#8311), so what it did under that id
//! (a form's effect, kept by intent) is not done twice and it gets the answer it would have had. A body the log last
//! had in a seat is seated in it again, the seat held in the slots table (`crate::bodies`).
//!
//! **Free text** goes to K16's text store first and the log holds its reference only (`{21: id}`, T8 rule 6). Words
//! come in an intent as T8's `{23: words}` (CBOR text is names only, so words are bytes). Each is kept in K16's store
//! ([`Config::text`]) and replaced by its reference before the intent is logged or acted on (V1b, #3361,
//! [`crate::words`]): none of their bytes reach the log (`a5_` test). A `say`, a `whisper` or a `describe` writes its
//! entry at once and is answered with a receipt after its tick's sync.
//!
//! **Joins and leaves** (C3, #3367; K10's one path, `sim::life`), when [`Config::join`] is given: a Soul's first
//! intent asks its body's birth and waits for it. At the start of a coming tick (K10's budget a tick) the body is born
//! by its entry: a `souls:body` node on the ground at a standing place, linked `souls:body-of` to its Soul, and the
//! controller's. A first intent of verb [`JOIN`] carries the body's name and description as words (parameters 1 and
//! 2, kept as a describe's) and the node is created with their references ([`words::NAME`], [`words::DESCRIPTION`]);
//! the join is answered with the birth's entry. Any other first intent is taken once the body is born. [`LEAVE`]
//! retires the body by K10's path: its seat freed, its timers and run ended, its link ended and its node removed.
//! After a restart a Soul's body is found again by its `souls:body-of` link. What the body wore is kept at the leave,
//! and the Soul's next body is born wearing it ([`crate::worn`], #11034).
//!
//! **The directory's word** (W11b, #3511; [`crate::directory`]): [`Event::Directory`] hands the world the directory's
//! Souls file. At the next tick, after its births, each Soul it names that has a body here is brought in line with it
//! by an intent of its own: a retired Soul's [`LEAVE`], a Soul whose saved words differ from its body's a
//! [`DESCRIBE`]. They go the way any intent goes, under a key of their own ([`notice_key`]) so they never take a
//! sequence of the Soul's agent, and are answered on the event's reply. A retired Soul is never born again: its intent
//! is refused `soul-retired`. A Soul the file gives a look (#7561, paired with one) is born wearing it; a body already
//! born is never changed by it.
//!
//! **Sync by hash** (R5b, #3164): a frame with key 20 is R5's sync request (`replica::sync::wire`), not an intent.
//! The [`Door`] hands it to the sync thread (`crate::syncs`, C16 #3450), never to the clock thread: it answers from
//! its own sealed copy of the zone, which takes each tick's parts from the answers thread once they are on the disk,
//! so a client compares and descends over the place, which every actor is granted. An answer never shows a change
//! before the change is on the disk, never waits for a tick, and never delays one.
//!
//! **The world's tick** (K18, #3160). One loop per zone, run by K7's ticker at the clock's rate (one tick each
//! [`Config::tick`]; world time starts as real time in µs from the Unix epoch, rate one, and [`Config::rate`] may
//! apply another at a start, published on the zone root). Each tick, in the trunk's order
//! (T1: everything reads the state as of the tick's start, and what a tick writes is seen from the next):
//!
//! 0. the intents that arrived since the last tick are taken (the recorder's inputs, K12);
//! 1. due timers: acts whose deadline passed end `act.timed-out` (K9's due list); at a start's first tick, the
//!    mapping it applies, as its time effect and the zone root's fields (E7b, #3516); the world node's light, day and
//!    weather timers due before the next tick fire at their due times and write their entries (E6, #3369; a first
//!    start writes [`Config::sky`] when the node holds no settings); loose things' ends due fire likewise (F10b,
//!    [`crate::loose`]); a move's phase timers fire;
//! 2. skills step through the host, each one unit in K11's wrapper (K13a, T9b/T9c; a panic ends that skill only);
//! 3. the controller steps the bodies (B1), moves and seats included (B2, B3); each utterance a step started is
//!    written with its hearers (`sim::speech::heard`, B11, #3369); each body's motion is written on its node, world-caused,
//!    at each hand-off and every 200 ms while it moves ([`crate::bodies::Bodies::motion`], #3799);
//! 4. committed acts: the checks that came back are committed (I3, I4), then the checked edits (G1b, `sim::edit`;
//!    each counts as outstanding, so lockstep waits for it as for an act), and new moves start (I4b); what they made
//!    loose gets its end, and what they made kept loses it (F10b, [`crate::loose`]);
//! 5. the tick's input record, then its part, go to the log (K4, K12): the part carries the answers ([`ANSWERED`]),
//!    the bodies that moved ([`BODIES`]), the tick ([`TICK`]) and, once a second, the zone's state hash after it
//!    ([`STATE`], [`Config::state_every`]);
//! 6. the frozen copy is published (K8);
//! 7. the answers thread waits for the tick's words to be on the disk, appends and syncs the records, then hands the
//!    synced tick to the view tier (R3) and sends the answers;
//! 8. the auditor checks a slice of the tree (K11), at most [`AUDIT_TIME`] of it; its faults are queued for the
//!    auditor's own printer thread, which writes them to stderr (#3422): a blocked stderr never holds the clock on an
//!    audit line, and a line the queue ([`AUDIT_LINES`]) has no room for is dropped, counted and said, never waited
//!    for. Passes, cut slices and lines are in `health.json`'s `audit`.
//!
//! A checkpoint is taken by K5's rule (amount of log), between ticks: sealed at the start of the tick it falls due,
//! and handed to its writer at the first tick's start that finds the log on the disk up to its record (#5739), so it
//! never holds a change the log lacks and the clock never waits for the log. A tree holding changes no checkpoint
//! has (a first start from the log, or the log after the newest checkpoint) is checkpointed in [`start`], before the
//! clock and its watchdog start, so each later checkpoint and each tick's state hash hash only what changed (K20).
//! **Lockstep** ([`Config::lockstep`]) runs the same loop on a clock the caller moves ([`Event::RunTo`]) and waits for
//! every check, and for the checkers' copy to stand at the live version, before a tick, so a run fed the same inputs
//! at the same ticks writes the same log: how K12's replay is checked on the real loop. Within a tick, which copy a
//! check reads follows from the tick alone (#8822): a first check reads the copy out as the tick began, pinned to it
//! as it is sent; a re-check, and every job the edit checker is given, waits for the tick's own copy to be out.
//! Timing could still choose in one place: a tick's copy stalled `PUBLISHED_WAIT` (60 s) or more is waited for no
//! longer, and what was held for it reads the newest there is.
//!
//! **Measures** (O4, #2694, `crate::measures`): each act carries its stamps from the socket to its answer, each
//! tick times the loop's own phases above ([`measures::PHASES`]), and every queue its oldest item; the answers thread
//! adds the block to each answer frame as it leaves, after the tick's records are on the disk, so the logged answer
//! never holds it. `health.json` is written by its own thread. [`Config::measures`] off takes no stamps and adds no
//! block. Intents enter through a [`Door`], which stamps them as they are read.
//!
//! **Off the clock** (K18b, #3175). The clock runs no rule check, no route search and no reach check: the checkers
//! run the rules (I3), and the bodies' planner thread (`sim::planner`) writes the spot tables, plans a walk's legs,
//! finds each walker's line and measures each reach, from the bodies as a tick left them, for the next tick; the way
//! thread sweeps a lift's way to its destination and searches one that turns its load (0.135 R2,
//! [`engine::WayAsk`]), the lift answered when it comes back or refused `carry-way-late` at its deadline. A
//! lockstep tick waits for the planner's answers to the last one as it waits for every check, so a run fed the same
//! inputs repeats; a free-running one waits at most a tenth of a tick for each batch and reads a late one at a later
//! tick, so the clock never stops for the planner.
//!
//! Not here (K18's known limits): a walk or a sit in progress at a kill is not resumed (its intent is taken again
//! when sent again); one zone a process; a check off the clock that a free-running tick does not find back is not
//! one of the recorder's inputs, so a lockstep replay, which waits for every check, commits its act at an earlier tick
//! than the free run did, and commits an edit the free run refused `act.timed-out` for its late check. Neither the
//! tick a check was taken back at nor the bodies it read are recorded: what a replay promises, and where that ends,
//! is the "Replay" section of `docs/architecture/engine-contract.md` (the tests named `i8670_known_limit_` show both).
// worldd's real clock (`Real`): the one place the process reads time.
#![allow(clippy::disallowed_methods)]

mod carry_record;
mod check_jobs;
mod check_times;
mod checker;
mod clock_arrival;
mod clock_bodies;
mod clock_crews;
mod clock_edits;
mod clock_forms;
mod clock_leaves;
mod clock_orders;
mod clock_setdowns;
mod clock_tells;
mod clock_tick;
mod clock_world;
mod config;
mod edit_queue;
mod owed_map;
pub(crate) mod several;
mod start;
mod support_facts;

pub use carry_record::*;
use check_times::say_checked;
pub(crate) use checker::*;
pub use config::*;
pub use edit_queue::*;
pub use start::*;

use crate::acts::{self, Acts};
use crate::bodies::{self, Ask, Asked, Bodies, Cut, HeldFrom, HeldOff, Placed};
use crate::buildsafe;
use crate::checkers::{self, Act, Candidate, Rules, SpotAct};
use crate::directory::Directory;
use crate::engine::{self, Engine, tilt};
use crate::loose::Ends;
use crate::measures::{self, AUDIT, Measures, Stamps};
use crate::syncs::{self, ToSync};
use crate::views::Tier;
use crate::words;
use crate::worn;
use replica::apply::Replica;
use replica::bodies::Family;
use replica::edit::{self, Edit, Refused};
use replica::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Event as Named, Part, Refusal, Rest,
    TimerRec, Told, TransferRec,
};
use replica::encode::{Name, Value, decode, encode};
use replica::ids::{Hash, Id, Minter, Purpose, Scope, Version};
use replica::intents::{Answer, BULK_MOST, INTENT_MOST, Intent, Kind, NextStep, Target};
use replica::kinds::sizes::{Build, Size};
use replica::pose::Pose;
use replica::pose::{Frame, Quat, Support, Vec3};
use replica::select::Answer as Answered;
use replica::select::Spot;
use replica::select::wire::SPOT;
use replica::selector::{FREE_SLOT, Selector};
use replica::sky::{self, Sky};
use replica::sync::Records;
use replica::time::{Line, Mapping, Micros, Tempo, TickRate, TimeEffect, Timeline};
use replica::views::Redactions;
use replica::world_model::Audience;
use sim::audit::{Auditor, Counted, Tally, Unchanged};
use sim::checkpoint::{self, Blobs, Checkpoints};
use sim::clock::{Clock as Pace, Heartbeat, Ticker};
use sim::commit::acts::{Deadlines, Receipts, Seen, Sequences, expired};
use sim::commit::spot::{self, Spot as Bound};
use sim::commit::{Checks, Outcome, mark_clock_thread};
use sim::daylight::{self, Daylight, Write as Fire};
use sim::edit::Planned;
use sim::edit::safety::{Known, Who};
use sim::frozen::Publisher;
use sim::life::{Birth, Life, Ring, Standing};
use sim::log::{Durable, Log, Storage};
use sim::recorder::{self, Input};
use sim::speech;
use sim::text::Store;
use sim::timers::{DueList, Timer};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs::File;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

type R<T> = Result<T, Refusal>;

/// The entries of `samples` (#3799), numbered from `first`: per body, its leave and its arrive at its new parent when
/// its frame changed (the transfer named from the leave's own number, which a zone gives once), then its sample.
/// Envelopes use this tick's publication time; each Motion retains its actual, possibly earlier, sample time.
fn motion_effects(
    header: &replica::effects::Header,
    first: u64,
    published_at: Micros,
    samples: &[bodies::Sample],
) -> Vec<Effect> {
    let h = replica::ids::sha256(
        format!(
            "souls/worldd/motion/{}",
            replica::world_model::show(header.zone)
        )
        .as_bytes(),
    );
    let mut scope = [0u8; 16];
    scope.copy_from_slice(&h[..16]);
    let entry = |node: Id, s: &bodies::Sample, body: Body| Effect {
        envelope: Envelope {
            sequence: 0,
            at: published_at,
            cause: Cause::World,
            actor: Actor::World,
            audience: s.audience,
            node,
        },
        body,
        events: None,
        rest: Rest::new(),
    };
    let mut out = Vec::new();
    for s in samples {
        let node = s.handoff.node;
        if let Some(pose) = s.to
            && let Some(transfer) = Id::new(Scope(scope), first + out.len() as u64)
        {
            out.push(entry(
                node,
                s,
                Body::Transfer(TransferRec::Leave {
                    transfer,
                    node,
                    lineage: header.lineage,
                    zone: header.zone,
                    pose,
                }),
            ));
            out.push(entry(
                pose.frame.node,
                s,
                Body::Transfer(TransferRec::Arrive {
                    transfer,
                    carried: Vec::new(),
                }),
            ));
        }
        // A sample at rest (a stop, a seat taken, a still body set somewhere new) leaves the node still where it is: the
        // same frame and pose again as a reparent, so the tree holds it as a still node's place (its record's pose, R5)
        // and not as a motion that never ends.
        let mut changes = vec![ChangeRec {
            change: Change::Motion(s.handoff),
            rest: Rest::new(),
        }];
        if s.handoff.linear == Vec3::ZERO {
            changes.push(ChangeRec {
                change: Change::Reparent {
                    node,
                    from: s.handoff.pose.frame,
                    pose: s.handoff.pose,
                },
                rest: Rest::new(),
            });
        }
        out.push(entry(node, s, Body::Changes(changes)));
    }
    out
}

/// The events of a form run's start and its end (`sim::forms`): field 1 the run, 2 its body, and on the end 3 the
/// ending's name.
const RUN_STARTED: &str = "souls:form-started";
const RUN_ENDED: &str = "souls:form-ended";

/// An intent's entries the world refused as `refusal`, split (0.133 F1b): the ends of runs that started in an earlier
/// part, and the rest. A run that starts in `group` is written nowhere, so its end stays with the rest. A carved end
/// that ended `done` names the refusal instead; one with no unlink (its run's own effect removed its thing, and that
/// removal is refused too) unlinks the reservation its body still holds on `tree`.
fn refused_ends(
    group: Vec<Effect>,
    refusal: &str,
    tree: &replica::tree::Tree,
) -> (Vec<Effect>, Vec<Effect>) {
    let run_of = |e: &Effect, event: &str| {
        e.events
            .iter()
            .flatten()
            .find(|v| v.name.as_str() == event)
            .and_then(|v| v.fields.get(&1).cloned())
    };
    let started: Vec<Value> = group
        .iter()
        .filter_map(|e| run_of(e, RUN_STARTED))
        .collect();
    let how = match refusal.contains(':') {
        true => refusal.to_owned(),
        false => format!("souls:{refusal}"),
    };
    let (mut ends, rest): (Vec<Effect>, Vec<Effect>) = group
        .into_iter()
        .partition(|e| run_of(e, RUN_ENDED).is_some_and(|r| !started.contains(&r)));
    for e in &mut ends {
        let unlinked = e
            .changes()
            .iter()
            .any(|c| matches!(c.change, Change::Unlink { .. }));
        let (Body::Changes(changes), Some(events)) = (&mut e.body, e.events.as_mut()) else {
            continue;
        };
        let Some(v) = events.iter_mut().find(|v| v.name.as_str() == RUN_ENDED) else {
            continue;
        };
        if v.fields.get(&3) == Some(&Value::Bytes(b"souls:done".to_vec())) {
            v.fields.insert(3, Value::Bytes(how.as_bytes().to_vec()));
        }
        let body = v
            .fields
            .get(&2)
            .and_then(|b| replica::effects::read_id(b).ok());
        // A body runs one form at a time, so it holds at most one reservation: the one its run's start wrote. The
        // thing owns the link, so the end is written at the thing, as an end that unlinks always is.
        let held = body.and_then(|body| {
            tree.links_at(body).iter().find_map(|l| {
                let (ty, at, ..) = tree.link(l.link)?;
                (sim::forms::uses(ty.as_str()) && at[0] == body).then_some((l.link, at[1]))
            })
        });
        if !unlinked && let Some((link, thing)) = held {
            v.changes.push(changes.len() as u64);
            changes.push(ChangeRec {
                change: Change::Unlink { link },
                rest: Rest::new(),
            });
            e.envelope.node = thing;
        }
    }
    (ends, rest)
}

/// Whether `e` is a form run's end.
fn ends_run(e: &Effect) -> bool {
    e.events
        .iter()
        .flatten()
        .any(|v| v.name.as_str() == RUN_ENDED)
}

fn recs_of(changes: Vec<Change>) -> Vec<ChangeRec> {
    changes
        .into_iter()
        .map(|change| ChangeRec {
            change,
            rest: Rest::new(),
        })
        .collect()
}

/// Makes the world's bodies on the thread that steps them (a skill is not sent between threads), each standing where
/// the log last had it (`Placed`, empty on a first start; [`Bodies::add_body_at`]).
pub type MakeBodies = Box<dyn FnOnce(&Placed) -> R<Bodies> + Send>;
pub type MakeBuiltBodies =
    Box<dyn FnOnce(&Placed, &BTreeMap<Id, replica::kinds::sizes::Build>) -> R<Bodies> + Send>;

/// Where an answer frame goes: the connection the intent came on.
pub type Reply = Sender<Vec<u8>>;

/// The field of a tick's part that lists the intents answered in it: `[{1: actor, 2: sequence, 3: intent id, 4:
/// answer frame, 5: intent}]`, 3 left out for an intent refused before it got an id, 5 for one whose intent holds
/// words.
pub const ANSWERED: u64 = 3;
/// The field of a tick's part that lists the bodies standing on a surface whose pose changed in the tick: `[[body,
/// pose], ...]` (K18): what a restart stands them at.
pub const BODIES: u64 = 4;
/// The field of a tick's part holding its tick number (K18): where a restart's ticker resumes.
pub const TICK: u64 = 5;
/// The field of a tick's part holding the zone's state hash after the tick (K18): [`state_hash`]. Not every part holds
/// it ([`Config::state_every`]); a reader takes the newest that does.
pub const STATE: u64 = 6;
/// The field of a tick's part listing accepted set-downs and explicit placements (#5911, #8290): `[[intent id, actor key, actor,
/// sequence], ...]`. A terminal row in [`ANSWERED`] retires one; a restart answers those left `act.interrupted`.
const PENDING_SETDOWNS: u64 = 7;
/// The field of a tick's part listing the acts taken since the last part and still open (#8311): `[[intent id, actor
/// key, sequence, expiry, digest], ...]`. Written only in a part written for its own sake, so it adds no record; anything an act
/// does is logged in a part, which lists the act first. A row in [`ANSWERED`] with its key and sequence retires one.
/// An act a restart finds still open was never answered: sent again, it is taken under the id it had ([`Reopened`]).
const OPENED: u64 = 8;
/// The field of a tick's part saying who was asked to step out of whose room in it, who set off out of one and who is
/// done ([`crate::unstick::asks_changed`]): those asked look over the following ticks, and a restart takes up the rest.
const ASKS: u64 = 9;
/// While anybody is asked or on their way the log says so again within this, µs: a look each tick, a step of a
/// metre or two. Asks older than this at the log's end are of a build that knew the field before one that did not.
const ASKS_OLD: Micros = 5_000_000;

pub enum Event {
    /// An intent's bytes as they came off the gateway's socket: taken at the start of the next tick.
    Arrival {
        bytes: Vec<u8>,
        reply: Reply,
        /// Its stamps so far and its key in the arrivals queue (default when measures are off): see [`Door`].
        stamps: Stamps,
        key: u64,
    },
    /// An intent taken at the start of tick `tick` (lockstep: a script or a replay of the recorder's inputs).
    ArrivalAt {
        tick: i64,
        bytes: Vec<u8>,
        reply: Reply,
    },
    /// Lockstep: run every tick up to and including `tick`, then report the zone's state on `done`, once every tick
    /// run is on the disk and in the sync copy, as a receipt is (so a sync asked after it sees the run's changes).
    RunTo {
        tick: i64,
        done: Sender<Ran>,
    },
    Checked(Box<(Act, Checks)>),
    /// An edit checked off the clock thread on a frozen copy (G1b): to commit at the next tick with the Souls' bodies
    /// read from that copy (G1c), or its refusal.
    Edited(Box<EditBack>),
    Worn(Box<(WearRequest, R<sim::mover::Body>)>),
    /// A set-down checked off the clock thread by the edit checker's thread (E4's caller, #3604), with the walkers'
    /// maps prepared from its part when it changes what walkers go round, or its refusal.
    SetDown(Box<(Id, Result<SetDownChecked, Told>)>),
    /// A form's things made where its body stands, placed off the clock by the edit checker's thread (#6520), or its
    /// refusal: handed to the forms at the next tick (`Acts::made`).
    Made(Box<(acts::MakeKey, R<crate::setdown::CheckedMakes>)>),
    /// A form run's held entries (#7820) with the walkers' maps prepared from them off the clock (none when the world
    /// has no map to prepare from yet), or why not.
    Held(Box<(Id, R<Option<buildsafe::PreparedMaps>>)>),
    /// #10418: several set-downs and pick-ups with the one map they share, and what came of the others with them.
    Several(Box<several::Several>),
    /// A crew's take or seating with the walkers' maps prepared from its part (0.135 A2), or its refusal.
    Part(Box<PartChecked>),
    /// #9369: the walkers' map of a load let go without one, or why there is none yet.
    Owed(Box<owed_map::Back>),
    /// A lift's way that turns its load, searched off the clock by the way thread (0.135 R2), or its refusal.
    Way(Box<(engine::WayAsk, engine::Way)>),
    /// A crew's way with its part, searched there too (#6034), or its refusal.
    CrewWay(Box<(engine::CrewAsk, engine::CrewWay)>),
    /// A driven thing's way searched, or that there is none (#4932).
    DriveWay(Box<(engine::driven::DriveAsk, sim::courses::driven::Found)>),
    /// The way thread ended, however it ended: the ways it held never come back (0.135 R2).
    WaysGone,
    /// The edit checker's thread ended, however it ended: the jobs it held never come back (#8788).
    EditsGone,
    /// An undo or a redo checked off the clock thread (G4 served, #3694), or its refusal.
    Undone(Box<(Id, Result<crate::undo::Checked, Refused>)>),
    /// #7688: judging the place classes again after an edit failed on the checker's thread: counted as a fault.
    PlaceClassesFailed(String),
    /// #7681: the things an edit's place classes judged again changed for: whether no class can now take any place of
    /// each. The clock makes their no-reach listing again from it (`Acts::places_again`), judging nothing itself.
    /// One for each job sent, empty when nothing changed, so lockstep can wait for it (#8788).
    PlacesNoneTake(Vec<(Id, bool)>),
    /// The directory's Souls file as it now reads, and where the answers to the intents it causes go (W11b).
    Directory(Box<(Directory, Reply)>),
    /// What came of the acts a creator had tried (#11555), or why nothing did.
    Tried(Box<R<Value>>),
    /// A gateway connection that is told each Soul's wind-down word (#3784): now, all of them, then each change.
    States(Reply),
    /// #5378: a gateway connection's word of whose clients are connected ([`crate::away::PRESENCE`]): the connection,
    /// each Soul and whether it is here, and whether the word is whole.
    Presence(u64, Vec<(Id, bool)>, bool),
    /// #5378: a gateway connection that told presence ended.
    PresenceEnded(u64),
    /// #5378: a recorded presence word (`sim::recorder::Input::Presence`) taken at this tick, as a replay feeds the
    /// recorder's inputs back.
    InputAt {
        tick: i64,
        input: Input,
    },
    /// Holds the clock thread for this long: the stuck-thread run (O4 A4).
    Stall(Duration),
    /// Holds the clock thread from when it says so on `held` until `release` is sent to or dropped: a stuck thread for
    /// exactly as long as a test needs one, whatever the machine's speed (O4 A4, #7594).
    Hold {
        held: Sender<()>,
        release: Receiver<()>,
    },
    /// #11928: the process is about to end: the log's last part gets the world's state ([`STATE`]), and so does every
    /// part after it. Answered once that is on the disk.
    Ending(Sender<Ran>),
    Stop,
}

/// Where intents enter the world: stamps each as it is read, when measures are on (O4).
#[derive(Clone)]
pub struct Door {
    pub events: Sender<Event>,
    pub measures: Option<Arc<Measures>>,
    syncs: Sender<ToSync>,
    /// The gateway's connections: an ended one's answers go to the next ([`crate::handover`]).
    pub handover: Arc<crate::handover::Handover>,
    /// A served test's clock (#6999): the intents handed to the clock thread so far, counted once each is queued.
    pub counted: Option<Arc<std::sync::atomic::AtomicU64>>,
}

impl Door {
    /// Hands an intent's bytes to the clock thread, and a sync request's to the sync thread (C16); false once the
    /// world has stopped.
    pub fn arrive(&self, bytes: Vec<u8>, reply: Reply) -> bool {
        if let Some(ask) = syncs::ask_of(&bytes) {
            return self.syncs.send(ToSync::Ask(ask, reply)).is_ok();
        }
        let (stamps, key) = self
            .measures
            .as_ref()
            .map_or((Stamps::default(), 0), |m| m.arrive());
        let sent = self
            .events
            .send(Event::Arrival {
                bytes,
                reply,
                stamps,
                key,
            })
            .is_ok();
        if let Some(n) = &self.counted {
            n.fetch_add(1, std::sync::atomic::Ordering::Release);
        }
        sent
    }
}

/// Tells the sync thread the gateway's word of whose clients are here, for what it holds for each Soul.
fn present(syncs: &Sender<ToSync>, word: Option<&Input>) {
    if let Some(word) = word {
        let _ = syncs.send(ToSync::Presence(word.clone()));
    }
}

/// The most the auditor's slice takes of a tick (K21, #3422): it stops there and carries on next tick.
pub const AUDIT_TIME: Duration = Duration::from_millis(2);
/// The fault lines the auditor's printer queues (#3422): a line the queue has no room for is dropped and counted.
pub const AUDIT_LINES: usize = 1024;

/// How long a lockstep tick waits for the checkers' copy to stand at the live version: only a bound on a publisher
/// that refused a part; a loaded machine catches up well within it.
const PUBLISHED_WAIT: Duration = Duration::from_secs(60);
/// How long the edit checker waits for an edit before it builds its town again, when an edit has committed since.
const EDIT_IDLE: Duration = Duration::from_millis(100);

/// Where a lockstep run stands after [`Event::RunTo`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ran {
    pub tick: i64,
    pub state: [u8; 32],
    /// Faults the auditor named so far, and units ended by a panic.
    pub faults: u64,
    pub panicked: u64,
    /// The bodies in a seat: (body, the seat's thing), in body order.
    pub seated: Vec<(Id, Id)>,
    /// Route searches the bodies' planner ran, off the clock (K18b).
    pub searched: u64,
    /// What the engine keeps for lifts' ways (0.135 R2): lifts waiting for one, and ways back not yet read.
    pub ways_kept: (usize, usize),
    /// Nothing in hand, so the world may sleep (`Clock::still`, O2).
    pub still: bool,
    /// When the next of what things, their activities and their runs do by themselves is due (`Clock::next_due` without
    /// the sky's, the bodies' and the leaves'), none when nothing is (#11555).
    pub due: Option<Micros>,
    /// Lockstep: every answer frame the answers thread sent since the last report, in the order sent (#6999: a
    /// served test's clock reads which intents its ticks answered).
    pub answered: Vec<Vec<u8>>,
}

/// How a start found the world (K18c, #3176): from the newest checkpoint and the log after it, or the whole log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Restart {
    /// The log record the checkpoint holds up to, when one was restored.
    pub checkpoint: Option<u64>,
    /// Log records read back (the input records included) and the parts of them applied to the tree.
    pub read: u64,
    pub applied: u64,
    /// #5911: pending set-down rows the restart could not trust, each set aside by name (`setdown-answer`) while the
    /// world starts: a local fault is contained, never a world that cannot start.
    pub set_aside: Vec<String>,
}

/// #5911: a pending set-down row a restart cannot trust is named and set aside; the world starts.
fn set_aside(restart: &mut Restart, r: R<()>) {
    if let Err(e) = r {
        eprintln!("worldd: {}: {}; that row is set aside", e.name, e.detail);
        restart.set_aside.push(e.detail);
    }
}

/// Each row of a pending set-down list, read alone: a bad row is set aside, the others kept.
fn read_each_setdown(restart: &mut Restart, value: &Value) -> Vec<SetDownAnswer> {
    let Value::Array(rows) = value else {
        set_aside(
            restart,
            Err(setdown_answer_error("pending identities are not a list")),
        );
        return Vec::new();
    };
    rows.iter()
        .filter_map(|row| match SetDownAnswer::read(row) {
            Ok(c) => Some(c),
            Err(e) => {
                set_aside(restart, Err(e));
                None
            }
        })
        .collect()
}

/// Entries by their plain kind name, as a start reads them.
pub type Entries = Vec<(String, replica::rules::json::Value)>;

/// #10197: a world made before its tiles were kept in blocks is turned in this start's first tick
/// ([`Clock::put_blocks`]), or back, and a checkpoint in the new form is taken at once.
pub struct TilesTurn {
    /// Into blocks, else into one piece.
    pub blocks: bool,
    /// Its entry is in the log already, by a start that ended before a checkpoint was known to hold it: only the
    /// checkpoint is taken.
    pub written: bool,
    /// Told what comes of it: [`Turned::Written`] and then [`Turned::OnDisk`], or [`Turned::Refused`].
    pub told: Sender<Turned>,
    /// A test's end of the process at a named point; nothing in a release.
    pub point: fn(&str) -> Result<(), String>,
}

/// What the clock says of a [`TilesTurn`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Turned {
    /// The entry is in this record of the log.
    Written(u64),
    /// A checkpoint that holds the world so is on the disk.
    OnDisk,
    /// The entry was refused, and nothing was written.
    Refused(String),
}

/// Whether the world is still and when its next change is due (O2, #2731; 0.133 S3b): the clock writes it after
/// each run of ticks, and `worldd serve`'s sleep watch reads it (`supervisor::sleep::may_sleep`).
#[derive(Debug)]
pub struct Quiet {
    state: std::sync::atomic::AtomicU8,
    /// The earliest due time over the world's due lists (world time, µs), `i64::MAX` for none.
    next: std::sync::atomic::AtomicI64,
    /// Log records written: what must be durable before the world sleeps.
    records: std::sync::atomic::AtomicU64,
}

impl Default for Quiet {
    fn default() -> Quiet {
        Quiet {
            state: std::sync::atomic::AtomicU8::new(Self::UNPUBLISHED),
            next: std::sync::atomic::AtomicI64::new(i64::MAX),
            records: std::sync::atomic::AtomicU64::new(0),
        }
    }
}

impl Quiet {
    const UNPUBLISHED: u8 = 0;
    const BUSY: u8 = 1;
    const STILL: u8 = 2;

    fn set(&self, still: bool, next: Option<Micros>, records: u64) {
        use std::sync::atomic::Ordering::SeqCst;
        self.records.store(records, SeqCst);
        self.next.store(next.unwrap_or(i64::MAX), SeqCst);
        self.state
            .store(if still { Self::STILL } else { Self::BUSY }, SeqCst);
    }

    /// Still, next due time and log records written, once the clock has published a reading.
    /// The first state is published last, after both of the other fields.
    pub fn sample(&self) -> Option<(bool, Option<Micros>, u64)> {
        use std::sync::atomic::Ordering::SeqCst;
        let state = self.state.load(SeqCst);
        if state == Self::UNPUBLISHED {
            return None;
        }
        let next = self.next.load(SeqCst);
        Some((
            state == Self::STILL,
            (next != i64::MAX).then_some(next),
            self.records.load(SeqCst),
        ))
    }

    /// For callers that treat an unknown world as busy until it reports.
    pub fn read(&self) -> (bool, Option<Micros>, u64) {
        self.sample().unwrap_or((false, None, 0))
    }
}

/// The running world: send it [`Event`]s; [`World::stop`] ends it once the answers already due are sent.
pub struct World {
    pub events: Sender<Event>,
    /// Where sync requests go (C16): the sync thread, not the clock.
    syncs: Sender<ToSync>,
    /// The tick and real time the last tick ended (K7): a watchdog reads it.
    pub beat: Arc<Heartbeat>,
    /// The view tier, when [`Config::views`]: subscribe to it.
    pub tier: Option<Arc<Tier>>,
    pub measures: Option<Arc<Measures>>,
    /// How this start found the world (K18c).
    pub restart: Restart,
    /// The log's durable mark: a tier of the caller's own waits on it (C1).
    pub durable: Durable,
    /// Whether the clock thread has ended by a panic: a watchdog reads it.
    pub clock_end: crate::clock_end::ClockEnd,
    /// Still and next due, for sleep (O2).
    pub quiet: Arc<Quiet>,
    /// The world's real clock (K7's: the machine's wall clock read once, carried on by the steady clock), carried
    /// ahead of the machine's by the step a restart found (`clock.stepped`, O10): what every thread beside the clock
    /// thread reads as real time (the watchdog, the public stream, the sleep watch), so none sees another time.
    pub real: Real,
    handover: Arc<crate::handover::Handover>,
    clock: Option<JoinHandle<()>>,
}

impl World {
    /// Where intents enter: [`serve`] reads the gateway's socket into it.
    pub fn door(&self) -> Door {
        Door {
            events: self.events.clone(),
            measures: self.measures.clone(),
            syncs: self.syncs.clone(),
            handover: self.handover.clone(),
            counted: None,
        }
    }

    pub fn stop(mut self) {
        let _ = self.events.send(Event::Stop);
        if let Some(c) = self.clock.take() {
            let _ = c.join();
        }
    }
}

/// The machine's clock, in µs from the Unix epoch.
pub fn now() -> Micros {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_micros()).unwrap_or(i64::MAX))
        .saturating_add(test_step())
}

/// O10 (#2806): a test's step of the machine's clock, µs, read from the file `$WORLDD_TEST_CLOCK_STEP` names at each
/// reading, so a test steps it while the world runs or before it starts (`tests/host_faults.rs`); a debug build's
/// only.
fn test_step() -> Micros {
    #[cfg(debug_assertions)]
    if let Some(f) = std::env::var_os("WORLDD_TEST_CLOCK_STEP") {
        return std::fs::read_to_string(f)
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0);
    }
    0
}

/// A carrier's follow order in its crew (`souls:follow`, by intent), the front's walk it was made for, whether it
/// turns, its place from the front (`Keeps::place`), and that place on the plan where the follow ends (#8776: with a
/// turn, at the turn's end).
type CarryFollow = (Id, engine::Led, bool, [i64; 2], [i64; 2]);

/// #8776: a carrier whose follow ended short of its place (`souls:no-way`, or `souls:follow-lost-place` in a turn) or by
/// the rule it starts by (`souls:order-target-gone`, #3915), its crew's front (`front`) standing: it stands and holds.
/// `place`: the place that follow led to, from the front on the plan. `held`: a body has stood in its way there, or in
/// the load's, since.
/// Once none does it is given that place again, once; it waits again if that follow ends the same way.
struct CarryWait {
    front: Id,
    place: [i64; 2],
    held: bool,
}

/// One join can lead several walks. Reuse its Follow only on the same leg.
/// A turn finishes where the leader actually stopped, even short of the goal.
fn keep_leg(prior: engine::Led, next: engine::Led, turned: bool, going: bool) -> bool {
    prior == next && (!turned || going)
}

/// The wall clock read once, at start, carried on by the monotonic clock (K7): µs from the Unix epoch, never a step.
#[derive(Clone, Copy, Debug)]
pub struct Real {
    wall0: Micros,
    mono0: Instant,
}

impl Real {
    /// Reads the wall clock, once.
    pub fn start() -> Real {
        Real {
            wall0: now(),
            mono0: Instant::now(),
        }
    }

    /// This clock carried `by` µs ahead: a world's whose restart found the machine's clock behind it ([`World::real`]).
    pub fn ahead(self, by: Micros) -> Real {
        Real {
            wall0: self.wall0.saturating_add(by),
            ..self
        }
    }
}

impl Real {
    /// The world's real time now, µs from the Unix epoch.
    pub fn now_us(&self) -> Micros {
        self.wall0 + self.mono0.elapsed().as_micros() as Micros
    }
}

impl Pace for Real {
    fn now(&mut self) -> Micros {
        self.now_us()
    }

    fn sleep_until(&mut self, t: Micros) {
        let wait = t - self.now();
        if wait > 0 {
            std::thread::sleep(Duration::from_micros(wait as u64));
        }
    }
}

/// A clock carried `by` µs ahead of another (O10, #2806): a restart's, when the machine's clock is behind the last
/// logged tick (`clock.stepped`).
struct Ahead {
    pace: Box<dyn Pace + Send>,
    by: Micros,
}

impl Pace for Ahead {
    fn now(&mut self) -> Micros {
        self.pace.now().saturating_add(self.by)
    }

    fn sleep_until(&mut self, t: Micros) {
        self.pace.sleep_until(t.saturating_sub(self.by));
    }
}

/// Lockstep's clock: real time is what the caller last asked to run to; it never sleeps.
struct Stepped(Arc<Mutex<Micros>>);

impl Pace for Stepped {
    fn now(&mut self) -> Micros {
        *self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn sleep_until(&mut self, _: Micros) {}
}

/// The zone's state hash (K18; K20, #3395): `souls/fixture/1` over `[[[audience, state hash], ...], [[body, pose],
/// ...]]`: each audience's state hash as K5's seal gives it (`replica::tree::Tree::state_hashes`, the public one
/// first), worked out each tick from the nodes the tick changed, then the bodies the controller holds, since the tree
/// does not hold them yet.
pub fn state_hash(tree: &[(Audience, Hash)], bodies: &[(Id, Pose)]) -> [u8; 32] {
    let audience = |a: &Audience| match a {
        Audience::Everyone => Value::Map(BTreeMap::from([(1, Value::Uint(1))])),
        Audience::Of(id) => Value::Map(BTreeMap::from([(1, Value::Uint(2)), (2, id.to_value())])),
    };
    let v = Value::Array(vec![
        Value::Array(
            tree.iter()
                .map(|(a, h)| Value::Array(vec![audience(a), Value::Bytes(h.to_bytes())]))
                .collect(),
        ),
        Value::Array(
            bodies
                .iter()
                .map(|(id, p)| Value::Array(vec![id.to_value(), p.to_value()]))
                .collect(),
        ),
    ]);
    // The digest itself, past the multihash's two bytes.
    let h = Hash::of(Purpose::Fixture, &encode(&v).unwrap_or_default()).to_bytes();
    let mut out = [0; 32];
    out.copy_from_slice(&h[h.len() - 32..]);
    out
}

/// Each body's row of the state hash, `[id, pose]` encoded, with the pose it encodes: kept between ticks so a tick
/// encodes again only the bodies whose pose changed ([`state_hash_kept`]).
type PoseRows = BTreeMap<Id, (Pose, Vec<u8>)>;

/// [`state_hash`], the same bytes taken by SHA-256 piece by piece: the bodies' rows come from `kept`, and only a body
/// whose pose changed since is encoded again (with 1,000 Souls, most stand still in a tick). `kept` keeps no body
/// that is not in `bodies` once it is longer than it. Any row that will not encode gives [`state_hash`]'s answer.
pub fn state_hash_kept(
    tree: &[(Audience, Hash)],
    bodies: &[(Id, Pose)],
    kept: &mut PoseRows,
) -> [u8; 32] {
    let audience = |a: &Audience| match a {
        Audience::Everyone => Value::Map(BTreeMap::from([(1, Value::Uint(1))])),
        Audience::Of(id) => Value::Map(BTreeMap::from([(1, Value::Uint(2)), (2, id.to_value())])),
    };
    let listed = Value::Array(
        tree.iter()
            .map(|(a, h)| Value::Array(vec![audience(a), Value::Bytes(h.to_bytes())]))
            .collect(),
    );
    let Ok(listed) = encode(&listed) else {
        return state_hash(tree, bodies);
    };
    if kept.len() > bodies.len() {
        let here: std::collections::BTreeSet<Id> = bodies.iter().map(|(id, _)| *id).collect();
        kept.retain(|id, _| here.contains(id));
    }
    let mut sha = Hash::taking(Purpose::Fixture);
    sha.update(&replica::encode::head(4, 2));
    sha.update(&listed);
    sha.update(&replica::encode::head(
        4,
        u64::try_from(bodies.len()).unwrap_or(u64::MAX),
    ));
    for (id, p) in bodies {
        let row = match kept.get_mut(id) {
            Some(row) if row.0 == *p => row,
            _ => {
                let Ok(bytes) = encode(&Value::Array(vec![id.to_value(), p.to_value()])) else {
                    kept.remove(id);
                    return state_hash(tree, bodies);
                };
                kept.insert(*id, (*p, bytes));
                kept.get_mut(id).expect("just kept")
            }
        };
        sha.update(&row.1);
    }
    Hash::of_taken(sha).digest()
}

struct Open {
    /// #9373: the exact join that admitted this leave, until first dispatch in this tick.
    private_leave: Option<Box<(Id, Id)>>,
    actor: Actor,
    key: Vec<u8>,
    sequence: u64,
    body: Id,
    expiry: Micros,
    intent: Value,
    waiters: Vec<Reply>,
    stamps: Stamps,
    /// #8271: a creator's edit marked check only (`edit::wire::CHECK`): checked and judged as an edit is, answered
    /// as its commit would answer it, and nothing written: no part, no history, no input record and no log row.
    check: bool,
    /// #9568: a set-down's deadline, until its asker is told that the world has begun on it (once, [`progress`]).
    untold: Option<Micros>,
    /// #11967: a walk, a sit, a lie or a rise whose asker has heard nothing of it yet (one to a described spot, from
    /// the tick that binds the spot).
    unheard: bool,
}

/// How long an accepted leave of the world waits at most, in world time, for the load the Soul holds alone to come down
/// (#9493). Coming down and its judgment take a second or two; past this it leaves as it did before.
const LEAVE_WAITS_MOST: Micros = 30 * replica::time::MICROS_PER_SECOND;
// Over before a world still since that leave was asked could go to sleep.
const _: () = assert!(LEAVE_WAITS_MOST < supervisor::sleep::QUIET_US);

/// A Soul's accepted leave of the world, waiting for the load it holds alone to come down (#9493), until `until` at
/// most: that end is on its row among the open acts, so a restart, or a second ask, never moves it.
struct LeaveWaiting {
    soul: Id,
    id: Id,
    key: Vec<u8>,
    value: Value,
    intent: Intent,
    until: Micros,
    waiters: Vec<Reply>,
    stamps: Stamps,
    /// When it was last asked whether the load is down, and what the engine said of the load then
    /// ([`Engine::alone_holding`]): asked again once that changes, or after [`LEAVE_ASKED`].
    asked: (Micros, Option<(Id, bool, Option<Micros>)>),
}

/// How often a waiting leave asks where its load may land while nothing of the load has changed: people walk near.
const LEAVE_ASKED: Micros = replica::time::MICROS_PER_SECOND;

/// An answer to send once its tick is on the disk: to whom, its frame as logged, and its stamps (O4).
type Out = (Vec<Reply>, Vec<u8>, Stamps);

/// One tick's records (its input record, then its part) and the answers they release once they are on the disk, with
/// the tick's start and when its records were handed to the log (when measures are on).
struct Tick {
    inputs: Option<Vec<u8>>,
    record: Option<Vec<u8>>,
    /// Where the places bodies are held in are, for a tick whose record the view tier measures from bodies in (#9150),
    /// and who hears a sitter besides those near it (#12145).
    placed: Option<(Arc<crate::views::placed::PlacesAt>, crate::round::Round)>,
    replies: Vec<Out>,
    started: Option<u64>,
    handed: Option<u64>,
    /// The tick's parts as stored, handed to the sync thread once its records are on the disk (C16), which reads them
    /// back. A waiting tick holds their bytes only, never their decoded form (#5707).
    parts: Vec<Vec<u8>>,
    /// The text store's records queued by the end of the tick: on the disk before the tick's records go to the log
    /// (#4134), so the log never refers to words a crash would lose; 0 for none.
    words: u64,
    /// Answers sent as they are, with no block: a form act's progress (C20).
    bare: Vec<(Vec<Reply>, Vec<u8>)>,
    /// A lockstep run's report, sent after every tick before it is on the disk and in the sync copy.
    ran: Option<(Sender<Ran>, Ran)>,
    /// Its bytes while it waits for the disk (`log_waiting` in the measures): records, parts' stored bytes and answers.
    size: u64,
    /// #6893: what its tick has handed ([`handed_after`]: no later tick writes a record before it); none for a
    /// lockstep run's report.
    to: Option<Micros>,
}

/// The world's one creator, as its settings name it or as its directory record does now.
struct EditsOf {
    named: Option<Id>,
    record: Option<Arc<buildsafe::Creator>>,
}

impl EditsOf {
    /// Whether `actor` is the creator whose edits this world takes, as last read (up to 30 s old after a hand-over,
    /// [`buildsafe::Creator::known`]): the clock thread never waits for the store. `None` while no read was answered.
    /// So is an operator of the site, in a world the site's directory names the creator of: its gateway signs one in only
    /// while it has the role, and this is asked for what is read, never for an edit ([`buildsafe::Creator::admits`]).
    fn is(&self, actor: Actor) -> Option<bool> {
        let (Actor::Creator(a), Some(named)) = (actor, self.named) else {
            return Some(false);
        };
        if replica::operator::is(a) {
            return Some(self.record.is_some());
        }
        match &self.record {
            None => Some(a == named),
            Some(r) => r.known().map(|c| c == Some(a)),
        }
    }
}

struct Clock {
    #[cfg(test)]
    let_go: Arc<std::sync::atomic::AtomicUsize>,
    #[cfg(test)]
    steps_held: Arc<std::sync::atomic::AtomicUsize>,
    #[cfg(any(test, debug_assertions))]
    form_committed: Option<FormCommitHook>,
    replica: Replica,
    boot: Arc<replica::rules::json::Value>,
    /// The world's joined-part rule, read at start and at definition commits (B18, B20 #3356): every act, form and creator's edit
    /// is checked on it before it applies.
    structure: Arc<sim::structure::Structure>,
    /// Every kind's timed fields' defaults, read from its kinds at start (#6371): a creator's place sets each on the
    /// placed thing at the commit's tick.
    timed: Arc<sim::timed::Defaults>,
    publisher: Arc<Publisher>,
    acts: Sender<Act>,
    answers: Sender<Tick>,
    sequences: Sequences,
    receipts: Receipts,
    deadlines: Deadlines,
    open: BTreeMap<Id, Open>,
    in_flight: BTreeMap<(Vec<u8>, u64), Id>,
    next_intent: u64,
    /// #8271: the counter a check-only edit's ids come from, in place of `next_intent` while it is taken
    /// ([`Clock::arrival_as`]): from [`CHECK_IDS`] up, in this run only. A check is not an input, so a world fed back
    /// its log never sees one: had it taken the world's ids, the next edit's would differ on the replay.
    check_next: u64,
    /// While a check's arrival is taken, `next_intent` holds `check_next`'s counter and this is set.
    checking: bool,
    /// The thread that tries a creator's acts in a throwaway copy (#11555), and the question it is at.
    tries: Option<Sender<crate::tryout::Ask>>,
    trying: Option<Trying>,
    lineage: Scope,
    zone: Id,
    epoch: u64,
    deadline: Micros,
    arrivals: Option<File>,
    roots: Option<File>,
    /// Whether the world changed since the last seal (the roots file's and the checkpoints').
    unsealed: bool,
    /// Whether the edit checker keeps the served place classes, to be judged again after each god's edit (#7688).
    place_classes: bool,
    /// The nodes the roots file's seals hashed since the last checkpoint: the next checkpoint writes them too, as its
    /// own seal finds only what changed after them.
    fresh: Vec<(Hash, Vec<u8>)>,
    checked: Vec<(Act, Checks)>,
    replies: Vec<Out>,
    /// Progress answers (C20), by act: to whom, its actor and sequence, the µs it has left and, for a walk, the µs it
    /// is expected to take (#6621). Framed at the tick's end with the tick's last version and sent after the tick's
    /// sync and its answers, so no stream sees a version go back (W11, #4087); never kept or logged; one whose act ends
    /// in the same tick is dropped, as its answer says more.
    progress: Vec<Progress>,
    rows: Vec<Value>,
    effects: Vec<Effect>,
    parts: Vec<Arc<Part>>,
    /// How many of this tick's `parts` [`Clock::places_follow`] has read (#8385).
    places_followed: usize,
    /// Whether the places of the things carried as the world opened were taken back (#8726, [`Clock::places_follow`]).
    carried_read: bool,
    /// #8794: the things whose places an edit registered since [`Clock::places_follow`] last ran, for it to judge
    /// where somebody can stand to take them.
    places_edited: BTreeSet<Id>,
    /// #8871: the places still to be judged where somebody can stand at them, a bounded number of looks a tick
    /// ([`crate::edit_places::judge_ground`]).
    ground_due: crate::edit_places::GroundDue,
    /// #8933: the things an order taken at intake names, whose places are judged before it is answered
    /// ([`Clock::places_follow`]); those of the tick's forms and moves are read from what waits to start.
    ground_asked: BTreeSet<Id>,
    bodies: Option<Bodies>,
    /// Move intents taken since the last tick, committed at the next (I4b).
    moving: Vec<(Id, Asked)>,
    /// Gateway walks with route deadlines and the shared C21 stall watch (C29).
    walks: BTreeMap<Id, acts::Walk>,
    /// Each follow activity running (0.135 G2): its follower and the `souls:follow` order kept for it, by intent.
    follows: BTreeMap<Id, (Id, Id)>,
    /// Each carrier keeping its place from its crew's front (moving-group rule 3), by (carry, carrier): the
    /// `souls:follow` order kept for it, by intent, the front's walk it was made for, whether it turns, and the place
    /// from the front it keeps (`Keeps::place`).
    carry_follows: BTreeMap<(Id, Id), CarryFollow>,
    /// #8776: each carrier, by (carry, carrier), that waits for its place. The front's next walk gives it its place as
    /// any carrier's.
    carry_waits: BTreeMap<(Id, Id), CarryWait>,
    /// #3915, a test's planted word ([`Config::at_approach`]).
    #[cfg(test)]
    at_approach: bool,
    /// Each follower the world walks after a leader on another node (#7183).
    follow_walks: crate::follow_walks::Walks,
    /// Each walk taken since the last tick that names a carry's heading at its goal (its parameter 3, moving-group
    /// rule 3), by intent: read when it starts, if it leads a carry.
    headings: BTreeMap<Id, [i64; 2]>,
    /// Whether the open `souls:follow` orders beside a leader (0.135 R1) were checked against the holds after the
    /// world opened: one whose hold a restart ended is cancelled.
    besides_checked: bool,
    /// Until when each set-down past its deadline is waited for, its load on its way down (#9477, [`DOWN_LATE`]).
    down_late: BTreeMap<Id, Micros>,
    /// How far from its target the walk being ended stood, mm, for its end's field 7 ([`Clock::note_away`]).
    away_next: Option<u64>,
    /// The passage a walk's goal was moved off, or the thing that stands there, for the next note (fields 9 and 10,
    /// #5254, #11675).
    passage_next: Option<crate::bodies::MovedOff>,
    /// [`Clock::form_ended`]'s words for the next note (#5063: a move made from afar), field 8.
    words_next: Option<String>,
    /// The other body nearest a crowded walk's point, for the next note (field 11, A2-4).
    held_next: Option<Id>,
    /// #8122: the act that ended and its thing, for the next note (fields 12 and 13, [`Acts::tellable`]).
    act_next: Option<(String, Id)>,
    /// Where edits and set-downs go to be checked off the clock thread (G1b, #3604): with the world's edits, its
    /// wear or its engine; and whether it takes edits.
    edits: Option<EditQueue>,
    editing: bool,
    /// Set-downs checked since the last tick, committed (or refused) at the next (#3604).
    set_down: Vec<(Id, Result<SetDownChecked, Told>)>,
    /// #8926: each thing a Soul left on a seat that runs about its thing, with that thing and the seat's slot: it rides
    /// on with the seat and is put down where the seat's riders next get off ([`Clock::left_put`]). `None` until the
    /// tree is first read for them (a restart finds those still riding). The third: no place fitted at a stop, and it
    /// is not tried again before then (a try reads every footprint in the world).
    aboard: Option<BTreeMap<Id, (Id, u64, Micros)>>,
    /// Each set-down out at the checker, by intent, and how often it was planned again: its body and the things its
    /// words named at the intake (#8920, [`crate::setdown::Ask::named`]) are asked the hiding rule at its commit,
    /// whatever the checker answers.
    set_down_out: BTreeMap<Id, (crate::setdown::Ask, u32)>,
    /// Each open edit, undo and redo as it was asked ([`Again`]).
    asked_edits: BTreeMap<Id, Again>,
    /// [`SET_DOWN_AGAIN`], or what a test sets ([`Config::test_set_down_again`]).
    set_down_again: u32,
    /// Forms' things made where the body stands, placed since the last tick, handed to the forms at the next (#6520).
    made: Vec<(acts::MakeKey, R<crate::setdown::CheckedMakes>)>,
    /// #7820: form runs' entries that move a thing walkers go round, by intent, held until the walkers' maps are
    /// prepared from them off the clock ([`Clock::hold_solids`]).
    held: BTreeMap<Id, Held>,
    /// Those maps back since the last tick, committed (or refused) at the next ([`Clock::helds`]).
    held_back: Vec<(Id, R<Option<buildsafe::PreparedMaps>>)>,
    /// The set-downs and pick-ups whose one shared map is back ([`several`]).
    several: Option<several::Several>,
    /// #9369: the loads let go without the walkers' map, and their maps back since the last tick.
    owed: owed_map::Owing,
    owed_back: Vec<owed_map::Back>,
    /// The walkers' map as the last tick left it, and the tick it came in; and whether one is back that this tick did not
    /// write ([`Clock::ways_first`], #10418).
    last_map: Option<(Arc<sim::ground::Versions>, i64)>,
    maps_wait: bool,
    /// The forms' ways asked for on that map that are found before the next one is written.
    ways_first: Vec<acts::WayAsked>,
    /// #9493: Souls' accepted leaves of the world that wait for the load each holds alone to come down.
    leaves_waiting: Vec<LeaveWaiting>,
    /// Crews' takes and seatings with their maps, committed (or refused) at the next tick (0.135 A2).
    seated: Vec<PartChecked>,
    ground_writes: GroundWrites,
    /// The open part acts whose first write is being prepared (#9477): one whose act ends first is not written.
    begins: BTreeSet<Id>,
    /// The crews' lifts of one tick prepared and written together, as one part with one map (#7128): each such
    /// part's lifts, by the act of its first.
    together: BTreeMap<Id, Vec<crate::assembly::Ready>>,
    /// The crews whose lift is prepared alone next: its part written together with others was refused.
    alone: BTreeSet<Id>,
    /// The crews' steps whose last check failed (#10427): each is checked again ever less often.
    failed_steps: check_jobs::Failed,
    /// Where lifts' way searches go, off the clock (0.135 R2): the way thread, with the engine.
    ways: Option<Sender<engine::Search>>,
    /// Ways back since the last tick, in the order they were asked: their lifts run again at the next (0.135 R2).
    ways_back: Vec<(engine::WayAsk, engine::Way)>,
    /// The driven things' ways come back and not yet taken (#4932).
    drives_back: Vec<(engine::driven::DriveAsk, sim::courses::driven::Found)>,
    /// Ways sent to the way thread and not yet back: each is outstanding.
    ways_out: usize,
    /// The way thread ended (`Event::WaysGone`): the lifts still waiting are refused `carry-way-off` at the next tick.
    ways_gone: bool,
    /// Edits checked since the last tick, committed (or refused) at the next.
    edited: Vec<EditBack>,
    /// The creator's edit history (G4, #3694): each committed edit's before-values, for undo and redo.
    history: sim::edit::undo::History,
    /// The closed kinds of the world's entries (#8919: read once, at the start, from the rules the world starts with):
    /// what the creator is told of an edit kept for undo (#8862); the sync thread and the walks have the same.
    closed: Arc<crate::closed::Closed>,
    /// The closed containers of the world's tree, as its parts apply (#9226): what is hidden now is read from them.
    containers: crate::closed::Containers,
    /// The world's creator as the edit checker knows it: who may ask for the kept edits (#8862).
    creator: EditsOf,
    /// The build step each open edit is, when it is one.
    steps: BTreeMap<Id, sim::edit::undo::Step>,
    /// Undos and redos checked since the last tick, committed (or refused) at the next.
    undone: Vec<(Id, Result<crate::undo::Checked, Refused>)>,
    /// Where the edit checker reads the bodies the controller holds, handed off each tick (G1d).
    walkers: Option<Arc<buildsafe::Moving>>,
    /// Soul Actions (C2, #3366): the forms in progress, and the form acts taken since the last tick, committed at
    /// the next through the form runner when the world has bodies.
    forms: Acts,
    forming: Vec<(Id, Act, sim::forms::Intent, acts::Args)>,
    /// The sits by kind among them (#3178): each one's ranks and its intent, a selector's seat bound at its turn as
    /// the form starts.
    by_kind: BTreeMap<Id, (Vec<Rank>, Intent)>,
    /// The thing a selector or a bare act word chose, as the words its act's end writes (field 8): a sit by kind bound
    /// on the open ground names the place of its seat and how far it was ([`Clock::seat_by_kind`]); a bare act word, the
    /// thing and how far ([`Clock::start_offered`]).
    chosen: BTreeMap<Id, String>,
    /// The acts naming several alternatives among the form acts under way or forming again (#8276), with their intent,
    /// arguments and how far each has got ([`Clock::start_listed`], [`Clock::next_listed`]).
    listed: BTreeMap<Id, (Act, sim::forms::Intent, acts::Args, Listed)>,
    /// Each body's newest intent taken, and the tick it was taken in, from every door (the recorder's inputs, K12):
    /// what a list gives way to ([`Clock::later_act`]). Kept only while the world runs (no list outlives a restart),
    /// and only while a list may read it ([`keep_taken`]).
    taken: BTreeMap<Id, (Id, i64)>,
    /// The engine's own acts (C2): joint activities, offers, carrying; and those taken since the last tick.
    engine: Option<Engine>,
    /// What is done in the joint activities, for the wind-down: read from each part as it is applied.
    taking_part: crate::taking_part::TakingPart,
    /// Who is silent only from when, since the bodies' last step.
    silent_from: Vec<(Id, Micros)>,
    engine_acts: Vec<engine::Act>,
    /// Engine acts written this tick, answered with a receipt once their entries are applied.
    engine_done: Vec<Id>,
    /// Kept leaves whose requests ended this tick (or that a restart found already answered): each row is cleared in
    /// the tick's part, with the answer ([`Engine::kept_leave_ended`]).
    ended_leaves: Vec<Id>,
    /// #5911: accepted set-down intents with no terminal answer yet, by id; those accepted this tick, for its record;
    /// and those a restart found open, answered `act.interrupted` at the first tick.
    pending_setdowns: BTreeMap<Id, SetDownAnswer>,
    new_setdown_answers: Vec<SetDownAnswer>,
    interrupted_setdowns: Vec<SetDownAnswer>,
    /// #8311: the acts taken and not yet answered, by id ([`Reopened`]); those taken since the last part, for the next
    /// ([`OPENED`]); and those a restart found open, by key and sequence, each taken under its id again when sent again.
    opened: BTreeMap<Id, Reopened>,
    new_opened: Vec<Id>,
    reopened: BTreeMap<(Vec<u8>, u64), Reopened>,
    /// The reopened act being taken (its key, sequence and id), until it opens or is answered ([`Clock::answered`]).
    reopening: Option<(Vec<u8>, u64, Id)>,
    /// The newest request to arrive, its key and sequence, and the ids its asker gave in it ([`Clock::given`]).
    arriving: Option<(Vec<u8>, u64, Vec<Id>)>,
    /// Active lift origins, retained only until the tilt or return ends.
    turns: LiftHistory,
    /// Active order starts for the next checkpoint.
    order_records: Vec<Effect>,
    /// The asks as the log has them ([`ASKS`]).
    asks: sim::unstick::Asks,
    /// Each body's row of the state hash as last encoded, with the pose it encodes ([`state_hash_kept`]).
    pose_rows: PoseRows,
    /// Intents arrived since the last tick, taken at the start of the next; and those a script set for a tick.
    pending: Vec<(Vec<u8>, Reply, Stamps)>,
    scheduled: BTreeMap<i64, Vec<(Vec<u8>, Reply)>>,
    /// The tick's inputs, for the recorder (K12).
    inputs: Vec<Input>,
    /// Acts on the checkers' queue, not yet back (lockstep waits for none).
    outstanding: usize,
    /// #8822: lockstep. A first check is pinned to the copy out as it is sent ([`checkers::Act::pinned`]), and a
    /// re-check is held to the tick's end and sent once its copy is out ([`Clock::rechecks`]), so which copy a check
    /// reads follows from the inputs alone. On the live clock neither: a check reads the newest copy, as before.
    lockstep: bool,
    /// Ticks from one [`STATE`] in the log to the next ([`Config::state_every`]), the newest's tick, and whether a part
    /// was written since without it.
    state_every: i64,
    stated: Option<i64>,
    unstated: bool,
    /// #8822: lockstep, this tick's re-checks, sent once its copy is out (6), pinned to it.
    rechecks: Vec<Act>,
    #[cfg(test)]
    hold_publish: Option<(i64, Duration)>,
    /// Of those, the jobs with the edit checker's thread: never coming back once it has ended (#8788).
    edits_out: usize,
    /// #8614: the start of the newest tick due by the clock as this tick began, on a free-running clock: later than
    /// this tick's own start when the loop runs behind. In lockstep, what the recording says of this tick
    /// ([`Config::late`]), else `None`: set as the tick starts and dropped as it ends (#8670).
    newest_due: Option<Micros>,
    /// A replay's late ticks ([`Config::late`]), until each is run.
    late_at: BTreeMap<i64, Micros>,
    /// #9464: a replay's [`Config::left_held`].
    left_at: Option<BTreeMap<u64, BTreeMap<Id, crate::stalled::Left>>>,
    /// Whether this tick's `Late` input is recorded already: one a tick, at the first act counted from past its start.
    late_said: bool,
    auditor: Auditor,
    /// souls#7956: this pass's faults, counted by name, said once when the pass ends.
    tally: Tally,
    audit: usize,
    /// The auditor's faults, one counted line a name a pass, to the thread that prints them (#3422).
    audit_out: SyncSender<(u64, Counted)>,
    faults: u64,
    checkpoints: Option<Checkpoints>,
    /// Log records written, the input records included.
    records: u64,
    /// Log bytes handed since the last checkpoint's count, and the log's durable mark (K18c).
    since: u64,
    durable: Durable,
    /// A checkpoint sealed while the log was behind, until the log is on the disk up to its record (#5739).
    unsynced: Option<Unsynced>,
    tick: i64,
    measures: Option<Arc<Measures>>,
    /// K16's store, where words are kept (V1b).
    text: Arc<Store>,
    /// Each Soul the directory told of that waits for the text store's sync: the records queued when it was first put
    /// off ([`Clock::notices`], #4134).
    put_off: BTreeMap<Id, u64>,
    /// The world node's day, night and weather (E6, #3369), when the world has them.
    sky: Option<Heavens>,
    /// The kinds this start defines at its first tick ([`Config::define`]), and the minter of their nodes' ids.
    define: Option<(Definitions, Minter)>,
    /// The writer of the served activities ([`Config::served_activities`], [`served_writer`]): off the clock thread,
    /// so serving the list never holds a tick (an edit's job waits at most [`FRESH_WAIT`] for its tick's bodies).
    served_activities:
        Option<std::sync::mpsc::Sender<(Entries, Vec<replica::activity::ActivityKind>)>>,
    /// What the served activities were last written from ([`Clock::define_activities`]): their kinds and the entries
    /// of the definitions that make them. An edit that leaves it as it was serves nothing again.
    served_from: String,
    /// The definitions at the root when [`Clock::define_activities`] last read them, by full name.
    defined_seen: Vec<String>,
    /// Where the places bodies are held in are, as last told the view tier (#9150).
    placed: crate::views::placed::Placed,
    /// The definitions and activity kinds to serve at the next tick, once their pins are defined.
    serve_again: Option<(Entries, Vec<replica::activity::ActivityKind>)>,
    /// #7320: the activity kinds the definitions at the root make, every revision's: one no longer made after an edit
    /// or its undo is withdrawn ([`Engine::withdraw`]).
    defined_kinds: BTreeSet<Name>,
    /// Whether this start has seen to the default body's family on the world's root ([`Clock::put_family`]).
    family_put: bool,
    /// #10197: what this start's first tick is to do about the world's tiles, once.
    turn: Option<TilesTurn>,
    /// Who waits for the first checkpoint after it, the record it is in, and how many checkpoints were taken before that
    /// one was asked for.
    turned: Option<(TilesTurn, u64, Option<u64>)>,
    /// Whether this start has seen to where the host puts new Souls on the world's root ([`Clock::put_point`]).
    point_put: bool,
    /// The paces this start was asked to go at, until the root has them ([`Clock::put_paces`]).
    paces_asked: Option<sim::gaits::Paces>,
    /// What the host was told of the rules of its own the world goes by ([`crate::addons`], #10895).
    addon: crate::addons::On,
    /// The rules this start sets, until the root has them ([`Clock::put_addon`]).
    addon_next: crate::addons::Sets,
    /// The tick's length, µs: a tick fires the sky's timers due before the next tick's start (K9).
    tick_us: Micros,
    /// The mappings this start applies and the one in force, written at its first tick (E7b, [`Config::rate`]).
    clock: Option<Publish>,
    /// Joins and leaves (C3), when the world births its Souls' bodies.
    life: Option<Lives>,
    wear: Option<Wearing>,
    /// What each Soul that left wore, to come back in (#11034).
    wardrobe: worn::Wardrobe,
    worn: Vec<(WearRequest, R<sim::mover::Body>)>,
    /// The directory's word (W11b): its file as last read and where its answers go, and the Souls to bring in line
    /// with it at the next tick.
    directory: Option<(Directory, Reply)>,
    told: BTreeSet<Id>,
    /// The look each Soul paired with one is born wearing (#7561): the directory's file's `look` lines, as last read.
    /// Read at a birth by a join, into the join the world records ([`JOIN_LOOK`]); a Soul born before its line came, or
    /// by another first act, takes it as the directory's word instead ([`Clock::notices`], #7565).
    paired_looks: BTreeMap<Id, Vec<u8>>,
    /// #3784: the gateway connections told of the Souls' wind-down words, and the words they were last told (an
    /// embodied Soul that is idle, a zombie or asleep; none is awake).
    states_to: Vec<Reply>,
    states: BTreeMap<Id, &'static str>,
    /// Loose things' ends (F10b, #3476), and the ends of owner's links the tick's acts ended.
    loose: Ends,
    /// The things the world itself moves (#10179).
    roaming: crate::roam::Roaming,
    unlinked: Vec<Id>,
    /// #5378: whose clients are away, and the gateway's words of it taken at the next tick.
    away: crate::away::Away,
    presence: Vec<Input>,
    /// Recorded presence words a replay set for a tick.
    scheduled_inputs: BTreeMap<i64, Vec<Input>>,
    /// #6482: the role parts the world's entries declare ([`crate::parts`]), the beats a part `on_beat` starts on,
    /// and what the clock keeps of the parts it started (a cache a restart loses).
    role_parts: (crate::parts::Parts, Timeline, crate::parts::Kept),
    /// #7911: the timed places and role exits the world's entries declare ([`crate::entry_ends`]), and what the clock
    /// keeps of the ends it acted on (a cache a restart loses).
    entry_ends: (crate::entry_ends::Ends, crate::entry_ends::Kept),
}

/// A fallback landing can be written without a new walker map (#7128).
/// The ordinary map stamp cannot order it against a ground put in the same
/// batch. Keep the successful revisions of just these two kinds of writes.
#[derive(Default)]
struct GroundWrites {
    put: u64,
    unmapped: u64,
}

#[derive(Clone, Copy)]
enum GroundCheck {
    Put(u64),
    UnmappedLanding(u64),
}

impl GroundWrites {
    fn current(&self, check: GroundCheck) -> R<()> {
        let stale = match check {
            GroundCheck::Put(basis) => basis < self.unmapped,
            GroundCheck::UnmappedLanding(basis) => basis < self.put,
        };
        if stale {
            return Err(Refusal {
                name: "edit.stale",
                detail: "a ground placement changed since the check".into(),
            });
        }
        Ok(())
    }

    fn written(&mut self, check: GroundCheck, version: u64) {
        match check {
            GroundCheck::Put(_) => self.put = version,
            GroundCheck::UnmappedLanding(_) => self.unmapped = version,
        }
    }
}

/// One whom a part would shut in, as the world has it go clear of it ([`PartMaps::leads_out`]).
pub(crate) struct LedOut {
    pub(crate) body: Id,
    /// The floor it is on, and where.
    pub(crate) from: (Id, Vec3),
    /// Where it goes, if there is such a place.
    pub(crate) to: Option<(Id, Vec3)>,
    pub(crate) how: crate::bodies::Out,
}

/// A crew's seating made ready off the clock (0.135 A2): the walkers' maps prepared from it, and G2's guard on it with
/// the Souls' bodies of the copy it was judged on (BUILDSAFE: no Soul buried, cut off or in a part's way).
pub struct PartMaps {
    ground_check: Option<GroundCheck>,
    /// None for a lift or landing whose own holder has no place on its prepared ground (#7128): written without them.
    maps: Option<buildsafe::PreparedMaps>,
    guard: sim::edit::safety::Guard,
    /// The guard of each body class among the bodies it was judged with (#7230): a body is judged on its own class's.
    class_guards: BTreeMap<replica::kinds::sizes::Size, sim::edit::safety::Guard>,
    souls: Vec<sim::edit::safety::Who>,
    /// The bodies the guard does not judge: a lift's or landing's own carriers (#7128), [`crew_holders`].
    holders: BTreeSet<Id>,
}

impl PartMaps {
    /// The guard's verdict on `bodies`, each on its own class's guard (#7230; `classes` as the controller has them now).
    /// A body of a class it has no guard for (one it took since the check) is given back, never judged on another's
    /// (#7584).
    fn judge(
        &self,
        bodies: &[sim::edit::safety::Who],
        classes: &BTreeMap<Id, replica::kinds::sizes::Size>,
    ) -> Result<Vec<replica::edit::Unsafe>, sim::edit::safety::Unchecked> {
        sim::edit::safety::judge_by_class(&self.guard, &self.class_guards, classes, bodies)
    }

    /// The bodies, none of whom the guard judges, to whom the part would leave no way out, each once: who sits or lies in a
    /// place by where it would get up ([`sim::edit::safety::Guard::loses_way`]).
    fn shuts_in(&self, b: &Bodies) -> Vec<sim::edit::safety::Who> {
        let classes = b.classes();
        let mut seen = BTreeSet::new();
        let mut bodies = buildsafe::moving(b);
        bodies.retain(|w| {
            let guard = self.guard_of(classes.get(&w.body).copied());
            self.holders.contains(&w.body)
                && guard.is_some_and(|g| g.loses_way(w))
                && seen.insert(w.body)
        });
        bodies
    }

    /// The guard of a body's class, the standard one where none is said.
    fn guard_of(
        &self,
        size: Option<replica::kinds::sizes::Size>,
    ) -> Option<&sim::edit::safety::Guard> {
        match size {
            None | Some(replica::kinds::sizes::Size::Standard) => Some(&self.guard),
            Some(size) => self.class_guards.get(&size),
        }
    }

    /// Has each of `shut` go to a place from which there is a way out once the part is in ([`Bodies::goes_out`]), or with
    /// `now` carried there at once, but for one who sits or lies in a place, who gets up first. One search for all on one
    /// floor: whoever comes after the first looks about that one's place. Each with where it is, where it goes, and how.
    fn leads_out(
        &self,
        b: &mut Bodies,
        shut: &[sim::edit::safety::Who],
        now: bool,
        leave: &mut dyn FnMut(&mut Bodies, Id) -> bool,
    ) -> Vec<LedOut> {
        let classes = b.classes();
        let mut found: BTreeMap<Id, (Id, Vec3)> = BTreeMap::new();
        let mut taken: Vec<(Id, Vec3)> = Vec::new();
        let mut out = Vec::new();
        for w in shut {
            let guard = self.guard_of(classes.get(&w.body).copied());
            let open = |node: Id, p: Vec3| guard.is_some_and(|g| g.stands_free(node, p, w.has));
            let Some(from) = buildsafe::body_at(&b.town.tree, w) else {
                continue;
            };
            let carry = now && !b.in_place(w.body);
            // Who goes already has its place.
            let goes = !carry && b.on_its_way(w.body);
            let first = found.get(&from.0).copied().unwrap_or(from);
            let to = (!goes).then(|| b.place_out(w.body, first, &taken, &open));
            let to = to.flatten();
            let how = match to {
                None if goes => crate::bodies::Out::Goes,
                None => crate::bodies::Out::Stays,
                Some(to) if carry => match b.carries_out(w.body, to) {
                    true => crate::bodies::Out::Carried,
                    false => crate::bodies::Out::Stays,
                },
                Some(to) => b.goes_out(w.body, to, leave),
            };
            if let Some(to) = to {
                found.entry(from.0).or_insert(to);
                taken.push(to);
            }
            out.push(LedOut {
                body: w.body,
                from,
                to,
                how,
            });
        }
        out
    }

    /// [`PartMaps::judge`] at the commit: refused by the first unsafe body, or `edit.class-unchecked` for a body whose
    /// class has no guard, as an edit's commit refuses it (#7584).
    fn commit_verdict(
        &self,
        bodies: &[sim::edit::safety::Who],
        classes: &BTreeMap<Id, replica::kinds::sizes::Size>,
    ) -> Result<(), crate::setdown::PartRefusal> {
        match self.judge(bodies, classes) {
            Ok(v) => crate::setdown::part_verdict(&v),
            Err(u) => Err(Refusal {
                name: sim::edit::safety::CLASS_UNCHECKED,
                detail: u.to_string(),
            }
            .into()),
        }
    }
}

/// What [`Clock::private_to`] found (#8920): a thing private to another that the asker sees, or only such things
/// kept from the asker in a closed container (the first of them), which are answered as things not in the world.
enum Private {
    /// With the refusal's words, for a crew's step.
    Seen(String),
    Hidden(Id),
}

/// How the owner of a private thing can come into the crew whose step is refused for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Joins {
    /// Once the crew's load is down: nobody joins while it is lifted.
    OnceDown,
    /// Now; where each grip of what is taken has its Soul, in the place of one of them.
    Taking,
    Now,
}

/// The refusal's words of a crew's step at a thing whose mark `marked` carries (the thing itself, or what it is in) and
/// says `words`: what is private and what to do instead; `souls`: it is a Soul's, who can join. A group's, the world's
/// or nobody's has none who could.
fn crew_words(marked: Id, words: &str, souls: bool, joins: Joins) -> String {
    let next = match (joins, souls) {
        (Joins::OnceDown, true) => {
            "; next: set your part down here (`carry:set-down`); its owner can join once it is down"
        }
        (Joins::OnceDown, false) => "; next: set your part down here (`carry:set-down`)",
        (Joins::Taking, true) => {
            "; next: its owner joins this crew, in the place of one of you if its grips are taken"
        }
        (Joins::Now, true) => "; next: its owner joins this crew",
        (_, false) => "; next: choose another",
    };
    format!(
        "who may: {}: {words}{next}",
        replica::world_model::show(marked)
    )
}

/// Why an act prepared while the world changed under it is refused, when nothing more is known (#8744).
const STALE: &str = "the world changed where the act was checked while it was prepared";
/// The next step of an act refused because the bodies it was prepared on moved (`edit.body-stale`), and of a change of
/// body prepared while the world changed (`body-change-stale`): it is prepared again from the world as it is, so asking
/// again is enough (#8744).
const ASK_AGAIN: &str = "; next: ask again";
/// The next step of an act refused because what it was planned on changed (`edit.stale`): the same intent, sent again
/// with the same row hash or basis, is refused the same way, so it is looked at again first (#8744).
const LOOK_AGAIN: &str = "; next: look again (describe), then ask again";

/// The words refusal `name` is answered with, from `detail` ([`replica::intents::answer_detail`]): one refused because
/// the world changed while it was prepared always ends with its next step ([`ASK_AGAIN`] for `edit.body-stale` and
/// `body-change-stale`, [`LOOK_AGAIN`] for `edit.stale`), within the answer's [`replica::intents::DETAIL_MOST`] bytes,
/// its why cut short to fit (at a character's edge) and the step kept (#8744). With no words of its own its why is
/// [`STALE`].
fn said(name: &str, detail: &str) -> Option<String> {
    let words = replica::intents::answer_detail(detail);
    let step = match name {
        "edit.body-stale" | "body-change-stale" => ASK_AGAIN,
        "edit.stale" => LOOK_AGAIN,
        _ => return words,
    };
    let why = words.unwrap_or_else(|| STALE.to_owned());
    if why.ends_with(&step[2..]) {
        return Some(why);
    }
    let room = replica::intents::DETAIL_MOST - step.len();
    let mut cut = why.len().min(room);
    while !why.is_char_boundary(cut) {
        cut -= 1;
    }
    Some(format!("{}{step}", why[..cut].trim_end()))
}

/// A refusal whose words are `words`, in its `parts` when those still say them: its `detail` cut so that the world's own
/// step stays whole, and `told`, the parts as the answer's field 13.
fn in_parts(
    parts: Option<Box<replica::intents::Said>>,
    words: &str,
    detail: &mut Option<String>,
    told: &mut Option<Box<replica::intents::Said>>,
) {
    let Some(parts) = parts.filter(|p| p.words() == words) else {
        return;
    };
    *detail = parts.detail();
    *told = Some(parts);
}

/// A carried slot is absent from the ordinary edit overlap guard. A
/// material write may change what lies below a lowering, but it cannot
/// create a solid through the last pose the crew still occupies.
/// Inspect only changed subtrees on a private preview. Skip the crew
/// being transferred by its own landing and every unrelated clock tick.
///
/// Nor does it stand anything where a driven thing stands at `now` or is about to go (#4932,
/// [`engine::Engine::clear_of_driven`]): that thing is on no map while it is under way.
fn outside_lowering(
    engine: Option<&engine::Engine>,
    live: &Replica,
    effects: &[Effect],
    landing: Option<Id>,
    now: Micros,
) -> R<()> {
    let Some(e) = engine else {
        return Ok(());
    };
    let mut active = e
        .lowering_poses()
        .filter(|c| Some(c.activity) != landing)
        .peekable();
    if active.peek().is_none() && !e.any_booked() {
        return Ok(());
    }
    let mut preview = live.frozen();
    let part = match applied(&mut preview, effects.to_vec()) {
        Ok(part) => part,
        // With nothing lowered its own commit refuses it, by its own name.
        Err(_) if active.peek().is_none() => return Ok(()),
        Err(_) => return Err(engine::lowering_occupied()),
    };
    let changed = sim::ground::changed_itself(live.tree(), &part);
    if changed.is_empty() {
        return Ok(());
    }
    e.clear_of_driven(live.tree(), preview.tree(), &changed, now)?;
    for carry in active {
        engine::clear_of_lowering(carry, preview.tree(), &changed)?;
    }
    Ok(())
}

// An ordinary active carry is omitted from the walking map. Check the
// actual edited shapes at the same commit as the bodies and claims.
fn outside_carries(
    engine: Option<&engine::Engine>,
    live: &Replica,
    effects: &[Effect],
) -> Result<(), Refused> {
    let Some(e) = engine else { return Ok(()) };
    if !e.active_loads() || !engine::changes_material(effects) {
        return Ok(());
    }
    let mut preview = live.frozen();
    applied(&mut preview, effects.to_vec()).map_err(edit_lowering)?;
    e.clear_of_loads(live.tree(), preview.tree(), effects)
        .map_err(edit_lowering)
}

fn edit_lowering(r: Refusal) -> Refused {
    Refused {
        op: None,
        name: r.name,
        detail: r.detail,
    }
}

/// Whether `o` asks for a part by its own verb (`part:take`, `part:unseat`, `part:raise`, `part:lower`): what is
/// prepared for it is its Soul's wish, and ends with it (#9477). What the world prepares under another act (a holder's
/// leave, a build's step under a join) goes on without it. The prepared part does not say which it is, so a new verb
/// that takes or lays down a part belongs here, and in the test of every part act (`i9477_every_part_act_...`).
fn asks_a_part(o: &Open) -> bool {
    matches!(&o.intent, Value::Map(m)
        if matches!(m.get(&2), Some(Value::Text(verb)) if verb.as_str().starts_with("part:")))
}

/// The activity `o` asks to leave; none for any other act.
fn asks_to_leave(o: &Open) -> Option<Id> {
    let Value::Map(m) = &o.intent else {
        return None;
    };
    match (m.get(&2), m.get(&3)) {
        (Some(Value::Text(verb)), Some(target)) if verb.as_str() == "activity:leave" => {
            replica::effects::read_id(target).ok()
        }
        _ => None,
    }
}

/// What the Soul of a leave that wrote nothing is told (#9559), with the name `not-a-member`, when it is not in the
/// activity ([`Engine::still_in`]; one that is keeps the bare `act.not-written`): the same for one that has left, one whose activity is over and one that was never in it, naming nothing.
const NOT_IN_IT: &str = "you are not in it: you have left it already, it is over, or you never joined. There is nothing \
    to let go";

/// How long a kept leave is said to have left each time it is told that it waits (#9559), µs. It has no deadline but its
/// own expiry. Once this passes with the world away, the gateway refuses it `act.timed-out` itself, though the leave is
/// kept over the restart and goes through later: so it is much longer than the 10 s until the leave is told again.
const LEAVE_SAID_FOR: Micros = 60_000_000;

/// Whether a crew's part refused `name` at its commit is prepared again from the world as it is then (`Engine::retry`),
/// not refused for it: its walkers' maps went stale, or (#7584) a body took a class its guards were not made for, so
/// the checker makes them again with the classes as they are. Past its retries it is refused by that name.
pub(crate) fn prepared_again(name: &str) -> bool {
    matches!(
        name,
        "edit.body-stale" | "edit.stale" | sim::edit::safety::CLASS_UNCHECKED
    )
}

/// Whether a crew's landing refused `refused` at its commit, past any retries, is set down on the clock with no body
/// judged (`Engine::landing_unmapped`: no ground, no checker). Never for bodies in its way (it waits for them, #7128),
/// nor (#7584) for walkers' maps still stale or a body of a class its guards were not made for, past its retries, nor for
/// what is on no map ([`held_off`]): its carriers keep holding the load at its last sample and it is prepared again, so
/// nothing lands unjudged.
fn set_down_on_the_clock(refused: &crate::setdown::PartRefusal) -> bool {
    refused.unsafe_bodies.is_empty() && !prepared_again(refused.name) && !held_off(refused.name)
}

/// Whether a crew's landing refused `name` at its commit found its place in use by what is on no map: another crew's
/// lowering (#9351), or a thing that is driven (#4932). Its carriers keep holding, and the clock lands it once that has
/// gone on ([`Engine::direct_landing_clear`]).
fn held_off(name: &str) -> bool {
    matches!(
        name,
        "carry.lowering-occupied" | engine::driven::GROUND_IN_USE
    )
}

/// The bodies a part's guard does not judge (#7128): a lift's or landing's own holders as it was prepared
/// ([`crate::assembly::Ready::holders`]). A body that joins the crew later is judged.
fn crew_holders(r: &crate::assembly::Ready) -> BTreeSet<Id> {
    r.holders.iter().copied().collect()
}

/// A loose ground put, by a member runner or by a Soul. The part leaves its crew
/// for the ground without a slot. A seated joint, lift, probe or holder retirement
/// has its own rules. As for a one-handed set-down, judge the final solids on
/// the checker's copy, after the body guard and before preparing the commit.
fn ground_put_clear(
    copy: &Replica,
    ground: Id,
    r: &crate::assembly::Ready,
    part: &Part,
) -> R<Option<GroundCheck>> {
    use sim::edit::safety;
    if !r.step.seating()
        || !part.effects.iter().any(|e| {
            matches!(&e.body, Body::Transfer(TransferRec::Leave { node, pose, .. })
            if *node != r.activity && pose.frame.node == ground && pose.frame.slot.is_none())
        })
    {
        return Ok(None);
    }
    let found =
        safety::overlaps(copy.tree(), copy.header(), ground, part).map_err(|_| Refusal {
            name: "part.unsafe-check",
            detail: "the solids at this place could not be checked".into(),
        })?;
    if safety::refused(&found, |_| false).is_some() {
        // A shared wait must not disclose another object's identity or position.
        return Err(Refusal {
            name: safety::OVERLAPS,
            detail: "another solid occupies this place. Put the part on clear ground".into(),
        });
    }
    Ok(Some(GroundCheck::Put(copy.version())))
}

/// A form's arguments from an intent's parameter 1: `[[name as bytes, id or slot number], ...]`, a thing by its id
/// (F4) and a slot of the node by its number, 1, 2, ... in its entry's order (C12), or a slot of another thing as
/// `[id, slot number]` (E14b).
fn keep_arg_names(intent: &mut Value) {
    let Value::Map(intent) = intent else { return };
    let Some(Value::Map(parameters)) = intent.get_mut(&4) else {
        return;
    };
    let Some(Value::Array(pairs)) = parameters.get_mut(&1) else {
        return;
    };
    for pair in pairs {
        let Value::Array(pair) = pair else { continue };
        let [Value::Bytes(key), value] = pair.as_mut_slice() else {
            continue;
        };
        if !key.is_empty()
            && std::str::from_utf8(key).is_ok()
            && let Value::Text(name) = value
            && !name.as_str().contains(':')
        {
            *value = Value::Bytes(name.as_str().as_bytes().to_vec());
        }
    }
}

fn thing_args(intent: &Value) -> Result<acts::Args, &'static str> {
    let mut args = acts::Args::default();
    let pairs = match intent {
        Value::Map(intent) => match intent.get(&4) {
            Some(Value::Map(parameters)) => parameters.get(&1),
            _ => None,
        },
        _ => None,
    };
    let Some(Value::Array(pairs)) = pairs else {
        return Ok(args);
    };
    let mut seen = BTreeSet::new();
    for p in pairs {
        let Value::Array(kv) = p else {
            return Err("arg-malformed");
        };
        let [Value::Bytes(k), v] = kv.as_slice() else {
            return Err("arg-malformed");
        };
        let k = String::from_utf8(k.clone()).map_err(|_| "arg-malformed")?;
        if k.is_empty() {
            return Err("arg-malformed");
        }
        if !seen.insert(k.clone()) {
            return Err("arg-ambiguous");
        }
        use skills::form_runner::Arg;
        match v {
            Value::Uint(n) => drop(args.slots.insert(k, *n)),
            Value::Bytes(b) => {
                let n = std::str::from_utf8(b).map_err(|_| "arg-malformed")?;
                if n.is_empty() || Name::new(n).is_none() {
                    return Err("arg-malformed");
                }
                args.values.insert(k, Arg::Name(n.to_owned()));
            }
            Value::Text(n) => drop(args.values.insert(k, Arg::Name(n.as_str().to_owned()))),
            Value::Map(m) if m.len() == 1 => {
                let id = m
                    .get(&replica::audience::REFERENCE)
                    .ok_or("arg-malformed")
                    .and_then(|v| replica::effects::read_id(v).map_err(|_| "arg-malformed"))?;
                args.values.insert(k, Arg::Text(id));
            }
            // E14b: a slot of another thing, `[id, slot number]` (a seat on a bench of the hall): that thing and its
            // slot, numbered in its own entry, as the form runner reads the pair (`form_runner::args_in`).
            Value::Array(a) if matches!(a.as_slice(), [Value::Array(_), Value::Uint(_)]) => {
                let [id, Value::Uint(n)] = a.as_slice() else {
                    unreachable!("matched above")
                };
                let id = replica::effects::read_id(id).map_err(|_| "arg-malformed")?;
                if *n == 0 {
                    return Err("arg-malformed");
                }
                args.things.insert(k.clone(), id);
                args.slots.insert(k, *n);
            }
            _ => {
                args.things.insert(
                    k,
                    replica::effects::read_id(v).map_err(|_| "arg-malformed")?,
                );
            }
        }
    }
    Ok(args)
}

/// The event of the entry that names how a form's run ended (C2): field 1 the body, 2 how, by name; 8, a done act's
/// words when its move was made from afar (#5063).
/// The place on `top` (the open ground) that holds `thing`, for a sit by kind's words (#5152 follow-up): the innermost
/// node above it and below `top` that `look` shows as a place (a room or a place; a floor or a building is not one),
/// named by its id so the log holds no words and each reader's copy names it by its title, as `look` does. `None` for
/// a thing in no such place on `top` (a seat right on the open ground), or not in `tree`.
fn place_of(tree: &replica::tree::Tree, thing: Id, top: Id) -> Option<Id> {
    let node = |id: Id| tree.node(tree.handle(id)?);
    let mut at = node(thing)?.parent()?;
    for _ in 0..64 {
        if at == top {
            return None;
        }
        let n = node(at)?;
        let kind = replica::world_model::plain(n.kind().as_str());
        if kind.ends_with(":room") || kind.ends_with(":place") {
            return Some(at);
        }
        at = n.parent()?;
    }
    None
}

pub const FORM_ENDED: &str = "souls:act-ended";

/// The event of the entry a move writes when it starts, and when it ends (field 2: how, by name).
pub const MOVE_STARTED: &str = "souls:move-started";
pub const MOVE_ENDED: &str = "souls:move-ended";
/// How an act still going at its deadline ends (C8), and the move it drove with it.
pub const TIMED_OUT: &str = "act.timed-out";
/// What an act whose walk its deadline stopped says next (#6040), as `goal-unreachable` does
/// (`sim::unstick::UNREACHABLE_NEXT`).
pub const TIMED_OUT_NEXT: &str = "its walk had not arrived by the act's deadline; next: walk again, ask those in the way to make way, or walk by \
     another way";
/// What an act its deadline ended says next when its form had put the body in its place already, seated, lying or
/// standing (#10423).
const LATE_IN_PLACE: &str =
    "its time is over and you are still in your place; next: leave it when you want to go";
/// What any other act its deadline ended says next (#10423).
const LATE_NEXT: &str =
    "it was not done by the act's deadline; next: look how things are now, then ask again";
/// The same of one whose thing was still looked at off the clock, with the ground it leaves or comes to (#10418).
const LATE_MAP: &str =
    "the world had not finished looking at what this moves; nothing is moved; next: ask again";
/// The same of a creator's edit, undo or redo (#10418).
const LATE_EDIT: &str = "the world had not looked at all of it while an edit is waited for; nothing of it is done; next: ask again, \
     a large one in parts";
/// What a put says when its deadline passes while the world still searches for it (#9186).
pub const STILL_LOOKING: &str = "the world is still looking for a place its crew can set the part in from; next: stand where you are and ask the \
     same put again: it goes on from where it is";
/// How an act its own Soul stopped ends (#3705, a `souls:cancel` naming it), and the walk it drove with it.
pub const STOPPED: &str = "act.stopped";
/// How a crew's walk ends when one of its carriers is held up off its place (#5441, `Engine::held_up`): the walk
/// stops, the crew keeps holding its load, and the refusal names the carrier, how far, its place, what is in its way
/// and the next step.
pub const CREW_HELD_UP: &str = "souls:crew-held-up";
/// How a walk ends `done` short of its goal, as near as the crowd there allows (0.133 A2-4): the receipt is a done. Its
/// end says how far from its point it stood (field 7, mm) and the other body nearest that point there (field 11).
pub const DONE_SHORT: &str = "done.as-near-as-the-crowd-allows";
/// A walk done at a place moved off the point it was sent to (#5254): that point in a doorway's or a stair's clearance,
/// moved out to a walker's clearance of it (A3: [`sim::spots::CLEAR`], 0.7 m, round its ends, half that past its width
/// along its line), however far that is; or
/// off the ground a body stands on, within a walker's goal tolerance of it ([`crate::bodies::STOPPED_SHORT_MM`]); or
/// where a thing stands, the walk done beside it (#11675). A walk
/// held off its point by a crowd is [`DONE_SHORT`] (A2-4) instead. Said as its end's word, with how far (field 7, mm)
/// and, for a passage, the thing it belongs to (field 9) and its kind (field 10: `doorway`, `stairs`, `ramp`, `ladder`
/// or `step`); for a thing that stands there, it and `thing`.
pub const GOAL_MOVED: &str = "walk.goal-moved";

/// A passage's kind as a walk's end names it (field 10, [`GOAL_MOVED`]); none, a thing that stands there.
fn passage_word(kind: Option<sim::links::Kind>) -> &'static str {
    use sim::links::Kind;
    let Some(kind) = kind else { return "thing" };
    match kind {
        Kind::Doorway => "doorway",
        Kind::Stairs => "stairs",
        Kind::Ramp => "ramp",
        Kind::Ladder => "ladder",
        Kind::Step => "step",
        _ => "passage",
    }
}

/// The event a form or gateway walk writes when planned (C20/C29): field 1 the body, 5 the act's
/// deadline, world time µs (its start plus its steps' span or planned route time). Its cause is the intent, so the
/// act's receipt names it.
pub const ACT_DEADLINE: &str = "souls:act-deadline";
/// A leave waits: every exit spot of the body's standing place is taken (#7472). Field 8 says what is in the way.
pub const WAY_OUT_BLOCKED: &str = "souls:way-out-blocked";
/// A sit waits: a body stands still in its way and is told so (#8853), or its cabin is not at the ride's platform yet
/// (#11813). Field 8 names what it waits for and says how long.
pub const WAY_WAITS: &str = "souls:place-way-waits";

/// A progress answer waiting for its tick's end: its act, to whom, its actor and sequence, µs left and µs expected.
type Progress = (Id, Vec<Reply>, Actor, u64, Micros, Option<Micros>);

/// The answer's field of a progress answer that holds how long the act has left, µs ([`progress`]).
pub const LEFT: u64 = 5;

/// The answer's field of a progress answer that holds how long the act is expected to take, µs, when the world can
/// say (a walk: its route at its gait, with none of the deadline's margin; #6621). At most [`LEFT`].
pub const EXPECTED: u64 = 6;

/// A progress answer (C20, #3469): `{1: version, 2: {1: actor, 2: sequence, 3: 3, 4: intent id, 5: µs left, 6: µs
/// expected}}`, T10's accepted (`replica::intents::Answer::Accepted`) with how long the act has left until its
/// deadline and, for a walk, how long it is expected to take ([`EXPECTED`]). It is not the
/// act's answer: that follows, by the deadline, and a repeat is never given this one. Sent, with no block, with the
/// answers of the tick in which a form's run, a gateway walk's route or a gateway sit's, lie's or rise's move gets its
/// deadline (W11, #4087), or in which the world begins on a crew's set-down (#9568): it may still be refused. A move sent
/// to a body on a stair is told so at once, with no expected time, and again when its way is known (#11967).
pub fn progress(
    version: &Value,
    actor: Actor,
    sequence: u64,
    intent: Id,
    left: Micros,
    expected: Option<Micros>,
) -> Vec<u8> {
    let mut answer = match (Answer::Accepted {
        actor,
        sequence,
        intent,
    })
    .to_value()
    {
        Value::Map(m) => m,
        _ => BTreeMap::new(),
    };
    answer.insert(LEFT, Value::Uint(u64::try_from(left).unwrap_or(0)));
    if let Some(e) = expected {
        answer.insert(EXPECTED, Value::Uint(u64::try_from(e).unwrap_or(0)));
    }
    encode(&Value::Map(
        [(1, version.clone()), (2, Value::Map(answer))].into(),
    ))
    .unwrap_or_default()
}

/// Whether `frame` is a progress answer ([`progress`]: accepted, with the µs left), which an act's own answer follows.
pub fn is_progress(frame: &[u8]) -> bool {
    progress_of(frame).is_some()
}

/// A progress answer's actor (its encoding) and sequence, which name its act; `None` for any other frame.
pub fn progress_of(frame: &[u8]) -> Option<(Vec<u8>, u64)> {
    let Value::Map(m) = decode(frame).ok()?.value else {
        return None;
    };
    let Some(Value::Map(a)) = m.get(&2) else {
        return None;
    };
    match (a.get(&1), a.get(&2), a.get(&3), a.get(&LEFT)) {
        (Some(actor), Some(Value::Uint(s)), Some(Value::Uint(3)), Some(Value::Uint(_))) => {
            Some((encode(actor).ok()?, *s))
        }
        _ => None,
    }
}

/// The backstop refusal of an intent holding a text that is not a name (#3765).
const TEXT_NOT_A_NAME: &str = "intent.text-not-a-name";

/// A join's look ([`JOIN_LOOK`]), when it carries one that is a look.
pub(crate) fn join_look(parameters: &BTreeMap<u64, Value>) -> Option<Vec<u8>> {
    let look = parameters.get(&JOIN_LOOK)?;
    skills::wear::look_params(&BTreeMap::from([(1, look.clone())]))
        .ok()
        .map(<[u8]>::to_vec)
}

/// An answered intent as its row logs it. The writer runs the reader's check (#3765): an intent holding a text that
/// is not a name, which every intake refuses first, is logged as its encoded bytes, never as a text the log's reader
/// refuses, and named.
fn logged_intent(intent: Value) -> Value {
    match replica::effects::not_a_name(&intent) {
        None => intent,
        Some(t) => {
            eprintln!(
                "worldd: an answered intent holds text-not-a-name {t:?}: logged as its bytes"
            );
            Value::Bytes(encode(&intent).unwrap_or_default())
        }
    }
}

fn name(s: &str) -> Name {
    Name::new(s).unwrap_or_else(|| Name::new("act.refused").expect("a name"))
}

/// An actor's encoded bytes, field 1 of the intent as received: the key of its sequences.
fn actor_key(bytes: &[u8]) -> Option<Vec<u8>> {
    match decode(bytes).ok()?.value {
        Value::Map(m) => encode(m.get(&1)?).ok(),
        _ => None,
    }
}

/// The creators whose edits an earlier run of the world took (#10099), by the answers kept of each: one that is a
/// receipt, or as many as are kept, when an older one is no longer there to say.
fn edited(sequences: &Sequences) -> BTreeSet<Id> {
    let field = |v: &Value, n: u64| match v {
        Value::Map(m) => m.get(&n).cloned(),
        _ => None,
    };
    let receipt = |frame: &[u8]| {
        let answer = decode(frame).ok().and_then(|v| field(&v.value, 2));
        answer.and_then(|a| field(&a, 3)) == Some(Value::Uint(1))
    };
    let mut out = BTreeSet::new();
    for (actor, _, mut answers) in sequences.kept() {
        // An actor's record: 1 is 2 for a creator, and 2 its id.
        let Ok(actor) = decode(actor).map(|v| v.value) else {
            continue;
        };
        if field(&actor, 1) != Some(Value::Uint(2)) {
            continue;
        }
        let id = field(&actor, 2).and_then(|v| replica::effects::read_id(&v).ok());
        let mut n = 0;
        let took = answers.any(|(_, frame)| {
            n += 1;
            n == sim::commit::acts::KEPT || receipt(frame)
        });
        out.extend(id.filter(|_| took));
    }
    out
}

/// Whether a value holds words (T8's field 23) anywhere. A number there is a thing's size of its own
/// (`tree::F_SCALE`), as [`words::keep`] takes it: an edit with one is judged beforehand as any other.
fn has_words(v: &Value) -> bool {
    match v {
        Value::Map(m) => {
            let words = |v: &Value| !matches!(v, Value::Uint(_) | Value::Nint(_));
            m.get(&23).is_some_and(words) || m.values().any(has_words)
        }
        Value::Array(a) => a.iter().any(has_words),
        _ => false,
    }
}

/// The longest the edit checker waits for the bodies at a job's tick (S10, [`buildsafe::Moving::fresh`]) on a
/// free-running clock: 100 ms of the machine's time, whatever the world's tick length. Past that the job is refused
/// `edit.stale`, which its sender may try again, never checked on older bodies. Lockstep has no such bound: its
/// checker waits for the snapshot however long the tick takes, so the same inputs write the same log (S10c).
const FRESH_WAIT: Duration = Duration::from_millis(100);

/// The body the log has for `soul`, and its `souls:body-of` link.
fn body_in_log(tree: &replica::tree::Tree, soul: Id) -> Option<(Id, Id)> {
    tree.links_at(soul)
        .iter()
        .filter(|e| tree.ty(e).as_str() == BODY_OF)
        .find_map(|e| {
            let (_, [body, _], _, _) = tree.link(e.link)?;
            tree.handle(body)?;
            Some((body, e.link))
        })
}

/// Takes back the body the log has for `soul`, after a restart: whether it has one.
fn takes_back(life: &mut Life, tree: &replica::tree::Tree, soul: Id) -> bool {
    let Some((body, link)) = body_in_log(tree, soul) else {
        return false;
    };
    life.adopt(soul, body, link);
    true
}

/// Whether `body` is alone in a crew and holds the part that crew is on where it stands: nobody waits for it there.
fn holds_alone(tree: &replica::tree::Tree, body: Id) -> bool {
    let members = |end: Id| {
        tree.links_at(end)
            .iter()
            .filter(|e| tree.ty(e).as_str() == replica::activity::MEMBER)
            .map(|e| e.other)
    };
    members(body).any(|crew| {
        let part = tree
            .handle(crew)
            .and_then(|h| tree.node(h))
            .and_then(|n| n.parent());
        let holders = part.and_then(|part| {
            let holds = engine::holds_on(tree, crew);
            sim::activity::carry::grips::holders_of(holds.as_ref(), part)
        });
        members(crew).all(|m| m == body) && holders.is_some_and(|h| h.contains(&body))
    })
}

/// The body an intent drives: the Soul's own, or the one a creator names.
fn body_of(intent: &Intent) -> Result<Id, &'static str> {
    match (intent.actor, intent.body) {
        (Actor::Soul(s), _) => Ok(s),
        (Actor::Creator(_), Some(b)) => Ok(b),
        _ => Err("intent.no-body"),
    }
}

/// One rank of an intent read as a form's act: its verb's form on its target node.
fn candidate(verb: &Name, target: &Option<Target>) -> Result<Candidate, &'static str> {
    match (verb.as_str().split_once(':'), target) {
        (Some((ns, form)), Some(Target::Node(this))) if ns != "souls" => Ok(Candidate {
            this: *this,
            form: form.to_owned(),
        }),
        _ => Err("intent.not-a-form-on-a-node"),
    }
}

/// The act the checkers take for an intent: its verb's form on its target, then each fallback's, in rank order.
/// A walk, a sit or a rise goes to the bodies instead ([`crate::bodies`], I4b); orders are B7's.
fn act_of(intent: &Intent, body: Id, id: u64, cause: Cause) -> Result<Act, &'static str> {
    let mut candidates = vec![candidate(&intent.verb, &intent.target)?];
    for f in &intent.fallbacks {
        candidates.push(candidate(&f.verb, &f.target)?);
    }
    Ok(Act {
        id,
        cause,
        actor: intent.actor,
        body,
        candidates,
        recheck: None,
        pinned: None,
        spot: None,
    })
}

/// A walk or a sit aimed at a described spot (selector 2 of I5's list, E2 #2709): `None` for any other intent, else
/// the act a checker resolves the spot for on its copy, or the spot's refusal by name.
fn spot_of(
    intent: &Intent,
    body: Result<Id, &'static str>,
    id: u64,
    cause: Cause,
) -> Option<Result<Act, &'static str>> {
    let target @ Target::Selector(SPOT, _) = intent.target.as_ref()? else {
        return None;
    };
    let sit = match intent.verb.as_str().split_once(':') {
        Some((ns, "sit")) if ns != "souls" => true,
        Some((ns, "walk")) if ns != "souls" => false,
        _ => return None,
    };
    Some(Spot::read(target).map_err(|r| r.name).and_then(|spot| {
        Ok(Act {
            id,
            cause,
            actor: intent.actor,
            body: body?,
            candidates: Vec::new(),
            recheck: None,
            pinned: None,
            spot: Some(Box::new(SpotAct {
                sit,
                spot,
                resolved: None,
            })),
        })
    }))
}

/// One rank of a sit list that holds a sit by kind (#3178): a form on a node, or the kind's selector, whose seat is
/// bound at its turn ([`Clock::start_ranked`]); or a bare act word (#7290), a form named with no target, which goes to
/// the nearest thing that offers it and whose own start admits the body.
enum Rank {
    Named(Id, String),
    Kind(Selector),
    Offered(String),
}

/// Keeps of each body's newest intent taken (#8276) only what a list may still read: none with no list open, else
/// those from the oldest list's blocked tick on, of bodies still here.
fn keep_taken(taken: &mut BTreeMap<Id, (Id, i64)>, oldest: Option<i64>, here: impl Fn(Id) -> bool) {
    match oldest {
        None => taken.clear(),
        Some(t) => taken.retain(|b, (_, at)| *at >= t && here(*b)),
    }
}

/// How far an act that names several alternatives has got (#8276), kept with its open intent: which is started next,
/// and why each before it failed. Not logged, as no open intent is: after a restart the list sent again begins anew.
#[derive(Default)]
struct Listed {
    next: usize,
    failed: Vec<(Candidate, Refusal)>,
    /// The tick the last of them ended blocked in.
    blocked: i64,
}

impl Listed {
    /// The whole list's refusal, once a walk of it was blocked and none is left: the first alternative's reason and
    /// words, then each other by its form and thing with its reason, the first's words cut to make room.
    fn refusal(&self) -> Option<Refusal> {
        let ((_, first), others) = self.failed.split_first()?;
        let others: Vec<String> = others
            .iter()
            .map(|(c, r)| {
                format!(
                    "{} {}: {}",
                    c.form,
                    replica::world_model::show(c.this),
                    r.name
                )
            })
            .collect();
        let others = match others.is_empty() {
            true => String::new(),
            false => format!("; then tried {}", others.join(", ")),
        };
        // Cut whole clauses only (`; ` apart), so no id or `next:` step is left half said; a first clause longer than
        // the room alone is cut at a word, ending "…".
        let room = replica::intents::DETAIL_MOST.saturating_sub(others.len());
        let mut detail = String::new();
        for clause in first.detail.split("; ") {
            let more = if detail.is_empty() {
                clause.len()
            } else {
                clause.len() + 2
            };
            if detail.len() + more > room {
                if detail.is_empty() {
                    let end = "…";
                    let mut cut = 0;
                    for (at, c) in clause.char_indices() {
                        if at + c.len_utf8() + end.len() > room {
                            break;
                        }
                        if c == ' ' {
                            cut = at;
                        }
                    }
                    if cut > 0 {
                        detail = format!("{}{end}", &clause[..cut]);
                    }
                }
                break;
            }
            if !detail.is_empty() {
                detail.push_str("; ");
            }
            detail.push_str(clause);
        }
        detail.push_str(&others);
        Some(Refusal {
            name: first.name,
            detail: detail.trim_start_matches("; ").to_owned(),
        })
    }
}

/// How many of the nearest things that offer a bare act word are tried, nearest first, before it is refused (#7290).
const OFFERED_TRIES: usize = 8;
/// How many of the nearest things that offer a bare act word its refusal names (#7290).
const OFFERED_NAMED: usize = 3;

/// A bare act word (#7290): a form (`eden:sit`, `eden:eat`) with no target and no fallbacks, which no other reading
/// takes (not a walk or a rise, not one of the engine's own acts, not a set-down): its form's name, else `None`.
fn bare_form(intent: &Intent) -> Option<String> {
    if intent.target.is_some() || !intent.fallbacks.is_empty() {
        return None;
    }
    let verb = intent.verb.as_str();
    if engine::Verb::of(verb).is_some() || verb == crate::setdown::VERB {
        return None;
    }
    match verb.split_once(':') {
        Some((ns, form))
            if ns != "souls" && !matches!(form, "walk" | "rise") && !form.is_empty() =>
        {
            Some(form.to_owned())
        }
        _ => None,
    }
}

/// A sit by kind (#3178) at any rank: a sit (`eden:sit`) aimed at I5's free-slot selector (selector 1, any free slot
/// of a kind in a node), as the head or a fallback of a sit. `None` when no rank is one, or the head is not a sit (a
/// walk, an engine act, another form: read as before), else every rank in order, the head first: a selector, or a
/// form on a node as [`act_of`] reads it; or the first rank's refusal by name (`selector-not-a-record`, ...,
/// `intent.not-a-form-on-a-node`). A selector's seat is then bound for the head's own sit form.
fn kind_sit(intent: &Intent) -> Option<Result<Vec<Rank>, &'static str>> {
    let ranks = std::iter::once((&intent.verb, &intent.target))
        .chain(intent.fallbacks.iter().map(|f| (&f.verb, &f.target)));
    let kind = |verb: &Name, target: &Option<Target>| match (verb.as_str().split_once(':'), target)
    {
        (Some((ns, "sit")), Some(t @ Target::Selector(FREE_SLOT, _))) if ns != "souls" => {
            Some(Selector::read(t).map_err(|r| r.name))
        }
        _ => None,
    };
    let sits = matches!(intent.verb.as_str().split_once(':'), Some((ns, "sit")) if ns != "souls");
    if !sits || !ranks.clone().any(|(v, t)| kind(v, t).is_some()) {
        return None;
    }
    Some(
        ranks
            .map(|(v, t)| match kind(v, t) {
                Some(s) => s.map(Rank::Kind),
                None => candidate(v, t).map(|c| Rank::Named(c.this, c.form)),
            })
            .collect(),
    )
}

/// The world's entry at `now` that takes `link` down at `node`, in the link's own audience; none when it is gone.
fn taken_down(tree: &replica::tree::Tree, node: Id, link: Id, now: Micros) -> Option<Effect> {
    let (_, _, _, audience) = tree.link(link)?;
    Some(Effect {
        envelope: Envelope {
            sequence: 0,
            at: now,
            cause: Cause::World,
            actor: Actor::World,
            audience,
            node,
        },
        body: Body::Changes(vec![ChangeRec {
            change: Change::Unlink { link },
            rest: Rest::new(),
        }]),
        events: None,
        rest: Rest::new(),
    })
}

/// Binds a resolved spot once, at commit (`sim::commit::spot`): a slot is sat in (or walked to), a thing or a point
/// is walked to, as N9's target in the frame of the node it stands in. Refused by the checker's name.
fn bind_spot(s: Box<SpotAct>, body: Id, actor: Actor) -> Result<Asked, String> {
    let r = s
        .resolved
        .ok_or("spot.unresolved")?
        .map_err(|r| r.name.to_owned())?;
    let ask = match (spot::once(&r), s.sit, r.answer) {
        (Bound::Slot { thing, .. }, true, _) | (_, true, Answered::Thing { thing, .. }) => {
            Ask::Sit { thing }
        }
        (Bound::Slot { thing, .. }, false, _) => Ask::Walk {
            node: thing,
            point: None,
            gait: None,
        },
        (Bound::Stand(t), false, _) => Ask::Walk {
            node: t.node,
            point: Some(t.point()),
            gait: None,
        },
        (Bound::Stand(_), true, _) => return Err("spot.not-a-slot".into()),
    };
    Ok(Asked {
        body,
        actor,
        ask,
        fallbacks: Vec::new(),
    })
}

/// How often a set-down is planned again because something came to rest on its spot meanwhile.
const SET_DOWN_AGAIN: u32 = 32;

/// #8926: whether a planned put-down of a thing left on a ride waits half a minute before it is tried again: no place
/// fits, or the thing is one walkers go round (its put needs their maps made again, off the clock, and the clock does
/// not). Only a put written now does not wait.
fn left_tried_again(planned: &R<sim::setdown::SetDown>) -> bool {
    !matches!(planned, Ok(p) if !p.walk)
}

/// Whether refusal `reason` says that something is not there (`thing-missing`, `order-target-gone`, `role-unknown`): all
/// that a request gets for an id that never was, and so for a hidden one (#9226). An id its asker gave is said back in
/// it, so its words name no other thing than those its asker gave ([`Clock::names_only_given`]).
fn says_not_there(reason: &str) -> bool {
    ["missing", "gone", "unknown"]
        .iter()
        .any(|end| reason.ends_with(end))
}

impl Clock {
    fn version(&self) -> Value {
        Version {
            lineage: self.lineage,
            zone: self.zone,
            epoch: self.epoch,
            sequence: self.replica.version(),
        }
        .to_value()
    }

    /// `answer` as its asker is sent it, who gave the ids `given` in its request ([`Clock::given`]).
    fn frame(&self, answer: &Answer, given: &[Id]) -> Vec<u8> {
        debug_assert!(
            self.names_only_given(answer, given),
            "a refusal that says something is not there names a thing nobody asked for: {answer:?}, asked for {given:?}"
        );
        let seated = self.seated_said(answer);
        let answer = seated.as_ref().unwrap_or(answer);
        let unsaid = self.unsaid(answer, given);
        let answer = unsaid.as_ref().unwrap_or(answer);
        encode(&Value::Map(
            [(1, self.version()), (2, answer.to_value())].into(),
        ))
        .unwrap_or_default()
    }

    /// #8122: a Soul's act refused because its own seat holds its legs (`resource-held` by the seat's claim, as the
    /// body's claims word it: [`replica::bodies::by_own`]) says what the Soul can act on: the thing it sits, lies or
    /// stands in, and the rise that frees it. The claims know no thing; the seats do, and every answer is written here.
    /// None for any other refusal, and for a body no seat holds.
    fn seated_said(&self, answer: &Answer) -> Option<Answer> {
        let Answer::Refused {
            actor: Actor::Soul(soul),
            reason,
            detail: Some(words),
            ..
        } = answer
        else {
            return None;
        };
        let by_seat = replica::bodies::by_own(&sim::slots::seated_shape().name);
        // The claims' words end the hold's name with "; ": the seat's whole name, not one that only begins with it.
        if reason.as_str() != "resource-held" || !words.contains(&format!("{by_seat}; ")) {
            return None;
        }
        // A world with no lives keeps a Soul's body under the Soul's own id ([`body_of`]).
        let body = match &self.life {
            Some(l) => l.life.body_of(*soul)?,
            None => *soul,
        };
        let b = self.bodies.as_ref()?;
        let words = crate::needs::legs_held(&b.slots, body, b.runner.now)?;
        let mut out = answer.clone();
        if let Answer::Refused { detail, .. } = &mut out {
            *detail = said(reason.as_str(), &words);
        }
        Some(out)
    }

    /// Whether a Soul's refusal that says something is not there names only ids that Soul gave, or its own (#9226). With
    /// another in its words, a holder's or a support's, an asker that sent its guesses along would have the right one
    /// said back, where every other refusal keeps a hidden id from it.
    fn names_only_given(&self, answer: &Answer, given: &[Id]) -> bool {
        let Answer::Refused {
            actor: Actor::Soul(soul),
            reason,
            detail: Some(words),
            ..
        } = answer
        else {
            return true;
        };
        let own = self.life.as_ref().and_then(|l| l.life.body_of(*soul));
        !says_not_there(reason.as_str())
            || crate::closed::says_only(words, given.iter().copied().chain([*soul]).chain(own))
    }

    /// #9226: a refusal as its Soul may be told it, where its words or its list of changed nodes name a thing or a body
    /// kept from that Soul ([`crate::closed::Closed::sight`]): the refusal stands, and says "something you cannot see"
    /// for it. None when it names none. The world's own rules read every link and every member; what a Soul is told goes by what its
    /// copy has. Every answer is written here, so no refusal's maker has to ask. An id the Soul gave itself (`given`) is
    /// said back as given: other words for it than an id that never was gets would tell that the thing is there.
    ///
    /// An operator of the site is told what a Soul that nobody shows anything is: its copy has no more either.
    fn unsaid(&self, answer: &Answer, given: &[Id]) -> Option<Answer> {
        let Answer::Refused {
            actor,
            reason,
            detail,
            changed,
            next,
            said: parts,
            ..
        } = answer
        else {
            return None;
        };
        let soul = match actor {
            Actor::Soul(soul) => soul,
            Actor::Creator(id) if replica::operator::is(*id) => id,
            _ => return None,
        };
        let tells = detail.is_some() || !changed.is_empty() || next.is_some();
        if !tells || self.containers.is_empty() {
            return None;
        }
        let tree = self.replica.tree();
        let given = if says_not_there(reason.as_str()) {
            given
        } else {
            &[]
        };
        let hidden = |id: Id| self.closed.hidden_from_soul(tree, id, *soul);
        let words = detail
            .as_deref()
            .and_then(|d| crate::closed::unsaid(tree, &self.containers, d, given, &hidden))
            .and_then(|w| said(reason.as_str(), &w));
        // #9480: a step that names one is not told at all, whoever gave the id.
        let kept = next
            .as_deref()
            .is_some_and(|n| self.closed.step_names_hidden(tree, n, *soul));
        // The parts may say more than the cut words do: one that names such a thing leaves the answer without them.
        let apart = parts.as_deref().is_some_and(|p| {
            crate::closed::unsaid(tree, &self.containers, &p.words(), given, &hidden).is_some()
        });
        if words.is_none() && !kept && !apart && !changed.iter().any(|id| hidden(*id)) {
            return None;
        }
        let mut out = answer.clone();
        if let Answer::Refused {
            detail,
            changed,
            next,
            said: parts,
            ..
        } = &mut out
        {
            if apart || words.is_some() {
                *parts = None;
            }
            if kept {
                *next = None;
            }
            if words.is_some() {
                *detail = words;
            }
            changed.retain(|id| !hidden(*id));
        }
        Some(out)
    }

    /// `words` as everyone may read them, for an entry of the log: they name only what everyone may see (#9226, #3915).
    fn unsaid_to_all(&self, words: &str) -> Option<String> {
        if self.containers.is_empty() {
            return None;
        }
        let tree = self.replica.tree();
        crate::closed::unsaid(tree, &self.containers, words, &[], &|id| {
            self.closed.hidden_from_all(tree, id)
        })
    }

    /// The ids the asker of request `sequence` under `key` gave in it (#9226): those of `intent`, the request as it is
    /// kept, or of the one arriving now where it is answered without it.
    fn given(&self, key: &[u8], sequence: u64, intent: Option<&Value>) -> Vec<Id> {
        let mut out = Vec::new();
        if let Some(i) = intent {
            replica::unnamed::ids(i, &mut |id| out.push(id));
        } else if let Some((k, s, ids)) = &self.arriving
            && k == key
            && *s == sequence
        {
            out.clone_from(ids);
        }
        out
    }

    fn refusal(&self, actor: Actor, sequence: u64, reason: &str) -> Answer {
        Answer::Refused {
            actor,
            sequence,
            reason: name(reason),
            now: self.version(),
            changed: Vec::new(),
            op: None,
            detail: said(reason, ""),
            stand: None,
            next: None,
            said: None,
        }
    }

    /// A refusal with its detail, the words that say why (`together.too-far`: how far apart, how far it reaches).
    fn refused(&self, actor: Actor, sequence: u64, r: &Refusal) -> Answer {
        Answer::Refused {
            actor,
            sequence,
            reason: name(r.name),
            now: self.version(),
            changed: Vec::new(),
            op: None,
            detail: said(r.name, &r.detail),
            stand: None,
            next: None,
            said: None,
        }
    }

    /// #8833: a refusal that may name a place to stand, answered to the Soul of `body`: the place as the answer's
    /// field 9, a fact beside the words that say it, when that Soul may be told it ([`acts::Acts::tells_stand`]); else
    /// neither the field nor the words' clause, only the words that name no place. Judged here, as it is answered, on
    /// the tree as it is now, never kept from when the act began.
    /// #9480: with none, the step the refusal states ([`Told::next`]), as the answer's field 10.
    fn told(&self, actor: Actor, sequence: u64, body: Id, t: &Told) -> Answer {
        let tree = self.replica.tree();
        let Some(p) = &t.place else {
            let mut a = self.refused(actor, sequence, &t.refusal);
            if let Answer::Refused {
                detail, next, said, ..
            } = &mut a
            {
                next.clone_from(&t.next);
                in_parts(t.said.clone(), &t.refusal.detail, detail, said);
            }
            return a;
        };
        let tell = self.forms.tells_stand(tree, p, body);
        let words = if tell { &t.refusal.detail } else { &p.bare };
        Answer::Refused {
            actor,
            sequence,
            reason: name(t.refusal.name),
            now: self.version(),
            changed: Vec::new(),
            op: None,
            detail: said(t.refusal.name, words),
            stand: tell.then_some(p.stand),
            next: None,
            said: None,
        }
    }

    /// An edit's refusal: its name, and the operation that failed by its place in the batch.
    fn edit_refusal(&self, actor: Actor, sequence: u64, r: &Refused) -> Answer {
        Answer::Refused {
            actor,
            sequence,
            reason: name(r.name),
            now: self.version(),
            changed: Vec::new(),
            op: r.op.map(|o| o as u64),
            detail: said(r.name, &r.detail),
            stand: None,
            next: None,
            said: None,
        }
    }

    /// [`Self::edit_refusal`], with the free `spot` of an edit refused for a thing that would stand through another.
    fn no_room(&self, actor: Actor, sequence: u64, r: &Refused, spot: Option<NextStep>) -> Answer {
        let mut answer = self.edit_refusal(actor, sequence, r);
        if let Answer::Refused { next, .. } = &mut answer {
            *next = spot.map(Box::new);
        }
        answer
    }

    /// What goes with the things that `ops` takes away, on the world as it is now ([`crate::went_with`]).
    fn goes_with(&self, ops: &[edit::Op]) -> Option<crate::went_with::Went> {
        let engine = self.engine.as_ref().map(Engine::hand_rules);
        let rules = engine.unwrap_or_else(|| self.forms.forms.rules());
        let tree = self.replica.tree();
        let hidden = |id| self.closed.hidden_from_all(tree, id);
        crate::went_with::of(tree, rules, ops, &hidden)
    }

    /// Records an answer: kept for repeats, logged with the tick, sent after the tick's sync.
    fn answered(
        &mut self,
        key: Vec<u8>,
        sequence: u64,
        id: Option<Id>,
        intent: Option<Value>,
        answer: &Answer,
        (waiters, stamps): (Vec<Reply>, Stamps),
    ) {
        let frame = self.frame(answer, &self.given(&key, sequence, intent.as_ref()));
        self.sequences.answered(&key, sequence, frame.clone());
        // #8311: a reopened act refused before it opened is answered under its id.
        let id = match self.reopening.take() {
            Some((k, s, reopened)) if k == key && s == sequence => id.or(Some(reopened)),
            other => {
                self.reopening = other;
                id
            }
        };
        if let Some(id) = id {
            self.receipts.ended(id);
            self.pending_setdowns.remove(&id);
            self.opened.remove(&id);
        }
        let mut row = BTreeMap::from([
            (1, Value::Bytes(key)),
            (2, Value::Uint(sequence)),
            (4, Value::Bytes(frame.clone())),
        ]);
        if let Some(id) = id {
            row.insert(3, id.to_value());
        }
        if let Some(i) = intent {
            row.insert(5, logged_intent(i));
        }
        self.rows.push(Value::Map(row));
        self.replies.push((waiters, frame, stamps));
    }

    /// [`Clock::answered`], or with `check` (a check-only edit, #8271) to its asker alone: no log row and no kept
    /// answer, so the log stands as if it was never sent (a repeat is checked again). Its intent id, and the ids
    /// reserved for its places, come from its own counter ([`CHECK_IDS`]), never the world's.
    #[allow(clippy::too_many_arguments)]
    fn answered_as(
        &mut self,
        check: bool,
        key: Vec<u8>,
        sequence: u64,
        id: Option<Id>,
        intent: Option<Value>,
        answer: &Answer,
        (waiters, stamps): (Vec<Reply>, Stamps),
    ) {
        if !check {
            return self.answered(key, sequence, id, intent, answer, (waiters, stamps));
        }
        if let Some(id) = id {
            self.receipts.ended(id);
        }
        let frame = self.frame(answer, &self.given(&key, sequence, intent.as_ref()));
        self.replies.push((waiters, frame, stamps));
    }

    /// Hands acts to the thread that tries them (#11555), or says why not.
    fn ask_try(&self, actor: Actor, acts: Vec<Vec<u8>>, again: u64) -> Result<(), &'static str> {
        let Some(tries) = &self.tries else {
            return Err("try.unavailable");
        };
        if self.trying.is_some() {
            return Err("try.busy");
        }
        let ask = crate::tryout::Ask {
            actor,
            acts,
            again,
            version: self.replica.version(),
        };
        tries.send(ask).map_err(|_| "try.unavailable")
    }

    /// Answers the creator whose acts were tried, him alone: nothing of it is logged or kept.
    fn tried(&mut self, told: R<Value>) {
        let Some(t) = self.trying.take() else {
            return;
        };
        let (actor, sequence) = (t.actor, t.sequence);
        let a = match told {
            Ok(told) => Answer::Tried {
                actor,
                sequence,
                told,
            },
            Err(r) => self.refused(actor, sequence, &r),
        };
        self.answered_as(true, t.key, sequence, None, None, &a, (t.waiters, t.stamps));
    }

    /// Withdraw a placement or a lift before answering it. A map already with the checker can arrive later.
    fn stop_put(&mut self, id: Id, now: Micros) {
        if let Some(e) = self.engine.as_mut() {
            e.stop_lift(id);
        }
        if self.pending_setdowns.contains_key(&id)
            && let Some(e) = self.engine.as_mut()
        {
            e.stop_put(id, self.replica.tree(), now);
        }
    }

    /// Ends open act `id` with `answer`.
    fn end(&mut self, id: Id, answer: impl FnOnce(&Clock) -> Answer) {
        let Some(o) = self.open.remove(&id) else {
            return;
        };
        self.walks.remove(&id);
        self.steps.remove(&id);
        // What an edit was sent as is dropped off the clock, however large (#10418).
        if let (Some(a), Some(q)) = (self.asked_edits.remove(&id), &self.edits) {
            // Only the one that is looked at: another that ends in this tick stands in the line, and is passed over there.
            if matches!(q.turns.borrow().waits(id), Some(Some(_))) {
                q.walkers.over(id);
            }
            let _ = q.send(CheckJob::Spent(vec![Box::new(a)]));
        }
        self.chosen.remove(&id);
        self.listed.remove(&id);
        self.in_flight.remove(&(o.key.clone(), o.sequence));
        self.deadlines.close(o.body, id);
        self.down_late.remove(&id);
        self.progress.retain(|p| p.0 != id);
        // A kept leave's row goes with its answer, however the request ends.
        if self.engine.as_ref().is_some_and(|e| e.leave_kept(id)) {
            self.ended_leaves.push(id);
        }
        if let Some(m) = &self.measures {
            if o.stamps.0[2].is_none() {
                m.ended_unchecked(id.counter());
            }
            m.left_tick(id.counter());
        }
        let a = answer(self);
        self.answered_as(
            o.check,
            o.key,
            o.sequence,
            Some(id),
            Some(o.intent),
            &a,
            (o.waiters, o.stamps),
        );
    }

    /// Writes the entry of open move `id`: event `event` with `{1: body, 2: how (once it ended; its name's bytes, since
    /// an event's text is a namespaced name), 3: [x, y, z] µm,
    /// 4: the node of its frame}`, where the body stands or sits. A move started also names the candidate of its ranked
    /// list it took (C14): `5: its rank` (0 the intent's own) and `6: its target`, left out when the target is in a
    /// closed container (#8812: the entry is everybody's). Its cause is the intent, so the receipt finds it.
    fn note(&mut self, id: Id, event: &str, how: Option<&str>, at: Micros) {
        self.note_with(id, event, how, None, at);
    }

    /// [`Clock::note`], with field 7 how far from its target a walk ended, mm, when known (0.133).
    fn note_away(&mut self, id: Id, event: &str, how: Option<&str>, away: Option<u64>, at: Micros) {
        self.away_next = away;
        self.note_with(id, event, how, None, at);
    }

    /// [`Clock::note`], with field 5 the act's deadline, world time µs, when given (C20).
    fn note_with(
        &mut self,
        id: Id,
        event: &str,
        how: Option<&str>,
        due: Option<Micros>,
        at: Micros,
    ) {
        let Some(o) = self.open.get(&id) else { return };
        let mut fields = BTreeMap::from([(1, o.body.to_value())]);
        let tree = self.replica.tree();
        if let Some((rank, target)) = self.bodies.as_mut().and_then(|b| b.took_public(tree, id)) {
            fields.insert(5, Value::Uint(rank as u64));
            if let Some(t) = target {
                fields.insert(6, t.to_value());
            }
        }
        if let Some(h) = how {
            let h = self.unsaid_to_all(h).unwrap_or_else(|| h.to_owned());
            fields.insert(2, Value::Bytes(h.into_bytes()));
        }
        if let Some(d) = due.and_then(|d| u64::try_from(d).ok()) {
            fields.insert(5, Value::Uint(d));
        }
        if let Some(mm) = self.away_next.take() {
            fields.insert(7, Value::Uint(mm));
        }
        if let Some(w) = self.words_next.take() {
            let w = self.unsaid_to_all(&w).unwrap_or(w);
            fields.insert(8, Value::Bytes(w.into_bytes()));
        }
        if let Some(by) = self.held_next.take() {
            fields.insert(11, by.to_value());
        }
        if let Some((act, thing)) = self.act_next.take() {
            fields.insert(12, Value::Bytes(act.into_bytes()));
            fields.insert(13, thing.to_value());
        }
        if let Some((thing, kind)) = self.passage_next.take() {
            fields.insert(9, thing.to_value());
            fields.insert(10, Value::Bytes(passage_word(kind).as_bytes().to_vec()));
        }
        if let Some((node, p)) = self.bodies.as_ref().and_then(|b| b.pose(o.body)) {
            let i = |n: i64| {
                u64::try_from(n).map_or_else(|_| Value::Nint(n.unsigned_abs() - 1), Value::Uint)
            };
            fields.insert(3, Value::Array(vec![i(p.x), i(p.y), i(p.z)]));
            fields.insert(4, node.to_value());
        }
        let effect = Effect {
            envelope: Envelope {
                sequence: self.replica.version(),
                at,
                cause: Cause::Intent(id),
                actor: o.actor,
                audience: Audience::Everyone,
                node: self.replica.header().zone,
            },
            body: Body::Changes(Vec::new()),
            events: Some(vec![Named {
                name: name(event),
                fields,
                changes: Vec::new(),
                rest: BTreeMap::new(),
            }]),
            rest: BTreeMap::new(),
        };
        if let Err(r) = self.write(effect) {
            eprintln!("worldd: a move's entry was not written: {r}");
        }
    }

    /// Keeps `part`, applied to the world, for the tick's record and what follows the world by its parts. Every part the
    /// clock applies comes here, a creator's edit's too, so the closed containers are always those of the world (#9226) and
    /// the creator's history knows who changed what they had edited.
    fn keep_part(&mut self, part: Arc<Part>) {
        self.containers
            .applied(&self.closed, self.replica.tree(), &part);
        self.history.saw(&part);
        let silent_from = self.taking_part.reads(self.replica.tree(), &part);
        self.silent_from.extend(silent_from);
        self.parts.push(part);
    }

    /// Applies one entry the world writes itself (a move's, or words', V1b), indexed for receipts and logged with the
    /// tick.
    fn write(&mut self, effect: Effect) -> R<()> {
        self.write_all(vec![effect])
    }

    /// Applies entries the world writes itself as one part, whole or not at all, each numbered in turn from the
    /// replica's version.
    fn write_all(&mut self, effects: Vec<Effect>) -> R<()> {
        let changes = effects
            .iter()
            .any(|e| !matches!(&e.body, Body::Changes(c) if c.is_empty()));
        let p = applied(&mut self.replica, effects)?;
        self.unsealed |= changes;
        self.receipts.index(&p.effects);
        self.effects.extend(p.effects.iter().cloned());
        self.keep_part(Arc::new(p));
        Ok(())
    }

    /// Writes the world's own entries (its utterances, its sky), each envelope's sequence set in turn, as one part
    /// applied to the world and logged with the tick. A part the world refuses is not written, and is named.
    fn write_own(&mut self, effects: Vec<Effect>, what: &str) {
        if let Err(r) = self.try_own(effects) {
            eprintln!("worldd: {what} was not written: {r}");
        }
    }

    /// Raises the time of each of `effects`, about to be written, to the latest this tick's entries already have, and to
    /// the one before it: the world's time in the log never runs back (#5730, #10251). A reader of a minute of the past
    /// refuses the whole minute for one entry that does.
    fn never_back(&self, effects: &mut [Effect]) {
        let written = self.effects.iter().map(|e| e.envelope.at);
        let mut floor = written.max().unwrap_or(Micros::MIN);
        for e in effects {
            e.envelope.at = e.envelope.at.max(floor);
            floor = e.envelope.at;
        }
    }

    /// [`Clock::write_own`], the refusal handed back. A seat move, or the ladder's record, has the time of the bodies'
    /// step it began in, a tick before what the tick's acts already wrote (#10251): [`Clock::never_back`].
    fn try_own(&mut self, mut effects: Vec<Effect>) -> R<()> {
        self.never_back(&mut effects);
        let first = self.replica.version();
        let effects: Vec<Value> = effects
            .into_iter()
            .zip(first..)
            .map(|(mut e, sequence)| {
                e.envelope.sequence = sequence;
                e.to_value()
            })
            .collect();
        let v = Value::Map(BTreeMap::from([
            (1, Value::Bytes(self.replica.header().hash().to_bytes())),
            (2, Value::Array(effects)),
        ]));
        let part = encode(&v)
            .map_err(|e| Refusal {
                name: "encoding",
                detail: e.to_string(),
            })
            .and_then(|b| Part::read(&b));
        self.own_part(part?)
    }

    /// [`Clock::try_own`] for the motion samples and transfers [`motion_effects`] builds (0.132 scaling, #1960): the
    /// same part, its bytes encoded once and not decoded again ([`Part::of_effects`]), since those effects read back
    /// as themselves. At 500 walking Souls the decode was most of the bodies phase's largest cost.
    fn try_own_motion(&mut self, effects: Vec<Effect>) -> R<()> {
        let first = self.replica.version();
        let effects = effects
            .into_iter()
            .zip(first..)
            .map(|(mut e, sequence)| {
                e.envelope.sequence = sequence;
                e
            })
            .collect();
        let part = Part::of_effects(self.replica.header().hash().to_bytes(), effects)?;
        self.own_part(part)
    }

    /// Applies the world's own part `p` and keeps it for the tick's record and frozen copy; refused, nothing changes.
    fn own_part(&mut self, p: Part) -> R<()> {
        self.replica.apply(&p)?;
        self.unsealed = true;
        self.effects.extend(p.effects.iter().cloned());
        self.keep_part(Arc::new(p));
        Ok(())
    }

    /// The bodies' motion on their nodes, at step 3 (#3799): each sample [`Bodies::motion`] gives, world-caused, in the node's
    /// audience, after a change of parent (T1's leave and arrive inside the zone) when its frame changed. One part for
    /// the tick; when the world refuses it, each body's in a part of its own, a refused one named.
    fn write_motion(&mut self, now: Micros) {
        let Some(b) = self.bodies.as_mut() else {
            return;
        };
        let samples = b.motion(self.replica.tree());
        if samples.is_empty() {
            return;
        }
        let all = motion_effects(self.replica.header(), self.replica.version(), now, &samples);
        if self.try_own_motion(all).is_ok() {
            return;
        }
        for s in samples {
            let one = motion_effects(
                self.replica.header(),
                self.replica.version(),
                now,
                std::slice::from_ref(&s),
            );
            if let Err(r) = self.try_own_motion(one) {
                eprintln!(
                    "worldd: {}'s motion was not written: {r}",
                    replica::world_model::show(s.handoff.node)
                );
            }
        }
    }
}

/// `walk.stopped-short`'s words (#5619 A4): its next must be able to change something. The walk was already sent
/// again from where it stood, its place let go between sends (#5808), so the same walk ends the same way; a walk to
/// another point moves it, and its place with it. Whole within an answer's [`replica::intents::DETAIL_MOST`] bytes.
///
/// #8513: `thing` is given for a walk to a thing whose place had changed when the walk came to where it was last sent
/// and that was not sent on again: how far from the thing the body stands now, mm, when both are in one frame. Its
/// words say only that, with no count, and name nobody and no place.
fn stopped_short_detail(mm: u64, by: HeldOff, thing: Option<Option<u64>>) -> String {
    if let Some(away) = thing {
        let far = away.map_or_else(String::new, |mm| format!(" {mm} mm from it"));
        return format!(
            "stopped{far}: it had moved again when the walk came to where it was sent; next: look for where it is \
             now, then walk to it again once it is at rest"
        );
    }
    if by == HeldOff::Wall {
        return format!(
            "stopped {mm} mm short of where it was sent: that is behind a wall or in another room, and no free \
             place there can be walked to now; next: look for a door to it, or walk again once others have left"
        );
    }
    format!(
        "stopped {mm} mm short of the point it was sent to: no way nearer it that this body can walk (ground it \
         cannot stand on, or bodies in the way); walking there again changes nothing; next: walk to another point \
         first, or choose another point"
    )
}

/// A checkpoint sealed on the clock thread and not yet handed to its writer (#5739): what
/// [`Checkpoints::take_sealed`] takes.
struct Unsynced {
    sealed: replica::tree::Sealed,
    version: Version,
    record: u64,
    at: sim::log::At,
    minter: Minter,
    carry: Vec<u8>,
}

impl Unsynced {
    fn hand(self, c: &mut Checkpoints) {
        let resume = Some((self.at, &self.minter));
        if let Err(e) = c.take_sealed(self.sealed, self.version, self.record, resume, &self.carry) {
            not_taken(&e);
        }
    }
}

/// #5634: on the clock thread, and a full disk's: never held up by the print.
fn not_taken(e: &Refusal) {
    crate::said::err(format!("worldd: a checkpoint was not taken: {e}"));
}

// Diagnostic only: enabled on the I/O threads, never by the deterministic clock. No payload or actor id leaves.
fn delivery_trace(enabled: bool, stage: &str, frame: &[u8], outcome: &str) {
    if !enabled {
        return;
    }
    let Ok(d) = decode(frame) else { return };
    let Value::Map(m) = d.value else { return };
    let Some(Value::Map(a)) = m.get(&2) else {
        return;
    };
    let (Some(actor), Some(Value::Uint(sequence)), Some(Value::Uint(kind))) =
        (a.get(&1), a.get(&2), a.get(&3))
    else {
        return;
    };
    let Ok(actor) = encode(actor) else { return };
    let actor = replica::encode::to_hex(&replica::ids::sha256(&actor));
    let version = match m.get(&1) {
        Some(Value::Array(v)) => v.last().and_then(|v| match v {
            Value::Uint(n) => Some(*n),
            _ => None,
        }),
        _ => None,
    };
    eprintln!(
        "worldd: join-delivery stage={stage} actor-hash={actor} sequence={sequence} kind={kind} version={version:?} outcome={outcome}"
    );
}

/// The auditor's printer (#3422): each line the clock queued, in the `worldd: audit: Fault { … }` form (souls#7956: one a
/// fault name a pass, the first found, with ` (N <name> this pass)` when there were more), and after
/// any line the clock dropped while this thread was behind, how many. A line that says what the pass before said is not
/// written again ([`Unchanged`], #11380): a fault that stands is written once, and again when it changes. A blocked
/// stderr holds this thread, and the process's stderr lock with it. A write that fails is passed over, so this thread
/// outlives a closed stderr. A drop happens only while the queue is full, so a line read after it always says it.
fn print_audit(faults: Receiver<(u64, Counted)>) {
    let mut said = 0;
    let mut said_last = Unchanged::default();
    for (pass, f) in faults {
        if said_last.news(pass, &f) {
            let _ = writeln!(std::io::stderr().lock(), "worldd: audit: {f}");
        }
        AUDIT.printed();
        let dropped = AUDIT.drops();
        if dropped > said {
            let _ = writeln!(
                std::io::stderr().lock(),
                "worldd: audit: {} fault lines dropped while the printer was behind ({dropped} in all, {} queued at most)",
                dropped - said,
                AUDIT.limit_now()
            );
            said = dropped;
        }
    }
}

/// The answers thread: each tick's records appended and on the disk before its answers leave, then the part handed to
/// the view tier. A log that fails stops it for good: nothing is answered that is not on the disk.
// Each argument is one consumer of the durable tick (views, follower, served feed, sync thread); a struct would only
// rename them.
#[allow(clippy::too_many_arguments)]
fn answer_loop<S: Storage + 'static>(
    mut log: Log<S>,
    ticks: Receiver<Tick>,
    batch_bytes: u64,
    tier: Option<Arc<Tier>>,
    measures: Option<Arc<Measures>>,
    synced: Option<Sender<Synced>>,
    progress: Option<(
        Arc<std::sync::atomic::AtomicI64>,
        Arc<std::sync::atomic::AtomicI64>,
    )>,
    served: Option<crate::views::served::Feed>,
    mut follow: Option<Offer>,
    syncs: Sender<ToSync>,
    text: Arc<Store>,
    halted: Option<Box<dyn FnOnce(String) + Send>>,
    lockstep: bool,
) {
    let trace = std::env::var_os("SOULS_JOIN_DELIVERY_TRACE").is_some_and(|v| v == "1");
    // Lockstep: the answer frames sent since the last report, handed to the next (`Ran::answered`).
    let mut answered: Vec<Vec<u8>> = Vec::new();
    // A failed log or text store ends the thread for good (`sim::log` rule 6), said by name and handed to `halted`.
    let mut halted = halted;
    let mut halt = |why: String| {
        // #5634: never held up by the print, so `halted` always runs.
        crate::said::err(format!("worldd: {why}, nothing more is answered"));
        if let Some(h) = halted.take() {
            h(why);
        }
    };
    let mut k = 0u64;
    let mut give_back = GiveBack::default();
    // The ticks handed over by now are one batch (#4134): its words and then its records go to the disk with one wait
    // each, so a busy disk delays the answers by a sync or two, not by a sync per tick. Records are appended, and
    // answers sent, in tick order. A batch stops at `batch_bytes` ([`BATCH_BYTES`]): after a stall, the thousands of ticks that waited
    // go to the disk a few MB at a time, so their copies (the log's, the views', the stream's) are made for one batch
    // at once, never for all of them.
    // #6893: how far the world got, said to `synced`'s reader (Config::synced_to): a batch's newest tick once its
    // records are sent; with no tick waiting, the clock's newest tick (one with no record sends none here).
    let mut next: Option<Tick> = None;
    loop {
        let first = match next.take() {
            Some(t) => t,
            None if progress.is_none() => match ticks.recv() {
                Ok(t) => t,
                Err(_) => break,
            },
            None => match ticks.recv_timeout(PROGRESS_EVERY) {
                Ok(t) => t,
                Err(RecvTimeoutError::Timeout) => {
                    if let Some(p) = &progress {
                        pass_progress(p, &ticks, &mut next, None);
                    }
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => break,
            },
        };
        let mut bytes = first.size;
        let mut batch = vec![first];
        while bytes < batch_bytes
            && let Ok(t) = ticks.try_recv()
        {
            bytes += t.size;
            batch.push(t);
        }
        let keys = k..k + batch.len() as u64;
        k = keys.end;
        if let Some(m) = &measures {
            for (key, t) in keys.clone().zip(&batch) {
                m.queues[measures::LOG].enter(key, t.handed.unwrap_or_else(measures::steady_us));
            }
        }
        // The batch's words first: the clock queued them and went on; the log takes no reference before the words it
        // names are on the disk. A failed text store is final, as a failed log is.
        let words = batch.iter().map(|t| t.words).max().unwrap_or(0);
        if words > 0
            && let Err(e) = text.wait(words)
        {
            halt(format!("the text store failed: {e}"));
            return;
        }
        let mut last = None;
        let mut done = Vec::with_capacity(batch.len());
        for mut t in batch {
            let mut appended = Vec::new();
            let mut durable_part = None;
            for (k, bytes) in [t.inputs.take(), t.record.take()].into_iter().enumerate() {
                let Some(bytes) = bytes else { continue };
                // Parts only (not the recorder's input records) go to the view tier and to what follows the world.
                let part = k == 1;
                let copy = (part && tier.is_some()).then(|| bytes.clone());
                let kept = (part && follow.is_some()).then(|| bytes.clone());
                let sent = synced.as_ref().map(|_| bytes.clone());
                if part && served.is_some() {
                    durable_part = Some(bytes.clone());
                }
                match log.append(bytes) {
                    Ok(n) => {
                        last = Some(n);
                        if let (Some(tier), Some(b)) = (&tier, copy) {
                            tier.offer(n, b);
                        }
                        if let (Some(f), Some(b)) = (follow.as_mut(), kept) {
                            f(n, b);
                        }
                        if let Some(b) = sent {
                            appended.push(Synced {
                                record: n,
                                bytes: b,
                                input: k == 0,
                            });
                        }
                    }
                    Err(e) => {
                        halt(format!("the log failed: {e}"));
                        return;
                    }
                }
            }
            if trace {
                for (_, frame, _) in &t.replies {
                    delivery_trace(trace, "log-wait", frame, "appended");
                }
            }
            done.push((t, appended, durable_part));
        }
        if let Some(n) = last
            && let Err(e) = log.wait_durable(n + 1)
        {
            halt(format!("the log failed: {e}"));
            return;
        }
        let batch_to = done.iter().filter_map(|(t, _, _)| t.to).max();
        for (key, (t, appended, durable_part)) in keys.zip(done) {
            if trace {
                for (_, frame, _) in &t.replies {
                    delivery_trace(trace, "log-durable", frame, "ready");
                }
            }
            if let Some(tx) = &synced {
                for s in appended {
                    let _ = tx.send(s);
                }
            }
            if let (Some(v), Some(r)) = (&served, durable_part) {
                v.record_with(r, t.placed);
            }
            // The sync thread's copy takes the tick once it is on the disk, before its answers leave (C16).
            // As their stored bytes: the sync thread reads them back, off this thread (#5707).
            if !t.parts.is_empty() {
                let _ = syncs.send(ToSync::Parts(t.parts));
            }
            let synced = measures.as_ref().map(|_| measures::steady_us());
            for (waiters, frame, mut stamps) in t.replies {
                let frame = match &measures {
                    Some(m) => {
                        stamps.0[3] = t.started;
                        stamps.0[4] = t.handed;
                        stamps.0[5] = synced;
                        stamps.0[6] = Some(measures::steady_us());
                        measures::with_block(frame, &m.answered(&stamps))
                    }
                    None => frame,
                };
                for w in waiters {
                    let sent = w.send(frame.clone());
                    delivery_trace(
                        trace,
                        "reply-channel",
                        &frame,
                        if sent.is_ok() { "queued" } else { "closed" },
                    );
                }
                if lockstep {
                    answered.push(frame);
                }
            }
            for (waiters, frame) in t.bare {
                for w in waiters {
                    let _ = w.send(frame.clone());
                }
            }
            if let Some((done, mut ran)) = t.ran {
                ran.answered = std::mem::take(&mut answered);
                let _ = done.send(ran);
            }
            if let Some(m) = &measures {
                m.queues[measures::LOG].leave(key);
                m.log_waiting.answered(t.size);
            }
        }
        let left = measures.as_ref().map_or(0, |m| m.log_waiting.bytes());
        give_back.after_batch(bytes, left);
        if let Some(p) = &progress {
            pass_progress(p, &ticks, &mut next, batch_to);
        }
    }
}

/// #6893: how far the world has handed its records once the tick at `now` is: every record stamped before `now`. Not
/// the tick's end: a timer fires in the first tick at or after its due time and its entries keep that time (#3991,
/// #5730), so the next tick still writes entries stamped in (`now`, `now` + tick]; the sky's and loose things' are
/// stamped at or after `now` too. Said as the tick's end, a stream cut on it (PublicWriter::reached) found such a
/// record late for a half second it had already written.
pub(crate) const fn handed_after(now: Micros) -> Micros {
    now
}

/// #6893: how often the answers thread, with no tick to take, says how far the clock got (Config::synced_to).
const PROGRESS_EVERY: Duration = Duration::from_millis(10);

/// How far the clock's newest tick has handed ([`handed_after`]), and [`Config::synced_to`].
type SyncedProgress = (
    Arc<std::sync::atomic::AtomicI64>,
    Arc<std::sync::atomic::AtomicI64>,
);

/// #6893: after a batch (`to`, what its newest tick has handed, its records sent) or a wait with no tick: raises `synced_to` to
/// what every record sent covers. The clock's mark only when no tick waits, read before the queue is looked at, so
/// a tick the clock sent before raising it is never passed; a tick found waiting is kept in `next` for the next batch.
fn pass_progress(
    progress: &SyncedProgress,
    ticks: &Receiver<Tick>,
    next: &mut Option<Tick>,
    to: Option<Micros>,
) {
    use std::sync::atomic::Ordering;
    let (ticked, synced_to) = progress;
    if let Some(to) = to {
        synced_to.fetch_max(to, Ordering::Release);
    }
    if next.is_some() {
        return;
    }
    let clock = ticked.load(Ordering::Acquire);
    match ticks.try_recv() {
        Ok(t) => *next = Some(t),
        Err(_) => {
            synced_to.fetch_max(clock, Ordering::Release);
        }
    }
}

/// The most bytes of waiting ticks one batch takes to the disk (see [`answer_loop`]).
const BATCH_BYTES: u64 = 8 << 20;
/// A backlog this big, once answered, gives its memory back to the system.
const GIVE_BACK_PAST: u64 = 64 << 20;
/// At most one give-back in this time.
const GIVE_BACK_EVERY: std::time::Duration = std::time::Duration::from_secs(60);

/// After the disk was behind (#5482's way, for a backlog): the ticks that waited are freed once answered, but glibc
/// keeps the pages, so a world that waited out a stall stayed that much bigger for good. Once a backlog of at least
/// [`GIVE_BACK_PAST`] is answered down to one batch, [`TRIM`] on its own thread returns the free pages, at most once
/// a minute; it changes no world state and never runs on the clock's thread.
#[derive(Default)]
struct GiveBack {
    /// The biggest backlog since the last give-back, bytes.
    most: u64,
    last: Option<std::time::Instant>,
}

impl GiveBack {
    /// A batch of `took` bytes answered, `left` bytes still waiting.
    // Paced on the machine's clock, never the world's: it times only when memory is given back.
    #[allow(clippy::disallowed_methods)]
    fn after_batch(&mut self, took: u64, left: u64) {
        self.most = self.most.max(took + left);
        if self.most < GIVE_BACK_PAST
            || left > BATCH_BYTES
            || self.last.is_some_and(|t| t.elapsed() < GIVE_BACK_EVERY)
        {
            return;
        }
        let Some(trim) = TRIM.get().copied() else {
            return;
        };
        let backlog = self.most;
        self.most = 0;
        self.last = Some(std::time::Instant::now());
        if let Err(e) = thread::Builder::new()
            .name("give-back".into())
            .spawn(move || {
                let t = std::time::Instant::now();
                trim();
                crate::said::out(format!(
                    "memory: a backlog of {} MB answered; its free memory given back in {} ms",
                    backlog >> 20,
                    t.elapsed().as_millis()
                ));
            })
        {
            crate::said::err(format!(
                "memory: a backlog's memory not given back: no thread: {e}"
            ));
        }
    }
}

/// How the process gives free memory back to the system (`malloc_trim(0)` under glibc), set by `worldd serve`; with
/// none set, a backlog's memory is not given back.
pub static TRIM: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();

/// Whether a tick is among `records`, those of a world's log. With none there, and no checkpoint, the world is starting
/// for the first time.
pub fn ticked(records: &[Vec<u8>]) -> bool {
    // From the end: the first record is the world's import, by far the longest.
    records
        .iter()
        .rev()
        .any(|r| !recorder::is_input(r) && Part::read(r).is_ok_and(|p| p.rest.contains_key(&TICK)))
}

/// What a restart reads back from the log besides the tree: each body's last pose off a link and the last tick logged.
fn read_back(part: &Part, placed: &mut Placed, held: &mut HeldFrom, last: &mut Option<i64>) {
    if let Some(Value::Array(rows)) = part.rest.get(&BODIES) {
        // A row on a link (FOR-FABLE 8) is where a body was on a stair or a ladder: a restart stands it where its last
        // row off the link has it.
        for (id, pose, stance) in rows
            .iter()
            .filter(|r| !bodies::on_link(r))
            .filter_map(bodies::read_row)
        {
            placed.insert(id, (pose, stance));
            held.remove(&id);
        }
        // #7265: the place a body moving over moves from, from its row's fourth item; a later row without it ends it.
        for r in rows.iter().filter(|r| !bodies::on_link(r)) {
            if let (Some((id, _, _)), Some(k)) = (bodies::read_row(r), bodies::read_from(r)) {
                held.insert(id, k);
            }
        }
    }
    if let Some(Value::Uint(n)) = part.rest.get(&TICK) {
        *last = Some(i64::try_from(*n).unwrap_or(i64::MAX));
    }
}

fn time(e: replica::time::TimeRefusal) -> Refusal {
    Refusal {
        name: "time",
        detail: e.name().to_string(),
    }
}

fn applied(replica: &mut Replica, mut effects: Vec<Effect>) -> R<Part> {
    for (k, e) in effects.iter_mut().enumerate() {
        e.envelope.sequence = replica.version() + k as u64;
    }
    let v = Value::Map(BTreeMap::from([
        (1, Value::Bytes(replica.header().hash().to_bytes())),
        (
            2,
            Value::Array(effects.iter().map(Effect::to_value).collect()),
        ),
    ]));
    encode(&v)
        .map_err(|e| Refusal {
            name: "encoding",
            detail: e.to_string(),
        })
        .and_then(|b| Part::read(&b))
        .and_then(|p| replica.apply(&p).map(|()| p))
}

/// The key of a frame to the gateway that carries Souls' wind-down words (#3784; gatewayd's `world_link` reads it):
/// `{30: [[grant bytes, word], ..]}`, sent only on a connection that asked with [`states_ask`]; the grant `soul-<scope hex>-<counter>` as the tokens file writes it, the word
/// `idle`, `zombie`, `asleep` or `awake`.
pub const STATES: u64 = 30;

/// The frame a gateway sends to be told the Souls' words: `{30: []}`.
pub fn states_ask() -> Vec<u8> {
    encode(&Value::Map(BTreeMap::from([(
        STATES,
        Value::Array(Vec::new()),
    )])))
    .unwrap_or_default()
}

/// A frame of Souls' words ([`STATES`]).
pub fn states_frame(words: &[(Id, &str)]) -> Vec<u8> {
    let rows = words
        .iter()
        .filter_map(|(soul, word)| {
            let grant = format!(
                "soul-{}-{}",
                replica::encode::to_hex(&soul.scope().0),
                soul.counter()
            );
            Some(Value::Array(vec![
                Value::Bytes(grant.into_bytes()),
                Value::Text(Name::new(word)?),
            ]))
        })
        .collect();
    encode(&Value::Map(BTreeMap::from([(STATES, Value::Array(rows))]))).unwrap_or_default()
}

/// Serves one connection of the gateway's local socket (I1's framing: a 4-byte big-endian length, then that many
/// bytes): each intent read goes through `world`'s door (stamped there, O4), each answer goes back on the same
/// connection, in the order sent. Once the connection has ended, a gateway's answers still to come (a walk it sent
/// that ends after a gateway restart) are handed to its next connection ([`crate::handover`]).
pub fn serve(world: Door, mut stream: UnixStream) {
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    let trace = std::env::var_os("SOULS_JOIN_DELIVERY_TRACE").is_some_and(|v| v == "1");
    let Ok(mut out) = stream.try_clone() else {
        return;
    };
    let (reply, answers) = channel::<Vec<u8>>();
    let ask = states_ask();
    let handover = world.handover.clone();
    let n = handover.connection();
    // Ended: the gateway's end closed, or a write to it failed. A gateway's: it sent the handover's ask.
    let ended = Arc::new(AtomicBool::new(false));
    let gateway = Arc::new(AtomicBool::new(false));
    {
        let (ended, gateway, handover) = (ended.clone(), gateway.clone(), handover.clone());
        // The writer lives while anything may still answer on this connection (an open act's waiter), so what comes
        // after the end is handed on rather than lost.
        let answering = sim::threads::for_one("gateway-answers", move || {
            for frame in answers {
                if !ended.load(SeqCst) {
                    delivery_trace(trace, "native-write-start", &frame, "ready");
                    let len = u32::try_from(frame.len()).unwrap_or(u32::MAX).to_be_bytes();
                    if out.write_all(&len).is_ok() && out.write_all(&frame).is_ok() {
                        delivery_trace(trace, "native-write", &frame, "sent");
                        continue;
                    }
                    delivery_trace(trace, "native-write", &frame, "failed");
                    ended.store(true, SeqCst);
                    handover.ended(n);
                }
                if gateway.load(SeqCst) {
                    handover.hand_on(n, frame);
                }
            }
        });
        if !answering {
            return;
        }
    }
    // #5378: a connection that told presence takes it with it when it ends.
    let told = AtomicBool::new(false);
    let end = || {
        ended.store(true, SeqCst);
        handover.ended(n);
        if told.load(SeqCst) {
            let _ = world.events.send(Event::PresenceEnded(n));
        }
    };
    loop {
        let mut len = [0u8; 4];
        if stream.read_exact(&mut len).is_err() {
            return end();
        }
        let len = u32::from_be_bytes(len) as usize;
        // A creator's bulk edit (#3695) is the largest frame the gateway hands on; `Intent::read` keeps every other
        // intent to the frame limit.
        if len > BULK_MOST as usize {
            return end();
        }
        let mut bytes = vec![0u8; len];
        if stream.read_exact(&mut bytes).is_err() {
            return end();
        }
        if bytes == crate::handover::ask() {
            gateway.store(true, SeqCst);
            handover.asked(n, &reply);
            continue;
        }
        // #3784: a gateway with a directory asks to be told the Souls' wind-down words, now and on each change. They
        // go through a queue of their own that ends with the connection, so the world stops telling an ended one.
        if bytes == ask {
            let (words, told) = channel::<Vec<u8>>();
            let (to, ended) = (reply.clone(), ended.clone());
            let telling = sim::threads::for_one("gateway-states", move || {
                for f in told {
                    if ended.load(SeqCst) || to.send(f).is_err() {
                        return;
                    }
                }
            });
            if !telling {
                return end();
            }
            if world.events.send(Event::States(words)).is_err() {
                return end();
            }
            continue;
        }
        sim::threads::served();
        // #5378: the gateway's word of whose clients are connected; it answers nothing.
        if let Some((rows, whole)) = crate::away::read_frame(&bytes) {
            told.store(true, SeqCst);
            if world.events.send(Event::Presence(n, rows, whole)).is_err() {
                return end();
            }
            continue;
        }
        if !world.arrive(bytes, reply.clone()) {
            return end();
        }
    }
}

fn io(e: std::io::Error) -> Refusal {
    Refusal {
        name: "thread",
        detail: e.to_string(),
    }
}

/// The world's cancel, at `now`, of the standing order `o`.
fn cancel_of(o: &sim::orders::Order, now: Micros) -> Intent {
    Intent {
        actor: o.actor,
        verb: Name::new(replica::intents::CANCEL).unwrap_or_else(|| unreachable!("a name")),
        target: None,
        parameters: BTreeMap::new(),
        sequence: o.sequence.saturating_add(1),
        basis: o.source.basis.clone(),
        expiry: now.saturating_add(60_000_000),
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: Some(o.sequence),
        body: None,
        reflex: false,
    }
}

/// The bodies holding something now (#7756): the current members of each activity (`groups`) its contacts name, while
/// they are not released. Membership alone holds nothing; a released contact stays in the tree for the page, and a
/// contact can outlive its member: neither keeps a body from being stepped aside.
fn actual_holders(tree: &replica::tree::Tree, groups: &[(Id, Vec<Id>)]) -> BTreeSet<Id> {
    let mut holders = BTreeSet::new();
    for (activity, members) in groups {
        // #9096: read as B18 reads a crew's holders ([`grips::holders_of`]), on the load its holds are on.
        if let Some(holds) = engine::holds_on(tree, *activity)
            && let Some(on) = sim::activity::carry::grips::holders_of(Some(&holds), holds.load)
        {
            holders.extend(on.into_iter().filter(|b| members.contains(b)));
        }
    }
    holders
}

#[cfg(test)]
mod read_back_tests;

#[cfg(test)]
mod tests;

/// The world's entry for a still body it stepped aside for a walker whose only way it blocked (0.132 A2-3): the
/// world is its actor, on the body moved, with a `souls:made-way` event naming the body (1), the walker (2), and
/// where it stood and where it is going (3, 4: `[x, y, z]` µm, its node's frame). The steps are its motion.
fn made_way_entry(at: Micros, walker: Id, body: Id, from: Vec3, to: Vec3) -> Effect {
    let point = |p: Vec3| {
        let i = |n: i64| {
            u64::try_from(n).map_or_else(|_| Value::Nint(n.unsigned_abs() - 1), Value::Uint)
        };
        Value::Array(vec![i(p.x), i(p.y), i(p.z)])
    };
    Effect {
        envelope: Clock::own(body, at),
        body: Body::Changes(Vec::new()),
        events: Some(vec![Named {
            name: name(MADE_WAY),
            fields: BTreeMap::from([
                (1, body.to_value()),
                (2, walker.to_value()),
                (3, point(from)),
                (4, point(to)),
            ]),
            changes: Vec::new(),
            rest: Rest::new(),
        }]),
        rest: Rest::new(),
    }
}

/// The event of a still body the world stepped aside ([`made_way_entry`]).
pub const MADE_WAY: &str = "souls:made-way";

#[cfg(test)]
mod made_way_tests;

#[cfg(test)]
mod standing_order_carry_tests;

#[cfg(test)]
mod no_brick_tests;

#[cfg(test)]
mod state_hash_kept_tests;

#[cfg(test)]
mod commit_verdict_tests;

#[cfg(test)]
#[path = "../tests/setdown_restart/mod.rs"]
mod setdown_restart_tests;

#[cfg(test)]
#[path = "../tests/pending_lift_callback/mod.rs"]
mod pending_lift_callback_tests;
