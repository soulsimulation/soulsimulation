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

mod check_jobs;
mod check_times;
mod owed_map;
pub(crate) mod several;
mod support_facts;

use check_times::say_checked;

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

/// One actor's kept answers in a carry: its bytes, its last sequence, and its kept (sequence, answer frame) pairs.
type Kept = (Vec<u8>, u64, Vec<(u64, Vec<u8>)>);

/// #8311: an act taken and not yet answered, by its identity: its intent id, its actor's key and sequence, its
/// expiry and the digest of its bytes as they arrived (as [`acts::intent`]'s). A world stopped while it is open forgets the act, never its id: the log's entries name that id as their
/// cause, and what the act did is known by it (a form's effects are kept by intent, `sim::forms`). Sent again after the
/// restart, the act is taken under the same id, so what it did is not done again and it is answered as it would have
/// been. Never a payload to replay: the act is the one sent again, its bytes the same; another request under the same
/// key and sequence is refused `intent-key-reused`, as a form's is.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Reopened {
    id: Id,
    key: Vec<u8>,
    sequence: u64,
    expiry: Micros,
    digest: [u8; 32],
}

impl Reopened {
    fn to_value(&self) -> Value {
        Value::Array(vec![
            self.id.to_value(),
            Value::Bytes(self.key.clone()),
            Value::Uint(self.sequence),
            Value::Uint(u64::try_from(self.expiry).unwrap_or(0)),
            Value::Bytes(self.digest.to_vec()),
        ])
    }

    fn read(value: &Value) -> R<Self> {
        let bad = || Refusal {
            name: "opened-act",
            detail: "expected [intent id, actor key, sequence, expiry, digest]".into(),
        };
        let Value::Array(row) = value else {
            return Err(bad());
        };
        let [
            id,
            Value::Bytes(key),
            Value::Uint(sequence),
            Value::Uint(expiry),
            Value::Bytes(digest),
        ] = row.as_slice()
        else {
            return Err(bad());
        };
        Ok(Reopened {
            id: replica::effects::read_id(id).map_err(|_| bad())?,
            key: key.clone(),
            sequence: *sequence,
            expiry: Micros::try_from(*expiry).map_err(|_| bad())?,
            digest: digest.as_slice().try_into().map_err(|_| bad())?,
        })
    }
}

/// Each row of a list of open acts, read alone: a bad row is set aside, the others kept.
fn read_each_opened(restart: &mut Restart, value: &Value) -> Vec<Reopened> {
    let Value::Array(rows) = value else {
        set_aside(
            restart,
            Err(Refusal {
                name: "opened-act",
                detail: "open acts are not a list".into(),
            }),
        );
        return Vec::new();
    };
    rows.iter()
        .filter_map(|row| match Reopened::read(row) {
            Ok(r) => Some(r),
            Err(e) => {
                set_aside(restart, Err(e));
                None
            }
        })
        .collect()
}

/// Only the identity of an accepted request, never a payload to replay or a physical outcome.
#[derive(Clone, Debug, PartialEq, Eq)]
struct SetDownAnswer {
    id: Id,
    key: Vec<u8>,
    actor: Actor,
    sequence: u64,
}

fn setdown_answer_error(detail: &str) -> Refusal {
    Refusal {
        name: "setdown-answer",
        detail: detail.into(),
    }
}

impl SetDownAnswer {
    fn actor_value(&self) -> Value {
        let (kind, id) = match self.actor {
            Actor::Soul(id) => (1, id),
            Actor::Creator(id) => (2, id),
            Actor::World => return Value::Map(BTreeMap::from([(1, Value::Uint(3))])),
        };
        Value::Map(BTreeMap::from([(1, Value::Uint(kind)), (2, id.to_value())]))
    }

    fn to_value(&self) -> Value {
        Value::Array(vec![
            self.id.to_value(),
            Value::Bytes(self.key.clone()),
            self.actor_value(),
            Value::Uint(self.sequence),
        ])
    }

    fn read(value: &Value) -> R<Self> {
        let bad = || {
            setdown_answer_error(
                "expected [intent id, authenticated actor key, actor, user sequence]",
            )
        };
        let Value::Array(row) = value else {
            return Err(bad());
        };
        let [
            id,
            Value::Bytes(key),
            Value::Map(actor),
            Value::Uint(sequence),
        ] = row.as_slice()
        else {
            return Err(bad());
        };
        let id = replica::effects::read_id(id).map_err(|_| bad())?;
        if id.counter() == 0 || actor.len() != 2 {
            return Err(bad());
        }
        let who = actor
            .get(&2)
            .and_then(|v| replica::effects::read_id(v).ok())
            .ok_or_else(bad)?;
        let actor = match actor.get(&1) {
            Some(Value::Uint(1)) => Actor::Soul(who),
            Some(Value::Uint(2)) => Actor::Creator(who),
            _ => return Err(bad()),
        };
        let mut context = Self {
            id,
            key: Vec::new(),
            actor,
            sequence: *sequence,
        };
        // This is the same canonical field-1 encoding used by actor_key at intake, including creators.
        if encode(&context.actor_value()).ok().as_deref() != Some(key.as_slice()) {
            return Err(setdown_answer_error(
                "the authenticated request key does not match its actor",
            ));
        }
        context.key = key.clone();
        Ok(context)
    }
}

fn add_setdown_answer(
    pending: &mut BTreeMap<Id, SetDownAnswer>,
    context: SetDownAnswer,
    lineage: Scope,
    next_intent: u64,
) -> R<()> {
    if context.id.scope() != lineage || context.id.counter() >= next_intent {
        return Err(setdown_answer_error(
            "the pending intent is not reserved in this world's lineage",
        ));
    }
    if pending.contains_key(&context.id)
        || pending
            .values()
            .any(|p| p.key == context.key && p.sequence == context.sequence)
    {
        return Err(setdown_answer_error(
            "conflicting accepted intent or authenticated user sequence",
        ));
    }
    pending.insert(context.id, context);
    Ok(())
}

fn retire_setdown_answer(
    pending: &mut BTreeMap<Id, SetDownAnswer>,
    row: &BTreeMap<u64, Value>,
) -> R<()> {
    let id = row.get(&3).and_then(|v| replica::effects::read_id(v).ok());
    let identified = id.and_then(|id| pending.get(&id)).or_else(|| {
        pending.values().find(|p| {
            row.get(&1) == Some(&Value::Bytes(p.key.clone()))
                && row.get(&2) == Some(&Value::Uint(p.sequence))
        })
    });
    let Some(context) = identified else {
        return Ok(());
    };
    if id != Some(context.id)
        || row.get(&1) != Some(&Value::Bytes(context.key.clone()))
        || row.get(&2) != Some(&Value::Uint(context.sequence))
    {
        return Err(setdown_answer_error(
            "a terminal row conflicts with its accepted request identity",
        ));
    }
    let frame = match row.get(&4) {
        Some(Value::Bytes(bytes)) => {
            decode(bytes)
                .map_err(|_| setdown_answer_error("unreadable terminal answer"))?
                .value
        }
        _ => return Err(setdown_answer_error("missing terminal answer")),
    };
    let Value::Map(frame) = frame else {
        return Err(setdown_answer_error("terminal frame is not a map"));
    };
    let Some(Value::Map(answer)) = frame.get(&2) else {
        return Err(setdown_answer_error("missing terminal answer record"));
    };
    if answer.get(&1) != Some(&context.actor_value())
        || answer.get(&2) != Some(&Value::Uint(context.sequence))
        || !matches!(answer.get(&3), Some(Value::Uint(1 | 2)))
    {
        return Err(setdown_answer_error(
            "terminal answer actor or sequence conflicts with acceptance",
        ));
    }
    match answer.get(&3) {
        Some(Value::Uint(1)) if answer.get(&4) == Some(&context.id.to_value()) => {}
        Some(Value::Uint(2)) if matches!(answer.get(&4), Some(Value::Text(_))) => {}
        _ => {
            return Err(setdown_answer_error(
                "terminal outcome conflicts with its accepted intent",
            ));
        }
    }
    let id = context.id;
    pending.remove(&id);
    Ok(())
}

/// The format of what a checkpoint's seed holds ([`Carry`]), as `worldd schemas` names it to a rollback's check
/// (#9726). Raised with any key or row shape that a build before it would refuse (`checkpoint-carry`).
pub const CARRY_FORMAT: u64 = 1;

/// What a restart needs besides the tree, kept in a checkpoint's seed (K5 keeps the seed opaque; K18c, #3176):
/// `{1: [[actor, last sequence, [[sequence, answer frame], ...]], ...], 2: next intent counter, 3: [body row, ...]
/// (`crate::bodies::row`), 4: the tick, 5: the active order starts, 6: the wind-down's state, one record of the rule
/// per body (S6), 7: when the wind-down began counting, 8: whose clients are away (#5378), 9: pending set-down answer
/// identities (#5911), 10: open acts, 11: unfinished ordinary turns (#9359)}`. Without it a restart from
/// a checkpoint would forget the answers kept for repeats, the bodies that had not moved since, how long each body's
/// agent had been silent, and since when each Soul's client has been away.
#[derive(Debug, Default)]
struct Carry {
    sequences: Vec<Kept>,
    next_intent: u64,
    placed: Placed,
    /// #7265: the place each body moving over moves from, written as its row's fourth item.
    held: HeldFrom,
    tick: i64,
    orders: Vec<Value>,
    /// The wind-down's state: what [`skills::wind_down::WindDown::resume`] reads before the log's records after it.
    wind: Vec<Value>,
    /// When the wind-down began counting the bodies no record names: the world's first start (S6).
    wind_since: Option<i64>,
    /// #5378: whose clients are away (`crate::away::Away::to_value`), field 8.
    away: Option<Value>,
    /// Accepted set-down identities that have no terminal answer in this checkpoint's prefix, field 9.
    pending_setdowns: Vec<SetDownAnswer>,
    /// Field 9's rows that did not read, set aside by name at the restart ([`set_aside`]).
    pending_unread: Vec<Refusal>,
    /// #8311: the acts taken and not answered, field 10: each taken under its id again when sent again after a restart.
    opened: Vec<Reopened>,
    /// Field 11. Unfinished ordinary lifts, only while they change tilt.
    turns: LiftHistory,
}

impl Carry {
    fn of(
        sequences: &Sequences,
        next_intent: u64,
        placed: Placed,
        tick: i64,
        orders: &[Effect],
        wind: &[Effect],
    ) -> Carry {
        Carry {
            sequences: sequences
                .kept()
                .map(|(a, last, kept)| (a.to_vec(), last, kept.cloned().collect()))
                .collect(),
            next_intent,
            placed,
            held: HeldFrom::new(),
            tick,
            orders: orders.iter().map(Effect::to_value).collect(),
            wind: wind.iter().map(Effect::to_value).collect(),
            wind_since: None,
            away: None,
            pending_setdowns: Vec::new(),
            pending_unread: Vec::new(),
            turns: LiftHistory::default(),
            opened: Vec::new(),
        }
    }

    fn to_bytes(&self) -> Vec<u8> {
        let sequences = self
            .sequences
            .iter()
            .map(|(a, last, kept)| {
                Value::Array(vec![
                    Value::Bytes(a.clone()),
                    Value::Uint(*last),
                    Value::Array(
                        kept.iter()
                            .map(|(s, f)| {
                                Value::Array(vec![Value::Uint(*s), Value::Bytes(f.clone())])
                            })
                            .collect(),
                    ),
                ])
            })
            .collect();
        let mut m = BTreeMap::from([
            (1, Value::Array(sequences)),
            (2, Value::Uint(self.next_intent)),
            (
                3,
                Value::Array(
                    self.placed
                        .iter()
                        .map(|(id, (p, s))| {
                            bodies::row_from(*id, p, *s, self.held.get(id).copied())
                        })
                        .collect(),
                ),
            ),
        ]);
        if let Ok(t) = u64::try_from(self.tick) {
            m.insert(4, Value::Uint(t));
        }
        if !self.orders.is_empty() {
            m.insert(5, Value::Array(self.orders.clone()));
        }
        if !self.wind.is_empty() {
            m.insert(6, Value::Array(self.wind.clone()));
        }
        if let Some(t) = self.wind_since.and_then(|t| u64::try_from(t).ok()) {
            m.insert(7, Value::Uint(t));
        }
        if let Some(a) = &self.away {
            m.insert(8, a.clone());
        }
        if !self.pending_setdowns.is_empty() {
            m.insert(
                9,
                Value::Array(
                    self.pending_setdowns
                        .iter()
                        .map(SetDownAnswer::to_value)
                        .collect(),
                ),
            );
        }
        if !self.turns.0.is_empty() || !self.turns.1.is_empty() {
            m.insert(11, tilt::stored(&self.turns.0, &self.turns.1));
        }
        if !self.opened.is_empty() {
            m.insert(
                10,
                Value::Array(self.opened.iter().map(Reopened::to_value).collect()),
            );
        }
        encode(&Value::Map(m)).unwrap_or_default()
    }

    /// The carry a checkpoint's seed holds. A seed that is not a map is no carry (`None`): an empty one (a checkpoint
    /// from before K18c) or a fork's random seed (`sim::checkpoint::fork`). A carry is read whole or refused
    /// (`checkpoint-carry`): a key this build does not read, a field of another type, or a row in a shape it does not
    /// read is never dropped. A build put back after a newer one would otherwise restart the world from part of what
    /// the newer one kept, and checkpoint it again without the rest (#5211: Eden's terrain went that way). Fields 4
    /// to 11 may be absent, as in a carry from before each was added. A body's row in a known shape whose id or pose
    /// its own reader refuses is passed over, as before: the body is still in the tree.
    fn read(seed: &[u8]) -> R<Option<Carry>> {
        fn bad(what: String) -> Refusal {
            Refusal {
                name: "checkpoint-carry",
                detail: what,
            }
        }
        fn rows(m: &BTreeMap<u64, Value>, k: u64) -> R<&[Value]> {
            match m.get(&k) {
                None => Ok(&[]),
                Some(Value::Array(rows)) => Ok(rows),
                Some(_) => Err(bad(format!("the carry's field {k} is not a list"))),
            }
        }
        fn uint(m: &BTreeMap<u64, Value>, k: u64) -> R<Option<u64>> {
            match m.get(&k) {
                None => Ok(None),
                Some(Value::Uint(n)) => Ok(Some(*n)),
                Some(_) => Err(bad(format!(
                    "the carry's field {k} is not an unsigned integer"
                ))),
            }
        }
        let Ok(Value::Map(m)) = decode(seed).map(|d| d.value) else {
            return Ok(None);
        };
        // A key more raises [`CARRY_FORMAT`].
        if let Some(k) = m.keys().find(|k| !(1..=11).contains(*k)) {
            return Err(bad(format!(
                "the carry holds key {k}, which this build does not read"
            )));
        }
        let mut c = Carry {
            tick: -1,
            ..Carry::default()
        };
        for r in rows(&m, 1)? {
            let shape =
                || bad("a kept answers row is not [actor, last, [[sequence, frame], ...]]".into());
            let Value::Array(r) = r else {
                return Err(shape());
            };
            let [Value::Bytes(a), Value::Uint(last), Value::Array(kept)] = r.as_slice() else {
                return Err(shape());
            };
            let kept = kept
                .iter()
                .map(|k| match k {
                    Value::Array(p) => match p.as_slice() {
                        [Value::Uint(s), Value::Bytes(f)] => Ok((*s, f.clone())),
                        _ => Err(shape()),
                    },
                    _ => Err(shape()),
                })
                .collect::<R<Vec<_>>>()?;
            c.sequences.push((a.clone(), *last, kept));
        }
        c.next_intent = uint(&m, 2)?.unwrap_or(0);
        for r in rows(&m, 3)? {
            // `bodies::row`: `[body, pose]`, or `[body, pose, stance]` with a stance this build knows, or
            // `bodies::row_from`'s `[body, pose, stance, from]`.
            let known = match r {
                Value::Array(p) => {
                    p.len() == 2
                        || (p.len() == 3 && matches!(p[2], Value::Uint(1..=3)))
                        || (p.len() == 4
                            && matches!(p[2], Value::Uint(1..=3))
                            && matches!(p[3], Value::Uint(_)))
                }
                _ => false,
            };
            if !known {
                return Err(bad(
                    "a body's row is not [body, pose] or [body, pose, stance 1 to 3]".into(),
                ));
            }
            if let Some((id, pose, stance)) = bodies::read_row(r) {
                c.placed.insert(id, (pose, stance));
                if let Some(k) = bodies::read_from(r) {
                    c.held.insert(id, k);
                }
            }
        }
        if let Some(t) = uint(&m, 4)? {
            c.tick = i64::try_from(t).unwrap_or(i64::MAX);
        }
        c.orders = rows(&m, 5)?.to_vec();
        c.wind = rows(&m, 6)?.to_vec();
        c.wind_since = uint(&m, 7)?.and_then(|t| i64::try_from(t).ok());
        c.away = match m.get(&8) {
            None => None,
            Some(a @ Value::Map(_)) => Some(a.clone()),
            Some(_) => return Err(bad("the carry's field 8 is not a map".into())),
        };
        for row in rows(&m, 9)? {
            match SetDownAnswer::read(row) {
                Ok(context) => c.pending_setdowns.push(context),
                Err(e) => c.pending_unread.push(e),
            }
        }
        if let Some(v) = m.get(&11) {
            (c.turns.0, c.turns.1) = tilt::read(v).ok_or_else(|| {
                bad("the active lifts in field 11 are malformed or have an unknown version".into())
            })?;
        }
        for row in rows(&m, 10)? {
            match Reopened::read(row) {
                Ok(r) => c.opened.push(r),
                Err(e) => c.pending_unread.push(e),
            }
        }
        Ok(Some(c))
    }
}

/// The part of worldd's checkpoint carry needed to recover an ordinary
/// lift. A replay observes each committed part on the state immediately
/// before it, just as the live clock does when committing the pickup.
/// No part outside normal replay has to be read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LiftHistory(tilt::Turns, tilt::Notices);

impl LiftHistory {
    /// Read a checkpoint seed, including older ones without this field.
    pub fn read(seed: &[u8]) -> R<Self> {
        Ok(Carry::read(seed)?.map(|c| c.turns).unwrap_or_default())
    }

    /// Write a carry for a standalone simulation with no pending client
    /// orders. A served world keeps its other clock fields alongside it.
    pub fn seed(&self) -> Vec<u8> {
        Carry {
            turns: self.clone(),
            ..Carry::default()
        }
        .to_bytes()
    }

    /// Account for a committed part in log order.
    pub fn replay(&mut self, tree: &replica::tree::Tree, part: &Part) {
        for t in tilt::admissions(tree, &part.effects) {
            self.0.insert(t.crew, t);
        }
        tilt::advance(&mut self.0, &mut self.1, &part.effects);
    }

    /// Supply the recorded admissions before Engine::restore validates
    /// them against the live slots, memberships, bodies and last poses.
    pub fn install(&self, e: &mut Engine) {
        e.turn_origins = self.0.clone();
        e.turn_notices = self.1.clone();
    }
}

/// The newest checkpoint in `dir` that this build reads whole: its records ([`checkpoint::restore`]) and its carry
/// ([`Carry::read`]). One whose carry is refused is passed over for the one before, like one whose record is. Every
/// reader of a served world's checkpoints takes them through here, so each starts from the same one.
pub fn restore(dir: &std::path::Path) -> R<Option<checkpoint::Restored>> {
    checkpoint::restore_checked(dir, &|seed| Carry::read(seed).map(|_| ()))
}

/// The wind-down's records and the Souls' acts reduced to what its resume reads (S6): each body's last record of the
/// rule, each Soul's last act and the last thing done in what a body takes part in, in their order.
/// [`skills::wind_down::WindDown::resume`] takes a body's state from its last record and lets a later act of its Soul own
/// it, so a record or an act before those changes nothing.
fn wind_carry(effects: &[Effect]) -> Vec<Effect> {
    let mut last: BTreeMap<(u8, Id), usize> = BTreeMap::new();
    for (i, e) in effects.iter().enumerate() {
        if let Some((body, _)) = skills::wind_down::read(e) {
            last.insert((0, body), i);
        } else if let Some((body, _)) = skills::wind_down::read_part_taken(e) {
            last.insert((2, body), i);
        } else if let Actor::Soul(soul) = e.envelope.actor {
            last.insert((1, soul), i);
        }
    }
    let mut kept: Vec<usize> = last.into_values().collect();
    kept.sort_unstable();
    kept.into_iter().map(|i| effects[i].clone()).collect()
}

/// Effects carried as values, read back as a part of `header`'s.
fn carried_effects(header: &replica::effects::Header, values: Vec<Value>) -> R<Vec<Effect>> {
    let v = Value::Map(BTreeMap::from([
        (1, Value::Bytes(header.hash().to_bytes())),
        (2, Value::Array(values)),
    ]));
    let bytes = encode(&v).map_err(|e| Refusal {
        name: "encoding",
        detail: e.to_string(),
    })?;
    Ok(Part::read(&bytes)?.effects)
}

/// Keep only active order starts in original arrival order, including across checkpoint/tail overlap.
fn remember_orders(active: &mut Vec<Effect>, effects: &[Effect]) {
    for e in effects {
        for ev in e.events.iter().flatten() {
            let Some(id) = ev.fields.get(&1) else {
                continue;
            };
            if ev.name.as_str() == "souls:order-ended" {
                active.retain(|e| {
                    !e.events
                        .iter()
                        .flatten()
                        .any(|ev| ev.fields.get(&1) == Some(id))
                });
            } else if ev.name.as_str() == "souls:order"
                && !active.iter().any(|e| {
                    e.events
                        .iter()
                        .flatten()
                        .any(|ev| ev.fields.get(&1) == Some(id))
                })
            {
                active.push(e.clone());
            }
        }
    }
}

/// Entries by their plain kind name, as a start reads them.
pub type Entries = Vec<(String, replica::rules::json::Value)>;

pub struct Config {
    /// How many edits and undos the clock has handed off to be dropped ([`Clock::let_go`]).
    #[cfg(test)]
    let_go: Arc<std::sync::atomic::AtomicUsize>,
    /// How many edits' build steps the clock holds after a tick's edits (#10197).
    #[cfg(test)]
    steps_held: Arc<std::sync::atomic::AtomicUsize>,
    /// Debug-only observation of the live map after a form's atomic effect/map commit (#7820).
    #[cfg(any(test, debug_assertions))]
    form_committed: Option<FormCommitHook>,
    /// A debug build's test rendezvous after a part's maps are checked (#7760, [`Config::test_part_checked`]).
    #[cfg(any(test, debug_assertions))]
    part_checked: Option<PartCheckHook>,
    /// A debug build's test rendezvous before the place classes judged again are answered (#8788,
    /// [`Config::test_places_judged`]).
    #[cfg(any(test, debug_assertions))]
    places_judged: Option<PlacesJudgedHook>,
    /// Called as a debug build plans a set-down ([`Config::test_set_down_planned`]).
    #[cfg(any(test, debug_assertions))]
    set_down_planned: Option<SetDownPlannedHook>,
    /// Called as a debug build's checker begins a job ([`Config::test_check_begins`]).
    #[cfg(any(test, debug_assertions))]
    check_begins: Option<check_jobs::BeginsHook>,
    /// How often a set-down is planned again ([`SET_DOWN_AGAIN`]).
    set_down_again: u32,
    pub lineage: Scope,
    pub epoch: u64,
    /// The tick's length (K7: the loop runs at this rate).
    pub tick: Duration,
    /// The longest an act stays open, from its arrival, when its expiry is later.
    /// A release's rehearsal waits this long for the last fed intents (`supervisor::deploy::ACT_WITHIN`).
    pub deadline: Micros,
    pub checkers: usize,
    /// `<actor hex> <sequence>` appended for each fresh intent, in the order taken (I1's restart bench); ` reflex`
    /// follows when the Soul's client sent it on its own (#3764).
    pub arrivals: Option<File>,
    /// Makes the world's bodies, on the clock thread, for move intents (I4b, #3156); without them a move is refused
    /// `intent.not-a-form-on-a-node`.
    pub bodies: Option<MakeBodies>,
    pub built_bodies: Option<MakeBuiltBodies>,
    /// The clock that paces the loop; `None` is the machine's ([`Real`]). Ignored in lockstep.
    pub clock: Option<Box<dyn Pace + Send>>,
    /// Lockstep: ticks run only when asked ([`Event::RunTo`]), each after every check is back (K18).
    pub lockstep: bool,
    /// #8822, a test's planted pause: the clock thread sleeps this long before it publishes this tick's copy (6).
    #[cfg(test)]
    pub hold_publish: Option<(i64, Duration)>,
    /// #8822, a test's planted pause: each of this world's checker threads sleeps this long before it takes a copy for
    /// an act, as a thread held back by a busy machine would. Zero, none.
    #[cfg(test)]
    pub hold_check: Duration,
    /// #3915, a test's planted word: the standing front of every crew is taken to stand at its approach, where its
    /// carriers are asked to stand exactly ([`Engine::member_follow_arrival`]).
    #[cfg(test)]
    pub at_approach: bool,
    /// #11928: how long a free-running world's log may go on past its newest [`STATE`]. The world's hash takes a sixth of
    /// a busy clock's time and no program reads it back, so it is written once a second; a part of its own follows when
    /// the world falls quiet or stops before. Zero, and lockstep always: every tick's part holds it.
    pub state_every: Micros,
    /// K5's checkpoints: their folder and the log bytes between two.
    pub checkpoints: Option<(PathBuf, u64)>,
    /// Who still needs the first checkpoint of that folder (a copied world's archive, #10936); none: it goes as others do.
    pub first_checkpoint: Option<checkpoint::First>,
    /// The newest checkpoint of that folder, already read (S5: a serve reads it once while it builds the world's facts,
    /// #5513); none: [`start`] reads it itself.
    pub restoring: Option<Option<checkpoint::Restored>>,
    /// Starts the view tier (R3) on the log, which each synced tick is handed to.
    pub views: bool,
    /// Nodes the auditor checks a tick (K11).
    pub audit: usize,
    /// The auditor's lines queued for its printer at most ([`AUDIT_LINES`]; a test shortens it to see lines dropped).
    pub audit_lines: usize,
    /// #5378: how long a Soul's client is away before it is gone ([`crate::away::GONE_AFTER`]; a test world shortens
    /// it).
    pub gone_after: Micros,
    /// `<version> <place hash hex>` appended after each tick that changed the world, the tree sealed for it (R5b's
    /// relay test checks a client's copy against it).
    pub roots: Option<File>,
    /// Stamps, the answers' block, tick phases and queue ages (O4). Off takes no stamps and adds no block.
    pub measures: bool,
    /// Where `health.json` is written every two seconds, when measures are on.
    pub health: Option<PathBuf>,
    /// The world's one creator and the kinds it pins, for edit intents (G1b, #3362); without them every edit is
    /// refused `edit.not-the-creator`.
    pub edits: Option<edit::World>,
    /// The world's one creator as its directory record names it (G1e, #3532), read again on a change: in place of
    /// `edits`'s creator, and while it names none every edit is refused `edit.not-the-creator`.
    pub creator: Option<Arc<buildsafe::Creator>>,
    /// The day, night and weather (E6) a start writes on the world node when it holds none; a world node that holds
    /// its settings keeps them. `None`: a world without settings has no sky.
    pub sky: Option<daylight::Config>,
    /// `sky`'s calendar is a stand-in (#8253): the world's zone could not be read or resolved, so it is written only on
    /// a node that holds none, and a stored calendar is kept (`daylight::settle`'s `replace`, false).
    pub sky_stand_in: bool,
    /// The kinds the release added to the world's entries since its header was made (#4954, `serve::added_kinds`), by
    /// pin: written at this start's first tick as definitions in the world's history ([`Clock::put_kinds`]), so things
    /// and activities of them are made and every copy applies them.
    pub define: Definitions,
    /// #10197: this start turns the world to tiles in blocks, as its operator asked; none for every other start.
    pub turn: Option<TilesTurn>,
    /// #7309: where the start wrote the activities it serves (`activities.json`) and the entries it served them from,
    /// so the clock writes them again when a creator defines one.
    pub served_activities: Option<(PathBuf, Vec<(String, replica::rules::json::Value)>)>,
    /// The view subscriptions' tier (#3292), handed each tick's part once it is on the disk.
    pub served: Option<crate::views::served::Feed>,
    /// K16's text store, where an intent's words are kept (V1b); a store in memory when none is given.
    pub text: Option<Arc<Store>>,
    /// Immutable imported public name bytes, attached only to delivered public record references off the clock.
    pub public_names: Arc<crate::views::names::PublicNames>,
    /// The world's stock (#4837, [`crate::stock`]): its stocked containers, which a take from one reads, and its
    /// libraries' words by reference, served beside the records that hold them as public words are.
    pub stocks: Arc<sim::forms::Stocks>,
    /// The forms of the world's things whose walk point no body reaches (#7365, [`crate::no_reach`]), which an act
    /// reads as its clients do.
    pub no_reach: Arc<crate::no_reach::NoReach>,
    /// Which body classes cannot take each place (#7671, [`crate::place_classes`]), as served: judged again where a
    /// god's edit touches it, and its file written again (#7688).
    pub place_classes: Option<crate::place_classes::Served>,
    /// The crossings kept open with no room for a whole body (#9127, [`crate::kept_ways`]): made again after an edit.
    pub kept_ways: Option<crate::kept_ways::List>,
    /// What a creator's acts are tried in (#11555, [`crate::tryout`]); none, and the world refuses to try any.
    pub tries: Option<crate::tryout::Base>,
    pub library_words: Arc<BTreeMap<Id, Vec<u8>>>,
    /// Called once at start with the log's durable mark; what it gives is handed each part record as it is appended
    /// (its number and bytes): a view tier's `offer`, so a stream writer follows the world (V1b).
    pub follow: Option<Follow>,
    /// Each log record once it is on the disk, input records included, in order (C1, #3365): `worldd serve`'s own
    /// view tier and shipper read them here, off the clock thread.
    pub synced: Option<Sender<Synced>>,
    /// #6893: the world time (µs) every record before which has been sent on `synced`: raised by the answers thread
    /// after it sends a batch's records, and, once no tick waits for the disk, to the clock's newest tick. A reader of
    /// `synced` that has taken everything sent before it read this knows the world got that far, records or none.
    pub synced_to: Option<Arc<std::sync::atomic::AtomicI64>>,
    /// The clock's rate, world µs per real µs as `(num, den)` (E7b, #3516). With one, the mapping in force is
    /// published on the zone root ([`replica::time::F_CLOCK_WORLD`]) with its time effect, at the first tick of each
    /// start that applies a mapping: a first start's (world time is real time), or a new one when the rate differs
    /// from the last logged, continuous with it. `None`: world time is real time and nothing is published.
    pub rate: Option<(i64, i64)>,
    /// How long a free-running tick waits for each of the bodies' planner batches (K18b); `None` is a tenth of a tick.
    pub planner_wait: Option<Duration>,
    /// A replay's planner batches (K18b): the recorder's `Planned` inputs, body time µs and batches taken there.
    pub planned: BTreeMap<u64, u64>,
    /// A replay's late ticks (#8614): the recorder's `Late` inputs, each tick and the world time µs the acts it took
    /// had their open time counted from.
    pub late: BTreeMap<u64, u64>,
    /// #9464: this build, by which a load that ended the world is tried again only by another ([`crate::stalled`]).
    pub build: String,
    /// #9464: what the start's note says the run before ended itself on.
    pub note: Option<crate::stalled::Note>,
    /// #9464: a replay's word of the loads left held, by tick: the recorder's `Edit` inputs of the crews' nodes.
    /// `None` live.
    pub left_held: Option<BTreeMap<u64, BTreeMap<Id, crate::stalled::Left>>>,
    /// #9464: what the clock is working on, which the watchdog reads.
    pub work: Arc<crate::stalled::Work>,
    /// The most bytes of waiting ticks one batch takes to the disk ([`BATCH_BYTES`]; a test sets fewer).
    pub batch_bytes: u64,
    /// The world's rules and its activity kinds, for the engine's own acts (C2: activities, offers, carrying);
    /// without them those acts are refused `engine-acts-off`.
    pub engine: Option<(replica::tree::Rules, Vec<replica::activity::ActivityKind>)>,
    /// What the world's facts say of the points their things list: a smaller one of its kind is given no place a release
    /// adds, and a point that is no place gives its number up ([`crate::engine::added_slot_rows`]). Empty, none is known.
    pub laid: Arc<import_eden::FactPlaces>,
    /// What the start's maps found of the boxes its things get for the first time; empty, the log looks by itself (#12015).
    pub judged: Arc<crate::decks::Once>,
    /// Joins and leaves (C3, #3367): a Soul's first intent births its body here; none, the Souls' bodies are the
    /// ones [`Config::bodies`] makes.
    pub join: Option<Join>,
    /// How fast a walk, a jog and a run go from this start on, as the world's host asks (#8641); none, as the world's
    /// root says.
    pub paces: Option<sim::gaits::Paces>,
    /// The world's folder and the rule of its own its host asks for (#10895); none, a server that runs no such rule.
    pub addons: Option<crate::addons::Start>,
    /// The world's entry as its town took it, on dry ground (`Town::entry`): the main ground is the part that holds it.
    /// A creator's arrival place is judged from it when the set is made (#5006); none, never judged cut off.
    pub main_entry: Option<(Id, Vec3)>,
    /// Existing B15 recorded body catalogue and birth choices.
    pub wear: Option<Wearing>,
    /// The code hatches' modules the world ships (`<world>/hatches/*.wasm`, #3713): its forms' hatches run in them.
    pub hatches: Vec<Vec<u8>>,
    /// Called once, on the answers thread, with the reason when it ends because the log or the text store failed
    /// (nothing more can be answered): `worldd serve` ends the process with [`EXIT_DISK_FAILED`] there, so its
    /// supervisor restarts the world from its log rather than leave it ticking with no answers (#4134).
    pub halted: Option<Box<dyn FnOnce(String) + Send>>,
    /// The clock the sync thread paces its seals by ([`crate::SEAL_EVERY`]); `None` is the machine's. A test sets one.
    pub seal_clock: Option<crate::SealClock>,
}

/// The exit code of a world process whose log or text store failed ([`Config::halted`]).
pub const EXIT_DISK_FAILED: i32 = 87;

/// A world process's [`Config::halted`]: says `disk-failed` and the reason, then ends the process with
/// [`EXIT_DISK_FAILED`], so its supervisor starts the world again from its log. The line never holds up the exit
/// (#5634, [`crate::said`]).
pub fn exit_on_halt() -> Box<dyn FnOnce(String) + Send> {
    Box::new(|why| {
        crate::said::exit(
            EXIT_DISK_FAILED,
            vec![(crate::said::To::Err, format!("worldd: disk-failed: {why}"))],
        )
    })
}

#[derive(Clone)]
pub struct Wearing {
    pub catalogue: skills::wear::Catalogue,
    pub born: BTreeMap<Id, [u8; 32]>,
    /// A look each of these Souls' bodies is born wearing on the default body (`skills::wear::LOOK`): births.json's.
    /// A Soul paired with a look has the directory's first when it joins (#7561, `Clock::paired_looks`).
    pub looks: BTreeMap<Id, Vec<u8>>,
}

/// Where and how Souls' bodies are born (C3, #3367).
pub struct Join {
    /// The node bodies stand on (the open ground) and the entry's point there, µm: births ring round it.
    pub entry: (Id, Vec3),
    /// The body's family (its resources: legs, hands).
    pub family: Family,
    /// The body node's kind, by its full name as the world's header pins it.
    pub kind: Name,
    /// Births taken a tick, at most (K10's budget).
    pub per_tick: usize,
}

/// A Soul's join (C3): its first intent, whose words name its body.
pub const JOIN: &str = "life:join";
/// A join's look (#7565): the params its body is born wearing (field 33), checked as `life:look`'s parameter 1 is; a
/// join whose parameter 3 is not a look is refused `look.malformed`. The world puts a paired Soul's look here (or
/// births.json's) as it takes the join, so the join it records carries it and a replay of the recorded inputs births
/// the same body; a replayed world has no directory to tell a recorded look from one sent. One a Soul sends itself is
/// its own look at its join, as `life:look` would give it once born, and a paired look takes its place.
pub const JOIN_LOOK: u64 = 3;
/// A join's body (#11034): the content hash of the preset its body is born wearing (field 32); one that is not among
/// the world's bodies is refused `body-unknown`. The world puts it here as it does a look, for a Soul that comes back
/// in the body it left in ([`crate::worn`]). With both, the body is worn. One of no bytes: none, not even the one the
/// world has for this Soul (births.json's).
pub const JOIN_BODY: u64 = 4;
/// A Soul's leave (C3): its body retired.
pub const LEAVE: &str = "life:leave";
/// A Soul's saved words given to its body (W11b): a describe (V1b), its name parameter 1, its description 2.
pub const DESCRIBE: &str = "life:describe";

/// The key the directory's intents for `soul` are numbered under (W11b): not its agent's, so they never take one of
/// its sequences.
pub fn notice_key(soul: Id) -> Vec<u8> {
    let mut k = b"directory:".to_vec();
    k.extend(encode(&soul.to_value()).unwrap_or_default());
    k
}
/// The link from a body to its Soul (K10).
const BODY_OF: &str = "souls:body-of";

/// A creator's question whose acts are being tried (#11555): who waits for the answer.
struct Trying {
    key: Vec<u8>,
    sequence: u64,
    actor: Actor,
    waiters: Vec<Reply>,
    stamps: Stamps,
}

/// The spots births try round `at`, by `entry`: rings 1 m apart from 1 m out, eight of them and then
/// [`sim::life::FAR_RINGS`] further (16 m in all).
fn birth_ring(entry: Id, at: (Id, Vec3)) -> Ring {
    Ring {
        entries: BTreeMap::from([(entry, at)]),
        radius: 1_000_000,
        gap: 1_000_000,
        rings: 8,
    }
}

/// Rings tried one after another for a birth (#5006): the first ring's own spots are its tries, and every spot of the
/// rings after it a further place, tried once those are.
struct Rings<'a>(Vec<&'a Ring>);

impl Standing for Rings<'_> {
    fn spot(&self, entry: Id, i: u64) -> Option<(Id, Vec3)> {
        let (r, j) = self.at(i)?;
        r.spot(entry, j)
    }
    fn tries(&self) -> u64 {
        self.0.first().map_or(0, |r| r.tries())
    }
    fn beyond(&self) -> u64 {
        let all: u64 = self.0.iter().map(|r| r.tries() + r.beyond()).sum();
        all - self.tries()
    }
    fn faces(&self, entry: Id, i: u64) -> Option<Vec3> {
        let (r, j) = self.at(i)?;
        r.faces(entry, j)
    }
}

impl Rings<'_> {
    /// The ring that holds the `i`-th spot, and the spot's index on it.
    fn at(&self, mut i: u64) -> Option<(&Ring, u64)> {
        for r in &self.0 {
            let n = r.tries() + r.beyond();
            if i < n {
                return Some((r, i));
            }
            i -= n;
        }
        None
    }
}

/// #5006: whether Souls born round a creator's arrival `place` could walk away, on `town` (the copy before the edit):
/// refused [`replica::arrival::CUT_OFF`] when its middle is on ground no walk from `from` (the world's entry, as the
/// served town took it: [`sim::walk::town::Town::entry`]) reaches, a walled pen; [`replica::arrival::NO_GROUND`] when
/// no spot births try round it is ground a Soul can stand on that a walk from `from` reaches. With no entry known, no
/// ground is cut off. `op` is the set's index in its batch.
fn arrival_stands(
    copy: &Replica,
    town: &sim::walk::town::Town,
    from: Option<(Id, Vec3)>,
    (op, place): (usize, Id),
) -> Result<(), Refused> {
    let refused = |name: &'static str, detail: String| -> Result<(), Refused> {
        Err(Refused {
            op: Some(op),
            name,
            detail,
        })
    };
    let shown = replica::world_model::show(place);
    // A place the check took is one; with none here there is nothing to stand on to judge.
    let Some((ground, at)) = replica::arrival::point_of(copy.tree(), place) else {
        return Ok(());
    };
    let size = Size::Standard;
    let cut_off = |node: Id, p: Vec3| from.is_some_and(|f| town.cut_off(f, node, p, size));
    if cut_off(ground, at) {
        return refused(
            replica::arrival::CUT_OFF,
            format!("the middle of {shown} is on ground no walk from the world's entry reaches"),
        );
    }
    let ring = birth_ring(place, (ground, at));
    let surfaces = town.surfaces_for(size);
    let stands = (0..ring.tries() + ring.beyond())
        .map_while(|i| ring.spot(place, i))
        .any(|(node, p)| {
            // As a birth asks: placed first, and only then whether its ground is cut off.
            surfaces.and_then(|s| s.get(&node)).is_some_and(|s| {
                s.place_built(
                    place,
                    Frame { node, slot: None },
                    p,
                    Quat::IDENTITY,
                    Build::STANDARD,
                )
                .is_ok()
            }) && !cut_off(node, p)
        });
    if !stands {
        return refused(
            replica::arrival::NO_GROUND,
            format!(
                "no ground a Soul can stand on and walk from within 16 m of the middle of {shown}"
            ),
        );
    }
    Ok(())
}

/// The last set of the world's arrival in `edit` that names a place, with its index in the batch (#5006): none when
/// it sets none, or its last clears it.
fn arrival_named(edit: &Edit) -> Option<(usize, Id)> {
    let (i, place) = edit
        .ops
        .iter()
        .enumerate()
        .filter_map(|(i, op)| match op {
            edit::Op::Set { field, to, .. } if *field == replica::arrival::F_ARRIVAL => {
                Some((i, replica::arrival::read(to).ok()?))
            }
            _ => None,
        })
        .next_back()?;
    Some((i, place?))
}

/// The births and the intents waiting for them (C3).
struct Lives {
    life: Life,
    ring: Ring,
    entry: Id,
    /// The entry as configured ([`Join::entry`]): when the ring round it on the open ground holds no free place, births
    /// try the floor that holds it ([`sim::walk::town::Town::entry_floor`]).
    at: (Id, Vec3),
    family: Family,
    kind: Name,
    /// The ids of a leave's set-downs (their transfers).
    mint: Minter,
    /// Intents of Souls whose body is not born yet, by Soul, in the order they came.
    unborn: Vec<(Id, Vec<u8>, Reply, Stamps)>,
}

/// A record on the disk ([`Config::synced`]): its number in the log, its bytes, and whether it is the recorder's input
/// record (K12) rather than a tick's part.
pub struct Synced {
    pub record: u64,
    pub bytes: Vec<u8>,
    pub input: bool,
}

/// See [`Config::follow`]: what each appended record (its number and bytes) is handed to.
pub type Offer = Box<dyn FnMut(u64, Vec<u8>) + Send>;
/// Kinds a start defines in the world's history (#4954, [`Config::define`]), by pin.
pub type Definitions = Vec<Name>;

/// See [`Config::follow`].
pub type Follow = Box<dyn FnOnce(Durable) -> Offer + Send>;

#[cfg(any(test, debug_assertions))]
type FormCommitHook = Box<dyn Fn(&Bodies) + Send>;

impl Config {
    /// Observe the installed live map in a debug test; absent from release builds.
    #[cfg(any(test, debug_assertions))]
    pub fn test_form_committed(&mut self, hook: impl Fn(&Bodies) + Send + 'static) {
        self.form_committed = Some(Box::new(hook));
    }

    /// A debug build's test rendezvous (#7760): `hook` is called with each part checked against the walkers' maps and
    /// whether it carries prepared maps (false for the off-surface fallback), before the result reaches the clock.
    /// Release builds have neither this setter
    /// nor the call.
    #[cfg(any(test, debug_assertions))]
    pub fn test_part_checked(
        &mut self,
        hook: impl Fn(&crate::assembly::Ready, bool) + Send + 'static,
    ) {
        self.part_checked = Some(Box::new(hook));
    }

    /// A debug build's test rendezvous (#8788): `hook` is called on the edit checker's thread once the place classes
    /// are judged again, before the clock is answered. Release builds have neither this setter nor the call.
    #[cfg(any(test, debug_assertions))]
    pub fn test_places_judged(&mut self, hook: impl Fn() + Send + 'static) {
        self.places_judged = Some(Box::new(hook));
    }

    /// A debug build's test of a plan that fails: `hook` is called on the edit checker's thread as each set-down is
    /// planned. Release builds have neither this setter nor the call.
    #[cfg(any(test, debug_assertions))]
    pub fn test_set_down_planned(&mut self, hook: impl Fn() + Send + 'static) {
        self.set_down_planned = Some(Box::new(hook));
    }

    /// A debug build's test of a check that fails (#10427): `hook` is called on the edit checker's thread with each
    /// job's name as it begins ("make", "held", "wear", "part Probe"). Release builds have neither this setter nor the
    /// call.
    #[cfg(any(test, debug_assertions))]
    pub fn test_check_begins(&mut self, hook: impl Fn(&str) + Send + 'static) {
        self.check_begins = Some(Box::new(hook));
    }

    /// A debug build's test of a crowded spot: a set-down is planned again at most `times` times.
    #[cfg(any(test, debug_assertions))]
    pub fn test_set_down_again(&mut self, times: u32) {
        self.set_down_again = times;
    }

    pub fn new(lineage: Scope, epoch: u64) -> Config {
        Config {
            #[cfg(test)]
            let_go: Arc::default(),
            #[cfg(test)]
            steps_held: Arc::default(),
            #[cfg(any(test, debug_assertions))]
            form_committed: None,
            #[cfg(any(test, debug_assertions))]
            part_checked: None,
            #[cfg(any(test, debug_assertions))]
            places_judged: None,
            #[cfg(any(test, debug_assertions))]
            set_down_planned: None,
            #[cfg(any(test, debug_assertions))]
            check_begins: None,
            set_down_again: SET_DOWN_AGAIN,
            lineage,
            epoch,
            tick: Duration::from_millis(50),
            deadline: 10_000_000,
            checkers: 2,
            arrivals: None,
            bodies: None,
            built_bodies: None,
            clock: None,
            lockstep: false,
            #[cfg(test)]
            hold_publish: None,
            #[cfg(test)]
            hold_check: Duration::ZERO,
            #[cfg(test)]
            at_approach: false,
            state_every: 1_000_000,
            checkpoints: None,
            first_checkpoint: None,
            restoring: None,
            views: false,
            audit: 64,
            audit_lines: AUDIT_LINES,
            gone_after: crate::away::GONE_AFTER,
            roots: None,
            measures: true,
            health: None,
            edits: None,
            creator: None,
            synced: None,
            synced_to: None,
            planner_wait: None,
            planned: BTreeMap::new(),
            late: BTreeMap::new(),
            build: String::new(),
            note: None,
            left_held: None,
            work: Arc::default(),
            batch_bytes: BATCH_BYTES,
            sky: None,
            sky_stand_in: false,
            define: Vec::new(),
            turn: None,
            served_activities: None,
            served: None,
            text: None,
            public_names: Arc::new(Default::default()),
            stocks: Arc::default(),
            no_reach: Arc::default(),
            place_classes: None,
            kept_ways: None,
            tries: None,
            library_words: Arc::default(),
            follow: None,
            rate: None,
            engine: None,
            laid: Arc::default(),
            judged: Arc::default(),
            join: None,
            paces: None,
            addons: None,
            main_entry: None,
            wear: None,
            hatches: Vec::new(),
            halted: None,
            seal_clock: None,
        }
    }
}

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

/// The edit checker's queue (S10): each job goes with the tick whose bodies it is checked against, the newest tick
/// whose snapshot point has passed ([`EditQueue::offered`]), so the checker never checks it on older bodies, and waits
/// only when the snapshot it has is older than that. In lockstep (S10c) it is the tick running as the job is sent
/// ([`EditQueue::running`]): a job sent before that tick's snapshot point waits for it, so it reads that tick's bodies
/// in every run, never the last tick's or this one's by how far the clock has got.
///
/// Dropped as the clock thread ends, for any reason: the checker is woken and refuses what it waits on.
struct EditQueue {
    tx: Sender<(u64, CheckJob)>,
    /// The most ids each building kind's place mints with its parts (#5006, `buildsafe::ids_most`): reserved at intake.
    parts: BTreeMap<String, u64>,
    walkers: Arc<buildsafe::Moving>,
    /// The newest tick whose snapshot point (the commit's end, `offer_map`) has passed.
    offered: std::cell::Cell<u64>,
    /// Lockstep, in a world with bodies: the tick running (or last run, between ticks). `None` otherwise.
    running: Option<std::cell::Cell<u64>>,
    /// #8822: lockstep, the jobs sent this tick, held until its copy is out and sent then ([`Clock::sent_at_end`]):
    /// sent at once, a job's wait for a copy at its version or later could meet the copy out or this tick's, by the
    /// threads' race. `None` on the live clock, where a job goes at once, as before.
    held: Option<std::cell::RefCell<Vec<(u64, CheckJob)>>>,
    /// Whether the checker's thread is known to be gone ([`Event::EditsGone`], or a held job it could not take): a
    /// job given after is handed back at once, as `Sender::send` hands it back, and refused by name at intake
    /// ([`EDIT_NO_CHECKER`]). Held, a job is never sent at its intake, so the channel cannot say so there (#8822).
    gone: std::cell::Cell<bool>,
    /// The edits, undos and redos on the checker's thread, waiting or being checked (#5216): at most
    /// [`EDITS_WAITING_MOST`].
    waiting: std::cell::Cell<usize>,
    /// The jobs that make the walkers a new map, each in its turn (#10418).
    turns: std::cell::RefCell<Turns>,
}

/// #10418: the jobs that make the walkers a new map: edits and undos, set-downs, pick-ups and crews' parts of what
/// walkers go round. Such a map is made from the one the world has as its job begins, and is good for that one alone. Made
/// side by side, all but the first written would be lost: in a busy world no large edit ever got through, however often
/// it was sent. So they wait here, and one map is made at a time: the next once the clock has written or refused what
/// came back with the last, on the bodies and the ground as that tick leaves them ([`Clock::map_turn`]). Set-downs and
/// pick-ups that would go one after another share one ([`several`]). What makes no map (a cup set on a table) does not
/// wait here.
///
/// What ends something goes before what begins something: a Soul stands with a thing in its hands until it is set down, a
/// crew holds its part up until that is seated. Nobody waits for ever: [`PASS_MOST`] says how many go before one.
#[derive(Default)]
struct Turns {
    line: std::collections::VecDeque<InLine>,
    /// What is with the checker's thread, each by what it comes back as, and when it went there.
    out: Vec<Turn>,
    since: Micros,
    /// How many of the next share one map at most, when not all that could ([`several`]): 1, the next goes alone.
    most: Option<usize>,
    /// Whether the last map asked for was one of these, not an owed one ([`owed_map`]): the two take turns.
    last: bool,
    /// Each crew whose take was found beside another crew that raises a part ([`Clock::held_up_beside`]), and that other.
    beside: BTreeMap<Id, Id>,
    /// What the one with the checker's thread puts down ([`CheckJob::lands`]), and the crew whose part it is.
    lands: Vec<Effect>,
    crew: Option<Id>,
}

/// A job in the line of [`Turns`].
struct InLine {
    job: CheckJob,
    /// Whether it ends something.
    ends: bool,
    /// How many went before it that came after it; before an edit, once it is the first of the edits, how many went at
    /// all.
    passed: usize,
}

/// What a job that makes the walkers a new map comes back as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    Edit(Id),
    Undo(Id),
    SetDown(Id),
    Held(Id),
    /// By its act, or by its crew when no act asked for it.
    Part(Id),
}

impl Turn {
    /// The act it is made for.
    fn act(self) -> Id {
        match self {
            Turn::Edit(id) | Turn::Undo(id) => id,
            Turn::SetDown(id) | Turn::Held(id) | Turn::Part(id) => id,
        }
    }

    /// A crew's part `r`.
    fn part(r: &crate::assembly::Ready) -> Turn {
        Turn::Part(r.answer_intent().unwrap_or(r.activity))
    }
}

/// How many go before one that waits in the line, at most (#10418): before the first edit, those that stood there already
/// too, so a creator's turn comes within a second or two in any crowd; before any other, those that came after it. One
/// that waited so goes before all but such an edit.
const PASS_MOST: usize = 10;

impl Turns {
    /// The next in the line: the first edit, or else the first other, that [`PASS_MOST`] went before; else the first
    /// that ends something; else the first. A take found beside another crew stands where it is, and is not tried, while
    /// that one is among those `raising` a part or has one in the line to be put in its place: it would only make a map
    /// for nothing.
    ///
    /// `shares`: only one that can share a map with those picked before it, when the next is one.
    fn pick(&mut self, raising: &[Id], shares: bool) -> Option<CheckJob> {
        use crate::assembly::Step;
        let part = |w: &InLine| match &w.job {
            CheckJob::Part(job) => Some((job.0.activity, job.0.step)),
            _ => None,
        };
        let (line, beside) = (&self.line, &mut self.beside);
        let put = |crew: Id| {
            line.iter()
                .filter_map(part)
                .any(|(a, s)| a == crew && s.seating())
        };
        beside.retain(|_, other| raising.contains(other) || put(*other));
        let stands = |w: &InLine| {
            part(w).is_some_and(|(crew, step)| step == Step::Taken && beside.contains_key(&crew))
        };
        let first = |is: &dyn Fn(&InLine) -> bool| line.iter().position(|w| !stands(w) && is(w));
        let late = |w: &InLine| w.passed >= PASS_MOST;
        let edit = first(&|w| w.job.edits());
        let at = first(&|w| late(w) && w.job.edits())
            .or_else(|| first(&late))
            .or_else(|| first(&|w| w.ends))
            .or_else(|| first(&|_| true))?;
        if shares && !self.line[at].job.shares() {
            return None;
        }
        for (k, w) in self.line.iter_mut().enumerate() {
            let counts = if w.job.edits() {
                edit == Some(k)
            } else {
                k < at
            };
            w.passed += usize::from(counts);
        }
        Some(self.line.remove(at)?.job)
    }

    /// What the crews' parts in the line and with the checker's thread put down ([`CheckJob::lands`]).
    fn lands(&self) -> impl Iterator<Item = &Effect> {
        let line = self.line.iter().filter_map(|w| w.job.lands());
        line.chain([&self.lands]).flatten()
    }

    /// Whether act `id` waits here: `None` in the line, or since when with the checker's thread.
    fn waits(&self, id: Id) -> Option<Option<Micros>> {
        if self.out.iter().any(|t| t.act() == id) {
            return Some(Some(self.since));
        }
        let its = |w: &InLine| w.job.turn().is_some_and(|t| t.act() == id);
        self.line.iter().any(its).then_some(None)
    }
}

/// #10418: what is back with a new map of the walkers' in a tick that writes none ([`Clock::ways_first`]), by the list
/// it goes back to.
#[derive(Default)]
struct MapsKept {
    edited: Vec<EditBack>,
    undone: Vec<(Id, Result<crate::undo::Checked, Refused>)>,
    worn: Vec<(WearRequest, R<sim::mover::Body>)>,
    set_down: Vec<(Id, Result<SetDownChecked, Told>)>,
    held: Vec<(Id, R<Option<buildsafe::PreparedMaps>>)>,
    several: Option<several::Several>,
    seated: Vec<PartChecked>,
    owed: Vec<owed_map::Back>,
}

/// What the crews' parts among `parts` write that are checked and not only probed.
fn crews_effects(parts: &[PartChecked]) -> impl Iterator<Item = &Effect> {
    let written =
        |(r, checked, _): &&PartChecked| checked.is_ok() && r.step != crate::assembly::Step::Probe;
    parts.iter().filter(written).flat_map(|(r, ..)| &r.effects)
}

/// #10418: an open edit, undo or redo, to be asked again when the world went on while it was looked at.
struct Again {
    /// The edit as it was sent, with its reserved ids and where they end. Shared with the checker's thread, which works on
    /// a copy of its own. None for an undo or a redo: what it was found from comes back with its check.
    edit: Option<(Arc<Sent>, Minter, u64)>,
    /// How often it was looked at again whole, and how often only the bodies about it were placed again.
    whole: u32,
    placed: u32,
}

/// What a crew that asks to raise a part is told when another beside it raised one all the while (#10418).
const HELD_UP_BESIDE: &str =
    "a crew beside it raises a part, and that is put in its place first; next: ask again";
/// How many ticks a new map of the walkers' waits, at most, for the ways asked for on the last one (#10418): a second.
/// They take two when they are found within a tick.
const WAYS_FIRST: i64 = 20;
/// How often an edit or an undo is looked at again, whole, because the walkers' map changed meanwhile (#10418).
const LOOKED_AGAIN: u32 = 3;
/// How often the bodies about it are placed again because they walked on, came or went: some three seconds of ticks.
const PLACED_AGAIN: u32 = 60;

/// The most creator's edits, undos and redos among them (#10197), that may be on the edit checker's thread at once,
/// waiting or being checked (#5216). The checker is one thread, and an edit is kept open [`EDIT_ANSWERED_WITHIN`] (8 s,
/// a bulk edit [`Config::deadline`], 10 s): a longer line could not all be answered in time when one check is slow, and
/// each would end `act.timed-out` only at its deadline. An edit sent while that many wait is refused at once, by
/// [`EDIT_BUSY`], and is sent again. `edit_check` in `health.json` has the line's length, this limit and the edits
/// refused by it.
const EDITS_WAITING_MOST: usize = 8;
/// An edit sent while [`EDITS_WAITING_MOST`] edits are on the checker's thread (#5216).
const EDIT_BUSY: &str = "edit.checker-busy";
/// How long a creator's edit, undo or redo stays open from its arrival, world time µs (#6285): 2 s inside the 10 s
/// the creator's client waits for its answer (the soul client's `EDIT_WITHIN`, `src/daemon/ops-creator.mjs`; a bulk
/// edit, over [`INTENT_MOST`], is waited for 120 s and keeps the act's deadline). An edit whose check is still waiting
/// or running then is refused `act.timed-out` while its creator still listens, and its check, when it comes back, is
/// dropped: never committed after its creator was told it was not. At the act's own 10 s both ended together, and the
/// refusal went to nobody: the edit was lost with no reason given.
pub const EDIT_ANSWERED_WITHIN: Micros = 8_000_000;

/// #9477: how long past its deadline a crew's set-down whose load is on its way down is waited for. The way down takes
/// a second or two; one still held up then (another load below, a body where it would rest) is answered
/// `carry-setting-down`, and the world brings the load down when it can ([`engine::Engine::world_sets_down`]).
const DOWN_LATE: Micros = 5_000_000;

/// What the Soul of such a set-down is told.
const DOWN_LATE_NEXT: &str = "the load is still on its way down, held up past the act's deadline; the world brings it \
    down when it can, without this act; next: look what is under it, and where it lies, before you ask more of this crew";

/// How long an act stays open from its arrival when its expiry is later: a creator's edit, undo or redo (`edit`) at
/// most [`EDIT_ANSWERED_WITHIN`], any other act the world's `deadline`.
fn open_for(edit: bool, deadline: Micros) -> Micros {
    if edit {
        deadline.min(EDIT_ANSWERED_WITHIN)
    } else {
        deadline
    }
}

impl Drop for EditQueue {
    fn drop(&mut self) {
        self.walkers.close();
    }
}

impl EditQueue {
    // The job comes back whole when the checker is gone, as `Sender::send` gives it.
    #[allow(clippy::result_large_err)]
    fn send(&self, job: CheckJob) -> Result<(), std::sync::mpsc::SendError<CheckJob>> {
        // A job that reads the bodies: the next snapshot point builds them.
        if matches!(
            job,
            CheckJob::SetDown(_) | CheckJob::Make(_) | CheckJob::Part(_)
        ) {
            self.walkers.want();
        }
        self.sent(job)
    }

    /// `job` to the checker's thread, to be checked on the newest bodies built or, in lockstep, on this tick's.
    #[allow(clippy::result_large_err)]
    fn sent(&self, job: CheckJob) -> Result<(), std::sync::mpsc::SendError<CheckJob>> {
        let need = self
            .running
            .as_ref()
            .map_or(self.offered.get(), std::cell::Cell::get);
        if self.gone.get() {
            return Err(std::sync::mpsc::SendError(job));
        }
        match &self.held {
            Some(held) => held.borrow_mut().push((need, job)),
            None => self.tx.send((need, job)).map_err(|e| {
                self.gone();
                std::sync::mpsc::SendError(e.0.1)
            })?,
        }
        Ok(())
    }

    /// The snapshot that a newer one took the place of, to be let go of by the checker's thread (#10541).
    fn done_with(&self, was: Option<Arc<buildsafe::BodySnapshot>>) {
        if let Some(was) = was {
            let _ = self.sent(CheckJob::Spent(vec![Box::new(was)]));
        }
    }

    /// `job`, which makes the walkers a new map, to the line of those that do (#10418): behind them, or before them when
    /// it had its turn already and is asked `again`. Whether it `ends` something says who goes first ([`Turns`]).
    #[allow(clippy::result_large_err)]
    fn in_turn(
        &self,
        job: CheckJob,
        again: bool,
        ends: bool,
    ) -> Result<(), std::sync::mpsc::SendError<CheckJob>> {
        if self.gone.get() {
            return Err(std::sync::mpsc::SendError(job));
        }
        let mut turns = self.turns.borrow_mut();
        let new = InLine {
            job,
            ends,
            passed: 0,
        };
        match again {
            true => turns.line.push_front(new),
            false => turns.line.push_back(new),
        }
        Ok(())
    }

    /// The checked edit or undo `job` back to the checker's thread with its maps, only its bodies to be placed again: its
    /// turn goes on (#10418).
    fn turn_goes_on(&self, job: CheckJob) -> bool {
        let turn = job.turn();
        let sent = self.sent(job).is_ok();
        if sent {
            self.turns.borrow_mut().out = turn.into_iter().collect();
            self.waits_one_more();
        }
        sent
    }

    /// An edit or an undo was taken: it waits until it is back, an edit as one `Event::Edited`, an undo as one
    /// `Event::Undone` ([`EditQueue::back`]).
    fn waits_one_more(&self) {
        self.waiting.set(self.waiting.get() + 1);
        measures::EDIT_CHECKS.waiting(self.waiting.get(), EDITS_WAITING_MOST);
    }

    /// A job came back as `turn`: the next one's turn, once the clock has taken what it brought.
    fn turn_over(&self, turn: Turn) {
        let mut turns = self.turns.borrow_mut();
        if turns.out.contains(&turn) {
            turns.out.clear();
            turns.lands.clear();
            turns.crew = None;
        }
    }

    /// Whether a new map for the walkers is being made for one of the line, and whether one waits there.
    fn maps_asked(&self) -> (bool, bool) {
        let turns = self.turns.borrow();
        (!turns.out.is_empty(), !turns.line.is_empty())
    }

    /// The checker's thread is gone: nothing waits on it, and the next edit is refused by that name
    /// ([`EDIT_NO_CHECKER`]), not by the line's.
    fn gone(&self) {
        self.gone.set(true);
        self.waiting.set(0);
        let mut turns = self.turns.borrow_mut();
        turns.out.clear();
        turns.lands.clear();
        turns.crew = None;
        measures::EDIT_CHECKS.waiting(0, EDITS_WAITING_MOST);
    }

    /// #8822: lockstep, the jobs held this tick sent, in the order given: how many the checker's thread, gone, could
    /// not take.
    fn send_held(&self) -> usize {
        let held = self.held.as_ref().map(|h| h.take()).unwrap_or_default();
        let mut lost = 0;
        for job in held {
            if self.tx.send(job).is_err() {
                self.gone();
                lost += 1;
            }
        }
        lost
    }

    /// An edit's or an undo's check came back from the checker's thread.
    fn back(&self) {
        self.waiting.set(self.waiting.get().saturating_sub(1));
        measures::EDIT_CHECKS.waiting(self.waiting.get(), EDITS_WAITING_MOST);
    }

    /// Whether the checker's thread has as many edits as it may ([`EDITS_WAITING_MOST`]).
    fn full(&self) -> bool {
        self.waiting.get() >= EDITS_WAITING_MOST
    }
}

impl CheckJob {
    /// Whether it is a creator's edit, undo or redo.
    fn edits(&self) -> bool {
        matches!(self, CheckJob::Edit(..) | CheckJob::Undo(_))
    }

    /// What a crew's part puts down at a place that nobody looks at again as it is written.
    fn lands(&self) -> Option<&Vec<Effect>> {
        match self {
            CheckJob::Part(job) if job.0.step.keeps_its_place() => Some(&job.0.effects),
            _ => None,
        }
    }

    /// The crew whose part it is, or the build that the world does a step for.
    fn crew(&self) -> Option<Id> {
        match self {
            CheckJob::Part(job) => Some(job.0.activity),
            _ => None,
        }
    }

    /// What it comes back as, for one that makes the walkers a new map ([`Turns`]).
    fn turn(&self) -> Option<Turn> {
        Some(match self {
            CheckJob::Edit(id, ..) => Turn::Edit(*id),
            CheckJob::Reprepare(job) => Turn::Edit(job.0),
            CheckJob::Undo(job) => Turn::Undo(job.0),
            CheckJob::PlaceUndo(job) => Turn::Undo(job.0),
            CheckJob::SetDown(a) => Turn::SetDown(a.id),
            CheckJob::Held(job) => Turn::Held(job.0),
            CheckJob::Part(job) => Turn::part(&job.0),
            _ => return None,
        })
    }
}

/// An edit as it was sent, what it says stands here already of the file it brings in (#11065), and what it puts through
/// other things on purpose (#11654).
struct Sent {
    edit: Edit,
    stood: Option<edit::Stood>,
    through: edit::Through,
}

impl std::ops::Deref for Sent {
    type Target = Edit;

    fn deref(&self) -> &Edit {
        &self.edit
    }
}

enum CheckJob {
    Edit(Id, Arc<Sent>, Minter, u64),
    /// A creator's undo or redo (#3694): the asker, whether a redo, and what the clock's history previewed.
    Undo(Box<(Id, Actor, bool, sim::edit::undo::Preview)>),
    /// A Soul's set-down (#3604).
    SetDown(crate::setdown::Ask),
    /// A form's things made where its body stands (#6520), by its run's cursor.
    Make(Box<(acts::MakeKey, crate::setdown::MakeAsk)>),
    /// #7820: a form run's entries that move a thing walkers go round, by intent, with the replica's version when they
    /// were held: the walkers' maps prepared from them.
    Held(Box<(Id, Vec<Effect>, u64)>),
    /// #10418: several set-downs and pick-ups of the line, in its order, to share one map ([`several`]).
    Several(Vec<CheckJob>),
    /// A crew's take or seating (0.135 A2), with the replica's version when it was written.
    /// With when it was sent (#9568).
    Part(Box<(crate::assembly::Ready, u64, check_times::Times)>),
    /// #9369: the walkers' map of a load already let go where it lies.
    Owed(Box<owed_map::Ask>),
    Wear(Box<WearRequest>),
    /// B12b: the same checked edit back, an affected body having walked out of its prepared triangle; placed again
    /// on its kept surfaces as the bodies stand now, nothing else prepared again.
    Reprepare(Box<(Id, Checked, Vec<sim::controller::BuildBasis>)>),
    /// The same for an undo or a redo (#10418).
    PlaceUndo(Box<(Id, crate::undo::Checked, Vec<sim::controller::BuildBasis>)>),
    /// The same for an owed map (#9369): its bodies only walked on.
    PlaceOwed(Box<(owed_map::Back, Vec<sim::controller::BuildBasis>)>),
    /// B12b: kept surfaces the clock is done with, dropped here rather than on the clock.
    Release(Vec<sim::walk::town::RebindSurfaces>),
    /// #10197: edits and undos that are over, written or not, with the ground they were judged on, dropped here for the
    /// same reason: in a world 4 km a side that takes 9 to 15 ms. Nothing reads them again.
    Spent(Vec<Box<dyn Send>>),
    /// #7688: the world's places after an edit or its undo, and the things it touched: the place classes judged again.
    PlaceClasses(Box<(Vec<sim::slots::PlaceAt>, BTreeSet<Id>)>),
}

#[derive(Clone, PartialEq)]
struct WearRecord {
    kind: Name,
    parent: Option<Id>,
    slot: Option<u64>,
    audience: Audience,
    fields: BTreeMap<u64, Value>,
}
fn wear_record(copy: &Replica, body: Id) -> Result<WearRecord, &'static str> {
    let n = copy
        .tree()
        .handle(body)
        .and_then(|h| copy.tree().node(h))
        .ok_or("intent.no-body")?;
    Ok(WearRecord {
        kind: n.kind().clone(),
        parent: n.parent(),
        slot: n.slot(),
        audience: n.audience(),
        fields: n.fields().clone(),
    })
}
pub struct WearRequest {
    id: Id,
    version: u64,
    ground: Id,
    map: Arc<sim::ground::Versions>,
    surfaces: sim::walk::town::Basis,
    basis: sim::controller::BuildBasis,
    record: WearRecord,
    preset: skills::wear::Preset,
}
impl WearRequest {
    fn check(&self, copy: &Replica) -> R<sim::mover::Body> {
        let error = |name| Refusal {
            name,
            detail: String::new(),
        };
        if copy.version() < self.version
            || wear_record(copy, self.basis.moved.id).map_err(error)? != self.record
        {
            return Err(error("body-change-stale"));
        }
        let mut old = self.basis.build;
        // On the ground the town keeps cut for the class (#5540): a creator's edit waits behind this check, and
        // preparing Eden's whole open ground for it took seconds.
        let size = self.preset.build.size;
        let square = |i, j| self.surfaces.open_patch(size, (i, j));
        sim::ground::sizes::change_size_on(
            copy.tree(),
            (self.ground, &square),
            self.basis.moved.pose.frame.node,
            self.basis.moved.id,
            self.basis.moved.pose.position,
            &mut old,
            self.preset.build.size,
        )?;
        let surface = self.surfaces.surface(
            self.preset.build.size,
            self.basis.moved.pose.frame.node,
            self.ground,
        )?;
        let mut moved = surface.place_built(
            self.basis.moved.id,
            self.basis.moved.pose.frame,
            self.basis.moved.pose.position,
            self.basis.moved.pose.orientation,
            self.preset.build,
        )?;
        moved.linear = self.basis.moved.linear;
        Ok(moved)
    }
}

/// Refuses a change of body that would shut its wearer in: from where it stands the body it has walks to the open ground,
/// and the one asked for finds every way there too narrow somewhere. The fit check before asks only for a way out of the
/// room. Whoever is shut in already, or whose ground is not known, is not held to it, nor is anybody on the open ground.
fn shut_in(town: &sim::walk::town::Town, w: &WearRequest) -> R<()> {
    let at = &w.basis.moved.pose;
    let (old, new) = (w.basis.build.size, w.preset.build.size);
    let out = |size| town.walks_out(size, at.frame.node, at.position);
    if new == old || out(new) != Some(false) || out(old) != Some(true) {
        return Ok(());
    }
    Err(Refusal {
        name: "size-no-way-out",
        detail: format!(
            "as {} ({} mm wide) you would be shut in here: every way to the open ground from this place is too narrow \
             for that body somewhere. You stay as you are. Walk out first, then wear it there",
            w.preset.build.size.name(),
            2 * w.preset.build.size.radius_mm()
        ),
    })
}

/// An edit planned off the clock, and the Souls' bodies its commit is judged against (G2's rule, G1c).
type Checked = (
    Planned,
    Vec<Who>,
    BTreeMap<Id, replica::kinds::sizes::Size>,
    Minter,
    Option<buildsafe::PreparedMaps>,
    crate::edit_places::Projection,
    (Vec<String>, Option<engine::Physical>),
    // What its answer says beside: what became of the state values that their fields do not take
    // ([`crate::state_values`]), what the edit shuts off ([`crate::shuts`]), and what opens nothing
    // ([`crate::opens_nothing`]).
    Option<crate::undo::said::Said>,
);

/// An edit back from the checker: checked, or refused; and what can be sent instead of one refused for a thing that would
/// stand through another ([`Planned::instead`], #11587).
type EditBack = (Id, Result<Checked, Refused>, Option<NextStep>);

/// The receipt of an edit, an undo or a redo that made `entries` and `names`: with what is `said` of it beside, when there
/// is something to say.
fn edit_receipt(
    (actor, sequence, intent): (Actor, u64, Id),
    entries: Vec<u64>,
    names: BTreeMap<u64, Id>,
    said: Option<crate::undo::said::Said>,
) -> Answer {
    match said {
        Some(said) => Answer::ReceiptLeft {
            actor,
            sequence,
            intent,
            entries,
            names,
            left: said.left,
            words: said.words,
            stays: said.stays,
            went: said.went,
            next: said.next,
        },
        None => Answer::Receipt {
            actor,
            sequence,
            intent,
            entries,
            names,
        },
    }
}

/// `brought`, what became of an edit's state values ([`crate::state_values`]), as its receipt says it.
fn values_brought(brought: Option<String>) -> Option<crate::undo::said::Said> {
    let brought = brought.map(|words| (crate::state_values::BROUGHT, words));
    crate::undo::said::and(None, brought)
}

/// Only creator records affect this projection. Empty activity and release pins are independent.
pub(crate) fn definition_basis(tree: &replica::tree::Tree) -> Vec<String> {
    use replica::kinds::defined;
    tree.children(tree.root())
        .unwrap_or_default()
        .iter()
        .filter_map(|h| {
            let n = tree.node(*h)?;
            if !defined::is_definition(n.kind().as_str())
                || !matches!(n.fields().get(&defined::ENTRY),Some(Value::Bytes(b)) if !b.is_empty())
            {
                return None;
            }
            defined::named(n.fields()).map(str::to_owned)
        })
        .collect()
}

/// The world node's sky in the running tick (E6, #3369): its three timers on K9's due list, each fired at its due time
/// by the tick that holds it, and each fire's entries written on the world node.
struct Heavens {
    daylight: Daylight,
    /// The world node's timers: `souls:light`, `souls:day`, `souls:weather`.
    due: DueList,
    /// Each timer's id now, by name: a fire clears it and sets the next.
    timers: BTreeMap<Name, Id>,
    mint: Minter,
    /// A first start writes the settings and the first light, date and weather at its first tick.
    first: bool,
}

/// The scope the sky's timer ids are minted in.
const SKY_TIMERS: Scope = Scope([0xe6; 16]);

impl Heavens {
    /// The sky of `replica`'s world node: its settings as the node holds them (a restart rebuilds the due list from
    /// the timers the tree holds), else `new`'s, written at the first tick; `None` with neither.
    fn of(replica: &Replica, new: Option<daylight::Config>, replace: bool) -> Option<Heavens> {
        let tree = replica.tree();
        let root = tree.node(tree.root())?;
        let world = root.id();
        // #8250: a real-time world whose node holds another calendar than its start configures takes the configured one
        // (`daylight::settle`); its old sky timers are cleared by the first tick's writes, not fired.
        // A stand-in calendar (#8253, `replace` false) never replaces a stored one.
        let (cfg, first) = daylight::settle(daylight::Config::read(root.fields()), new, replace)?;
        let names = [sky::T_LIGHT, sky::T_DAY, sky::T_WEATHER];
        let mut due = DueList::new();
        let mut timers = BTreeMap::new();
        let mut mint = Minter::new(SKY_TIMERS);
        for (id, t) in tree.timers() {
            if t.node == world && names.contains(&t.name.as_str()) {
                if !first {
                    let _ = due.set(Timer {
                        node: world,
                        id: *id,
                        due: t.due,
                        name: t.name.clone(),
                    });
                }
                timers.insert(t.name.clone(), *id);
                if id.scope() == SKY_TIMERS {
                    mint.past(id.counter());
                }
            }
        }
        Some(Heavens {
            daylight: Daylight::new(cfg, world),
            due,
            timers,
            mint,
            first,
        })
    }
}

/// Whether `part` sets one of the creator's weather fields or E6's next weather change (`sim::edit::weather::FIELDS`,
/// `sky::F_WEATHER_NEXT`): an undo or redo of a creator's weather, after which E6 takes the weather back.
fn sets_weather(part: &Part) -> bool {
    part.effects.iter().any(|e| match &e.body {
        Body::Changes(cs) => cs.iter().any(|c| {
            matches!(&c.change, Change::Set { field, .. } | Change::Rows { field, .. }
                if *field == sky::F_WEATHER_NEXT || sim::edit::weather::FIELDS.contains(field))
        }),
        _ => false,
    })
}

/// #8271: the first counter of a check-only edit's ids: half the counters an id may have, far past any the world
/// gives (its own count from 1, one per intent and new thing).
pub const CHECK_IDS: u64 = replica::ids::COUNTER_LIMIT / 2;

fn edit_names(edit: &Edit) -> u64 {
    edit.ops
        .iter()
        .filter(|op| {
            matches!(
                op,
                edit::Op::Place { .. } | edit::Op::Doorway { .. } | edit::Op::Link { .. }
            )
        })
        .count() as u64
}

/// A newer worker copy can have more peers than intake saw. Never plan a
/// generated link with a counter the clock could already have given away.
fn check_reservation(edit: &Edit, start: &Minter, end: u64) -> Result<(), Refused> {
    let needed = start
        .next()
        .checked_add(edit_names(edit))
        .ok_or_else(|| Refused {
            op: None,
            name: "edit.ids-exhausted",
            detail: "the generated names exceed the counter range".into(),
        })?;
    if needed > end {
        return Err(Refused {
            op: None,
            name: "edit.stale",
            detail: "the expanded edit needs more names than reserved".into(),
        });
    }
    Ok(())
}

/// Reserves only existing creator name counters at recorded intake; the live counter never rewinds. `parts` more are
/// reserved for the parts placed buildings bring, which the edit checker adds to the edit (#5006,
/// `buildsafe::with_buildings`, at most `buildsafe::parts_ids`), so no later intent or edit is given one of them.
fn reserve_edit(
    edit: &Edit,
    lineage: Scope,
    next: &mut u64,
    parts: u64,
) -> Result<Minter, Refused> {
    let reserved = Minter::at(lineage, *next);
    let mut end = reserved.clone();
    let own = edit_names(edit);
    for _ in 0..own.saturating_add(parts) {
        end.mint().map_err(|e| Refused {
            op: None,
            name: "edit.ids-exhausted",
            detail: e.to_string(),
        })?;
        *next = end.next();
    }
    Ok(reserved)
}

/// What an intent becomes: a form's act for the checkers, a move for the bodies, or an edit or a set-down for the
/// edit checker.
enum Taken {
    Form(Act),
    Move(Asked),
    Edit(Sent),
    /// An undo (false) or a redo (true), and the `first` of the edit it means when it names one.
    Undo(bool, Option<u64>),
    Engine(engine::Act),
    SetDown(crate::setdown::Ask),
}

/// A set-down checked off the clock, and the walkers' maps prepared from its part when it puts down a thing walkers
/// go round (the same handoff an edit's commit takes: `buildsafe::PreparedMaps`, `Bodies::commit_map`).
type SetDownChecked = (crate::setdown::Checked, Option<buildsafe::PreparedMaps>);
/// A crew's take or seating (0.135 A2) and the walkers' maps prepared from its part (none without walkers), or why not.
type PartChecked = (
    crate::assembly::Ready,
    Result<Option<PartMaps>, crate::setdown::PartRefusal>,
    Option<check_times::Times>,
);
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

    /// Seals the tree if the world changed since the last seal (the roots file, R5b's relay test).
    fn seal(&mut self) {
        if !self.unsealed {
            return;
        }
        if let Ok(sealed) = self.replica.seal() {
            if self.checkpoints.is_some() {
                self.fresh.extend(sealed.nodes);
            }
            self.unsealed = false;
        }
    }

    fn arrival(&mut self, bytes: &[u8], reply: Reply, stamps: Stamps, now: Micros) {
        self.arrival_as(bytes, None, reply, stamps, now);
    }

    /// An intent's arrival, numbered under `key` when given (the directory's, W11b), else its actor's. A check-only
    /// edit's ids are taken from [`Clock::check_next`], never the world's (#8271).
    fn arrival_as(
        &mut self,
        bytes: &[u8],
        key: Option<Vec<u8>>,
        reply: Reply,
        stamps: Stamps,
        now: Micros,
    ) {
        self.arrival_taken(bytes, key, reply, stamps, now);
        if self.checking {
            std::mem::swap(&mut self.next_intent, &mut self.check_next);
            self.checking = false;
        }
    }

    fn arrival_taken(
        &mut self,
        bytes: &[u8],
        key: Option<Vec<u8>>,
        reply: Reply,
        stamps: Stamps,
        now: Micros,
    ) {
        let mut intent = match Intent::read(bytes) {
            Ok(i) => i,
            Err(r) => {
                let unread = Answer::Unread {
                    reason: name(r.name),
                };
                let f = self.frame(&unread, &[]);
                self.replies.push((vec![reply], f, stamps));
                return;
            }
        };
        let Some(key) = key.or_else(|| actor_key(bytes)) else {
            return;
        };
        let (actor, sequence) = (intent.actor, intent.sequence);
        // #8271: a creator's edit marked check only: answered to its asker alone, refused or not ([`Clock::answered_as`]).
        // #8862: so is the question which edits the world still keeps for undo.
        let edits = intent.verb.as_str() == edit::wire::VERB;
        let kept = edits
            .then(|| edit::wire::kept_asked(&intent.parameters))
            .flatten();
        let tried = edits
            .then(|| edit::wire::try_asked(&intent.parameters))
            .flatten();
        let question = kept.is_some() || tried.is_some();
        let check = edits && (question || edit::wire::check_only(&intent.parameters) == Ok(true));
        if check {
            std::mem::swap(&mut self.next_intent, &mut self.check_next);
            self.checking = true;
        }
        // #11637: a cancel that names itself: its client asks what became of the act it sent under this number.
        let asks = intent.verb.as_str() == "souls:cancel" && intent.replaces == Some(sequence);
        // Sent again while still open (a gateway's resend after a reconnect): answered once, to both.
        if let Some(t) = &mut self.trying
            && (&t.key, t.sequence) == (&key, sequence)
        {
            return t.waiters.push(reply);
        }
        if let Some(&id) = self.in_flight.get(&(key.clone(), sequence)) {
            if let Some(o) = self.open.get_mut(&id) {
                o.waiters.push(reply.clone());
                // Asked after (#11637): it is under way, and goes on.
                if asks
                    && !self.progress.iter().any(|p| p.0 == id)
                    && let Some(due) = self.deadlines.of(id)
                {
                    self.progress.push((
                        id,
                        vec![reply],
                        actor,
                        sequence,
                        (due - now).max(0),
                        None,
                    ));
                }
            }
            return;
        }
        let mut waiting = self.leaves_waiting.iter_mut();
        if let Some(w) = waiting.find(|w| w.key == key && w.intent.sequence == sequence) {
            return w.waiters.push(reply);
        }
        match self.sequences.seen(&key, sequence) {
            Seen::Kept(f) => return self.replies.push((vec![reply], f, stamps)),
            Seen::Stale => {
                let f = self.frame(&self.refusal(actor, sequence, "intent.stale-seq"), &[]);
                return self.replies.push((vec![reply], f, stamps));
            }
            Seen::Fresh => {}
        }
        let mut ids = Vec::new();
        replica::unnamed::ids(&intent.to_value(), &mut |id| ids.push(id));
        self.arriving = Some((key.clone(), sequence, ids));
        // #11637: asked after, and it never came: the number is closed here, before anybody is born or woken for a
        // question. While acts wait for their Soul's birth, the question waits behind them: answered now, it would make
        // those with a lower number stale. One a restart found open is told as any other request under its number.
        if asks
            && !self.reopened.contains_key(&(key.clone(), sequence))
            && !self.waits_for_birth(actor)
        {
            let a = self.refusal(actor, sequence, "order-not-open");
            return self.answered(key, sequence, None, None, &a, (vec![reply], stamps));
        }
        // #8271: a check-only edit from anyone but a creator is refused here, before a Soul's act asks for its birth or
        // wakes its body: a check writes nothing.
        if check && !matches!(actor, Actor::Creator(_)) {
            let a = self.refusal(actor, sequence, "edit.not-the-creator");
            return self.answered_as(check, key, sequence, None, None, &a, (vec![reply], stamps));
        }
        // #11555: tried in a process of its own, to the world's creator alone; one try at a time.
        if let Some((acts, again)) = tried {
            let why = match self.creator.is(actor) {
                Some(true) => match self.ask_try(actor, acts, again) {
                    Ok(()) => {
                        self.trying = Some(Trying {
                            key,
                            sequence,
                            actor,
                            waiters: vec![reply],
                            stamps,
                        });
                        return;
                    }
                    Err(why) => why,
                },
                Some(false) => "edit.not-the-creator",
                None => "edit.creator-not-read-yet",
            };
            let a = self.refusal(actor, sequence, why);
            return self.answered_as(check, key, sequence, None, None, &a, (vec![reply], stamps));
        }
        // #8862: read from memory and answered at once, to the world's creator alone.
        if let Some(before) = kept {
            let a = match self.creator.is(actor) {
                Some(true) => {
                    let (mut edits, older) = self.history.told(before, edit::kept::EDITS_MOST);
                    // An operator of the site is not told what is in a closed container, only that there is more.
                    if replica::operator::acts(actor) {
                        edits
                            .iter_mut()
                            .for_each(edit::kept::Edit::leave_closed_out);
                    }
                    Answer::Kept {
                        actor,
                        sequence,
                        edits,
                        older,
                    }
                }
                Some(false) => self.refusal(actor, sequence, "edit.not-the-creator"),
                None => self.refusal(actor, sequence, "edit.creator-not-read-yet"),
            };
            return self.answered_as(check, key, sequence, None, None, &a, (vec![reply], stamps));
        }
        // A Soul with no body here waits for its birth (C3); a leave has nothing to retire.
        if let Some(soul) = self.unborn(&intent) {
            if intent.verb.as_str() == LEAVE {
                let a = self.refusal(actor, sequence, "soul-not-embodied");
                return self.answered_as(
                    check,
                    key,
                    sequence,
                    None,
                    None,
                    &a,
                    (vec![reply], stamps),
                );
            }
            // A Soul its owner retired is never born again (W11b).
            if self
                .directory
                .as_ref()
                .is_some_and(|(d, _)| d.retired.contains(&soul))
            {
                let a = self.refusal(actor, sequence, "soul-retired");
                return self.answered_as(
                    check,
                    key,
                    sequence,
                    None,
                    None,
                    &a,
                    (vec![reply], stamps),
                );
            }
            // A join's look that is not one (#7565): refused by name, never dropped.
            if intent.verb.as_str() == JOIN
                && intent.parameters.contains_key(&JOIN_LOOK)
                && join_look(&intent.parameters).is_none()
            {
                let a = self.refusal(actor, sequence, "look.malformed");
                return self.answered_as(
                    check,
                    key,
                    sequence,
                    None,
                    None,
                    &a,
                    (vec![reply], stamps),
                );
            }
            // And a join's body that is not one of this world's (#11034).
            if intent.verb.as_str() == JOIN
                && let Err(why) = self.asked_body(&intent.parameters)
            {
                let a = self.refusal(actor, sequence, why);
                return self.answered_as(
                    check,
                    key,
                    sequence,
                    None,
                    None,
                    &a,
                    (vec![reply], stamps),
                );
            }
            if let Some(l) = self.life.as_mut() {
                let entry = l.entry;
                // Refused `soul-embodied` only when a birth is already waiting: this intent waits with it.
                let _ = l.life.ask(Birth {
                    soul,
                    entry,
                    asked: now,
                });
                l.unborn.push((soul, bytes.to_vec(), reply, stamps));
            }
            return;
        }
        if let Some(f) = self.arrivals.as_mut() {
            // One write per line, unbuffered, so a killed world leaves every line it took.
            let hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
            // A reflex (#3764) is named: its Soul's client sent it, not its agent.
            let reflex = if intent.reflex { " reflex" } else { "" };
            let _ = f.write_all(format!("{hex} {sequence}{reflex}\n").as_bytes());
        }
        if intent.verb.as_str() == skills::wear::VERB {
            return self.wear(&intent, key, (reply, stamps), now);
        }
        if intent.verb.as_str() == skills::wear::LOOK_VERB {
            return self.look(&intent, key, (reply, stamps), now);
        }
        let mut value = intent.to_value();
        keep_arg_names(&mut value);
        // Every text the intent would be logged with must be a name the log's reader takes (#3765). A malformed word
        // (an act's `sit_down:undefined`, a form argument, an edit's or a set-down's) is a backstop: the intent's own
        // checks keep their names, and one that passes them all is refused `intent.text-not-a-name` where it would be
        // taken, before anything is written, logged without its intent. Words are bytes (T8), so none is a text.
        let unnamed = replica::effects::not_a_name(&value).is_some();
        let form = words::form(&intent);
        // A turn into an activity is its members' alone: refused before its words are kept when the speaker is not one.
        let mut members = BTreeSet::new();
        if let words::Form::Members(activity) = form {
            match self
                .body_of(&intent)
                .and_then(|b| words::members(self.replica.tree(), activity, b))
            {
                Ok(m) => members = m,
                Err(reason) => {
                    let a = self.refusal(actor, sequence, reason);
                    return self.answered_as(
                        check,
                        key,
                        sequence,
                        None,
                        None,
                        &a,
                        (vec![reply], stamps),
                    );
                }
            }
        }
        // #8719: a line said to what is no body is refused before its words are kept too, by one name whatever it is.
        if let Err(reason) = words::to_a_body(self.replica.tree(), form, &intent) {
            let reason = if unnamed { TEXT_NOT_A_NAME } else { reason };
            let a = self.refusal(actor, sequence, reason);
            return self.answered_as(check, key, sequence, None, None, &a, (vec![reply], stamps));
        }
        // A line with nothing to see in it is refused before its words are kept too.
        if let Err(r) = words::something_said(form, &intent) {
            let a = self.refused(actor, sequence, &r);
            return self.answered_as(check, key, sequence, None, None, &a, (vec![reply], stamps));
        }
        let mut kept = Vec::new();
        // #8271: a check-only edit writes nothing, so it keeps no words: one that carries some is refused by name.
        if check && has_words(&value) {
            let a = self.refusal(actor, sequence, CHECK_WORDS);
            return self.answered_as(check, key, sequence, None, None, &a, (vec![reply], stamps));
        }
        if has_words(&value) {
            // The words go to the store and the intent is logged with their references (V1b); refused, it is logged
            // without its intent.
            // A creator's edit with no body (#3699: an event's words) keeps them for everyone, as its author. Words a
            // form writes into a field everyone reads are everyone's (#3712).
            let author = match (self.body_of(&intent), intent.actor) {
                (Ok(b), _) => {
                    let public =
                        match (form, &intent.target) {
                            (words::Form::Other, Some(Target::Node(node))) => self
                                .forms
                                .public_words(self.replica.tree(), *node, intent.verb.as_str()),
                            _ => false,
                        };
                    let audience = match public {
                        true => Audience::Everyone,
                        false => words::audience(form, b),
                    };
                    Ok((b, audience))
                }
                (Err(_), Actor::Creator(c)) => Ok((c, Audience::Everyone)),
                (Err(e), _) => Err(e),
            };
            let r = author.and_then(|(b, seen_by)| {
                words::keep(value, &self.text, seen_by, b, &mut kept).map_err(|r| r.name)
            });
            value = match r {
                Ok(v) => v,
                Err(reason) => {
                    let a = self.refusal(actor, sequence, reason);
                    return self.answered_as(
                        check,
                        key,
                        sequence,
                        None,
                        None,
                        &a,
                        (vec![reply], stamps),
                    );
                }
            };
            // The edit is read from the intent as logged, so it holds the words' references, never their bytes.
            if matches!(intent.actor, Actor::Creator(_)) {
                let read = encode(&value)
                    .map_err(|_| "intent.unread")
                    .and_then(|b| Intent::read(&b).map_err(|r| r.name));
                match read {
                    Ok(i) => intent = i,
                    Err(reason) => {
                        let a = self.refusal(actor, sequence, reason);
                        return self.answered_as(
                            check,
                            key,
                            sequence,
                            None,
                            None,
                            &a,
                            (vec![reply], stamps),
                        );
                    }
                }
            }
        }
        if expired(intent.expiry, now) {
            let a = self.refusal(actor, sequence, "intent.expired");
            return self.answered_as(
                check,
                key,
                sequence,
                None,
                Some(value),
                &a,
                (vec![reply], stamps),
            );
        }
        // #8311: an act a restart found open, never answered, is taken again under the id it had: the same bytes only.
        // Another request under its key and sequence is refused `intent-key-reused`, as a form's is, and never takes
        // that id. One refused after taking it is answered under it ([`Clock::reopening`]), so its receipt ends.
        let reopened = match check {
            true => None,
            false => self.reopened.remove(&(key.clone(), sequence)),
        };
        if let Some(r) = &reopened
            && r.digest != replica::ids::sha256(bytes)
        {
            let a = self.refused(
                actor,
                sequence,
                &Refusal {
                    name: "intent-key-reused",
                    detail: replica::world_model::show(r.id),
                },
            );
            return self.answered(key, sequence, None, Some(value), &a, (vec![reply], stamps));
        }
        let kept_until = reopened.as_ref().map(|r| r.expiry);
        let reopened = reopened.map(|r| r.id);
        self.reopening = reopened.map(|id| (key.clone(), sequence, id));
        let Some(id) = reopened.or_else(|| Id::new(self.lineage, self.next_intent)) else {
            let a = self.refusal(actor, sequence, "intent.ids-exhausted");
            return self.answered_as(
                check,
                key,
                sequence,
                None,
                Some(value),
                &a,
                (vec![reply], stamps),
            );
        };
        // B16: an agent's act (never a reflex, #3764) wakes a body the wind-down holds, on this tick; the act then runs.
        if let (true, Ok(body)) = (intent.agent_act(), self.body_of(&intent))
            && let Some(b) = self.bodies.as_mut()
        {
            b.agent_acted(body, now);
            // #11082: a word goes with a walk. Anything else it does ends one that the world has it take, and the world's
            // tries to bring the two of a dance together (#12188).
            if crate::words::form(&intent) == crate::words::Form::Other {
                b.ends_lead(body);
                (self.engine.iter_mut()).for_each(|e| e.begins_itself(body));
            }
            // #5774: and ends the away step off's hold on its links (its step back is dropped in `agent_acted`).
            self.forms.acted(body);
        }
        // A leave retires the Soul's body (C3).
        if let (Actor::Soul(soul), true) =
            (actor, intent.verb.as_str() == LEAVE && self.life.is_some())
        {
            if unnamed {
                let a = self.refusal(actor, sequence, TEXT_NOT_A_NAME);
                return self.answered_as(
                    check,
                    key,
                    sequence,
                    None,
                    None,
                    &a,
                    (vec![reply], stamps),
                );
            }
            let earlier = self.leaves_waiting.iter().find(|w| w.soul == soul);
            let until = earlier
                .map_or(now + LEAVE_WAITS_MOST, |w| w.until)
                .min(intent.expiry)
                .min(kept_until.unwrap_or(Micros::MAX));
            if self.leave_waits(soul, until, now) {
                // Recorded, so its number is never given again (#5911).
                if let (None, Ok(body)) = (kept_until, self.body_of(&intent)) {
                    self.next_intent += 1;
                    self.inputs.push(Input::Intent {
                        id,
                        soul: body,
                        verb: intent.verb.clone(),
                        words: None,
                    });
                }
                self.reopening = None;
                let row = Reopened {
                    id,
                    key: key.clone(),
                    sequence,
                    expiry: until,
                    digest: replica::ids::sha256(bytes),
                };
                self.opened.insert(id, row);
                self.new_opened.push(id);
                // Accepted now, with how long it can take at most; the crew says what it waits for.
                self.progress
                    .push((id, vec![reply.clone()], actor, sequence, until - now, None));
                let asked = (now, self.holds_alone(soul));
                self.leaves_waiting.push(LeaveWaiting {
                    asked,
                    soul,
                    id,
                    key,
                    value,
                    intent,
                    until,
                    waiters: vec![reply],
                    stamps,
                });
                return;
            }
            return self.leave(
                soul,
                (id, kept_until.is_none()),
                (key, sequence, value),
                &intent,
                (vec![reply], stamps),
                now,
            );
        }
        // A say, a whisper or a describe writes its entry now and is answered after its tick's sync (V1b).
        if form != words::Form::Other {
            let entry = match self.body_of(&intent) {
                Ok(b) if self.replica.node(b).is_some() => {
                    let env = words::envelope(self.replica.version(), now, id, actor, b);
                    words::entry(form, &value, &kept, b, members, env)
                }
                Ok(_) => Some(Err("intent.no-body")),
                Err(e) => Some(Err(e)),
            };
            if let Some(entry) = entry {
                if unnamed && entry.is_ok() {
                    let a = self.refusal(actor, sequence, TEXT_NOT_A_NAME);
                    return self.answered_as(
                        check,
                        key,
                        sequence,
                        None,
                        None,
                        &a,
                        (vec![reply], stamps),
                    );
                }
                let reason = match entry {
                    Ok(e) => {
                        // A private turn's public record goes in the same part (#3775).
                        let public = words::public_record(form, &e);
                        let all = std::iter::once(e).chain(public).collect();
                        self.write_all(all).err().map(|r| r.name)
                    }
                    Err(r) => Some(r),
                };
                if reason.is_none() && form == words::Form::Say {
                    self.said_to(&intent, &value);
                }
                let a = match reason {
                    None => {
                        self.next_intent += 1;
                        Answer::Receipt {
                            actor,
                            sequence,
                            intent: id,
                            entries: self.receipts.entries(id).to_vec(),
                            names: BTreeMap::new(),
                        }
                    }
                    Some(r) => self.refusal(actor, sequence, r),
                };
                let id = matches!(a, Answer::Receipt { .. }).then_some(id);
                return self.answered_as(
                    check,
                    key,
                    sequence,
                    id,
                    Some(value),
                    &a,
                    (vec![reply], stamps),
                );
            }
        }
        // #3705 (today's `stop`): a cancel naming an open act of the same actor ends it where the body stands, as its
        // deadline would: a walk stops in this tick (`act.stopped`), a form's run is left, and a sit, a lie or a rise,
        // short, runs to its end. The cancel is answered with a receipt and recorded as an input, so a replay agrees.
        if intent.verb.as_str() == "souls:cancel"
            && let Some((&open, o)) = self
                .open
                .iter()
                .find(|(_, o)| o.actor == actor && Some(o.sequence) == intent.replaces)
        {
            let (stopped, body) = (o.sequence, o.body);
            // E14b: stopped after its form sat the body on another thing's seat and linked it, it is still seated.
            let how = match self
                .forms
                .still_seated(self.replica.tree(), self.bodies.as_ref(), body)
            {
                true => acts::STILL_SEATED,
                false => STOPPED,
            };
            // #9477: a load on its way down comes down, and its act is answered as done when it rests.
            let down = self.engine.as_ref().is_some_and(|e| e.coming_down(open));
            let cut = match down {
                true => Some(Cut::Finishing),
                false => self.bodies.as_mut().and_then(|b| b.cancel(open)),
            };
            self.forms.leave(
                self.replica.tree(),
                self.bodies.as_mut(),
                body,
                Some(open),
                now,
            );
            if cut == Some(Cut::Stopped) {
                self.note(open, MOVE_ENDED, Some(STOPPED), now);
            }
            if cut != Some(Cut::Finishing) {
                self.stop_put(open, now);
                self.end(open, |c| c.refusal(actor, stopped, how));
            }
            self.next_intent += 1;
            self.inputs.push(Input::Intent {
                id,
                soul: body,
                verb: intent.verb.clone(),
                words: None,
            });
            let a = Answer::Receipt {
                actor,
                sequence,
                intent: id,
                entries: Vec::new(),
                names: BTreeMap::new(),
            };
            return self.answered(
                key,
                sequence,
                Some(id),
                Some(value),
                &a,
                (vec![reply], stamps),
            );
        }
        // #5373: bound while loaded, a carrier's walk that does not name its crew, its own standing order, and any
        // act not the crew's own are refused `in-a-crew` (`Engine::bound`); a cancel is always taken. An edit drives
        // no body.
        let at = match &intent.target {
            Some(Target::Node(n)) => Some(*n),
            _ => None,
        };
        if intent.verb.as_str() != "souls:cancel"
            && !matches!(intent.kind(), Ok(Kind::Edit))
            && let Ok(body) = self.body_of(&intent)
            && let Some(r) = self.engine.as_ref().and_then(|e| {
                let (tree, verb) = (self.replica.tree(), intent.verb.as_str());
                e.bound(tree, body, verb, at, &intent.parameters)
                    .or_else(|| {
                        // #9470: a standing part's holder that it needs does not walk away from it.
                        let c = &self.bodies.as_ref()?.runner.controller;
                        e.holder_stays(tree, c, body, verb, at, &intent.parameters)
                    })
            })
        {
            let a = self.refused(actor, sequence, &r);
            return self.answered_as(
                check,
                key,
                sequence,
                None,
                Some(value),
                &a,
                (vec![reply], stamps),
            );
        }
        // Standing orders are accepted once and recorded now; their later inputs and named ends are logged.
        if matches!(intent.kind(), Ok(Kind::Order)) || intent.verb.as_str() == "souls:cancel" {
            // #8920: the hiding rule at an order's intake. A cancel is never asked: a Soul may always let go.
            let hidden = match (&intent.target, self.body_of(&intent), intent.actor) {
                (Some(Target::Node(t)), Ok(body), Actor::Soul(_)) => {
                    self.forms.hides_from(self.replica.tree(), *t, body)
                }
                _ => false,
            };
            // #8933: an order is answered here, so the places of the thing it names are judged now if they wait.
            // Not at the world's first tick, before its places are first read: they are then judged later that tick.
            if let (Some(Target::Node(t)), true) = (&intent.target, self.carried_read) {
                self.ground_asked.insert(*t);
                self.places_follow();
            }
            // #9143: an order to wait in line for a role names the role's link and how many it takes; both are checked
            // against the thing's entry here, where the entries are, before the order is read. A thing that is not there has
            // no entry to check against: the order itself answers that (#3915).
            let there = |t: Id| !hidden && self.replica.tree().handle(t).is_some();
            let role = match (
                intent.verb.as_str(),
                &intent.target,
                intent.parameters.get(&2),
            ) {
                ("souls:queue", Some(Target::Node(t)), Some(Value::Text(link))) if there(*t) => {
                    let most = self.forms.role_most(self.replica.tree(), *t, link.as_str());
                    match (most, intent.parameters.get(&3)) {
                        (Some(m), Some(Value::Uint(n))) if m == *n => Ok(()),
                        (Some(m), _) => Err(Refusal {
                            name: "order-queue-role",
                            detail: format!("{} takes {m}: parameter 3", link.as_str()),
                        }),
                        (None, _) => Err(Refusal {
                            name: "order-queue-role",
                            detail: format!("{} is no link of this thing", link.as_str()),
                        }),
                    }
                }
                _ => Ok(()),
            };
            let result = role
                .and_then(|()| {
                    self.body_of(&intent).map_err(|name| Refusal {
                        name,
                        detail: String::new(),
                    })
                })
                .and_then(|body| match self.bodies.as_mut() {
                    Some(_) if unnamed => Err(Refusal {
                        name: TEXT_NOT_A_NAME,
                        detail: String::new(),
                    }),
                    Some(b) => crate::orders::accept_asked(
                        b,
                        self.replica.tree(),
                        &intent,
                        body,
                        id,
                        now,
                        hidden,
                    ),
                    None => Err(Refusal {
                        name: "orders-off",
                        detail: String::new(),
                    }),
                });
            let effects = self
                .bodies
                .as_mut()
                .map(|b| std::mem::take(&mut b.orders.log))
                .unwrap_or_default();
            let result = result.and_then(|()| self.write_all(effects));
            let answer = match result {
                Ok(()) => {
                    self.next_intent += 1;
                    self.inputs.push(Input::Intent {
                        id,
                        soul: self.body_of(&intent).unwrap_or(self.zone),
                        verb: intent.verb.clone(),
                        words: None,
                    });
                    Answer::Receipt {
                        actor,
                        sequence,
                        intent: id,
                        entries: self.receipts.entries(id).to_vec(),
                        names: BTreeMap::new(),
                    }
                }
                Err(r) => self.refused(actor, sequence, &r),
            };
            let accepted = matches!(answer, Answer::Receipt { .. }).then_some(id);
            return self.answered(
                key,
                sequence,
                accepted,
                Some(value),
                &answer,
                (vec![reply], stamps),
            );
        }
        // #9143: a place others wait in line for goes to the head of their line: an act that would take that role is
        // refused to anyone else while the role has no more room than those waiting.
        // The head it is offered to sends that act itself: its order is done, and the role is kept for it.
        if let (Some(Target::Node(t)), Some(b), Ok(body)) =
            (&intent.target, self.bodies.as_ref(), self.body_of(&intent))
            && let Some(link) = crate::orders::role_at(b, *t)
            && self
                .forms
                .takes_role(self.replica.tree(), *t, intent.verb.as_str(), link.as_str())
            // A thing kept from this body is refused by the hiding rule, which says nothing of who waits there.
            && !self.forms.hides_from(self.replica.tree(), *t, body)
        {
            if let Some((_, r)) = crate::orders::line_refuses(b, self.replica.tree(), body, *t) {
                let answer = self.refused(actor, sequence, &r);
                return self.answered(
                    key,
                    sequence,
                    None,
                    Some(value),
                    &answer,
                    (vec![reply], stamps),
                );
            }
            if let Some(b) = self.bodies.as_mut() {
                crate::orders::took(b, body, *t, now);
            }
        }
        // A sit by kind (#3178) is a seat's own form, its seat bound when it starts.
        let mut by_kind = match self.bodies {
            Some(_) => {
                kind_sit(&intent).or_else(|| bare_form(&intent).map(|f| Ok(vec![Rank::Offered(f)])))
            }
            None => None,
        };
        // A move goes to the bodies when the world has them (I4b); anything else is a form's act.
        let moved = match self.bodies {
            Some(_) if by_kind.is_some() => None,
            Some(_) if !self.forms.fixture_sit(self.replica.tree(), &intent) => self
                .body_of(&intent)
                .ok()
                .and_then(|b| bodies::read(&intent, b)),
            _ => None,
        };
        let spotted = match self.bodies {
            Some(_) => spot_of(
                &intent,
                self.body_of(&intent),
                id.counter(),
                Cause::Intent(id),
            ),
            None => None,
        };
        let verb = engine::Verb::of(intent.verb.as_str());
        // The build's step an edit is, kept once the edit is open: one refused before leaves nothing.
        let mut named_step = None;
        let taken = match (spotted, moved, verb, intent.kind()) {
            _ if by_kind.is_some() => match by_kind.as_ref().map(Result::as_ref) {
                Some(Err(r)) => Err(*r),
                _ => self.body_of(&intent).map(|body| {
                    Taken::Form(Act {
                        id: id.counter(),
                        cause: Cause::Intent(id),
                        actor,
                        body,
                        candidates: Vec::new(),
                        recheck: None,
                        pinned: None,
                        spot: None,
                    })
                }),
            },
            (Some(a), _, _, _) => a.map(Taken::Form),
            (None, Some(m), _, _) => m.map(Taken::Move),
            // The engine's own acts (C2): activities, offers and carrying, by verb.
            (None, None, Some(v), _) => self.body_of(&intent).map(|body| {
                Taken::Engine(engine::Act {
                    id,
                    soul: match actor {
                        Actor::Soul(s) => s,
                        _ => body,
                    },
                    body,
                    verb: v,
                    target: match &intent.target {
                        Some(Target::Node(n)) => Some(*n),
                        _ => None,
                    },
                    params: intent.parameters.clone(),
                })
            }),
            // An edit (G1b): checked off the clock thread, committed at a tick through `sim::edit`.
            (None, None, None, Ok(Kind::Edit)) => {
                match (self.editing, edit::wire::asked(&intent.parameters)) {
                    (false, _) => Err("edit.not-the-creator"),
                    (true, Ok(edit::wire::Asked::Undo)) => Ok(Taken::Undo(false, None)),
                    (true, Ok(edit::wire::Asked::Redo)) => Ok(Taken::Undo(true, None)),
                    (true, Ok(edit::wire::Asked::UndoOf(f))) => Ok(Taken::Undo(false, Some(f))),
                    (true, Ok(edit::wire::Asked::RedoOf(f))) => Ok(Taken::Undo(true, Some(f))),
                    (true, Ok(edit::wire::Asked::Batch(_, step))) => {
                        match edit::wire::edit_of(&intent, id) {
                            Some(edit) => {
                                named_step = step;
                                let stood = edit::wire::stood(&intent.parameters);
                                let through = edit::Through {
                                    ops: edit::wire::through(&intent.parameters)
                                        .unwrap_or_default(),
                                    sent: edit.ops.len() as u64,
                                };
                                Ok(Taken::Edit(Sent {
                                    edit,
                                    stood: stood.unwrap_or_default(),
                                    through,
                                }))
                            }
                            None => Err("intent.not-an-edit"),
                        }
                    }
                    // The questions were answered as they came (#8862, #11555).
                    (
                        true,
                        Ok(edit::wire::Asked::Kept(_) | edit::wire::Asked::Try(..)) | Err(_),
                    ) => Err("intent.not-an-edit"),
                }
            }
            // A Soul puts its held thing down (E4, #3604): checked off the clock thread, committed at a tick.
            (None, None, None, _) if intent.verb.as_str() == crate::setdown::VERB => {
                match (self.edits.is_some(), self.body_of(&intent)) {
                    (false, _) => Err("setdown-off"),
                    (true, Err(e)) => Err(e),
                    (true, Ok(body)) => {
                        // #8906: where its ride has it is read by the clock, not at a tick the world owes.
                        let clock = self.opened(now);
                        let planned = self.replica.version();
                        // Whose Soul the body is, as whose a thing is asks it, also when the creator drives it.
                        let soul = self.soul_of(actor, body);
                        crate::setdown::read(&intent, id, body, planned, (now, clock))
                            .map(|a| Taken::SetDown(crate::setdown::Ask { soul, ..a }))
                    }
                }
            }
            (None, None, None, _) => self.body_of(&intent).and_then(|body| {
                act_of(&intent, body, id.counter(), Cause::Intent(id)).map(Taken::Form)
            }),
        };
        let taken = match taken {
            Ok(t) => t,
            Err(reason) => {
                let a = self.refusal(actor, sequence, reason);
                return self.answered_as(
                    check,
                    key,
                    sequence,
                    None,
                    Some(value),
                    &a,
                    (vec![reply], stamps),
                );
            }
        };
        let form_args = if matches!(&taken, Taken::Form(a) if self.bodies.is_some() && a.spot.is_none())
        {
            match thing_args(&value) {
                Ok(args) => args,
                Err(reason) => {
                    let a = self.refusal(actor, sequence, reason);
                    return self.answered_as(
                        check,
                        key,
                        sequence,
                        None,
                        None,
                        &a,
                        (vec![reply], stamps),
                    );
                }
            }
        } else {
            acts::Args::default()
        };
        // #7246: a form's put that names a place, not a slot (a body's `put thing=.. at=..`), is the set-down E4
        // checks, taken here as `hands:set-down` is: the same check, the same commit, one receipt. A put is aimed only
        // at what its Soul may see: aimed at anything else it goes to its start, which answers for a thing not there.
        let set_down = match &taken {
            Taken::Form(a) if self.bodies.is_some() && a.spot.is_none() => {
                let tree = self.replica.tree();
                let by_soul = matches!(intent.actor, Actor::Soul(_));
                (a.candidates.first())
                    .filter(|c| !(by_soul && self.forms.hides_from(tree, c.this, a.body)))
                    .and_then(|c| (self.forms).set_down_of(tree, c.this, &c.form, &form_args))
            }
            _ => None,
        };
        let taken = match (set_down, taken) {
            (None, taken) => taken,
            (Some(Err(reason)), taken) => {
                // #9990: an argument left out is said with what it takes.
                let left_out = match &taken {
                    Taken::Form(f) if reason == "arg-missing" => f.candidates.first().map(|c| {
                        let (tree, bodies) = (self.replica.tree(), self.bodies.as_ref());
                        let act = (f.body, c.this, c.form.as_str());
                        let told = self.forms.put_left_out(tree, bodies, act, &form_args, now);
                        self.told(actor, sequence, f.body, &told)
                    }),
                    _ => None,
                };
                let a = left_out.unwrap_or_else(|| self.refusal(actor, sequence, reason));
                return self.answered_as(
                    check,
                    key,
                    sequence,
                    None,
                    None,
                    &a,
                    (vec![reply], stamps),
                );
            }
            (Some(Ok(_)), _) if self.edits.is_none() => {
                let a = self.refusal(actor, sequence, "setdown-off");
                return self.answered_as(
                    check,
                    key,
                    sequence,
                    None,
                    None,
                    &a,
                    (vec![reply], stamps),
                );
            }
            (Some(Ok((thing, word, anchor))), Taken::Form(a)) => {
                // #8906: where its ride has it is read by the clock, not at a tick the world owes.
                let clock = self.opened(now);
                Taken::SetDown(crate::setdown::Ask {
                    id,
                    soul: self.soul_of(intent.actor, a.body),
                    body: a.body,
                    thing,
                    word,
                    anchor,
                    facing: replica::kinds::place::Facing::AsItWas,
                    planned: self.replica.version(),
                    at: now,
                    clock,
                })
            }
            (Some(Ok(_)), taken) => taken,
        };
        if unnamed {
            let a = self.refusal(actor, sequence, TEXT_NOT_A_NAME);
            return self.answered_as(check, key, sequence, None, None, &a, (vec![reply], stamps));
        }
        let body = match &taken {
            Taken::Form(a) => a.body,
            Taken::Move(m) => m.body,
            // An edit drives no body: its deadline is kept under its actor.
            Taken::Edit(e) => match e.actor {
                Actor::Soul(a) | Actor::Creator(a) => a,
                Actor::World => self.zone,
            },
            Taken::Undo(..) => match actor {
                Actor::Soul(a) | Actor::Creator(a) => a,
                Actor::World => self.zone,
            },
            Taken::Engine(a) => a.body,
            Taken::SetDown(a) => a.body,
        };
        // #3700: a private thing is its owner's alone, whatever reaches it: a bare sit or lie, a fixture's seat, an
        // engine act (a lift's thing too) or a form. Checked once here, on the intent's target, before any dispatch.
        // A walk up to it uses nothing, an edit is the creator's, and letting go is nobody's to forbid. One's own body
        // and what is in its hand are one's own, whoever's the place is.
        let uses = match &taken {
            Taken::Edit(_) => false,
            Taken::Move(m) if matches!(m.ask, replica::move_check::Ask::Walk { .. }) => false,
            taken => !self.lets_go(&intent, taken),
        };
        // #8901: a thing kept from the Soul in a closed container is answered as a thing not in the world, as a form's
        // is (#8878), on the paths that do not start in the form runner: a set-down, a put that names a place, an
        // engine act. Asked before whose a thing is: `object.private` would say it is there.
        if let Some(gone) = self.hidden_named(&taken) {
            let r = Refusal {
                name: "thing-missing",
                detail: acts::gone_words(gone),
            };
            let a = self.refused(actor, sequence, &r);
            return self.answered_as(check, key, sequence, None, None, &a, (vec![reply], stamps));
        }
        // #8920: hiding before privacy on every path. A private thing that is also kept from the Soul in a closed
        // container is never answered `object.private`, which would say it is there and somebody's. A form the runner
        // starts, a move and an engine act go on to their own hiding rule (the runner's and the walk's answer for a
        // thing not in the world; an engine act that reaches here lets go, which is never refused); any other path
        // answers here as for a thing not in the world.
        let mut private_leave = None;
        match self
            .private_to(&intent, &taken, actor, body)
            .filter(|_| uses)
        {
            None => {}
            Some(Private::Hidden(gone)) => {
                let own_rule = match &taken {
                    Taken::Form(a) => self.bodies.is_some() && a.spot.is_none(),
                    Taken::Move(_) | Taken::Engine(_) => true,
                    _ => false,
                };
                if !own_rule {
                    let r = Refusal {
                        name: "thing-missing",
                        detail: acts::gone_words(gone),
                    };
                    let a = self.refused(actor, sequence, &r);
                    return self.answered_as(
                        check,
                        key,
                        sequence,
                        None,
                        None,
                        &a,
                        (vec![reply], stamps),
                    );
                }
            }
            Some(Private::Seen(words)) => {
                // Access to a plan can change after joining. A Soul still owns its
                // departure. A generic reopened request has no proof of which join
                // was meant. Parked departures resume from their own rows instead.
                if let (Actor::Soul(_), Taken::Engine(a), None) = (actor, &taken, reopened)
                    && let Some(join) = self.engine.as_ref().and_then(|e| e.leave_join(a))
                {
                    private_leave = Some(Box::new(join));
                } else {
                    let r = Refusal {
                        name: "object.private",
                        detail: words,
                    };
                    let a = self.refused(actor, sequence, &r);
                    return self.answered_as(
                        check,
                        key,
                        sequence,
                        None,
                        None,
                        &a,
                        (vec![reply], stamps),
                    );
                }
            }
        }
        if reopened.is_none() {
            self.next_intent += 1;
        }
        // #8271: a check-only edit leaves no input record either.
        // The recorder's input (K12): the intent by id and verb; its words, were there any, by reference only.
        if !check {
            self.inputs.push(Input::Intent {
                id,
                soul: body,
                verb: intent.verb.clone(),
                words: None,
            });
        }
        // A creator's edit, undo or redo is answered while its creator still waits (#6285, [`EDIT_ANSWERED_WITHIN`]).
        // A bulk edit (over the agents' frame limit, a landform) is waited for 120 s: it keeps the act's deadline.
        let edit =
            matches!(&taken, Taken::Edit(_) | Taken::Undo(..)) && bytes.len() as u64 <= INTENT_MOST;
        let due = intent.expiry.min(
            self.opened(now)
                .saturating_add(open_for(edit, self.deadline)),
        );
        // (`opened` records this tick's `Late` input once, at its first call: here, after the intent's own, unless a
        // set-down's or a form's intake read the clock above (#8906), which puts it before. A live run and its replay
        // take the same path, so they record the same order.)
        self.deadlines.open(body, id, due);
        self.in_flight.insert((key.clone(), sequence), id);
        if matches!(&taken, Taken::Engine(a) if matches!(a.verb, engine::Verb::SetDown | engine::Verb::Put))
        {
            let context = SetDownAnswer {
                id,
                key: key.clone(),
                actor,
                sequence,
            };
            self.pending_setdowns.insert(id, context.clone());
            self.new_setdown_answers.push(context);
        } else if !check {
            // #8311: kept until it is answered, so a restart before then knows its id.
            self.opened.insert(
                id,
                Reopened {
                    id,
                    key: key.clone(),
                    sequence,
                    expiry: intent.expiry,
                    digest: replica::ids::sha256(bytes),
                },
            );
            self.new_opened.push(id);
        }
        self.reopening = None;
        let untold =
            matches!(&taken, Taken::Engine(a) if a.verb == engine::Verb::SetDown).then_some(due);
        let unheard = matches!(&taken, Taken::Move(_));
        if let Some((build, name)) = named_step {
            self.steps.insert(id, sim::edit::undo::Step { build, name });
        }
        self.open.insert(
            id,
            Open {
                private_leave,
                actor,
                key,
                sequence,
                body,
                expiry: intent.expiry,
                intent: value,
                waiters: vec![reply],
                stamps,
                check,
                untold,
                unheard,
            },
        );
        // #5373: a loaded carrier's walk that names its crew is kept until it starts, to lead the crew.
        if let (Taken::Move(m), Some(e)) = (&taken, self.engine.as_mut()) {
            e.mark_walk(id, m.body, &intent.parameters);
        }
        // Moving-group rule 3: a walk's parameter 3, a carry's heading at its goal (`[x, z]`), kept until it starts.
        if let (Taken::Move(_), Some(Value::Array(h))) = (&taken, intent.parameters.get(&3))
            && let [Some(x), Some(z)] = [
                h.first().and_then(acts::int_of),
                h.get(1).and_then(acts::int_of),
            ]
            && h.len() == 2
        {
            self.headings.insert(id, [x, z]);
        }
        match taken {
            // A move aimed at a described spot (E2) is resolved by a checker even with bodies, and bound at commit.
            Taken::Form(act) if self.bodies.is_none() || act.spot.is_some() => {
                if let Some(m) = &self.measures {
                    m.to_check(id.counter(), stamps.0[1]);
                }
                // #8822: in lockstep, checked on the copy out now, which every lockstep tick waits for before it runs
                // (the live version as the tick began): never on this tick's, published (6) while a thread may or
                // may not have taken it yet.
                let mut act = act;
                if self.lockstep {
                    act.pinned = Some(checkers::Pinned(self.publisher.latest()));
                }
                // Counted once a checker can answer it (#8788): a pool with no thread left takes nothing.
                if self.acts.send(act).is_ok() {
                    self.outstanding += 1;
                }
            }
            Taken::Move(m) => self.moving.push((id, m)),
            // With bodies, a form's act goes to the form runner at the next tick (C2), not to the checkers.
            Taken::Form(act) => {
                if let Some(Ok(ranks)) = by_kind.take() {
                    self.by_kind.insert(id, (ranks, intent.clone()));
                }
                let i = acts::intent(id, intent.expiry, actor, bytes);
                self.forming.push((id, act, i, form_args));
            }
            Taken::Engine(a) => self.engine_acts.push(a),
            // #10197: who asks is looked at before the line, as for a check-only edit: a creator or a creator's helper.
            Taken::Edit(_) | Taken::Undo(..) if !matches!(actor, Actor::Creator(_)) => {
                // In the checker's words.
                let detail = match &taken {
                    Taken::Undo(..) => "only the world's creator undoes",
                    _ => "only the world's creator edits it, or a claim's helper under that claim",
                };
                let r = Refused {
                    op: None,
                    name: "edit.not-the-creator",
                    detail: detail.into(),
                };
                self.end(id, |c| c.edit_refusal(actor, sequence, &r));
            }
            // #5216: the checker's line has its own limit; past it an edit, an undo or a redo is refused by name, never
            // left to wait. Nothing of it is kept, so it is sent again as it was.
            Taken::Edit(_) | Taken::Undo(..)
                if self.edits.as_ref().is_some_and(EditQueue::full) =>
            {
                measures::EDIT_CHECKS.refused();
                let r = Refused {
                    op: None,
                    name: EDIT_BUSY,
                    detail: format!(
                        "{EDITS_WAITING_MOST} edits or undos are waiting to be checked: send it again"
                    ),
                };
                self.end(id, |c| c.edit_refusal(actor, sequence, &r));
            }
            Taken::Edit(e) => match reserve_edit(
                &e,
                self.lineage,
                &mut self.next_intent,
                self.edits.as_ref().map_or(0, |q| {
                    buildsafe::parts_ids(&e, &q.parts, self.replica.tree())
                        .saturating_add(crate::edit_joins::live_joint_ids(&e, &self.replica))
                }),
            ) {
                Ok(reserved) => {
                    let (e, end) = (Arc::new(e), self.next_intent);
                    let job = CheckJob::Edit(id, Arc::clone(&e), reserved.clone(), end);
                    self.ask_edit(job, id, Some((e, reserved, end)), (actor, sequence));
                }
                Err(r) => self.end(id, |c| c.edit_refusal(actor, sequence, &r)),
            },
            // Previewed on the history here (lookups only), judged and mapped off the clock, written at a tick.
            Taken::Undo(redo, of) => {
                let world = edit::World {
                    creator: match actor {
                        Actor::Creator(c) => c,
                        _ => self.zone,
                    },
                    kinds: BTreeMap::new(),
                };
                let history = &self.history;
                let would = history.preview(redo, of, &self.replica, &world, actor, now);
                let open = |w: &sim::edit::undo::Preview| {
                    let tree = self.replica.tree();
                    self.closed.open_to_operator(actor, tree, &w.effects, true)
                };
                match would.and_then(|w| open(&w).map(|()| w)) {
                    Ok(would) => {
                        let job = CheckJob::Undo(Box::new((id, actor, redo, would)));
                        self.ask_edit(job, id, None, (actor, sequence));
                    }
                    Err(r) => self.end(id, |c| c.edit_refusal(actor, sequence, &r)),
                }
            }
            Taken::SetDown(a) => self.plan_set_down(a, (0, false), (actor, sequence)),
        }
    }

    /// The edit, undo or redo `id`, as `job`, to the line of what makes the walkers a new map (#10418), and the edit kept as
    /// it was sent until it is answered; refused at once when there is no checker.
    fn ask_edit(
        &mut self,
        job: CheckJob,
        id: Id,
        edit: Option<(Arc<Sent>, Minter, u64)>,
        (actor, sequence): (Actor, u64),
    ) {
        if self.asks_in_turn(job, false) {
            let once = Again {
                edit,
                whole: 0,
                placed: 0,
            };
            self.asked_edits.insert(id, once);
        } else {
            self.end(id, |c| c.edit_refusal(actor, sequence, &no_checker()));
        }
    }

    /// `job` to the line of what makes the walkers a new map ([`EditQueue::in_turn`]): whether there is a checker. In a
    /// world without walkers no map is made, and it goes at once.
    fn asks_in_turn(&mut self, job: CheckJob, again: bool) -> bool {
        let Some(q) = &self.edits else {
            return false;
        };
        let (walkers, edits) = (self.bodies.is_some(), job.edits());
        let ends = matches!(job, CheckJob::SetDown(_));
        let taken = match walkers {
            true => q.in_turn(job, again, ends),
            false => q.sent(job),
        }
        .is_ok();
        if taken && edits {
            q.waits_one_more();
        }
        if taken && !walkers {
            self.edit_job_out();
        }
        taken
    }

    /// Whether the edit or undo `id` is looked at once more, whole, since the walkers' map changed while it was (#10418):
    /// [`LOOKED_AGAIN`] times.
    fn looks_again(&mut self, id: Id) -> bool {
        self.asked_edits.get_mut(&id).is_some_and(|a| {
            a.whole += 1;
            a.whole <= LOOKED_AGAIN
        })
    }

    /// The edit `id` as it was sent, before the others in the line.
    fn edit_again(&mut self, id: Id) -> bool {
        let sent = self.asked_edits.get(&id).and_then(|a| a.edit.clone());
        sent.is_some_and(|(e, reserved, end)| {
            self.asks_in_turn(CheckJob::Edit(id, e, reserved, end), true)
        })
    }

    /// Whether the bodies about the edit or undo `id` are placed once more, since they walked on, came or went while it
    /// was looked at: [`PLACED_AGAIN`] times.
    fn places_bodies_again(&mut self, id: Id) -> bool {
        self.asked_edits.get_mut(&id).is_some_and(|a| {
            a.placed += 1;
            a.placed <= PLACED_AGAIN
        })
    }

    /// Whether tick `n` writes no new map of the walkers' (#10418), though one may be back: a form's Soul waits for its
    /// way. A way is asked for on the map as it is, found off the clock, and good for that map alone: from the asking to
    /// the answer is two ticks, in which no new map may come.
    ///
    /// So whoever lost the answer to ten maps in a row ([`acts::Acts::ways_asked`]) and still asks in the tick after the
    /// tenth is answered before the next one is written, [`WAYS_FIRST`] ticks at most: a way that takes longer waits for
    /// ten more maps before one waits for it again ([`acts::Acts::ways_late`]). Nobody loses more whose way is found in
    /// that time, and new askers hold up nothing.
    fn ways_first(&mut self, n: i64) -> bool {
        let Some((map, at)) = &self.last_map else {
            return false;
        };
        if n == at + 1 {
            self.ways_first = self.forms.ways_asked(map);
        }
        if n > at + WAYS_FIRST {
            self.forms.ways_late(&std::mem::take(&mut self.ways_first));
        }
        self.ways_first.retain(|w| self.forms.way_waits(w));
        !self.ways_first.is_empty()
    }

    /// What is back with a new map of the walkers' goes apart, in a tick that writes none; what came without one, or was
    /// refused, stays and is done.
    fn maps_apart(&mut self) -> MapsKept {
        fn apart<T>(list: &mut Vec<T>, maps: impl Fn(&T) -> bool) -> Vec<T> {
            let (with, without) = std::mem::take(list).into_iter().partition(maps);
            *list = without;
            with
        }
        let written = |r: &crate::assembly::Ready| r.step != crate::assembly::Step::Probe;
        MapsKept {
            edited: apart(&mut self.edited, |(_, k, _)| {
                matches!(k, Ok((_, _, _, _, Some(_), ..)))
            }),
            undone: apart(&mut self.undone, |(_, k)| {
                k.as_ref().is_ok_and(|k| k.maps.is_some())
            }),
            // A change of body makes a new map too: the others go round it as wide as it is then.
            worn: apart(&mut self.worn, |(_, k)| k.is_ok()),
            set_down: apart(&mut self.set_down, |(_, k)| matches!(k, Ok((_, Some(_))))),
            held: apart(&mut self.held_back, |(_, k)| matches!(k, Ok(Some(_)))),
            several: self.several.take(),
            seated: apart(&mut self.seated, |(r, k, _)| {
                written(r) && matches!(k, Ok(Some(pm)) if pm.maps.is_some())
            }),
            owed: std::mem::take(&mut self.owed_back),
        }
    }

    /// Those come back in their places, for the next tick.
    fn maps_kept(&mut self, kept: MapsKept) {
        fn first<T>(list: &mut Vec<T>, kept: Vec<T>) -> bool {
            let any = !kept.is_empty();
            let rest = std::mem::replace(list, kept);
            list.extend(rest);
            any
        }
        self.maps_wait = [
            first(&mut self.edited, kept.edited),
            first(&mut self.undone, kept.undone),
            first(&mut self.worn, kept.worn),
            first(&mut self.set_down, kept.set_down),
            first(&mut self.held_back, kept.held),
            kept.several.is_some(),
            first(&mut self.seated, kept.seated),
            first(&mut self.owed_back, kept.owed),
        ]
        .contains(&true);
        if kept.several.is_some() {
            self.several = kept.several;
        }
    }

    /// Whether another crew, on the ground that the take `r` changes with `maps`, raises a part, or holds one up that waits
    /// in the line to be put in its place (#10418). It goes first: the world walks a crew that raises a part, and nothing
    /// is put in its place on ground where the world walks somebody. What lies on the ground can wait; what is held up
    /// can't.
    fn held_up_beside(
        &self,
        r: &crate::assembly::Ready,
        maps: &buildsafe::PreparedMaps,
    ) -> Option<Id> {
        let (Some(q), Some(e)) = (&self.edits, &self.engine) else {
            return None;
        };
        if r.step != crate::assembly::Step::Taken {
            return None;
        }
        let near = |b: &Id| maps.rebinds.iter().any(|t| t.before.moved.id == *b);
        let put = |w: &InLine| match &w.job {
            CheckJob::Part(job) => job.0.step.seating().then_some(job.0.activity),
            _ => None,
        };
        let turns = q.turns.borrow();
        let puts = turns.line.iter().filter_map(put);
        puts.chain(e.raises_on_their_way())
            .find(|a| *a != r.activity && e.holders(*a).iter().any(near))
    }

    /// A crew's part that stands in the line (#10418) or is with the checker's thread (#9242) is not back yet: that is none
    /// of the time after which its raise, or the world's own step for a build, is taken for lost. In a large world a check
    /// may take long, and one given up meanwhile was begun again and never written. A thread that ends hands back what it
    /// had ([`Clock::line_gone`]).
    fn crews_wait(&mut self, now: Micros) {
        let (Some(q), Some(e)) = (&self.edits, &mut self.engine) else {
            return;
        };
        let turns = q.turns.borrow();
        let line = turns.line.iter().filter_map(|w| w.job.crew());
        for crew in line.chain(turns.crew) {
            e.raise_waits(crew);
            e.step_waits(crew, now);
        }
    }

    /// The next job that makes the walkers a new map, once the last one's is written or refused (#10418): the line's and
    /// an owed map take turns. With a set-down or a pick-up go all those that come next in the line, to share one map
    /// ([`several`]). One whose asker was answered meanwhile (its time was up) is passed over.
    fn map_turn(&mut self) -> Option<CheckJob> {
        if self.maps_wait {
            return None;
        }
        let raising = self.engine.iter().flat_map(|e| e.raises_on_their_way());
        let raising: Vec<Id> = raising.collect();
        let mut together: Vec<CheckJob> = Vec::new();
        loop {
            let q = self.edits.as_ref()?;
            let mut turns = q.turns.borrow_mut();
            // An owed map that is back is out no more, though it waits for its tick.
            let owed = self.owed.is_out() && self.owed_back.is_empty();
            if owed || !turns.out.is_empty() || turns.last && self.owed.waits() {
                return None;
            }
            let Some(job) = turns.pick(&raising, !together.is_empty()) else {
                break;
            };
            let asker = match job.turn() {
                Some(Turn::Edit(id) | Turn::Undo(id) | Turn::SetDown(id)) => Some(id),
                _ => None,
            };
            if asker.is_none_or(|id| self.open.contains_key(&id)) {
                let shares = job.shares();
                together.push(job);
                if !shares || turns.most.is_some_and(|most| together.len() >= most) {
                    break;
                }
                continue;
            }
            drop(turns);
            match (job.edits(), asker) {
                (true, _) => q.back(),
                (_, Some(id)) => _ = self.set_down_out.remove(&id),
                _ => {}
            }
        }
        if let (Some(q), Some(true)) = (&self.edits, together.first().map(CheckJob::shares)) {
            q.turns.borrow_mut().most = None;
        }
        match together.len() {
            0 | 1 => together.pop(),
            _ => Some(CheckJob::Several(together)),
        }
    }

    /// Until when act `id` stays open although its time is up, because what it does waits for the walkers' next map
    /// (#10418): that is the world's own work and none of the act's time, which stands still meanwhile. Some acts have two
    /// ticks and no more, and in a crowd each would be told that its time was up before its turn came. In the line it is
    /// asked again as often as need be; with the checker's thread it waits as long as an act stays open from its arrival.
    /// `None` for an act that waits for no map, a creator's ([`EDIT_ANSWERED_WITHIN`]) and one past its intent's expiry.
    fn waits_for_a_map(&self, id: Id, now: Micros) -> Option<Micros> {
        let o = self.open.get(&id)?;
        if expired(o.expiry, now) || self.asked_edits.contains_key(&id) {
            return None;
        }
        // Lifts written as one part go by the first one's act.
        let of = |r: &crate::assembly::Ready| r.answer_intent() == Some(id);
        let with = self.together.iter().find(|(_, m)| m.iter().any(of));
        let id = with.map_or(id, |(first, _)| *first);
        // Back, it is written or refused within a few ticks ([`Clock::ways_first`]).
        let back = self.held_back.iter().any(|(k, _)| *k == id)
            || self.set_down.iter().any(|(k, _)| *k == id)
            || self.is_one_of_several(id)
            || self.seated.iter().any(|(r, ..)| Turn::part(r).act() == id);
        let since = match back {
            true => None,
            false => self.edits.as_ref()?.turns.borrow().waits(id)?,
        };
        let until = since.unwrap_or(now).saturating_add(self.deadline);
        (now < until).then_some(until)
    }

    /// What an act that ran out of time is told, beside the name: why, and what next.
    fn late_words(&self, id: Id) -> &'static str {
        let mapped = self.held.contains_key(&id) || self.set_down_out.contains_key(&id);
        if self.asked_edits.contains_key(&id) {
            LATE_EDIT
        } else if mapped || self.begins.contains(&id) {
            LATE_MAP
        } else {
            LATE_NEXT
        }
    }

    /// `job`, whose turn it is, to the checker's thread.
    fn map_asked(&mut self, job: CheckJob, now: Micros) {
        let Some(q) = &self.edits else { return };
        let out = match &job {
            CheckJob::Several(all) => all.iter().filter_map(CheckJob::turn).collect(),
            one => one.turn().into_iter().collect(),
        };
        let lands = job.lands().cloned().unwrap_or_default();
        let crew = job.crew();
        match q.sent(job) {
            Ok(()) => {
                let mut turns = q.turns.borrow_mut();
                (turns.out, turns.since, turns.last) = (out, now, true);
                (turns.lands, turns.crew) = (lands, crew);
                drop(turns);
                self.edit_job_out();
            }
            Err(e) => self.map_unasked(e.0),
        }
    }

    /// `job` comes back unlooked at, since the checker's thread is gone: refused by name at the next tick.
    fn map_unasked(&mut self, job: CheckJob) {
        let gone = || Refusal {
            name: EDIT_NO_CHECKER,
            detail: no_checker().detail,
        };
        match job {
            CheckJob::Edit(id, ..) => self.edited.push((id, Err(no_checker()), None)),
            CheckJob::Undo(job) => self.undone.push((job.0, Err(no_checker()))),
            CheckJob::SetDown(a) => self.set_down.push((a.id, Err(gone().into()))),
            CheckJob::Held(job) => self.held_back.push((job.0, Err(gone()))),
            CheckJob::Several(all) => all.into_iter().for_each(|job| self.map_unasked(job)),
            CheckJob::Part(job) => self.seated.push((job.0, Err(no_map().into()), None)),
            _ => {}
        }
    }

    /// Sends set-down `a` to the checker, planned again `again` times so far; answered at once when there is none. One
    /// of a thing walkers go round makes them a new map, so it goes in its turn (#10418). `behind` all that waits there
    /// goes one whose place is where one of those puts something: planned before that one it would choose the same again.
    fn plan_set_down(
        &mut self,
        a: crate::setdown::Ask,
        (again, behind): (u32, bool),
        (actor, sequence): (Actor, u64),
    ) {
        let id = a.id;
        let round = sim::ground::walked_round(self.replica.tree(), a.thing);
        let job = CheckJob::SetDown(a.clone());
        let sent = if behind && let (Some(q), true) = (&self.edits, self.bodies.is_some()) {
            q.in_turn(job, false, false).is_ok()
        } else if round {
            self.asks_in_turn(job, again > 0)
        } else {
            let sent = self.edits.as_ref().is_some_and(|q| q.send(job).is_ok());
            if sent {
                self.edit_job_out();
            }
            sent
        };
        if sent {
            self.set_down_out.insert(id, (a, again));
        } else {
            self.end(id, |c| c.refusal(actor, sequence, EDIT_NO_CHECKER));
        }
    }

    /// The tick's checked set-downs (#3604): each still open, its thing still in the same hand and its new parent
    /// still there, is judged by G2's kept guard against the bodies as they stand now (lookups only) and written as
    /// one part under its intent, answered with one receipt; else refused by name, the thing left in the hand. One
    /// that puts down a thing walkers go round commits through the walkers' prepared maps as an edit does
    /// (`Bodies::commit_map`): the town they route on and the planner's copy take the same part, or nothing is written
    /// (`edit.map-unchecked` when no maps were prepared).
    ///
    /// One whose spot another thing came to rest on since its check is planned again on the world as it is now, before it
    /// is written ([`crate::setdown::came`], which also counts what forms and crews put there and is written after this:
    /// behind one that waits for its map);
    /// one whose maps went stale is refused before that. Of those that chose one spot in one tick the first is written, so
    /// each round there is one fewer; past [`SET_DOWN_AGAIN`] rounds it is refused by name, the thing still in the hand,
    /// and never written into another.
    ///
    /// `crews` are the crews' parts that wait for a tick that writes a new map.
    fn set_downs(&mut self, crews: &[PartChecked], now: Micros) {
        let mut kept = Vec::new();
        let landing = match self.set_down.is_empty() {
            true => [Vec::new(), Vec::new()],
            false => self.landing(crews),
        };
        for (id, checked) in std::mem::take(&mut self.set_down) {
            let mut checked = checked;
            let asked = self.set_down_out.remove(&id);
            let mut keep = |c: &mut Result<SetDownChecked, Told>| {
                if let Ok((_, Some(maps))) = c {
                    kept.push(std::mem::take(&mut maps.surfaces));
                }
            };
            let Some(o) = self.open.get(&id) else {
                keep(&mut checked);
                continue;
            };
            let (actor, sequence, asker) = (o.actor, o.sequence, o.body);
            if expired(o.expiry, now) {
                keep(&mut checked);
                self.end(id, |c| c.refusal(actor, sequence, "intent.expired"));
                continue;
            }
            let soul = match actor {
                Actor::Soul(s) => s,
                _ => o.body,
            };
            if let (Ok((_, Some(maps))), Some(b)) = (&mut checked, &self.bodies)
                && let Err(r) = b.check_map(maps)
            {
                keep(&mut checked);
                // #10418: somebody walked by, or the ground changed: planned again on the world as it is now.
                if prepared_again(r.name)
                    && let Some((a, again)) = &asked
                    && *again < self.set_down_again
                {
                    let (mut a, again) = (a.clone(), *again);
                    let clock = self.opened(now);
                    (a.planned, a.at, a.clock) = (self.replica.version(), now, clock);
                    self.plan_set_down(a, (again + 1, false), (actor, sequence));
                    continue;
                }
                // #8744: a stale one with its words, which say why and the next step; any other by its name, as before.
                if matches!(r.name, "edit.stale" | "edit.body-stale") {
                    self.end(id, |c| c.edit_refusal(actor, sequence, &r));
                } else {
                    let name = r.name;
                    self.end(id, |c| c.refusal(actor, sequence, name));
                }
                continue;
            }
            // #8921: the hiding rule asked again at the commit, of what its words named: a thing shut away since its
            // intake is answered as not there, as at intake, and the thing stays in the hand.
            // #8920: whatever its check answered. The checker plans on a copy that may be newer than the intake, so
            // its refusal (out of reach, no room, an overlap) can be about a thing shut away since: the body and the
            // things named are those kept at the intake, and a refusal's words about a hidden thing are never sent.
            let hidden = asked
                .as_ref()
                .map(|(a, _)| (a.body, a.named()))
                .or_else(|| checked.as_ref().ok().map(|(c, _)| (c.body, c.named)))
                .and_then(|(body, named)| {
                    self.first_hidden(self.replica.tree(), body, named.into_iter().flatten(), None)
                });
            if let Some(gone) = hidden {
                keep(&mut checked);
                let r = Refusal {
                    name: "thing-missing",
                    detail: acts::gone_words(gone),
                };
                self.end(id, |c| c.refused(actor, sequence, &r));
                continue;
            }
            // #8906: where a rider's seat is, as the check had it: by the clock, not at a tick the world owes. Read only
            // for a set-down being committed: a tick counted from past its start says so to the recorder.
            let clock = self.opened(now);
            // Whose Soul puts it down, and what it puts: what became of it is said when it is done.
            let puts = self.soul_of(actor, asker);
            let thing = checked.as_ref().ok().map(|(c, _)| c.thing);
            let again_on = checked.as_ref().ok();
            let again_on = again_on.and_then(|(c, _)| self.spot_taken(c, puts, &landing));
            if let (Some(behind), Some((mut a, again))) = (again_on, asked) {
                keep(&mut checked);
                if again < self.set_down_again {
                    (a.planned, a.at, a.clock) = (self.replica.version(), now, clock);
                    self.plan_set_down(a, (again + 1, behind), (actor, sequence));
                } else {
                    let r = Refusal {
                        name: "setdown.place-taken",
                        detail:
                            "others keep putting things down where it would go; next: ask again"
                                .into(),
                    };
                    self.end(id, |c| c.refused(actor, sequence, &r));
                }
                continue;
            }
            let done = checked.and_then(|(c, maps)| {
                let effects = self.set_down_effects((id, soul), &c, clock, now)?;
                outside_lowering(self.engine.as_ref(), &self.replica, &effects, None, now)?;
                let replica = &mut self.replica;
                let write = || {
                    applied(replica, effects)
                        .map(|p| sim::edit::Committed {
                            part: Arc::new(p),
                            names: BTreeMap::new(),
                        })
                        .map_err(|r| Refused {
                            op: None,
                            name: r.name,
                            detail: r.detail,
                        })
                };
                let done = match (&mut self.bodies, maps, c.walk) {
                    (Some(b), Some(mut maps), _) => b
                        .commit_map(&mut maps, write)
                        .map(|c| (c, Some(maps.checker.take()))),
                    // A thing walkers go round never reaches the world without its maps.
                    (Some(_), None, true) => Err(Refused {
                        op: None,
                        name: "edit.map-unchecked",
                        detail: "no walkers' map was prepared for the set-down".into(),
                    }),
                    // With no walkers the checker's town cuts the ground for it itself.
                    (_, _, walk) => write().map(|c| (c, walk.then_some(None))),
                };
                done.map_err(|r| {
                    Told::from(Refusal {
                        name: r.name,
                        detail: r.detail,
                    })
                })
            });
            match done {
                Ok((c, made)) => {
                    self.unsealed = true;
                    // The edit checker's town takes it too, with the ground made for it, as an edit's commit (G1e).
                    if let Some(w) = &self.walkers {
                        w.moved(&c.part, self.replica.version(), made);
                    }
                    self.receipts.index(&c.part.effects);
                    self.effects.extend(c.part.effects.iter().cloned());
                    self.keep_part(c.part);
                    if let Some(thing) = thing {
                        self.set_down_done(id, thing);
                    }
                }
                // #8833: with the place to stand its refusal names, when it names one.
                Err(t) => self.end(id, |c| c.told(actor, sequence, asker, &t)),
            }
        }
        if !kept.is_empty()
            && let Some(tx) = &self.edits
        {
            let _ = tx.send(CheckJob::Release(kept));
        }
    }

    /// Whether another thing came to rest since where the set-down `c` goes, or the place was made private to someone else
    /// than `puts` ([`crate::setdown::came`], [`crate::setdown::shut`]): then it is planned again, behind all that waits
    /// in the line when that is said, since what comes there is written after this (`landing`: [`Clock::landing`]).
    fn spot_taken(
        &self,
        c: &crate::setdown::Checked,
        puts: Id,
        [lands, waiting]: &[Vec<crate::setdown::Landing>; 2],
    ) -> Option<bool> {
        let (tree, rules) = (self.replica.tree(), self.engine.as_ref()?.hand_rules());
        let now =
            crate::setdown::came(tree, rules, c, lands) || crate::setdown::shut(tree, c, puts);
        let again = now || crate::setdown::came(tree, rules, c, waiting);
        again.then_some(!now)
    }

    /// What the set-down `c`, of act `id` by `soul`, writes as the world is now, its thing still in the same hand and G2's
    /// guard judged against the bodies as they stand; or why it is refused.
    fn set_down_effects(
        &self,
        (id, soul): (Id, Id),
        c: &crate::setdown::Checked,
        clock: Micros,
        now: Micros,
    ) -> Result<Vec<Effect>, Told> {
        let (tree, bodies) = (self.replica.tree(), self.bodies.as_ref());
        crate::setdown::still_held(tree, c)?;
        crate::setdown::still_near(tree, &self.boot, bodies, c, clock)?;
        let judged = match bodies {
            Some(b) => buildsafe::judged(c.souls.clone(), &buildsafe::moving(b)),
            None => c.souls.clone(),
        };
        crate::setdown::verdict(&c.guard.judge(&judged))?;
        let header = self.replica.header();
        let (cause, entries) = (Cause::Intent(id), c.entries.clone());
        Ok(sim::setdown::part(header, 0, now, soul, cause, entries)?.effects)
    }

    /// The same for one that shares its map ([`several`]). `None` when it is to be planned again; a refusal's words are
    /// [`Clock::set_downs`]'s, which both are given to.
    fn set_down_writes(
        &mut self,
        id: Id,
        c: &crate::setdown::Checked,
        landing: &[Vec<crate::setdown::Landing>; 2],
        now: Micros,
    ) -> Option<Result<Vec<Effect>, Told>> {
        let over = |name| {
            let detail = String::new();
            Some(Err(Refusal { name, detail }.into()))
        };
        let Some(o) = self.open.get(&id) else {
            return over("intent.expired");
        };
        let (actor, asker) = (o.actor, o.body);
        if expired(o.expiry, now) {
            return over("intent.expired");
        }
        let named = match self.set_down_out.get(&id) {
            Some((a, _)) => (a.body, a.named()),
            None => (c.body, c.named),
        };
        let given = named.1.into_iter().flatten();
        let hidden = self.first_hidden(self.replica.tree(), named.0, given, None);
        if hidden.is_some() {
            return over("thing-missing");
        }
        let clock = self.opened(now);
        let puts = self.soul_of(actor, asker);
        if self.spot_taken(c, puts, landing).is_some() {
            return None;
        }
        let soul = match actor {
            Actor::Soul(s) => s,
            _ => asker,
        };
        Some(self.set_down_effects((id, soul), c, clock, now))
    }

    /// The set-down of `thing` for act `id` is written: its receipt, with whose the thing counts as where it lies.
    fn set_down_done(&mut self, id: Id, thing: Id) {
        let Some(o) = self.open.get(&id) else { return };
        let (actor, sequence, asker) = (o.actor, o.sequence, o.body);
        let puts = self.soul_of(actor, asker);
        let whose = replica::who_may::counts_as(self.replica.tree(), thing, puts);
        self.end(id, |k| {
            let (intent, names) = (id, BTreeMap::new());
            let entries = k.receipts.entries(id).to_vec();
            match whose {
                Some(words) => Answer::ReceiptLeft {
                    actor,
                    sequence,
                    intent,
                    entries,
                    names,
                    left: vec![name(crate::setdown::COUNTS_AS)],
                    words,
                    stays: Vec::new(),
                    went: None,
                    next: None,
                },
                None => Answer::Receipt {
                    actor,
                    sequence,
                    intent,
                    entries,
                    names,
                },
            }
        });
    }

    /// The forms' asks for the places of things made where a body stands (#6520), each to the edit checker's thread as
    /// one job, counted outstanding until it comes back (lockstep waits for it, as for a set-down). With no checker
    /// each is refused at once (`edit.no-checker`); one that places nothing (a world without the engine's rules)
    /// refuses it `setdown-off`.
    fn makes_out(&mut self, now: Micros) {
        let asks = self.forms.make_asks();
        // #8906: where a maker's ride has it is read by the clock, not at a tick the world owes. Only when one asks:
        // a tick counted from past its start says so to the recorder.
        let clock = match asks.is_empty() {
            true => now,
            false => self.opened(now),
        };
        for (key, pose, kinds) in asks {
            let soul = match self.open.get(&key.intent).map(|o| o.actor) {
                Some(Actor::Soul(s)) => s,
                _ => key.body,
            };
            let ask = crate::setdown::MakeAsk {
                id: key.intent,
                soul,
                body: key.body,
                pose: Some(pose),
                kinds,
                planned: self.replica.version(),
                at: now,
                clock,
            };
            let sent = self
                .edits
                .as_ref()
                .is_some_and(|tx| tx.send(CheckJob::Make(Box::new((key, ask)))).is_ok());
            if sent {
                self.edit_job_out();
            } else {
                self.forms.made(
                    key,
                    Err(Refusal {
                        name: EDIT_NO_CHECKER,
                        detail: String::new(),
                    }),
                );
            }
        }
    }

    /// The engine's takes and seatings (0.135 A2) to the edit checker's thread, each to have the walkers' maps prepared
    /// from its part as a set-down's are; a seating refused at its track's end is answered here.
    fn parts_out(
        &mut self,
        (ready, refused): (Vec<crate::assembly::Ready>, Vec<(Id, Id, Refusal)>),
        now: Micros,
    ) {
        use crate::assembly::Step;
        for (id, _, r) in refused {
            // A kept leave's own safe step refused is not the leave's answer: the leave waits, says why once, and is
            // asked again.
            if let Some(said) = self
                .engine
                .as_mut()
                .and_then(|e| e.kept_step_done(self.replica.tree(), id, Some(&r), now))
            {
                self.say_kept(said);
                continue;
            }
            if let Some(o) = self.open.get(&id) {
                let (actor, sequence) = (o.actor, o.sequence);
                self.end(id, |c| c.refused(actor, sequence, &r));
            } else if let Some(e) = self.engine.as_mut() {
                let bodies = self.bodies.as_ref();
                let c = bodies.map(|b| &b.runner.controller);
                e.member_refused(self.replica.tree(), id, &r, now, c);
            }
        }
        let mut together = Vec::new();
        for mut r in ready {
            if matches!(r.step, Step::Taken | Step::Laid)
                && let Some(id) = r.answer_intent()
                && self.open.get(&id).is_some_and(asks_a_part)
            {
                self.begins.insert(id);
            }
            // Resolve resting geometry on the exact post-part state before the checker cuts its maps. The
            // resulting facts join the canonical part as well; neither reader invents a second geometry state.
            let geometry = (|| {
                let Some(engine) = self.engine.as_ref() else {
                    return Ok(Vec::new());
                };
                let mut tree = self.replica.tree().frozen();
                let mut effects = r.effects.clone();
                for (k, effect) in effects.iter_mut().enumerate() {
                    effect.envelope.sequence = tree.next() + k as u64;
                }
                tree.apply(
                    self.replica.header(),
                    &part_of(self.replica.header(), &effects)?,
                )?;
                let at = effects.last().map_or(0, |effect| effect.envelope.at);
                engine.resting_geometry(&tree, at)
            })();
            match geometry {
                Ok(effects) => r.effects.extend(effects),
                Err(reason) => {
                    self.seated.push((r, Err(reason.into()), None));
                    continue;
                }
            }
            // #7128: a tick's lifts are prepared and written as one part, so no one of them makes the others' maps
            // stale; one that part refused is prepared alone. A lift only takes a load off the ground; a landing,
            // which puts one down, is judged alone, with only its own holders not judged.
            if r.step == Step::GenericLift && !self.alone.remove(&r.activity) {
                together.push(r);
                continue;
            }
            self.part_job(r, now);
        }
        if together.len() > 1 {
            let r = crate::assembly::Ready {
                by: together[0].by,
                activity: together[0].activity,
                step: Step::Together,
                effects: together.iter().flat_map(|r| r.effects.clone()).collect(),
                // Every body is judged for a batch: one crew's holder is a stranger to another's lift. A batch so
                // refused is prepared again member by member, each with its own holders not judged.
                holders: Vec::new(),
            };
            // By that lift's act, not its crew: one ended meanwhile may be asked again before this is back (#9477).
            let key = r.answer_intent().unwrap_or(r.activity);
            self.together.insert(key, together);
            self.part_job(r, now);
        } else if let Some(r) = together.pop() {
            self.part_job(r, now);
        }
    }

    /// A crew's part to the edit checker's thread, to have the walkers' maps prepared from it; refused by name, with
    /// nothing written, when there is no checker, or when its check has failed twice and is not made again yet (#10427):
    /// that one is refused before it takes a turn.
    fn part_job(&mut self, r: crate::assembly::Ready, now: Micros) {
        if self.failed_steps.waits(&r, now) {
            let refused = check_jobs::failed(check_jobs::of_step(r.step));
            self.seated.push((r, Err(refused.into()), None));
            return;
        }
        // A landing judged only makes no map: it waits for nobody's.
        let probe = r.step == crate::assembly::Step::Probe;
        // One prepared again goes behind the others: what it waits for (a body that walks near it) may take a while.
        let first = |e: &Engine| e.first_try(r.activity);
        let ends = r.step.ends() && self.engine.as_ref().is_some_and(first);
        let job = CheckJob::Part(Box::new((
            r,
            self.replica.version(),
            check_times::Times::asked(),
        )));
        let unsent = match &self.edits {
            Some(q) if probe || self.bodies.is_none() => q.send(job).err().map(|e| e.0),
            Some(q) => q.in_turn(job, false, ends).err().map(|e| e.0),
            None => Some(job),
        };
        match unsent {
            Some(job) => self.map_unasked(job),
            None if probe || self.bodies.is_none() => self.edit_job_out(),
            None => {}
        }
    }

    /// What a kept leave's step said on its crew ([`engine::Engine::kept_step_done`]), written.
    fn say_kept(&mut self, said: Vec<Effect>) {
        if !said.is_empty()
            && let Err(error) = self.commit_forms(said)
        {
            eprintln!("worldd: why a leave waits was not said: {error}");
        }
    }

    /// Several crews' lifts written as one part (#7128), or refused. Written, each is told to the engine
    /// and its intent answered with its own entries. Refused, each is prepared again: alone, unless only the walkers'
    /// maps went stale, so the one that cannot be written is found and the others are written.
    fn together_written(
        &mut self,
        members: Vec<crate::assembly::Ready>,
        done: Result<Arc<Part>, crate::setdown::PartRefusal>,
        town: Option<(Arc<Part>, Option<sim::walk::town::Rebuilt>)>,
        now: Micros,
    ) {
        match done {
            Ok(part) => {
                self.unsealed = true;
                let (town, mine) = town.unwrap_or_else(|| (Arc::clone(&part), None));
                if let Some(w) = &self.walkers {
                    w.committed(town, self.replica.version(), mine);
                }
                self.receipts.index(&part.effects);
                self.effects.extend(part.effects.iter().cloned());
                self.keep_part(part);
                for m in members {
                    if let Some(e) = self.engine.as_mut() {
                        e.part_committed(
                            &m,
                            true,
                            now,
                            self.replica.tree(),
                            self.bodies.as_ref().map(|b| &b.runner.controller),
                        );
                    }
                    let open = m
                        .answer_intent()
                        .and_then(|id| self.open.get(&id).map(|o| (id, o.actor, o.sequence)));
                    if let Some((id, actor, sequence)) = open {
                        self.end(id, |k| Answer::Receipt {
                            actor,
                            sequence,
                            intent: id,
                            entries: k.receipts.entries(id).to_vec(),
                            names: BTreeMap::new(),
                        });
                    }
                }
            }
            Err(refused) => {
                let stale = prepared_again(refused.name);
                for m in members {
                    if !stale {
                        self.alone.insert(m.activity);
                    }
                    if self
                        .engine
                        .as_mut()
                        .is_some_and(|e| e.retry(m.clone(), now, self.replica.tree()))
                    {
                        continue;
                    }
                    self.alone.remove(&m.activity);
                    if let Some(e) = self.engine.as_mut() {
                        e.part_written(&m, false, now, self.replica.tree());
                    }
                    let open = m
                        .answer_intent()
                        .and_then(|id| self.open.get(&id).map(|o| (id, o.actor, o.sequence)));
                    if let Some((id, actor, sequence)) = open {
                        self.end(id, |c| c.refused(actor, sequence, &refused));
                    }
                }
            }
        }
    }

    /// The tick's checked takes and seatings (0.135 A2): each written as one part, guarded by the joined-part rule,
    /// through the walkers' prepared maps when it has them (`Bodies::commit_map`), so the ground walkers route on is
    /// rebuilt with it; then its intent is answered and the engine told, or refused by name, nothing written.
    fn crews_parts(&mut self, now: Micros) {
        let mut kept = Vec::new();
        for (mut r, mut checked, times) in std::mem::take(&mut self.seated) {
            // #9568: read before anything below ends what it names.
            let of = self
                .engine
                .as_ref()
                .map_or((None, None), |e| e.check_is_for(&r));
            // #10427: a check that failed is made once more at once; failed again, or refused without one meanwhile, it
            // is the crew's answer.
            let failed = checked.as_ref().is_err_and(|e| e.name == EDIT_FAILED);
            let once = times.is_some() && self.failed_steps.checked(&r, failed, now) == 1;
            // A cancelled fit's callback belongs to that request alone. Even retry and
            // part_written would act on a replacement fit by the same crew.
            if r.step == crate::assembly::Step::ExplicitPut
                && !(r
                    .answer_intent()
                    .is_some_and(|id| self.open.contains_key(&id))
                    && self.engine.as_ref().is_some_and(|e| e.current_put(&r)))
            {
                if let Ok(Some(pm)) = &mut checked {
                    kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                }
                continue;
            }
            // #7353: a landing judged only: its guard's verdict, against the bodies as they stand now, goes back to the
            // engine and nothing is written. Clear unless a body is in its way; stale, asked again.
            if r.step == crate::assembly::Step::Probe {
                let mut proof = None;
                let answer = match &mut checked {
                    Ok(Some(pm)) => {
                        kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                        let verdict = self.bodies.as_ref().map_or(Ok(Vec::new()), |b| {
                            let mut bodies =
                                buildsafe::judged(pm.souls.clone(), &buildsafe::moving(b));
                            bodies.retain(|w| !pm.holders.contains(&w.body));
                            let classes = b.classes();
                            let result = pm.judge(&bodies, &classes);
                            if matches!(&result, Ok(v) if v.is_empty())
                                && let Some(m) = &pm.maps
                                && pm
                                    .ground_check
                                    .is_some_and(|c| self.ground_writes.current(c).is_ok())
                            {
                                proof = Some(engine::LandingProof {
                                    basis: Arc::clone(&m.before),
                                    judged: bodies,
                                    classes,
                                    unmapped: self.ground_writes.unmapped,
                                });
                            }
                            result
                        });
                        match verdict {
                            Ok(v) if !v.is_empty() => Some(Err(v)),
                            Ok(_) => Some(Ok(())),
                            // #7584: a body that took a class the guards were not made for: asked again.
                            Err(u) => {
                                eprintln!("worldd: carry.landing-unjudged: {u}");
                                None
                            }
                        }
                    }
                    Ok(None) => Some(Ok(())),
                    Err(e) if !e.unsafe_bodies.is_empty() => Some(Err(e.unsafe_bodies.clone())),
                    // It could not be worked out: its crew keeps holding it and is told so.
                    Err(_) if failed && !once => Some(Err(Vec::new())),
                    // With no checker, nothing is judged off the clock: its own guard judges it as it lands.
                    Err(_) if self.edits.is_none() => Some(Ok(())),
                    // Not judged (its maps late, or the ground not yet read after a start): asked again.
                    Err(e) => {
                        eprintln!("worldd: carry.landing-unjudged: {}", e.reason.name);
                        None
                    }
                };
                say_checked(
                    &r,
                    of,
                    times.as_ref(),
                    match &answer {
                        Some(Ok(())) => "clear",
                        Some(Err(_)) if failed => EDIT_FAILED,
                        Some(Err(_)) => "body-in-the-way",
                        None => "unjudged",
                    },
                    now,
                );
                if let Some(e) = self.engine.as_mut() {
                    e.probe_answered(&r, answer, proof, now);
                }
                continue;
            }
            // A load going back down to where it was lifted from is prepared again on every tick, and never set down on
            // the clock: while its check is not made again it only waits.
            if failed
                && times.is_none()
                && let Some(e) = self.engine.as_mut()
                && e.goes_back_later(&r)
            {
                continue;
            }
            // #9351: a successful check or a retry can name a rest which
            // is no longer there. No effects or answer from that check.
            if r.step == crate::assembly::Step::GenericLanding
                && self.engine.as_mut().is_none_or(|e| {
                    e.landing_changed(
                        self.replica.tree(),
                        &r,
                        self.bodies
                            .as_ref()
                            .map(|b| (&b.runner.controller, &b.slots)),
                    ) || e.fit_landing_occupied(
                        self.replica.tree(),
                        &r,
                        self.bodies.as_ref().map(|b| &b.runner.controller),
                        now,
                    )
                })
            {
                if let Ok(Some(pm)) = &mut checked {
                    kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                }
                say_checked(&r, of, times.as_ref(), "changed-or-occupied", now);
                continue;
            }
            // #7128: a lift written after the tick it was prepared for starts now.
            engine::Engine::lift_from(&mut r.effects, now);
            if let (Ok(Some(pm)), Some(b)) = (&mut checked, &self.bodies)
                && let Some(maps) = &mut pm.maps
                && let Err(e) = b.check_map(maps)
            {
                kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                checked = Err(Refusal {
                    name: e.name,
                    detail: e.detail,
                }
                .into());
            }
            if let Ok(Some(pm)) = &mut checked
                && let Some(maps) = &mut pm.maps
                && let Some(other) = self.held_up_beside(&r, maps)
            {
                kept.push(std::mem::take(&mut maps.surfaces));
                // It stands in the line until that one is done ([`Turns::pick`]).
                if let Some(q) = &self.edits {
                    q.turns.borrow_mut().beside.insert(r.activity, other);
                }
                checked = Err(Refusal {
                    name: "edit.body-stale",
                    detail: HELD_UP_BESIDE.into(),
                }
                .into());
            }
            let ground_check = checked
                .as_ref()
                .ok()
                .and_then(|pm| pm.as_ref()?.ground_check);
            if let (Some(check), Ok(Some(pm))) = (ground_check, &mut checked)
                && let Err(e) = self.ground_writes.current(check)
            {
                kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                checked = Err(e.into());
            }
            // G2's guard, judged again against the bodies as they stand now (lookups only), as a set-down's is.
            if let (Ok(Some(pm)), Some(b)) = (&mut checked, &self.bodies) {
                let mut bodies = buildsafe::judged(pm.souls.clone(), &buildsafe::moving(b));
                bodies.retain(|w| !pm.holders.contains(&w.body));
                if let Err(e) = pm.commit_verdict(&bodies, &b.classes()) {
                    kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                    checked = Err(e);
                }
            }
            // #7128: a member may leave while the checker prepares a lift; a cancelled lift is never written.
            let members = if r.step == crate::assembly::Step::Together {
                let key = r.answer_intent().unwrap_or(r.activity);
                self.together.remove(&key).unwrap_or_default()
            } else {
                vec![r.clone()]
            };
            if let Some(engine) = self.engine.as_ref()
                && let Some(reason) = members.iter().find_map(|m| engine.ready_current(m).err())
            {
                if let Ok(Some(pm)) = &mut checked {
                    kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                }
                checked = Err(reason.into());
            }
            // #9477: nor is a part's take, raise or lay-down whose own act has ended since. One the world makes for
            // the bay's safety under another act (a holder's leave: the rest lay its part down) goes on whatever became
            // of that act's answer, and is not in `begins`.
            if matches!(
                r.step,
                crate::assembly::Step::Taken | crate::assembly::Step::Laid
            ) && r
                .answer_intent()
                .is_some_and(|id| self.begins.contains(&id) && !self.open.contains_key(&id))
            {
                if let Ok(Some(pm)) = &mut checked {
                    kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                }
                checked = Err(Refusal {
                    name: STOPPED,
                    detail: "its act ended before it was written".into(),
                }
                .into());
            }
            // #8800: a carrier may have taken something up since the lift's check.
            if let (Some(engine), Some(b)) = (&self.engine, &self.bodies)
                && let Some(full) = members.iter().find_map(|m| {
                    engine
                        .hands_current(&b.runner.controller, self.replica.tree(), m)
                        .err()
                })
            {
                if let Ok(Some(pm)) = &mut checked {
                    kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                }
                checked = Err(full.into());
            }
            // #9493: a load let down with nobody at it: anything may have come under it or to its place since.
            if r.step == crate::assembly::Step::LetDown
                && let (Some(e), Some(b)) = (&self.engine, &self.bodies)
                && let Err(changed) =
                    e.still_lets_down(self.replica.tree(), &b.runner.controller, &r, now)
            {
                if let Ok(Some(pm)) = &mut checked {
                    kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                }
                checked = Err(changed.into());
            }
            // The world's own step for a build that stood still: the build may have gone on by itself since.
            if r.step == crate::assembly::Step::Forced
                && let Some(e) = &self.engine
                && let Err(changed) = e.still_forced(self.replica.tree(), &r)
            {
                if let Ok(Some(pm)) = &mut checked {
                    kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                }
                checked = Err(changed.into());
            }
            // #8725: a body may have taken a place of what a crew lifts or takes since its check: refused by that name,
            // also where the guard above saw it, so the refusal says the way out.
            let crew: Vec<Id> = members
                .iter()
                .flat_map(|m| m.holders.iter().copied())
                .collect();
            if let Err(used) = self.still_free(&r.effects, &crew) {
                if let Ok(Some(pm)) = &mut checked {
                    kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                }
                checked = Err(used.into());
            }
            // #8920: the hiding rule asked again of a prepared lift's or take's load: shut away in a closed container
            // while the walkers' maps were prepared, it is not lifted. It ends as a thing not in the world, in the
            // intake's words, and the prepared carry is cancelled as for any refusal here. Asked last (#8969), so no
            // later check's words (hands full, a place taken) are said of a load out of sight.
            if let Some(gone) = members.iter().find_map(|m| self.hidden_prepared(m)) {
                if let Ok(Some(pm)) = &mut checked {
                    kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                }
                checked = Err(Refusal {
                    name: "thing-missing",
                    detail: acts::gone_words(gone),
                }
                .into());
            }
            // And whose the load of a prepared lift is: made private to somebody outside the crew meanwhile, it stays.
            if checked.is_ok()
                && let Some(r) = members.iter().find_map(|m| self.private_prepared(m))
            {
                if let Ok(Some(pm)) = &mut checked {
                    kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                }
                checked = Err(r.into());
            }
            // The walkers' map takes the part as they see it (`town_part`), the replica the whole part.
            let town = checked
                .as_ref()
                .ok()
                .and_then(|m| m.as_ref())
                .and_then(|m| m.maps.as_ref())
                .map(|m| Arc::clone(&m.part));
            let lifts = if r.step == crate::assembly::Step::GenericLift {
                tilt::admissions(self.replica.tree(), &r.effects)
            } else {
                Vec::new()
            };
            // #9568: the ground prepared for the part, for the checker's own town to install as it does an edit's: cut
            // again there it would lack the crew's node, and that town would be built whole. Not while a load is owed
            // its map: that town may hold the load already, and the walkers' ground, which this one follows, does not.
            let mut mine = None;
            let none_owed = !self.owed.any();
            let done = checked.and_then(|pm| {
                let mut maps = pm.and_then(|pm| pm.maps);
                mine = maps
                    .as_mut()
                    .and_then(|m| m.checker.take())
                    .filter(|_| none_owed);
                let owner = (r.step == crate::assembly::Step::GenericLanding).then_some(r.activity);
                outside_lowering(self.engine.as_ref(), &self.replica, &r.effects, owner, now)?;
                let (replica, structure) = (&mut self.replica, &self.structure);
                // #5374 review: the bay's waits as this part leaves it, from the world at its commit.
                let mut effects =
                    crate::assembly::waits_at_commit(replica, structure, r.effects.clone());
                for (k, e) in effects.iter_mut().enumerate() {
                    e.envelope.sequence = replica.version() + k as u64;
                    // Preparation may predate intervening ticks; the authoritative effect happens at commit.
                    e.envelope.at = now;
                }
                // The log takes the whole part; the walkers' and the planner's maps the part they were prepared from.
                let mut real = None;
                let shown = town.clone();
                let committed = {
                    let write = || {
                        let part = sim::commit::write_guarded(replica, &effects, structure)
                            .map_err(|r| Refused {
                                op: None,
                                name: r.name,
                                detail: r.detail,
                            })?;
                        real = Some(Arc::clone(&part));
                        Ok(sim::edit::Committed {
                            part: shown.unwrap_or(part),
                            names: BTreeMap::new(),
                        })
                    };
                    match (&mut self.bodies, maps) {
                        (Some(b), Some(mut maps)) => b.commit_map(&mut maps, write),
                        _ => write(),
                    }
                };
                committed
                    .map_err(|r| Refusal {
                        name: r.name,
                        detail: r.detail,
                    })
                    .and_then(|_| {
                        real.ok_or_else(|| Refusal {
                            name: "part-unwritten",
                            detail: String::new(),
                        })
                    })
                    .map_err(crate::setdown::PartRefusal::from)
            });
            // Written without its maps: the walkers' ground follows with the next change. A landing's load is owed its map.
            if let (Ok(part), None, Some(b)) = (&done, &town, &mut self.bodies)
                && r.step != crate::assembly::Step::GenericLanding
            {
                eprintln!(
                    "worldd: carry.ground-behind: a holder of {} has no place on its ground yet: the next change cuts it",
                    replica::world_model::show(r.activity)
                );
                b.town.left_behind(part);
            }
            if done.is_ok() {
                for t in lifts {
                    self.turns.0.insert(t.crew, t);
                }
            }
            // #11574: a part whose seating would leave a body no way out is refused in words that say so.
            let done = done.map_err(|e| {
                let c = self.bodies.as_ref().map(|b| &b.runner.controller);
                match self.engine.as_mut() {
                    Some(g) => g.shut_in_said(self.replica.tree(), &r, e, (c, now)),
                    None => e,
                }
            });
            say_checked(
                &r,
                of,
                times.as_ref(),
                done.as_ref().map_or_else(|e| e.name, |_| "written"),
                now,
            );
            if r.step == crate::assembly::Step::Together {
                self.together_written(members, done, town.map(|t| (t, mine)), now);
                continue;
            }
            // A part whose walkers' maps went stale before its commit is prepared again from the world as it is then
            // (0.135 A2: a retiring holder's set-down, its body leaving; #5067: a raise's or a seating's end, bodies
            // walking meanwhile; #7584: a body of a class its guards were not made for), never refused for it: at
            // most `RETRIES` times, a raise's or a set-in's end for the
            // world's seat wait (`Engine::retry`, FOR-FABLE 15). A take is written with the maps too (#7128), so it is
            // prepared again as well.
            if done.as_ref().is_err_and(|e| prepared_again(e.name))
                && let Some(e) = self.engine.as_mut()
                && e.retry(r.clone(), now, self.replica.tree())
            {
                continue;
            }
            if let Some(id) = r.answer_intent() {
                self.begins.remove(&id);
            }
            // Another crew's occupied lowering, or what a driven thing
            // needs, can change between preparation and commit. Keep the
            // request pending while the clock checks the last step and
            // reports the hold.
            if r.step == crate::assembly::Step::GenericLanding
                && done.as_ref().is_err_and(|e| held_off(e.name))
                && let Some(e) = self.engine.as_mut()
            {
                e.resume_landing(&r);
                continue;
            }
            let written = done.is_ok();
            // #7128: a landing refused for the bodies in its way waits for them, said by the world; #7584: one still
            // stale or of an unchecked class past its retries keeps its carriers holding, prepared again from its last
            // sample; one refused for anything else is set down on the clock, as before.
            if let Err(refused) = &done
                && r.step == crate::assembly::Step::GenericLanding
                && set_down_on_the_clock(refused)
                && let Some(e) = self.engine.as_mut()
                // #9477: a landing another has replaced says nothing of that one: it is judged as any is.
                && e.ready_current(&r).is_ok()
            {
                e.landing_unmapped(r.activity);
            }
            if let Err(refused) = &done {
                let said = self.engine.as_mut().map_or_else(
                    || Ok(Vec::new()),
                    |e| e.landing_wait(&r, now, self.replica.tree(), &refused.unsafe_bodies),
                );
                match said.and_then(|effects| {
                    if effects.is_empty() {
                        Ok(())
                    } else {
                        self.commit_forms(effects)
                    }
                }) {
                    Ok(()) => {}
                    Err(error) => eprintln!("worldd: a landing's wait was not said: {error}"),
                }
            }
            // A kept leave's own safe step (its part laid down first, the fifth order) is not the leave's answer: the
            // leave is answered when it goes through. Read before the commit is told, which lets the leave run again.
            let kept = r.answer_intent().filter(|id| {
                self.engine
                    .as_ref()
                    .is_some_and(|e| e.member_leave_pending(self.replica.tree(), *id))
            });
            if let Some(e) = self.engine.as_mut() {
                e.part_committed(
                    &r,
                    written,
                    now,
                    self.replica.tree(),
                    self.bodies.as_ref().map(|b| &b.runner.controller),
                );
            }
            let open = r
                .answer_intent()
                .filter(|_| kept.is_none())
                .and_then(|id| self.open.get(&id).map(|o| (id, o.actor, o.sequence)));
            match done {
                Ok(part) => {
                    self.unsealed = true;
                    if let Some(check) = ground_check {
                        self.ground_writes.written(check, self.replica.version());
                    }
                    // A lift written without prepared maps (its holder's place left in its footprint) goes to the
                    // checker's town whole. A landing so written is owed its map, and told with it ([`owed_map`]).
                    let town = town.or_else(|| {
                        let generic = !crew_holders(&r).is_empty()
                            && r.step != crate::assembly::Step::GenericLanding;
                        generic.then(|| Arc::clone(&part))
                    });
                    if let (Some(w), Some(town)) = (&self.walkers, town) {
                        w.committed(town, self.replica.version(), mine);
                    }
                    self.receipts.index(&part.effects);
                    self.effects.extend(part.effects.iter().cloned());
                    self.keep_part(part);
                    if let Some(said) = kept.and_then(|id| {
                        let e = self.engine.as_mut()?;
                        e.kept_step_done(self.replica.tree(), id, None, now)
                    }) {
                        self.say_kept(said);
                    }
                    if let Some((id, actor, sequence)) = open {
                        self.end(id, |k| Answer::Receipt {
                            actor,
                            sequence,
                            intent: id,
                            entries: k.receipts.entries(id).to_vec(),
                            names: BTreeMap::new(),
                        });
                    }
                }
                Err(e) => {
                    if let Some(said) = kept.and_then(|id| {
                        let g = self.engine.as_mut()?;
                        g.kept_step_done(self.replica.tree(), id, Some(&e), now)
                    }) {
                        self.say_kept(said);
                    } else {
                        eprintln!("worldd: a crew's part was not written: {e}");
                    }
                    if let Some((id, actor, sequence)) = open {
                        self.end(id, |c| c.refused(actor, sequence, &e));
                    } else if let (Some(g), Some(id)) = (self.engine.as_mut(), r.answer_intent()) {
                        let bodies = self.bodies.as_ref();
                        let c = bodies.map(|b| &b.runner.controller);
                        g.member_refused(self.replica.tree(), id, &e, now, c);
                    }
                }
            }
        }
        if !kept.is_empty()
            && let Some(tx) = &self.edits
        {
            let _ = tx.send(CheckJob::Release(kept));
        }
    }

    /// The places of things moved by ordinary acts follow them (#8385): each thing a part committed since the last call
    /// gave a new parent or pose (a set-down from a hand, a carried or pushed thing's landing, a form's reparent), and
    /// each thing resting on it, that has places registered has them registered again where it now rests, as a
    /// creator's move of it does ([`crate::edit_places::follow`]). The sit by kind then files it in the rooms it is now
    /// in and no longer in those it left, and its place classes are judged again off the clock, as after an edit.
    /// Asked after the tick's set-downs and crews' parts, before its forms and moves start, and again before the tick's
    /// parts are frozen, so no later tick reads a place where its thing stood before. A part that moves no thing with
    /// places costs one lookup for each node under what it moved.
    ///
    /// #8794: and a place nobody can stand at to take it is no longer offered, and is again once somebody can: those of
    /// the things moved or edited, and those by ground a commit cut again ([`crate::edit_places::judge_ground`]).
    ///
    /// #8933: a place of a thing that an intent starting this tick names is judged before the intent reads it, whatever
    /// its turn: the things the waiting forms and moves name, at every rank, and those of an order at its intake.
    fn places_follow(&mut self) {
        let mut asked = std::mem::take(&mut self.ground_asked);
        for (id, act, ..) in &self.forming {
            asked.extend(act.candidates.iter().map(|c| c.this));
            if let Some((ranks, _)) = self.by_kind.get(id) {
                asked.extend(ranks.iter().filter_map(|r| match r {
                    Rank::Named(t, _) => Some(*t),
                    _ => None,
                }));
            }
        }
        for (_, m) in &self.moving {
            asked.extend(
                std::iter::once(&m.ask)
                    .chain(&m.fallbacks)
                    .filter_map(|a| a.target()),
            );
        }
        let from = std::mem::replace(&mut self.places_followed, self.parts.len());
        let Some(b) = self.bodies.as_mut() else {
            return;
        };
        let first = !std::mem::replace(&mut self.carried_read, true);
        if first {
            // The world's first tick, its start's own writes in the tree: what a hand or a crew held as it closed.
            crate::edit_places::withhold_carried(&mut b.slots, self.replica.tree(), b.town.ground);
        }
        let edited = std::mem::take(&mut self.places_edited);
        // #10926: which of them the world gives nobody unasked, as the world opens and wherever an edit laid places anew.
        let every: BTreeSet<Id> = match first {
            true => b.slots.every_place().map(|p| p.thing).collect(),
            false => edited.clone(),
        };
        crate::edit_places::set_by_name(&mut b.slots, self.replica.tree(), &self.boot, every);
        let mut moved = BTreeSet::new();
        for part in self.parts.iter().skip(from) {
            for e in &part.effects {
                match &e.body {
                    Body::Transfer(TransferRec::Leave { node, .. }) => {
                        moved.insert(*node);
                    }
                    Body::Changes(changes) => {
                        moved.extend(changes.iter().filter_map(|c| match &c.change {
                            Change::Reparent { node, .. } => Some(*node),
                            _ => None,
                        }));
                    }
                    _ => {}
                }
            }
        }
        // #8726: a thing that moved while its places could not follow is read again once they can.
        let follow = !moved.is_empty()
            || b.slots.any_put_down()
            || !b.slots.to_read_again(&b.runner.controller).is_empty();
        self.ground_due
            .at_tick(self.tick, crate::edit_places::GROUND_LOOKS);
        let waiting = (!self.ground_due.is_empty() && self.ground_due.left() > 0)
            || asked.iter().any(|t| self.ground_due.waits(*t));
        if !follow && !first && edited.is_empty() && !b.town.was_recut() && !waiting {
            return;
        }
        let tree = self.replica.tree();
        let mut again = BTreeSet::new();
        if follow {
            again = crate::edit_places::follow(
                &mut b.slots,
                &mut b.town,
                &b.runner.controller,
                tree,
                &self.boot,
                (&moved, &edited),
            );
        }
        let judged = again.union(&edited).copied().collect();
        again.extend(crate::edit_places::judge_ground(
            &mut b.slots,
            &mut b.town,
            &b.runner.controller,
            tree,
            &self.boot,
            &judged,
            first,
            &asked,
            &mut self.ground_due,
        ));
        if again.is_empty() {
            return;
        }
        b.refile_seats(tree, &again);
        self.places_again(again);
    }

    /// The tick's checked undos and redos (#3694): each still open is written through the history at this tick, whose
    /// rule finds the very effects checked off the clock and judges G2's guard against the bodies as they stand
    /// (lookups only); with walkers, through their prepared maps as an edit is. Else refused by name, nothing written.
    /// #7688: the world's places and the things an edit or its undo touched, handed to the edit checker's thread,
    /// which judges the place classes again on its own town ([`crate::place_classes::Served::edited`]). Never on the
    /// clock; nothing when the world serves no place classes.
    ///
    /// Counted outstanding until it is back, as every job is (#8788): a lockstep tick waits for it, so two runs read
    /// what was judged at the same tick. A free-running clock never waits.
    fn places_again(&mut self, touched: BTreeSet<Id>) {
        let (true, Some(b), Some(q)) = (self.place_classes, &self.bodies, &self.edits) else {
            return;
        };
        let now: Vec<sim::slots::PlaceAt> = b.slots.every_place().cloned().collect();
        // #9046: until it is back, the acts do not refuse a thing of `touched` on its listing.
        let sent = touched.clone();
        if q.send(CheckJob::PlaceClasses(Box::new((now, touched))))
            .is_ok()
        {
            self.edit_job_out();
            self.forms.places_sent(&sent);
        }
    }

    fn undos(&mut self, now: Micros) {
        let (mut kept, mut spent) = (Vec::new(), Vec::<Box<dyn Send>>::new());
        for (id, checked) in std::mem::take(&mut self.undone) {
            let mut checked = checked;
            let mut keep = |c: &mut Result<crate::undo::Checked, Refused>| {
                if let Ok(crate::undo::Checked {
                    maps: Some(maps), ..
                }) = c
                {
                    kept.push(std::mem::take(&mut maps.surfaces));
                }
            };
            let Some(o) = self.open.get(&id) else {
                spent.push(Box::new(checked));
                continue;
            };
            let (actor, sequence) = (o.actor, o.sequence);
            if expired(o.expiry, now) {
                spent.push(Box::new(checked));
                self.end(id, |c| c.refusal(actor, sequence, "intent.expired"));
                continue;
            }
            // As an edit's (#10418): its bodies placed again, or looked at again whole.
            let maps = checked.as_mut().ok().and_then(|k| k.maps.as_mut());
            let walked = match (&self.bodies, maps) {
                (Some(b), Some(maps)) => b.check_map_or_walked(maps),
                _ => Ok(None),
            };
            let checked = match walked {
                Ok(Some(bases)) => {
                    let Ok(k) = checked else { unreachable!() };
                    if !self.places_bodies_again(id) {
                        spent.push(Box::new(k));
                        Err(never_still())
                    } else if self.goes_on(CheckJob::PlaceUndo(Box::new((id, k, bases)))) {
                        continue;
                    } else {
                        Err(no_checker())
                    }
                }
                Ok(None) => {
                    keep(&mut checked);
                    checked
                }
                Err(r) if map_changed(&r) && self.looks_again(id) => {
                    let Ok(k) = checked else { unreachable!() };
                    let crate::undo::Checked {
                        redo,
                        effects,
                        guard,
                        classes,
                        land,
                        souls,
                        maps,
                        places,
                        found,
                        defined,
                        would,
                    } = k;
                    let job = CheckJob::Undo(Box::new((id, actor, redo, would)));
                    let held = (guard, classes, land, souls, maps, places);
                    let rest = (effects, held, found, defined);
                    spent.push(Box::new(rest));
                    if self.asks_in_turn(job, true) {
                        continue;
                    }
                    Err(no_checker())
                }
                Err(r) => {
                    spent.push(Box::new(checked));
                    Err(r)
                }
            };
            let mut update = None;
            let (mut left, mut held) = (None, None);
            let done = checked.and_then(|k| {
                let crate::undo::Checked {
                    redo,
                    effects,
                    guard,
                    classes,
                    land,
                    souls,
                    maps,
                    places,
                    found,
                    defined,
                    would,
                } = k;
                let of = would.of();
                let over = (guard, classes, land, maps, Some(places), defined, would);
                let (guard, classes, land, maps, places, defined, _) = held.insert(over);
                let changes = effects.iter().flat_map(|e| match &e.body {
                    Body::Changes(cs) => cs.as_slice(),
                    _ => &[],
                });
                self.ends_there(changes.filter_map(|c| match &c.change {
                    Change::Remove { node } => Some((None, *node)),
                    _ => None,
                }))?;
                outside_lowering(self.engine.as_ref(), &self.replica, &effects, None, now)
                    .map_err(edit_lowering)?;
                // Nobody's place is taken from under them, as an edit's rule is (#10360).
                if let (Some(b), Some(places)) = (&self.bodies, &places) {
                    places.check(&b.slots, &b.runner.controller, self.replica.tree())?;
                }
                let sizes = self
                    .bodies
                    .as_ref()
                    .map(Bodies::classes)
                    .unwrap_or_default();
                let bodies = match &self.bodies {
                    Some(b) => buildsafe::judged(souls, &buildsafe::moving(b)),
                    None => souls,
                };
                let world = edit::World {
                    creator: match actor {
                        Actor::Creator(c) => c,
                        _ => self.zone,
                    },
                    kinds: BTreeMap::new(),
                };
                let (history, replica) = (&mut self.history, &mut self.replica);
                let mut write = || {
                    let mut rule = |live: &Replica, list: &[Effect]| {
                        if !crate::undo::same(list, &effects) {
                            return Err(Refused {
                                op: None,
                                name: "edit.stale",
                                detail: "the world changed since the undo was checked".into(),
                            });
                        }
                        // The claims as they stand now: one committed since the check still binds (#3727).
                        edit::claims::judge_effects(live, list)?;
                        self.closed
                            .open_to_operator(actor, live.tree(), list, true)?;
                        // What stands of its things (#11564) is what the check worked out, or it is checked again.
                        if crate::follows::missing(&self.boot, live.tree(), list, 0)
                            .map_or(true, |m| !m.is_empty())
                        {
                            return Err(Refused {
                                op: None,
                                name: "edit.stale",
                                detail: "a state it depends on changed since the undo was checked"
                                    .into(),
                            });
                        }
                        let mut preview = live.frozen();
                        let refused = |r: Refusal| Refused {
                            op: None,
                            name: r.name,
                            detail: r.detail,
                        };
                        preview
                            .apply(&crate::undo::part_on(live, list.to_vec())?)
                            .map_err(refused)?;
                        let then = definition_basis(preview.tree());
                        if definition_basis(live.tree()) != then {
                            // The check's reading of them, where they are the same ones still.
                            let read = defined.take().filter(|(of, _)| *of == then);
                            let catalog = read.map_or_else(
                                || engine::Physical::current(&self.boot, preview.tree()),
                                |(_, read)| read,
                            );
                            debug_assert!(
                                catalog
                                    .reads(&engine::Physical::current(&self.boot, preview.tree())),
                                "the check read the definitions otherwise"
                            );
                            catalog.preserves(&self.structure)?;
                            catalog
                                .structure
                                .activated(&self.structure, preview.tree())
                                .map_err(refused)?;
                            update = Some(catalog);
                        }
                        update
                            .as_ref()
                            .map_or(&self.structure, |u| &u.structure)
                            .check(live.tree(), list)
                            .map_err(refused)?;
                        crate::undo::judge(guard, classes, &sizes, &bodies)?;
                        if let Some(land) = &*land {
                            land.judge(&bodies)?;
                        }
                        if let Some(engine) = self.engine.as_ref() {
                            engine
                                .clear_of_loads(live.tree(), preview.tree(), list)
                                .map_err(edit_lowering)?;
                        }
                        Ok(())
                    };
                    let turn = (redo, of);
                    let r = history.turn(turn, replica, &world, actor, now, &found, &mut rule);
                    r.map(|r| {
                        let hidden =
                            |t: &replica::tree::Tree, id| self.closed.hidden_from_all(t, id);
                        let said =
                            crate::undo::said::said(replica.tree(), &self.boot, &hidden, &r, redo);
                        let whose = crate::undo::said::whose(&r.made, actor, now);
                        left = crate::undo::said::and(said, whose);
                        sim::edit::Committed {
                            part: r.part,
                            names: BTreeMap::new(),
                        }
                    })
                };
                let done = match (&mut self.bodies, maps) {
                    (Some(b), Some(maps)) => {
                        // Taken by a success alone, as the others: a refused one is let go of with them.
                        let done = b.commit_map(maps, write);
                        done.map(|c| (c, maps.checker.take()))
                    }
                    // Every edit a world with walkers commits reaches their town: none without its maps.
                    (Some(_), None) => Err(Refused {
                        op: None,
                        name: "edit.map-unchecked",
                        detail: "no walkers' map was prepared for the undo".into(),
                    }),
                    (None, _) => write().map(|c| (c, None)),
                };
                done.map(|(c, mine)| (c, mine, places.take()))
            });
            if let Some(over) = held {
                spent.push(Box::new(over));
            }
            match done {
                Ok((c, mine, places)) => {
                    // The places of what it brought back, took away or moved, filed as an edit's are (#10360).
                    let replaced = places.as_ref().map(|p| p.things(&c.names));
                    let replaced = replaced.unwrap_or_default();
                    if let (Some(b), Some(places)) = (&mut self.bodies, places) {
                        match places.install(&mut b.slots, &c.names, Some(&mut b.town)) {
                            Ok(filed) => {
                                let tree = self.replica.tree();
                                for more in self.closed.filed_to_operator(actor, tree, filed) {
                                    left = crate::undo::said::and(left, more);
                                }
                            }
                            Err(e) => {
                                self.faults += 1;
                                eprintln!("worldd: undo places {}", e.name);
                            }
                        }
                        b.refile_seats(self.replica.tree(), &replaced);
                    }
                    self.places_edited.extend(replaced.iter().copied());
                    let mut touched = replaced;
                    touched.extend(c.part.effects.iter().map(|e| e.envelope.node));
                    self.unsealed = true;
                    // The edit checker's town installs the ground prepared for the undo, as it does an edit's (#8714).
                    if let Some(w) = &self.walkers {
                        w.committed(Arc::clone(&c.part), self.replica.version(), mine);
                    }
                    // #7688: what the undo or redo put back or took away, and the ground near it, judged again.
                    self.places_again(touched);
                    // An undo's entries name the edit it reverses as their cause, so the index by intent has none of
                    // them: its receipt lists its own (#8862). Of a large removal they are more than the 4096 nodes an
                    // edit may change, since each link that comes back is one too.
                    let entries = c.part.effects.iter().map(|e| e.envelope.sequence).collect();
                    // The timers of a thing it brought back fire again.
                    self.forms.effect_timers(&c.part.effects);
                    self.effects.extend(c.part.effects.iter().cloned());
                    let weather = sets_weather(&c.part);
                    self.keep_part(c.part);
                    // E209: an undo or redo changes what fills an assembly as an edit does.
                    if let Some(e) = self.engine.as_mut() {
                        e.edited(self.replica.tree());
                    }
                    // #7309: a definition the edit made, or its undo brought back, makes its activities.
                    self.define_activities(update);
                    if weather {
                        self.weather_back(now);
                    }
                    self.end(id, |_| {
                        edit_receipt((actor, sequence, id), entries, BTreeMap::new(), left)
                    });
                }
                Err(r) => self.end(id, |c| c.edit_refusal(actor, sequence, &r)),
            }
        }
        self.let_go(kept, spent);
    }

    /// A checked edit or undo back to the checker's thread, its bodies to be placed again: its turn goes on.
    fn goes_on(&mut self, job: CheckJob) -> bool {
        let on = self.edits.as_ref().is_some_and(|q| q.turn_goes_on(job));
        if on {
            self.edit_job_out();
        }
        on
    }

    /// Hands what the tick's edits and undos are done with to the edit checker's thread, to be dropped there (B12b,
    /// #10197).
    fn let_go(&self, kept: Vec<sim::walk::town::RebindSurfaces>, spent: Vec<Box<dyn Send>>) {
        #[cfg(test)]
        {
            use std::sync::atomic::Ordering::SeqCst;
            self.let_go.fetch_add(spent.len(), SeqCst);
            self.steps_held.store(self.steps.len(), SeqCst);
        }
        let Some(tx) = &self.edits else {
            return;
        };
        if !kept.is_empty() {
            let _ = tx.send(CheckJob::Release(kept));
        }
        if !spent.is_empty() {
            let _ = tx.send(CheckJob::Spent(spent));
        }
    }

    /// The tick's checked edits (G1b): each still open is committed through `sim::edit` on the live replica, as
    /// generic effects under its intent, and answered with a receipt carrying the map from names to ids; or refused
    /// whole, naming the failing operation. Placed nodes take their ids from the world's lineage, on the counter its
    /// intent ids use, so the two never meet.
    fn edits(&mut self, now: Micros) {
        let (mut kept, mut spent) = (Vec::new(), Vec::<Box<dyn Send>>::new());
        let mut keep = |checked: &mut Result<Checked, Refused>| {
            if let Ok((.., Some(maps), _, _, _)) = checked {
                kept.push(std::mem::take(&mut maps.surfaces));
            }
        };
        for (id, mut checked, spot) in std::mem::take(&mut self.edited) {
            let Some(o) = self.open.get(&id) else {
                spent.push(Box::new(checked));
                continue;
            };
            let (actor, sequence, check) = (o.actor, o.sequence, o.check);
            if expired(o.expiry, now) {
                spent.push(Box::new(checked));
                self.end(id, |c| c.refusal(actor, sequence, "intent.expired"));
                continue;
            }
            // Every guard first; bodies that walked on, came or went send the same edit back to have them placed again
            // (B12b), and a map that changed meanwhile has it looked at again whole (#10418).
            let walked = match (&self.bodies, &mut checked) {
                (Some(b), Ok((.., Some(maps), _, _, _))) => b.check_map_or_walked(maps),
                _ => Ok(None),
            };
            let checked = match walked {
                Ok(Some(bases)) => {
                    let Ok(k) = checked else { unreachable!() };
                    if !self.places_bodies_again(id) {
                        spent.push(Box::new(k));
                        Err(never_still())
                    } else if self.goes_on(CheckJob::Reprepare(Box::new((id, k, bases)))) {
                        continue;
                    } else {
                        Err(no_checker())
                    }
                }
                Ok(None) => {
                    keep(&mut checked);
                    checked
                }
                Err(r) if map_changed(&r) && self.looks_again(id) => {
                    spent.push(Box::new(checked));
                    if self.edit_again(id) {
                        continue;
                    }
                    Err(no_checker())
                }
                Err(r) => {
                    spent.push(Box::new(checked));
                    Err(r)
                }
            };
            // #3695: a creator's weather (plain sets on the world node) is checked here and, once committed, written
            // through E6's weather (`sim::edit::weather::set`): its event and its timer follow the creator's record.
            let weather = match &checked {
                Ok((c, ..)) => self.weather_asked(&c.checked.edit.ops, now),
                Err(_) => Ok(None),
            };
            let (checked, weather) = match weather {
                Err(r) => {
                    spent.push(Box::new(checked));
                    (Err(r), None)
                }
                Ok(w) => (checked, w),
            };
            let stands: Result<(), Refused> = checked.as_ref().map_or(Ok(()), |prepared| {
                if prepared.6.0 != definition_basis(self.replica.tree()) {
                    return Err(Refused {
                        op: None,
                        name: "edit.stale",
                        detail: "definitions changed after preparation".into(),
                    });
                }
                let ops = prepared.0.checked.edit.ops.iter().enumerate();
                self.ends_there(ops.filter_map(|(i, op)| match op {
                    edit::Op::Remove {
                        node: edit::Ref::Node(gone),
                    } => Some((Some(i), *gone)),
                    _ => None,
                }))?;
                // What was in the open when it was checked may have been put away since.
                let (tree, ops) = (self.replica.tree(), &prepared.0.checked.edit.ops);
                self.closed.still_open(actor, tree, ops)?;
                if let Some(maps) = &prepared.4 {
                    outside_lowering(
                        self.engine.as_ref(),
                        &self.replica,
                        &maps.part.effects,
                        None,
                        now,
                    )
                    .map_err(edit_lowering)?;
                }
                if let Some(catalog) = &prepared.6.1 {
                    catalog
                        .structure
                        .activated(&self.structure, self.replica.tree())
                        .map_err(|r| Refused {
                            op: None,
                            name: r.name,
                            detail: r.detail,
                        })?;
                }
                Ok(())
            });
            let checked = match stands {
                Ok(()) => checked,
                Err(r) => {
                    spent.push(Box::new(checked));
                    Err(r)
                }
            };
            // #11587: what goes with what it takes away, read before it is written.
            let went = (checked.as_ref().ok())
                .and_then(|prepared| self.goes_with(&prepared.0.checked.edit.ops));
            // The edit itself and its maps, kept past its commit or its refusal to be let go off the clock.
            let mut held = None;
            // #8271: a check-only edit, judged by every guard below as its commit would be (the walkers' town's own
            // transaction among them, rolled back), and answered with what the commit would answer, a receipt with no
            // entries and no names; nothing is written, installed or kept for an undo.
            if check {
                let judged = checked.and_then(|prepared| {
                    let (c, souls, classes, mut reserved, maps, places, (_, update), said) =
                        prepared;
                    let (c, maps) = held.insert((c, maps));
                    let structure = update.as_ref().map_or(&self.structure, |u| &u.structure);
                    if let Some(b) = &self.bodies {
                        places.check(&b.slots, &b.runner.controller, self.replica.tree())?;
                    }
                    let current = self
                        .bodies
                        .as_ref()
                        .map(|b| buildsafe::judged(souls.clone(), &buildsafe::moving(b)));
                    let current_classes = self.bodies.as_ref().map(Bodies::classes);
                    let mut check = || {
                        sim::edit::check_guarded_classes_with(
                            &self.replica,
                            &mut reserved,
                            c,
                            current.as_deref().unwrap_or(&souls),
                            now,
                            structure,
                            current_classes.as_ref().unwrap_or(&classes),
                            &self.timed,
                            |live, effects| {
                                self.closed
                                    .open_to_operator(actor, live.tree(), effects, false)?;
                                outside_carries(self.engine.as_ref(), live, effects)
                            },
                        )
                    };
                    match (&mut self.bodies, maps) {
                        (Some(b), Some(maps)) => b.check_commit_map(maps, check),
                        (Some(_), None) => Err(Refused {
                            op: None,
                            name: "edit.map-unchecked",
                            detail: "no walkers' map was prepared for the edit".into(),
                        }),
                        (None, _) => check(),
                    }
                    .map(|_| (said, places))
                });
                if let Some(over) = held {
                    spent.push(Box::new(over));
                }
                self.steps.remove(&id);
                match judged {
                    Ok((said, places)) => {
                        // #11181: a thing it leaves farther off than a step, said before it is put there.
                        let tree = self.replica.tree();
                        let far = places.far_to_board(&|thing| {
                            self.closed.kept_from_operator(actor, tree, thing)
                        });
                        self.end(id, |_| {
                            let said = crate::undo::said::and(said, far);
                            let said = crate::went_with::and(said, went, true);
                            edit_receipt((actor, sequence, id), Vec::new(), BTreeMap::new(), said)
                        })
                    }
                    Err(r) => self.end(id, |k| k.no_room(actor, sequence, &r, spot)),
                }
                continue;
            }
            let committed = checked.and_then(|prepared| {
                let (c, souls, classes, mut reserved, maps, places, (_, update), said) = prepared;
                let (c, maps) = held.insert((c, maps));
                let structure = update.as_ref().map_or(&self.structure, |u| &u.structure);
                if let Some(b) = &self.bodies {
                    places.check(&b.slots, &b.runner.controller, self.replica.tree())?;
                }
                let current = self
                    .bodies
                    .as_ref()
                    .map(|b| buildsafe::judged(souls.clone(), &buildsafe::moving(b)));
                let current_classes = self.bodies.as_ref().map(Bodies::classes);
                // What the edit overwrites, kept for its undo (G4, #3694): read before it is written.
                let before = sim::edit::undo::Before::of(
                    self.replica.tree(),
                    c.checked.reads.iter().map(|(_, id)| *id),
                )
                .closing(self.replica.tree(), &|t, parent| {
                    self.closed.holds(t, parent)
                })
                .through(c.stood.clone());
                let running = (self.forms).running(self.replica.tree(), &c.checked.edit.ops);
                let mut commit = || {
                    sim::edit::commit_guarded_classes_with(
                        &mut self.replica,
                        &mut reserved,
                        c,
                        current.as_deref().unwrap_or(&souls),
                        now,
                        structure,
                        current_classes.as_ref().unwrap_or(&classes),
                        &self.timed,
                        |live, effects| {
                            self.closed
                                .open_to_operator(actor, live.tree(), effects, false)?;
                            outside_carries(self.engine.as_ref(), live, effects)
                        },
                    )
                };
                let done = match (&mut self.bodies, maps) {
                    (Some(b), Some(maps)) => {
                        // Taken by a success alone, as the others: a refused one is let go of with them.
                        let done = b.commit_map(maps, commit);
                        done.map(|c| (c, maps.checker.take()))
                    }
                    // Every edit a world with walkers commits reaches their town: none without its maps.
                    (Some(_), None) => Err(Refused {
                        op: None,
                        name: "edit.map-unchecked",
                        detail: "no walkers' map was prepared for the edit".into(),
                    }),
                    (None, _) => commit().map(|c| (c, None)),
                };
                done.map(|(c, mine)| (c, mine, places, (before, running), update, said))
            });
            if let Some(over) = held {
                spent.push(Box::new(over));
            }
            let step = self.steps.remove(&id);
            match committed {
                Ok((c, mine, places, (before, running), update, mut said)) => {
                    let part = Arc::clone(&c.part);
                    let replaced = places.things(&c.names);
                    if let Some(b) = &mut self.bodies {
                        match places.install(&mut b.slots, &c.names, Some(&mut b.town)) {
                            Ok(filed) => {
                                let tree = self.replica.tree();
                                for more in self.closed.filed_to_operator(actor, tree, filed) {
                                    said = crate::undo::said::and(said, more);
                                }
                            }
                            Err(e) => {
                                self.faults += 1;
                                eprintln!("worldd: edit places {}", e.name);
                            }
                        }
                        // A seat the edit made is found by a sit by kind too (#3178), and one it gave another entry by
                        // that one's (#4932).
                        b.refile_seats(self.replica.tree(), &replaced);
                    }
                    // #7688: the places the edit touched, and those near ground it cut again, judged again off the
                    // clock (handed to the checker after `committed` below, which its town installs first).
                    self.places_edited.extend(replaced.iter().copied());
                    let mut touched = replaced;
                    touched.extend(c.part.effects.iter().map(|e| e.envelope.node));
                    self.unsealed = true;
                    // The edit checker's town installs the ground prepared for this edit (#3743), or is built again
                    // from a copy with it (G1e).
                    if let Some(w) = &self.walkers {
                        w.committed(Arc::clone(&c.part), self.replica.version(), mine);
                    }
                    self.places_again(touched);
                    self.receipts.index(&c.part.effects);
                    self.effects.extend(c.part.effects.iter().cloned());
                    self.keep_part(c.part);
                    // E209: the assemblies' facts, written again at the next tick where the edit changed them.
                    if let Some(e) = self.engine.as_mut() {
                        e.edited(self.replica.tree());
                    }
                    // #7309: a definition the edit made, or its undo brought back, makes its activities.
                    self.define_activities(update);
                    if let Some(w) = weather {
                        self.put_weather(now, w);
                    }
                    // What ran on a thing it made anew runs on (#12143), written before its undo is kept too.
                    let tree = self.replica.tree();
                    let (timers, ended) = self.forms.runs_on(tree, running, &c.names, now);
                    self.set_timers(timers, "what runs on in a thing made anew");
                    said = crate::undo::said::and(said, ended);
                    // Kept for its undo after E6's write, so its inverse sets the weather's next change back too and
                    // the world node's hash it left is the one that write left (#5073 follow-up).
                    let closes = |t: &replica::tree::Tree, parent| self.closed.holds(t, parent);
                    self.history.record_told(
                        &before,
                        &self.replica,
                        &part,
                        step,
                        sim::edit::undo::When { at: now, actor },
                        &closes,
                    );
                    let said = crate::went_with::and(said, went, false);
                    self.end(id, |k| {
                        let entries = k.receipts.entries(id).to_vec();
                        edit_receipt((actor, sequence, id), entries, c.names, said)
                    });
                }
                Err(r) => self.end(id, |k| k.no_room(actor, sequence, &r, spot)),
            }
        }
        self.let_go(kept, spent);
    }

    /// G2 (0.133, from #3998): a Soul's look put on its default body, one write of [`skills::wear::LOOK`] by the
    /// body, answered with a receipt after its tick's sync, as a describe is. Refused `look.wears-body` while it wears
    /// a hash, `look.worn` when it already carries these params, `look.malformed` for anything but one JSON object of
    /// at most 2 KiB.
    fn look(
        &mut self,
        intent: &Intent,
        key: Vec<u8>,
        (reply, stamps): (Reply, Stamps),
        now: Micros,
    ) {
        let (actor, sequence) = (intent.actor, intent.sequence);
        let value = intent.to_value();
        let written = (|| {
            let params = skills::wear::look_params(&intent.parameters)?;
            if expired(intent.expiry, now) {
                return Err("intent.expired");
            }
            let body = self.body_of(intent)?;
            let tree = self.replica.tree();
            let node = tree.handle(body).and_then(|h| tree.node(h));
            match skills::wear::look(node.ok_or("intent.no-body")?.fields(), params) {
                skills::wear::Look::WearsBody => return Err("look.wears-body"),
                skills::wear::Look::Worn => return Err("look.worn"),
                skills::wear::Look::Write => {}
            }
            // The world reads the look's height (#7427): the body's standing reach follows it from this write on.
            let build = skills::wear::look_build(params);
            if let Some(b) = &self.bodies {
                b.check_height(body, build).map_err(|r| r.name)?;
                // A new height never shrinks a body under a hold it keeps or a part it plays (leave is always accepted).
                if b.height_changes(body, build)
                    && self
                        .engine
                        .as_ref()
                        .is_some_and(|e| e.takes_part(tree, body))
                {
                    return Err("body-change-in-use");
                }
            }
            let id = Id::new(self.lineage, self.next_intent).ok_or("intent.ids-exhausted")?;
            let env = words::envelope(self.replica.version(), now, id, actor, body);
            let effect = Effect {
                envelope: Envelope {
                    audience: Audience::Everyone,
                    ..env
                },
                body: Body::Changes(vec![ChangeRec {
                    change: skills::wear::look_change(body, params),
                    rest: Rest::new(),
                }]),
                events: None,
                rest: Rest::new(),
            };
            self.write_all(vec![effect]).map_err(|r| r.name)?;
            if let Some(b) = &mut self.bodies {
                // Checked above, on this same thread, before the write.
                let _ = b.admit_height(body, build);
            }
            Ok(id)
        })();
        let a = match written {
            Ok(id) => {
                self.next_intent += 1;
                Answer::Receipt {
                    actor,
                    sequence,
                    intent: id,
                    entries: self.receipts.entries(id).to_vec(),
                    names: BTreeMap::new(),
                }
            }
            Err(r) => self.refusal(actor, sequence, r),
        };
        let id = written.ok();
        self.answered(key, sequence, id, Some(value), &a, (vec![reply], stamps));
    }

    /// B15's existing hash-only record, checked off-clock and committed without mutating refused actors.
    fn wear(
        &mut self,
        intent: &Intent,
        key: Vec<u8>,
        (reply, stamps): (Reply, Stamps),
        now: Micros,
    ) {
        let (actor, sequence) = (intent.actor, intent.sequence);
        let preset = match (&self.wear, skills::wear::asked(&intent.parameters)) {
            (None, _) => Err("wear.off"),
            (Some(w), Some(name)) => w.catalogue.find(&name).cloned().ok_or("body-unknown"),
            _ => Err("body-unknown"),
        };
        let mut logged = intent.clone();
        logged.parameters.clear();
        if let Ok(p) = &preset {
            logged.parameters.insert(1, Value::Bytes(p.hash.to_vec()));
        } else {
            logged.parameters.remove(&1);
        }
        let value = logged.to_value();
        let prepared = preset.and_then(|preset| {
            if expired(intent.expiry, now) {
                return Err("intent.expired");
            }
            let body = self.body_of(intent)?;
            let record = wear_record(&self.replica, body)?;
            let w = self.wear.as_ref().ok_or("wear.off")?;
            let old = skills::wear::built(Some(&w.catalogue), &record.fields)?;
            let b = self.bodies.as_ref().ok_or("intent.no-body")?;
            let basis = b.wear_basis(body).map_err(|r| r.name)?;
            if basis.build != old {
                return Err("body-change-stale");
            }
            b.town
                .surfaces_for(preset.build.size)
                .ok_or("body-class-unprepared")?;
            let id = Id::new(self.lineage, self.next_intent).ok_or("intent.ids-exhausted")?;
            Ok(WearRequest {
                id,
                version: self.replica.version(),
                ground: b.town.ground,
                map: Arc::clone(&b.form_map),
                surfaces: b.town.basis(),
                basis,
                record,
                preset,
            })
        });
        let request = match prepared {
            Ok(r) => r,
            Err(reason) => {
                let answer = self.refusal(actor, sequence, reason);
                return self.answered(
                    key,
                    sequence,
                    None,
                    Some(value),
                    &answer,
                    (vec![reply], stamps),
                );
            }
        };
        let id = request.id;
        let body = request.basis.moved.id;
        self.next_intent += 1;
        let due = intent
            .expiry
            .min(self.opened(now).saturating_add(self.deadline));
        self.deadlines.open(body, id, due);
        self.inputs.push(Input::Intent {
            id,
            soul: body,
            verb: intent.verb.clone(),
            words: None,
        });
        self.in_flight.insert((key.clone(), sequence), id);
        self.open.insert(
            id,
            Open {
                private_leave: None,
                actor,
                key,
                sequence,
                body,
                expiry: intent.expiry,
                intent: value,
                waiters: vec![reply],
                stamps,
                check: false,
                untold: None,
                unheard: false,
            },
        );
        if let Some(tx) = &self.edits
            && tx.send(CheckJob::Wear(Box::new(request))).is_ok()
        {
            self.edit_job_out();
        } else {
            self.end(id, |c| c.refusal(actor, sequence, "size-not-checked"));
        }
    }

    fn wears(&mut self, now: Micros) {
        for (request, checked) in std::mem::take(&mut self.worn) {
            let id = request.id;
            let Some(open) = self.open.get(&id) else {
                continue;
            };
            let (actor, sequence) = (open.actor, open.sequence);
            let result = checked.and_then(|moved| {
                let error = |name| Refusal {
                    name,
                    detail: String::new(),
                };
                if expired(open.expiry, now) {
                    return Err(error("intent.expired"));
                }
                if wear_record(&self.replica, request.basis.moved.id).map_err(error)?
                    != request.record
                {
                    return Err(error("body-change-stale"));
                }
                let bodies = self
                    .bodies
                    .as_mut()
                    .ok_or_else(|| error("intent.no-body"))?;
                if !Arc::ptr_eq(&bodies.form_map, &request.map) {
                    return Err(error("body-change-stale"));
                }
                bodies.wear_basis(request.basis.moved.id)?;
                shut_in(&bodies.town, &request)?;
                let effect = Effect {
                    envelope: words::envelope(
                        self.replica.version(),
                        now,
                        id,
                        actor,
                        request.basis.moved.id,
                    ),
                    body: Body::Changes(vec![ChangeRec {
                        change: skills::wear::change(request.basis.moved.id, &request.preset.hash),
                        rest: Rest::new(),
                    }]),
                    events: None,
                    rest: Rest::new(),
                };
                let live = &mut self.replica;
                bodies.commit_wear(&request.basis, request.preset.build, moved, || {
                    sim::commit::write(live, &[effect])
                })
            });
            match result {
                Ok(part) => {
                    self.unsealed = true;
                    self.receipts.index(&part.effects);
                    self.effects.extend(part.effects.iter().cloned());
                    self.keep_part(part);
                    self.end(id, |c| Answer::Receipt {
                        actor,
                        sequence,
                        intent: id,
                        entries: c.receipts.entries(id).to_vec(),
                        names: BTreeMap::new(),
                    });
                }
                Err(r) => self.end(id, |c| c.refused(actor, sequence, &r)),
            }
        }
    }

    /// Refuses a join whose parameters name a body this world cannot give it ([`JOIN_BODY`]).
    fn asked_body(&self, join: &BTreeMap<u64, Value>) -> Result<(), &'static str> {
        let town = self.bodies.as_ref().map(|b| &b.town);
        worn::asked_body(&worn::Known {
            join: Some(join),
            paired: None,
            wearing: self.wear.as_ref(),
            fits: &|build| town.is_some_and(|t| t.surfaces_for(build.size).is_some()),
        })
        .map(|_| ())
    }

    /// The body an intent drives: with joins (C3), a Soul's born body, else as [`body_of`] says.
    /// Whether the intent's target, or a lift's thing, is private to someone other than its Soul (#3700): a Soul
    /// actor is its own Soul; a body driven by the creator counts as the Soul it is linked to by `souls:body-of`.
    /// The Soul an act of `actor` on `body` is for: the actor's own, else the Soul whose body it is.
    fn soul_of(&self, actor: Actor, body: Id) -> Id {
        let tree = self.replica.tree();
        match actor {
            Actor::Soul(s) => s,
            _ => tree
                .links_at(body)
                .iter()
                .find(|e| replica::world_model::plain(tree.ty(e).as_str()) == "souls:body-of")
                .map_or(body, |e| e.other),
        }
    }

    /// Whether a thing `intent` uses (its target, and what a crew's step names: [`Clock::crew_step`]) is private to
    /// someone other than its Soul (#3700; `body` and what it holds are its own),
    /// and (#8920) whether the Soul sees it: [`Private::Hidden`] when every such thing is kept from a Soul's body in a
    /// closed container, by the one rule every act asks ([`acts::Acts::hides_from`]).
    fn private_to(
        &self,
        intent: &Intent,
        taken: &Taken,
        actor: Actor,
        body: Id,
    ) -> Option<Private> {
        let tree = self.replica.tree();
        let step = match taken {
            Taken::Engine(a) => self.crew_step(tree, a),
            _ => None,
        };
        let target = match &intent.target {
            Some(Target::Node(n)) => vec![*n],
            _ => Vec::new(),
        };
        let (names, crew, joins) = step.unwrap_or((target, Vec::new(), None));
        // A crew that the owner is in now has the owner's yes.
        let souls = std::iter::once(self.soul_of(actor, body)).chain(crew);
        let souls: Vec<Id> = souls.collect();
        let by_soul = matches!(actor, Actor::Soul(_));
        let mut hidden = None;
        for n in names {
            // (what else than let go of it a form does with a thing in the hand, the forms ask)
            let own = replica::who_may::in_hand(tree, n, body);
            let whose = |s: &Id| match *s == souls[0] {
                true => replica::who_may::kept_from(tree, n, (*s, body)),
                false => replica::who_may::private_to(tree, n, *s),
            };
            if own || souls.iter().any(|s| whose(s).is_none()) {
                continue;
            }
            if !(by_soul && self.forms.hides_from(tree, n, body)) {
                let marks = replica::who_may::ownership(tree, n);
                let words = match (joins, whose(&souls[0]), marks) {
                    (Some(joins), Some(words), Some((owner, _, marked))) => {
                        let of_a_soul = matches!(owner, Some(replica::who_may::Owner::Soul(_)));
                        crew_words(marked, &words, of_a_soul, joins)
                    }
                    _ => String::new(),
                };
                return Some(Private::Seen(words));
            }
            hidden.get_or_insert(n);
        }
        hidden.map(Private::Hidden)
    }

    /// Whether `taken` only lets go of something or leaves it: never refused for whose a thing is, whatever marks it or
    /// the place has got since. A rise, whatever it is aimed at; a set-down of what is in the hand, aimed at that thing
    /// or at the asker's own body; a form that leaves or puts down ([`sim::forms::lets_go`]). An engine act that lets go
    /// ([`engine::Verb::lets_go`]) names nothing to ask about, and an activity's leave has its own way, by its join.
    fn lets_go(&self, intent: &Intent, taken: &Taken) -> bool {
        let tree = self.replica.tree();
        match taken {
            Taken::Move(m) => m.ask == replica::move_check::Ask::Rise,
            Taken::SetDown(a) => match intent.target {
                Some(Target::Node(n)) => {
                    n == a.body || n == a.thing && replica::who_may::in_hand(tree, n, a.body)
                }
                _ => false,
            },
            Taken::Form(a) => {
                !a.candidates.is_empty()
                    && (a.candidates.iter())
                        .all(|c| self.forms.lets_go(tree, c.this, a.body, &c.form))
            }
            // (an engine act that lets go names nothing: [`Clock::crew_step`])
            Taken::Engine(_) | Taken::Edit(_) | Taken::Undo(..) => false,
        }
    }

    /// What engine act `a` uses, for whose a thing is: what its parameters name, then the crew (the load of a lift or a
    /// take; a put's place and the parts it joins; the part raised and the bay it is raised into; a goal's site and
    /// load), by the one list [`engine::Act::named`] keeps for the hiding rule. What a crew itself holds is not asked of
    /// its members, but to put it in for good: one whose owner has left the crew is set down, not built in. One that
    /// only lets go ([`engine::Verb::lets_go`]) of what its asker has a part in names nothing: that is always allowed,
    /// whoever's the place. With it the Souls who are in the crew now, when the asker is, and for a crew's step how its
    /// owner can join. `None` for any other act, a leave among them ([`engine::Engine::leave_join`]).
    fn crew_step(
        &self,
        tree: &replica::tree::Tree,
        a: &engine::Act,
    ) -> Option<(Vec<Id>, Vec<Id>, Option<Joins>)> {
        use engine::Verb;
        let uses = matches!(
            a.verb,
            Verb::Lift | Verb::Take | Verb::Put | Verb::Raise | Verb::Goal
        );
        if !(uses || a.verb.lets_go()) {
            return None;
        }
        let e = self.engine.as_ref()?;
        let held = a
            .target
            .and_then(|crew| e.held_by_crew_of(tree, crew, a.body));
        let crew = a.target.filter(|_| held.is_some());
        let load =
            crew.and_then(|crew| crate::assembly::in_slot(tree, crew, sim::activity::carry::SLOT));
        let (mut names, aimed) = a.named(held.as_deref(), self.has_part(tree, a));
        names.extend(load.filter(|_| a.verb == Verb::Put));
        names.extend(aimed);
        let souls = crew.map_or(Vec::new(), |crew| e.souls_in(crew));
        let alone = matches!(a.verb, Verb::Decline | Verb::Land | Verb::Stop);
        let joins = match a.verb {
            _ if load.is_some() => Joins::OnceDown,
            Verb::Lift | Verb::Take | Verb::Raise => Joins::Taking,
            _ => Joins::Now,
        };
        Some((names, souls, (!alone).then_some(joins)))
    }

    /// Whether the asker of engine act `a` has a part in what it is aimed at ([`engine::Engine::has_part_in`]), or is
    /// aboard the carrier it steers, lands or stops.
    fn has_part(&self, tree: &replica::tree::Tree, a: &engine::Act) -> bool {
        let part = self.engine.as_ref().is_none_or(|e| e.has_part_in(tree, a));
        let steers = matches!(
            a.verb,
            engine::Verb::Steer | engine::Verb::Land | engine::Verb::Stop
        );
        part || steers
            && self.bodies.as_ref().is_some_and(|b| {
                b.slots
                    .seated()
                    .iter()
                    .any(|&(body, thing, _)| body == a.body && Some(thing) == a.target)
            })
    }

    /// #8901: the first thing `taken` names that is not in the world its body's Soul sees: one a closed container
    /// keeps from it by the one rule every act asks ([`acts::Acts::hides_from`]), or one not in the tree, so the two
    /// are told alike. A set-down's place word's thing and the thing it faces ([`crate::setdown::Ask::named`]; what it
    /// puts is in its own hand, never hidden from it), and an engine act's ([`Clock::hidden_acted`]).
    fn hidden_named(&self, taken: &Taken) -> Option<Id> {
        match taken {
            Taken::SetDown(a) => self.first_hidden(
                self.replica.tree(),
                a.body,
                a.named().into_iter().flatten(),
                None,
            ),
            Taken::Engine(a) => self.hidden_acted(self.replica.tree(), a, true),
            _ => None,
        }
    }

    /// The first thing engine act `a` names that is not in the world its body's Soul sees ([`Clock::hidden_named`]),
    /// of those [`engine::Act::named`] lists: a lift's, a take's or a goal's crew and load, and a goal's bay; the place
    /// an activity is proposed or offered at; and (#8920) the activity joined or started, the offer accepted, where a
    /// part is put and what it joins, the part raised, and a part lowered or unseated that its crew does not hold yet.
    /// Leaving, declining, a crew's set-down, and a holder's lower or unseat of the part its crew holds are never
    /// asked: a Soul may always let go. Asked at intake and again each time the act runs (#8921): a held act run
    /// again, a lift whose way came back.
    ///
    /// #8969: a leave, a decline, a crew's set-down and turn, and a carrier's steering are asked of one who has no part
    /// in what they aim at (no member, not asked, not aboard), at `intake` only: such a Soul holds nothing there, and
    /// a hidden thing answers it as one that never was. One with a part in it is never asked, nor is an act that runs
    /// again (its asker may have let go since).
    ///
    /// #9223: asked of `tree`, the world the act itself reads: as it runs, with what its tick has written so far, so a
    /// thing shut away in that tick is not judged where it was put.
    fn hidden_acted(
        &self,
        tree: &replica::tree::Tree,
        a: &engine::Act,
        intake: bool,
    ) -> Option<Id> {
        let held = a.target.and_then(|crew| {
            self.engine
                .as_ref()
                .and_then(|e| e.held_by_crew_of(tree, crew, a.body))
        });
        let part = self.has_part(tree, a);
        let (given, aimed) = a.named(held.as_deref(), !intake || part);
        // The engine's own answer comes first for an activity or an offer it knows that has no node: an open offer
        // without one, or one ended with its withdrawn kind (`kind-withdrawn`, a fact its Soul needs). One with a node
        // is asked the hiding rule first, and an id nothing knows is a thing not in the world.
        // #8969: an offer with no node is where it was made, and the rule is asked of that place; one ended with its
        // kind is not there for a body it never asked. A join and a start are of activities, which have nodes.
        let aimed = aimed.filter(|t| {
            let known = tree.handle(*t).is_none()
                && self.engine.as_ref().is_some_and(|e| e.knows_activity(*t));
            if !known {
                return true;
            }
            if matches!(a.verb, engine::Verb::Join | engine::Verb::Start) {
                return false;
            }
            let at = self.engine.as_ref().and_then(|e| e.offered_at(*t));
            match at {
                Some(place) => {
                    tree.handle(place).is_none() || self.forms.hides_from(tree, place, a.body)
                }
                None => !part,
            }
        });
        self.first_hidden(tree, a.body, given, aimed)
    }

    /// #8920: the load of prepared lift or take `m` when it is not in the world its asker's Soul sees: shut away in a
    /// closed container, or gone, while the walkers' maps were prepared. Asked just before its commit.
    fn hidden_prepared(&self, m: &crate::assembly::Ready) -> Option<Id> {
        let load = self.engine.as_ref()?.prepared_load(m)?;
        let body = self.open.get(&m.answer_intent()?)?.body;
        self.first_hidden(self.replica.tree(), body, [load], None)
    }

    /// The refusal of prepared lift `m` whose load is private by now to somebody who is not in its crew, as the intake
    /// refuses it.
    fn private_prepared(&self, m: &crate::assembly::Ready) -> Option<Refusal> {
        if m.step != crate::assembly::Step::GenericLift {
            return None;
        }
        let e = self.engine.as_ref()?;
        let load = e.prepared_load(m)?;
        let open = self.open.get(&m.answer_intent()?)?;
        let tree = self.replica.tree();
        let words = |s: Id| replica::who_may::private_to(tree, load, s);
        let whose = words(self.soul_of(open.actor, open.body))?;
        if e.souls_in(m.activity)
            .into_iter()
            .any(|s| words(s).is_none())
        {
            return None;
        }
        let (owner, _, marked) = replica::who_may::ownership(tree, load)?;
        let of_a_soul = matches!(owner, Some(replica::who_may::Owner::Soul(_)));
        Some(Refusal {
            name: "object.private",
            detail: crew_words(marked, &whose, of_a_soul, Joins::Taking),
        })
    }

    /// The first of `given`, then `aimed`, not in the tree or kept from the Soul of `body` in a closed container.
    fn first_hidden(
        &self,
        tree: &replica::tree::Tree,
        body: Id,
        given: impl IntoIterator<Item = Id>,
        aimed: Option<Id>,
    ) -> Option<Id> {
        let gone = |t: &Id| tree.handle(*t).is_none() || self.forms.hides_from(tree, *t, body);
        given.into_iter().find(gone).or(aimed.filter(gone))
    }

    /// A line said to a Soul by name turns that Soul's body to who speaks (#12088), but one in the middle of an act.
    fn said_to(&mut self, intent: &Intent, value: &Value) {
        let (Ok(speaker), Some(to)) = (self.body_of(intent), words::addressee(value)) else {
            return;
        };
        if let (Some(e), Some(b)) = (self.engine.as_mut(), self.bodies.as_ref())
            && !self.forms.acting(to)
        {
            e.spoken_to(self.replica.tree(), &b.runner.controller, (speaker, to));
        }
    }

    fn body_of(&self, intent: &Intent) -> Result<Id, &'static str> {
        match (intent.actor, &self.life) {
            (Actor::Soul(s), Some(l)) => l.life.body_of(s).ok_or("intent.no-body"),
            _ => body_of(intent),
        }
    }

    /// Whether anything `actor` sent waits here for its Soul's birth.
    fn waits_for_birth(&self, actor: Actor) -> bool {
        let Actor::Soul(soul) = actor else {
            return false;
        };
        (self.life.as_ref()).is_some_and(|l| l.unborn.iter().any(|h| h.0 == soul))
    }

    /// The Soul of `intent` when it has no body here yet (C3). A body the log has for it (its `souls:body-of` link,
    /// after a restart) is taken back first.
    fn unborn(&mut self, intent: &Intent) -> Option<Id> {
        let Actor::Soul(soul) = intent.actor else {
            return None;
        };
        let l = self.life.as_mut()?;
        if l.life.body_of(soul).is_some() {
            return None;
        }
        (!takes_back(&mut l.life, self.replica.tree(), soul)).then_some(soul)
    }

    /// #3784: each embodied Soul's wind-down word, compared with what the gateways were last told; only a change is
    /// sent, as one frame ([`states_frame`]), to every gateway connection still open. A Soul now awake, or gone, is
    /// told `awake`.
    fn tell_states(&mut self) {
        let (Some(l), Some(b)) = (self.life.as_ref(), self.bodies.as_ref()) else {
            return;
        };
        let mut now = BTreeMap::new();
        for (soul, body) in l.life.embodied() {
            let word = match b.wind.word(body) {
                Some(skills::wind_down::Word::Idle) => "idle",
                Some(skills::wind_down::Word::Zombie) => "zombie",
                Some(skills::wind_down::Word::Asleep) => "asleep",
                _ => continue,
            };
            now.insert(soul, word);
        }
        if now == self.states {
            return;
        }
        let mut changed: Vec<(Id, &'static str)> = now
            .iter()
            .filter(|(s, w)| self.states.get(s) != Some(w))
            .map(|(s, w)| (*s, *w))
            .collect();
        changed.extend(
            self.states
                .keys()
                .filter(|s| !now.contains_key(s))
                .map(|s| (*s, "awake")),
        );
        self.states = now;
        let frame = states_frame(&changed);
        self.states_to.retain(|r| r.send(frame.clone()).is_ok());
    }

    /// The directory's word, at a tick's start after its births (W11b): each Soul told of since the last tick that has
    /// a body here is retired when the directory retired it, or given its saved words when its body's differ, by an
    /// intent of its own taken as any intent is, under [`notice_key`]. A Soul with no body here is left alone. A Soul
    /// paired with a look whose body wears none yet (born before the line came) is given it by `life:look` (#7565).
    ///
    /// A body's words are compared as the store reads them, which is once they are on the disk (#4134): each Soul
    /// waits, a tick at a time, until the words queued when it was first put off (its own birth's name among them)
    /// are on the disk as the tick started, `durable`, rather than be given words it holds. Words queued later never
    /// hold it up, and a Soul told of later waits for its own.
    fn notices(&mut self, now: Micros, durable: u64) {
        let told = std::mem::take(&mut self.told);
        let Some((d, reply)) = self.directory.as_ref().map(|(d, r)| (d.clone(), r.clone())) else {
            return;
        };
        if self.life.is_none() {
            return;
        }
        let queued = self.text.marks().0;
        let mut ready = Vec::new();
        for soul in told {
            let mark = *self.put_off.entry(soul).or_insert(queued);
            if mark <= durable {
                self.put_off.remove(&soul);
                ready.push(soul);
            } else {
                self.told.insert(soul);
            }
        }
        for soul in ready {
            let mut told: Vec<(&str, BTreeMap<u64, Value>)> = Vec::new();
            if d.retired.contains(&soul) {
                told.push((LEAVE, BTreeMap::new()));
            } else {
                if let Some(w) = d.words.get(&soul) {
                    let said = |n: &Option<Vec<u8>>| {
                        n.as_ref().map(|b| {
                            Value::Map(BTreeMap::from([(words::WORDS, Value::Bytes(b.clone()))]))
                        })
                    };
                    let p: BTreeMap<u64, Value> = [(1, said(&w.name)), (2, said(&w.description))]
                        .into_iter()
                        .filter_map(|(k, v)| Some((k, v?)))
                        .collect();
                    told.push((DESCRIBE, p));
                }
                // #7565: a Soul born before its paired look came takes it now, once, by the change its own `life:look`
                // makes; a body that wears a look or a preset already is left as it is.
                if let Some(look) = d.looks.get(&soul) {
                    told.push((
                        skills::wear::LOOK_VERB,
                        BTreeMap::from([(1, Value::Bytes(look.clone()))]),
                    ));
                }
            }
            for (verb, parameters) in told {
                self.notice(soul, verb, parameters, &d, &reply, now);
            }
        }
    }

    /// One word of the directory's for `soul`, taken as an intent of its own under [`notice_key`]; passed over when
    /// `soul` has no body here or its body already agrees.
    fn notice(
        &mut self,
        soul: Id,
        verb: &str,
        parameters: BTreeMap<u64, Value>,
        d: &Directory,
        reply: &Reply,
        now: Micros,
    ) {
        let Some(verb) = Name::new(verb) else {
            return;
        };
        let mut intent = Intent {
            actor: Actor::Soul(soul),
            verb,
            target: None,
            parameters,
            sequence: 0,
            basis: self.version(),
            expiry: now.saturating_add(self.deadline),
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body: None,
            reflex: false,
        };
        // Only a Soul with a body here (its link after a restart included); the directory never births one.
        if self.unborn(&intent).is_some() {
            return;
        }
        let body = self.life.as_ref().and_then(|l| l.life.body_of(soul));
        match intent.verb.as_str() {
            DESCRIBE => {
                if intent.parameters.is_empty()
                    || body.is_some_and(|b| self.says(b, &d.words[&soul]))
                {
                    return;
                }
            }
            skills::wear::LOOK_VERB => {
                // A body born by another first act than a join wears births.json's look for it, if any: the paired
                // look takes its place, as at a join.
                let births = self.wear.as_ref().and_then(|w| w.looks.get(&soul));
                let tree = self.replica.tree();
                let wears = body
                    .and_then(|b| tree.handle(b).and_then(|h| tree.node(h)))
                    .is_none_or(|n| {
                        let look = n.fields().get(&skills::wear::LOOK);
                        let from_births =
                            births.is_some_and(|b| look == Some(&Value::Bytes(b.clone())));
                        n.fields().contains_key(&skills::wear::BODY)
                            || look == intent.parameters.get(&1)
                            || (look.is_some() && !from_births)
                    });
                if wears {
                    return;
                }
            }
            _ => {}
        }
        let key = notice_key(soul);
        intent.sequence = self
            .sequences
            .kept()
            .find(|(k, _, _)| *k == key.as_slice())
            .map_or(1, |(_, last, _)| last + 1);
        let Ok(bytes) = encode(&intent.to_value()) else {
            return;
        };
        self.arrival_as(&bytes, Some(key), reply.clone(), Stamps::default(), now);
    }

    /// Whether `body`'s public name and description already read as the saved words `w` (a word not saved agrees).
    fn says(&self, body: Id, w: &crate::directory::Words) -> bool {
        let tree = self.replica.tree();
        let Some(n) = tree.handle(body).and_then(|h| tree.node(h)) else {
            return false;
        };
        let reads = |field: u64, want: &Option<Vec<u8>>| {
            let Some(want) = want else { return true };
            let r = match n.fields().get(&field) {
                Some(Value::Map(m)) => m.get(&replica::audience::REFERENCE),
                _ => None,
            };
            r.and_then(|r| replica::effects::read_id(r).ok())
                .and_then(|r| self.text.read(r, &[]).ok())
                .is_some_and(|got| &got == want)
        };
        reads(words::NAME, &w.name) && reads(words::DESCRIPTION, &w.description)
    }

    /// `words`, a refusal's, with each of `bodies` they name called by the name everyone reads of it (#11564).
    fn called(&self, mut words: String, bodies: impl Iterator<Item = Id>) -> String {
        let tree = self.replica.tree();
        for body in bodies {
            if !words.contains(&replica::world_model::show(body)) {
                continue;
            }
            let n = tree.handle(body).and_then(|h| tree.node(h));
            let name =
                n.and_then(|n| replica::audience::reference(n.fields().get(&crate::words::NAME)?));
            let name = name.and_then(|r| String::from_utf8(self.text.read(r, &[]).ok()?).ok());
            // A name that would read as more of the refusal than a name leaves the id.
            let fits = |n: &String| {
                let odd = |c: char| c.is_control() || ";:`".contains(c);
                !n.trim().is_empty() && n.chars().count() <= 60 && !n.contains(odd)
            };
            if let Some(name) = name.filter(fits) {
                words = crate::unstick::said_as(&words, body, name.trim());
            }
        }
        words
    }

    /// This tick's births (C3, K10): each body born, its node and link written, a join among its Soul's waiting
    /// intents answered with that entry, and its other intents taken now.
    fn births(&mut self, now: Micros) {
        let (Some(l), Some(b)) = (self.life.as_mut(), self.bodies.as_mut()) else {
            return;
        };
        if l.life.waiting() == 0 {
            return;
        }
        // Every reach below is judged from one place, the town's own entry (`Town::entry`, on dry ground), as each spot
        // a birth takes is (`Floors::sealed`).
        let sealed =
            |(node, at): (Id, Vec3)| sim::mover::Floors::sealed(&b.town, node, at, Build::STANDARD);
        // The open ground round where the host puts Souls (`world.json`'s arrival, else its entry); then, when it holds
        // no free place, the ground-level floor with a way out that holds that point (a world entered under a roof:
        // verdelis-eden's dome). Both are passed over when the point is walled off from the entry (#5006).
        let host = !sealed(l.at);
        let floor = (host && l.at.0 == b.town.ground)
            .then(|| b.town.entry_floor(l.at.1))
            .flatten();
        // Last, the town's entry itself, when it is neither of those: a host's arrival walled off from it, or with no
        // ground round it, never keeps a world from being joined (#5006).
        let main = b
            .town
            .entry()
            .filter(|&e| e != l.at && Some(e) != floor)
            .map(|e| birth_ring(l.entry, e));
        let floor = floor.map(|e| birth_ring(l.entry, e));
        // Before all of those, the place the world's creator names on its root (#5006, `replica::arrival`), read from
        // the tree each tick a birth waits, so a new arrival holds from the next birth with no restart. Its rings are
        // tried first and the others after them, so a place whose rings hold no free spot never keeps a birth waiting;
        // a place whose middle no walk from the entry reaches (walled in since it was named) is passed over.
        let arrival = replica::arrival::point(self.replica.tree())
            .filter(|&(ground, at)| ground == l.at.0 && !sealed((ground, at)))
            .map(|at| birth_ring(l.entry, at));
        let standing = Rings(
            arrival
                .iter()
                .chain(host.then_some(&l.ring))
                .chain(&floor)
                .chain(&main)
                .collect(),
        );
        // What each waiting Soul's body is born wearing (#11034, `crate::worn`): read here, before the births, for its
        // build says where the body has room.
        let mut dressed: BTreeMap<Id, worn::Dress> = BTreeMap::new();
        for soul in l.unborn.iter().map(|h| h.0).collect::<BTreeSet<_>>() {
            let join = (l.unborn.iter().filter(|h| h.0 == soul))
                .filter_map(|h| Intent::read(&h.1).ok())
                .find(|i| i.verb.as_str() == JOIN);
            let known = worn::Known {
                join: join.as_ref().map(|i| &i.parameters),
                paired: self.paired_looks.get(&soul),
                wearing: self.wear.as_ref(),
                fits: &|build| b.town.surfaces_for(build.size).is_some(),
            };
            dressed.insert(soul, self.wardrobe.dress(soul, &known));
        }
        let build_of = |soul: Id| {
            dressed
                .get(&soul)
                .map_or(skills::wear::DEFAULT, |d| d.build)
        };
        let mut born = b.births_built(&mut l.life, now, &standing, &l.family, &build_of);
        let mut taken = Vec::new();
        for x in &mut born {
            // The world's body kind, as its header pins it (K10 writes the plain name).
            for c in &mut x.changes {
                if let Change::Create {
                    kind, node, fields, ..
                } = c
                {
                    *kind = l.kind.clone();
                    if *node == x.body
                        && let Some(wears) = dressed.get(&x.soul).and_then(|d| d.wears.as_ref())
                    {
                        fields.extend([wears.field()]);
                    }
                }
            }
            let (mine, rest) = std::mem::take(&mut l.unborn)
                .into_iter()
                .partition(|h| h.0 == x.soul);
            l.unborn = rest;
            self.wardrobe.answered(x.soul);
            taken.push((x.clone(), mine));
        }
        // A birth that found no place after the whole search is withdrawn, and its Soul's waiting intents are refused
        // by its name (`birth-no-free-place`, `birth-off-surface`): never left with no answer.
        let mut refused = Vec::new();
        let held: Vec<(Id, &'static str)> = l
            .unborn
            .iter()
            .map(|h| h.0)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .filter_map(|s| Some((s, l.life.held_back(s)?)))
            .collect();
        for (soul, why) in held {
            // What it wears never keeps a Soul out: it is tried once more in the usual size, at the next tick (#11034).
            if (dressed.get(&soul)).is_some_and(|d| self.wardrobe.no_room(soul, d)) {
                l.life.try_again(soul);
                continue;
            }
            self.wardrobe.answered(soul);
            l.life.withdraw(soul);
            let (mine, rest) = std::mem::take(&mut l.unborn)
                .into_iter()
                .partition::<Vec<_>, _>(|h| h.0 == soul);
            l.unborn = rest;
            refused.extend(
                mine.into_iter()
                    .map(|(_, bytes, reply, stamps)| (why, bytes, reply, stamps)),
            );
        }
        for (why, bytes, reply, stamps) in refused {
            let (Ok(intent), Some(key)) = (Intent::read(&bytes), actor_key(&bytes)) else {
                continue;
            };
            let detail = match why {
                sim::life::OFF_SURFACE => {
                    "no ground this body can stand on and leave within 16 m of where Souls arrive; next: act \
                     life:join again once the world's creator has named another place (souls-god arrival <place>)"
                }
                _ => {
                    "no free place to stand within 16 m of where Souls arrive; next: act life:join again once a \
                     body there has moved"
                }
            };
            let said = Refusal {
                name: why,
                detail: detail.to_owned(),
            };
            let a = self.refused(intent.actor, intent.sequence, &said);
            self.answered(key, intent.sequence, None, None, &a, (vec![reply], stamps));
        }
        for (x, mine) in taken {
            let mut later: Vec<(Vec<u8>, Reply, Stamps)> = Vec::new();
            let mut join = None;
            for (_, bytes, reply, stamps) in mine {
                let is_join =
                    join.is_none() && Intent::read(&bytes).is_ok_and(|i| i.verb.as_str() == JOIN);
                if is_join {
                    join = Some((bytes, reply, stamps));
                } else {
                    later.push((bytes, reply, stamps));
                }
            }
            self.told.insert(x.soul);
            let dress = dressed.remove(&x.soul);
            self.born(x, join, dress, now);
            for (bytes, reply, stamps) in later {
                self.arrival(&bytes, reply, stamps, now);
            }
        }
    }

    /// Writes one birth: the body's node (named by `join`'s words when it is one) and its link to its Soul. A join is
    /// answered with that entry; one sent again, or stale, is answered as any repeat.
    fn born(
        &mut self,
        x: sim::life::Born,
        join: Option<(Vec<u8>, Reply, Stamps)>,
        dress: Option<worn::Dress>,
        now: Micros,
    ) {
        let mut changes = x.changes;
        let mut cause = (Cause::World, Actor::World);
        let mut answer = None;
        if let Some((bytes, reply, stamps)) = join {
            let read = Intent::read(&bytes).ok().zip(actor_key(&bytes));
            match read.map(|(i, k)| {
                let fresh = matches!(self.sequences.seen(&k, i.sequence), Seen::Fresh);
                (i, k, fresh)
            }) {
                Some((mut intent, key, true)) if !expired(intent.expiry, now) => {
                    // #7565, #11034: what the body is born wearing is carried in the join the world records.
                    if let Some(dress) = &dress {
                        let wearing = self.wear.as_ref();
                        (intent.parameters).extend(worn::recorded(x.soul, dress, wearing));
                    }
                    let mut kept = Vec::new();
                    let value = words::keep(
                        intent.to_value(),
                        &self.text,
                        Audience::Everyone,
                        x.body,
                        &mut kept,
                    );
                    if let (Ok(value), Some(id)) = (value, Id::new(self.lineage, self.next_intent))
                    {
                        self.next_intent += 1;
                        if let Some(Change::Create { fields, .. }) = changes.first_mut() {
                            fields.extend(words::naming(&value));
                        }
                        cause = (Cause::Intent(id), intent.actor);
                        self.inputs.push(Input::Intent {
                            id,
                            soul: x.body,
                            verb: intent.verb.clone(),
                            words: None,
                        });
                        answer = Some((id, intent, key, value, reply, stamps));
                    } else {
                        // Words refused: the body is born unnamed, and the join is taken as any intent.
                        self.arrival(&bytes, reply, stamps, now);
                    }
                }
                _ => self.arrival(&bytes, reply, stamps, now),
            }
        }
        let node = match changes.first() {
            Some(Change::Create { pose, .. }) => pose.frame.node,
            _ => self.replica.header().zone,
        };
        let effect = Effect {
            envelope: Envelope {
                sequence: self.replica.version(),
                at: now,
                cause: cause.0,
                actor: cause.1,
                audience: Audience::Everyone,
                node,
            },
            body: Body::Changes(
                changes
                    .into_iter()
                    .map(|change| ChangeRec {
                        change,
                        rest: Rest::new(),
                    })
                    .collect(),
            ),
            events: None,
            rest: Rest::new(),
        };
        let written = self.write(effect);
        if let Err(r) = &written {
            eprintln!("worldd: a birth was not written: {r}");
        }
        if let Some((id, intent, key, value, reply, stamps)) = answer {
            let a = match written {
                Ok(()) => edit_receipt(
                    (intent.actor, intent.sequence, id),
                    self.receipts.entries(id).to_vec(),
                    BTreeMap::new(),
                    crate::undo::said::and(
                        None,
                        dress.and_then(|d| d.gone).map(|words| (worn::GONE, words)),
                    ),
                ),
                Err(r) => self.refused(intent.actor, intent.sequence, &r),
            };
            self.answered(
                key,
                intent.sequence,
                Some(id),
                Some(value),
                &a,
                (vec![reply], stamps),
            );
        }
    }

    /// #9493: whether `soul` cannot leave the world yet: it alone holds a load whose landing is not judged
    /// ([`Engine::retire_owed`]). Letting go now would leave the load in the air. From `until` on it leaves regardless.
    fn leave_waits(&mut self, soul: Id, until: Micros, now: Micros) -> bool {
        let body = self.life.as_ref().and_then(|l| l.life.body_of(soul));
        match (body, self.engine.as_mut(), self.bodies.as_ref()) {
            (Some(body), Some(e), Some(b)) if now < until => {
                e.retire_owed(&self.replica, b, self.ground_writes.unmapped, body, now)
            }
            _ => false,
        }
    }

    /// What `soul`'s body holds alone, if a load ([`Engine::alone_holding`]).
    fn holds_alone(&self, soul: Id) -> Option<(Id, bool, Option<Micros>)> {
        let body = self.life.as_ref()?.life.body_of(soul)?;
        self.engine.as_ref()?.alone_holding(body)
    }

    /// The accepted leaves that waited: each whose load is down, or whose wait is over, is done now.
    fn leaves_again(&mut self, now: Micros) {
        for mut w in std::mem::take(&mut self.leaves_waiting) {
            let holds = self.holds_alone(w.soul);
            let same = holds.is_some() && w.asked.1 == holds && now < w.asked.0 + LEAVE_ASKED;
            if same && now < w.until {
                self.leaves_waiting.push(w);
                continue;
            }
            if self.leave_waits(w.soul, w.until, now) {
                w.asked = (now, self.holds_alone(w.soul));
                self.leaves_waiting.push(w);
                continue;
            }
            let asked = (w.key, w.intent.sequence, w.value);
            let to = (w.waiters, w.stamps);
            self.leave(w.soul, (w.id, false), asked, &w.intent, to, now);
        }
    }

    /// A leave (C3): `soul`'s body retired by K10's path, its link ended and its node removed in one entry, the move
    /// it was making ended `retired`; answered with that entry, or refused by name.
    fn leave(
        &mut self,
        soul: Id,
        (id, fresh): (Id, bool),
        (key, sequence, value): (Vec<u8>, u64, Value),
        intent: &Intent,
        (waiters, stamps): (Vec<Reply>, Stamps),
        now: Micros,
    ) {
        let actor = intent.actor;
        // The entry is the body's own (T6 rule 6: it writes its own node and link).
        let mut node = self.replica.header().zone;
        let mut held = Vec::new();
        let mut leaving = Vec::new();
        let mut wore = None;
        if let Some(body) = self.life.as_ref().and_then(|l| l.life.body_of(soul)) {
            node = body;
            // #11034: what it comes back in.
            let tree = self.replica.tree();
            wore = tree.handle(body).and_then(|h| tree.node(h)).and_then(|n| {
                worn::Wears::of(n.fields(), self.wear.as_ref().map(|w| &w.catalogue))
            });
            // #9016: what it holds is put where its ride has it by the clock, not at a tick the world owes.
            let clock = self.opened(now);
            held = self.held(body, clock);
            // A form's run on the body is ended first, while the body is still the controller's: at once, not when the
            // step it is in ends, for its links go with the body. All that tells of its end is written here, before the
            // body goes, as everything this leave writes is.
            let (ending, acts) =
                self.forms
                    .gone(self.replica.tree(), self.bodies.as_mut(), body, now);
            if !ending.is_empty()
                && let Err(r) = self.commit_free(ending)
            {
                eprintln!("worldd: the end of a leaving Soul's act was not written: {r}");
            }
            for (act, how) in acts {
                self.role_parts.2.ended(act, how == "done", now);
                self.form_ended(act, how, None, None, Default::default(), now);
            }
            // And every activity it is in, as a leave (0.135 A2): its partners are not left holding with a ghost.
            if let (Some(e), Some(b)) = (self.engine.as_mut(), self.bodies.as_mut()) {
                leaving = e.retiring(
                    &self.replica,
                    b,
                    self.ground_writes.unmapped,
                    body,
                    id,
                    soul,
                    now,
                );
            }
            // #8297: and every thing whose own leave passes a link on or takes back what it gave, as that leave: a
            // table's turn goes to the next player and the hand it dealt is taken back, never set down with the rest.
            // Written by itself: refused, the Soul still leaves and those links are only taken down. Removing the body
            // takes only the links that end at it, so one from its Soul would stay with a Soul that has gone.
            let left = self
                .forms
                .retire_leaves(self.replica.tree(), soul, body, now);
            if !left.is_empty() {
                let tree = self.replica.tree();
                let unlinks: Vec<Effect> = acts::ends_taken(tree, &left)
                    .into_iter()
                    .filter_map(|(node, link)| taken_down(tree, node, link, now))
                    .collect();
                if let Err(r) = self.try_own(left) {
                    eprintln!(
                        "worldd: leave-unwritten: things left by a retire keep what they gave, their links only taken down: {r}"
                    );
                    self.write_own(unlinks, "links left by a retire");
                }
                let tree = self.replica.tree();
                held.retain(|(thing, ..)| tree.handle(*thing).is_some());
            }
        }
        let retired = match (self.life.as_mut(), self.bodies.as_mut()) {
            (Some(l), Some(b)) => b.retire(&mut l.life, soul, now),
            _ => Err(Refusal {
                name: "soul-not-embodied",
                detail: String::new(),
            }),
        };
        let (r, open) = match retired {
            Ok(x) => x,
            Err(r) => {
                let a = self.refused(actor, sequence, &r);
                let id = (!fresh).then_some(id);
                return self.answered(key, sequence, id, Some(value), &a, (waiters, stamps));
            }
        };
        // One retired for good never comes back: nothing is kept of it.
        let ends = (self.directory.as_ref()).is_some_and(|(d, _)| d.retired.contains(&soul));
        if !ends {
            let paired = self.paired_looks.get(&soul);
            self.wardrobe.keep(&self.text, soul, wore, paired);
        }
        // An accepted one was numbered and recorded when it was accepted.
        if fresh {
            self.next_intent += 1;
            self.inputs.push(Input::Intent {
                id,
                soul: r.body,
                verb: intent.verb.clone(),
                words: None,
            });
        }
        // What it held is set down where it stood (a leave of its hand and an arrive on the ground, in the same part),
        // before the node goes: a leave never takes a thing out of the world with the body.
        let header = self.replica.header().clone();
        let mut effects = leaving;
        for (thing, pose, rides) in held {
            let Some(transfer) = self.life.as_mut().and_then(|l| l.mint.mint().ok()) else {
                continue;
            };
            let entry = |node, body| Effect {
                envelope: words::envelope(0, now, id, actor, node),
                body,
                events: None,
                rest: Rest::new(),
            };
            let on = pose.frame.node;
            effects.push(entry(
                thing,
                Body::Transfer(TransferRec::Leave {
                    transfer,
                    node: thing,
                    lineage: header.lineage,
                    zone: header.zone,
                    pose,
                }),
            ));
            effects.push(entry(
                on,
                Body::Transfer(TransferRec::Arrive {
                    transfer,
                    carried: Vec::new(),
                }),
            ));
            // #8926: left on a seat that runs about its thing, it rides on with the seat: on the seat's own course,
            // which every reader of a node's place follows, until the world puts it down where riders get off.
            if let Some((slot, course)) = rides {
                if let Some(c) = course {
                    effects.push(entry(
                        thing,
                        Body::Changes(vec![ChangeRec {
                            change: Change::Set {
                                node: thing,
                                field: replica::schedule::F_COURSE,
                                to: c,
                                by: None,
                            },
                            rest: Rest::new(),
                        }]),
                    ));
                }
                // Read from the tree first if nothing was yet (a leave in the first tick after a restart): what rode
                // on from before stays aboard.
                sim::setdown::aboard(&mut self.aboard, self.replica.tree())
                    .insert(thing, (on, slot, 0));
            }
        }
        effects.push(Effect {
            envelope: words::envelope(0, now, id, actor, node),
            body: Body::Changes(
                r.changes
                    .into_iter()
                    .map(|change| ChangeRec {
                        change,
                        rest: Rest::new(),
                    })
                    .collect(),
            ),
            events: None,
            rest: Rest::new(),
        });
        let a = match self.write_all(effects) {
            Ok(()) => Answer::Receipt {
                actor,
                sequence,
                intent: id,
                entries: self.receipts.entries(id).to_vec(),
                names: BTreeMap::new(),
            },
            Err(e) => self.refused(actor, sequence, &e),
        };
        if let Some(i) = open
            && let Some(o) = self.open.get(&i)
        {
            let (actor, sequence) = (o.actor, o.sequence);
            self.end(i, |c| c.refusal(actor, sequence, "retired"));
        }
        self.answered(key, sequence, Some(id), Some(value), &a, (waiters, stamps));
    }

    /// What `body` holds (its node's children) and, for each, its pose set down on the node the body stands on,
    /// where it is this tick (C3: a leave never takes a thing out of the world with the body). The body's place is the
    /// controller's, read by the one function that knows it, so one in a slot is at the slot's point and one on a rise
    /// at the rise's height (#8813); the tree's only when the controller has none in a frame the tree has. A slot
    /// its thing lists no point for is at its entry's (#8827); in one whose point is not known, the body counts as at
    /// the thing's middle. Never refused.
    ///
    /// #8926: what a rider leaves from a seat that runs about its thing stays on the seat: put in the thing at the
    /// point the seat's run has it at now, with the seat's slot and the seat's own course to ride on by (the third of
    /// each: [`Clock::left_put`] puts it down where the seat's riders get off). Never at once at a stop the seat has
    /// not come to. A seat with no way off (no stop in reach, an unreadable run, no points from its entry) leaves it at
    /// the seat's own stand point ([`sim::setdown::left_on`]), and only with none at the thing's middle; the world then
    /// puts it down from there, by the same check.
    #[allow(clippy::type_complexity)]
    fn held(&self, body: Id, now: Micros) -> Vec<(Id, Pose, Option<(u64, Option<Value>)>)> {
        let tree = self.replica.tree();
        let Some(h) = tree.handle(body) else {
            return Vec::new();
        };
        let Some(n) = tree.node(h) else {
            return Vec::new();
        };
        let (Some(parent), Some(birth)) = (n.parent(), n.place()) else {
            return Vec::new();
        };
        let told = self
            .bodies
            .as_ref()
            .and_then(|b| b.runner.controller.body(body))
            .map(|b| (b.pose.frame, b.pose.position, b.pose.support));
        let last = Frame {
            node: parent,
            slot: n.slot(),
        };
        let points = |thing, slot| crate::edit_places::point_of(tree, &self.boot, thing, slot);
        let (on, at, rides) = told
            .into_iter()
            .chain([(last, birth.position, birth.support)])
            .find_map(|(frame, p, support)| {
                if let (Some((at, rides)), Some(slot)) =
                    (sim::setdown::left_on(tree, frame, &points, now), frame.slot)
                {
                    let course = sim::setdown::slot_course(tree, frame).filter(|_| rides);
                    return Some((frame.node, at, Some((slot, course))));
                }
                let mut at = sim::setdown::body_on(tree, frame, p, &points, now).ok()?;
                // On the surface below a body above it (a jump), not in the air.
                if let Support::Surface { height, .. } = support {
                    at.y = at.y.saturating_sub(height);
                }
                Some((frame.node, at, None))
            })
            .unwrap_or((parent, birth.position, None));
        tree.children(h)
            .unwrap_or(&[])
            .iter()
            .filter_map(|&c| {
                let c = tree.node(c)?;
                let pose = Pose {
                    frame: Frame {
                        node: on,
                        slot: None,
                    },
                    position: at,
                    orientation: Quat::IDENTITY,
                    support: match &rides {
                        Some((_, Some(_))) => Support::None,
                        _ => Support::Surface {
                            surface: on,
                            height: 0,
                        },
                    },
                };
                Some((c.id(), pose, rides.clone()))
            })
            .collect()
    }

    /// #8926: each thing a Soul left on a seat that runs about its thing is put down by the world once its seat stands
    /// where riders get off: beside that stop's stand point, by a set-down's ordinary choice of a place
    /// ([`Engine::put_left`]: on a surface, clear of other things and of every body, the stand point itself kept free
    /// for the riders who are stood there), and its course is ended. Until then it rides: nothing is written. A seat
    /// with no run to read is put down from its own stand point at once. A thing taken off the ride meanwhile only has
    /// its course ended. One no place fits rides on with its seat and is tried again half a minute on; one walkers would go
    /// round is left on the seat (its put needs the walkers' maps made again, off the clock), and asked again only as
    /// often. Each put is written as it is chosen, so the next thing's place is chosen clear of it. Where the seat stands
    /// is read by the clock, never at the start of a tick the world owes (#9166).
    ///
    /// `crews` as in [`Clock::set_downs`].
    fn left_put(&mut self, crews: &[PartChecked], now: Micros) {
        use replica::schedule::{F_COURSE, course::Course};
        // After a restart: every thing on a course that is one of its parent's seats' own.
        sim::setdown::aboard(&mut self.aboard, self.replica.tree());
        if self.aboard.as_ref().is_none_or(BTreeMap::is_empty)
            || now.rem_euclid(1_000_000) >= self.tick_us
        {
            return;
        }
        // #9166: where a seat stands is judged by the clock, as the leave that left the thing on it is (#9016): a tick a
        // restarted world still owes starts where the ride has been, and would put the thing down at a stop it has left.
        let clock = self.opened(now);
        // What is written later counts too: it was worked out before, and its place is taken.
        let lands: Vec<_> = self.landing(crews).into_iter().flatten().collect();
        let riding = self.aboard.clone().unwrap_or_default();
        let mut done = Vec::new();
        let mut waits = Vec::new();
        for (thing, (ride, slot, wait)) in riding {
            if now < wait {
                continue;
            }
            let tree = self.replica.tree();
            let Some(n) = tree.handle(thing).and_then(|h| tree.node(h)) else {
                done.push(thing);
                continue;
            };
            let on_course = n.fields().get(&F_COURSE).and_then(Course::read).is_some();
            let ended = |audience| Effect {
                envelope: Envelope {
                    sequence: 0,
                    at: now,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience,
                    node: thing,
                },
                body: Body::Changes(vec![ChangeRec {
                    change: Change::Set {
                        node: thing,
                        field: F_COURSE,
                        to: Value::Map(BTreeMap::new()),
                        by: None,
                    },
                    rest: Rest::new(),
                }]),
                events: None,
                rest: Rest::new(),
            };
            // Taken off the ride since (picked up, moved by a creator): only its course ends, in a part of its own.
            if n.parent() != Some(ride) || n.slot().is_some() {
                let mine = if on_course {
                    vec![ended(n.audience())]
                } else {
                    Vec::new()
                };
                self.left_write(thing, mine, true, (&mut done, &mut waits));
                continue;
            }
            let frame = Frame {
                node: ride,
                slot: Some(slot),
            };
            let points = |thing, slot| crate::edit_places::point_of(tree, &self.boot, thing, slot);
            let own = sim::setdown::slot_course(tree, frame);
            // Its seat's run was laid again (another start): it rides that, as its seat does.
            if on_course
                && let Some(c) = &own
                && n.fields().get(&F_COURSE) != Some(c)
            {
                let mut e = ended(n.audience());
                e.body = Body::Changes(vec![ChangeRec {
                    change: Change::Set {
                        node: thing,
                        field: F_COURSE,
                        to: c.clone(),
                        by: None,
                    },
                    rest: Rest::new(),
                }]);
                self.left_write(thing, vec![e], false, (&mut done, &mut waits));
                continue;
            }
            // Where its riders get off here, as the places have the stop (the stand point a rider is stood at, moved
            // clear of a wall as the case may be).
            let registered = self
                .bodies
                .as_ref()
                .filter(|_| on_course)
                .and_then(|b| b.slots.off_at(ride, slot, clock));
            let (floor, local) = match registered {
                Some(None) => continue,
                Some(Some(at)) => at,
                // A seat the places hold no run of: as the tree and its entry have it; with no run to read at all,
                // at its own stand point.
                None => {
                    if on_course
                        && own.is_some()
                        && !sim::setdown::rests(tree, frame, &points, clock)
                    {
                        continue;
                    }
                    let stand = sim::setdown::way_off(tree, frame, &points, clock)
                        .or_else(|| Some(points(ride, slot)?.stand));
                    let floor = tree
                        .handle(ride)
                        .and_then(|h| tree.node(h))
                        .and_then(|r| Some((r.parent()?, r.place()?)));
                    let (Some(stand), Some((floor, placed))) = (stand, floor) else {
                        continue;
                    };
                    let Ok(local) = placed
                        .orientation
                        .rotate(stand)
                        .and_then(|v| v.plus(placed.position))
                    else {
                        continue;
                    };
                    (floor, local)
                }
            };
            // On the floor under it: the stand point's height is its entry's, and the ground there may be higher or
            // lower (a station up a mountain, a ride on a slope).
            let span = [local.x - 1, local.z - 1, local.x + 1, local.z + 1];
            let local = sim::ground::scene::Terrain::within(tree, floor, span)
                .ok()
                .flatten()
                .and_then(|t| t.height_at(local.x, local.z))
                .map_or(local, |y| Vec3::new(local.x, y, local.z));
            let planned = match (self.engine.as_mut(), self.bodies.as_mut()) {
                (Some(e), Some(b)) => {
                    let who = buildsafe::moving(b);
                    let mut keep =
                        crate::setdown::stood(tree, &self.boot, &who, &b.classes(), clock);
                    // The stand point itself, kept free for the riders who are stood there.
                    if let Ok(x) = sim::ground::scene::xform_to(
                        tree,
                        tree.handle(floor).unwrap_or(tree.root()),
                        tree.root(),
                    ) && let Ok(p) = x.point(local)
                    {
                        keep.push((p, replica::kinds::sizes::Size::Standard));
                    }
                    e.put_left(tree, &mut b.town, thing, (floor, local), &keep)
                }
                _ => continue,
            };
            if left_tried_again(&planned) {
                // No place fits here, or walkers go round it (its put needs their maps made again, off the clock): it
                // rides on, and is tried again in half a minute (at this stop or the next), never each second: a try
                // reads every footprint in the world.
                if let Err(r) = &planned {
                    eprintln!(
                        "worldd: {} left on {} is not put down yet, by {local:?} of {}: {r}",
                        replica::world_model::show(thing),
                        replica::world_model::show(ride),
                        replica::world_model::show(floor)
                    );
                }
                waits.push(thing);
                continue;
            }
            let Ok(p) = planned else { continue };
            // An act or a crew puts something there, in this tick or once its map is written: it rides on, and is tried
            // again in a second.
            if let Some(e) = &self.engine
                && crate::setdown::lands_there(tree, e.hand_rules(), &p, &lands)
            {
                continue;
            }
            let audience = n.audience();
            let course = n.fields().contains_key(&F_COURSE);
            let mut effects: Vec<Effect> = Vec::new();
            effects.extend(p.entries.into_iter().map(|(node, audience, body)| Effect {
                envelope: Envelope {
                    sequence: 0,
                    at: now,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience,
                    node,
                },
                body,
                events: None,
                rest: Rest::new(),
            }));
            if course {
                effects.push(ended(audience));
            }
            // Written at once, so the next thing's place is chosen clear of this one (two left on one seat).
            self.left_write(thing, effects, true, (&mut done, &mut waits));
        }
        if let Some(a) = self.aboard.as_mut() {
            for t in waits {
                if let Some(w) = a.get_mut(&t) {
                    w.2 = now + 30_000_000;
                }
            }
        }
        if let Some(a) = self.aboard.as_mut() {
            for t in done {
                a.remove(&t);
            }
        }
    }

    /// #8926: writes `effects` for `thing`, left on a ride, as a part of their own. Once they are written, a `finished`
    /// thing is no longer aboard (put down, or taken off the ride). A part the world refuses leaves it aboard, tried again
    /// half a minute on.
    fn left_write(
        &mut self,
        thing: Id,
        effects: Vec<Effect>,
        finished: bool,
        (done, waits): (&mut Vec<Id>, &mut Vec<Id>),
    ) {
        let written = if effects.is_empty() {
            Ok(())
        } else {
            self.try_own(effects)
        };
        match written {
            Ok(()) if finished => done.push(thing),
            Ok(()) => {}
            Err(r) => {
                eprintln!(
                    "worldd: what {} left on a ride needs was not written: {r}",
                    replica::world_model::show(thing)
                );
                waits.push(thing);
            }
        }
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

    /// An envelope of the world's own, at `at` on node `node` (its sequence is set when written).
    fn own(node: Id, at: Micros) -> Envelope {
        Envelope {
            sequence: 0,
            at,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node,
        }
    }

    /// One fire's two entries on the world node at `at` (E6): its changes with its event, then its old timer cleared
    /// and the next set; the next goes on the due list.
    fn put_sky(&mut self, at: Micros, w: Fire) {
        let Some(h) = self.sky.as_mut() else { return };
        let Ok(id) = h.mint.mint() else {
            eprintln!("worldd: the sky's timer ids are spent");
            return;
        };
        let world = h.daylight.world;
        let mut recs = Vec::new();
        if let Some(old) = h.timers.insert(w.timer.clone(), id) {
            recs.push(TimerRec::Clear { timer: old });
        }
        recs.push(TimerRec::Set {
            timer: id,
            due: w.next,
            name: w.timer.clone(),
        });
        let _ = h.due.set(Timer {
            node: world,
            id,
            due: w.next,
            name: w.timer,
        });
        let changes = Effect {
            envelope: Clock::own(world, at),
            body: Body::Changes(recs_of(w.changes)),
            events: w.event.map(|e| vec![e]),
            rest: Rest::new(),
        };
        let timers = Effect {
            envelope: Clock::own(world, at),
            body: Body::Timers(recs),
            events: None,
            rest: Rest::new(),
        };
        self.write_own(vec![changes, timers], "the sky");
    }

    /// Whether an edit or an undo that removes the nodes `gone` (each with the operation that does) takes away a thing, or
    /// what it is in, that an act ending in this tick has entries at: worked out as the bodies stepped, written after
    /// the edits ([`Clock::write_forms`]). Refused as an edit on what changed since its check is, so the act's end is
    /// written and the edit asked again (#9728): a leave holds no place of its thing any more in its last ticks, and an
    /// end at a thing just removed would be refused by the world.
    fn ends_there(
        &self,
        mut gone: impl Iterator<Item = (Option<usize>, Id)>,
    ) -> Result<(), Refused> {
        let tree = self.replica.tree();
        let up = |id: &Id| tree.node(tree.handle(*id)?)?.parent();
        let out = self.forms.forms.out.iter().map(|e| e.envelope.node);
        let ends: BTreeSet<Id> = out
            .flat_map(|n| std::iter::successors(Some(n), up))
            .collect();
        match gone.find(|(_, id)| ends.contains(id)) {
            Some((op, _)) => Err(Refused {
                op,
                name: "edit.stale",
                detail: "an act at it ends just now".into(),
            }),
            None => Ok(()),
        }
    }

    /// What the forms bring to rest that is worked out and not written yet: this tick's, written after the edits and the
    /// set-downs ([`Clock::write_forms`]), with the parts that crews lay down or seat in it ([`Clock::crews_parts`]). And
    /// what is written later: what waits for its walkers' maps ([`Clock::hold_solids`]), and the crews' parts whose place
    /// was chosen and that go to the line in this tick, stand in it, are with the checker's thread ([`Turns::lands`]), or
    /// are `kept` for a tick that writes a new map ([`Clock::maps_apart`]).
    fn landing(&self, kept: &[PartChecked]) -> [Vec<crate::setdown::Landing>; 2] {
        let forms = &self.forms.forms;
        let solid = forms.map_effects.iter().flat_map(|(_, group)| group);
        let held = self.held.values().flat_map(|h| &h.first);
        let tree = self.replica.tree();
        let soon = forms.out.iter().chain(crews_effects(&self.seated));
        let asked = self.engine.iter().flat_map(|e| e.to_assemble());
        let asked = asked.filter(|r| r.step.keeps_its_place());
        let turns = self.edits.as_ref().map(|q| q.turns.borrow());
        let later = solid
            .chain(held)
            .chain(crews_effects(kept))
            .chain(asked.flat_map(|r| &r.effects))
            .chain(turns.iter().flat_map(|t| t.lands()));
        [
            crate::setdown::landing(tree, soon),
            crate::setdown::landing(tree, later),
        ]
    }

    /// The creator's weather a batch asks for (#3695), checked against world time `now`: none when it sets no weather
    /// field on the world node; refused when it sets some but not all, a level is outside 0 to 100, its end is not
    /// after now, or the world has no sky.
    fn weather_asked(
        &self,
        ops: &[edit::Op],
        now: Micros,
    ) -> Result<Option<sim::edit::weather::Asked>, Refused> {
        let tree = self.replica.tree();
        let Some(root) = tree.node(tree.root()) else {
            return Ok(None);
        };
        let world = root.id();
        let Some(asked) = sim::edit::weather::asked(ops, world) else {
            return Ok(None);
        };
        let asked = asked?;
        if self.sky.is_none() {
            return Err(Refused {
                op: None,
                name: sim::edit::weather::NO_SKY,
                detail: "this world's node has no sky".into(),
            });
        }
        sim::edit::weather::check(asked.levels, now, asked.until)?;
        let fog = root.fields().get(&replica::mood::F_FOG);
        sim::edit::weather::fog_left(ops, world, fog, asked.until)?;
        Ok(Some(asked))
    }

    /// After an undo or redo that set the weather back (#5073 follow-up): E6 takes the world node's weather as it now
    /// stands, its creator's end (none at 0) and its weather timer due at the next change the node holds (at once, if
    /// that has passed). The fields are the undo's; only the timer is written, so the node's hash stays the one the undo
    /// left and its redo is not refused as a conflict.
    fn weather_back(&mut self, now: Micros) {
        let tree = self.replica.tree();
        let Some(f) = tree.node(tree.root()).map(|n| n.fields().clone()) else {
            return;
        };
        let Some(h) = self.sky.as_mut() else { return };
        let Some(next) = f.get(&sky::F_WEATHER_NEXT).and_then(sky::as_int) else {
            return;
        };
        h.daylight.cfg.until = f.get(&sky::F_WEATHER_UNTIL).and_then(sky::as_int);
        self.weather_at(next.max(now), now);
    }

    /// The sky's weather timer, set for `due` in place of the one it has, written at `now`.
    fn weather_at(&mut self, due: Micros, now: Micros) {
        let Some(h) = self.sky.as_mut() else { return };
        let Ok(id) = h.mint.mint() else {
            eprintln!("worldd: the sky's timer ids are spent");
            return;
        };
        let (world, name) = (
            h.daylight.world,
            Name::new(sky::T_WEATHER).expect("a constant name"),
        );
        let mut recs = Vec::new();
        if let Some(old) = h.timers.insert(name.clone(), id) {
            let _ = h.due.clear(world, old);
            recs.push(TimerRec::Clear { timer: old });
        }
        recs.push(TimerRec::Set {
            timer: id,
            due,
            name: name.clone(),
        });
        let _ = h.due.set(Timer {
            node: world,
            id,
            due,
            name,
        });
        let timers = Effect {
            envelope: Clock::own(world, now),
            body: Body::Timers(recs),
            events: None,
            rest: Rest::new(),
        };
        self.write_own(vec![timers], "the sky's weather timer");
    }

    /// After the creator's batch commits: E6's weather write (its event, and the weather timer set for its end).
    fn put_weather(&mut self, now: Micros, w: sim::edit::weather::Asked) {
        let Some(h) = self.sky.as_mut() else { return };
        match sim::edit::weather::set(&mut h.daylight, w.kind, w.levels, now, w.until) {
            Ok(write) => self.put_sky(now, write),
            Err(r) => eprintln!("worldd: the creator's weather was not set: {}", r.name),
        }
    }

    /// The mapping this start applies, as its time effect and the zone root's fields in one part (E7b, #3516).
    fn put_clock(&mut self, now: Micros) {
        let Some((applied, latest)) = self.clock.take() else {
            return;
        };
        let zone = self.replica.header().zone;
        let mut effects = Vec::new();
        if !applied.is_empty() {
            effects.push(Effect {
                envelope: Clock::own(zone, now),
                body: Body::Time(applied.into_iter().map(TimeEffect::Mapping).collect()),
                events: None,
                rest: Rest::new(),
            });
        }
        let sets = latest
            .fields()
            .into_iter()
            .map(|(field, to)| Change::Set {
                node: zone,
                field,
                to,
                by: None,
            })
            .collect();
        effects.push(Effect {
            envelope: Clock::own(zone, now),
            body: Body::Changes(recs_of(sets)),
            events: None,
            rest: Rest::new(),
        });
        self.write_own(effects, "the clock's mapping");
    }

    /// Step 1 for the kinds the release added (#4954, [`Config::define`]): at this start's first tick, each its world
    /// neither pins in its header nor defines yet is defined, as a creator's kind is (#3697): a `souls:kind` node at the
    /// zone's root, for everyone, its name the pin, all in one entry of the world's own. The record is left empty: the
    /// world's rules for the kind come from its entries, which keep the entry, and a copy needs only the name, so the
    /// checkpoints and the stream's snapshots do not carry each entry's bytes. The world's log before it is unchanged,
    /// and every copy (a replay, the public stream, a fork) learns the kinds from the entry. When the world refuses the
    /// one entry, each kind is written in an entry of its own, and each refused one is said by name and stays refused
    /// per act (`kind-not-in-header`), as before.
    fn put_kinds(&mut self, now: Micros) {
        let Some((define, mut mint)) = self.define.take() else {
            return;
        };
        if !define.is_empty() {
            self.put_pins(now, define, &mut mint);
        }
        self.serve_activities();
        // Kept for the activities a creator defines later (#7309, [`Clock::define_activities`]).
        self.define = Some((Vec::new(), mint));
    }

    /// [`Clock::put_kinds`]' writing: each of `define` its world neither pins nor defines, a `souls:kind` node named by
    /// it, its ids minted by `mint`.
    fn put_pins(&mut self, now: Micros, define: Definitions, mint: &mut Minter) {
        let tree = self.replica.tree();
        let Some(root) = tree.node(tree.root()).map(|n| n.id()) else {
            return;
        };
        let header = self.replica.header();
        let mut creates = Vec::new();
        let mut names = Vec::new();
        for pin in define {
            if header.kinds.contains(&pin) || replica::kinds::defined::defines(tree, &pin) {
                continue;
            }
            let Ok(node) = mint.mint() else {
                eprintln!("worldd: the kinds added were not defined: no id left");
                return;
            };
            names.push(pin.as_str().to_owned());
            creates.push(Change::Create {
                node,
                kind: Name::new(&replica::kinds::defined::kind().0).expect("souls:kind's name"),
                pose: Pose {
                    frame: Frame {
                        node: root,
                        slot: None,
                    },
                    position: Vec3::ZERO,
                    orientation: Quat::IDENTITY,
                    support: Support::None,
                },
                audience: Audience::Everyone,
                fields: BTreeMap::from([
                    (replica::kinds::defined::NAME, Value::Text(pin)),
                    (replica::kinds::defined::ENTRY, Value::Bytes(Vec::new())),
                ]),
            });
        }
        if creates.is_empty() {
            return;
        }
        let effect = |creates: Vec<Change>| Effect {
            envelope: Clock::own(root, now),
            body: Body::Changes(recs_of(creates)),
            events: None,
            rest: Rest::new(),
        };
        let first = self.parts.len();
        if self.try_own(vec![effect(creates.clone())]).is_ok() {
            println!("kinds defined: {} [{}]", names.len(), names.join(", "));
        } else {
            let mut written = Vec::new();
            for (create, name) in creates.into_iter().zip(names) {
                match self.try_own(vec![effect(vec![create])]) {
                    Ok(()) => written.push(name),
                    Err(r) => eprintln!(
                        "worldd: the kind added {name} was not defined ({}: {}): it is refused per act",
                        r.name, r.detail
                    ),
                }
            }
            println!("kinds defined: {} [{}]", written.len(), written.join(", "));
        }
        // The edit checker's town takes the definitions too, as a set-down's commit (#6802): a creator's first place of
        // an added kind is committed on it before any other edit has rebuilt it.
        if let Some(w) = &self.walkers {
            for part in &self.parts[first..] {
                w.committed(Arc::clone(part), self.replica.version(), None);
            }
        }
    }

    /// #7309: after a creator's edit or its undo, the activities of its definitions are made as the start makes its
    /// entries' ([`crate::activity_kinds`]), when the definitions at the root changed: the engine takes each new one,
    /// with its role parts, and its pin is defined at the next tick as an added kind's is ([`Clock::put_kinds`]), where
    /// the served activities are written again, so the gateway hands them out with the entries. A changed definition
    /// is a new revision with an activity of its own; a kind's newest is the one served, and every revision's is known
    /// (an activity started under an older one runs on, and after a restart). An undone definition's activity is
    /// withdrawn at once (#7320): no new one is made, and each live one ends, its members let go as a leave does
    /// ([`Engine::withdraw`]); its definition and pin keep their bytes.
    fn define_activities(&mut self, update: Option<engine::Physical>) {
        if let Some(catalog) = &update {
            self.structure = Arc::clone(&catalog.structure);
        }
        let tree = self.replica.tree();
        let fulls = definition_basis(tree);
        if fulls == self.defined_seen {
            return;
        }
        let previous = std::mem::replace(&mut self.defined_seen, fulls);
        let definitions = crate::activity_kinds::definitions(tree);
        let made = crate::activity_kinds::of_definitions(&definitions);
        let every = crate::activity_kinds::of_definitions(&crate::activity_kinds::revisions(tree));
        let Some(e) = self.engine.as_mut() else {
            return;
        };
        let new = e.add_activities(tree, &definitions, every.clone(), import_eden::GROUND);
        if let Some(catalog) = update {
            e.physical(tree, &catalog, &previous);
        }
        let names: BTreeSet<Name> = every.iter().map(|a| a.name.clone()).collect();
        let withdrawn: Vec<Name> = self.defined_kinds.difference(&names).cloned().collect();
        if !withdrawn.is_empty() {
            e.withdraw(&withdrawn);
            println!(
                "activities withdrawn from the world: {}",
                withdrawn
                    .iter()
                    .map(|a| replica::world_model::plain(a.as_str()))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        self.defined_kinds = names;
        let header = self.replica.header();
        let pins: Vec<Name> = new
            .iter()
            .map(|a| a.name.clone())
            .filter(|n| !header.kinds.contains(n) && !replica::kinds::defined::defines(tree, n))
            .collect();
        if let Some((define, _)) = self.define.as_mut() {
            define.extend(pins);
        }
        self.role_parts.0 = crate::parts::Parts::read(&self.boot);
        self.role_parts.0.extend(crate::parts::Parts::read(
            &replica::rules::json::Value::Obj(definitions.clone()),
        ));
        // A kind defined or redefined may time things or stop timing them: the next tick reads them again.
        let (ends, kept) = (&mut self.entry_ends.0, &mut self.entry_ends.1);
        *ends = crate::entry_ends::Ends::read(&self.boot);
        kept.redefined(ends, &replica::rules::json::Value::Obj(definitions.clone()));
        if !new.is_empty() {
            println!(
                "activities defined in the world: {}",
                new.iter()
                    .map(|a| replica::world_model::plain(a.name.as_str()))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        // Served: the start's, but in place of a defined kind's, its newest revision's.
        let defined: Vec<&str> = definitions.iter().map(|(k, _)| k.as_str()).collect();
        let kinds: Vec<replica::activity::ActivityKind> = e
            .activity_kinds()
            .into_iter()
            .filter(|k| e.knows(&k.name))
            .filter(|k| {
                made.iter().any(|m| m.name == k.name)
                    || !replica::world_model::plain(k.name.as_str())
                        .strip_suffix("_activity")
                        .is_some_and(|base| defined.contains(&base))
            })
            .collect();
        // Served again only when what it is made from changed: a definition with no activity (a chair) serves nothing.
        let from = kinds
            .iter()
            .map(|k| k.name.as_str().to_owned())
            .chain(
                definitions
                    .iter()
                    .filter(|(d, _)| {
                        made.iter().any(|m| {
                            replica::world_model::plain(m.name.as_str()) == format!("{d}_activity")
                        })
                    })
                    .map(|(d, e)| format!("{d}={}", e.to_json())),
            )
            .collect::<Vec<_>>()
            .join("\n");
        if from != self.served_from {
            self.served_from = from;
            self.serve_again = Some((definitions, kinds));
        }
    }

    /// [`Clock::define_activities`]' served activities, written once their pins are defined.
    fn serve_activities(&mut self) {
        if let (Some(again), Some(tx)) = (self.serve_again.take(), &self.served_activities) {
            let _ = tx.send(again);
        }
    }

    /// Step 1 at a start's first tick: how fast a walk, a jog and a run go from now on, on the world's root
    /// ([`replica::paces::F_PACES`], #8641), when this start was asked for other paces than the root says. A world never
    /// asked for any, or asked for the engine's own before it had others, writes none.
    fn put_paces(&mut self, now: Micros) {
        let Some(asked) = self.paces_asked.take() else {
            return;
        };
        let tree = self.replica.tree();
        let Some(root) = tree.node(tree.root()) else {
            return;
        };
        let own = sim::gaits::Paces::default().mm();
        if replica::paces::read(root.fields()).map(|had| had.unwrap_or(own)) == Ok(asked.mm()) {
            return;
        }
        let world = root.id();
        let set = Effect {
            envelope: Clock::own(world, now),
            body: Body::Changes(recs_of(vec![Change::Set {
                node: world,
                field: replica::paces::F_PACES,
                to: replica::paces::value(asked.mm(), now),
                by: None,
            }])),
            events: None,
            rest: Rest::new(),
        };
        self.write_own(vec![set], "the world's paces");
    }

    /// Step 1 at a start's first tick, after the sky has caught up: the rules of its own the world goes by from now on, on
    /// its root ([`replica::addons::F_ADDONS`], #10895), where they are not those the root names; the weather is then asked
    /// again at once. A world never given a rule writes none.
    fn put_addon(&mut self, now: Micros) {
        use replica::addons::{F_ADDONS, Question, read, value};
        let crate::addons::Sets { weather, pace, act } = std::mem::take(&mut self.addon_next);
        if weather.is_none() && pace.is_none() && act.is_none() {
            return;
        }
        let tree = self.replica.tree();
        let Some(root) = tree.node(tree.root()) else {
            return;
        };
        let mut held = read(root.fields()).unwrap_or_default();
        let (weather, pace) = (weather.map(Option::unzip), pace.map(Option::unzip));
        let act = act.map(Option::unzip);
        if let Some((named, _)) = &weather {
            held.set(Question::Weather, named.clone(), now);
        }
        if let Some((named, _)) = &pace {
            held.set(Question::Pace, named.clone(), now);
        }
        if let Some((named, _)) = &act {
            held.set(Question::Act, named.clone(), now);
        }
        let world = root.id();
        let set = Effect {
            envelope: Clock::own(world, now),
            body: Body::Changes(recs_of(vec![Change::Set {
                node: world,
                field: F_ADDONS,
                to: value(&held),
                by: None,
            }])),
            events: None,
            rest: Rest::new(),
        };
        // The root is what holds: a rule it does not name does not run.
        if let Err(r) = self.try_own(vec![set]) {
            eprintln!("worldd: add-on: the world keeps the rules it had: {r}");
            return;
        }
        let cal = self.sky.as_ref().map(|h| h.daylight.cfg.cal.clone());
        if let Some((named, rule)) = pace {
            self.addon.set(Question::Pace, named, now, cal.as_ref());
            let unloaded = rule.as_ref().and_then(|r| r.unloaded());
            self.addon.tell(Question::Pace, None, unloaded);
            if let Some(b) = self.bodies.as_mut() {
                b.pace_rule = rule;
            }
        }
        if let Some((named, rule)) = act {
            self.addon.set(Question::Act, named, now, cal.as_ref());
            let unloaded = rule.as_ref().and_then(|r| r.unloaded());
            self.addon.tell(Question::Act, None, unloaded);
            self.forms.rule = rule;
        }
        if let Some((named, rule)) = weather
            && let Some(h) = self.sky.as_mut()
        {
            h.daylight.set_rule(rule);
            self.addon.set(Question::Weather, named, now, cal.as_ref());
            self.weather_at(now, now);
            self.fire_sky(now);
        }
    }

    /// After the sky's timers: how the world's own rule did for the day it was last asked for, when that has changed.
    fn tell_addon(&mut self) {
        if let Some(h) = &self.sky
            && let Some((day, failed)) = h.daylight.ruled()
        {
            (self.addon).tell(replica::addons::Question::Weather, Some(day), failed);
        }
    }

    /// After the world's own rule for `question` was asked for walks (#11543) or acts (#11558): why it failed for one, if
    /// it did.
    fn tell_failed(
        &mut self,
        question: replica::addons::Question,
        failed: Option<String>,
        now: Micros,
    ) {
        if let Some(why) = failed {
            let cal = self.sky.as_ref().map(|h| &h.daylight.cfg.cal);
            let day = cal.and_then(|c| c.local(now).ok());
            let day = day.map(|l| l.div_euclid(sky::DAY_US));
            self.addon.tell(question, day, Some(&why));
        }
    }

    /// #11558: what a rule of the world's own has against the thing that the Soul of `a` says yes to as somebody hands it
    /// over: it comes into its hands as one it takes does.
    fn gift_ruled_out(
        &self,
        tree: &replica::tree::Tree,
        a: &engine::Act,
        now: Micros,
    ) -> Option<Told> {
        if a.verb != engine::Verb::Accept || self.forms.rule.is_none() {
            return None;
        }
        let thing = self.engine.as_ref()?.gives_to(a.target?, a.body, now)?;
        let bodies = self.bodies.as_ref();
        (self.forms).rule_says(tree, bodies, (a.body, thing, thing), ("accept", 1), now)
    }

    /// Step 1, at this start's first tick (#5068): what the world's default body is made of, on the world's root
    /// ([`replica::bodies::F_DEFAULT_FAMILY`]): the kind and the family this start gives a joining Soul's body
    /// ([`Join`]), so a view reads which slot is which hand from the world. Written only when the root does not hold
    /// exactly that, so a restart of an unchanged world writes nothing; a world that births no bodies writes none.
    fn put_family(&mut self, now: Micros) {
        if std::mem::replace(&mut self.family_put, true) {
            return;
        }
        let Some(l) = self.life.as_ref() else { return };
        let to = replica::bodies::default_family(&l.kind, &l.family);
        let tree = self.replica.tree();
        let Some(root) = tree.node(tree.root()) else {
            return;
        };
        let field = replica::bodies::F_DEFAULT_FAMILY;
        if root.fields().get(&field) == Some(&to) {
            return;
        }
        let world = root.id();
        let set = Effect {
            envelope: Clock::own(world, now),
            body: Body::Changes(recs_of(vec![Change::Set {
                node: world,
                field,
                to,
                by: None,
            }])),
            events: None,
            rest: Rest::new(),
        };
        self.write_own(vec![set], "the default body's family");
    }

    /// Step 1 at a start's first tick: where the world's host puts new Souls ([`Join::entry`], `world.json`'s arrival
    /// else its entry) on the world's root ([`replica::arrival::F_POINT`], #6723), so a creator's copy holds it.
    /// Written only when the root does not hold exactly that, so a restart of an unchanged world writes nothing; a
    /// world that births no bodies writes none.
    fn put_point(&mut self, now: Micros) {
        if std::mem::replace(&mut self.point_put, true) {
            return;
        }
        let Some(l) = self.life.as_ref() else { return };
        let to = replica::arrival::point_value(l.at.1);
        let tree = self.replica.tree();
        let Some(root) = tree.node(tree.root()) else {
            return;
        };
        let field = replica::arrival::F_POINT;
        if root.fields().get(&field) == Some(&to) {
            return;
        }
        let world = root.id();
        let set = Effect {
            envelope: Clock::own(world, now),
            body: Body::Changes(recs_of(vec![Change::Set {
                node: world,
                field,
                to,
                by: None,
            }])),
            events: None,
            rest: Rest::new(),
        };
        self.write_own(vec![set], "where the host puts new Souls");
    }

    /// Step 1 at a start's first tick, in a world its operator had turned ([`Config::turn`], #10197): the word on its root
    /// that its tiles are in blocks from here on ([`replica::tree::F_IN_BLOCKS`]), or in one piece again.
    fn put_blocks(&mut self, now: Micros) {
        let Some(turn) = self.turn.take() else { return };
        if turn.written {
            self.turned = Some((turn, 0, None));
            return;
        }
        let world = self.replica.tree();
        let Some(world) = world.node(world.root()).map(|n| n.id()) else {
            return;
        };
        let set = Effect {
            envelope: Clock::own(world, now),
            body: Body::Changes(recs_of(vec![Change::Set {
                node: world,
                field: replica::tree::F_IN_BLOCKS,
                to: match turn.blocks {
                    true => replica::tree::mark(),
                    false => replica::tree::unmark(),
                },
                by: None,
            }])),
            events: None,
            rest: Rest::new(),
        };
        if let Err(why) = self.try_own(vec![set]) {
            let _ = turn.told.send(Turned::Refused(why.to_string()));
            return;
        }
        let _ = (turn.point)("written");
        let _ = turn.told.send(Turned::Written(self.records));
        self.turned = Some((turn, self.records, None));
    }

    /// After [`Clock::put_blocks`]: a checkpoint in the new form is due as soon as its record is on the disk, and is told
    /// when it is there too.
    fn turned(&mut self, durable: u64) {
        let (Some((turn, record, before)), Some(c)) = (&mut self.turned, &mut self.checkpoints)
        else {
            return;
        };
        if durable <= *record {
            return;
        }
        match before {
            None => {
                let _ = (turn.point)("logged");
                *before = Some(c.stats().taken);
                c.soon();
            }
            Some(n) if c.stats().written > *n => {
                let _ = turn.told.send(Turned::OnDisk);
                self.turned = None;
            }
            Some(_) => {}
        }
    }

    /// Step 1 for the world node's sky (E6, #3369): a first start's settings and first light, date and weather at
    /// world time `now`; then each of its timers due before the next tick's start, fired at its due time against what
    /// the node announces then, in K9's order. Nothing runs between changes, so a world that catches up 48 hours
    /// writes what one stepped writes.
    fn fire_sky(&mut self, now: Micros) {
        let Some(h) = self.sky.as_mut() else { return };
        if std::mem::take(&mut h.first) {
            let world = h.daylight.world;
            let sets = h
                .daylight
                .cfg
                .fields()
                .into_iter()
                .map(|(field, to)| Change::Set {
                    node: world,
                    field,
                    to,
                    by: None,
                })
                .collect();
            let started = h.daylight.start(now);
            let settings = Effect {
                envelope: Clock::own(world, now),
                body: Body::Changes(recs_of(sets)),
                events: None,
                rest: Rest::new(),
            };
            self.write_own(vec![settings], "the sky's settings");
            match started {
                Ok(writes) => {
                    for w in writes {
                        self.put_sky(now, w);
                    }
                }
                Err(r) => eprintln!("worldd: the sky did not start: {r}"),
            }
        }
        let before = now + self.tick_us;
        loop {
            let Some(h) = self.sky.as_mut() else { return };
            let Some(t) = h.due.fire(before) else { return };
            let tree = self.replica.tree();
            let announced = tree.node(tree.root()).and_then(|n| Sky::read(n.fields()));
            let Some(announced) = announced else {
                eprintln!(
                    "worldd: the world node announces no sky; {} not fired",
                    t.name.as_str()
                );
                continue;
            };
            match h.daylight.fire(&t.name, t.due, &announced) {
                // One due between this tick and the next is written now, at this tick's time: what the tick writes after
                // it is never earlier (#10251).
                Ok(w) => {
                    self.put_sky(t.due.min(now), w);
                    self.tell_addon();
                }
                Err(r) => eprintln!("worldd: the sky's {} did not fire: {r}", t.name.as_str()),
            }
        }
    }

    /// Step 1 for loose things (F10b, #3476): each end due before the next tick's start, written at its due time, or at
    /// this tick's when that is earlier (#10251: what the tick writes after it is never earlier).
    fn fire_loose(&mut self, now: Micros) {
        let before = now + self.tick_us;
        while let Some(mut e) = self.loose.next(self.replica.tree(), before) {
            e.envelope.at = e.envelope.at.min(now);
            self.write_own(vec![e], "a loose thing's end");
        }
    }

    /// E14b: the links [`acts::Acts::untie`] ends, one world entry at each link's node, in this tick.
    fn untie(&mut self, now: Micros) {
        let acts::Untied {
            links: ends,
            leaves,
            why,
            written,
        } = self
            .forms
            .untie(self.replica.tree(), self.bodies.as_ref(), now);
        if ends.is_empty() {
            return;
        }
        let tree = self.replica.tree();
        // #6608: a thing whose last holder has gone is left as its own leave leaves it (a played thing falls silent):
        // its fields set in the same tick, once none of the tie's links is left at it after these.
        let gone: BTreeSet<Id> = ends.iter().map(|(_, l)| *l).collect();
        let left: Vec<Effect> = leaves
            .into_iter()
            .filter(|q| {
                !tree.links_at(q.node).iter().any(|e| {
                    !gone.contains(&e.link) && q.links.iter().any(|t| t == tree.ty(e).as_str())
                })
            })
            .filter_map(|q| {
                // In the thing's own audience, as its own leave writes it (a set in another is refused).
                let audience = tree.handle(q.node).and_then(|h| tree.node(h))?.audience();
                Some((q, audience))
            })
            .map(|(q, audience)| Effect {
                envelope: Envelope {
                    sequence: 0,
                    at: now,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience,
                    node: q.node,
                },
                body: Body::Changes(
                    q.sets
                        .into_iter()
                        .map(|(field, to)| ChangeRec {
                            change: Change::Set {
                                node: q.node,
                                field,
                                to,
                                by: None,
                            },
                            rest: Rest::new(),
                        })
                        .collect(),
                ),
                events: None,
                rest: Rest::new(),
            })
            .collect();
        // #7943: a near role's member gone beyond its reach is told why, at the thing
        // (#9221: or why a link held only about the thing ended)
        let told = |node: Id, why: &str, at: u64| {
            vec![replica::effects::Event {
                name: Name::new(sim::activity::ENDED).expect("a name"),
                fields: BTreeMap::from([
                    (1, node.to_value()),
                    (2, Value::Text(Name::new(why).expect("a name"))),
                ]),
                changes: vec![at],
                rest: Rest::new(),
            }]
        };
        let plain = |(node, link): &(Id, Id)| {
            let mut e = taken_down(tree, *node, *link, now)?;
            e.events = why.get(link).map(|w| told(*node, w, 0));
            Some(e)
        };
        let mut unlinks: Vec<Effect> = ends.iter().filter_map(plain).collect();
        self.forms.record_membership(tree, &mut unlinks);
        if written.is_empty() {
            self.write_own(unlinks, "links left with their place");
        } else {
            // #8297: a thing whose own leave passes a link on or takes back what it gave is left as that leave leaves
            // it, the other links only taken down. Refused, every link is still taken down: none stays with one gone.
            let taken = acts::unlinked(&written);
            let mut effects = written;
            for e in &mut effects {
                let Body::Changes(c) = &e.body else { continue };
                let far = c.iter().enumerate().find_map(|(i, r)| match r.change {
                    Change::Unlink { link } => Some((i, *why.get(&link)?)),
                    _ => None,
                });
                if let Some((i, w)) = far {
                    e.events = Some(told(e.envelope.node, w, i as u64));
                }
            }
            effects.extend(
                ends.iter()
                    .filter(|(_, l)| !taken.contains(l))
                    .filter_map(plain),
            );
            self.forms.record_membership(tree, &mut effects);
            if let Err(r) = self.try_own(effects) {
                eprintln!(
                    "worldd: leave-unwritten: things left by another act keep what they gave, their links only taken down: {r}"
                );
                self.write_own(unlinks, "links left with their place");
            }
        }
        // Their own part, after the unlinks: a set refused never keeps a link alive.
        if !left.is_empty() {
            self.write_own(left, "things left as their own leave leaves them");
        }
    }

    /// After step 4 (F10b, #3476): each thing the tick's acts made loose gets its end, each made kept loses it.
    fn set_loose(&mut self, now: Micros) {
        if self.loose.idle() {
            return;
        }
        let mut nodes = Ends::touched(&self.effects);
        nodes.extend(self.unlinked.drain(..));
        let timers = self.loose.after(self.replica.tree(), nodes, now);
        if !timers.is_empty() {
            self.write_own(timers, "loose things' timers");
        }
    }

    /// After the tick's acts: the refill of each stock that is low and has none on its way ([`crate::refill`]).
    fn set_refills(&mut self, now: Micros) {
        let timers = (self.forms).refills(self.replica.tree(), &self.effects, now);
        self.set_timers(timers, "a stock's refill");
    }

    /// After the tick's acts: what the things that begin something by themselves begin ([`crate::reacts`]).
    fn set_reactions(&mut self, now: Micros) {
        let (tree, bodies) = (self.replica.tree(), self.bodies.as_ref());
        let timers = (self.forms).reactions(tree, bodies, &self.effects, now);
        self.set_timers(timers, "a reaction");
    }

    /// Writes `timers`, the world's own for `what`, and has the forms fire them.
    fn set_timers(&mut self, timers: Vec<Effect>, what: &str) {
        if timers.is_empty() {
            return;
        }
        if self.try_own(timers.clone()).is_ok() {
            self.forms.effect_timers(&timers);
            return;
        }
        // One the world refuses takes no other's with it.
        for one in timers.chunks(1) {
            match self.try_own(one.to_vec()) {
                Ok(()) => self.forms.effect_timers(one),
                Err(r) => eprintln!("worldd: {what} was not set: {r}"),
            }
        }
    }

    /// After the tick's acts: where each thing the world itself moves goes on, written when that changes (#10179).
    fn roams(&mut self, now: Micros) {
        let (Some(b), Some(e)) = (self.bodies.as_mut(), self.engine.as_ref()) else {
            return;
        };
        let tree = self.replica.tree();
        let loads = |b: &Bodies| e.carried_loads(tree, &b.runner.controller);
        let entries = e.place_entries();
        let out = self
            .roaming
            .tick(tree, b, &entries, loads, &self.effects, now);
        if !out.is_empty() {
            let mut roaming = std::mem::take(&mut self.roaming);
            roaming.write(out, |effects| self.try_own(effects));
            self.roaming = roaming;
        }
    }

    /// After the tick's acts: the doors that open for whoever walks through, and shut behind the last one (#11383).
    fn passes(&mut self, now: Micros) {
        let Some(b) = self.bodies.as_mut() else {
            return;
        };
        let written = self.forms.passes(self.replica.tree(), b, now);
        // One the world refuses takes no other's with it.
        for one in written {
            self.write_own(vec![one], "a door opened or shut in passing");
        }
    }

    /// Steps 1 to 3 for the bodies (I4b): their due timers, skills and controller, to world time `now`; each move that
    /// ended is answered: a receipt naming its entries when done, else its reason by name. Each utterance a step
    /// started is written with its hearers (B11, #3369): the speaker's entry, as `sim::speech::entry` makes it.
    fn step_bodies(&mut self, now: Micros) {
        let Some(b) = self.bodies.as_mut() else {
            // A world with no bodies still fires its forms' timers (#3991): a form with no steps there sets one (a
            // bell's fade), and one never fired stayed due, so the world never slept and the thing stayed as it was.
            let tick = u64::try_from(self.tick).unwrap_or(0);
            self.forms
                .tick(self.replica.tree(), None, tick, now, |_| false);
            return;
        };
        // The loads being carried, where their last samples have them: walkers keep apart from each (moving-group rule
        // 3), as the walkers' map learns a load's place only when it is set down or seated.
        if let Some(e) = self.engine.as_ref() {
            // An act may have ended a join after the previous place pass, even if the body joined again.
            b.retain_place_walks(|a, body, join| join.is_none_or(|id| e.join_current(a, body, id)));
            let walks = b.place_walks();
            b.runner
                .place_partners(walks.into_iter().filter_map(|(a, body)| {
                    e.place_partner(a, body).map(|partner| (a, body, partner))
                }));
            b.runner
                .carrying(e.carried_loads(self.replica.tree(), &b.runner.controller));
            b.runner.crews(e.crew_bodies(self.replica.tree()));
            // Two walking hand in hand hold each other: a follow with a place beside its leader.
            let beside = e.following().into_iter();
            b.runner.holding_each_other(
                beside.filter_map(|(_, leader, follower, _, w)| w.map(|_| (leader, follower))),
            );
            let mut memberships: BTreeMap<Id, BTreeSet<Id>> = BTreeMap::new();
            let groups = e.activity_groups();
            b.runner
                .holders(actual_holders(self.replica.tree(), &groups));
            for (activity, members) in groups {
                for body in members {
                    memberships.entry(body).or_default().insert(activity);
                }
            }
            b.runner.activity_memberships(memberships);
        } else {
            b.runner.place_partners([]);
            b.runner.holders(BTreeSet::new());
        }
        // #11441: where its open builds work, before anybody lies down in this step.
        if let Some(grounds) =
            (self.engine.as_mut()).and_then(|e| e.grounds_changed(self.replica.tree(), b, now))
        {
            b.work_on(grounds, now);
        }
        for (body, at) in self.silent_from.drain(..) {
            b.took_part(body, at, now);
        }
        let engine = self.engine.as_ref().map(Engine::hand_rules);
        let rules = engine.unwrap_or_else(|| self.forms.forms.rules());
        b.hands_in(self.replica.tree(), rules);
        // #6300: a crew's bodies and the load they carry take each tick of the controller together, or the crew stands.
        let mut ended = match self.engine.as_mut() {
            Some(e) => {
                e.road_ground(self.replica.tree(), &b.town, self.owed.loads());
                let mut joint = e.joint(self.replica.tree(), &b.town.versions);
                // #8513: beside the world, so a walk to a thing ends where the thing is now.
                b.step_jointly_in(self.replica.tree(), now, &mut joint)
            }
            None => b.step_jointly_in(self.replica.tree(), now, &mut sim::controller::Alone),
        };
        self.follow_walks.ended(&ended);
        let orders = std::mem::take(&mut b.orders.log);
        let mut wind = std::mem::take(&mut b.wind_log);
        let sit_waits = std::mem::take(&mut b.sit_waits);
        let stepped = b.stepped();
        let mut deadlines = Vec::new();
        let mut made_way = Vec::new();
        for (id, walk) in &mut self.walks {
            let (planned, blocked) = walk.step(b, now);
            if let Some(p) = planned {
                deadlines.push((*id, p.due, Some(p.expected)));
            }
            // The only way is blocked (0.132 A2-3): the still bodies on it are stepped aside once, by the world, and
            // the walk goes on; a walk that stalls again, or that nothing could be stepped aside for, ends blocked.
            if blocked {
                let aside = if walk.make_way_once() {
                    b.make_way(walk.body())
                } else {
                    Vec::new()
                };
                if !aside.is_empty() {
                    made_way.push((walk.body(), aside));
                } else if b.cancel(*id) == Some(Cut::Stopped) {
                    ended.push((*id, Err(acts::BLOCKED.to_owned())));
                }
            }
        }
        // Where the planner's answers came back late (K18b), for the recorder: a replay takes them at the same tick.
        for (at, taken) in b.late() {
            self.inputs.push(Input::Planned {
                at: u64::try_from(at).unwrap_or(0),
                taken,
            });
        }
        let heard = std::mem::take(&mut b.heard);
        if !orders.is_empty() {
            self.write_orders(orders, "standing orders");
        }
        if !wind.is_empty() {
            skills::wind_down::say(&mut wind, self.replica.tree());
            self.write_own(wind, "the wind-down");
        }
        // #11000: whoever walks sits, kneels or lies no more, before this tick's acts are decided and land.
        let tree = self.replica.tree();
        let stood = self.forms.forms.stood_by_step(tree, &stepped, now);
        if !stood.is_empty() && self.try_own(stood.clone()).is_err() {
            // One the world refuses takes no other's with it.
            for one in stood {
                self.write_own(vec![one], "a posture ended by a step");
            }
        }
        // #8853: a bare sit that began to wait on a body standing still in its way: named once in its receipt, and
        // due a tick after its wait's bound.
        for (id, until, words) in sit_waits {
            if !self.open.contains_key(&id) {
                continue;
            }
            self.words_next = Some(words);
            self.note(id, WAY_WAITS, None, now);
            self.run_started(id, until.saturating_add(50_000), None, now);
        }
        for (speaker, said, at) in heard {
            let e = speech::entry(Clock::own(speaker, at), speaker, &said);
            self.write_own(vec![e], "an utterance");
        }
        for (walker, aside) in made_way {
            let made: Vec<Effect> = aside
                .into_iter()
                .map(|(body, from, to)| made_way_entry(now, walker, body, from, to))
                .collect();
            self.write_own(made, "a still body stepped aside");
        }
        for (id, due, expected) in deadlines {
            self.run_started(id, due, expected, now);
        }
        for (id, how) in ended {
            self.settle(id, how, now);
        }
        self.told_while_carried(now);
        let tick = u64::try_from(self.tick).unwrap_or(0);
        // The places back from the checker (#6520), judged by the forms as the bodies stand now.
        for (key, checked) in std::mem::take(&mut self.made) {
            self.forms.made(key, checked);
        }
        // #4932: a walk that lets something go by does not stall, an act's or one of its own.
        let let_by = self.engine.as_ref().map(Engine::let_by).unwrap_or_default();
        self.forms
            .tick(self.replica.tree(), self.bodies.as_mut(), tick, now, |id| {
                let_by.contains(&id)
            });
        if let Some(b) = self.bodies.as_mut() {
            b.unstuck.ladder.let_by = let_by;
        }
        if let (Some(e), Some(b)) = (self.engine.as_mut(), self.bodies.as_mut()) {
            e.controller_tick = Some(b.runner.tick);
            // #8305: how far the clock has got, for the waits this tick starts on work done off the clock thread.
            e.newest_due = self.newest_due;
            e.lockstep = self.lockstep;
            // #10182: what goes from stop to stop comes to its stops and leaves them, or waits for whoever gets on.
            let (forms, live) = (&self.forms.forms, self.replica.tree());
            e.lines_asked(live, &b.runner.controller, now);
            e.lines_tick(
                live,
                &mut b.slots,
                &b.town,
                (now, self.tick_us),
                &|thing| forms.coming(thing),
                (&|who| self.closed.tells_of(live, who, None), &|body| {
                    self.away.is_gone(acts::soul_of(live, body), now)
                }),
            );
            e.keep_open_departures(|id, body, soul| {
                self.open.get(&id).is_some_and(|o| {
                    o.body == body
                        && !expired(o.expiry, now)
                        && match o.actor {
                            Actor::Soul(id) => id == soul,
                            Actor::Creator(_) => body == soul,
                            Actor::World => false,
                        }
                })
            });
            e.tick(
                self.replica.tree(),
                &mut b.runner.controller,
                &mut b.slots,
                &b.town,
                now,
            );
            // 0.135 G3: members of an activity just started walk to their places; its moves begin once all have, or
            // are left off theirs where nothing more would move them (#7044).
            // A walk to a place no longer pending (its member left) ends here too. A member of any activity with
            // places that is already acting on its own (a harvest's pick sent as the offer was accepted, a tea made
            // while a hug is accepted) is placed where it stands: the place walk, a walk of its own Soul, would end
            // that act (`claim-taken`, intents rule 10). Its moves, if any, begin from there or are left out, as for
            // a seated member.
            let moving = b.runner.running_bodies();
            let place_walks = b.place_walks();
            let (acting, mut todo): (Vec<_>, Vec<_>) = e
                .pending_places(&b.runner.controller, &moving, &place_walks, &mut b.town)
                .into_iter()
                .partition(|t| self.forms.acting(t.1));
            // The members of an activity whose entry gives them their steps walk under their joins (the fifth order),
            // each walk said as its step once it is under way.
            let mut joins = e.member_joins(&todo);
            let regular = todo.len();
            e.step_clears_give_way(|body| {
                self.forms.forms.running(body)
                    || self.forming.iter().any(|(_, act, ..)| act.body == body)
            });
            // #11082: an act that somebody in a build's way is at, and one that goes on until they stop it.
            let forms = &self.forms.forms;
            let tree = self.replica.tree();
            e.those_asked(|body| (forms.running(body), forms.is_down(tree, body)));
            e.member_builds(
                self.replica.tree(),
                &self.engine_acts,
                b,
                now,
                &mut todo,
                &mut joins,
                |a, body| {
                    self.forms.acting(body)
                        || self.moving.iter().any(|(_, m)| m.body == body)
                        || self.forming.iter().any(|(_, act, ..)| act.body == body)
                        || (moving.contains(&body) && !place_walks.contains(&(a, body)))
                },
                &place_walks,
            );
            for body in e.acts_to_end() {
                let tree = self.replica.tree();
                self.forms.leave(tree, Some(&mut *b), body, None, now);
            }
            // #8641: a member's step with its load is a crew's walk too.
            e.tell_laden(b);
            let (mut taken, walked) =
                b.take_places_facing(&todo, &joins, regular, |crew, body, join| {
                    e.leads_held_walk(self.replica.tree(), crew, body, join)
                });
            e.build_places_taken(
                self.replica.tree(),
                b,
                &todo[regular..],
                &joins,
                &mut taken,
                now,
            );
            taken.placed.extend(acting.iter().map(|t| (t.0, t.1)));
            e.placed(self.replica.tree(), &mut b.runner.controller, &taken, now);
            if !joins.is_empty() {
                e.member_steps_said(
                    self.replica.tree(),
                    &mut b.runner.controller,
                    &todo,
                    &walked,
                    &joins,
                    now,
                );
            }
        }
    }

    /// The seat a sit by kind takes as its form starts (#3178), on the clock thread, one sit at a time: the thing of the
    /// selector's kind in its node, whose own sit form (a walk to its nearest free slot, then the sit) a named sit runs,
    /// with the free slot nearest the body ([`Bodies::seat_by_kind`]); a seat another run is on its way to and a thing
    /// private to another are not free. Its form then takes the slot as for a named sit, so a burst of sits fills
    /// every seat. None free is refused `place.none-free`, naming the next step: the nearest free seat of another
    /// kind there, else to wait for a seat to be left; no seat of the kind there at all, `place.none-of-kind`, which
    /// waiting never clears.
    ///
    /// From the open ground (the selector's node is the town's ground) a seat in a place on it (a hall, a room of a
    /// building) is named by that place's id ([`Clock::place_named`]), which the client reads as its title as `look`
    /// names places, and how far it is: the bound seat's, in the words its act's end writes (the second of the pair);
    /// none free, the nearest seat of the kind the Soul may use, in the refusal. Elsewhere, and for a seat right on
    /// the open ground, the words are as before.
    fn seat_by_kind(
        &self,
        selector: &Selector,
        asked: &Intent,
        body: Id,
        now: Micros,
    ) -> Result<((Id, String), Option<String>), Refusal> {
        let Selector::FreeSlot { kind, node, .. } = selector;
        let kind = kind.as_str();
        let (tree, room) = (self.replica.tree(), replica::world_model::show(*node));
        let refused = |name, detail: String| Err(Refusal { name, detail });
        let Some(b) = self.bodies.as_ref() else {
            return refused("bodies-off", "the world has no bodies".into());
        };
        if b.runner.controller.body(body).is_none() {
            return refused("body-unknown", replica::world_model::show(body));
        }
        let soul = match asked.actor {
            Actor::Soul(s) => s,
            _ => body,
        };
        // The seat's own sit form, read as a named sit's: the intent aimed at the thing, with no arguments.
        let probe = std::cell::RefCell::new(Intent {
            parameters: BTreeMap::new(),
            ..asked.clone()
        });
        // #8920: hiding before privacy. A seat not everyone may see is sat on by nobody (#8878, #3915), whoever sees it:
        // never bound, named as the nearest, counted as a seat of the kind there, or told how far it is.
        let seen = |t: Id| !self.closed.hidden_from_all(tree, t);
        let mine = |t: Id| seen(t) && replica::who_may::private_to(tree, t, soul).is_none();
        let fits = |t: Id| {
            probe.borrow_mut().target = Some(Target::Node(t));
            mine(t) && self.forms.fixture_sit(tree, &probe.borrow())
        };
        let taken = |t: Id, s: u64| self.forms.seat_reserved(b, t, s, body, now);
        // From the open ground: the place on it holding seat `t`, `gap` µm² away, and how far, in metres to 0.1 m.
        let outdoors = *node == b.town.ground;
        let place = |t: Id, gap: i128| {
            let named = replica::world_model::show(place_of(tree, t, *node)?);
            let dm = (u128::try_from(gap).unwrap_or(0).isqrt() + 50_000) / 100_000;
            Some(format!("in {named}, {}.{} m away", dm / 10, dm % 10))
        };
        if let Some((t, gap)) = b.seat_by_kind(*node, Some(kind), body, &fits, &taken) {
            let form = asked.verb.as_str().split_once(':').map_or("sit", |f| f.1);
            let words = outdoors
                .then(|| place(t, gap))
                .flatten()
                .map(|p| format!("{kind} {} {p}", replica::world_model::show(t)));
            return Ok(((t, form.to_owned()), words));
        }
        // The next step: the nearest free seat of any kind there, else to wait (only where a seat of the kind is).
        let other = b
            .seat_by_kind(*node, None, body, &fits, &taken)
            .map(|(t, _)| {
                let of = tree
                    .handle(t)
                    .and_then(|h| tree.node(h))
                    .map_or(String::new(), |n| {
                        replica::world_model::plain(n.kind().as_str()).to_owned()
                    });
                format!(
                    "the nearest free place to sit there is {} ({of}): sit on it",
                    replica::world_model::show(t)
                )
            });
        if !b.has_kind(*node, kind, &seen) {
            return refused(
                "place.none-of-kind",
                format!(
                    "no {kind} to sit on in {room}{}",
                    other.map_or(String::new(), |o| format!("; {o}"))
                ),
            );
        }
        // From the open ground, the place holding the nearest seat of the kind the Soul may use (each one held).
        let near = outdoors
            .then(|| b.nearest_of_kind(*node, kind, body, &|t| mine(t)))
            .flatten()
            .and_then(|(t, gap)| place(t, gap))
            .map_or(String::new(), |p| format!(" (the nearest {kind} is {p})"));
        refused(
            sim::commit::bind::NONE_FREE,
            match other {
                Some(o) => {
                    format!("no {kind} free in {room}{near}; {o}, or wait for one to be left")
                }
                None => {
                    format!(
                        "every place to sit in {room} is held, or nobody can stand at it{near}: wait for one to be left"
                    )
                }
            },
        )
    }

    /// A sit list holding a sit by kind (#3178), started rank by rank as its form starts: a run of named ranks with
    /// the caller's arguments, as any act's candidates; a selector's seat bound then ([`Clock::seat_by_kind`]), with
    /// no arguments, its form's own pick taking the chosen thing's free slot. The first that starts is the act, and
    /// only a selector's seat has its place named in the act's end; none, the first rank's refusal.
    #[allow(clippy::too_many_arguments)]
    fn start_ranked(
        &mut self,
        id: Id,
        ranks: &[Rank],
        asked: &Intent,
        body: Id,
        args: &acts::Args,
        intent: sim::forms::Intent,
        tick: u64,
        now: Micros,
    ) -> Result<sim::forms::Asked, Refusal> {
        let none = acts::Args::default();
        let mut first = None;
        let mut at = 0;
        while at < ranks.len() {
            let (candidates, args, place) = match &ranks[at] {
                Rank::Kind(selector) => {
                    at += 1;
                    match self.seat_by_kind(selector, asked, body, now) {
                        Ok((c, place)) => (vec![c], &none, place),
                        Err(r) => {
                            first.get_or_insert(r);
                            continue;
                        }
                    }
                }
                Rank::Offered(form) => {
                    at += 1;
                    match self.start_offered(id, form, asked, body, args, intent, tick, now) {
                        Ok(a) => return Ok(a),
                        Err(r) => {
                            first.get_or_insert(r);
                            continue;
                        }
                    }
                }
                Rank::Named(..) => {
                    let mut run = Vec::new();
                    while let Some(Rank::Named(t, form)) = ranks.get(at) {
                        run.push((*t, form.clone()));
                        at += 1;
                    }
                    (run, args, None)
                }
            };
            match self.forms.start(
                self.replica.tree(),
                self.bodies.as_mut(),
                body,
                &candidates,
                args,
                intent,
                tick,
                now,
            ) {
                Ok(a) => {
                    if let Some(p) = place {
                        self.chosen.insert(id, p);
                    }
                    return Ok(a);
                }
                // A rank's own step is about a thing its Soul did not name: words alone.
                Err(r) => {
                    first.get_or_insert(r.words_only());
                }
            }
        }
        Err(first.unwrap_or_else(|| Refusal {
            name: "no_candidate",
            detail: String::new(),
        }))
    }

    /// A bare act word (#7290): `form` started on what the body holds, where the form needs its thing in the hand
    /// (#12045), else on the nearest thing near that offers it and whose own start admits the
    /// body (its free places, its needs, its reach), trying the nearest [`OFFERED_TRIES`] in order. A thing with places
    /// is near when one is free on the body's own floor. The walk there is the form's own: one blocked on the way ends
    /// the act blocked, and is not handed to the next: only a list of named things goes on ([`Clock::next_listed`]),
    /// as its Soul chose each of them. The act's end names the
    /// thing chosen and how far it was. None admitting it, refused as the nearest refused, naming the nearest
    /// [`OFFERED_NAMED`] that offer it; none offering it, `form-not-offered`.
    #[allow(clippy::too_many_arguments)]
    fn start_offered(
        &mut self,
        id: Id,
        form: &str,
        asked: &Intent,
        body: Id,
        args: &acts::Args,
        intent: sim::forms::Intent,
        tick: u64,
        now: Micros,
    ) -> Result<sim::forms::Asked, Refusal> {
        let refused = |name, detail: String| Err(Refusal { name, detail });
        let Some(b) = self.bodies.as_ref() else {
            return refused("bodies-off", "the world has no bodies".into());
        };
        let tree = self.replica.tree();
        let Some((frame, at)) = b.pose(body) else {
            return refused("body-unknown", replica::world_model::show(body));
        };
        let root = tree.root();
        let from = tree
            .handle(frame)
            .and_then(|h| sim::ground::scene::xform_to(tree, h, root).ok())
            .and_then(|x| x.point(at).ok());
        let soul = self.soul_of(asked.actor, body);
        let c = &b.runner.controller;
        // #8901: a thing kept from the Soul in a closed container is not there for it: never tried, named or counted.
        let may = |t: Id| {
            t != body
                && c.body(t).is_none()
                && (replica::who_may::in_hand(tree, t, body)
                    || replica::who_may::kept_from(tree, t, (soul, body)).is_none())
                && !self.forms.hides_from(tree, t, body)
                && !self.forms.lacks_place(tree, &b.slots, t, form)
        };
        // What offers the form is said first: a world where nothing does refuses it so, wherever the body stands.
        let all = self
            .forms
            .offering(tree, form, (body, from.unwrap_or(Vec3::ZERO)), &may);
        if all.is_empty() {
            return refused("form-not-offered", format!("nothing here offers {form}"));
        }
        if from.is_none() {
            return refused("body-unknown", replica::world_model::show(body));
        }
        // Near: a thing with places has one free on the floor the body stands on (the walk's own floor, as a sit by
        // kind keeps to its room); every place held, or on another floor, it is passed over before any try.
        // A seated or lying body's frame is its seat's thing: its floor is that seat's.
        let floor = b.slots.held_place(body).map_or(frame, |p| p.floor);
        // The thing whose place the body holds stays near: its own form judges a sit asked from it (#7272).
        let held = b.slots.held_by(body);
        let open = |t: Id| match b.slots.place(t) {
            None => true,
            Some(_) if held == Some(t) => true,
            Some(_) => b
                .slots
                .free_unless(c, body, t, &|s| {
                    self.forms.seat_reserved(b, t, s, body, now)
                })
                // #10926: or the place the form names itself is free, one the world gives nobody unasked.
                .or_else(|| {
                    crate::edit_places::named_by(tree, &self.boot, t, form)
                        .filter(|s| !self.forms.seat_reserved(b, t, *s, body, now))
                })
                .and_then(|s| b.slots.place_in(t, s))
                .is_some_and(|p| p.floor == floor),
        };
        let near: Vec<_> = all.iter().filter(|(_, t, _)| open(*t)).cloned().collect();
        let away = |gap: i128| {
            if gap == acts::IN_HAND {
                return "in your hand".to_owned();
            }
            let dm = (u128::try_from(gap).unwrap_or(0).isqrt() + 50_000) / 100_000;
            format!("{}.{} m away", dm / 10, dm % 10)
        };
        let named = |few: &[(i128, Id, String)]| {
            few.iter()
                .map(|(gap, t, kind)| {
                    format!("{kind} {} ({})", replica::world_model::show(*t), away(*gap))
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        if near.is_empty() {
            let few = &all[..all.len().min(OFFERED_NAMED)];
            return refused(
                "form-none-near",
                format!(
                    "nothing free on this floor offers {form}; the nearest that do: {}",
                    named(few)
                ),
            );
        }
        let mut first: Option<Refusal> = None;
        for (gap, t, kind) in near.iter().take(OFFERED_TRIES) {
            match self.forms.start(
                self.replica.tree(),
                self.bodies.as_mut(),
                body,
                &[(*t, form.to_owned())],
                args,
                intent,
                tick,
                now,
            ) {
                Ok(a) => {
                    self.chosen.insert(
                        id,
                        format!("{kind} {} {}", replica::world_model::show(*t), away(*gap)),
                    );
                    return Ok(a);
                }
                Err(r) => {
                    first.get_or_insert(r.words_only());
                }
            }
        }
        let r = first.expect("at least one tried");
        let few = &near[..near.len().min(OFFERED_NAMED)];
        Err(Refusal {
            name: r.name,
            detail: format!(
                "{}{}the nearest that offer {form}: {}",
                r.detail,
                if r.detail.is_empty() { "" } else { "; " },
                named(few)
            ),
        })
    }

    /// An act on named things (#8276): the first of its alternatives still to try that can start, best first, each
    /// checked now. None can: the first's refusal, with every other's once a walk of the list was blocked.
    fn start_listed(
        &mut self,
        id: Id,
        act: Act,
        args: acts::Args,
        intent: sim::forms::Intent,
        tick: u64,
        now: Micros,
    ) -> Result<sim::forms::Asked, Told> {
        let mut l = self.listed.remove(&id).map(|(.., l)| l).unwrap_or_default();
        let walked = !l.failed.is_empty();
        // Gone since, or given a later act of its own, the body tries no more of the list: it ends as it would have.
        if walked && (self.later_act(id, act.body, l.blocked) || !self.body_here(act.body)) {
            l.next = act.candidates.len();
        }
        let mut first = None;
        while let Some(c) = act.candidates.get(l.next) {
            l.next += 1;
            match self.forms.start(
                self.replica.tree(),
                self.bodies.as_mut(),
                act.body,
                &[(c.this, c.form.clone())],
                &args,
                intent,
                tick,
                now,
            ) {
                Ok(a) => {
                    if act.candidates.len() > 1 {
                        self.listed.insert(id, (act, intent, args, l));
                    }
                    return Ok(a);
                }
                Err(r) => {
                    first.get_or_insert_with(|| r.clone());
                    l.failed.push((c.clone(), r.words_only()));
                }
            }
        }
        // The first's own step goes with its words (#9480); the whole list's refusal has none.
        let whole = || l.refusal().map(Told::from);
        Err(if walked { whole() } else { first }.unwrap_or_else(|| {
            Told::from(Refusal {
                name: "no_candidate",
                detail: String::new(),
            })
        }))
    }

    /// The walk to the alternative a list had started ended blocked, `why` saying by what, before anything of it was
    /// done (#8276): the next is started at the coming tick, as a new act's is ([`Clock::start_listed`]), within the
    /// same intent's expiry, unless the body has a later act of its own ([`Clock::later_act`]) by then, or is gone. `false` when the act ends here instead:
    /// not such a list, or not such an end; with none left, its refusal is the whole list's.
    fn next_listed(&mut self, id: Id, why: &mut Option<String>, how: &mut String) -> bool {
        let Some((act, intent, args, mut l)) = self.listed.remove(&id) else {
            return false;
        };
        if !self.forms.stopped_short(id) {
            return false;
        }
        let Some(at) = l.next.checked_sub(1).and_then(|n| act.candidates.get(n)) else {
            return false;
        };
        l.failed.push((
            at.clone(),
            Refusal {
                name: acts::BLOCKED,
                detail: why.clone().unwrap_or_default(),
            },
        ));
        l.blocked = self.tick;
        if l.next < act.candidates.len() && !self.later_act(id, act.body, l.blocked) {
            self.forming.push((id, act.clone(), intent, args.clone()));
            self.listed.insert(id, (act, intent, args, l));
            return true;
        }
        if let Some(r) = l.refusal() {
            *how = r.name.to_owned();
            *why = Some(r.detail);
        }
        false
    }

    /// Whether `body` was given another intent, by any door (a walk, a sit, a form, a standing order, an engine act
    /// answered at once, even words), after intent `id` and in tick `since` or later, or holds a form run: a list of
    /// `id` then tries no more (#8276). One taken earlier, while the list's run went on, did not end that run: it goes
    /// beside it, unless it is still open (a walk or sit at its checker, a sit, lie or rise waiting for its reach, a
    /// lift waiting for its way). So a list never takes the legs from a later act, and at worst ends where it ended
    /// before #8276.
    fn later_act(&self, id: Id, body: Id, since: i64) -> bool {
        let this_tick = self
            .inputs
            .iter()
            .any(|i| matches!(i, Input::Intent { id: k, soul, .. } if *soul == body && *k > id));
        this_tick
            || self
                .taken
                .get(&body)
                .is_some_and(|(k, at)| *k > id && *at >= since)
            || self.open.iter().any(|(k, o)| *k > id && o.body == body)
            || self.forms.forms.running(body)
    }

    /// Whether `body` is still among the bodies (a Soul that left has none).
    fn body_here(&self, body: Id) -> bool {
        self.bodies
            .as_ref()
            .is_some_and(|b| b.runner.controller.body(body).is_some())
    }

    /// Hands the form acts taken since the last tick to the form runner (C2): each starts its run, joins the one
    /// going for its intent, gets its first receipt again, or is refused by name.
    fn start_forms(&mut self, now: Micros) {
        let tick = u64::try_from(self.tick).unwrap_or(0);
        // One snapshot of the bodies for all of this tick's starts: none of them moves a body (S10).
        self.forms.hold_sight();
        for (id, act, intent, args) in std::mem::take(&mut self.forming) {
            let by_kind = self.by_kind.remove(&id);
            let Some(o) = self.open.get(&id) else {
                continue;
            };
            let (actor, sequence, body) = (o.actor, o.sequence, o.body);
            if expired(o.expiry, now) {
                self.end(id, |c| c.refusal(actor, sequence, "intent.expired"));
                continue;
            }
            let again = self.listed.contains_key(&id);
            let r = match by_kind {
                Some((ranks, asked)) => self
                    .start_ranked(id, &ranks, &asked, act.body, &args, intent, tick, now)
                    .map_err(Told::from),
                None => self.start_listed(id, act, args, intent, tick, now),
            };
            // #11276: a vehicle's own steer is the engine's to drive and to answer, with the steers of this tick below.
            if let Some((vehicle, params, nowhere)) = self.forms.steers(id) {
                if let Some((e, said)) = self.engine.as_mut().zip(nowhere) {
                    // #11936: gathered only for one who sits in it while it stands: anybody else is refused all the same.
                    let sits = self.bodies.as_ref().is_some_and(|b| {
                        let seated = b.slots.seated();
                        (seated.iter()).any(|&(who, thing, _)| who == body && thing == vehicle)
                    });
                    let asks = match sits && e.drive_stands(vehicle) {
                        true => (self.forms).drive_places(self.replica.tree(), body, vehicle, now),
                        false => Vec::new(),
                    };
                    e.steers_nowhere(id, engine::driven::Where::new(said, asks));
                }
                self.engine_acts.push(engine::Act {
                    id,
                    soul: match actor {
                        Actor::Soul(s) => s,
                        _ => body,
                    },
                    body,
                    verb: engine::Verb::Steer,
                    target: Some(vehicle),
                    params,
                });
                continue;
            }
            match r {
                Ok(sim::forms::Asked::Applied(_)) => {
                    self.form_ended(id, "done".into(), None, None, Default::default(), now)
                }
                Ok(sim::forms::Asked::Started(run)) => self.form_started(id, run, now),
                Ok(_) => {}
                // A list whose last alternatives cannot start ends as the run before them would have (#8276).
                Err(r) if again => {
                    let r = r.words_only();
                    self.form_ended(
                        id,
                        r.name.to_owned(),
                        Some(r.detail),
                        None,
                        Default::default(),
                        now,
                    )
                }
                Err(r) => self.end(id, |c| c.told(actor, sequence, body, &r)),
            }
        }
        self.forms.release_sight();
        // Lifts whose ways came back run again first, in the order they were asked (0.135 R2); a lift whose deadline
        // passed waits no longer, and its way is dropped, as is the way of a lift ended any other way since.
        let mut acts = Vec::new();
        if let Some(e) = self.engine.as_mut() {
            for (ask, way) in std::mem::take(&mut self.ways_back) {
                // #7793: a take-apart crew's own way, no lift's.
                if ask.back_to.is_some() {
                    e.lay_way_back(&ask, way);
                    continue;
                }
                if !self.open.contains_key(&ask.intent) {
                    e.way_late(ask.intent);
                    continue;
                }
                acts.extend(e.way_back(ask, way));
            }
            // #4932: and the steers whose ways came back; the world's own go to the engine's tick.
            for (ask, found) in std::mem::take(&mut self.drives_back) {
                if let Some(id) = ask.intent.filter(|id| !self.open.contains_key(id)) {
                    e.way_late(id);
                    continue;
                }
                acts.extend(e.drive_back(ask, found));
            }
            // #5067: acts held while a carry's lift or set-down ran, whose track has ended: run again, answered now.
            acts.extend(e.reruns());
            self.engine_done.extend(e.answered());
            // #9223: what the forms have put into a hand this tick is there for the holds and the acts below.
            e.forms_wrote(&self.forms.forms.out);
            // #9110: the members whose walks ended take their holds, once a crew.
            if let Some(b) = self.bodies.as_ref() {
                e.walk_ends_hold(self.replica.tree(), &b.runner.controller, &b.town, now);
            }
        }
        // The way thread ended: every lift still waiting for a way is refused by name, and none waits again.
        if std::mem::take(&mut self.ways_gone) {
            if let Some(e) = self.engine.as_mut() {
                e.lay_ways_gone();
                e.routes_off();
                e.drives_off();
            }
            let waiting = self
                .engine
                .as_ref()
                .map(Engine::waiting_ids)
                .unwrap_or_default();
            for id in waiting {
                let steer = self.engine.as_ref().is_some_and(|e| e.steer_waits(id));
                let why = if steer {
                    "way-search-off"
                } else {
                    "carry-way-off"
                };
                if let Some(e) = self.engine.as_mut() {
                    e.way_late(id);
                }
                if let Some(o) = self.open.get(&id) {
                    let (actor, sequence) = (o.actor, o.sequence);
                    self.end(id, |c| c.refusal(actor, sequence, why));
                }
            }
        }
        // #10932: what the steps offered in this tick is each giver's own give, in the order the steps were done, asked
        // of the same rules as one its client sends. Its entries are its act's: written, or refused, with them.
        for o in self.forms.forms.take_offered() {
            let Some(e) = self.engine.as_ref() else {
                break;
            };
            let live = self.replica.tree();
            let written = e.as_written(live);
            let tree = written.as_ref().unwrap_or(live);
            let Some(a) = e.give_of_step(tree, &o, now) else {
                continue;
            };
            let made = match self.hidden_acted(tree, &a, false) {
                Some(gone) => Err(acts::gone_words(gone)),
                None => match (self.engine.as_mut(), self.bodies.as_mut()) {
                    (Some(e), Some(b)) => e
                        .act_told(
                            self.replica.tree(),
                            &mut b.runner.controller,
                            &mut b.slots,
                            &b.town,
                            &a,
                            now,
                        )
                        .map(|()| e.give_made(o))
                        .map_err(|t| t.refusal.to_string()),
                    _ => continue,
                },
            };
            if let Err(why) = made {
                eprintln!("worldd: a step's offer was not made: {why}");
            }
        }
        acts.append(&mut self.engine_acts);
        for a in acts {
            let Some(o) = self.open.get_mut(&a.id) else {
                continue;
            };
            let (actor, sequence) = (o.actor, o.sequence);
            // Earlier acts in the same tick may have replaced the join. Never
            // let an old leave release a new member. From here on the engine
            // owns the usual safe checkpoint and any parked answer.
            if let Some(join) = o.private_leave.take()
                && (self.engine.as_ref().and_then(|e| e.leave_join(&a)) != Some(*join)
                    || self
                        .life
                        .as_ref()
                        .is_some_and(|l| l.life.body_of(a.soul) != Some(a.body)))
            {
                self.end(a.id, |c| c.refusal(actor, sequence, "act.not-written"));
                continue;
            }
            // #8921: the hiding rule asked again as the act runs: a held act run again, or a lift whose way came back,
            // may name a thing shut away since its intake. It ends as not there, as at intake; nothing it names has
            // moved, and the way it waited for is dropped.
            let written = self
                .engine
                .as_ref()
                .and_then(|e| e.as_written(self.replica.tree()));
            let tree = written.as_ref().unwrap_or(self.replica.tree());
            if let Some(gone) = self.hidden_acted(tree, &a, false) {
                if let Some(e) = self.engine.as_mut() {
                    e.way_late(a.id);
                }
                let r = Refusal {
                    name: "thing-missing",
                    detail: acts::gone_words(gone),
                };
                self.end(a.id, |c| c.refused(actor, sequence, &r));
                continue;
            }
            if let Some(t) = self.gift_ruled_out(tree, &a, now) {
                self.end(a.id, |c| c.told(actor, sequence, a.body, &t));
                continue;
            }
            let r = match (self.engine.as_mut(), self.bodies.as_mut()) {
                (Some(e), Some(b)) => {
                    e.controller_tick = Some(b.runner.tick);
                    // #4932: whoever is on the way into what is steered, for its driver to wait for.
                    if let (engine::Verb::Steer, Some(t)) = (a.verb, a.target) {
                        e.steer_leaves(t, self.forms.forms.comers(t).collect());
                    }
                    match e.site_free(self.replica.tree(), b, &a, now) {
                        Err(taken) => Err(taken),
                        Ok(()) => e.act_told(
                            self.replica.tree(),
                            &mut b.runner.controller,
                            &mut b.slots,
                            &b.town,
                            &a,
                            now,
                        ),
                    }
                }
                _ => Err(Told::from(Refusal {
                    name: "engine-acts-off",
                    detail: "the world has no rules or no bodies for them".into(),
                })),
            };
            // A fit can outlast the ordinary act deadline. Allow the final sample, checker
            // dispatch and commit ticks. run_started still caps this at the caller's expiry.
            if r.is_ok()
                && let Some((end, until)) = self.engine.as_mut().and_then(|e| e.put_started(&a))
            {
                let due = until.saturating_add(self.tick_us.saturating_mul(3));
                self.run_started(a.id, due, Some(end), now);
            }
            let waits = self.engine.as_ref().is_some_and(|e| e.waits(a.id));
            // #9568: a set-down's asker hears that the world has begun on it: its landing is being judged, or its load
            // is on its way down. Its deadline stays, nothing is logged, and its own answer follows, done or refused.
            if r.is_ok()
                && self.engine.as_ref().is_some_and(|e| e.set_down_begun(a.id))
                && let Some(o) = self.open.get_mut(&a.id)
                && let Some(due) = o.untold.take()
            {
                let left = due.saturating_sub(now);
                self.progress
                    .push((a.id, o.waiters.clone(), actor, sequence, left, None));
            }
            match r {
                // A take or a seating is answered at its commit through the walkers' maps (0.135 A2); a lift that
                // names where its front goes when its way comes back (0.135 R2).
                Ok(()) if a.verb.deferred() || waits => {}
                Ok(()) => self.engine_done.push(a.id),
                // #9186: a put whose search goes on is asked again at the next tick, and answered when it ends.
                Err(t) if t.refusal.name == crate::assembly::SEARCHING => {
                    if let Some(e) = self.engine.as_mut() {
                        e.ask_again(a);
                    }
                }
                // #8833: with the place to stand its refusal names, when it names one.
                Err(mut t) => {
                    // #11936: and the act a steer that named no place is told to send.
                    if let Some(next) = self.engine.as_mut().and_then(|e| e.where_next(a.id)) {
                        t.next = Some(next);
                    }
                    self.end(a.id, |c| c.told(actor, sequence, a.body, &t));
                }
            }
        }
        // A kept leave outlasts the action deadline (#9559: any crew's, not only a joined build's). Report the wait
        // without moving that deadline or renewing the original intent: its one end is its receipt or a refusal.
        if let Some(e) = self.engine.as_mut() {
            let interval = self.deadline.min(10_000_000);
            for id in e.departure_notices(now, interval) {
                let Some(o) = self.open.get(&id) else {
                    continue;
                };
                if !o.waiters.is_empty()
                    && !expired(o.expiry, now)
                    && !self.progress.iter().any(|p| p.0 == id)
                {
                    self.progress.push((
                        id,
                        o.waiters.clone(),
                        o.actor,
                        o.sequence,
                        LEAVE_SAID_FOR.min(o.expiry.saturating_sub(now)),
                        None,
                    ));
                }
            }
        }
        // The ways the lifts asked for go to the way thread, each outstanding until it comes back, so lockstep waits
        // for it before the next tick as for every check.
        let asked = self
            .engine
            .as_mut()
            .map(Engine::ways_asked)
            .unwrap_or_default();
        for ask in asked {
            let id = ask.intent;
            let crews = ask.back_to.is_some();
            if self
                .ways
                .as_ref()
                .is_some_and(|tx| tx.send(engine::Search::Lift(Box::new(ask))).is_ok())
            {
                self.outstanding += 1;
                self.ways_out += 1;
                continue;
            }
            if let Some(e) = self.engine.as_mut() {
                if crews {
                    e.lay_ways_gone();
                    continue;
                }
                e.way_late(id);
            }
            if let Some(o) = self.open.get(&id) {
                let (actor, sequence) = (o.actor, o.sequence);
                self.end(id, |c| c.refusal(actor, sequence, "carry-way-off"));
            }
        }
        self.send_drives();
        // #6034: the crews' ways go the same way. With no thread to search them the crews go as before.
        let asked = self
            .engine
            .as_mut()
            .map(Engine::routes_asked)
            .unwrap_or_default();
        for ask in asked {
            if self
                .ways
                .as_ref()
                .is_some_and(|tx| tx.send(engine::Search::Crew(Box::new(ask))).is_ok())
            {
                self.outstanding += 1;
                self.ways_out += 1;
            } else if let Some(e) = self.engine.as_mut() {
                e.routes_off();
            }
        }
    }

    /// #4932: the driven things' ways go to the way thread like the lifts'.
    fn send_drives(&mut self) {
        let asked = self
            .engine
            .as_mut()
            .map(Engine::drives_asked)
            .unwrap_or_default();
        for ask in asked {
            let intent = ask.intent;
            if self
                .ways
                .as_ref()
                .is_some_and(|tx| tx.send(engine::Search::Drive(Box::new(ask))).is_ok())
            {
                self.outstanding += 1;
                self.ways_out += 1;
                continue;
            }
            if let Some(e) = self.engine.as_mut() {
                e.drives_off();
                if let Some(id) = intent {
                    e.way_late(id);
                }
            }
            if let Some((id, o)) = intent.and_then(|id| Some((id, self.open.get(&id)?))) {
                let (actor, sequence) = (o.actor, o.sequence);
                self.end(id, |c| c.refusal(actor, sequence, "way-search-off"));
            }
        }
    }

    /// Numbers and applies what the forms wrote (F2's log hook: each entry handed back as logged), then answers the
    /// intents whose runs ended. One part for the tick; when the world refuses it, each intent's entries go in a part
    /// of their own, and an act whose entries are refused is refused by that name, its run left and nothing of it
    /// written but the end of a run that started in an earlier part, which names the refusal ([`refused_ends`]).
    fn write_forms(&mut self, now: Micros) {
        let held = std::mem::take(&mut self.forms.forms.map_effects);
        let mut effects = self.forms.out();
        let mut assembled = (Vec::new(), Vec::new());
        if let Some(e) = self.engine.as_mut() {
            effects.extend(e.out());
            assembled = e.assembled();
        }
        let counted = self.recounted(&mut effects, now);
        // #5730: a run's entries keep the time their step was due (#3991: a timer's at its own due time, even after a
        // late wake), but that can be before what this tick already wrote (a place's hand-off of the body at `now`,
        // then the form's link stamped a tick earlier). There the effect happens at its commit, as a delayed part's
        // does (`crews_parts`): never before an entry the log already holds, so its world time never runs backward.
        // ([`Clock::commit_forms`]: so is each part of its own when the acts are written one by one, and a refused
        // one's end.)
        if !effects.is_empty() && self.commit_free(counted).is_err() {
            // Whose intent an effect belongs to, or, #4932, the thing on its way whose own the world writes it for: what is
            // written of one such thing stands or falls by itself.
            type Of = (Option<Id>, Option<Id>);
            let whose = (self.engine.as_ref()).map(|e| e.each_on_its_way(&effects));
            let whose = whose.unwrap_or_else(|| vec![None; effects.len()]);
            let mut groups: Vec<(Of, Vec<Effect>)> = Vec::new();
            for (e, thing) in effects.into_iter().zip(whose) {
                let of = match e.envelope.cause {
                    Cause::Intent(id) => (Some(id), None),
                    _ => (None, thing),
                };
                match groups.iter_mut().find(|(g, _)| *g == of) {
                    Some((_, g)) => g.push(e),
                    None => groups.push((of, vec![e])),
                }
            }
            for ((of, _), group) in groups {
                // #10484: a count is worked out without what a refused act before this one would have made of it.
                let counted = (self.forms.forms).recount(self.replica.tree(), &group);
                let Err(r) = (counted.map_err(|(_, r)| r)).and_then(|c| self.commit_free(c)) else {
                    continue;
                };
                // #8867: a give refused here keeps its offer.
                if let (Some(id), Some(e)) = (of, self.engine.as_mut()) {
                    e.give_unwritten(id);
                }
                self.group_refused(of, group, &r, false, now);
            }
        }
        self.forms.forms.counts_written();
        if let Some(e) = self.engine.as_mut() {
            e.gives_written(|b| self.forms.acting(b));
        }
        // #11331: what acts begun before the start still reserve, each in a part of its own as below.
        for e in self.forms.freed(self.replica.tree(), now) {
            if let Err(r) = self.commit_forms(vec![e]) {
                eprintln!("worldd: a reservation from before the start was not freed: {r}");
            }
        }
        // #5374: the start's bay waits, each in a part of its own: a refusal takes nothing else with it.
        let waits = self
            .engine
            .as_mut()
            .map(Engine::start_waits)
            .unwrap_or_default();
        for w in waits {
            let w = crate::assembly::waits_at_commit(&self.replica, &self.structure, vec![w]);
            if !w.is_empty()
                && let Err(r) = self.commit_forms(w)
            {
                eprintln!("worldd: a bay's waits were not written: {r}");
            }
        }
        for id in std::mem::take(&mut self.engine_done) {
            let Some(o) = self.open.get(&id) else {
                continue;
            };
            let (actor, sequence) = (o.actor, o.sequence);
            let entries = self.receipts.entries(id).to_vec();
            let not_in_it = || {
                let (Some(left), Some(e)) = (asks_to_leave(o), self.engine.as_ref()) else {
                    return false;
                };
                let tree = self.replica.tree();
                !e.still_in(tree, left, (o.body, self.soul_of(actor, o.body)))
            };
            if entries.is_empty() && not_in_it() {
                let why = Refusal {
                    name: "not-a-member",
                    detail: NOT_IN_IT.to_owned(),
                };
                self.end(id, |c| c.refused(actor, sequence, &why));
            } else if entries.is_empty() {
                self.end(id, |c| c.refusal(actor, sequence, "act.not-written"));
            } else {
                self.end(id, |_| Answer::Receipt {
                    actor,
                    sequence,
                    intent: id,
                    entries,
                    names: BTreeMap::new(),
                });
            }
        }
        // The run's start/reservation must be published before its transfer is prepared. In the line of the walkers' maps
        // (#10418) a form's entries go before a crew's part of the same tick, as they are written.
        self.hold_solids(held, now);
        self.parts_out(assembled, now);
        for (id, mut how, mut why) in self.forms.ended(self.replica.tree(), now) {
            self.role_parts.2.ended(id, how == "done", now);
            if self.next_listed(id, &mut why, &mut how) {
                continue;
            }
            // #8833: no step of a form names its place as a fact yet (a hand move out of reach, a swing: the
            // follow-up's); the answer is ready for the one that does.
            let stated = self.forms.stated(id);
            self.form_ended(id, how, why, None, stated, now);
        }
        // An act that waited on its body's posture step gets its run's deadline and progress answer as it starts.
        for (id, run) in self.forms.started_late() {
            self.form_started(id, run, now);
        }
        // A leave whose every exit spot is taken is taken at once, never refused (#7472, #7973): its role let go, its
        // receipt names why its step out waits, with the words of what is in the way and what follows, and its act is
        // due a tick after that wait's bound (`sim::forms::WAY_OUT_WAIT`), or by its step out once a spot clears.
        for (id, run, why, words) in self.forms.waits(self.replica.tree()) {
            if !self.open.contains_key(&id) {
                continue;
            }
            self.words_next = Some(words);
            let event = match why {
                sim::forms::WAY_WAITS | sim::forms::CABIN_WAITS => WAY_WAITS,
                _ => WAY_OUT_BLOCKED,
            };
            self.note(id, event, None, now);
            self.form_started(id, run, now);
        }
    }

    /// The forms' `effects` as they are to be written, each count they move worked out again where it was changed since
    /// ([`sim::forms::Forms::recount`]); an act its count has no room for any more is refused, and taken out of `effects`.
    fn recounted(&mut self, effects: &mut Vec<Effect>, now: Micros) -> Vec<Effect> {
        loop {
            let (id, r) = match (self.forms.forms).recount(self.replica.tree(), effects) {
                Ok(counted) => return counted,
                Err(refused) => refused,
            };
            let its = |e: &Effect| e.envelope.cause == Cause::Intent(id);
            let (group, rest) = std::mem::take(effects).into_iter().partition(its);
            *effects = rest;
            if let Some(e) = self.engine.as_mut() {
                e.give_unwritten(id);
            }
            self.group_refused(Some(id), group, &r, false, now);
        }
    }

    /// #7820: the forms' entries of each intent whose entries move a thing walkers go round
    /// ([`sim::ground::moves_solid`]: a form's take of it from the ground, its put of it) are held, and its walkers'
    /// maps prepared from them off the clock ([`CheckJob::Held`]), as a set-down's are; they are written at a later tick
    /// through those maps ([`Clock::helds`]), so the ground walkers route on is cut again with them. The form stays
    /// at its effect boundary until this commit; a leave cancels it without moving the thing.
    fn hold_solids(&mut self, groups: Vec<(Id, Vec<Effect>)>, now: Micros) {
        for (id, group) in groups {
            if !self.forms.forms.committing(id) {
                continue;
            }
            if self.held_job(id, group.clone(), false) {
                self.held.insert(
                    id,
                    Held {
                        first: group,
                        tries: 0,
                        since: now,
                    },
                );
            } else {
                self.forms.committed(
                    self.replica.tree(),
                    self.bodies.as_mut(),
                    id,
                    Err(Refusal {
                        name: EDIT_NO_CHECKER,
                        detail: "the form's map checker stopped".into(),
                    }),
                    now,
                );
            }
        }
    }

    /// One intent's held entries (#7820) to the line of what makes the walkers a new map ([`Turns`]).
    fn held_job(&mut self, id: Id, effects: Vec<Effect>, again: bool) -> bool {
        let job = CheckJob::Held(Box::new((id, effects, self.replica.version())));
        self.asks_in_turn(job, again)
    }

    /// #7820: the held entries whose walkers' maps came back, each intent's written as one part through them
    /// (`Bodies::commit_map`), as a set-down's are, then its paused form resumes. Maps gone stale while
    /// they were prepared (the map moved on, or a body walked out of its prepared triangle) are prepared again, up to
    /// [`HELD_TRIES`] times; past that, or refused, the entries are refused as a form's unwritten entries are.
    fn helds(&mut self, now: Micros) {
        let mut kept = Vec::new();
        for (id, checked) in std::mem::take(&mut self.held_back) {
            let mut checked = checked;
            let Some(mut h) = self.held.remove(&id) else {
                if let Ok(Some(m)) = &mut checked {
                    kept.push(std::mem::take(&mut m.surfaces));
                }
                continue;
            };
            if !self.forms.forms.committing(id) {
                self.forms.unwritten(&h.first);
                if let Ok(Some(m)) = &mut checked {
                    kept.push(std::mem::take(&mut m.surfaces));
                }
                continue;
            }
            let mut effects = Vec::new();
            if checked.is_ok() {
                let still = |maps: &buildsafe::PreparedMaps| match (&maps.standing, &self.bodies) {
                    (Some(j), Some(b)) => j.still(b, &|body, by| {
                        let world = (self.replica.tree(), Some(b), &h.first[..]);
                        self.forms.opens(world, id, body, by, now)
                    }),
                    _ => Ok(()),
                };
                let standing = checked.iter().flatten().try_for_each(still);
                match standing.and_then(|()| self.held_lands(id, &h.first, now)) {
                    Ok(landing) => effects = landing,
                    Err(r) => {
                        if let Ok(Some(m)) = &mut checked {
                            kept.push(std::mem::take(&mut m.surfaces));
                        }
                        checked = Err(r);
                    }
                }
            }
            let stale = match (&mut checked, &self.bodies) {
                (Ok(Some(maps)), Some(b)) => b.check_map(maps).err().map(|r| Refusal {
                    name: r.name,
                    detail: r.detail,
                }),
                (Err(r), _) if prepared_again(r.name) => Some(r.clone()),
                _ => None,
            };
            if let Some(r) = stale {
                if let Ok(Some(m)) = &mut checked {
                    kept.push(std::mem::take(&mut m.surfaces));
                }
                // What stands of its things then (#11564), as the world is now.
                let tree = self.replica.tree();
                if let Ok((again, _)) = crate::follows::with(&self.boot, tree, &h.first) {
                    h.first = again;
                }
                if h.tries < HELD_TRIES && self.held_job(id, h.first.clone(), true) {
                    h.tries += 1;
                    self.held.insert(id, h);
                    continue;
                }
                checked = Err(r);
            }
            let first = std::mem::take(&mut h.first);
            let done = checked.and_then(|maps| {
                outside_lowering(self.engine.as_ref(), &self.replica, &first, None, now)?;
                let (replica, structure) = (&mut self.replica, &self.structure);
                for (k, e) in effects.iter_mut().enumerate() {
                    e.envelope.sequence = replica.version() + k as u64;
                }
                let write = || {
                    sim::commit::write_guarded(replica, &effects, structure)
                        .map(|part| sim::edit::Committed {
                            part,
                            names: BTreeMap::new(),
                        })
                        .map_err(|r| Refused {
                            op: None,
                            name: r.name,
                            detail: r.detail,
                        })
                };
                let done = match (&mut self.bodies, maps) {
                    (Some(b), Some(mut maps)) => b
                        .commit_map(&mut maps, write)
                        .map(|c| (c, maps.checker.take())),
                    // A thing walkers go round never moves without its maps.
                    _ => Err(Refused {
                        op: None,
                        name: "edit.map-unchecked",
                        detail: "no walkers' map was prepared for the form's entries".into(),
                    }),
                };
                done.map_err(|r| Refusal {
                    name: r.name,
                    detail: r.detail,
                })
            });
            match done {
                Ok((c, checker)) => {
                    self.unsealed = true;
                    // The edit checker's town takes it too, as a set-down's (G1e).
                    if let Some(w) = &self.walkers {
                        w.committed(Arc::clone(&c.part), self.replica.version(), checker);
                    }
                    self.receipts.index(&c.part.effects);
                    self.effects.extend(c.part.effects.iter().cloned());
                    self.keep_part(Arc::clone(&c.part));
                    self.held_written(id, h.since, &c.part.effects, now);
                }
                Err(mut r) => {
                    // Who is in the way is named to one who may see it.
                    if let Some(b) = &self.bodies {
                        let bodies = buildsafe::moving(b);
                        let bodies = || bodies.iter().map(|w| w.body);
                        r = self.forms.named_to(self.replica.tree(), id, r, bodies());
                        r.detail = self.called(r.detail, bodies());
                    }
                    self.forms.unwritten(&first);
                    self.forms.committed(
                        self.replica.tree(),
                        self.bodies.as_mut(),
                        id,
                        Err(r),
                        now,
                    );
                }
            }
        }
        if !kept.is_empty()
            && let Some(tx) = &self.edits
        {
            let _ = tx.send(CheckJob::Release(kept));
        }
    }

    /// What act `id`'s held entries `first` write as the world is now: held over ticks they happen at their commit, as a
    /// delayed part's do (`crews_parts`). #8725: taken by a body while the maps were prepared they are refused, not prepared
    /// again; so is one whose thing no longer has what the act needs of it. A count it moves is the one there is now
    /// (`Forms::landing`).
    fn held_lands(&mut self, id: Id, first: &[Effect], now: Micros) -> R<Vec<Effect>> {
        let mut effects = first.to_vec();
        for e in &mut effects {
            e.envelope.at = e.envelope.at.max(now);
        }
        self.still_free(first, &[])?;
        let (tree, bodies) = (self.replica.tree(), self.bodies.as_mut());
        let lands = self.forms.landing(tree, bodies, id, &effects, now)?;
        if !crate::follows::changes_what_stands(first) {
            return Ok(lands);
        }
        // Another act or an edit may have changed the state or the size meanwhile (#11564): then the map is cut again.
        match crate::follows::with(&self.boot, self.replica.tree(), &lands)? {
            (lands, true) => Ok(lands),
            _ => Err(Refusal {
                name: "edit.stale",
                detail: "what stands of it changed since its map was cut".into(),
            }),
        }
    }

    /// The same for one that shares its map ([`several`]); `None` when nobody waits for it any more.
    fn held_writes(&mut self, id: Id, now: Micros) -> Option<R<Vec<Effect>>> {
        let first = self.held.get(&id)?.first.clone();
        let waits = self.forms.forms.committing(id);
        waits.then(|| self.held_lands(id, &first, now))
    }

    /// Act `id`'s held entries are written, as `effects`: its form goes on. It waited `since` then.
    fn held_written(&mut self, id: Id, since: Micros, effects: &[Effect], now: Micros) {
        for e in effects {
            self.forms.forms.logged(e);
        }
        self.forms.effect_timers(effects);
        #[cfg(any(test, debug_assertions))]
        if let (Some(hook), Some(b)) = (&self.form_committed, &self.bodies) {
            hook(b);
        }
        let (tree, bodies) = (self.replica.tree(), self.bodies.as_mut());
        self.forms.committed(tree, bodies, id, Ok(()), now);
        // #10418: what is left of its run has the time it had before the wait. A few ticks are in its own
        // (`sim::forms::span`).
        let waited = now.saturating_sub(since);
        if waited > self.tick_us.saturating_mul(4)
            && let Some(run) = self.forms.forms.later(id, waited)
        {
            self.form_started(id, run, now);
        }
    }

    /// One intent's form entries the world refused as `r` (`of`: its intent; none for a timer's run): a timer's refusal
    /// written on its thing, the ends of runs it carried written on their own, naming the refusal, then its act
    /// refused. Unless its run has ended (`ran`, or an end among them), the body leaves it.
    fn group_refused(
        &mut self,
        of: Option<Id>,
        group: Vec<Effect>,
        r: &Refusal,
        ran: bool,
        now: Micros,
    ) {
        // #4932: what a driven thing does is written again at the next tick, and said once.
        let known = |e: &mut Engine| e.drives_unwritten(&group, r);
        if !self.engine.as_mut().is_some_and(known) {
            eprintln!("worldd: a form's entries were not written: {r}");
        }
        // A timer's run has no intent to answer (#3991): its refusal is written on its thing, by name.
        let at = group.first().map_or(now, |e| e.envelope.at);
        if let Some(e) = of.and_then(|id| self.forms.timer_unwritten(id, r, at))
            && let Err(e) = self.commit_forms(vec![e])
        {
            eprintln!("worldd: a refused timer's entry was not written: {e}");
        }
        // A run that ended with them still ends (0.133 F1b): its end, which unlinks its reservation, goes in a
        // part of its own and names the refusal, so a refused effect never leaves its thing reserved.
        let (ends, group) = refused_ends(group, r.name, self.replica.tree());
        // The intent's run ended in this tick: there is nothing of it left to leave, and the body's run now may
        // be another act's, started as this one ended (#4187).
        let ended = ran || !ends.is_empty() || group.iter().any(ends_run);
        self.forms.unwritten(&group);
        if !ends.is_empty()
            && let Err(e) = self.commit_forms(ends)
        {
            eprintln!("worldd: a refused run's end was not written: {e}");
        }
        let Some(o) = of.and_then(|id| self.open.get(&id).map(|o| (id, o))) else {
            return;
        };
        let (id, actor, sequence, body) = (o.0, o.1.actor, o.1.sequence, o.1.body);
        if !ended {
            self.forms.leave(
                self.replica.tree(),
                self.bodies.as_mut(),
                body,
                Some(id),
                now,
            );
        }
        self.stop_put(id, now);
        self.end(id, |c| c.refused(actor, sequence, r));
    }

    /// #8725: whether what `effects` move is still free, asked where they are written ([`sim::slots::Slots::still_free`]):
    /// a direct sit can commit between a take's check and its write.
    fn still_free(&self, effects: &[Effect], by: &[Id]) -> R<()> {
        self.bodies.as_ref().map_or(Ok(()), |b| {
            let (c, tree) = (&b.runner.controller, self.replica.tree());
            // #4932, #10182: what the world puts down has its riders in it: they stay where they are.
            let e = self.engine.as_ref();
            let down = |n: Id| e.is_some_and(|e| e.puts_down(n));
            let puts = |e: &Effect| match &e.body {
                Body::Transfer(TransferRec::Leave { node, .. }) => down(*node),
                Body::Changes(all) => (all.iter())
                    .any(|c| matches!(&c.change, Change::Reparent { node, .. } if down(*node))),
                _ => false,
            };
            let taken: Vec<Effect> = effects.iter().filter(|e| !puts(e)).cloned().collect();
            b.slots.still_free(c, tree, &taken, by)?;
            // #8800: nor is anything put into a hand that a crew's load has taken since.
            self.engine
                .as_ref()
                .map_or(Ok(()), |e| e.still_off_load(c, tree, effects))
        })
    }

    /// [`Clock::commit_forms`] for what is still free ([`Clock::still_free`]), never before what the tick already wrote
    /// ([`Clock::never_back`]).
    fn commit_free(&mut self, mut effects: Vec<Effect>) -> R<()> {
        self.never_back(&mut effects);
        self.forms
            .record_membership(self.replica.tree(), &mut effects);
        self.still_free(&effects, &[])?;
        self.commit_forms(effects)
    }

    /// `effects` numbered from the replica's next sequence and applied as one part, each handed to the forms as
    /// logged; or the world's refusal, nothing written. None is before what the tick already wrote, a refused run's
    /// end too ([`Clock::never_back`]).
    fn commit_forms(&mut self, mut effects: Vec<Effect>) -> R<()> {
        // A kept leave's answer is part of its acceptance: written in the same part that keeps it.
        engine::steps::append_member_leave_answers(&mut effects, |intent| {
            let open = self.open.get(&intent)?;
            Some(engine::steps::PendingLeaveAnswer {
                intent,
                body: open.body,
                key: open.key.clone(),
                request: Intent::read(&encode(&open.intent).ok()?).ok()?,
            })
        })?;
        self.never_back(&mut effects);
        for (k, e) in effects.iter_mut().enumerate() {
            e.envelope.sequence = self.replica.version() + k as u64;
        }
        support_facts::refresh(&self.replica, &self.structure, &mut effects)?;
        let part = sim::commit::write_guarded(&mut self.replica, &effects, &self.structure)?;
        self.unsealed = true;
        for e in &part.effects {
            self.forms.forms.logged(e);
        }
        self.receipts.index(&part.effects);
        self.effects.extend(part.effects.iter().cloned());
        self.keep_part(part);
        Ok(())
    }

    /// A form's run started (C20, #3469): its act's deadline becomes the run's own, its start plus its steps' span
    /// (`sim::forms::span`: its walk, its moves and its pauses), written as an [`ACT_DEADLINE`] entry its receipt
    /// names, and the act is answered in progress then ([`Clock::run_started`]).
    fn form_started(&mut self, id: Id, run: sim::forms::RunId, now: Micros) {
        let Some(due) = self.forms.forms.due(run) else {
            return;
        };
        self.run_started(id, due, None, now);
    }

    /// C20's deadline entry and single progress answer also serve a planned gateway walk (C29). The progress answer
    /// goes now, with this tick's answers, so an act that starts a walk is answered accepted the tick after its commit
    /// (its place asked as it starts, #4974) rather than at its arrival deadline (W11, #4087), and the act is due at
    /// its run's own deadline from here on. One whose act ends in this tick is dropped, as its answer says more. A list
    /// that goes on to its next alternative says so again as that one's run starts (#8276), with the new deadline. A walk
    /// also says when it is expected to end (#6621: its route at its gait, [`EXPECTED`]), beside its deadline.
    fn run_started(&mut self, id: Id, due: Micros, expected: Option<Micros>, now: Micros) {
        let Some(o) = self.open.get_mut(&id) else {
            return;
        };
        o.unheard = false;
        let due = due.min(o.expiry);
        let body = o.body;
        let answer = (
            id,
            o.waiters.clone(),
            o.actor,
            o.sequence,
            due.saturating_sub(now),
            expected.map(|e| e.min(due).saturating_sub(now)),
        );
        self.progress.retain(|p| p.0 != id);
        self.progress.push(answer);
        self.deadlines.close(body, id);
        self.deadlines.open(body, id, due);
        self.note_with(id, ACT_DEADLINE, None, Some(due), now);
    }

    /// #11967: a move sent to a body the world carries over a link (a stair, a ladder) gets its place once the body has
    /// landed (#4171), up to 8 s later on Eden's longest stairs. Its asker hears at once that it is taken, as a
    /// set-down's does (#9568): its deadline stays and nothing is logged; how long it takes is told when its way is known
    /// ([`Clock::run_started`]).
    fn told_while_carried(&mut self, now: Micros) {
        let Some(b) = &self.bodies else { return };
        for (id, o) in self.open.iter_mut().filter(|(_, o)| o.unheard) {
            if b.runner.controller.carrying(o.body).is_some()
                && let Some(due) = self.deadlines.of(*id)
            {
                o.unheard = false;
                let left = due.saturating_sub(now);
                self.progress
                    .push((*id, o.waiters.clone(), o.actor, o.sequence, left, None));
            }
        }
    }

    /// That nobody drives what `body` sits in, one that goes from stop to stop only while somebody does (#10926), in words
    /// for the entry that ends the act that put it there: how the place it is driven from is taken, or who sits there and
    /// is away.
    fn nobody_drives(&self, body: Id) -> Option<String> {
        let slots = &self.bodies.as_ref()?.slots;
        let on = slots.held_by(body)?;
        let place = self.engine.as_ref()?.alone(on)?;
        let ask = match slots.holder_in(on, place) {
            Some(away) => format!(
                "{}, who sits where it is driven from, is away",
                replica::world_model::show(away)
            ),
            None => crate::edit_places::asked_by(self.replica.tree(), &self.boot, on, place)?,
        };
        Some(format!(
            "nobody drives {} now, and it stands at its stop until somebody does: {ask}",
            replica::world_model::show(on)
        ))
    }

    /// A form's run ended: an entry naming how (and for a walk that stalled, what blocked it: C21), then its intent's
    /// answer, a receipt when `done`, else a refusal with `why` as its words (what blocked the walk; a move out of
    /// reach: how far and the reach, #5019 follow-up), which only a blocked walk's entry carries too.
    /// #8122: a done one's entry says which act it was and at what thing (fields 12 and 13), or neither.
    /// #8833: `place` is the place to stand `why` names, when the step that refused named one: answered as
    /// [`Clock::told`] answers an engine act's, the fact beside the words or neither. #9480: `step` is the step `why`
    /// names last, as a fact, and `parts` those words in their parts.
    fn form_ended(
        &mut self,
        id: Id,
        how: String,
        why: Option<String>,
        place: Option<Box<replica::effects::Place>>,
        (step, parts): sim::forms::Stated,
        now: Micros,
    ) {
        // #8122: which act it was and at what thing, when all of it is everyone's; an act not done changed nothing to
        // tell of. Asked first, so what is kept of a run nobody waits for (one the world started) goes with it.
        let told = self.forms.tellable(self.replica.tree(), id);
        let told = told.filter(|_| how == "done");
        let given = self.forms.given_seat(self.replica.tree(), id);
        let Some(o) = self.open.get(&id) else { return };
        let (actor, sequence, body) = (o.actor, o.sequence, o.body);
        let noted = match &why {
            Some(w) if how == acts::BLOCKED => format!("{how}: {w}"),
            _ => how.clone(),
        };
        // #5063: a done act whose move was made from afar says so on its end (field 8), which its receipt names.
        self.words_next = why.clone().filter(|_| how == "done");
        if how == "done" && self.words_next.is_none() {
            // #9767: the seat it was given of several equally near, when the act's own thing was named.
            let given = self.chosen.remove(&id).or(given);
            // #10926: and that nobody drives what it has got into, which stands until somebody does.
            let alone = self.nobody_drives(body);
            self.words_next = match (given, alone) {
                (Some(given), Some(alone)) => Some(format!("{given}; {alone}")),
                (given, alone) => given.or(alone),
            };
        }
        self.act_next = told;
        self.note(id, FORM_ENDED, Some(&noted), now);
        if how == "done" {
            self.end(id, |c| Answer::Receipt {
                actor,
                sequence,
                intent: id,
                entries: c.receipts.entries(id).to_vec(),
                names: BTreeMap::new(),
            });
        } else {
            self.end(id, |c| {
                let mut a = c.refusal(actor, sequence, &how);
                if let Answer::Refused {
                    detail,
                    stand,
                    next,
                    said: told,
                    ..
                } = &mut a
                {
                    let tell = place
                        .as_deref()
                        .filter(|p| c.forms.tells_stand(c.replica.tree(), p, body));
                    let words = match (&place, tell) {
                        (Some(p), None) => Some(p.bare.as_str()),
                        _ => why.as_deref(),
                    };
                    *detail = said(&how, words.unwrap_or_default());
                    *stand = tell.map(|p| p.stand);
                    *next = step;
                    in_parts(parts, words.unwrap_or_default(), detail, told);
                }
                a
            });
        }
    }

    /// #6482: each role part due on the tree ([`crate::parts::Parts::due`]) is kept running. A body that holds a role
    /// whose part's `while` holds, and stands in the role's place, is started on the part's act whenever it does
    /// nothing else: no form run, no open intent, no standing order. It is the lowest order: the Soul's own next act
    /// ends it, and it starts again once that act is done. The act is the body's own form, started through the forms'
    /// one start as the body's Soul, under an intent minted from the role link and the tick
    /// ([`crate::parts::intent_id`]), so every entry it writes names the link as its cause. A part `on_beat` starts
    /// only on a tick that crossed a beat of the world's line. A refused start is silent: nothing is answered, and it
    /// is asked again no sooner than [`crate::parts::AGAIN`]. An act the world started whose part is no longer due
    /// (its `while` turned false, its link went) is ended as a Soul's stop ends its run. A part `on` the thing (#8301) is
    /// the thing's form, started with the point the member's own place works at.
    fn take_parts(&mut self, now: Micros) {
        let (parts, line, kept) = &mut self.role_parts;
        if parts.is_empty() {
            return;
        }
        let Some(b) = self.bodies.as_ref() else {
            return;
        };
        let tree = self.replica.tree();
        let due = parts.due(tree, b.runner.controller.ids());
        // A beat of the world's line fell in this tick: derived from the tick's own span, so a restart agrees.
        let beat = |t: Micros| line.beat_of(t).ok();
        let crossed = beat(now.saturating_sub(self.tick_us)) != beat(now);
        // A run that is no longer the one the part started (done, or ended by the Soul's own act) is forgotten once
        // its end is read (the forms name it at the latest as this tick's runs are written; until then it is kept).
        // One that ended at once, or short of its end within [`crate::parts::AGAIN`] of its start, waits as a refused
        // start does ([`crate::parts::waits`]); a short act done starts again at once. One still running whose part is
        // no longer due is stopped.
        let held: BTreeSet<(Id, Id)> = due.iter().map(|d| (d.body, d.link)).collect();
        let forms = &self.forms.forms;
        let tick_us = self.tick_us;
        let mut stop = Vec::new();
        let mut short = Vec::new();
        let ended = &mut kept.ended;
        kept.started.retain(|body, (intent, link, at)| {
            if forms.run_intent(*body) != Some(*intent) {
                let Some((done, end)) = ended.remove(intent) else {
                    return true;
                };
                if crate::parts::waits(*at, end, done, tick_us) {
                    short.push(*body);
                }
                return false;
            }
            if held.contains(&(*body, *link)) {
                return true;
            }
            stop.push((*body, *intent));
            false
        });
        kept.refused
            .extend(short.into_iter().map(|body| (body, now)));
        kept.refused
            .retain(|_, at| now.saturating_sub(*at) < crate::parts::AGAIN);
        let open = &self.open;
        let starts: Vec<_> = due
            .into_iter()
            .filter(|d| {
                d.placed
                    && (crossed || !d.on_beat)
                    && !kept.started.contains_key(&d.body)
                    && !kept.refused.contains_key(&d.body)
                    && !forms.running(d.body)
                    && b.orders.open(d.body).is_none()
                    && !open.values().any(|o| o.body == d.body)
            })
            .collect();
        for (body, intent) in stop {
            self.forms.leave(
                self.replica.tree(),
                self.bodies.as_mut(),
                body,
                Some(intent),
                now,
            );
        }
        if starts.is_empty() {
            return;
        }
        let tick = u64::try_from(self.tick).unwrap_or(0);
        // One snapshot of the bodies for every start of the tick (S10), as the Souls' own form starts take.
        self.forms.hold_sight();
        for d in starts {
            // A second due part of the same body this tick (two roles held at once) waits for this one to end.
            if self.role_parts.2.started.contains_key(&d.body) {
                continue;
            }
            let Some(id) = crate::parts::intent_id(d.link, tick) else {
                continue;
            };
            let bytes = encode(&Value::Array(vec![d.link.to_value(), Value::Uint(tick)]))
                .unwrap_or_default();
            let intent = acts::intent(
                id,
                now.saturating_add(crate::parts::LASTS),
                Actor::Soul(d.soul),
                &bytes,
            );
            // #8301: the body's own form, or the thing's, with the point its place works at as the form's argument.
            let mut args = acts::Args::default();
            if let Some((arg, point)) = &d.reach {
                args.values
                    .insert(arg.clone(), skills::form_runner::Arg::Name(point.clone()));
            }
            let started = self.forms.start(
                self.replica.tree(),
                self.bodies.as_mut(),
                d.body,
                &[(d.on, d.act.clone())],
                &args,
                intent,
                tick,
                now,
            );
            let kept = &mut self.role_parts.2;
            match started {
                Ok(_) => {
                    kept.started.insert(d.body, (id, d.link, now));
                }
                Err(_) => {
                    kept.refused.insert(d.body, now);
                }
            }
        }
        self.forms.release_sight();
    }

    /// #7911: what is held at a timed thing's place ends when its time does ([`crate::entry_ends`]). The timed things
    /// are read from the tree once, at the first tick, and kept by each tick's changes ([`Clock::note_entry_ends`]);
    /// an end over by more than [`crate::entry_ends::GRACE`] then is written without acting. Each tick only the ends
    /// due are read: each holder of a role at the thing the end is tied to is told at its own node, once, and its
    /// role's exit form is started as the body's own Soul under an intent minted from the timed thing and its role
    /// link, through the forms' one start. A start refused twice running is told at the body's node by its name; a
    /// refused start is asked again, as a run that ended with the role still held is, no sooner than
    /// [`crate::entry_ends::AGAIN`]. Once nobody holds
    /// a role there, or [`crate::entry_ends::GRACE`] after the world first acted on it, the end is written on the timed
    /// thing, and each member still holding is told why.
    fn end_entries(&mut self, now: Micros) {
        use crate::entry_ends as ee;
        if self.entry_ends.0.is_empty() {
            return;
        }
        let tree = self.replica.tree();
        let (ends, kept) = (&self.entry_ends.0, &mut self.entry_ends.1);
        let mut out = Vec::new();
        let mut index = match kept.index.take() {
            Some(i) => i,
            None => {
                let mut index = ends.index(tree);
                for (timed, end) in index.due(now.saturating_sub(ee::GRACE)) {
                    let place = ends.place(tree, timed);
                    if place.is_some()
                        && let Some(e) = ee::ended(tree, timed, end, place, true, now)
                    {
                        out.push(e);
                    }
                    index.done(timed);
                }
                index
            }
        };
        let mut starts = Vec::new();
        for (timed, end) in index.due(now) {
            let Some(place) = ends.place(tree, timed) else {
                // Tied to nothing: it ends nothing.
                index.done(timed);
                continue;
            };
            let holders = ends.holders(tree, place);
            let first = *kept.first.entry((timed, end)).or_insert(now);
            if holders.is_empty() || now.saturating_sub(first) >= ee::GRACE {
                for h in &holders {
                    let (why, words) = kept
                        .refused
                        .get(&(timed, h.link))
                        .map_or((ee::STILL_HELD, ""), |(why, words, _)| (why, words));
                    out.extend(ee::not_released(tree, timed, h, why, words, now));
                }
                out.extend(ee::ended(tree, timed, end, Some(place), false, now));
                kept.first.remove(&(timed, end));
                kept.keep(timed, &BTreeSet::new());
                index.done(timed);
                continue;
            }
            let held: BTreeSet<Id> = holders.iter().map(|h| h.link).collect();
            kept.keep(timed, &held);
            for h in holders {
                if kept.told.insert((timed, h.link)) {
                    out.extend(ee::told(tree, timed, &h, now));
                }
                starts.push((timed, h));
            }
        }
        let open: BTreeSet<(Id, Micros)> = index.due(now).into_iter().collect();
        kept.first.retain(|k, _| open.contains(k));
        kept.index = Some(index);
        if !out.is_empty() {
            self.write_own(out, "an entry's end");
        }
        if starts.is_empty() {
            return;
        }
        let tick = u64::try_from(self.tick).unwrap_or(0);
        let mut refusals = Vec::new();
        // One exit per body at a time: a body holding two roles there leaves one, then the other, never both at once
        // (a body running an exit this clock started, or one started this tick, waits).
        let ours: BTreeSet<Id> = self
            .entry_ends
            .1
            .started
            .values()
            .map(|(i, _)| *i)
            .collect();
        let mut busy = BTreeSet::new();
        self.forms.hold_sight();
        for (timed, h) in starts {
            let key = (timed, h.link);
            let run = self.forms.forms.run_intent(h.body);
            if let Some(i) = run.filter(|i| ours.contains(i)) {
                // A run of this clock's is still going: a re-ask waits from its end, not its start.
                if let Some(s) = self.entry_ends.1.started.get_mut(&key).filter(|s| s.0 == i) {
                    s.1 = now;
                }
                continue;
            }
            if busy.contains(&h.body) {
                continue;
            }
            if let Some((intent, at)) = self.entry_ends.1.started.get(&key) {
                let running = self.forms.forms.run_intent(h.body) == Some(*intent);
                if running || now.saturating_sub(*at) < ee::AGAIN {
                    continue;
                }
            }
            let Some(id) = ee::intent_id(timed, h.link, tick) else {
                continue;
            };
            let bytes = encode(&Value::Array(vec![
                timed.to_value(),
                h.link.to_value(),
                Value::Uint(tick),
            ]))
            .unwrap_or_default();
            let intent = acts::intent(
                id,
                now.saturating_add(ee::LASTS),
                Actor::Soul(h.soul),
                &bytes,
            );
            let started = self.forms.start(
                self.replica.tree(),
                self.bodies.as_mut(),
                h.body,
                &[(h.thing, h.form.clone())],
                &acts::Args::default(),
                intent,
                tick,
                now,
            );
            let kept = &mut self.entry_ends.1;
            kept.started.insert(key, (id, now));
            busy.insert(h.body);
            if let Err(r) = started.map_err(Told::words_only) {
                // #10487: as everybody may read it, for the note is for everybody.
                let words = self.unsaid_to_all(&r.detail).unwrap_or(r.detail);
                // Told once for each reason, at its second refusal running.
                if self.entry_ends.1.refuse(key, r.name, &words) {
                    refusals.push((timed, h, (r.name, words)));
                }
            }
        }
        self.forms.release_sight();
        let tree = self.replica.tree();
        let out: Vec<Effect> = refusals
            .iter()
            .filter_map(|(timed, h, (why, words))| {
                ee::not_released(tree, *timed, h, why, words, now)
            })
            .collect();
        if !out.is_empty() {
            self.write_own(out, "an exit's refusal at an entry's end");
        }
    }

    /// #7911: the timed things indexed ([`crate::entry_ends::Index`]) kept by the changes of `parts`, as applied.
    fn note_entry_ends(&mut self, parts: &[Arc<Part>]) {
        let (ends, kept) = (&self.entry_ends.0, &mut self.entry_ends.1);
        let Some(index) = kept.index.as_mut() else {
            return;
        };
        ends.note(
            index,
            self.replica.tree(),
            parts.iter().flat_map(|p| p.effects.iter()),
        );
    }

    /// 0.135 G2: each follow activity running keeps its follower's own `souls:follow` order on the leader
    /// (`v2/docs/intents.md` rule 5, `sim::orders`): started when the follow starts (or taken up as it is after a
    /// restart), cancelled when the follow ends. An order that ended by itself (displaced by the follower's own act,
    /// expired, its leader gone) ends the follow for both. The orders' entries are written in the same tick.
    fn follow_orders(&mut self, now: Micros) {
        self.keep_follow_orders(now);
        self.keep_carry_orders(now);
        // #7183: a follow whose leader stands on another node is walked after it by a planned walk.
        if let Some(b) = self.bodies.as_mut() {
            let (lineage, next) = (self.lineage, &mut self.next_intent);
            self.follow_walks.keep(
                b,
                || {
                    let id = Id::new(lineage, *next);
                    *next += 1;
                    id
                },
                now,
            );
        }
        // In this tick, with the follow's own entries: a stop between two ticks never finds an order without its
        // activity, or an activity without its order (0.135 G2, review R2).
        let orders = self
            .bodies
            .as_mut()
            .map(|b| std::mem::take(&mut b.orders.log))
            .unwrap_or_default();
        if !orders.is_empty() {
            self.write_orders(orders, "follow orders");
        }
    }

    /// The minted order ID (field 1) remains distinct for cancellation and replay.
    /// The follower's own join authorizes both the order start and each physical input.
    fn write_orders(&mut self, mut orders: Vec<Effect>, what: &'static str) {
        if !self.carry_follows.is_empty()
            && let Some(e) = &self.engine
        {
            for effect in &mut orders {
                let env = &mut effect.envelope;
                let (Actor::Soul(soul), Cause::Intent(id)) = (env.actor, env.cause) else {
                    continue;
                };
                if effect.events.iter().flatten().any(|v| {
                    matches!(
                        v.name.as_str(),
                        sim::host::restart::ORDER | sim::orders::INPUT
                    )
                }) && let Some((a, join)) = e.follower_join(self.replica.tree(), env.node, soul)
                    && self
                        .carry_follows
                        .get(&(a, env.node))
                        .is_some_and(|v| v.0 == id)
                {
                    env.cause = Cause::Intent(join);
                }
            }
        }
        self.write_own(orders, what);
    }

    fn keep_follow_orders(&mut self, now: Micros) {
        let (Some(e), Some(b)) = (self.engine.as_mut(), self.bodies.as_mut()) else {
            return;
        };
        let running = e.following();
        let ids: BTreeSet<Id> = running.iter().map(|f| f.0).collect();
        let basis = Version {
            lineage: self.lineage,
            zone: self.zone,
            epoch: 1,
            sequence: self.replica.version(),
        }
        .to_value();
        let gone: Vec<Id> = self
            .follows
            .keys()
            .filter(|a| !ids.contains(a))
            .copied()
            .collect();
        let mut cancel: Vec<sim::orders::Order> = Vec::new();
        for a in gone {
            let Some((follower, order)) = self.follows.remove(&a) else {
                continue;
            };
            if let Some(o) = b.orders.open(follower).filter(|o| o.intent == order) {
                cancel.push(o.clone());
            }
        }
        // 0.135 R1: a hold does not outlast a restart, so an order beside a leader that the log brought back with no
        // hold walking for it is cancelled, once, at the first tick.
        if !self.besides_checked {
            self.besides_checked = true;
            let followers: BTreeSet<Id> = running.iter().map(|f| f.2).collect();
            cancel.extend(
                b.orders
                    .opened()
                    .filter(|o| {
                        // A carry does not outlast a restart either (its load is set down at the first tick), so
                        // an order keeping a place at a crew's front goes the same way.
                        matches!(
                            o.what,
                            sim::orders::What::Follow {
                                beside: Some(_),
                                ..
                            } | sim::orders::What::Follow { at: Some(_), .. }
                        ) && !followers.contains(&o.body)
                    })
                    .cloned(),
            );
        }
        for o in cancel {
            let follower = o.body;
            let Some(id) = Id::new(self.lineage, self.next_intent) else {
                continue;
            };
            self.next_intent += 1;
            let cancel = Intent {
                actor: o.actor,
                verb: Name::new(replica::intents::CANCEL).unwrap_or_else(|| unreachable!("a name")),
                target: None,
                parameters: BTreeMap::new(),
                sequence: o.sequence.saturating_add(1),
                basis: basis.clone(),
                expiry: now.saturating_add(60_000_000),
                resources: Vec::new(),
                fallbacks: Vec::new(),
                replaces: Some(o.sequence),
                body: None,
                reflex: false,
            };
            let _ = crate::orders::accept(b, &cancel, follower, id, now);
        }
        for (a, leader, follower, soul, beside) in running {
            let open = b.orders.open(follower).cloned();
            let follows_leader = |o: &sim::orders::Order| matches!(o.what, sim::orders::What::Follow { leader: l, beside: w, .. } if l == leader && w == beside);
            match self.follows.get(&a) {
                Some(&(_, order)) => {
                    if open.as_ref().is_none_or(|o| o.intent != order) {
                        self.follows.remove(&a);
                        e.end_follow(self.replica.tree(), &mut b.runner.controller, a, now);
                    }
                }
                // After a restart the order is in the log, open again: taken up as it is.
                None if open.as_ref().is_some_and(follows_leader) => {
                    if let Some(o) = open {
                        self.follows.insert(a, (follower, o.intent));
                    }
                }
                None => {
                    let Some(id) = Id::new(self.lineage, self.next_intent) else {
                        continue;
                    };
                    self.next_intent += 1;
                    let order = Intent {
                        actor: Actor::Soul(soul),
                        verb: Name::new(skills::orders::FOLLOW)
                            .unwrap_or_else(|| unreachable!("a name")),
                        target: Some(Target::Node(leader)),
                        // 0.135 R1: walking hand in hand, a place this wide beside the leader.
                        parameters: beside
                            .map(|w| BTreeMap::from([(3, Value::Uint(w.unsigned_abs()))]))
                            .unwrap_or_default(),
                        sequence: 0,
                        basis: basis.clone(),
                        expiry: now.saturating_add(sim::orders::LONGEST),
                        resources: Vec::new(),
                        fallbacks: Vec::new(),
                        replaces: None,
                        body: None,
                        reflex: false,
                    };
                    match crate::orders::accept_in(
                        b,
                        self.replica.tree(),
                        &order,
                        follower,
                        id,
                        now,
                        false,
                    ) {
                        Ok(()) => {
                            self.follows.insert(a, (follower, id));
                        }
                        Err(r) => {
                            eprintln!(
                                "worldd: {}'s follow order was refused: {r}",
                                replica::world_model::show(follower)
                            );
                            e.end_follow(self.replica.tree(), &mut b.runner.controller, a, now);
                        }
                    }
                }
            }
        }
    }

    /// Carrying together (`v2/docs/moving-group.md` rule 3): while a lifted carry's leader walks (#5373: whoever sent
    /// the walk that names the crew; here "the front" is that leader), each other carrier
    /// that is not moving on its own (no move of its own, no order of its own) walks with it by its own `souls:follow`
    /// order, keeping its place in the carry's frame ([`engine::Keeps`]: the back its span behind the front, a side
    /// where it stood at the lift) as an offset from the front on the plan (parameter 4, `[x, z]` µm). When the front's
    /// walk turns the crew (its heading at the goal named, or a pose of the carry's way, [`engine::Led`]) the order
    /// names the goal and the offset there too (parameter 5): the place swings with the front, so one walk turns the
    /// load square. When that walk ends, wherever the front stood (a spot short of its goal), the order is replaced by
    /// one that turns from the load's heading then to the turned one, its goal where the front stands, so the turn is
    /// finished there (as a pivot, at the skill's swing pace). A loaded carrier never walks its own way (#5373: another
    /// walk is refused `in-a-crew`, or answered already done while the crew walks, `Engine::bound`). A new walk
    /// of the front replaces the orders when it or the walk before turns the crew. An order is cancelled when its
    /// carrier is no longer in the carry, or the carry is over. A carry that broke off (`souls:partner-left`,
    /// `souls:carriers-apart`, `souls:carry-blocked`) stops its front's walk too, ended by that reason: the whole
    /// group stops with one reason. Written in the tick, with the rest.
    fn keep_carry_orders(&mut self, now: Micros) {
        let (Some(e), Some(b)) = (self.engine.as_mut(), self.bodies.as_mut()) else {
            return;
        };
        let over = e.led_over();
        // #5441: a crew held up (a carrier half a metre off its place and further off than as the walk began) stops
        // its leader's walk, refused `souls:crew-held-up`, and its carriers' orders, before the carry would break off;
        // the crew keeps holding its load.
        let held = e.held_up(&b.runner.controller, self.replica.tree(), now, |x| {
            b.moving(x)
        });
        let mut cancel: Vec<sim::orders::Order> = Vec::new();
        let mut held_walks = Vec::new();
        for (a, walk, said) in held {
            if self.open.contains_key(&walk) && b.cancel(walk) == Some(Cut::Stopped) {
                held_walks.push((walk, said));
            } else if !self.open.contains_key(&walk) {
                e.stop_member_walk(
                    self.replica.tree(),
                    b,
                    a,
                    walk,
                    Refusal {
                        name: CREW_HELD_UP,
                        detail: said,
                    },
                    now,
                );
            }
            let crew: Vec<(Id, Id)> = self
                .carry_follows
                .keys()
                .filter(|k| k.0 == a)
                .copied()
                .collect();
            for k in crew {
                let Some((order, ..)) = self.carry_follows.remove(&k) else {
                    continue;
                };
                if let Some(o) = b.orders.open(k.1).filter(|o| o.intent == order) {
                    cancel.push(o.clone());
                }
            }
        }
        let running = e.carry_follows();
        if running.is_empty()
            && self.carry_follows.is_empty()
            && over.is_empty()
            && cancel.is_empty()
        {
            self.carry_waits.clear();
            for (walk, detail) in held_walks {
                let said = Refusal {
                    name: CREW_HELD_UP,
                    detail,
                };
                self.settle_with(walk, Err(CREW_HELD_UP.to_owned()), Some(&said), now);
            }
            return;
        }
        let keep: BTreeSet<(Id, Id)> = running.iter().map(|r| (r.activity, r.walker)).collect();
        let gone: Vec<(Id, Id)> = self
            .carry_follows
            .keys()
            .filter(|k| !keep.contains(k))
            .copied()
            .collect();
        for k in gone {
            let Some((order, ..)) = self.carry_follows.remove(&k) else {
                continue;
            };
            if let Some(o) = b.orders.open(k.1).filter(|o| o.intent == order) {
                cancel.push(o.clone());
            }
        }
        // An order ended by itself (the carrier's own act took its legs, or it could not keep its place) is forgotten;
        // its carrier is still in the carry. #8776: one that ended because its place could not be reached is waited on,
        // and so is one that ended by the rule it starts by (#3915).
        let waits = &mut self.carry_waits;
        self.carry_follows
            .retain(|&(a, f), (order, led, .., place)| {
                let open = b.orders.open(f).is_some_and(|o| o.intent == *order);
                // Stopped early in a turn, its place has swung further from it than a follower keeps up with.
                if !open && engine::steps::short_of_its_place(b.orders.ended(f), *order) {
                    let (front, place) = (led.front, *place);
                    let wait = CarryWait {
                        front,
                        place,
                        held: false,
                    };
                    waits.insert((a, f), wait);
                }
                open
            });
        self.carry_waits.retain(|k, _| keep.contains(k));
        let basis = Version {
            lineage: self.lineage,
            zone: self.zone,
            epoch: 1,
            sequence: self.replica.version(),
        }
        .to_value();
        let int = |n: i64| match u64::try_from(n) {
            Ok(u) => Value::Uint(u),
            Err(_) => Value::Nint(n.unsigned_abs() - 1),
        };
        for k in running {
            let (a, walker, walk) = (k.activity, k.walker, k.led.walk);
            let going = b.moving(k.front) == Some(walk);
            let exact = !going
                && e.member_follow_arrival(
                    self.replica.tree(),
                    &b.runner.controller,
                    &mut b.town,
                    &k,
                    now,
                );
            #[cfg(test)]
            let exact = exact || (!going && self.at_approach);
            let was_exact = matches!(
                b.orders.follow_arrival(walker),
                skills::close::FollowArrival::Exact { .. }
            );
            let mut again = None;
            let (replaces, finish) = match self.carry_follows.get(&(a, walker)).copied() {
                Some(_) if exact != was_exact => (true, !going),
                Some((_, prior, turned, ..)) if keep_leg(prior, k.led, turned, going) => continue,
                Some((_, prior, ..)) if prior.walk == walk => (true, !going),
                // The front's new walk: a turn either way takes the places again; a straight one keeps them, unless
                // its place from the front is another (#7181: an end stands beyond its place on this walk).
                Some((order, _, turned, kept, end)) => {
                    // #5373: an order that follows another member (the crew's last leader) is taken again from this
                    // walk's leader.
                    let same = b.orders.open(walker).is_some_and(|o| {
                        o.intent == order && o.source.target == Some(Target::Node(k.front))
                    });
                    let straight = !turned && k.led.turn.is_none() && kept == k.place;
                    if same && (!going || straight) {
                        if going {
                            self.carry_follows
                                .insert((a, walker), (order, k.led, false, kept, end));
                        }
                        continue;
                    }
                    (true, false)
                }
                // #8776: its place could not be reached. With the front standing, it stands where it stopped, holding
                // its end, until a body that stood on its place, or in its way or the load's there, has gone; then it is
                // given the same place again. (One it could not reach with nobody in its way is not asked again until the front
                // walks: no order every 3 s.)
                None => match self.carry_waits.get_mut(&(a, walker)) {
                    Some(w) if !going && w.front == k.front => {
                        let Some((_, here)) = b.pose(k.front) else {
                            continue;
                        };
                        let to = here.plus(Vec3::new(w.place[0], 0, w.place[1]));
                        // Where a body is could not be read: it waits, and is asked again next tick.
                        // A body in the way of the load stops it as well as one in its own way.
                        let held = to.ok().and_then(|to| {
                            let c = &b.runner.controller;
                            let load =
                                e.carrier_way_held(self.replica.tree(), c, a, (walker, to), now)?;
                            Some(load || b.runner.follow_way_held(&b.town, walker, to).ok()?)
                        });
                        w.held |= held == Some(true);
                        if !w.held || held != Some(false) {
                            continue;
                        }
                        again = Some(w.place);
                        (false, true)
                    }
                    _ => (false, exact),
                },
            };
            if (!going && !finish)
                || b.moving(walker).is_some()
                || (!replaces && b.orders.open(walker).is_some())
            {
                continue;
            }
            let (Some((on, here)), Some((own, _))) = (b.pose(k.front), b.pose(walker)) else {
                continue;
            };
            if on != own {
                continue;
            }
            let Some(id) = Id::new(self.lineage, self.next_intent) else {
                continue;
            };
            self.next_intent += 1;
            // Finished where the front stands: from the load's heading now to the turned one, the front at its goal.
            let turn = match (finish, k.led.turn) {
                _ if exact => None,
                (true, Some((_, h))) => Some(([here.x, here.z], h)),
                (_, turn) => turn,
            };
            // #7181: a walk whose ends go beyond their places takes each place from where it begins to where it ends by
            // the share of the way the front has walked to its goal, as a turn does: the crew's node, between its ends,
            // keeps to the front's line.
            let (from, beyond) = match (turn, k.led.goal) {
                (None, Some(g)) if !finish && k.start != k.place => (k.start, Some([g.x, g.z])),
                _ => (k.place, None),
            };
            // A crew's turn is finished as a turn; a straight walk's place is the one it had.
            let at = again
                .filter(|_| turn.is_none())
                .unwrap_or_else(|| engine::on_plan(from, k.heading));
            let mut ends = at;
            let mut parameters = BTreeMap::from([(4, Value::Array(vec![int(at[0]), int(at[1])]))]);
            if let Some(goal) = beyond {
                let end = engine::on_plan(k.place, k.heading);
                ends = end;
                parameters.insert(
                    5,
                    Value::Array(vec![int(goal[0]), int(goal[1]), int(end[0]), int(end[1])]),
                );
            }
            if let Some((goal, h)) = turn {
                let end = engine::on_plan(k.place, h);
                ends = end;
                parameters.insert(
                    5,
                    Value::Array(vec![int(goal[0]), int(goal[1]), int(end[0]), int(end[1])]),
                );
            }
            let order = Intent {
                actor: Actor::Soul(k.soul),
                verb: Name::new(skills::orders::FOLLOW).unwrap_or_else(|| unreachable!("a name")),
                target: Some(Target::Node(k.front)),
                parameters,
                sequence: 0,
                basis: basis.clone(),
                expiry: now.saturating_add(sim::orders::LONGEST),
                resources: Vec::new(),
                fallbacks: Vec::new(),
                // The order this carrier kept for the front's last walk, ended now (it is the Soul's at sequence 0).
                replaces: replaces.then_some(0),
                body: None,
                reflex: false,
            };
            match crate::orders::accept_in(b, self.replica.tree(), &order, walker, id, now, exact) {
                Ok(()) => {
                    self.carry_waits.remove(&(a, walker));
                    self.carry_follows.insert(
                        (a, walker),
                        (
                            id,
                            k.led,
                            (turn.is_some() || beyond.is_some()) && !finish,
                            k.place,
                            ends,
                        ),
                    );
                }
                Err(r) => eprintln!(
                    "worldd: {}'s place in its carry was refused: {r}",
                    replica::world_model::show(walker)
                ),
            }
        }
        for o in cancel {
            let walker = o.body;
            let Some(id) = Id::new(self.lineage, self.next_intent) else {
                continue;
            };
            self.next_intent += 1;
            let cancel = cancel_of(&o, now);
            let _ = crate::orders::accept(b, &cancel, walker, id, now);
        }
        // The front's walk stops where it is, ended by why its carry broke off.
        let mut stopped = Vec::new();
        for (a, walk, why, said) in over {
            if self.open.contains_key(&walk) && b.cancel(walk) == Some(Cut::Stopped) {
                stopped.push((walk, why, said));
            } else if !self.open.contains_key(&walk) {
                e.stop_member_walk(
                    self.replica.tree(),
                    b,
                    a,
                    walk,
                    Refusal {
                        name: why,
                        detail: said.unwrap_or_default(),
                    },
                    now,
                );
            }
        }
        // #5441: a carriers-apart stop names who was off its place, how far, and what was in its way.
        for (walk, why, said) in stopped {
            let said = said.map(|detail| Refusal { name: why, detail });
            self.settle_with(walk, Err(why.to_owned()), said.as_ref(), now);
        }
        for (walk, detail) in held_walks {
            let said = Refusal {
                name: CREW_HELD_UP,
                detail,
            };
            self.settle_with(walk, Err(CREW_HELD_UP.to_owned()), Some(&said), now);
        }
    }

    /// #9470, after the tick's walks have started: a standing part's holder that goes off holds nothing from here on;
    /// one its part needs is stopped where it stands, whatever drives its legs, and its act ends by why
    /// ([`Engine::holders_there`]).
    fn holders_there(&mut self, now: Micros) {
        let (Some(e), Some(b)) = (self.engine.as_mut(), self.bodies.as_ref()) else {
            return;
        };
        for (body, why) in e.holders_there(self.replica.tree(), b, now) {
            let (Some(e), Some(b)) = (self.engine.as_mut(), self.bodies.as_mut()) else {
                return;
            };
            // A walk the world gives a crew's member is its crew's to stop.
            let placed: Vec<Id> = b
                .place_walks()
                .into_iter()
                .filter(|w| w.1 == body)
                .map(|w| w.0)
                .collect();
            if let (Some(crew), Some(walk)) = (placed.first(), b.moving(body)) {
                e.stop_member_walk(self.replica.tree(), b, *crew, walk, why, now);
                continue;
            }
            if let Some(o) = b.orders.open(body).cloned() {
                if let Some(id) = Id::new(self.lineage, self.next_intent) {
                    self.next_intent += 1;
                    let _ = crate::orders::accept(b, &cancel_of(&o, now), body, id, now);
                }
                continue;
            }
            let Some(id) = b.moving(body).or_else(|| self.forms.forms.run_intent(body)) else {
                continue;
            };
            let walks = self.walks.contains_key(&id);
            let cut = b.cancel(id);
            if walks && cut == Some(Cut::Stopped) {
                self.settle_with(id, Err(why.name.to_owned()), Some(&why), now);
                continue;
            }
            // A form's own walk: its run is left, as its deadline leaves it. A sit or a lie under way runs to its end.
            if cut == Some(Cut::Finishing) {
                continue;
            }
            self.forms.leave(
                self.replica.tree(),
                self.bodies.as_mut(),
                body,
                Some(id),
                now,
            );
            if cut == Some(Cut::Stopped) {
                self.note(id, MOVE_ENDED, Some(why.name), now);
            }
            if let Some(o) = self.open.get(&id) {
                let (actor, sequence) = (o.actor, o.sequence);
                self.end(id, |c| c.refused(actor, sequence, &why));
            }
        }
    }

    /// Step 4 for moves (I4b): those taken since the last tick start, each refused by name or begun.
    fn start_moves(&mut self, now: Micros) {
        let Some(mut b) = self.bodies.take() else {
            return;
        };
        // A served test's panic on the clock, the bodies out: once, while the file `$WORLDD_TEST_PANIC_CLOCK` names is
        // there; a debug build's only (`tests/serve.rs`).
        #[cfg(debug_assertions)]
        if std::env::var_os("WORLDD_TEST_PANIC_CLOCK")
            .is_some_and(|f| std::fs::remove_file(f).is_ok())
        {
            panic!("WORLDD_TEST_PANIC_CLOCK");
        }
        let mut asks = Vec::new();
        for (id, m) in std::mem::take(&mut self.moving) {
            let Some(o) = self.open.get(&id) else {
                self.headings.remove(&id);
                continue;
            };
            let (actor, sequence) = (o.actor, o.sequence);
            if expired(o.expiry, now) {
                self.headings.remove(&id);
                self.end(id, |c| c.refusal(actor, sequence, "intent.expired"));
            } else {
                asks.push((id, m));
            }
        }
        // 0.135 R1: a sit or a lie taken lets go of a hold, by either member (`Engine::walked`); it never leads.
        let seated: Vec<(Id, Id)> = asks
            .iter()
            .filter(|(_, a)| {
                matches!(
                    a.ask,
                    replica::move_check::Ask::Sit { .. } | replica::move_check::Ask::Lie { .. }
                )
            })
            .map(|(id, a)| (a.body, *id))
            .collect();
        // #7181: a crew walk that does not turn its crew goes where its walker's place in the crew is ground it may
        // stand on, each end stepped beyond its place on its own line from its hold when that place is not.
        if let Some(e) = self.engine.as_mut() {
            for (id, a) in &mut asks {
                if self.headings.contains_key(id) {
                    continue;
                }
                let replica::move_check::Ask::Walk {
                    node,
                    point: Some(p),
                    ..
                } = &mut a.ask
                else {
                    continue;
                };
                if let Some(to) = e.crew_walk_goal(
                    self.replica.tree(),
                    &b.runner.controller,
                    &b.slots,
                    &b.town,
                    *id,
                    a.body,
                    *node,
                    *p,
                ) {
                    *p = to;
                }
            }
        }
        // #8641: a crew's walk with its load goes at the engine's own pace, whatever its world's.
        if let Some(e) = self.engine.as_ref() {
            e.tell_laden(&mut b);
        }
        // #11543: a rule of the world's own says how fast each of them goes, asked once, as its act starts.
        if b.pace_rule.is_some() {
            for (id, a) in &asks {
                let gait = std::iter::once(&a.ask)
                    .chain(&a.fallbacks)
                    .find_map(|k| match k {
                        replica::move_check::Ask::Walk { gait, .. } => Some(*gait),
                        _ => None,
                    });
                b.ask_pace(self.replica.tree(), (*id, a.body), gait.flatten(), now);
            }
            let failed = b.pace_rule.as_ref().and_then(|r| r.failed());
            self.tell_failed(replica::addons::Question::Pace, failed, now);
        }
        // Each walk's gait, so its deadline is its route at that gait's speed (trial 0.137): the slowest of its ask
        // and its fallbacks, whichever of them starts.
        let gaits: BTreeMap<Id, i64> = asks
            .iter()
            .filter_map(|(id, a)| {
                std::iter::once(&a.ask)
                    .chain(&a.fallbacks)
                    .filter_map(|k| match k {
                        replica::move_check::Ask::Walk { gait, .. } => {
                            Some(b.pace((*id, a.body), *gait))
                        }
                        _ => None,
                    })
                    .min()
                    .map(|s| (*id, s))
            })
            .collect();
        // Each walk's goal, its first ask's node and point (moving-group rule 3: where a carry's front turns its crew).
        let goals: BTreeMap<Id, (Id, Vec3)> = asks
            .iter()
            .filter_map(|(id, a)| match a.ask {
                replica::move_check::Ask::Walk {
                    node,
                    point: Some(p),
                    ..
                } => Some((*id, (node, p))),
                _ => None,
            })
            .collect();
        // #5373: a walk naming a crew another member's walk already leads is answered "already done" and not started.
        if let Some(e) = self.engine.as_mut() {
            let who: Vec<(Id, Id, Id)> = asks
                .iter()
                .filter_map(|(id, a)| match self.open.get(id)?.actor {
                    Actor::Soul(s) => Some((*id, a.body, s)),
                    _ => None,
                })
                .collect();
            let done = e.crew_walks(self.replica.tree(), &who, |w| b.moving(w), now);
            asks.retain(|(id, _)| !done.contains(id));
            for id in &done {
                self.headings.remove(id);
            }
            self.engine_done.extend(done);
        }
        // #8784: a crew's walk to a point of another floor than the one it carries on is refused before it starts.
        // Nothing is planned here (a walk's way is searched off the clock and read later): only the floor the goal is
        // on is read, and only for a walk that would lead a loaded crew.
        let mut off_floor = Vec::new();
        if let Some(e) = self.engine.as_mut() {
            for (id, a) in &asks {
                let (Some((_, on)), Some(&(node, p))) = (e.would_lead(*id, a.body), goals.get(id))
                else {
                    continue;
                };
                // A point said on the crew's own floor is on it.
                if node == on {
                    continue;
                }
                let Some((floor, ..)) = b.town.view().on_floor(node, p) else {
                    continue;
                };
                if let Some(r) = e.goal_off_floor(*id, a.body, floor) {
                    off_floor.push((*id, Err(r)));
                }
            }
        }
        asks.retain(|(id, _)| !off_floor.iter().any(|(i, _)| i == id));
        for (id, _) in &off_floor {
            self.headings.remove(id);
        }
        let mut headings = BTreeMap::new();
        for (id, _) in &asks {
            if let Some(h) = self.headings.remove(id) {
                headings.insert(*id, h);
            }
        }
        // #5605: a walk to a loose load's stand place says whose place it is, before its place is asked at the start:
        // the spot tables keep no room between two places of one thing.
        if let Some(e) = self.engine.as_ref() {
            let of: Vec<(Id, Id)> = asks
                .iter()
                .filter_map(|(id, _)| {
                    let (node, p) = goals.get(id)?;
                    Some((*id, e.place_of(self.replica.tree(), *node, *p)?))
                })
                .collect();
            b.runner.places_of(of);
        }
        // #9242: a walk to an assembly that is still being put up ends beside it, clear of its crews' work and of where
        // others are on their way to.
        if let Some(e) = self.engine.as_ref() {
            let mut ends = BTreeMap::new();
            let mut put_up = BTreeMap::new();
            let going: Vec<(Id, (Id, [i64; 2]))> = (b.runner.asks.iter())
                .map(|(who, (t, _))| (*who, (t.node, [t.point().x, t.point().z])))
                .collect();
            for (id, a) in &asks {
                let replica::move_check::Ask::Walk {
                    node, point: None, ..
                } = a.ask
                else {
                    continue;
                };
                let tree = self.replica.tree();
                let up = put_up
                    .entry(node)
                    .or_insert_with(|| e.put_up(tree, &b.town, node));
                let Some(up) = up else {
                    continue;
                };
                let others = going.iter().filter(|(who, _)| *who != a.body).map(|g| g.1);
                let now = ends.values().map(|(_, to): &(Id, (Id, Vec3))| *to);
                let now = now.map(|(n, p)| (n, [p.x, p.z]));
                let taken: Vec<_> = others.chain(now).collect();
                let on = (&b.runner.controller, &b.town);
                if let Some(to) = e.beside_work(tree, on, a.body, up, &taken) {
                    ends.insert(*id, (node, to));
                }
            }
            b.walks_end_beside(ends);
        }
        // #10315: a rise asked while its body's form still brings it to its place is told to wait until it is in it.
        let rises = |a: &crate::bodies::Asked| {
            a.ask == replica::move_check::Ask::Rise
                && self.forms.forms.to_a_place(a.body)
                && b.slots.held_by(a.body).is_none()
        };
        let early: BTreeSet<Id> = (asks.iter().filter(|(_, a)| rises(a)))
            .map(|(id, _)| *id)
            .collect();
        // #8513: beside the world, so a walk to a thing is sent to where the thing is now.
        let mut started = b.start_committed_in(self.replica.tree(), asks);
        for (_, r) in started.iter_mut().filter(|(id, _)| early.contains(id)) {
            if let Err(e) = r
                && e.name == "not-seated"
            {
                *e = sim::slots::not_seated(Some(sim::slots::ON_ITS_WAY));
            }
        }
        started.extend(off_floor);
        let mut walked = Vec::new();
        for (&body, &(_, id)) in &b.runner.asks {
            if started.iter().any(|(i, r)| *i == id && r.is_ok()) {
                let speed = (gaits.get(&id).copied()).unwrap_or_else(|| b.pace((id, body), None));
                self.walks.insert(id, acts::Walk::new(body, id, speed));
                walked.push((body, id));
            }
        }
        // 0.134 T2: a Soul holding hands that walks lets go, as its leave would (`Engine::walked`).
        if let Some(e) = self.engine.as_mut() {
            for (body, id) in walked {
                e.walked(
                    self.replica.tree(),
                    &mut b.runner.controller,
                    body,
                    id,
                    now,
                    true,
                    goals.get(&id).copied(),
                    headings.get(&id).copied(),
                );
            }
            for (body, id) in seated {
                if !started.iter().any(|(i, r)| *i == id && r.is_err()) {
                    e.walked(
                        self.replica.tree(),
                        &mut b.runner.controller,
                        body,
                        id,
                        now,
                        false,
                        None,
                        None,
                    );
                }
            }
        }
        // A walk a new move replaced stopped in this tick: its end is written now, before the new move's start.
        let replaced = b.replaced();
        self.bodies = Some(b);
        for (id, how) in replaced {
            self.settle(id, how, now);
        }
        self.answer_started(started, now);
    }

    /// The moves [`Bodies::start`] started or refused, each for its intent: a refused one ends with its refusal; a sit,
    /// lie or rise under way is answered accepted.
    fn answer_started(&mut self, started: Vec<(Id, R<()>)>, now: Micros) {
        for (id, r) in started {
            match r {
                Ok(()) => {
                    self.note(id, MOVE_STARTED, None, now);
                    // A sit, a lie or a rise under way is answered accepted now, as a walk is once its route is read
                    // (W11): its first answer was its receipt at the move's end, about 0.93 s for a rise (#5019
                    // follow-up). It is due as a form's step of the same move is (`sim::forms::span`).
                    if let Some(b) = self.bodies.as_ref().filter(|b| b.placing(id)) {
                        let limits = acts::limits(Some(b));
                        let span = sim::forms::span(&[skills::form_runner::Step::Rise], &limits);
                        self.run_started(id, now.saturating_add(span), None, now);
                    }
                }
                Err(r) => {
                    if let Some(b) = self.bodies.as_mut() {
                        b.took(id);
                    }
                    self.settle_with(id, Err(r.name.to_owned()), Some(&r), now);
                }
            }
        }
    }

    /// Ends open move `id` as it ended: its entry, then its answer. A move whose act's deadline passed while it
    /// went ends `act.timed-out`, however it ended.
    fn settle(&mut self, id: Id, how: Result<(), String>, now: Micros) {
        self.settle_with(id, how, None, now);
    }

    /// [`Self::settle`], a move refused as it started answered with its refusal's words (`said`: a rise from a balloon
    /// away from its stop says when it is back).
    fn settle_with(
        &mut self,
        id: Id,
        how: Result<(), String>,
        said: Option<&Refusal>,
        now: Micros,
    ) {
        // A walk that ended as near its goal as the crowd there allows says so (A2-4); taken off first, so a move no
        // longer open leaves nothing behind.
        let short = self.bodies.as_mut().is_some_and(|b| b.short.remove(&id));
        // 0.133: how far from its target a done walk ended, mm, taken however the move ends; not of one in a closed
        // container (#8812: its end is everybody's)
        let tree = self.replica.tree();
        let away = self.bodies.as_mut().and_then(|b| b.away_public(tree, id));
        // #5254: a walk to a point that ended short of it, sent again while bodies moved, never answers as arrived.
        let stopped = self
            .bodies
            .as_mut()
            .and_then(|b| b.stopped_short.remove(&id));
        // #5254: one done at a place moved off its point (that point in a passage's clearance), within its tolerance.
        let moved = self.bodies.as_mut().and_then(|b| b.goal_moved.remove(&id));
        // #8513: a walk that followed a thing as far as it is sent on, and ended away from it.
        let thing = self.bodies.as_mut().and_then(|b| b.thing_moved.remove(&id));
        let held = self.bodies.as_mut().and_then(|b| b.held_off_by.remove(&id));
        let no_spot = self.bodies.as_mut().and_then(|b| b.no_spot.remove(&id));
        let said = said.or(no_spot.as_ref());
        let Some(o) = self.open.get(&id) else { return };
        // #9110: a walk's end is when a crew's member that walked up to its part takes its hold there.
        if self.walks.contains_key(&id) {
            let body = o.body;
            if let Some(e) = self.engine.as_mut() {
                e.walk_ended(body);
            }
        }
        let Some(o) = self.open.get(&id) else { return };
        let stopped_refusal;
        // A walk held off its goal by a crowd standing at it ends done as near as the crowd allows (A2-4, after being
        // sent again while the crowd might move); one with no way nearer is a named stop.
        let (how, said) = match (how, stopped) {
            (Ok(()), Some((mm, by @ (HeldOff::Ground | HeldOff::Wall)))) => {
                stopped_refusal = Refusal {
                    name: "walk.stopped-short",
                    detail: stopped_short_detail(mm, by, thing),
                };
                (Err("walk.stopped-short".to_owned()), Some(&stopped_refusal))
            }
            (how, _) => (how, said),
        };
        let (actor, sequence) = (o.actor, o.sequence);
        match how {
            Ok(()) => {
                let done = if let Some((_, why)) = moved {
                    self.passage_next = why;
                    GOAL_MOVED
                } else if short {
                    self.held_next = held;
                    DONE_SHORT
                } else {
                    "done"
                };
                // 0.133: how far from its target the walk ended, mm, as field 7 of its end (a fact, never a label)
                self.note_away(id, MOVE_ENDED, Some(done), away, now);
                self.end(id, |c| Answer::Receipt {
                    actor,
                    sequence,
                    intent: id,
                    entries: c.receipts.entries(id).to_vec(),
                    names: BTreeMap::new(),
                });
            }
            Err(reason) => {
                self.note(id, MOVE_ENDED, Some(&reason), now);
                match said.filter(|r| r.name == reason) {
                    Some(r) => self.end(id, |c| c.refused(actor, sequence, r)),
                    None => self.end(id, |c| c.refusal(actor, sequence, &reason)),
                }
            }
        }
    }

    /// The zone's state hash now ([`state_hash`]): the tree's nodes changed since the last are hashed again.
    fn state(&mut self) -> [u8; 32] {
        let poses = self.bodies.as_ref().map(Bodies::poses).unwrap_or_default();
        self.state_of(&poses)
    }

    /// [`Clock::state`] with the bodies' poses already read (the tick's record reads them once, with what moved).
    fn state_of(&mut self, poses: &[(Id, Pose)]) -> [u8; 32] {
        let tree = self
            .replica
            .tree_for_seal()
            .state_hashes()
            .unwrap_or_default();
        state_hash_kept(&tree, poses, &mut self.pose_rows)
    }

    /// The fields every part has: the effects, answers and moved bodies' rows waiting for it, its tick, and with `poses`
    /// the [`STATE`].
    fn part_fields(
        &mut self,
        moved: Vec<Value>,
        poses: Option<&[(Id, Pose)]>,
    ) -> BTreeMap<u64, Value> {
        let effects = self.effects.drain(..).map(|e| e.to_value()).collect();
        let mut fields = BTreeMap::from([
            (1, Value::Bytes(self.replica.header().hash().to_bytes())),
            (2, Value::Array(effects)),
            (ANSWERED, Value::Array(std::mem::take(&mut self.rows))),
            (BODIES, Value::Array(moved)),
            (TICK, Value::Uint(u64::try_from(self.tick).unwrap_or(0))),
        ]);
        self.unstated = poses.is_none();
        if let Some(poses) = poses {
            fields.insert(STATE, Value::Bytes(self.state_of(poses).to_vec()));
            self.stated = Some(self.tick);
        }
        fields
    }

    /// #11928: the world stops: when its last part holds no [`STATE`], one more that does. `done` hears of it once it is
    /// on the disk.
    fn stopping(&mut self, done: Option<Sender<Ran>>) {
        self.state_every = 1;
        let record = self.unstated.then(|| {
            let poses = self.bodies.as_ref().map(Bodies::poses).unwrap_or_default();
            let fields = self.part_fields(Vec::new(), Some(&poses));
            encode(&Value::Map(fields)).unwrap_or_default()
        });
        self.records += u64::from(record.is_some());
        let ran = done.map(|d| (d, self.ran()));
        let size = record.as_ref().map_or(0, |r| r.len() as u64);
        if let Some(m) = &self.measures {
            m.log_waiting.handed(size);
        }
        let _ = self.answers.send(Tick {
            size,
            record,
            inputs: None,
            placed: None,
            replies: Vec::new(),
            started: None,
            handed: None,
            bare: Vec::new(),
            parts: Vec::new(),
            words: 0,
            ran,
            to: None,
        });
    }

    /// A job the edit checker's thread took: outstanding until it is back ([`Clock::edit_job_back`]), or until the
    /// thread ends ([`Event::EditsGone`]).
    fn edit_job_out(&mut self) {
        self.outstanding += 1;
        self.edits_out += 1;
    }

    /// A job back from the edit checker's thread.
    fn edit_job_back(&mut self) {
        self.outstanding = self.outstanding.saturating_sub(1);
        self.edits_out = self.edits_out.saturating_sub(1);
    }

    /// The job of the line that was with the checker's thread is back ([`EditQueue::turn_over`]).
    fn turn_over(&self, turn: Turn) {
        if let Some(q) = &self.edits {
            q.turn_over(turn);
        }
    }

    /// The checker's thread ended: whoever waits in the line for it is refused by name (#10418).
    fn line_gone(&mut self) {
        let line = self
            .edits
            .as_ref()
            .map(|q| std::mem::take(&mut q.turns.borrow_mut().line));
        for w in line.into_iter().flatten() {
            self.map_unasked(w.job);
        }
    }

    /// A check came back (O4: its stamp and queues); kept for the next tick.
    fn checks_back(&mut self, act: Act, checks: Checks) {
        self.outstanding = self.outstanding.saturating_sub(1);
        if let Some(m) = &self.measures {
            let open = Id::new(self.lineage, act.id).and_then(|id| self.open.get_mut(&id));
            m.checked(act.id, open.map(|o| &mut o.stamps));
        }
        self.checked.push((act, checks));
    }

    /// One tick, `n`, at world time `now` (its start), in the trunk's order (the module's list). With measures on,
    /// each phase is timed on the machine's steady clock ([`measures::PHASES`]; O4, K18c).
    /// Lockstep, between ticks: when the edit checker asked for the bodies and the last snapshot point passed unasked,
    /// they are built now as that tick left them, labelled with it (S10). Nothing moves a body between ticks.
    fn offer_asked(&mut self) {
        if let (Some(c), Some(b)) = (&self.edits, &self.bodies)
            && c.walkers.asked()
        {
            let was = c
                .walkers
                .offer_map(b, self.replica.version(), c.offered.get());
            c.done_with(was);
        }
    }

    /// #8822: lockstep, once this tick's copy is published (6) and out (waited for here, as the next tick would wait
    /// for it anyway): its re-checks sent, each pinned to that copy, and the jobs it gave the edit checker sent
    /// ([`EditQueue::held`]), so that each of their waits for "this version or later" meets that copy only. The next
    /// tick runs once all of them are back, so no later copy is out meanwhile. On the live clock, nothing here.
    fn sent_at_end(&mut self) {
        if !self.lockstep {
            return;
        }
        let version = self.replica.version();
        let copy = self.publisher.wait_for(version, PUBLISHED_WAIT);
        for mut act in std::mem::take(&mut self.rechecks) {
            act.recheck = Some(version);
            act.pinned = Some(checkers::Pinned(Arc::clone(&copy)));
            if self.acts.send(act).is_ok() {
                self.outstanding += 1;
            }
        }
        drop(copy);
        self.send_held();
    }

    /// #8822: lockstep, the edit checker's held jobs sent ([`EditQueue::held`]): at a tick's end once its copy is out,
    /// and between ticks, where no copy is published (a job given there, by an event the loop takes as it waits). A
    /// job the checker's thread can no longer take is not coming back: counted back now (it was counted out as it was
    /// held), so the loop does not wait on it.
    fn send_held(&mut self) {
        let lost = self.edits.as_ref().map_or(0, EditQueue::send_held);
        for _ in 0..lost {
            self.edit_job_back();
        }
    }

    /// Where the open time of an act taken in the tick that starts at `now` is counted from (#8614): the newest tick
    /// due by the clock, when this one runs late. A clock behind (a slow start, a held clock thread) runs its owed
    /// ticks back to back, each at its own past start: counted from there, the act's deadline was already behind the
    /// machine's clock, the catch-up passed it in milliseconds, and an act that waits on a check off the clock (a
    /// creator's edit) ended `act.timed-out` before its check could come back. On time it is `now`.
    ///
    /// The clock's reading is an input from outside, so a tick that counts from past its own start says so to the
    /// recorder, once ([`Input::Late`]); a replay in lockstep is given it back ([`Config::late`]) and counts from
    /// the same world time, so the act ends at the same tick.
    fn opened(&mut self, now: Micros) -> Micros {
        let from = self.newest_due.map_or(now, |due| due.max(now));
        if from > now && !self.late_said {
            self.late_said = true;
            self.inputs.push(Input::Late {
                due: u64::try_from(from).unwrap_or(0),
            });
        }
        from
    }

    fn tick(&mut self, n: i64, now: Micros) {
        let on = self.measures.is_some();
        let mark = || on.then(measures::steady_us);
        let mut at = [None; measures::NPHASES + 1];
        at[0] = mark();
        // K5: a checkpoint once enough log has been written since the last, sealed between ticks, here before the
        // tick, and handed to its writer once every record it holds is on the disk (K18c, #5739): it never holds a
        // change the log lacks, and the clock never waits for the log's sync.
        self.checkpoint();
        at[1] = mark();
        self.tick = n;
        // #8614: a replay's tick that ran late live counts its acts' open time from where the live run did.
        self.late_said = false;
        if let Some(e) = self.engine.as_mut() {
            e.work.tick();
            if let Some(left) = self.left_at.as_mut() {
                let n = u64::try_from(n).unwrap_or(0);
                e.replay_left(left.remove(&n).unwrap_or_default());
            }
        }
        if let Some(due) = self.late_at.remove(&n) {
            self.newest_due = Some(due);
        }
        // #9016: where a moving seat or thing stands, for a rise, a board or a leave, is judged by the clock, not at
        // this tick's start when the world runs behind it (`Slots::judged`); read past it, it is this tick's `Late`.
        if let Some(b) = self.bodies.as_mut() {
            b.slots.set_clock(self.newest_due);
            let _ = b.slots.counted_late();
        }
        // A restart finishes prior acceptance, never replays its action or infers physical success (#5911).
        // This follows checkpoint capture and precedes arrivals; replies use the normal tick sync.
        for context in std::mem::take(&mut self.interrupted_setdowns) {
            let answer = self.refused(context.actor, context.sequence, &Refusal {
                name: "act.interrupted",
                detail: "The command was interrupted; physical recovery may continue. Inspect the current world before asking for a new action.".into(),
            });
            self.answered(
                context.key,
                context.sequence,
                Some(context.id),
                None,
                &answer,
                (Vec::new(), Stamps::default()),
            );
        }
        if let Some(r) = self.edits.as_ref().and_then(|c| c.running.as_ref()) {
            r.set(u64::try_from(n).unwrap_or(0));
        }
        // 0. This tick's births (C3) and the intents that waited for them; then what arrived since the last tick, and
        // what a script set for this one, is taken now. The words on the disk as the tick starts are what the
        // directory's notices read by (#4134): in lockstep that is every word queued before it.
        let words_durable = self.text.marks().1;
        // Ended intents' receipt entries go ten minutes after they end (A1-4): nothing reads them once answered.
        let open = &self.open;
        self.receipts.trim(now, |id| open.contains_key(&id));
        self.births(now);
        self.leaves_again(now);
        self.notices(now, words_durable);
        self.tell_states();
        for (bytes, reply, stamps) in std::mem::take(&mut self.pending) {
            self.arrival(&bytes, reply, stamps, now);
        }
        if let Some(due) = self.scheduled.remove(&n) {
            for (bytes, reply) in due {
                self.arrival(&bytes, reply, Stamps::default(), now);
            }
        }
        if let Some(words) = self.scheduled_inputs.remove(&n) {
            self.presence.extend(words);
        }
        self.take_presence(now);
        self.take_withdrawn(now);
        at[2] = mark();
        // #8311: an act a restart found open and that was not sent again before its expiry is never taken again.
        if !self.reopened.is_empty() {
            self.reopened.retain(|_, r| !expired(r.expiry, now));
        }
        if let Some(e) = &self.engine {
            let expired_leaves: Vec<_> = e
                .pending_departures()
                .filter_map(|id| {
                    let o = self.open.get(&id)?;
                    expired(o.expiry, now).then(|| {
                        let why = e.departure_expired(self.replica.tree(), id);
                        (id, o.actor, o.sequence, why)
                    })
                })
                .collect();
            for (id, actor, sequence, why) in expired_leaves {
                self.end(id, |c| match &why {
                    Some(r) => c.refused(actor, sequence, r),
                    None => c.refusal(actor, sequence, "intent.expired"),
                });
            }
        }
        // #11434: a steer whose way is still searched is answered while it waits, with what is known by then.
        if let Some(e) = self.engine.as_ref() {
            let by = now.saturating_add(engine::driven::SAYS);
            e.steers_say(now, |id| self.deadlines.of(id).is_some_and(|due| due <= by));
        }
        // 1. Due timers: acts whose deadline passed. A walk going for one stops in this tick and its end is written
        // by the deadline's name; a sit, a lie or a rise runs to its end, and the act ends with it, as it ended: a body
        // that is seated is never told its act ran out of time. What was only being prepared off the clock is dropped
        // (#9477).
        while let Some(id) = self.deadlines.due(now) {
            let Some(o) = self.open.get(&id) else {
                continue;
            };
            let (actor, sequence, body) = (o.actor, o.sequence, o.body);
            // A leave kept waiting for its safe moment (the fifth order) is answered when it goes through, never by
            // the act's deadline. Its deadline is dropped here, not set again: every held act runs again when what it
            // waits for ends (`Engine::unhold`) or each tick (`Engine::reruns`), and is answered then.
            if self
                .engine
                .as_ref()
                .is_some_and(|e| e.member_leave_pending(self.replica.tree(), id))
            {
                continue;
            }
            // A lift still waiting for its way (0.135 R2) is refused by name; the way, when it comes, is dropped. So is a
            // steer (#4932), which names a next step.
            let steer = self.engine.as_ref().is_some_and(|e| e.steer_waits(id));
            if self.engine.as_mut().is_some_and(|e| e.way_late(id)) {
                self.end(id, |c| match steer {
                    true => c.refused(actor, sequence, &engine::driven::late()),
                    false => c.refusal(actor, sequence, "carry-way-late"),
                });
                continue;
            }
            // #9477: an act's answer and what the world does are one decision. One done in the tick before is answered
            // so in this one. A crew's load already on its way down comes down, so its set-down is answered as done when
            // it rests, never as ended before; held up on its way for [`DOWN_LATE`], it is handed to the world.
            if self.engine_done.contains(&id) {
                continue;
            }
            if self.engine.as_ref().is_some_and(|e| e.coming_down(id)) {
                let until = self.down_late.get(&id).copied();
                if until.is_none_or(|t| now < t) {
                    let until = until.unwrap_or(now.saturating_add(DOWN_LATE));
                    self.down_late.insert(id, until);
                    self.deadlines.open(body, id, until);
                    continue;
                }
                if let Some(e) = self.engine.as_mut() {
                    e.world_sets_down(id);
                }
                let why = Refusal {
                    name: "carry-setting-down",
                    detail: DOWN_LATE_NEXT.to_owned(),
                };
                self.end(id, |c| c.refused(actor, sequence, &why));
                continue;
            }
            // #9477: a form that has sat its body down is no more told it ran out of time than a bare sit is, nor one
            // that is standing it up as its last step. With only the rest of that move to come its run ends with it,
            // within the step's own deadline, and is answered so; with more to do from a seat it took it is left here,
            // and answered as a stop there is: the body is still seated.
            let seated = self.forms.forms.posture(self.replica.tree(), id);
            if seated == Some(true) {
                continue;
            }
            // #10418: nor is one told so that waits for the walkers' next map. Read before what it waits with is let go.
            if let Some(until) = self.waits_for_a_map(id, now) {
                self.run_started(id, until, None, now);
                continue;
            }
            let late = self.late_words(id);
            // #9344: who stands on its walk's line, read before the walk is let go.
            let by = self
                .bodies
                .as_ref()
                .and_then(|b| b.way_closed(self.replica.tree(), body));
            let held = (self.bodies.as_ref()).and_then(|b| b.sit_held_by(self.replica.tree(), id));
            let cut = self.bodies.as_mut().and_then(|b| b.time_out(id));
            // A form's run whose act timed out is left: it ends at its next stable moment (F3). An act still waiting
            // on its body's run (#4187) is left alone, and never starts.
            self.forms.leave(
                self.replica.tree(),
                self.bodies.as_mut(),
                body,
                Some(id),
                now,
            );
            match cut {
                Some(Cut::Stopped) => {
                    self.note(id, MOVE_ENDED, Some(TIMED_OUT), now);
                    let why = Refusal {
                        name: TIMED_OUT,
                        detail: by.map_or_else(
                            || TIMED_OUT_NEXT.to_owned(),
                            |by| format!("its walk had not arrived by the act's deadline: {by}"),
                        ),
                    };
                    self.end(id, |c| c.refused(actor, sequence, &why));
                    continue;
                }
                Some(Cut::Finishing) => continue,
                None => {}
            }
            self.stop_put(id, now);
            let detail = match self.engine.as_mut().is_some_and(|e| e.put_late(id)) {
                true => STILL_LOOKING.to_owned(),
                false if seated.is_some() => LATE_IN_PLACE.to_owned(),
                false => held.unwrap_or_else(|| late.to_owned()),
            };
            let why = Refusal {
                name: match seated {
                    Some(_) => acts::STILL_SEATED,
                    None => TIMED_OUT,
                },
                detail,
            };
            self.end(id, |c| c.refused(actor, sequence, &why));
        }
        // 1. The clock's mapping, when this start applies one (E7b, #3516); then the world node's sky: its timers due
        // in this tick, each at its due time (E6, #3369).
        self.put_clock(now);
        self.fire_sky(now);
        // 1. The kinds the release added since the world's header, defined at this start's first tick (#4954).
        self.put_kinds(now);
        // 1. The world's own paces, on its root, when this start's differ (#8641).
        self.put_paces(now);
        // 1. The world's own rule for its weather, on its root, when this start's differs (#10895).
        self.put_addon(now);
        // 1. What the default body is made of, on the world's root, when this start's differs (#5068).
        self.put_family(now);
        // 1. Where the host puts new Souls, on the world's root, when this start's differs (#6723).
        self.put_point(now);
        // 1. That its tiles are in blocks from here on, in a world its operator has turned (#10197).
        self.put_blocks(now);
        // 1. Loose things' ends due in this tick, each at its due time (F10b, #3476).
        self.fire_loose(now);
        // 1. Who holds a seat with links of its own, read back at a start's first tick, before a body leaves one (#9535).
        if let Some(b) = &self.bodies {
            self.forms.read_ties(self.replica.tree(), b);
        }
        at[3] = mark();
        // 1-3. The bodies' own timers, skills through the host, the controller; then their motion on their nodes.
        self.step_bodies(now);
        self.write_motion(now);
        at[4] = mark();
        // 4. Committed acts: the checks back since the last tick, then the moves taken. In the order the acts were
        // taken (their ids), not the order the checker threads finished them in, which no two runs share (#8788).
        let mut back = std::mem::take(&mut self.checked);
        back.sort_by_key(|(act, _)| act.id);
        for (mut act, checks) in back {
            let Some(id) = Id::new(self.lineage, act.id) else {
                continue;
            };
            // Ended already (its deadline passed): the late check is dropped.
            let Some(o) = self.open.get(&id) else {
                continue;
            };
            let (actor, sequence) = (act.actor, o.sequence);
            if expired(o.expiry, now) {
                self.end(id, |c| c.refusal(actor, sequence, "intent.expired"));
                continue;
            }
            // A described spot is bound here, once; the move then starts with this tick's moves.
            if let Some(s) = act.spot.take() {
                match bind_spot(s, act.body, actor) {
                    Ok(asked) => {
                        if let Some(o) = self.open.get_mut(&id) {
                            o.unheard = true;
                        }
                        self.moving.push((id, asked));
                    }
                    Err(reason) => self.end(id, |c| c.refusal(actor, sequence, &reason)),
                }
                continue;
            }
            if !self.loose.idle() {
                let changes = checks.candidates.iter().flat_map(|c| &c.changes);
                let ends = Ends::unlinking(self.replica.tree(), changes);
                self.unlinked.extend(ends);
            }
            // #3700: the checker read the private marks above the thing outside its read set; a mark committed since
            // still binds, so the candidate this commit would take is asked again on the live tree.
            let soul = match actor {
                Actor::Soul(s) => s,
                _ => act.body,
            };
            let taking = checks.candidates.iter().find(|c| {
                sim::commit::unchanged(&self.replica, &c.reads)
                    && matches!(c.verdict, sim::commit::Verdict::Yes)
            });
            if taking.is_some_and(|c| {
                replica::who_may::kept_from(self.replica.tree(), c.node, (soul, act.body)).is_some()
            }) {
                self.end(id, |c| c.refusal(actor, sequence, "object.private"));
                continue;
            }
            match sim::commit::commit_guarded(&mut self.replica, &checks, now, &self.structure) {
                Outcome::Applied { part, .. } => {
                    self.unsealed = true;
                    self.receipts.index(&part.effects);
                    self.effects.extend(part.effects.iter().cloned());
                    self.keep_part(part);
                    self.end(id, |c| Answer::Receipt {
                        actor,
                        sequence,
                        intent: id,
                        entries: c.receipts.entries(id).to_vec(),
                        names: BTreeMap::new(),
                    });
                }
                Outcome::Recheck { version } => {
                    if let Some(m) = &self.measures {
                        m.left_tick(act.id);
                        m.to_check(act.id, None);
                    }
                    act.recheck = Some(version);
                    // #8822: in lockstep, sent once this tick's copy is out, pinned to that copy (6). Sent now, it
                    // asks for this version or later, which the copy out may meet already or only once this tick's
                    // is published: which one the check reads would be the threads' race.
                    if self.lockstep {
                        self.rechecks.push(act);
                    } else if self.acts.send(act).is_ok() {
                        self.outstanding += 1;
                    }
                }
                Outcome::Refused { reason } => {
                    self.end(id, |c| c.refusal(actor, sequence, &reason));
                }
            }
        }
        // 4b. Checked edits (G1b): committed through `sim::edit`, or refused whole.
        // In a tick that writes no new map of the walkers', what is back with one waits (#10418).
        let kept = match self.ways_first(n) {
            true => self.maps_apart(),
            false => MapsKept::default(),
        };
        self.edits(now);
        self.undos(now);
        self.wears(now);
        // 4c. Set-downs and pick-ups that share one map (#10418), all or none; one that stands no longer goes with the next.
        self.several(&kept.seated, now);
        // 4c. Checked set-downs (#3604): committed with lookups only, or refused by name.
        self.set_downs(&kept.seated, now);
        self.left_put(&kept.seated, now);
        self.helds(now);
        self.crews_parts(now);
        self.owed_maps(now);
        self.maps_kept(kept);
        if let Some(b) = &self.bodies
            && !matches!(&self.last_map, Some((map, _)) if Arc::ptr_eq(map, &b.form_map))
        {
            self.last_map = Some((Arc::clone(&b.form_map), n));
        }
        // #8385: the places of things this tick's commits moved, before a form or a move of this tick reads them.
        self.places_follow();
        self.start_forms(now);
        self.start_moves(now);
        self.holders_there(now);
        self.follow_orders(now);
        self.take_parts(now);
        let failed = self.forms.rule.as_ref().and_then(|r| r.failed());
        self.tell_failed(replica::addons::Question::Act, failed, now);
        self.end_entries(now);
        self.write_forms(now);
        // 4d. Forms' things made where the body stands, asked this tick, to the edit checker's thread (#6520).
        self.makes_out(now);
        // 4. What the tick's acts made loose or kept: its timers, in the same tick (F10b, #3476).
        self.set_loose(now);
        self.set_refills(now);
        // E14b: a body that left the seat or standing place its form put it in, by any act but a form of that same
        // thing, leaves that form's links too, in this tick (a listener who rises is no longer in the lecture's
        // audience; a dancer who steps off the floor is no longer a dancer).
        self.untie(now);
        // The things the world itself moves (#10179), on the ground and among the bodies as the tick leaves them.
        self.roams(now);
        // The doors its walkers go through (#11383), as they stand now.
        self.passes(now);
        // What all of it begins on the things that react (#2853).
        self.set_reactions(now);
        // The bodies as they stand after the tick's steps and starts, for the edit checker (G1d): before the tick's
        // frozen copy (6).
        // The next map the walkers get is looked at on them, and on the ground as this tick leaves it (#10418).
        let next = self.map_turn();
        self.crews_wait(now);
        if let (Some(w), Some(b)) = (&self.walkers, &self.bodies) {
            if next.is_some() || self.owed.waits() {
                w.want();
            }
            let tick = u64::try_from(n).unwrap_or(0);
            let was = w.offer_map(b, self.replica.version(), tick);
            if let Some(c) = &self.edits {
                c.offered.set(tick);
                c.done_with(was);
            }
        }
        if let Some(job) = next {
            self.map_asked(job, now);
        }
        // The rows of kept leaves whose requests ended, cleared in this tick's part with their answers.
        for id in std::mem::take(&mut self.ended_leaves) {
            let cleared = match self.engine.as_mut() {
                Some(e) => e.kept_leave_ended(self.replica.tree(), id, now),
                None => Vec::new(),
            };
            if !cleared.is_empty()
                && let Err(r) = self.commit_forms(cleared)
            {
                eprintln!("worldd: an ended leave's row was not cleared: {r}");
            }
        }
        at[5] = mark();
        tilt::advance(&mut self.turns.0, &mut self.turns.1, &self.effects);
        remember_orders(&mut self.order_records, &self.effects);
        // #8354: the parts this tick's effects turned, which the page draws turning for a while after.
        self.forms.turned(self.replica.tree(), &self.effects, now);
        if let Some(b) = &mut self.bodies {
            self.forms.locks(self.replica.tree(), b);
        }
        // #9464: the loads this start left held and those seen since to be quick to set down, so a replay does the same
        // at the same ticks with neither the note, this build nor a trial.
        for (crew, left) in self.engine.iter_mut().flat_map(|e| e.left_now.drain(..)) {
            self.inputs.push(Input::Edit {
                by: crew,
                node: crew,
                field: sim::activity::carry::F_LEFT_HELD,
                to: left,
            });
        }
        // #8305: a wait the engine counted from past this tick's start read the clock as an act's open time does
        // (`opened`): the same `Late` input, once a tick, in a live run and its replay alike.
        if let Some(due) = self.engine.as_mut().and_then(|e| e.counted_late.take())
            && !self.late_said
        {
            self.late_said = true;
            self.inputs.push(Input::Late {
                due: u64::try_from(due).unwrap_or(0),
            });
        }
        // #9016: and so did a judgement of where a moving seat or thing stands (`Slots::judged`).
        if let Some(due) = self.bodies.as_mut().and_then(|b| b.slots.counted_late())
            && !self.late_said
        {
            self.late_said = true;
            self.inputs.push(Input::Late {
                due: u64::try_from(due).unwrap_or(0),
            });
        }
        // 5. The tick's input record, then its part: effects, answers, the bodies that moved, the tick, the state.
        for i in &self.inputs {
            if let Input::Intent { id, soul, .. } = i {
                self.taken.insert(*soul, (*id, self.tick));
            }
        }
        let oldest = self.listed.values().map(|(.., l)| l.blocked).min();
        let bodies = self.bodies.as_ref();
        keep_taken(&mut self.taken, oldest, |b| {
            bodies.is_some_and(|x| x.runner.controller.body(b).is_some())
        });
        let inputs = match std::mem::take(&mut self.inputs) {
            i if i.is_empty() => None,
            i => recorder::record(u64::try_from(n).unwrap_or(0), &i).ok(),
        };
        let (moved, poses) = self
            .bodies
            .as_mut()
            .map(Bodies::moved_and_poses)
            .unwrap_or_default();
        // #9150: who hears is measured from where a body in a place is, which the log does not say.
        let placed = crate::views::placed::measured(&self.effects).then(|| {
            let engine = self.engine.as_ref();
            let points = engine.map(Engine::slot_points);
            let bodies = self.bodies.iter().flat_map(|b| b.runner.controller.ids());
            let at = self.placed.read(
                self.replica.tree(),
                bodies,
                engine.map(Engine::place_entries).as_ref(),
                points.as_deref(),
                now,
            );
            let round = self.bodies.as_ref().map(|b| b.rounds(&self.effects));
            (at, round.unwrap_or_default())
        });
        let states = self.stated.is_none_or(|at| n - at >= self.state_every);
        let asks = (self.bodies.as_ref()).map(|b| b.unstuck.ladder.asks(&b.runner));
        let asks = asks.unwrap_or_default();
        let asked = crate::unstick::asks_changed(&self.asks, &asks);
        self.asks = asks;
        let says = !self.rows.is_empty()
            || asked.is_some()
            || !self.effects.is_empty()
            || !moved.is_empty()
            || !self.new_setdown_answers.is_empty()
            || (states && self.unstated);
        let record = says.then(|| {
            // #8311: the acts taken since the last part and still open. They wait for a part written for its own
            // sake, so they cost no record: what an act does is logged in a part, which then carries the act first.
            let opened: Vec<Value> = std::mem::take(&mut self.new_opened)
                .iter()
                .filter_map(|id| self.opened.get(id).map(Reopened::to_value))
                .collect();
            let moved = moved
                .iter()
                .map(|(id, p, s, on, from)| match on {
                    Some(on) => bodies::row_on(*id, p, *on),
                    None => bodies::row_from(*id, p, *s, *from),
                })
                .collect();
            let mut fields = self.part_fields(moved, states.then_some(&poses[..]));
            if !self.new_setdown_answers.is_empty() {
                fields.insert(
                    PENDING_SETDOWNS,
                    Value::Array(
                        std::mem::take(&mut self.new_setdown_answers)
                            .iter()
                            .map(SetDownAnswer::to_value)
                            .collect(),
                    ),
                );
            }
            if !opened.is_empty() {
                fields.insert(OPENED, Value::Array(opened));
            }
            fields.extend(asked.map(|asked| (ASKS, asked)));
            encode(&Value::Map(fields)).unwrap_or_default()
        });
        // The next tick's writes start with a whole record's room.
        sim::commit::open_room(sim::commit::TICK_PARTS_MOST);
        if record.is_some() {
            self.unsealed = true;
        }
        at[6] = mark();
        // #8385: and of things the tick's later commits moved (a form's, a landing set down on the clock).
        self.places_follow();
        self.places_followed = 0;
        self.owe_maps(now);
        // 6. The frozen copy, for the checkers and readers.
        let parts = std::mem::take(&mut self.parts);
        if !parts.is_empty() {
            self.note_entry_ends(&parts);
            if self.roots.is_some() {
                self.seal();
                let root = self.replica.tree().node(self.replica.tree().root());
                let hash = root.and_then(|n| n.sealed()).map(|h| h.to_bytes());
                let hex: String = hash
                    .unwrap_or_default()
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect();
                let line = format!("{} {hex}\n", self.replica.version());
                if let Some(f) = self.roots.as_mut() {
                    let _ = f.write_all(line.as_bytes());
                }
            }
            #[cfg(test)]
            if let Some((tick, pause)) = self.hold_publish
                && tick == n
            {
                thread::sleep(pause);
            }
            self.publisher.publish(parts.clone());
            measures::FROZEN_KEPT.store(
                self.publisher.counts().kept,
                std::sync::atomic::Ordering::Relaxed,
            );
        }
        self.sent_at_end();
        // 7. The answers thread appends, syncs, hands the synced tick to the view tier, then answers.
        let replies = std::mem::take(&mut self.replies);
        let bytes = inputs.as_ref().map_or(0, Vec::len) + record.as_ref().map_or(0, Vec::len);
        let written = u64::from(inputs.is_some()) + u64::from(record.is_some());
        let handed = mark();
        // Framed now, with the tick's last version: every answer of the tick carries that version or an older one.
        let version = self.version();
        let progress: Vec<_> = std::mem::take(&mut self.progress)
            .into_iter()
            .map(|(id, to, actor, sequence, left, expected)| {
                (to, progress(&version, actor, sequence, id, left, expected))
            })
            .collect();
        if written > 0 || !replies.is_empty() || !progress.is_empty() || !parts.is_empty() {
            // While the log is behind (a tick still waits for the disk), this one will wait too: it holds its bytes
            // exactly, not an encoder's room to grow (#5707). A tick the log keeps up with skips the realloc.
            let (mut inputs, mut record) = (inputs, record);
            let behind = self
                .measures
                .as_ref()
                .is_some_and(|m| m.log_waiting.ticks() > 0);
            if behind {
                for b in [&mut inputs, &mut record].into_iter().flatten() {
                    b.shrink_to_fit();
                }
            }
            let parts: Vec<Vec<u8>> = parts.iter().map(|p| p.stored().to_vec()).collect();
            let size = bytes
                + parts.iter().map(Vec::len).sum::<usize>()
                + replies.iter().map(|r| r.1.len()).sum::<usize>()
                + progress.iter().map(|p| p.1.len()).sum::<usize>();
            let size = u64::try_from(size).unwrap_or(u64::MAX);
            if let Some(m) = &self.measures {
                m.log_waiting.handed(size);
            }
            let _ = self.answers.send(Tick {
                inputs,
                record,
                placed,
                replies,
                started: at[0],
                handed,
                bare: progress,
                parts,
                words: self.text.marks().0,
                ran: None,
                size,
                to: Some(handed_after(now)),
            });
        }
        self.records += written;
        self.since += bytes as u64;
        at[7] = mark();
        // 8. A slice of the auditor: faults named, nothing repaired, the clock never stopped.
        // A seat of several places (E16) holds its `most` bodies; a thing slot its entry's `most` things, as its slots
        // field says (#7748: a line's linens, a shelf's books; #7893); every other slot one.
        let slots = self.bodies.as_ref().map(|b| &b.slots);
        let tree = self.replica.tree();
        let most = |thing: Id, slot: u64| {
            let of_places = slots
                .and_then(|s| s.place_in(thing, slot))
                .map(|p| usize::try_from(p.most()).unwrap_or(usize::MAX));
            let things = || {
                let node = tree.node(tree.handle(thing)?)?;
                let m = sim::ground::scene::slot_most(
                    node.fields().get(&sim::ground::scene::F_SLOTS)?,
                    slot,
                )?;
                Some(usize::try_from(m).unwrap_or(usize::MAX))
            };
            of_places.or_else(things).unwrap_or(1)
        };
        // The slice stops at AUDIT_TIME, and its faults are printed on the auditor's own thread (#3422): one write to
        // a loaded stderr blocked for 300 ms. The clock only queues a line, and drops and counts one with no room.
        let until = Instant::now() + AUDIT_TIME;
        let mut cut = false;
        let slice = self
            .auditor
            .slice_within(self.replica.tree(), self.audit, &most, &mut || {
                cut = Instant::now() >= until;
                cut
            });
        AUDIT.slice(cut, self.auditor.passes);
        self.faults += slice.faults.len() as u64;
        // souls#7956: a fault that stands is said once a pass, counted, not once a node a pass
        self.tally.add(&slice.faults);
        if slice.pass_ended {
            for c in self.tally.end() {
                match self.audit_out.try_send((self.auditor.passes, c)) {
                    Ok(()) => AUDIT.sent(),
                    Err(_) => AUDIT.dropped(),
                }
            }
        }
        at[8] = mark();
        if let Some(m) = &self.measures {
            // The Souls embodied now, for `health.json` (the home page's count, 26 Nov): off the tick's phases.
            m.souls(self.life.as_ref().map(|l| l.life.embodied().count()));
            let mut phases = [0; measures::NPHASES];
            for (i, p) in phases.iter_mut().enumerate() {
                if let (Some(a), Some(b)) = (at[i], at[i + 1]) {
                    *p = b.saturating_sub(a);
                }
            }
            m.tick(phases);
        }
    }

    /// K5's checkpoint, when due and the log is on the disk up to every record handed to it (K18c, #3176): the
    /// tree, where the log resumes (K4b) and what a restart needs besides the tree ([`Carry`], in the root's seed).
    /// Nothing in hand (O2, 0.133 S3b): no intent queued or open, no act forming or checking, no body moving for one.
    /// A form's own timers outlive no act, so an open act covers them.
    fn still(&self) -> bool {
        self.pending.is_empty()
            && self.scheduled.is_empty()
            && self.outstanding == 0
            && !self.edits.as_ref().is_some_and(|q| q.maps_asked().1)
            && self.open.is_empty()
            && self.in_flight.is_empty()
            && self.moving.is_empty()
            && self.walks.is_empty()
            && self.forming.is_empty()
            && self.engine_acts.is_empty()
            && self.inputs.is_empty()
            && self.presence.is_empty()
            && self.scheduled_inputs.is_empty()
            // #11928: nor before the log holds the state it sleeps with.
            && !self.unstated
            // #5378: a Soul away is freed on time, never after a sleep that forgot it (at most two minutes awake).
            && self.away.next_due().is_none()
            // #7320: a withdrawn kind's live activity is let go before the world sleeps.
            && self.engine.as_ref().is_none_or(|e| !e.withdrawing())
            // #4932: nor while anything is driven: it looks where it goes at every tick.
            && self.engine.as_ref().is_none_or(|e| !e.driving())
            && self.bodies.as_ref().is_none_or(|b| !b.slots.any_put_down())
            // #10182: nor while what goes from stop to stop could come to a body that stands on its way.
            && self.engine.as_ref().zip(self.bodies.as_ref()).is_none_or(|(e, b)| {
                let live = self.replica.tree();
                !e.lines_awake(
                    live,
                    (&b.runner.controller, &b.slots),
                    b.town.ground,
                    &|body, now| self.away.is_gone(acts::soul_of(live, body), now),
                )
            })
            // #7408: a landing judged off the clock is answered, and the load goes down, before the world sleeps.
            && self.seated.is_empty()
            && self.engine.as_ref().is_none_or(|e| !e.landing_judged())
            // #9493: an accepted leave that waits for its load is done first, or its time is over (LEAVE_WAITS_MOST).
            && self.leaves_waiting.is_empty()
            && self.bodies.as_ref().is_none_or(Bodies::still)
    }

    /// #5378 (T8 of #5269): the gateway's words of whose clients are connected since the last tick, each recorded as
    /// an input and taken ([`crate::away::Away::apply`]); then each Soul whose client has been away
    /// [`crate::away::GONE_AFTER`] leaves its activities ([`Engine::gone`], a membership change only, all on one copy
    /// of the tree); one holding a part alone is asked again when its crew changes ([`Engine::kept_changed`]), one
    /// refused for a passing reason (a part on its way up) shortly ([`crate::away::AGAIN`]).
    /// #7320: each live activity of a kind withdrawn at a commit ends, its members let go as their leaves would
    /// ([`Engine::withdraw_members`]).
    fn take_withdrawn(&mut self, now: Micros) {
        let (Some(e), Some(b)) = (self.engine.as_mut(), self.bodies.as_mut()) else {
            return;
        };
        if e.withdrawing() {
            e.withdraw_members(self.replica.tree(), &mut b.runner.controller, now);
        }
    }

    fn take_presence(&mut self, now: Micros) {
        // #10926: the newest tick due, as `opened` has it: what loading took and the ticks owed are over by then.
        let newest = self.newest_due.map_or(now, |due| due.max(now));
        self.away.begins(now, newest);
        let mut told = false;
        for i in std::mem::take(&mut self.presence) {
            let embodied: Vec<Id> = self
                .life
                .as_ref()
                .map(|l| l.life.embodied().map(|(soul, _)| soul).collect())
                .unwrap_or_default();
            let i = self.away.resolve(i, embodied);
            self.away.apply(&i, now);
            self.inputs.push(i);
            told = true;
        }
        let (Some(e), Some(b)) = (self.engine.as_mut(), self.bodies.as_mut()) else {
            return;
        };
        let away = &self.away;
        if told {
            e.kept_retain(|soul| away.since(soul));
        }
        // Due to leave now, and those holding a part alone whose crew changed since (still away since then).
        let tree = self.replica.tree();
        let mut leaving = self.away.leaving(now);
        // #10926: after a restart one who is left alone at a part it holds has the whole time again: nobody waits for it.
        leaving.retain(|&(soul, _)| {
            let body = self.life.as_ref().map_or(Some(soul), |l| {
                let log = || body_in_log(tree, soul).map(|b| b.0);
                l.life.body_of(soul).or_else(log)
            });
            let holds = !self.away.is_gone(soul, now) && body.is_some_and(|b| holds_alone(tree, b));
            if holds {
                self.away.leaves_with_place(soul);
            }
            !holds
        });
        let changed = e.kept_changed();
        leaving.extend(&changed);
        if !leaving.is_empty() {
            for soul in e.gone(tree, &mut b.runner.controller, &leaving, now) {
                self.away.leaves_again(soul, now);
            }
        }
        // And those whose place is another's to take by now.
        let mut gone = self.away.gone(now);
        gone.extend(changed.iter().filter(|g| self.away.is_gone(g.0, now)));
        if gone.is_empty() {
            return;
        }
        // One who has not been back since the world started has its body in the log only.
        if let Some(l) = self.life.as_mut() {
            for &(soul, _) in &gone {
                if l.life.body_of(soul).is_none() {
                    takes_back(&mut l.life, tree, soul);
                }
            }
        }
        // #5759, #5774: one seated by a form on another thing's seat (a lecture's listener, not a sleeper in its own tent),
        // or held standing in a standing slot a form handed it into (a speaker at its lectern), stands up; the form's
        // links end with the seat ([`crate::acts::Acts::untie`]). Other moves its start committed are answered as any
        // start's.
        let mut started = Vec::new();
        for &(soul, _) in &gone {
            let body = self
                .life
                .as_ref()
                .map_or(Some(soul), |l| l.life.body_of(soul));
            // #10926: one who drives what goes from stop to stop keeps their place until that stands at a stop, and is then
            // stood up beside it, so that another can drive. Asked again until they are off.
            if let Some(body) = body
                && let Some(idle) = e.wheel_idle(&b.slots, body)
            {
                if idle {
                    started.extend(b.stand_away(self.replica.tree(), body));
                }
                self.away.again(soul, now);
            }
            // #9143: one who has gone holds no place in a line for a role: those behind it move up.
            if let Some(body) = body {
                crate::orders::gone(b, body, now);
            }
            if let Some(body) = body
                && self
                    .forms
                    .still_seated(self.replica.tree(), Some(&*b), body)
                && self.forms.stands_when_away(self.replica.tree(), body)
            {
                self.forms.stood_away(body);
                started.extend(b.stand_away(self.replica.tree(), body));
                // #12211: with no free ground beside it, or its thing in somebody's hands, it keeps its seat and is
                // asked again later; once off it, that finds nothing to do.
                self.away.later(soul, now);
            } else if let Some(body) = body
                && (self.forms.held_near(self.replica.tree(), Some(&*b), body)
                    || self.forms.held_about(body))
            {
                // #7943: a near role's member standing off its seat has nothing to stand up from: its links end as
                // the seated one's do (`Acts::untie`, stood up as away), so its place is not held by one who has gone.
                self.forms.stood_away(body);
            }
        }
        self.answer_started(started, now);
        // #6485: one holding a link its thing's own leave passes on (a turn) is taken out of that thing as the leave
        // takes it out, the turn going to the next member ([`crate::acts::Acts::away_leaves`]): a dropped agent holds
        // up no round.
        for &(soul, since) in &gone {
            let body = self
                .life
                .as_ref()
                .map_or(Some(soul), |l| l.life.body_of(soul))
                .unwrap_or(soul);
            let out = self
                .forms
                .away_leaves(self.replica.tree(), soul, body, since, now);
            // #7028: a leave the world refuses to write is named and asked again shortly, so the turn is not left
            // with one who has gone; refused too often, the next ask only takes its links down.
            if !out.is_empty() {
                let written = self.try_own(out);
                self.forms
                    .away_leave_answered(&mut self.away, soul, since, now, written);
            }
        }
    }

    /// The earliest due time over the world's due lists (O2): the sky's, the bodies' (moves and the wind-down), the
    /// activities', the loose things' ends and the forms' timers (#3991: a bell's fade, a planter's next stage).
    fn next_due(&self) -> Option<Micros> {
        [
            self.sky.as_ref().and_then(|h| h.due.next_due()),
            self.bodies.as_ref().and_then(Bodies::next_due),
            self.engine.as_ref().and_then(Engine::next_due),
            self.loose.next_due(),
            self.forms.next_due(),
            self.away.next_due(),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    fn checkpoint(&mut self) {
        let at = self.durable.at();
        self.turned(at.record);
        let Some(c) = self.checkpoints.as_mut() else {
            return;
        };
        // #5739: one sealed while the log was behind is handed to the writer once the log is on the disk up to its
        // record; until then the log after it counts toward the next.
        if let Some(u) = self.unsynced.take() {
            if at.record < u.record || c.hand_held() {
                self.unsynced = Some(u);
                return;
            }
            u.hand(c);
        }
        c.appended(std::mem::take(&mut self.since));
        // #8770: nor one while the last is still being written: the log after it counts toward the next here too.
        if !c.due() || c.busy() {
            return;
        }
        let mut carry = Carry::of(
            &self.sequences,
            self.next_intent,
            self.bodies.as_ref().map(Bodies::placed).unwrap_or_default(),
            self.tick,
            &self.order_records,
            &(self.bodies.iter())
                .flat_map(|b| b.wind.carried())
                .chain(crate::unstick::asks_kept(&self.asks, 0))
                .collect::<Vec<_>>(),
        );
        carry.away = Some(self.away.to_value());
        carry.turns = self.turns.clone();
        carry.pending_setdowns = self.pending_setdowns.values().cloned().collect();
        carry.opened = self
            .opened
            .values()
            .chain(self.reopened.values())
            .cloned()
            .collect();
        carry.held = self
            .bodies
            .as_ref()
            .map(Bodies::held_from)
            .unwrap_or_default();
        let version = Version {
            lineage: self.lineage,
            zone: self.zone,
            epoch: self.epoch,
            sequence: self.replica.version(),
        };
        let minter = Minter::at(self.lineage, self.next_intent);
        let Some(c) = self.checkpoints.as_mut() else {
            return;
        };
        // One seal for both: what the roots file's seals hashed since the last checkpoint, then what changed after.
        let mut sealed = match self.replica.seal() {
            Ok(sealed) => sealed,
            Err(e) => return not_taken(&e),
        };
        self.unsealed = false;
        let mut nodes = std::mem::take(&mut self.fresh);
        nodes.append(&mut sealed.nodes);
        sealed.nodes = nodes;
        let u = Unsynced {
            sealed,
            version,
            record: self.records,
            at,
            minter,
            carry: carry.to_bytes(),
        };
        // K18c: it never holds a change the log lacks. The log behind (a sync slower than a tick under steady load
        // is behind at every tick's start), it is held, never waited for: the clock never waits on the disk (#5739).
        if at.record < self.records || c.hand_held() {
            self.unsynced = Some(u);
        } else {
            u.hand(c);
        }
    }

    fn ran(&mut self) -> Ran {
        let panicked = self
            .bodies
            .as_ref()
            .map_or(0, |b| b.runner.units.ended.len() as u64);
        let mut seated: Vec<(Id, Id)> = self
            .bodies
            .as_ref()
            .map(|b| {
                b.slots
                    .seated()
                    .into_iter()
                    .map(|(b, t, _)| (b, t))
                    .collect()
            })
            .unwrap_or_default();
        seated.sort();
        Ran {
            tick: self.tick,
            state: self.state(),
            faults: self.faults,
            panicked,
            seated,
            searched: self.bodies.as_ref().map_or(0, Bodies::searched),
            ways_kept: self.engine.as_ref().map_or((0, 0), Engine::ways_kept),
            still: self.still(),
            due: [
                self.engine.as_ref().and_then(Engine::next_due),
                self.loose.next_due(),
                self.forms.next_due(),
            ]
            .into_iter()
            .flatten()
            .min(),
            answered: Vec::new(),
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

/// The mappings a start applies, and the one in force, for its first tick to write (E7b).
type Publish = (Vec<Mapping>, Mapping);

/// A part's check, seen by a debug build's test ([`Config::test_part_checked`]).
#[cfg(any(test, debug_assertions))]
type PartCheckHook = Box<dyn Fn(&crate::assembly::Ready, bool) + Send>;

/// Called before the place classes judged again are answered ([`Config::test_places_judged`]).
#[cfg(any(test, debug_assertions))]
type PlacesJudgedHook = Box<dyn Fn() + Send>;

/// Called as a set-down is planned ([`Config::test_set_down_planned`]).
#[cfg(any(test, debug_assertions))]
type SetDownPlannedHook = Box<dyn Fn() + Send>;

#[cfg(any(test, debug_assertions))]
fn part_maps_prepared(checked: &Result<Option<PartMaps>, crate::setdown::PartRefusal>) -> bool {
    matches!(checked, Ok(Some(part)) if part.maps.is_some())
}

/// The world's time line at a start (E7b, #3516): the first mapping (world time is real time), then each the log
/// holds; with a rate (`Config::rate`), a new mapping at real time `real0` when the last one's rate differs, on its
/// line, so world time does not jump. Gives the line, the mapping in force, and what the first tick writes: the
/// mappings this start applies, and the one in force, when either is new or the root's fields do not hold it.
/// The last mapping the world logged (E7b), if any.
fn logged_mapping(world: &Replica) -> Option<Mapping> {
    world.tree().time().iter().rev().find_map(|t| match t {
        TimeEffect::Mapping(m) => Some(*m),
        _ => None,
    })
}

fn timeline(
    world: &Replica,
    rate: Option<(i64, i64)>,
    real0: Micros,
    tick_us: Micros,
) -> R<(Timeline, Mapping, Option<Publish>)> {
    let first = Mapping::new(0, 0, 1, 1).map_err(time)?;
    let start = |m| -> R<Timeline> {
        let ticks = TickRate::new(0, 0, 1_000_000 / tick_us).map_err(time)?;
        Timeline::start(m, ticks, Tempo::per_minute(0, 0, 120).map_err(time)?).map_err(time)
    };
    let Some((num, den)) = rate else {
        return Ok((start(first)?, first, None));
    };
    let tree = world.tree();
    let logged: Vec<Mapping> = tree
        .time()
        .iter()
        .filter_map(|t| match t {
            TimeEffect::Mapping(m) => Some(*m),
            _ => None,
        })
        .collect();
    let mut line = start(logged.first().copied().unwrap_or(first))?;
    for m in logged.iter().skip(1) {
        line.apply(TimeEffect::Mapping(*m), m.world_us)
            .map_err(time)?;
    }
    let mut last = logged.last().copied().unwrap_or(first);
    let mut applied = if logged.is_empty() {
        vec![first]
    } else {
        Vec::new()
    };
    if last.rate() != Mapping::new(0, 0, num, den).map_err(time)?.rate() {
        let m = Mapping::new(last.world_at(real0).map_err(time)?, real0, num, den).map_err(time)?;
        line.apply(TimeEffect::Mapping(m), m.world_us)
            .map_err(time)?;
        applied.push(m);
        last = m;
    }
    let held = tree
        .node(tree.root())
        .and_then(|n| Mapping::from_fields(n.fields()));
    let publish = (!applied.is_empty() || held != Some(last)).then_some((applied, last));
    Ok((line, last, publish))
}

/// #7309: the thread that writes the served activities (`activities.json` at `path`) from the start's `entries`, the
/// creator's definitions and the activity kinds the clock sends; when several wait, only the newest is written.
/// Reading the move library and the entries takes about a tenth of a second, which never runs on the clock thread.
fn served_writer(
    (path, entries): (PathBuf, Entries),
) -> std::sync::mpsc::Sender<(Entries, Vec<replica::activity::ActivityKind>)> {
    let (tx, rx) = std::sync::mpsc::channel::<(Entries, Vec<replica::activity::ActivityKind>)>();
    let spawned = thread::Builder::new()
        .name("served-activities".into())
        .spawn(move || {
            while let Ok(mut next) = rx.recv() {
                while let Ok(newer) = rx.try_recv() {
                    next = newer;
                }
                let (definitions, kinds) = next;
                let all = [entries.as_slice(), definitions.as_slice()].concat();
                let moves = crate::moves::library().unwrap_or_default();
                let served = crate::activity_kinds::served_activities(&all, &kinds, &moves);
                let tmp = path.with_extension("json.tmp");
                if let Err(e) = std::fs::write(&tmp, served.to_json())
                    .and_then(|()| std::fs::rename(&tmp, &path))
                {
                    eprintln!("worldd: the activities were not served again: {e}");
                }
            }
        });
    if let Err(e) = spawned {
        eprintln!("worldd: the activities' writer did not start: {e}");
    }
    tx
}

/// Opens the log in `storage`, replays it onto `world` (the world as built, before any record), and starts the
/// clock, answers and checker threads. The bodies are made where the log last had them, standing or seated, and the
/// ticker resumes after the last tick logged.
///
/// With [`Config::checkpoints`], a restart starts from the newest checkpoint that verifies (K5): its tree and its
/// carry ([`Carry`]: kept answers, the next intent id, the bodies, the tick), with the log opened at the checkpoint's
/// durable place (K4b) and only the records after it replayed ([`World::restart`] says how many).
pub fn start<S: Storage + 'static>(
    mut world: Replica,
    mut rules: Rules,
    storage: S,
    mut cfg: Config,
) -> R<World> {
    let restored = match (&cfg.checkpoints, cfg.restoring.take()) {
        (Some(_), Some(read)) => read,
        (Some((dir, _)), None) if dir.exists() => restore(dir)?,
        _ => None,
    };
    for (name, why) in restored.iter().flat_map(|r| &r.rejected) {
        eprintln!("worldd: checkpoint {name} passed over: {why}");
    }
    let (log, found) = Log::open_at(
        storage,
        cfg.epoch,
        restored.as_ref().and_then(|r| r.root.log),
    )?;
    let mut sequences = Sequences::default();
    let mut receipts = Receipts::default();
    let mut next_intent = 1;
    let mut pending_setdowns = BTreeMap::new();
    // #8311: the acts taken and not answered as the log stands, by key and sequence ([`Reopened`]).
    let mut reopened: BTreeMap<(Vec<u8>, u64), Reopened> = BTreeMap::new();
    let mut answered_ids = BTreeSet::new();
    let mut placed = Placed::new();
    let mut held = HeldFrom::new();
    let mut last = None;
    let mut restart = Restart::default();
    let mut blobs = Blobs::default();
    let mut turns = LiftHistory::default();
    let mut order_records = Vec::new();
    // Who was asked to step out of whose room and has not yet.
    let (mut asks, mut asks_at) = (sim::unstick::Asks::new(), None);
    // B16: the wind-down's records and the Souls' acts replayed, to rebuild it.
    let mut wind_records: Vec<Effect> = Vec::new();
    // And what was done in the joint activities.
    let mut taking_part = crate::taking_part::TakingPart::default();
    // S6: when the wind-down began counting the bodies no record names, if a checkpoint carries it, and when each body
    // born in the log after the checkpoint was born (counted from then, not from the first start).
    let mut carried_since: Option<i64> = None;
    // #5378: whose clients were away as the checkpoint carried it, and the log's presence words after it.
    let mut carried_away: Option<Value> = None;
    let mut presence_log: Vec<(u64, Input)> = Vec::new();
    let mut births: BTreeMap<Id, Micros> = BTreeMap::new();
    // A compacted log (#3837) holds no records before its cut: only a checkpoint at or after it can start the world.
    let held_from = found.first;
    if held_from > restored.as_ref().map_or(0, |r| r.root.record) {
        return Err(Refusal {
            name: "log-compacted-past-checkpoint",
            detail: format!(
                "the log is kept from record {held_from}, and no checkpoint that verifies starts there or later"
            ),
        });
    }
    let records: &[Vec<u8>] = match restored {
        Some(r) => {
            let logged = found.first + found.records.len() as u64;
            if logged < r.root.record {
                // Not by K18c's rule (a checkpoint waits for the log's sync), but a log cut short by hand would.
                eprintln!(
                    "worldd: checkpoint at record {} is past the log's end ({logged}): its tree is kept",
                    r.root.record
                );
            }
            // #5983: the carried kinds stand beside the tree, not in the checkpoint: kept from the world it replaces.
            let carried = world.tree().carried_kinds().clone();
            world = Replica::restored(world.header().clone(), r.tree, r.root.version.sequence);
            world.tree_for_seal().set_carried_kinds(carried);
            if let Some(c) = Carry::read(&r.root.seed)? {
                for (actor, last_seq, kept) in c.sequences {
                    sequences.restore(&actor, last_seq, kept);
                }
                next_intent = c.next_intent.max(1);
                for e in c.pending_unread {
                    set_aside(&mut restart, Err(e));
                }
                for r in c.opened {
                    reopened.insert((r.key.clone(), r.sequence), r);
                }
                turns = c.turns;
                for context in c.pending_setdowns {
                    let added = add_setdown_answer(
                        &mut pending_setdowns,
                        context,
                        cfg.lineage,
                        next_intent,
                    );
                    set_aside(&mut restart, added);
                }
                placed = c.placed;
                held = c.held;
                if !c.orders.is_empty() {
                    let v = Value::Map(BTreeMap::from([
                        (1, Value::Bytes(world.header().hash().to_bytes())),
                        (2, Value::Array(c.orders)),
                    ]));
                    let bytes = encode(&v).map_err(|e| Refusal {
                        name: "encoding",
                        detail: e.to_string(),
                    })?;
                    order_records = Part::read(&bytes)?.effects;
                }
                last = (c.tick >= 0).then_some(c.tick);
                // S6: the wind-down as it was, before the records after the checkpoint.
                if !c.wind.is_empty() {
                    wind_records = carried_effects(world.header(), c.wind)?;
                    (asks, asks_at) = (crate::unstick::asks_carried(&wind_records), last);
                }
                carried_since = c.wind_since;
                carried_away = c.away;
            }
            restart.checkpoint = Some(r.root.record);
            blobs = r.blobs;
            found.after(r.root.record)
        }
        None => &found.records,
    };
    restart.read = records.len() as u64;
    let first = found.first + (found.records.len() - records.len()) as u64;
    for (n, record) in (first..).zip(records) {
        // The recorder's input records are what the world was handed, not what it did (K12): passed by, but for the
        // presence words (#5378), which rebuild whose clients are away below.
        if recorder::is_input(record) {
            if let Ok((tick, inputs)) = recorder::read(record) {
                // #5911: an intent the world was handed reserved its id, answered or not: a restart never mints it again.
                for input in &inputs {
                    if let Input::Intent { id, .. } = input
                        && id.scope() == cfg.lineage
                    {
                        next_intent = next_intent.max(id.counter() + 1);
                    }
                }
                presence_log.extend(
                    inputs
                        .into_iter()
                        .filter(|i| matches!(i, Input::Presence { .. }))
                        .map(|i| (tick, i)),
                );
            }
            continue;
        }
        // A record its reader refuses stops the restart, named with its place; the log is kept as written (#3765).
        let part = Part::read(record).map_err(|r| Refusal {
            name: "log-record-unreadable",
            detail: format!(
                "record {n} of the log: {r}; the log is kept as written, nothing is dropped or repaired"
            ),
        })?;
        if !part.effects.is_empty() {
            turns.replay(world.tree(), &part);
            world.apply(&part)?;
            let silent_from = taking_part.reads(world.tree(), &part).into_iter();
            wind_records.extend(silent_from.map(|(b, at)| skills::wind_down::part_taken(b, at)));
        }
        restart.applied += 1;
        if let Some(value) = part.rest.get(&PENDING_SETDOWNS) {
            for context in read_each_setdown(&mut restart, value) {
                let added =
                    add_setdown_answer(&mut pending_setdowns, context, cfg.lineage, next_intent);
                set_aside(&mut restart, added);
            }
        }
        if let Some(value) = part.rest.get(&OPENED) {
            for r in read_each_opened(&mut restart, value) {
                reopened.insert((r.key.clone(), r.sequence), r);
            }
        }
        receipts.index(&part.effects);
        remember_orders(&mut order_records, &part.effects);
        wind_records.extend(
            part.effects
                .iter()
                .filter(|e| {
                    matches!(e.envelope.actor, Actor::Soul(_))
                        || skills::wind_down::read(e).is_some()
                })
                .cloned(),
        );
        for e in &part.effects {
            if let Body::Changes(cs) = &e.body {
                for c in cs {
                    if let Change::Create { node, kind, .. } = &c.change
                        && replica::world_model::plain(kind.as_str()) == "souls:body"
                    {
                        births.insert(*node, e.envelope.at);
                    }
                }
            }
        }
        read_back(&part, &mut placed, &mut held, &mut last);
        if let Some(change) = part.rest.get(&ASKS) {
            crate::unstick::asks_read(&mut asks, change);
            asks_at = last;
        }
        // Nodes an edit placed took their ids on the intents' counter (G1b): never give one out again.
        for e in &part.effects {
            if let Body::Changes(cs) = &e.body {
                for c in cs {
                    if let Change::Create { node, .. } | Change::Link { link: node, .. } = c.change
                        && node.scope() == cfg.lineage
                    {
                        next_intent = next_intent.max(node.counter() + 1);
                    }
                }
            }
        }
        // An order the world made (0.135 G2: a follow's) took its intent id on the same counter, and its records
        // carry it in field 1 only: never give one out again.
        for ev in part.effects.iter().flat_map(|e| e.events.iter().flatten()) {
            let n = ev.name.as_str();
            if (n == sim::host::restart::ORDER || n == sim::host::restart::ORDER_ENDED)
                && let Some(id) = ev
                    .fields
                    .get(&1)
                    .and_then(|v| replica::effects::read_id(v).ok())
                && id.scope() == cfg.lineage
            {
                next_intent = next_intent.max(id.counter() + 1);
            }
        }
        let Some(Value::Array(rows)) = part.rest.get(&ANSWERED) else {
            continue;
        };
        for row in rows {
            let Value::Map(m) = row else { continue };
            let retired = retire_setdown_answer(&mut pending_setdowns, m);
            set_aside(&mut restart, retired);
            if let (Some(Value::Bytes(key)), Some(Value::Uint(seq))) = (m.get(&1), m.get(&2)) {
                reopened.remove(&(key.clone(), *seq));
            }
            if let Some(id) = m.get(&3).and_then(|v| replica::effects::read_id(v).ok()) {
                answered_ids.insert(id);
            }
            if let (Some(Value::Bytes(key)), Some(Value::Uint(seq)), Some(Value::Bytes(frame))) =
                (m.get(&1), m.get(&2), m.get(&4))
            {
                sequences.answered(key, *seq, frame.clone());
            }
            if let Some(id) = m.get(&3).and_then(|v| replica::effects::read_id(v).ok()) {
                if id.scope() == cfg.lineage {
                    next_intent = next_intent.max(id.counter() + 1);
                }
                receipts.ended(id);
            }
        }
    }
    let ticks = i64::try_from(cfg.tick.as_micros()).unwrap_or(50_000).max(1);
    if last
        .zip(asks_at)
        .is_none_or(|(end, at)| (end - at).saturating_mul(ticks) > ASKS_OLD)
    {
        asks.clear();
    }
    // souls#7956: timers a checkpoint carried on nodes since gone (a restart once left their index empty, so a later
    // remove left them behind) are cleared once, named, as the world starts; the audit then finds none.
    let orphans = world.clear_orphan_timers();
    for (timer, node) in &orphans {
        eprintln!(
            "worldd: timer-orphan-cleared: timer {} on {}, a node not in the zone, cleared as the world starts",
            replica::world_model::show(*timer),
            replica::world_model::show(*node)
        );
    }
    // One already answered keeps its saved answer: it is set aside, never answered twice.
    pending_setdowns.retain(|_, p| {
        let kept = matches!(sequences.seen(&p.key, p.sequence), Seen::Kept(_));
        if kept {
            set_aside(
                &mut restart,
                Err(setdown_answer_error(
                    "a pending identity already has a saved terminal answer",
                )),
            );
        }
        !kept
    });
    // A leave kept waiting for its safe moment (the fifth order) keeps its request open across the restart: its answer
    // is the one its acceptance wrote (`engine::steps::F_PARKED_LEAVES`), checked against its leave. One already
    // answered, or a second claim on the same identity, is set aside by name.
    let mut resumed_open = BTreeMap::new();
    let mut resumed_in_flight = BTreeMap::new();
    let mut resumed_deadlines = Deadlines::default();
    let mut stale_leaves = Vec::new();
    for pending in engine::steps::pending_member_leave_answers(world.tree()) {
        let request = pending.request;
        let sequence = request.sequence;
        // Answered already (its answer kept, or replayed since the checkpoint): its row is cleared at the first tick.
        if matches!(sequences.seen(&pending.key, sequence), Seen::Kept(_))
            || answered_ids.contains(&pending.intent)
        {
            eprintln!(
                "worldd: member.leave-answer-context: a kept leave's request is already answered"
            );
            stale_leaves.push(pending.intent);
            continue;
        }
        if resumed_open.contains_key(&pending.intent)
            || resumed_in_flight.contains_key(&(pending.key.clone(), sequence))
        {
            eprintln!(
                "worldd: member.leave-answer-context: a kept leave's request is claimed twice"
            );
            continue;
        }
        let mut intent = request.to_value();
        keep_arg_names(&mut intent);
        resumed_deadlines.open(pending.body, pending.intent, request.expiry);
        resumed_in_flight.insert((pending.key.clone(), sequence), pending.intent);
        resumed_open.insert(
            pending.intent,
            Open {
                private_leave: None,
                actor: request.actor,
                key: pending.key,
                sequence,
                body: pending.body,
                expiry: request.expiry,
                intent,
                waiters: Vec::new(),
                stamps: Stamps::default(),
                check: false,
                untold: None,
                unheard: false,
            },
        );
    }
    // #8311: one answered already, or whose request a kept leave or a set-down holds open, is not taken again.
    reopened.retain(|(key, sequence), r| {
        !matches!(sequences.seen(key, *sequence), Seen::Kept(_) | Seen::Stale)
            && !resumed_in_flight.contains_key(&(key.clone(), *sequence))
            && !pending_setdowns.contains_key(&r.id)
            && r.id.scope() == cfg.lineage
    });
    // Active starts are carried by the checkpoint; later starts/ends have just replayed above.
    let order_parts = if order_records.is_empty() {
        Vec::new()
    } else {
        let value = Value::Map(BTreeMap::from([
            (1, Value::Bytes(world.header().hash().to_bytes())),
            (
                2,
                Value::Array(order_records.iter().map(Effect::to_value).collect()),
            ),
        ]));
        vec![Part::read(&encode(&value).map_err(|e| Refusal {
            name: "encoding",
            detail: e.to_string(),
        })?)?]
    };
    let zone = world.header().zone;
    let records = found.first + found.records.len() as u64;
    // Restored trees retain sealed hashes: their unchanged records will not be emitted by the next seal.
    // Keep the validated blobs for sync before the checkpoint writer takes ownership of them.
    let mut kept = Records::default();
    kept.extend(blobs.records());
    let mut checkpoints = match &cfg.checkpoints {
        Some((dir, every)) => Some(Checkpoints::open_keeping(
            dir,
            *every,
            blobs,
            cfg.first_checkpoint.clone(),
        )?),
        None => None,
    };
    let mut cfg = cfg;
    let tick_us = i64::try_from(cfg.tick.as_micros()).unwrap_or(50_000).max(1);
    if 1_000_000 % tick_us != 0 {
        return Err(Refusal {
            name: "tick-rate",
            detail: format!("a tick of {tick_us} µs is not a whole number of ticks a second"),
        });
    }
    let shared = Arc::new(Mutex::new(0));
    // The machine's clock as the world reads it: the threads beside the clock thread read it as [`World::real`].
    let mut real = Real::start();
    let mut pace: Box<dyn Pace + Send> = match (cfg.lockstep, cfg.clock.take()) {
        (true, _) => Box::new(Stepped(Arc::clone(&shared))),
        (false, Some(c)) => c,
        (false, None) => Box::new(real),
    };
    let mut real0 = pace.now();
    // O10 (#2806): a restart whose machine clock went back while it was down (a step) finds its last logged tick in
    // the clock's future, and once waited, ticking nothing, until the clock came round to it: a frozen world. It is
    // `clock.stepped`: its clock is carried ahead of the machine's by the step, so world time goes on from the last
    // tick logged, never back and never waiting, and the step is said by name and in `health.json`. The step is
    // measured on the logged time line, before a new rate's mapping is made at the start's real time.
    if let (Some(n), false) = (last, cfg.lockstep) {
        let logged_rate = cfg.rate.and_then(|_| {
            let rate = logged_mapping(&world)?.rate();
            Some((i64::from(rate.num()), i64::from(rate.den())))
        });
        let (line, mapping, _) = timeline(&world, logged_rate.or(cfg.rate), real0, tick_us)?;
        let logged = line.tick_start(n).map_err(time)?;
        let on = Line::new(mapping.real_us, mapping.world_us, mapping.rate());
        let behind = on.x_of(logged).map_err(time)? - real0;
        if behind > 0 {
            let ahead = behind;
            pace = Box::new(Ahead { pace, by: ahead });
            real = real.ahead(ahead);
            real0 = pace.now();
            measures::CLOCK_AHEAD_MS.store(ahead / 1000, std::sync::atomic::Ordering::Relaxed);
            eprintln!(
                "worldd: clock.stepped: the machine's clock is {} ms behind the last logged tick; world time goes on \
                 from it, {} ms ahead of the machine's clock",
                ahead / 1000,
                ahead / 1000
            );
        }
    }
    // #9986: after a restore, new words never take a number that was used before. They are numbered from this start's
    // real time in µs, which is past every number given so far (it is never behind the last logged tick, above, and
    // nobody is told a million things a second), or from past the highest in the words' own files if that is higher.
    // Read here once, before the first tick: a reference is then logged with its intent, so a replay of the log gives
    // the same one and reads no clock.
    if let Some(text) = &cfg.text {
        text.number_from(u64::try_from(real0).unwrap_or(0));
    }
    // World time starts as real time, µs from the Unix epoch (rate one); tick n starts at n ticks from it. The logged
    // mappings follow, and the configured rate's (E7b).
    let (line, mapping, publish) = timeline(&world, cfg.rate, real0, tick_us)?;
    // #5378: whose clients are away and since when, rebuilt as the checkpoint carried it and each presence word logged
    // after it, at its tick. The time it was down and loaded is taken off at the first tick (#10926, `Away::begins`).
    let mut away_state = crate::away::Away::after(cfg.gone_after);
    if let Some(a) = &carried_away
        && away_state.carried(a).is_none()
    {
        eprintln!("worldd: the checkpoint's away state does not read; nobody's presence is known");
    }
    for (tick, i) in &presence_log {
        let at = line
            .tick_start(i64::try_from(*tick).unwrap_or(i64::MAX))
            .map_err(time)?;
        away_state.apply(i, at);
    }
    if cfg.rate.is_some() {
        eprintln!(
            "worldd: clock world {} real {} rate {}/{}",
            mapping.world_us,
            mapping.real_us,
            mapping.rate().num(),
            mapping.rate().den()
        );
    }
    // A first start begins at the tick due now, not at the epoch's. The start's checkpoint carries the tick logged.
    let logged_last = last;
    let last = match (last, cfg.lockstep) {
        (Some(n), _) => Some(n),
        (None, true) => None,
        (None, false) => Some(
            line.tick_of(line.world_at(real0).map_err(time)?)
                .map_err(time)?
                - 1,
        ),
    };
    // Body time is the next world tick start, not the real-time deadline returned by Ticker::due.
    let body_start = line.tick_start(last.map_or(0, |n| n + 1)).map_err(time)?;
    // S6: when the wind-down counts a body no record names from: the first start's, carried by each start's checkpoint
    // (K20 below; a running checkpoint carries every body's own state instead).
    let wind_since = carried_since.unwrap_or(body_start);
    // K20 (#3395): a tree holding changes no checkpoint has (a first start from the log, or the log after the newest
    // checkpoint) is sealed and checkpointed here, before the clock and its watchdog start: hashing the whole tree is
    // never a tick's work, and from here each tick's state hash and each checkpoint hash only what changed.
    if let Some(c) = checkpoints.as_mut()
        && !world.tree().sealed()
    {
        let at = log.durable_mark().at();
        if at.record >= records {
            let mut carry = Carry::of(
                &sequences,
                next_intent,
                placed.clone(),
                logged_last.unwrap_or(-1),
                &order_records,
                &births
                    .iter()
                    .map(|(&b, &at)| skills::wind_down::WindDown::born(b, wind_since.max(at)))
                    .chain(wind_carry(&wind_records))
                    .chain(crate::unstick::asks_kept(&asks, 0))
                    .collect::<Vec<_>>(),
            );
            carry.wind_since = Some(wind_since);
            carry.away = Some(away_state.to_value());
            carry.turns = turns.clone();
            carry.pending_setdowns = pending_setdowns.values().cloned().collect();
            carry.opened = reopened.values().cloned().collect();
            carry.held = held.clone();
            let version = Version {
                lineage: cfg.lineage,
                zone,
                epoch: cfg.epoch,
                sequence: world.version(),
            };
            let minter = Minter::at(cfg.lineage, next_intent);
            let sealed = world.seal()?;
            kept.keep(&sealed);
            c.take_sealed(
                sealed,
                version,
                records,
                Some((at, &minter)),
                &carry.to_bytes(),
            )?;
        }
    }
    let make = cfg.bodies.take();
    let make_built = cfg.built_bodies.take();
    let recorded_builds = placed
        .keys()
        .filter_map(|&body| world.tree().handle(body).map(|_| body))
        .map(|body| {
            let node = world
                .tree()
                .node(world.tree().handle(body).expect("existing body"));
            // The preset its hash names, else its look's height (#7427), else the default body.
            let build = skills::wear::built(
                cfg.wear.as_ref().map(|w| &w.catalogue),
                node.as_ref().map_or(&BTreeMap::new(), |n| n.fields()),
            )
            .map_err(|name| Refusal {
                name,
                detail: "recorded body catalogue".into(),
            })?;
            Ok((body, build))
        })
        .collect::<R<BTreeMap<_, _>>>()?;
    // A world whose bodies are not class-aware takes recorded heights (a look's, #7427), never another class or hover.
    let default = skills::wear::DEFAULT;
    if make_built.is_none()
        && recorded_builds
            .values()
            .any(|build| (build.size, build.hover_mm) != (default.size, default.hover_mm))
    {
        return Err(Refusal {
            name: "body-class-unprepared",
            detail: "recorded builds require the class-aware bodies caller".into(),
        });
    }
    let tick = cfg.tick;
    let planner_wait = cfg.planner_wait;
    let (build, note) = (std::mem::take(&mut cfg.build), cfg.note.take());
    let (left_at, work) = (cfg.left_held.take(), cfg.work.clone());
    let late_at: BTreeMap<i64, Micros> = std::mem::take(&mut cfg.late)
        .into_iter()
        .map(|(tick, due)| {
            (
                i64::try_from(tick).unwrap_or(i64::MAX),
                i64::try_from(due).unwrap_or(i64::MAX),
            )
        })
        .collect();
    let planned_at: BTreeMap<Micros, u64> = std::mem::take(&mut cfg.planned)
        .into_iter()
        .map(|(at, n)| (i64::try_from(at).unwrap_or(i64::MAX), n))
        .collect();
    let beats = line.clone();
    let part_beats = line.clone();
    let mut ticker = Ticker::new(line, mapping, last, real0).map_err(time)?;
    let beat = Arc::new(Heartbeat::loading(real0));
    let tier = match cfg.views {
        true => Some(Arc::new(Tier::start(
            world.header().clone(),
            world.tree().to_state(),
            Redactions::new([]),
            log.durable_mark(),
        )?)),
        false => None,
    };
    let loose = Ends::start(
        world.tree(),
        crate::loose::lives(&rules.kinds),
        zone,
        world.version(),
    )?;
    let publisher = Arc::new(Publisher::new(&world));
    let timed = Arc::new(sim::timed::defaults_of(&rules.kinds));
    let (header, engine_header) = (world.header().clone(), world.header().clone());
    // The world holds its kind library once (M13, #5512): a form's `create` pinned here as the header pins it, as the
    // forms make things (#3703; no other reader of the entries reads it), and every holder keeps the one parsed copy.
    rules.kinds = Arc::new(acts::pin_made(
        Arc::unwrap_or_clone(rules.kinds),
        &header.kinds,
    ));
    let (kinds, library) = (Arc::clone(&rules.kinds), acts::library()?);
    let mut role_parts = crate::parts::Parts::read(&rules.kinds);
    // #7911: the timed places and role exits of the world's entries, and of the roles a creator defined.
    let mut entry_ends = crate::entry_ends::Ends::read(&rules.kinds);
    entry_ends.extend(&replica::rules::json::Value::Obj(
        crate::activity_kinds::definitions(world.tree()),
    ));
    // #7320: the activity kinds the world's definitions make at the start, every revision's: one an undo takes away
    // is withdrawn.
    let defined_kinds: BTreeSet<Name> =
        crate::activity_kinds::of_definitions(&crate::activity_kinds::revisions(world.tree()))
            .into_iter()
            .map(|a| a.name)
            .collect();
    // #7309: and the parts of the roles a creator defined, as a start's entries' (the clock adds later ones).
    role_parts.extend(crate::parts::Parts::read(
        &replica::rules::json::Value::Obj(crate::activity_kinds::definitions(world.tree())),
    ));
    let boot = Arc::clone(&rules.kinds);
    let catalog = engine::Physical::current(&boot, world.tree());
    if let Some((r, _)) = cfg.engine.as_mut() {
        catalog.install(world.tree(), r)?;
    }
    let (engine_entries, structure) = (catalog.entries, catalog.structure);
    // The ids the forms and the engine mint (links, transfers, things made): a scope of their own for each start,
    // from the zone and the version the world starts at, so ids minted before a restart are never minted again.
    let scope = |purpose: &str| {
        let h = replica::ids::sha256(
            format!(
                "souls/worldd/{purpose}/{}/{}",
                replica::world_model::show(world.header().zone),
                world.version()
            )
            .as_bytes(),
        );
        let mut s = [0u8; 16];
        s.copy_from_slice(&h[..16]);
        Scope(s)
    };
    let (forms_scope, engine_scope) = (scope("forms"), scope("engine"));
    // The nodes of the kinds this start defines (#4954, [`Clock::put_kinds`]).
    let kinds_scope = scope("kinds");
    let life = cfg.join.take().map(|j| {
        let entry = j.entry.0;
        Lives {
            life: Life::new(scope("life"), j.per_tick),
            ring: birth_ring(entry, j.entry),
            entry,
            at: j.entry,
            family: j.family,
            kind: j.kind,
            mint: Minter::new(scope("leave")),
            unborn: Vec::new(),
        }
    });
    // A birth in a body this world does not have is no birth: said at the start, not when its Soul comes.
    if let Some(w) = &cfg.wear
        && w.born.values().any(|hash| w.catalogue.get(hash).is_none())
    {
        return Err(Refusal {
            name: "body-unknown",
            detail: "unknown recorded birth body".into(),
        });
    }
    let engine_parts = cfg.engine.take();
    // The initial Town was cut from this same pure geometry projection. Resolve and validate its canonical
    // facts before starting the clock; it records them before admitting any restored body or first intent.
    let startup_solids = match &engine_parts {
        Some((engine_rules, engine_kinds)) => {
            let engine = Engine::new(
                engine_header.clone(),
                engine_rules.clone(),
                engine_kinds.clone(),
                engine_scope,
            )
            .with_loads(&engine_entries)
            .with_laid(&cfg.laid);
            let catalogue = cfg.wear.as_ref().map(|w| &w.catalogue);
            let at = (world.tree(), &engine_header, body_start);
            let mut effects = crate::decks::at_start(&engine, at, catalogue, &cfg.judged)?;
            for (k, effect) in effects.iter_mut().enumerate() {
                effect.envelope.sequence = world.version() + k as u64;
            }
            if !effects.is_empty() {
                world
                    .tree()
                    .frozen()
                    .apply(world.header(), &part_of(world.header(), &effects)?)?;
            }
            effects
        }
        None => Vec::new(),
    };
    // #7136: the loads, grips and raises the entries state, read once. One that does not read never stops the world:
    // it is said here by name, and its kind's carries are refused by that name.
    let stated = engine_parts
        .as_ref()
        .map(|_| crate::engine::Stated::for_tree(&engine_entries, world.tree()));
    for why in stated.iter().flat_map(|s| s.unread().values()) {
        eprintln!("worldd: {}: {}", why.name, why.detail);
    }
    let (events, rx) = channel();
    // The edit checker's thread checks edits (with a creator), wear, and set-downs (with the engine's rules, #3604).
    let editing = cfg.edits.is_some();
    let set_downs = engine_parts
        .as_ref()
        .map(|(r, _)| (r.clone(), Minter::new(scope("setdown"))));
    let walkers = (editing || cfg.wear.is_some() || set_downs.is_some())
        .then(|| Arc::new(buildsafe::Moving::default()));
    let creator = cfg.creator.take();
    let edits_of = EditsOf {
        named: cfg.edits.as_ref().map(|w| w.creator),
        record: creator.clone(),
    };
    // #7688: the served place classes go to the edit checker, which judges them again after each edit.
    let place_classes = cfg.place_classes.take().filter(|_| walkers.is_some());
    let judges_places = place_classes.is_some();
    let building_ids = buildsafe::ids_most(&rules.kinds);
    // #8919: the closed kinds, read here from the world's entries and nowhere else: what one holds stays out of other
    // Souls' sync answers (#3915), a walk never goes to it (#8513), and the creator is told of it as such (#8862).
    let closed = Arc::new(crate::closed::Closed::of(rules.kinds.obj().unwrap_or(&[])));
    let tries = (cfg.tries.take())
        .map(|base| {
            let read = (Arc::clone(&rules.kinds), Arc::clone(&closed));
            crate::tryout::start(base, Arc::clone(&publisher), read, events.clone())
        })
        .transpose()
        .map_err(io)?;
    let edits = walkers
        .clone()
        .map(|m| {
            edit_checker(
                cfg.edits.take(),
                set_downs,
                creator,
                Arc::clone(&publisher),
                Arc::clone(&m),
                events.clone(),
                (Arc::clone(&rules.kinds), Arc::clone(&closed)),
                // Lockstep waits for the bodies with no deadline (S10c); a free-running clock at most FRESH_WAIT.
                (!cfg.lockstep).then_some(FRESH_WAIT),
                // A world with births judges a creator's arrival place, from the town's entry (#5006).
                (life.is_some(), cfg.main_entry),
                place_classes,
                cfg.kept_ways.take(),
                #[cfg(any(test, debug_assertions))]
                cfg.part_checked.take(),
                #[cfg(any(test, debug_assertions))]
                cfg.places_judged.take(),
                #[cfg(any(test, debug_assertions))]
                cfg.set_down_planned.take(),
                check_jobs::Jobs {
                    #[cfg(any(test, debug_assertions))]
                    begins: cfg.check_begins.take(),
                },
            )
            .map(|tx| EditQueue {
                tx,
                parts: building_ids,
                walkers: m,
                offered: std::cell::Cell::new(0),
                // Only a world with bodies builds snapshots: in one without, a job never waits (`offered` stays 0).
                running: (cfg.lockstep && (make.is_some() || make_built.is_some()))
                    .then(|| std::cell::Cell::new(0)),
                held: cfg.lockstep.then(Default::default),
                gone: std::cell::Cell::new(false),
                waiting: std::cell::Cell::new(0),
                turns: Default::default(),
            })
        })
        .transpose()?;
    // The engine's lifts have their ways searched here, off the clock (0.135 R2).
    let ways = match engine_parts {
        Some(_) => Some(way_searcher(events.clone()).map_err(io)?),
        None => None,
    };
    #[cfg(not(test))]
    let hold = Duration::ZERO;
    #[cfg(test)]
    let hold = cfg.hold_check;
    let (acts, checked) =
        checkers::start_held(cfg.checkers, Arc::clone(&publisher), Arc::new(rules), hold);
    let fwd = events.clone();
    thread::Builder::new()
        .name("checked".into())
        .spawn(move || {
            for (a, c) in checked {
                if fwd.send(Event::Checked(Box::new((a, c)))).is_err() {
                    break;
                }
            }
        })
        .map_err(io)?;
    let (audit_out, audit_in) = sync_channel(cfg.audit_lines);
    AUDIT.limit(cfg.audit_lines);
    thread::Builder::new()
        .name("audit".into())
        .spawn(move || print_audit(audit_in))
        .map_err(io)?;
    let measures = cfg.measures.then(|| Arc::new(Measures::default()));
    if let (Some(m), Some(c)) = (&measures, &checkpoints) {
        let _ = m.checkpoints.set(c.progress());
    }
    if let (Some(m), Some(path)) = (&measures, cfg.health.take()) {
        measures::write_health(Arc::clone(m), path, measures::EVERY);
    }
    let text = match cfg.text.take() {
        Some(t) => t,
        None => Arc::new(crate::words::in_memory(cfg.lineage)?),
    };
    let wardrobe = worn::Wardrobe::open(&text, cfg.lineage);
    let follow = cfg.follow.take().map(|f| f(log.durable_mark()));
    let durable = log.durable_mark();
    let world_durable = log.durable_mark();
    let synced = cfg.synced.take();
    // #6893: the end of the clock's newest tick, raised after its records are sent to the answers thread.
    let ticked = Arc::new(std::sync::atomic::AtomicI64::new(Micros::MIN));
    let progress = cfg.synced_to.take().map(|to| (Arc::clone(&ticked), to));
    let served = cfg.served.take();
    // Seal any remaining changes before the clock runs. The sync thread (C16) starts from the sealed world and
    // one complete cache: restored records, the pre-clock checkpoint's records, and this seal's incremental records.
    let first = world.seal()?;
    kept.keep(&first);
    let syncs = syncs::start(
        world.frozen(),
        kept,
        (cfg.lineage, zone, cfg.epoch),
        Arc::clone(&cfg.public_names),
        Arc::clone(&cfg.library_words),
        Arc::clone(&text),
        crate::closed::Closed::clone(&closed),
        cfg.seal_clock.take(),
    )
    .map_err(io)?;
    let edited_before = edited(&sequences);
    let fresh = if cfg.checkpoints.is_some() {
        first.nodes
    } else {
        Vec::new()
    };
    let (answers, ticks) = channel();
    let answer_tier = tier.clone();
    let answer_measures = measures.clone();
    let answer_syncs = syncs.clone();
    let answer_text = Arc::clone(&text);
    let halted = cfg.halted.take();
    let batch_bytes = cfg.batch_bytes;
    let answer_lockstep = cfg.lockstep;
    let answering = thread::Builder::new()
        .name("answers".into())
        .spawn(move || {
            answer_loop(
                log,
                ticks,
                batch_bytes,
                answer_tier,
                answer_measures,
                synced,
                progress,
                served,
                follow,
                answer_syncs,
                answer_text,
                halted,
                answer_lockstep,
            )
        })
        .map_err(io)?;
    let mut sky = Heavens::of(&world, cfg.sky.take(), !cfg.sky_stand_in);
    // The rules of its own its root names stand until this start's first tick, for the weather of the time in between and the
    // walks taken up again.
    let cal = sky.as_ref().map(|h| &h.daylight.cfg.cal);
    let own = crate::addons::open(cfg.addons.take(), world.tree(), cal);
    if let Some(h) = &mut sky {
        h.daylight.set_rule(own.weather);
    }
    let define = Some((std::mem::take(&mut cfg.define), Minter::new(kinds_scope)));
    let served_activities = cfg.served_activities.take().map(served_writer);
    let clock_measures = measures.clone();
    // Built on the clock thread: skills (in the bodies) stay on the thread that steps them.
    let hatches = std::mem::take(&mut cfg.hatches);
    // #7353: the checker's thread judges a load's landing off the clock before it goes down.
    let judges = edits.is_some();
    let defined_seen = definition_basis(world.tree());
    let containers = crate::closed::Containers::of(&closed, world.tree());
    let closed_kinds = Arc::clone(&closed);
    let build = move || Clock {
        #[cfg(test)]
        let_go: Arc::clone(&cfg.let_go),
        #[cfg(test)]
        steps_held: Arc::clone(&cfg.steps_held),
        #[cfg(any(test, debug_assertions))]
        form_committed: cfg.form_committed.take(),
        replica: world,
        boot,
        structure,
        timed,
        publisher,
        acts,
        answers,
        sequences,
        receipts,
        deadlines: resumed_deadlines,
        open: resumed_open,
        in_flight: resumed_in_flight,
        next_intent,
        check_next: CHECK_IDS,
        checking: false,
        tries,
        trying: None,
        lineage: cfg.lineage,
        zone,
        epoch: cfg.epoch,
        deadline: cfg.deadline,
        arrivals: cfg.arrivals,
        roots: cfg.roots,
        unsealed: false,
        place_classes: judges_places,
        fresh,
        checked: Vec::new(),
        replies: Vec::new(),
        progress: Vec::new(),
        rows: Vec::new(),
        effects: Vec::new(),
        parts: Vec::new(),
        places_followed: 0,
        carried_read: false,
        places_edited: BTreeSet::new(),
        ground_due: Default::default(),
        ground_asked: BTreeSet::new(),
        bodies: None,
        moving: Vec::new(),
        walks: BTreeMap::new(),
        follows: BTreeMap::new(),
        carry_follows: BTreeMap::new(),
        carry_waits: BTreeMap::new(),
        #[cfg(test)]
        at_approach: cfg.at_approach,
        follow_walks: crate::follow_walks::Walks::default(),
        headings: BTreeMap::new(),
        besides_checked: false,
        down_late: BTreeMap::new(),
        away_next: None,
        passage_next: None,
        words_next: None,
        held_next: None,
        act_next: None,
        edits,
        editing,
        set_down: Vec::new(),
        aboard: None,
        set_down_out: BTreeMap::new(),
        asked_edits: BTreeMap::new(),
        set_down_again: cfg.set_down_again,
        made: Vec::new(),
        held: BTreeMap::new(),
        held_back: Vec::new(),
        several: None,
        last_map: None,
        maps_wait: false,
        ways_first: Vec::new(),
        owed: owed_map::Owing::default(),
        owed_back: Vec::new(),
        leaves_waiting: Vec::new(),
        seated: Vec::new(),
        ground_writes: GroundWrites::default(),
        begins: BTreeSet::new(),
        together: BTreeMap::new(),
        alone: BTreeSet::new(),
        failed_steps: check_jobs::Failed::default(),
        ways,
        ways_back: Vec::new(),
        drives_back: Vec::new(),
        ways_out: 0,
        ways_gone: false,
        edited: Vec::new(),
        history: sim::edit::undo::History::of(&kinds).after(edited_before),
        closed,
        containers,
        creator: edits_of,
        steps: BTreeMap::new(),
        undone: Vec::new(),
        walkers,
        forms: {
            let mut acts = Acts::pinned((kinds, closed_kinds), library, header, forms_scope);
            acts.defer_solids = judges;
            acts.stocks(Arc::clone(&cfg.stocks));
            acts.no_reach(Arc::clone(&cfg.no_reach));
            // Checked at boot by `serve` (`Acts::hatches` refuses a module by name); a refused one is not loaded.
            let _ = acts.hatches(&hatches);
            acts.rule = own.act;
            acts
        },
        forming: Vec::new(),
        by_kind: BTreeMap::new(),
        chosen: BTreeMap::new(),
        listed: BTreeMap::new(),
        taken: BTreeMap::new(),
        taking_part,
        silent_from: Vec::new(),
        engine: engine_parts
            .zip(stated)
            // 0.135 C2: a load is carried as its kind's entry states.
            .map(|((rules, kinds), stated)| {
                Engine::new(engine_header, rules, kinds, engine_scope)
                    .with_beats(beats)
                    .with_stated(&engine_entries, stated)
                    // 0.135 A2: crews seat parts by the joined-part rule of the world's entries.
                    .with_structure(&engine_entries)
                    .with_judges(judges)
                    .with_note(build, note, None, work)
            }),
        engine_acts: Vec::new(),
        engine_done: Vec::new(),
        ended_leaves: stale_leaves,
        interrupted_setdowns: pending_setdowns.values().cloned().collect(),
        pending_setdowns,
        new_setdown_answers: Vec::new(),
        opened: BTreeMap::new(),
        new_opened: Vec::new(),
        reopened,
        reopening: None,
        arriving: None,
        turns,
        order_records,
        asks,
        pose_rows: PoseRows::new(),
        pending: Vec::new(),
        scheduled: BTreeMap::new(),
        inputs: Vec::new(),
        outstanding: 0,
        lockstep: cfg.lockstep,
        state_every: match cfg.lockstep {
            true => 1,
            false => (cfg.state_every / tick_us).max(1),
        },
        stated: None,
        unstated: false,
        rechecks: Vec::new(),
        #[cfg(test)]
        hold_publish: cfg.hold_publish,
        edits_out: 0,
        newest_due: None,
        late_at,
        left_at,
        late_said: false,
        auditor: Auditor::new(),
        tally: Tally::default(),
        audit: cfg.audit,
        audit_out,
        faults: 0,
        checkpoints,
        records,
        since: 0,
        durable,
        unsynced: None,
        tick: last.unwrap_or(-1),
        measures: clock_measures,
        sky,
        define,
        served_activities,
        served_from: String::new(),
        defined_seen,
        placed: Default::default(),
        serve_again: None,
        defined_kinds,
        family_put: false,
        turn: cfg.turn.take(),
        turned: None,
        point_put: false,
        paces_asked: cfg.paces,
        addon: own.on,
        addon_next: own.sets,
        tick_us,
        text,
        put_off: BTreeMap::new(),
        clock: publish,
        life,
        wear: cfg.wear.take(),
        wardrobe,
        worn: Vec::new(),
        directory: None,
        told: BTreeSet::new(),
        paired_looks: BTreeMap::new(),
        states_to: Vec::new(),
        states: BTreeMap::new(),
        loose,
        roaming: Default::default(),
        unlinked: Vec::new(),
        away: away_state,
        presence: Vec::new(),
        scheduled_inputs: BTreeMap::new(),
        role_parts: (role_parts, part_beats, crate::parts::Kept::default()),
        entry_ends: (entry_ends, crate::entry_ends::Kept::default()),
    };
    let lockstep = cfg.lockstep;
    let asked_paces = cfg.paces;
    let thread_beat = Arc::clone(&beat);
    let quiet = Arc::new(Quiet::default());
    let thread_quiet = Arc::clone(&quiet);
    let thread_ticked = Arc::clone(&ticked);
    let clock_syncs = syncs.clone();
    let clock_end = crate::clock_end::ClockEnd::default();
    let thread_end = clock_end.clone();
    let clock = thread::Builder::new()
        .name("clock".into())
        .spawn(move || {
            mark_clock_thread();
            let _building = thread_end.guard();
            // A tick's parts fit its one log record: a write over the room left is refused `part.too-large` before
            // it reaches the live world (`sim::commit`), so the log never meets a record it refuses.
            sim::commit::open_room(sim::commit::TICK_PARTS_MOST);
            let beat = thread_beat;
            let mut c = build();
            // After `c`, so a panic drops it, and tells the end, before the world.
            let _ticking = thread_end.guard();
            // The exact unchanged pre-state was checked before spawn, so this cannot be refused. If it were, no body
            // is admitted against a projected map whose facts were not recorded: the clock ends by name, and in a
            // served world its watchdog ends the process (`clock-panicked`) for its supervisor to restart (#7101).
            if !startup_solids.is_empty()
                && let Err(reason) = c.try_own(startup_solids)
            {
                panic!("worldd: start-up geometry was not written: {reason:?}");
            }
            // The checkers' copy takes it now, not at the end of the first tick: a lockstep tick waits for that copy to
            // reach the live version before it runs. The parts stay in the first tick's, for the log and the view
            // tier's copies; the publisher skips a part its copy already stands past.
            if !c.parts.is_empty() {
                c.publisher.publish(c.parts.clone());
            }
            // With joins (C3), a body the log placed is stood again only while its node is in the tree: a retired
            // body's last row outlives it.
            let mut placed = placed;
            if c.life.is_some() {
                let tree = c.replica.tree();
                placed.retain(|id, _| tree.handle(*id).is_some());
            }
            let made = match (make_built, make) {
                (Some(make), _) => Some(make(&placed, &recorded_builds)),
                // The plain maker adds every body at the default build; each recorded height is admitted after.
                (None, Some(make)) => Some(make(&placed).and_then(|mut b| {
                    for (&body, &build) in &recorded_builds {
                        if b.runner
                            .controller
                            .build(body)
                            .is_some_and(|had| had != build)
                        {
                            b.admit_height(body, build)?;
                        }
                    }
                    Ok(b)
                })),
                _ => None,
            };
            if let Some(made) = made {
                match made {
                    Ok(mut b) => {
                        b.closed = Arc::clone(&c.closed);
                        // #8641: before any walk or follow of this start, those taken up again below included.
                        let paces =
                            asked_paces.unwrap_or_else(|| crate::paces::held(c.replica.tree()));
                        if paces != sim::gaits::Paces::default() {
                            println!("worldd: its own paces: {}", crate::paces::said(&paces));
                        }
                        b.set_paces(paces);
                        b.pace_rule = own.pace;
                        // #8844: a body seated in a place its thing lists no point for is where the engine's entries
                        // put it, as they are at each tick: a kind a creator re-places is read at once.
                        b.runner.slot_points = c.engine.as_ref().map(Engine::slot_points);
                        b.runner.controller.slot_points = b.runner.slot_points.clone();
                        b.town.kind_holds = c.engine.as_ref().map(Engine::kind_holds);
                        let at = body_start;
                        let engine = c.engine.as_ref().map(Engine::hand_rules);
                        let rules = engine.unwrap_or_else(|| c.forms.forms.rules());
                        b.hands_in(c.replica.tree(), rules);
                        b.begin(at);
                        // A free-running clock waits at most a tenth of a tick for each planner batch (K18b); a
                        // replay takes the batches where the recorder says the live run took them.
                        if !lockstep {
                            b.wait = Some(planner_wait.unwrap_or(tick / 10));
                        }
                        // Kept with any the bodies were made with (a test's late planner, W11 #4087); the log's win.
                        b.schedule.extend(planned_at);
                        // Those the log last had in a seat sit in it again, the seat held (K18c).
                        for (body, why) in b.seat_placed(&placed, &held, at) {
                            eprintln!(
                                "worldd: {} stands, not seated again: {why}",
                                replica::world_model::show(body)
                            );
                        }
                        if let Err(r) = crate::orders::resume(&mut b, &order_parts, at) {
                            eprintln!("worldd: standing orders were not restored: {r}");
                        }
                        // N2: a form's run open at the kill is ended `restart` in the first tick (`Acts::recover`).
                        c.forms.recover(c.replica.tree(), &wind_records, at);
                        b.wind_resume(
                            &wind_records,
                            |s| c.life.as_ref().and_then(|l| l.life.body_of(s)),
                            &placed,
                            at,
                            wind_since,
                            &births,
                        );
                        // #10989: written with the first tick's records.
                        let missing = b.wind.missing(c.replica.tree(), at);
                        b.wind_log.extend(missing);
                        if let Some(w) = &c.walkers {
                            w.offer_map(&b, c.replica.version(), 0);
                        }
                        // #9074: a too-narrow answer names the world's own presets, each in the class `wear <name>`
                        // gives (the catalogue may hold a name twice; `find` is what a wear by name finds). An empty
                        // list says no body fits.
                        b.set_presets(c.wear.iter().flat_map(|w| {
                            w.catalogue.presets().filter_map(|p| {
                                w.catalogue
                                    .find(&p.name)
                                    .map(|q| (p.name.clone(), q.build.size))
                            })
                        }));
                        c.bodies = Some(b);
                        if let Some(e) = c.engine.as_mut() {
                            c.turns.install(e);
                        }
                        // The activities the log holds, so their members speak in them and leave them again (E26).
                        if let (Some(e), Some(b)) = (c.engine.as_mut(), c.bodies.as_mut())
                            && let Err(r) =
                                e.restore(c.replica.tree(), &mut b.runner.controller, &mut b.slots)
                        {
                            eprintln!("worldd: the activities were not restored: {r}");
                        }
                        // #4932: and what somebody was driving goes on from where the log has it.
                        if let (Some(e), Some(b)) = (c.engine.as_mut(), c.bodies.as_mut()) {
                            let on = &b.runner.controller;
                            e.drives_restored(c.replica.tree(), on, &mut b.slots, &b.town, at);
                        }
                        // Who was asked to step out of another's room and had not yet looks in turn, and who was on its
                        // way goes on.
                        if let Some(b) = c.bodies.as_mut() {
                            let ladder = &mut b.unstuck.ladder;
                            ladder.asked_before(&mut b.runner, &b.town, &c.asks);
                        }
                        c.send_drives();
                    }
                    Err(e) => eprintln!("worldd: the bodies did not start, moves are refused: {e}"),
                }
            }
            // The state this start resumes from, bodies included: after a kill it equals the last logged tick's (C1).
            let state = c.state();
            eprintln!(
                "worldd: started at tick {} state {}",
                c.tick,
                replica::encode::to_hex(&state)
            );
            // Takes one event; false once the world is to stop.
            let take = |c: &mut Clock, e: Event| -> Option<Sender<Ran>> {
                match e {
                    Event::Arrival {
                        bytes,
                        reply,
                        mut stamps,
                        key,
                    } => {
                        // Taken off the queue by the clock thread (O4's `world.in` ends here); its act starts at the
                        // next tick.
                        if let Some(m) = &c.measures {
                            m.taken(key, &mut stamps);
                        }
                        // A sync request (R5b) sent past the door is handed to the sync thread (C16); it is not an
                        // intent and never reaches the recorder.
                        if let Some(ask) = syncs::ask_of(&bytes) {
                            let _ = clock_syncs.send(ToSync::Ask(ask, reply));
                        } else {
                            c.pending.push((bytes, reply, stamps))
                        }
                    }
                    Event::ArrivalAt { tick, bytes, reply } => {
                        c.scheduled.entry(tick).or_default().push((bytes, reply))
                    }
                    Event::Checked(k) => {
                        let (act, checks) = *k;
                        c.checks_back(act, checks);
                    }
                    Event::Edited(k) => {
                        c.edit_job_back();
                        if let Some(q) = &c.edits {
                            q.back();
                            q.turn_over(Turn::Edit(k.0));
                        }
                        c.edited.push(*k);
                    }
                    Event::Worn(k) => {
                        c.edit_job_back();
                        c.worn.push(*k);
                    }
                    Event::SetDown(k) => {
                        c.edit_job_back();
                        c.turn_over(Turn::SetDown(k.0));
                        c.set_down.push(*k);
                    }
                    Event::Held(k) => {
                        c.edit_job_back();
                        c.turn_over(Turn::Held(k.0));
                        c.held_back.push(*k);
                    }
                    Event::Several(k) => c.several_back(*k),
                    Event::Made(k) => {
                        c.edit_job_back();
                        c.made.push(*k);
                    }
                    Event::Owed(k) => {
                        c.owed_back(*k);
                    }
                    Event::Part(k) => {
                        c.edit_job_back();
                        if k.0.step != crate::assembly::Step::Probe {
                            c.turn_over(Turn::part(&k.0));
                        }
                        c.seated.push(*k);
                    }
                    // The way thread ended: the ways it had are never coming back, so lockstep waits no longer.
                    Event::WaysGone => {
                        c.outstanding = c.outstanding.saturating_sub(c.ways_out);
                        c.ways_out = 0;
                        c.ways = None;
                        c.ways_gone = true;
                    }
                    Event::Way(k) => {
                        c.ways_out = c.ways_out.saturating_sub(1);
                        c.outstanding = c.outstanding.saturating_sub(1);
                        c.ways_back.push(*k);
                    }
                    Event::DriveWay(k) => {
                        c.ways_out = c.ways_out.saturating_sub(1);
                        c.outstanding = c.outstanding.saturating_sub(1);
                        c.drives_back.push(*k);
                    }
                    Event::CrewWay(k) => {
                        c.ways_out = c.ways_out.saturating_sub(1);
                        c.outstanding = c.outstanding.saturating_sub(1);
                        if let Some(e) = c.engine.as_mut() {
                            e.route_back(c.replica.tree(), &k.0, k.1);
                        }
                    }
                    Event::Undone(k) => {
                        c.edit_job_back();
                        if let Some(q) = &c.edits {
                            q.back();
                            q.turn_over(Turn::Undo(k.0));
                        }
                        c.undone.push(*k);
                    }
                    Event::Tried(told) => c.tried(*told),
                    Event::PlacesNoneTake(changed) => {
                        c.edit_job_back();
                        if !changed.is_empty() {
                            c.forms.places_again(c.replica.tree(), &changed);
                        }
                        c.forms.places_back(false);
                    }
                    // The edit checker's thread ended: what it had is never coming back, so lockstep waits no longer.
                    Event::EditsGone => {
                        c.faults += 1;
                        if let Some(q) = &c.edits {
                            q.gone();
                        }
                        eprintln!(
                            "worldd: the edit checker's thread ended with {} jobs",
                            c.edits_out
                        );
                        c.outstanding = c.outstanding.saturating_sub(c.edits_out);
                        c.edits_out = 0;
                        c.line_gone();
                        c.owed_gone();
                        c.forms.places_back(true);
                    }
                    Event::PlaceClassesFailed(why) => {
                        c.faults += 1;
                        eprintln!("worldd: {}: {why}", crate::place_classes::FAULT);
                    }
                    Event::Directory(d) => {
                        let (d, reply) = *d;
                        c.told.extend(d.souls());
                        // #7561: the look a newly paired Soul's body is born wearing, when it is not born yet
                        c.paired_looks = d.looks.clone();
                        // #11034: nothing is kept of one retired for good.
                        let at = u64::try_from(self::now()).unwrap_or(0);
                        c.wardrobe.forget(&c.text, &d.retired, at);
                        c.directory = Some((d, reply));
                    }
                    Event::States(r) => {
                        let all: Vec<(Id, &'static str)> =
                            c.states.iter().map(|(s, w)| (*s, *w)).collect();
                        if r.send(states_frame(&all)).is_ok() {
                            c.states_to.push(r);
                        }
                    }
                    Event::Presence(conn, rows, whole) => {
                        let word = c.away.told(conn, rows, whole);
                        present(&clock_syncs, word.as_ref());
                        c.presence.extend(word);
                    }
                    Event::PresenceEnded(conn) => {
                        let word = c.away.ended(conn);
                        present(&clock_syncs, word.as_ref());
                        c.presence.extend(word);
                    }
                    Event::InputAt { tick, input } => {
                        c.scheduled_inputs.entry(tick).or_default().push(input)
                    }
                    Event::Stall(d) => thread::sleep(d),
                    Event::Ending(done) => c.stopping(Some(done)),
                    Event::Hold { held, release } => {
                        let _ = held.send(());
                        let _ = release.recv();
                    }
                    Event::RunTo { done, .. } => return Some(done),
                    Event::Stop => {}
                }
                None
            };
            // #8792: loaded. A tick is owed from here, by the clock the watchdog reads: what loading took is no stall.
            beat.begin(real.now_us());
            loop {
                if lockstep {
                    let Ok(e) = rx.recv() else { break };
                    let (to, done) = match e {
                        Event::Stop => break,
                        Event::RunTo { tick, done } => (tick, done),
                        e => {
                            take(&mut c, e);
                            continue;
                        }
                    };
                    let mut stop = false;
                    while ticker.next_tick() <= to && !stop {
                        // Every check back before the tick, so the same inputs commit at the same ticks.
                        while c.outstanding > 0 {
                            // #8822: a job an event gave the edit checker here goes now: between ticks no copy is
                            // published.
                            c.send_held();
                            // The edit checker waits on the bodies of a tick whose snapshot point passed unasked:
                            // built now, as they stood there (nothing has moved a body since), S10.
                            c.offer_asked();
                            match rx.recv_timeout(Duration::from_millis(2)) {
                                Ok(Event::Stop) | Err(RecvTimeoutError::Disconnected) => {
                                    stop = true;
                                    break;
                                }
                                Ok(e) => {
                                    take(&mut c, e);
                                }
                                Err(RecvTimeoutError::Timeout) => {}
                            }
                        }
                        // And the checkers' copy caught up with the live tree: it is published on its own thread, and
                        // an act checked on a copy behind it is rechecked a tick later, so the commit tick (and the
                        // log) would depend on that thread's speed.
                        let live = c.replica.version();
                        c.publisher.wait_for(live, PUBLISHED_WAIT);
                        // And the words queued on the disk, so a Soul the directory told of waits for them, or is
                        // taken, at the same tick in every run (`notices`); only lockstep waits, a free-running clock
                        // never does (#4134).
                        let _ = c.text.wait(c.text.marks().0);
                        let Ok(due) = ticker.due() else { break };
                        *shared.lock().unwrap_or_else(|p| p.into_inner()) = due;
                        if let Err(e) = ticker.run_due(&mut *pace, &beat, &mut |n, s| {
                            c.tick(n, s);
                            // #8670: what the recording said of that tick is said of it alone. Kept, the next tick
                            // that started before it counted its acts' open time from there too, and recorded a
                            // `Late` input the recording did not hold.
                            c.newest_due = None;
                            thread_ticked
                                .fetch_max(handed_after(s), std::sync::atomic::Ordering::Release);
                        }) {
                            eprintln!("worldd: {}", e.name());
                            stop = true;
                        }
                    }
                    // Through the answers thread, behind the run's ticks: the report is an answer the caller holds.
                    let ran = Tick {
                        inputs: None,
                        record: None,
                        placed: None,
                        replies: Vec::new(),
                        started: None,
                        handed: None,
                        bare: Vec::new(),
                        words: 0,
                        ran: Some((done, c.ran())),
                        parts: Vec::new(),
                        size: 0,
                        to: None,
                    };
                    if let Err(e) = c.answers.send(ran)
                        && let Some((done, ran)) = e.0.ran
                    {
                        let _ = done.send(ran);
                    }
                    if stop {
                        break;
                    }
                    continue;
                }
                // One complete due tick, then one FIFO event: neither catch-up nor a busy queue starves the other.
                if let Err(e) = ticker.run_one_due(&mut *pace, &beat, &mut |n, s, newest| {
                    // #8614: how far the clock has got, for the acts this tick takes, by the reading that found the
                    // tick due (#8777).
                    c.newest_due = Some(newest);
                    c.tick(n, s);
                    thread_ticked.fetch_max(handed_after(s), std::sync::atomic::Ordering::Release);
                }) {
                    eprintln!("worldd: {}", e.name());
                    break;
                }
                if let Some(m) = &c.measures {
                    m.ticked(&ticker.stats);
                }
                thread_quiet.set(c.still(), c.next_due(), c.records);
                let Ok(due) = ticker.due() else { break };
                let wait = due - pace.now();
                match rx.recv_timeout(Duration::from_micros(wait.max(0) as u64)) {
                    Ok(Event::Stop) | Err(RecvTimeoutError::Disconnected) => break,
                    Ok(Event::RunTo { done, .. }) => {
                        let _ = done.send(c.ran());
                    }
                    Ok(e) => {
                        take(&mut c, e);
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                }
            }
            c.stopping(None);
            drop(c);
            let _ = answering.join();
        })
        .map_err(io)?;
    Ok(World {
        events,
        syncs,
        beat,
        tier,
        measures,
        restart,
        durable: world_durable,
        clock_end,
        quiet,
        real,
        handover: Arc::default(),
        clock: Some(clock),
    })
}

/// A physical load's resting geometry belongs to the creator's edit, before its map and body guard.
/// Resolve exact stored or same-batch definitions first; catalogue entries are only for admitted boot kinds.
/// `edit::check` still admits the definitions and the complete enriched batch together.
fn creator_resting_solids(
    edit: &mut edit::Edit,
    copy: &Replica,
    world: &edit::World,
    entries: &replica::rules::json::Value,
    structure: &sim::structure::Structure,
    parts: &BTreeSet<u64>,
) -> Result<(), Refused> {
    use replica::kinds::defined;
    use replica::rules::json::Value as Json;
    use sim::ground::scene::{F_SOLIDS, solids_for_entry};

    let boot = defined::namespaces(copy.header().kinds.iter().map(Name::as_str));
    let mut made = BTreeMap::new();
    for op in &edit.ops {
        if let edit::Op::Place { kind, fields, .. } = op
            && defined::is_definition(kind.as_str())
            && let Some(Value::Bytes(sent)) = fields.get(&defined::ENTRY)
            && let Ok(d) = defined::read(sent, &|ns| boot.contains(ns))
        {
            made.insert(d.full, d.entry);
        }
    }
    for (i, op) in edit.ops.iter_mut().enumerate() {
        let edit::Op::Place {
            name, kind, fields, ..
        } = op
        else {
            continue;
        };
        if parts.contains(name) {
            continue;
        }
        let exact = made
            .get(kind.as_str())
            .cloned()
            .or_else(|| defined::entry_named(copy.tree(), kind.as_str()));
        // A custom holder's pointed slots belong to this exact revision, just
        // like its solids. Ordinary holders need not be joining kinds.
        if let Some(rows) = exact.as_ref().and_then(engine::thing_slot_rows) {
            fields.entry(sim::ground::scene::F_SLOTS).or_insert(rows);
        }
        if fields.contains_key(&F_SOLIDS) {
            continue;
        }
        let entry = exact.as_ref().or_else(|| {
            world.kinds.get(kind.as_str())?;
            entries.obj()?.iter().find_map(|(_, e)| {
                (e.get("kind").and_then(Json::str)
                    == Some(replica::world_model::plain(kind.as_str())))
                .then_some(e)
            })
        });
        let Some(entry) = entry else { continue };
        // Plans describe a volume for the parts. Do not synthesize an enclosing
        // box from a creator's bounds when this plan declares no solids of its own.
        if exact.is_some()
            && structure.is_assembly(kind.as_str())
            && entry
                .get("geometry")
                .is_none_or(|g| g.get("solids_mm").is_none())
        {
            fields.insert(F_SOLIDS, Value::Array(Vec::new()));
            continue;
        }
        // Ordinary ways and building plans retain their existing normalization. Physical carry loads,
        // including loads which also declare a floor way, use the same geometry as startup.
        if sim::activity::carry::Load::of(entry).is_err()
            || buildsafe::rests_unboxed(entry, fields, structure)
        {
            continue;
        }
        if let Some(solids) = solids_for_entry(entry).map_err(|detail| Refused {
            op: Some(i),
            name: "part.geometry",
            detail,
        })? {
            fields.insert(F_SOLIDS, solids);
        }
    }
    Ok(())
}

/// A creator's definitions' forms (#3697) pass the entry checker content entries pass: the import check, and each form
/// that takes no arguments binds, its steps and its effects. Refused `kind.invalid`, naming the form.
fn definitions_form_checked(c: &edit::Checked) -> Result<(), Refused> {
    use replica::kinds::defined;
    for (i, op) in c.edit.ops.iter().enumerate() {
        let edit::Op::Place { kind, fields, .. } = op else {
            continue;
        };
        let Some(replica::encode::Value::Bytes(b)) = fields.get(&defined::ENTRY) else {
            continue;
        };
        // One defined by its pin alone has no record: its rules are the release's (#11113).
        if !defined::is_definition(kind.as_str()) || b.is_empty() {
            continue;
        }
        let no = |detail: String| Refused {
            op: Some(i),
            name: "kind.invalid",
            detail,
        };
        let d = defined::read_new(b, &|_| false).map_err(|(_, why)| no(why))?;
        // #7309: its roles make its activity as a start's entry's do, or it is refused by why they do not.
        crate::activity_kinds::activity_kinds(&[(
            replica::world_model::plain(&d.full).to_owned(),
            d.entry.clone(),
        )])
        .map_err(|why| no(format!("roles: {why}")))?;
        skills::form_runner::check(&d.entry)
            .map_err(|r| no(format!("{}: {}", r.name, r.detail)))?;
        for (form, f) in d
            .entry
            .get("forms")
            .and_then(replica::rules::json::Value::obj)
            .unwrap_or(&[])
        {
            // A form that takes no arguments binds its steps and its effects now, as its run would (#3697 review);
            // what `kind.effects` cannot see without the run's arguments is refused for that run alone.
            if f.get("takes").is_none() {
                skills::form_runner::bind(&d.entry, form)
                    .map_err(|r| no(format!("{form}: {}: {}", r.name, r.detail)))?;
                skills::form_runner::bind_effects(&d.entry, form)
                    .map_err(|r| no(format!("{form}: {}: {}", r.name, r.detail)))?;
                // #11112: and each of its stages.
                sim::forms::bind_stages(&d.entry, form)
                    .map_err(|r| no(format!("{form}: {}: {}", r.name, r.detail)))?;
            }
        }
    }
    Ok(())
}

/// The way thread (0.135 R2): each lift's way search ([`engine::WayAsk::search`]), off the clock, in the order asked;
/// each answer goes back to the clock as [`Event::Way`]. However the thread ends, the clock is told
/// ([`Event::WaysGone`]), so no lift waits for a way that never comes.
fn way_searcher(events: Sender<Event>) -> std::io::Result<Sender<engine::Search>> {
    /// Says [`Event::WaysGone`] when the thread ends, by a return or by a panic.
    struct Gone(Sender<Event>);
    impl Drop for Gone {
        fn drop(&mut self) {
            let _ = self.0.send(Event::WaysGone);
        }
    }
    let (tx, rx) = channel::<engine::Search>();
    thread::Builder::new()
        .name("carry-way".into())
        .spawn(move || {
            let _gone = Gone(events.clone());
            // A crew's search goes on a slice at a time, in turn with what else is asked, so none waits for a long one.
            let mut waiting: VecDeque<engine::Search> = VecDeque::new();
            loop {
                if waiting.is_empty() {
                    match rx.recv() {
                        Ok(ask) => waiting.push_back(ask),
                        Err(_) => break,
                    }
                }
                waiting.extend(rx.try_iter());
                let Some(ask) = waiting.pop_front() else {
                    continue;
                };
                // A panic in one search refuses that lift, or tells that crew that no way was proven, so that it sets its
                // part down and its place is passed over; the thread goes on.
                fn caught<T>(search: impl FnOnce() -> R<T>) -> R<T> {
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(search)).unwrap_or_else(
                        |_| {
                            Err(Refusal {
                                name: "carry-unproven",
                                detail: "the way search failed".into(),
                            })
                        },
                    )
                }
                let back = match ask {
                    engine::Search::Lift(ask) => {
                        let way = caught(|| ask.search());
                        Event::Way(Box::new((*ask, way)))
                    }
                    engine::Search::Crew(mut ask) => {
                        let way =
                            caught(|| Ok(ask.go_on())).unwrap_or_else(|r| Some(Err((r, None))));
                        let Some(way) = way else {
                            waiting.push_back(engine::Search::Crew(ask));
                            continue;
                        };
                        Event::CrewWay(Box::new((*ask, way)))
                    }
                    engine::Search::Drive(mut ask) => {
                        let none = sim::courses::driven::Found::Unsure(None);
                        let found = caught(|| Ok(ask.go_on())).unwrap_or(Some(none));
                        let Some(found) = found else {
                            waiting.push_back(engine::Search::Drive(ask));
                            continue;
                        };
                        Event::DriveWay(Box::new((*ask, found)))
                    }
                };
                if events.send(back).is_err() {
                    break;
                }
            }
        })?;
    Ok(tx)
}

/// The edit checker's thread (G1b): each edit is checked (`replica::edit::check`) and planned (`sim::edit::plan_on`,
/// G2's safety guard on the town, G2b) on the newest frozen copy that stands at the version it was planned against
/// (and after the last edit committed), or after a second whatever it stands at, never on the live tree. G2 is given
/// that copy's open ground and its Souls' bodies ([`crate::buildsafe`], G1c), with the bodies the controller holds as
/// the clock last handed them off, walkers and the next corner of each walker's line among them (G1d): the plan cuts
/// only what the edit can affect on the checker's own town ([`buildsafe::TownCopy`], G1e), and the commit judges the
/// bodies (lookups only), so an edit that would bury a Soul, cut it off or change what it uses is refused by name,
/// naming the Soul. While no edit waits, the town is built (again) ahead of the next. With `creator` (G1e), the
/// creator is the one it names now.
///
/// The same thread checks a Soul's set-down (#3604, [`crate::setdown::check`]) on the same town, with the engine's
/// rules: a world with the engine and no creator has the thread for set-downs alone, and refuses every edit.
///
/// `fresh_wait` bounds its wait for the bodies at a job's tick: [`FRESH_WAIT`] on a free-running clock, none in
/// lockstep (S10c).
///
/// With `kept_ways` (#9127), the list of the crossings kept open with no room for a whole body is made again on that town
/// while no edit waits, after each that changed it.
///
/// With `births`, a set of the world's arrival naming a place Souls born at could not walk away from is refused by name
/// (#5006, [`arrival_stands`]), judged from the town's `entry` when one is known. From it too, places are filed where a
/// start files them (#10384).
#[allow(clippy::too_many_arguments)]
fn edit_checker(
    mut world: Option<edit::World>,
    mut set_downs: Option<(replica::tree::Rules, Minter)>,
    creator: Option<Arc<buildsafe::Creator>>,
    publisher: Arc<Publisher>,
    walkers: Arc<buildsafe::Moving>,
    events: Sender<Event>,
    (entries, closed): (Arc<replica::rules::json::Value>, Arc<crate::closed::Closed>),
    fresh_wait: Option<Duration>,
    (births, entry): (bool, Option<(Id, Vec3)>),
    mut place_classes: Option<crate::place_classes::Served>,
    mut kept_ways: Option<crate::kept_ways::List>,
    #[cfg(any(test, debug_assertions))] part_checked: Option<PartCheckHook>,
    #[cfg(any(test, debug_assertions))] places_judged: Option<PlacesJudgedHook>,
    #[cfg(any(test, debug_assertions))] set_down_planned: Option<SetDownPlannedHook>,
    jobs: check_jobs::Jobs,
) -> R<Sender<(u64, CheckJob)>> {
    let (tx, rx) = channel::<(u64, CheckJob)>();
    // The Souls' kinds: the edit world's, else the engine's rules' (a world checking set-downs alone, #3604).
    let kinds = match (&world, &set_downs) {
        (Some(w), _) => w.kinds.clone(),
        (None, Some((r, _))) => r.kinds.clone(),
        (None, None) => BTreeMap::new(),
    };
    // #9948: a set-down keeps clear of things that state a size and no boxes.
    if let Some((rules, _)) = &mut set_downs {
        rules.sizes = replica::tree::Sizes::all(&entries);
    }
    /// Says [`Event::EditsGone`] when the thread ends, by a return or by a panic (#8788).
    struct Gone(Sender<Event>);
    impl Drop for Gone {
        fn drop(&mut self) {
            let _ = self.0.send(Event::EditsGone);
        }
    }
    thread::Builder::new()
        .name("edit-check".into())
        .spawn(move || {
            // Dropped after `rx`: a job sent later is refused to its sender, so none is counted and never answered.
            let _gone = Gone(events.clone());
            let rx = rx;
            let mut town = buildsafe::TownCopy::new(kinds.clone());
            town.entry = entry;
            let mut catalog: Option<(Vec<String>, engine::Physical)> = None;
            // The kinds a form makes where a body stands, with their outlines (#6520), loaded as the forms load them.
            let mut made_kinds = acts::loaded(&entries);
            // #7820 A4: actor-to-stand reach for a legal endpoint at a place.
            let seat_reach = crate::moves::library()
                .map(|l| crate::edit_places::seat_reach(&l))
                .unwrap_or(replica::moves::REACH_MOST);
            // #11342: the points the forms of each kind walk to.
            let mut points = crate::shuts::Points::of(&entries);
            loop {
                // The tick whose bodies the job is checked against (S10).
                let (need, next) = match rx.recv_timeout(EDIT_IDLE) {
                    Ok((need, job)) => (need, Ok(job)),
                    Err(e) => (0, Err(e)),
                };
                let next = match next {
                    Err(RecvTimeoutError::Disconnected) => break,
                    Ok(CheckJob::Release(kept)) => {
                        drop(kept);
                        continue;
                    }
                    Ok(CheckJob::Spent(edits)) => {
                        drop(edits);
                        continue;
                    }
                    // #7688: the place classes judged again on this thread's town, with every committed edit
                    // installed; a panic or a failed write is the clock's fault by name, never the clock's stop.
                    Ok(CheckJob::PlaceClasses(job)) => {
                        let (now, touched) = *job;
                        town.add(walkers.take());
                        let copy = publisher.wait_for(walkers.edited(), Duration::from_secs(1));
                        let ground = buildsafe::open_ground(&copy);
                        let Some(served) = place_classes.as_mut() else {
                            if events.send(Event::PlacesNoneTake(Vec::new())).is_err() {
                                break;
                            }
                            continue;
                        };
                        // #7681: which things no class could take any place of, before and after.
                        let before = served.fact.none_take(&now);
                        let judged = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            town.on(&copy, ground, false)
                                .map(|t| served.edited(t, &now, &touched))
                        }));
                        let changed: Vec<(Id, bool)> = served
                            .fact
                            .none_take(&now)
                            .into_iter()
                            .filter(|(t, none)| before.get(t) != Some(none))
                            .collect();
                        let failed = match judged {
                            Ok(Some(Ok(_)) | None) => None,
                            Ok(Some(Err(e))) => Some(format!("not written: {e}")),
                            Err(_) => {
                                town.reset();
                                Some("judging panicked".into())
                            }
                        };
                        if let Some(why) = failed
                            && events.send(Event::PlaceClassesFailed(why)).is_err()
                        {
                            break;
                        }
                        #[cfg(any(test, debug_assertions))]
                        if let Some(hook) = &places_judged {
                            hook();
                        }
                        // Last, and always: the clock counts this answer (#8788).
                        if events.send(Event::PlacesNoneTake(changed)).is_err() {
                            break;
                        }
                        continue;
                    }
                    // B12b: only placing, on the surfaces kept with the edit; no check, plan, rebuild or map.
                    Ok(CheckJob::Reprepare(job)) => {
                        let (id, mut checked, bases) = *job;
                        let placed = jobs.caught("reprepare", || match checked.4.as_mut() {
                            Some(maps) => maps.reprepare(&bases),
                            None => Err(Refused {
                                op: None,
                                name: "edit.body-stale",
                                detail: sim::controller::BODY_MOVED.into(),
                            }),
                        });
                        let placed = placed.unwrap_or_else(|| {
                            Err(Refused {
                                op: None,
                                name: EDIT_FAILED,
                                detail: check_jobs::PLACED.into(),
                            })
                        });
                        let result = placed.map(|()| checked);
                        if events.send(Event::Edited(Box::new((id, result, None)))).is_err() {
                            break;
                        }
                        continue;
                    }
                    Ok(CheckJob::PlaceUndo(job)) => {
                        let (id, mut checked, bases) = *job;
                        let placed = jobs.caught("place-undo", || {
                            checked.maps.as_mut().map_or(Ok(()), |m| m.reprepare(&bases))
                        });
                        let placed = placed.unwrap_or_else(|| {
                            Err(Refused {
                                op: None,
                                name: EDIT_FAILED,
                                detail: check_jobs::PLACED.into(),
                            })
                        });
                        let result = placed.map(|()| checked);
                        if events.send(Event::Undone(Box::new((id, result)))).is_err() {
                            break;
                        }
                        continue;
                    }
                    Ok(CheckJob::PlaceOwed(job)) => {
                        let (back, bases) = *job;
                        let failed = back.failed();
                        let back = jobs.caught("place-owed", || back.place_again(&bases));
                        let back = back.unwrap_or(failed);
                        if events.send(Event::Owed(Box::new(back))).is_err() {
                            break;
                        }
                        continue;
                    }
                    next => next,
                };
                // Each edit committed since, on the town; a copy that holds them all, for a town built whole.
                town.add(walkers.take());
                let edited = walkers.edited();
                let job = match next {
                    Ok(job) => job,
                    Err(_) => {
                        // #7688: a place-classes file whose write failed, written again.
                        if let Some(Err(e)) = place_classes.as_mut().and_then(|s| s.retry())
                            && events
                                .send(Event::PlaceClassesFailed(format!("not written: {e}")))
                                .is_err()
                        {
                            break;
                        }
                        let copy = publisher.wait_for(edited, Duration::from_secs(1));
                        let ground = buildsafe::open_ground(&copy);
                        // Nobody asked for it: one that fails is said in the log.
                        let _: R<()> = jobs.on_town(&mut town, ("idle", ""), |town| {
                            town.on(&copy, ground, true);
                            Ok(())
                        });
                        #[cfg(debug_assertions)]
                        if let Some(own) = town.on(&copy, ground, true) {
                            owed_map::compare_own(&copy, edited, own);
                        }
                        // #9127: once no edit waits, never in an edit's own time. It only tells: a panic ends the
                        // telling, not the thread.
                        if let Some(list) = kept_ways.as_mut()
                            && let Some(own) = town.if_changed()
                        {
                            let said = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                list.renew(own)
                            }));
                            match said {
                                Ok(line) => line.iter().for_each(|l| eprintln!("{l}")),
                                Err(_) => {
                                    town.reset();
                                    kept_ways = None;
                                    eprintln!(
                                        "worldd: the list of crossings with no room for a whole body panicked: not \
                                         made again until the next start"
                                    );
                                }
                            }
                        }
                        continue;
                    }
                };
                #[cfg(test)]
                while world.as_ref().is_some_and(|w| tests::held(w.creator)) {
                    thread::sleep(Duration::from_millis(1));
                }
                // The creator whose test is told when this job's result is on the clock's queue ([`tests::sent`]).
                #[cfg(test)]
                let sent_for = world.as_ref().map(|w| w.creator);
                let (id, (e, stood, through), reserved, reserved_end) = match job {
                    CheckJob::Edit(id, e, reserved, end) => {
                        let e = (e.edit.clone(), e.stood.clone(), e.through.clone());
                        (id, e, reserved, end)
                    }
                    // An undo or a redo (#3694): the creator, G2's rule and the maps on its previewed part.
                    CheckJob::Undo(job) => {
                        let (id, actor, redo, would) = *job;
                        // Its time by stage, as an edit's (#5216, #8714).
                        let stages = measures::EditStages::start();
                        let (snapshot, late) = match walkers.fresh(need, fresh_wait) {
                            Ok(s) => (s, false),
                            Err(s) => (s, true),
                        };
                        let needed = snapshot
                            .map
                            .as_ref()
                            .map_or(edited, |m| edited.max(m.version));
                        let copy = publisher.wait_for(needed, Duration::from_secs(1));
                        stages.end(measures::EDIT_BASIS);
                        let who = match (&world, &creator) {
                            (None, _) => Ok(None),
                            (Some(w), c) => {
                                let own = Ok(Some(w.creator));
                                c.as_ref().map_or(own, |c| c.admits(actor))
                            }
                        };
                        // A panic in it is answered by name, as in an edit's (#3958).
                        let checked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            #[cfg(test)]
                            if world.as_ref().is_some_and(|w| tests::breaks(w.creator)) {
                                panic!("a test's panic in an undo's check");
                            }
                            if late || copy.version() < needed {
                                return Err(Refused {
                                    op: None,
                                    name: "edit.stale",
                                    detail: if late {
                                        "the bodies at the job's tick were not built in time".into()
                                    } else {
                                        "the published copy has not reached the map basis".into()
                                    },
                                });
                            }
                            crate::undo::check(
                                crate::undo::Ask {
                                    actor,
                                    creator: who?,
                                    redo,
                                    would,
                                    copy: &copy,
                                    kinds: &kinds,
                                    entries: &entries,
                                    moving: &snapshot.bodies,
                                    sizes: &snapshot.classes,
                                    source: snapshot.map.as_deref(),
                                    movers: &snapshot.movers,
                                    stages: &stages,
                                    awaited: &|| walkers.awaited(id),
                                },
                                &mut town,
                            )
                        }))
                        .unwrap_or_else(|p| Err(check_panicked(&mut town, p.as_ref())));
                        measures::EDIT_CHECKS.checked(&stages);
                        if events.send(Event::Undone(Box::new((id, checked)))).is_err() {
                            break;
                        }
                        continue;
                    }
                    // A Soul's set-down (#3604): E4's plan, part and G2's rule on the town, off the clock; and, for a
                    // thing walkers go round, the walkers' maps from the same basis an edit's are prepared from.
                    CheckJob::SetDown(a) => {
                        let (snapshot, late) = match walkers.fresh(need, fresh_wait) {
                            Ok(s) => (s, false),
                            Err(s) => (s, true),
                        };
                        let needed = snapshot
                            .map
                            .as_ref()
                            .map_or(edited, |m| edited.max(m.version))
                            .max(a.planned);
                        let copy = publisher.wait_for(needed, Duration::from_secs(1));
                        let ground = buildsafe::open_ground(&copy);
                        let said = ("set-down", check_jobs::SET_DOWN);
                        let checked = jobs.on_town(&mut town, said, |town| {
                            #[cfg(any(test, debug_assertions))]
                            if let Some(hook) = &set_down_planned {
                                hook();
                            }
                            let checked = match &mut set_downs {
                                _ if late || copy.version() < needed => Err(Told::from(Refusal {
                                    name: "edit.stale",
                                    detail: if late {
                                        "the bodies at the job's tick were not built in time".into()
                                    } else {
                                        "the published copy has not reached the map basis".into()
                                    },
                                })),
                                Some((rules, mint)) => {
                                    let souls = buildsafe::souls(&copy, &kinds);
                                    let bodies = buildsafe::judged(souls.clone(), &snapshot.bodies);
                                    let t = town.on(&copy, ground, false);
                                    let classes = &snapshot.classes;
                                    let said = (&*entries, &*closed);
                                    crate::setdown::check(
                                        &a, &copy, said, t, rules, mint, &bodies, classes, souls,
                                    )
                                }
                                None => Err(Told::from(Refusal {
                                    name: "setdown-off",
                                    detail: String::new(),
                                })),
                            };
                            checked.and_then(|c| {
                                let maps = match (&snapshot.map, c.walk) {
                                    (Some(source), true) => {
                                        let p = sim::setdown::part(
                                            copy.header(),
                                            copy.version(),
                                            a.at,
                                            a.soul,
                                            Cause::Intent(a.id),
                                            c.entries.clone(),
                                        )?;
                                        let maps = buildsafe::PreparedMaps::prepare_part(
                                            &copy,
                                            Arc::new(p),
                                            source,
                                            &snapshot.movers,
                                        )
                                        .map_err(|r| Refusal {
                                            name: r.name,
                                            detail: r.detail,
                                        })?;
                                        Some(maps)
                                    }
                                    _ => None,
                                };
                                Ok((c, maps))
                            })
                        });
                        if events
                            .send(Event::SetDown(Box::new((a.id, checked))))
                            .is_err()
                        {
                            break;
                        }
                        continue;
                    }
                    // A form's things made where its body stands (#6520): E4's makes and G2's rule on the town, off
                    // the clock, as a set-down's; flat things only, so no walkers' maps.
                    // #7820: a form run's entries that move a thing walkers go round: the walkers' maps from their
                    // part, on the same basis a set-down's are prepared from.
                    CheckJob::Held(job) => {
                        let (id, mut effects, planned) = *job;
                        let (snapshot, late) = match walkers.fresh(need, fresh_wait) {
                            Ok(s) => (s, false),
                            Err(s) => (s, true),
                        };
                        let needed = snapshot
                            .map
                            .as_ref()
                            .map_or(edited, |m| edited.max(m.version))
                            .max(planned);
                        let copy = publisher.wait_for(needed, Duration::from_secs(1));
                        let checked = jobs.caught("held", || if late || copy.version() < needed {
                            Err(Refusal {
                                name: "edit.stale",
                                detail: if late {
                                    "the bodies at the job's tick were not built in time".into()
                                } else {
                                    "the published copy has not reached the map basis".into()
                                },
                            })
                        } else {
                            for (k, e) in effects.iter_mut().enumerate() {
                                e.envelope.sequence = copy.version() + k as u64;
                            }
                            match &snapshot.map {
                                None => Ok(None),
                                Some(source) => {
                                    let of =
                                        (&snapshot.bodies[..], &snapshot.classes, &snapshot.locks);
                                    // What it changes of what stands is judged first (#11564): who is in the way is
                                    // named, and no map is cut for it.
                                    crate::follows::Judged::of(
                                        &copy,
                                        &mut town,
                                        (&kinds, &entries),
                                        of,
                                        &effects,
                                    )
                                    .and_then(|standing| {
                                        let p = part_of(copy.header(), &effects)?;
                                        let mut maps = buildsafe::PreparedMaps::prepare_part(
                                            &copy,
                                            Arc::new(p),
                                            source,
                                            &snapshot.movers,
                                        )
                                        .map_err(|r| Refusal {
                                            name: r.name,
                                            detail: r.detail,
                                        })?;
                                        maps.standing = standing.map(Box::new);
                                        Ok(Some(maps))
                                    })
                                }
                            }
                        });
                        let checked =
                            checked.unwrap_or_else(|| Err(check_jobs::failed(check_jobs::HELD)));
                        if events.send(Event::Held(Box::new((id, checked)))).is_err() {
                            break;
                        }
                        continue;
                    }
                    // #10418: several of the last two, on one map.
                    CheckJob::Several(all) => {
                        let (snapshot, late) = match walkers.fresh(need, fresh_wait) {
                            Ok(s) => (s, false),
                            Err(s) => (s, true),
                        };
                        let needed = snapshot
                            .map
                            .as_ref()
                            .map_or(edited, |m| edited.max(m.version))
                            .max(several::asked_on(&all));
                        let copy = publisher.wait_for(needed, Duration::from_secs(1));
                        let planned = || {
                            #[cfg(any(test, debug_assertions))]
                            if let Some(hook) = &set_down_planned {
                                hook();
                            }
                        };
                        let on = several::On {
                            copy: &copy,
                            snapshot: &snapshot,
                            kinds: &kinds,
                            entries: &entries,
                            closed: &closed,
                            jobs: &jobs,
                            planned: &planned,
                        };
                        let began = Instant::now();
                        let back = match late || copy.version() < needed {
                            true => several::unseen(all),
                            false => several::check(all, &on, &mut set_downs, &mut town),
                        };
                        measures::SHARED_MAPS.took(began.elapsed());
                        if events.send(Event::Several(Box::new(back))).is_err() {
                            break;
                        }
                        continue;
                    }
                    CheckJob::Make(job) => {
                        let (key, a) = *job;
                        let (snapshot, late) = match walkers.fresh(need, fresh_wait) {
                            Ok(s) => (s, false),
                            Err(s) => (s, true),
                        };
                        let needed = snapshot
                            .map
                            .as_ref()
                            .map_or(edited, |m| edited.max(m.version))
                            .max(a.planned);
                        let copy = publisher.wait_for(needed, Duration::from_secs(1));
                        let ground = buildsafe::open_ground(&copy);
                        let said = ("make", check_jobs::MAKE);
                        let checked = jobs.on_town(&mut town, said, |town| {
                        // Each kind as the world's header pins it, read as the one loaded here of its plain name.
                        for k in &a.kinds {
                            if made_kinds.get(k.as_str()).is_none()
                                && let Some(n) = made_kinds.admits().into_keys().find(|n| {
                                    replica::world_model::plain(n)
                                        == replica::world_model::plain(k.as_str())
                                })
                            {
                                made_kinds.also_named(k.as_str(), &n);
                            }
                        }
                        match &mut set_downs {
                            _ if late || copy.version() < needed => Err(Refusal {
                                name: "edit.stale",
                                detail: if late {
                                    "the bodies at the job's tick were not built in time".into()
                                } else {
                                    "the published copy has not reached the map basis".into()
                                },
                            }),
                            Some((rules, mint)) => {
                                let souls = buildsafe::souls(&copy, &kinds);
                                let bodies = buildsafe::judged(souls.clone(), &snapshot.bodies);
                                let t = town.on(&copy, ground, false);
                                crate::setdown::check_makes(
                                    &a,
                                    &copy,
                                    &entries,
                                    t,
                                    rules,
                                    &made_kinds,
                                    mint,
                                    &bodies,
                                    &snapshot.classes,
                                    souls,
                                )
                            }
                            None => Err(Refusal {
                                name: "setdown-off",
                                detail: String::new(),
                            }),
                        }
                        });
                        if events.send(Event::Made(Box::new((key, checked)))).is_err() {
                            break;
                        }
                        continue;
                    }
                    // A crew's take or seating (0.135 A2): the walkers' maps from its part, as a set-down's.
                    CheckJob::Part(job) => {
                        let (r, planned, mut times) = *job;
                        times.begun();
                        let (snapshot, late) = match walkers.fresh(need, fresh_wait) {
                            Ok(s) => (s, false),
                            Err(s) => (s, true),
                        };
                        let needed = snapshot
                            .map
                            .as_ref()
                            .map_or(edited, |m| edited.max(m.version))
                            .max(planned);
                        let copy = publisher.wait_for(needed, Duration::from_secs(1));
                        let mut unsafe_bodies = Vec::new();
                        let name = format!("part {:?}", r.step);
                        let said = (name.as_str(), check_jobs::of_step(r.step));
                        let checked = jobs.on_town(&mut town, said, |town| match &snapshot.map {
                            _ if late || copy.version() < needed => Err(Refusal {
                                name: "edit.stale",
                                detail: if late {
                                    "the bodies at the job's tick were not built in time".into()
                                } else {
                                    "the published copy has not reached the map basis".into()
                                },
                            }),
                            Some(source) => {
                                let mut effects = r.town_part();
                                for (k, e) in effects.iter_mut().enumerate() {
                                    e.envelope.sequence = copy.version() + k as u64;
                                }
                                // G2's rule on the seating as walkers see it, its guard kept for the commit.
                                let holders = crew_holders(&r);
                                let mut souls = buildsafe::souls(&copy, &kinds);
                                souls.retain(|w| !holders.contains(&w.body));
                                let mut bodies = buildsafe::judged(souls.clone(), &snapshot.bodies);
                                bodies.retain(|w| !holders.contains(&w.body));
                                part_of(copy.header(), &effects).and_then(|p| {
                                    let ground = buildsafe::open_ground(&copy);
                                    let t = town.on(&copy, ground, false).ok_or(Refusal {
                                        name: "part.no-ground",
                                        detail: "the zone has no open ground".into(),
                                    })?;
                                    let known = sim::edit::safety::Known::of(t);
                                    // #7230: each body on its own class's map, as the walkers' map cuts round it.
                                    let ((guard, class_guards, v), rebuilt) =
                                        sim::edit::safety::check_kept_classes(
                                            copy.tree(),
                                            copy.header(),
                                            &p,
                                            &bodies,
                                            &known,
                                            &snapshot.classes,
                                        )
                                        .map_err(|e| {
                                            Refusal {
                                                name: "part.unsafe-check",
                                                detail: e,
                                            }
                                        })?;
                                    if let Some(why) = rebuilt.why {
                                        eprintln!(
                                            "worldd: carry.ground-whole: the whole ground is cut for a crew's part: {why}"
                                        );
                                    }
                                    // The ground the guard built is the walkers' too, on the same basis (#9242).
                                    let kept =
                                        sim::edit::PlannedMap::of(p.clone(), &known, rebuilt);
                                    // The bodies in the way are kept by name: a landing waits for them (#7128).
                                    if let Err(error) = crate::setdown::part_verdict(&v) {
                                        unsafe_bodies = error.unsafe_bodies;
                                        return Err(error.reason);
                                    }
                                    let mut ground_check =
                                        ground_put_clear(&copy, t.ground, &r, &p)?;
                                    if r.step == crate::assembly::Step::Probe {
                                        // The same mapless landing that supersedes
                                        // a ground put can invalidate this probe.
                                        ground_check = Some(GroundCheck::Put(copy.version()));
                                    }
                                    let p = Arc::new(p);
                                    let refused = |e: Refused| Refusal {
                                        name: e.name,
                                        detail: e.detail,
                                    };
                                    let maps = match buildsafe::PreparedMaps::prepare_kept(
                                        &copy,
                                        Arc::clone(&p),
                                        kept,
                                        source,
                                        &snapshot.movers,
                                    ) {
                                        Ok(maps) => Some(maps),
                                        // #7128: a landing's own holder left inside its footprint has no place on
                                        // the prepared ground. When every body off it is a holder (the ground is
                                        // prepared for the others), the part is written without prepared maps,
                                        // judged again at its commit, and the walkers' ground rebuilt from it,
                                        // which steps the holder out, as a set-down's always was.
                                        Err(e)
                                            if e.name == "off-surface" && !holders.is_empty() =>
                                        {
                                            let others: Vec<_> = snapshot
                                                .movers
                                                .iter()
                                                .filter(|m| !holders.contains(&m.moved.id))
                                                .cloned()
                                                .collect();
                                            buildsafe::PreparedMaps::prepare_part(
                                                &copy,
                                                Arc::clone(&p),
                                                source,
                                                &others,
                                            )
                                            .map_err(refused)?;
                                            None
                                        }
                                        Err(e) => return Err(refused(e)),
                                    };
                                    // A served test's landing written as one whose holder is inside its footprint.
                                    #[cfg(debug_assertions)]
                                    let maps = maps.filter(|_| {
                                        r.step != crate::assembly::Step::GenericLanding
                                            || std::env::var_os("WORLDD_TEST_UNMAPPED_LANDING")
                                                .is_none()
                                    });
                                    if maps.is_none()
                                        && r.step == crate::assembly::Step::GenericLanding
                                    {
                                        ground_check =
                                            Some(GroundCheck::UnmappedLanding(copy.version()));
                                    }
                                    Ok(Some(PartMaps {
                                        ground_check,
                                        maps,
                                        guard,
                                        class_guards,
                                        souls,
                                        holders,
                                    }))
                                })
                            }
                            // A seating changes what walkers go round: never written without their maps, as a set-down's.
                            None => Err(Refusal {
                                name: "edit.map-unchecked",
                                detail: "no walkers' map was prepared for the seating".into(),
                            }),
                        });
                        let checked = checked.map_err(|reason: Refusal| crate::setdown::PartRefusal {
                            reason,
                            unsafe_bodies,
                        });
                        #[cfg(any(test, debug_assertions))]
                        if let Some(hook) = &part_checked {
                            hook(&r, part_maps_prepared(&checked));
                        }
                        times.ended();
                        if events
                            .send(Event::Part(Box::new((r, checked, Some(times)))))
                            .is_err()
                        {
                            break;
                        }
                        continue;
                    }
                    CheckJob::Owed(ask) => {
                        // The snapshot first: the town then has every commit its map holds, and one more only makes
                        // the answer stale. Nothing is waited for here ([`owed_map::ask`]).
                        let snapshot = walkers.current();
                        town.add(walkers.take());
                        let needed = walkers.edited();
                        let copy = publisher.wait_for(needed, Duration::ZERO);
                        let ground = buildsafe::open_ground(&copy);
                        let own = if copy.version() < needed {
                            Err(owed_map::NoMap::stale(
                                "the world at the last edit is not published yet",
                            ))
                        } else {
                            jobs.on_town(&mut town, ("owed", check_jobs::PLACED), |town| match town
                                .on(&copy, ground, false)
                            {
                                Some(t) if owed_map::unseen(t, &ask) => {
                                    walkers.seed_again();
                                    Err(owed_map::NoMap::stale(
                                        "the checker's town is read from the walkers' again",
                                    ))
                                }
                                Some(t) => Ok(t.duplicate()),
                                None => Err(owed_map::NoMap::stale("no ground to add the load to")),
                            })
                        };
                        let souls = buildsafe::souls(&copy, &kinds);
                        if !owed_map::ask(*ask, own, souls, snapshot, &events) {
                            break;
                        }
                        continue;
                    }
                    CheckJob::Reprepare(_)
                    | CheckJob::PlaceUndo(_)
                    | CheckJob::PlaceOwed(_)
                    | CheckJob::Release(_)
                    | CheckJob::Spent(_)
                    | CheckJob::PlaceClasses(_) => {
                        continue;
                    }
                    CheckJob::Wear(request) => {
                        let request = *request;
                        let copy = publisher.wait_for(request.version, Duration::from_secs(1));
                        let result = jobs.caught("wear", || request.check(&copy));
                        let result =
                            result.unwrap_or_else(|| Err(check_jobs::failed(check_jobs::WEAR)));
                        if events
                            .send(Event::Worn(Box::new((request, result))))
                            .is_err()
                        {
                            break;
                        }
                        continue;
                    }
                };
                // Where the check's time goes, by stage (#5216): `edit_check` in `health.json`.
                let stages = measures::EditStages::start();
                let (snapshot, late) = match walkers.fresh(need, fresh_wait) {
                    Ok(s) => (s, false),
                    Err(s) => (s, true),
                };
                let source = snapshot.map.as_ref();
                let needed = source
                    .as_ref()
                    .map_or(edited, |m| edited.max(m.version))
                    .max(e.planned);
                let copy = publisher.wait_for(needed, Duration::from_secs(1));
                let ground = buildsafe::open_ground(&copy);
                stages.end(measures::EDIT_BASIS);
                let Some(world) = world.as_mut() else {
                    let r = Err(Refused {
                        op: None,
                        name: "edit.not-the-creator",
                        detail: "the world takes no edits".into(),
                    });
                    if events.send(Event::Edited(Box::new((id, r, None)))).is_err() {
                        break;
                    }
                    continue;
                };
                let own = Ok(Some(world.creator));
                let actor = e.actor;
                let who = creator.as_ref().map_or(own, |c| c.admits(actor));
                // An operator of the site changes what is in the open: the rest is not there for its edit.
                let mut e = e;
                let mut unseen = crate::closed::Unseen::default();
                let who = who.and_then(|c| {
                    if replica::operator::acts(e.actor) {
                        unseen = closed.unseen_to_operator(copy.tree(), &mut e.ops)?;
                    }
                    Ok(c)
                });
                // #5006: the place a set of the world's arrival names, judged once the check takes the edit.
                let arriving = births.then_some(entry).zip(arrival_named(&e));
                let mut spot = None;
                // #3958: a panic in the check or the plan answers the edit by name and keeps the thread (and every
                // edit after it) going, on a town built again.
                let checked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let checked = match who {
                        _ if late || copy.version() < needed => Err(Refused {
                            op: None,
                            name: "edit.stale",
                            detail: if late {
                                "the bodies at the job's tick were not built in time".into()
                            } else {
                                "the published copy has not reached the map basis".into()
                            },
                        }),
                        Err(refused) => Err(refused),
                        Ok(Some(c)) => {
                            let basis = definition_basis(copy.tree());
                            if catalog.as_ref().is_none_or(|(key, _)| key != &basis) {
                                catalog = Some((
                                    basis.clone(),
                                    engine::Physical::current(&entries, copy.tree()),
                                ));
                            }
                            let current = &catalog.as_ref().unwrap().1;
                            let update = current.after(&entries, copy.tree(), &e.ops)?;
                            let proposed = update.as_ref().unwrap_or(current);
                            let structure = Arc::clone(&proposed.structure);
                            let physical = Arc::clone(&proposed.entries);
                            world.creator = c;
                            let mut e = e;
                            // #9928: the edit as it was sent, before anything is added to it; one of somebody who may
                            // not edit is refused for that below, and told nothing of the thing.
                            let brought = if edit::claims::admits(&e, &copy, c) {
                                crate::state_values::judged(&mut e, &entries, copy.tree())?
                            } else {
                                None
                            };
                            buildsafe::with_buildings(&mut e, &entries, &world.kinds, copy.tree())
                                .and_then(|parts| {
                                    let entries = Arc::clone(&physical);
                                    buildsafe::stand_as_kinds(
                                        &mut e, &entries, &structure, &parts,
                                    )?;
                                    buildsafe::rest_as_kinds(&mut e, &entries, copy.tree(), &parts);
                                    // One that brings things in as they stood keeps the heights its file says (#11249).
                                    if stood.is_none() {
                                        buildsafe::float_as_kinds(
                                            &mut e,
                                            &entries,
                                            copy.tree(),
                                            ground,
                                        );
                                    }
                                    crate::assembly::turned_into_slots(
                                        &mut e,
                                        &entries,
                                        copy.tree(),
                                    );
                                    creator_resting_solids(
                                        &mut e, &copy, world, &entries, &structure, &parts,
                                    )?;
                                    crate::assembly::places_there(&e, &entries, copy.tree())?;
                                    crate::assembly::placed_in_slots(&mut e, copy.tree())?;
                                    // A part placed into a bay's slot joins as a Soul's put joins it (racks, lane C).
                                    crate::edit_joins::with_joins(
                                        &mut e, &copy, world, &structure,
                                    )?;
                                    // A thing laid along a line that is walked has its floor in the same edit (#11070).
                                    crate::decks::with_decks(
                                        &mut e,
                                        &copy,
                                        world,
                                        (&entries, ground),
                                    )?;
                                    // What stands of a thing follows its state in the same edit (#11564).
                                    crate::follows::with_follows(&mut e, &entries, copy.tree())?;
                                    let checked = edit::check(e, &copy, world)?;
                                    let checked = checked.with_stood(stood, c)?;
                                    let checked = checked.with_through(through, c)?;
                                    check_reservation(&checked.edit, &reserved, reserved_end)?;
                                    Ok(checked)
                                })
                                .and_then(|c| definitions_form_checked(&c).map(|()| c))
                                .and_then(|c| {
                                    crate::made_things::checked(&c.edit, &entries, copy.tree())
                                        .map(|()| c)
                                })
                                // No slot is left with more things than it holds (#11380).
                                .and_then(|c| {
                                    crate::slot_room::within(&c.edit, &physical, copy.tree())
                                        .map(|()| c)
                                })
                                .map(|c| (basis, update, physical, brought, c))
                        }
                        Ok(None) => Err(Refused {
                            op: None,
                            name: "edit.not-the-creator",
                            detail: "the world's record names no creator".into(),
                        }),
                    };
                    stages.end(measures::EDIT_CHECK);
                    checked
                        .and_then(|(basis, update, physical, brought, c)| {
                            let t = town.on(&copy, ground, false);
                            // #5006: a creator's arrival place Souls born at could walk away from, judged on the town.
                            if let (Some(t), Some((from, set))) = (t.as_deref(), arriving) {
                                arrival_stands(&copy, t, from, set)?;
                            }
                            let known = t.map(|t| Known::of(t));
                            stages.end(measures::EDIT_TOWN);
                            // Planned with the ids the commit will mint, so its guard's ground is the map's (#3743).
                            let planned = sim::edit::plan_classes(
                                c,
                                &copy,
                                ground,
                                known.as_ref(),
                                snapshot.classes.values().copied(),
                                reserved.clone(),
                            );
                            stages.end(measures::EDIT_PLAN);
                            planned.map(|p| (basis, update, physical, brought, p))
                        })
                        .and_then(|(basis, update, physical, brought, mut p)| {
                            let awaited = || walkers.awaited(id);
                            #[cfg(debug_assertions)]
                            test_look(&awaited);
                            if !awaited() {
                                return Err(crate::edit_places::ended());
                            }
                            let kept = p.take_map();
                            // #11642: joined parts may stand into each other, before the clock as on it; #11654: nothing goes
                            // through a build on purpose.
                            if let Some((_, current)) = &catalog {
                                p = p.joined_by(&update.as_ref().unwrap_or(current).structure);
                            }
                            let (mut places, places_part) =
                                crate::edit_places::Projection::prepare(
                                    &copy,
                                    &p,
                                    &entries,
                                    reserved.clone(),
                                )
                                .inspect_err(|r| {
                                    if r.name == sim::edit::safety::OVERLAPS {
                                        spot = p.instead(&sim::structure::Structure::default());
                                    }
                                })?;
                            let tree = buildsafe::souls(&copy, &world.kinds);
                            let souls = buildsafe::judged(tree, &snapshot.bodies);
                            // Nothing is placed onto a Soul: not inside a placed thing's bounds (racks, lane C).
                            buildsafe::bounds_clear(
                                &copy,
                                &p,
                                &physical,
                                &souls,
                                &|body| {
                                    let mut there = snapshot.movers.iter();
                                    there.any(|b| b.moved.id == body && b.free_on_its_feet())
                                },
                                reserved.clone(),
                            )?;
                            stages.end(measures::EDIT_PLACES);
                            let maps = source
                                .map(|source| {
                                    buildsafe::PreparedMaps::prepare_classes(
                                        &copy,
                                        &p,
                                        kept,
                                        reserved.clone(),
                                        &souls,
                                        source,
                                        &snapshot.classes,
                                        &snapshot.movers,
                                    )
                                })
                                .transpose()?;
                            // #7820 A4: final stand admission on this batch's geometry, including new doorways.
                            let live = maps.as_ref().and_then(|m| m.live.as_ref());
                            let mut after = None;
                            if let Some(t) = town.on(&copy, ground, false) {
                                let ground = crate::edit_places::Projection::ground_after;
                                match ground(t, &places_part, live) {
                                    Ok(t) => {
                                        let t = after.insert(t);
                                        places.stands_on(t, entry, Some(seat_reach), &awaited)?;
                                    }
                                    // No place needs it, and what the edit shuts off goes unsaid.
                                    Err(_) if places.no_places() => {}
                                    Err(e) => return Err(e),
                                }
                            }
                            stages.end(measures::EDIT_MAPS);
                            if let Some(live) = maps.as_ref().and_then(|m| m.live.as_ref()) {
                                let classes = live.whole_classes();
                                stages.ground(
                                    live.whole() || !classes.is_empty(),
                                    live.why.or_else(|| classes.iter().find_map(|(_, w)| *w)),
                                    live.squares(),
                                    live.buildings(),
                                );
                            }
                            // #11342: what it shuts off that was open: said, and never refused.
                            let mut said = values_brought(brought);
                            if let Some(after) = &mut after
                                && let Some(t) = town.on(&copy, ground, false)
                            {
                                let hidden = |id| {
                                    replica::operator::acts(actor)
                                        && closed.hidden_from_all(copy.tree(), id)
                                };
                                t.enter_anew(entry);
                                after.enter_anew(entry);
                                let guard = p.guard();
                                let shuts = crate::shuts::of(t, after, &guard, &entries, &mut points);
                                let ways = crate::shuts::ways(&shuts, t);
                                // #11654: where the one thing it puts would leave them open.
                                let clear = match ways.is_empty() {
                                    true => None,
                                    false => p.clear_of(&after.tree, after.ground, &ways),
                                };
                                let shuts = crate::shuts::said(
                                    &shuts,
                                    (&*t, &*after),
                                    &guard,
                                    &hidden,
                                    clear.as_ref(),
                                );
                                t.enter(None);
                                said = crate::undo::said::and(said, shuts);
                                // #11801: a window it puts where the wall stays shut: said, and never refused.
                                let (was, is) = (&t.tree, &after.tree);
                                let nothing = crate::opens_nothing::of(is, after.ground, &places_part, &entries);
                                let nothing = crate::opens_nothing::said(&nothing, (was, is), after.ground, &hidden);
                                said = crate::undo::said::and(said, nothing);
                                if let Some(said) = &mut said {
                                    said.next = clear;
                                }
                            }
                            stages.end(measures::EDIT_SHUTS);
                            Ok((
                                p,
                                souls,
                                snapshot.classes.clone(),
                                reserved,
                                maps,
                                places,
                                (basis, update),
                                said,
                            ))
                        })
                }))
                .unwrap_or_else(|p| Err(check_panicked(&mut town, p.as_ref())))
                .map_err(|r| unseen.as_sent(r));
                measures::EDIT_CHECKS.checked(&stages);
                if events.send(Event::Edited(Box::new((id, checked, spot)))).is_err() {
                    break;
                }
                #[cfg(test)]
                if let Some(creator) = sent_for {
                    tests::sent(creator);
                }
            }
        })
        .map_err(io)?;
    Ok(tx)
}

/// A debug build's long look (#10418): each edit is looked at for `$WORLDD_TEST_LOOK_MS` more, while somebody waits for
/// it. Unset, not at all; a release build has no such code.
#[cfg(debug_assertions)]
fn test_look(awaited: &dyn Fn() -> bool) {
    let ms = std::env::var("WORLDD_TEST_LOOK_MS").ok();
    let ms: u64 = ms.and_then(|ms| ms.parse().ok()).unwrap_or(0);
    for _ in 0..ms / 5 {
        if !awaited() {
            return;
        }
        thread::sleep(Duration::from_millis(5));
    }
}

/// No checker for an edit or an undo.
fn no_checker() -> Refused {
    Refused {
        op: None,
        name: EDIT_NO_CHECKER,
        detail: "the world's edit checker is not running".into(),
    }
}

/// No checker for what else makes the walkers a new map.
fn no_map() -> Refusal {
    Refusal {
        name: "edit.map-unchecked",
        detail: "no checker for the walkers' maps".into(),
    }
}

/// #10418: an edit, or an undo, among so many on foot that its bodies were placed [`PLACED_AGAIN`] times for nothing.
fn never_still() -> Refused {
    Refused {
        op: None,
        name: "edit.body-stale",
        detail: format!(
            "somebody came, went or walked on where it changes the ground, each of the {PLACED_AGAIN} times it was \
             looked at; next: ask again once fewer are there"
        ),
    }
}

/// #10418: whether an edit was refused since the walkers' map is another one than it was looked at on: it is looked at
/// again, on the one they have now.
fn map_changed(r: &Refused) -> bool {
    matches!(r.name, "edit.stale" | "body-class-unprepared")
}

/// #7820: how many times a form run's held entries are prepared again when their maps went stale.
const HELD_TRIES: u8 = 8;

/// #7820: one intent's form entries that move a thing walkers go round, held until the walkers' maps are prepared
/// from them ([`Clock::hold_solids`]): the complete effect group and its stale-map retry count.
struct Held {
    first: Vec<Effect>,
    tries: u8,
    /// When it began to wait for its map (#10418): its run is given that time back.
    since: Micros,
}

/// #8271: a check-only edit that carries words (an event's): refused, since a check keeps none in the text store.
const CHECK_WORDS: &str = "edit.check-has-words";
/// A job of the edit checker that could not be worked out (#3958 an edit, an undo or a redo, #10427 any other):
/// answered by this name.
pub(crate) const EDIT_FAILED: &str = "edit.failed";
/// An edit sent when the checker's thread is gone (#3958): answered by this name, never left open.
const EDIT_NO_CHECKER: &str = "edit.no-checker";

/// What an edit, an undo or a redo whose check panicked is answered: `town` is built whole again for the next one, its
/// classes prepared (#6285).
fn check_panicked(town: &mut buildsafe::TownCopy, p: &(dyn std::any::Any + Send)) -> Refused {
    town.reset();
    Refused {
        op: None,
        name: EDIT_FAILED,
        detail: panic_text(p),
    }
}

/// A panic's message, as far as it has one.
fn panic_text(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| p.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic".into())
}

/// `effects` numbered from the replica's next sequence, made one part and applied to it: the part, or the refusal.
/// `effects` as one part under `header`, unapplied (0.135 A2: a crew's part, for the walkers' maps).
fn part_of(header: &replica::effects::Header, effects: &[Effect]) -> R<Part> {
    let v = Value::Map(BTreeMap::from([
        (1, Value::Bytes(header.hash().to_bytes())),
        (
            2,
            Value::Array(effects.iter().map(Effect::to_value).collect()),
        ),
    ]));
    let bytes = encode(&v).map_err(|e| Refusal {
        name: "encoding",
        detail: e.to_string(),
    })?;
    Part::read(&bytes)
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
