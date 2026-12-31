//! Things driven over the ground (#4932): a thing whose entry says it is driven on level ground goes where the one in its
//! drive seat steers it, by one rule for them all. No code here names a kind; its size, its places, its speed and its
//! turning circle are its own ([`Make`]).
//!
//! - **`carrier:steer`** from the drive seat, parameter 1 a point on the ground as for a boat. Its way is searched off
//!   the clock ([`DriveAsk`], [`sim::courses::driven::Search`]) and is one it has room for and that is level enough, all
//!   along. None: `no-way-for-its-size`, nothing moved, and the nearest place a way was found to; at a point with no room
//!   for it that is said before any way is looked for ([`way::Stand`]). None found though there may be one, or none yet a
//!   little before the act's deadline ([`SAYS`]): `no-way-in-time`, with the nearest place by then. Asked under way, it brakes
//!   first and goes on from where it stands. Asked within [`ON_FROM`] of the end of its way, for a place onward of that end,
//!   it goes on there without a stand: the way is searched from that end while it goes, and laid on to its course
//!   ([`way::join`]). One that comes back too late for that is as any asked under way, and one asked so late that it comes
//!   to the end of its way first is gone to from there; where there is none, the steer is refused and it goes to the end
//!   of its way.
//! - **Another place near there** where the steer allows one: parameter 2, how far from the point it may come to stand,
//!   µm, at most [`way::Stand::ABOUT`]; none, and the point is come to or nothing is. So two who are steered to one place
//!   both come there. It comes to the point where it can, else to the nearest place near it with room for it that leaves
//!   its room to whatever stands or, on its way, comes to stand there, their riders' places beside them too
//!   ([`Engine::parked_about`]). Only where it is to stand is that asked, never on its way. As its way comes back that is
//!   asked once more of the pose it ends in, since others have set off and been put down meanwhile
//!   ([`Engine::leaves_room`]): where it no longer holds, the next place is looked for, [`AGAIN`] times at most. One whose
//!   place is taken all the same while it is on its way there finds another as it looks for a way round.
//! - **On its way** it is on a course ([`F_COURSE`]) with its headings, its paces and a clock of its own; its riders'
//!   frames are its slots, so they go with it, and nothing is written per tick.
//! - **It books the ground it needs to come to a stand** ([`Moving::span`]) at every step of the bodies, before they step
//!   ([`Engine::drive_on`]), and goes on only while no body, no other booked ground, no load and no change of the ground
//!   lies there. Else it brakes, stands and waits: every [`LOOKS`] it looks, and goes on once its way is free; after
//!   [`WAITS`] it looks for a way round, later where another drives by or goes first ([`Engine::waits_on`]); after
//!   [`WAYS_MOST`] of those it is put down there. No walker steps onto booked ground ([`Booked`]), and a thing that waits
//!   has booked only what it stands on.
//! - **Whoever lets it by does not keep it** (#12047). One on a walk who is held by ground it has booked while it stands and
//!   they are in its way themselves, steps back by their own feet to the nearest free ground clear of it, waits there until
//!   it has gone by, and walks on ([`Engine::steps_back`]). Nobody else is moved.
//! - **`carrier:stop`** (or `carrier:land`) from any rider, always taken: it brakes and is put down. So it is at its
//!   way's end, and when nobody drives it any more. A steer whose way is still searched is overtaken by a stop, and by a
//!   later steer, whether it stands or goes ([`Road::overtaken`]).
//! - **Put down** ([`crate::carrier::put_down`]) it is an ordinary standing thing again: its places are where it stands,
//!   and there is room beside it for each of its riders to step off, since its way had that all along: but for the
//!   metre or so about where it set off, where they got on.
//! - **What it says.** [`F_STEER`] on the thing: who drives it, where to, and, while it waits, since when, until when at
//!   most before it does something about it, and for whom ([`Order`]); once put down short of there, that, and who was in
//!   the way (`{5: [x, z], 6: 3, 9: whom}`). Nobody is named there who is kept from anybody
//!   ([`Engine::told_to_all`]).
//! - **Nothing is put down where it stands or is about to go** (`ground-in-use`, [`Engine::clear_of_driven`]).
//! - **A restart** reads the course and that field again ([`Engine::drives_restored`]) and goes on from there: the two
//!   hold all it decides by, so it writes what the world would have written. But for a steer asked under way whose way was
//!   still looked for: that is not kept, and it goes on to where it was steered before. The ticks the world owes are
//!   stepped one by one, each with its booking.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use replica::effects::{Actor, Body, Cause, Change, Effect, Refusal, TransferRec, read_id};
use replica::encode::Value;
use replica::host::F_LETS_BY;
use replica::ids::Id;
use replica::kinds::sizes::Build;
use replica::pose::Vec3;
use replica::rules::json::Value as Json;
use replica::schedule::course::{Course, FULL_RATE, Table};
use replica::schedule::{F_COURSE, F_STEER};
use replica::sky::{as_int, int};
use replica::time::Micros;
use replica::tree::Tree;
use replica::world_model::show;
use sim::activity::carry::Carry;
use sim::controller::{Controller, Stance};
use sim::courses::driven::{self as way, Found, Ground, Make, Moving, Parked, Pose, Search, Swept};
use sim::courses::punts::STEER_RANGE;
use sim::ground::scene::{Solid, Terrain, Xz, solids_there, solids_under};
use sim::mover::{self, Surface};
use sim::slots::Slots;
use sim::walk::town::Town;

use super::{Act, Engine, refusal};
use crate::carrier::{Ask, entry, set};
use crate::edit_places::Held;

type R<T> = Result<T, Refusal>;

/// The name of the refusal of what would stand where a driven thing is or is about to go.
pub(crate) const GROUND_IN_USE: &str = "ground-in-use";
/// How long a thing waits for what is in its way before it looks for a way round, µs.
pub const WAITS: Micros = 4_000_000;
/// How long it waits in all, from when it stood on, for another that drives by or goes first ([`Engine::waits_on`]), µs.
const WAITS_BY: Micros = 20_000_000;
/// How often a thing that waits looks whether its way is free, µs, from when it stood on: whoever stepped out of it has
/// gone on. Counted from what its note says, so a world started again in the wait looks at the same moments.
const LOOKS: Micros = 500_000;
/// How many ways round in a row it looks for before it is put down where it is, and how long it has to have gone on for
/// them to count anew, µs of its course.
const WAYS_MOST: u32 = 3;
const GONE_ON: Micros = 10_000_000;
/// How long before the end of its way a steer onward of it is one to go on from there, µs of its course; one given sooner
/// brakes it, and it goes there from where it stands.
const ON_FROM: Micros = 10_000_000;
/// How much of what it has gone a course that is laid on keeps, µs: a page still draws what was a moment ago.
const KEPT: Micros = 2_000_000;
/// How near one on the way into a thing that stands is for its driver to wait for them, µm: some seconds' walk; and how
/// long a driver waits at most for all who come one after the other or again and again, µs, until the thing sets off. A
/// wait that began longer ago than the last is over: the next begins anew.
const COMES: i64 = 12_000_000;
const WAITS_IN: Micros = 10_000_000;
const WAITED: Micros = 60_000_000;
/// How far about the point it is steered to a thing with somebody in it is asked for its room, µm: farther than any two
/// that stand near one point take up.
const ABOUT: i64 = 40_000_000;
/// How often another place is looked for for one steer, where others took the last one while its way was searched.
const AGAIN: u32 = 6;
/// How many ticks in a row the world does not take what a thing on its way does before it is put down where it is.
const TRIES: u32 = 3;
/// How often what a driven thing does was not taken by the world since this process began, for `health.json`.
static UNWRITTEN: AtomicU64 = AtomicU64::new(0);

/// `,"driven":{"unwritten":n}`; nothing where there was none.
pub(crate) fn json(o: &mut String) {
    let n = UNWRITTEN.load(Ordering::Relaxed);
    if n > 0 {
        o.push_str(&format!(",\"driven\":{{\"unwritten\":{n}}}"));
    }
}

/// The least room between it and a body it drives past or stops before, µm; and the room a walker keeps from ground it
/// has booked, more than that, so nobody who waits beside its way stops it.
const ROOM: i64 = 20_000;
const KEEPS: i64 = 150_000;
/// The longest step of a walker, µm: one kept from its next stands no farther than this from what keeps it.
const STEP: i64 = 150_000;

/// What a driven thing does, as its F_STEER field says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Goes,
    /// It stands, or brakes to: since when, µs, until when at most before it looks for a way round or is put down, and
    /// for whom or what (none: the ground has changed there, or it is somebody everybody may not be told of); and
    /// whether that way round is being looked for.
    Waits {
        since: Micros,
        until: Micros,
        on: Option<Id>,
        round: bool,
    },
    /// It was told to stop, or nobody drives it, or it gave up its way for whoever was in it.
    Stops {
        on: Option<Id>,
    },
}

/// Who drives a thing and where to: `{1: the body, 5: [x, z] µm, 6: 0 goes, 1 waits, 2 stops, 7: since µs, 8: until µs,
/// 9: whom it waits for, 10: ways round in a row, 11: 1 while one is looked for, 12: how far from there it may come to
/// stand, µm, 13: [x, z] µm where it comes to stand}`: 7, 8 and 11 only while it waits, 9 only where everybody may be told
/// of that one, 10 only where there were any, 12 and 13 only where it may stand elsewhere than at 5. A boat's steer has a
/// wake (4) and this has none, so neither is read as the other.
///
/// It is all a thing on its way decides by, beside its course and the world as it is: a world started again in the
/// middle goes on as this one does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Order {
    pub by: Id,
    pub to: Xz,
    pub does: Does,
    /// How many ways round it has looked for since it last went on for [`GONE_ON`].
    pub ways: u32,
    /// How far from `to` another place will do, µm (0: none will), and the place it comes to.
    pub near: i64,
    pub stands: Option<Xz>,
}

impl Order {
    fn to_value(self) -> Value {
        let mut m = BTreeMap::from([
            (1, self.by.to_value()),
            (5, Value::Array(self.to.map(int).to_vec())),
        ]);
        let (does, on) = match self.does {
            Does::Goes => (0, None),
            Does::Waits {
                since,
                until,
                on,
                round,
            } => {
                m.extend([(7, int(since)), (8, int(until))]);
                m.extend(round.then_some((11, Value::Uint(1))));
                (1, on)
            }
            Does::Stops { on } => (2, on),
        };
        m.insert(6, Value::Uint(does));
        m.extend(on.map(|on| (9, on.to_value())));
        m.extend((self.ways > 0).then_some((10, Value::Uint(self.ways.into()))));
        if self.near > 0 {
            m.insert(12, int(self.near));
            let stands = self.stands.map(|p| Value::Array(p.map(int).to_vec()));
            m.extend(stands.map(|p| (13, p)));
        }
        Value::Map(m)
    }

    fn read(v: &Value) -> Option<Order> {
        let Value::Map(m) = v else { return None };
        let id = |k: u64| m.get(&k).and_then(|v| read_id(v).ok());
        let place = |k: u64| match m.get(&k)? {
            Value::Array(p) => match p.as_slice() {
                [x, z] => Some([as_int(x)?, as_int(z)?]),
                _ => None,
            },
            _ => None,
        };
        let does = match m.get(&6)? {
            Value::Uint(0) => Does::Goes,
            Value::Uint(1) => Does::Waits {
                since: as_int(m.get(&7)?)?,
                until: as_int(m.get(&8)?)?,
                on: id(9),
                round: m.contains_key(&11),
            },
            Value::Uint(2) => Does::Stops { on: id(9) },
            _ => return None,
        };
        let ways = match m.get(&10) {
            Some(Value::Uint(n)) => u32::try_from(*n).ok()?,
            _ => 0,
        };
        Some(Order {
            by: id(1)?,
            to: place(5)?,
            does,
            ways,
            near: m.get(&12).and_then(as_int).unwrap_or(0),
            stands: place(13),
        })
    }
}

impl Order {
    /// The same, that comes to stand where `poses` end.
    fn stands_at(self, poses: &[Pose]) -> Order {
        let stands = poses.last().map(|p| p.at).filter(|_| self.near > 0);
        Order { stands, ..self }
    }
}

/// Who drives the thing with these `fields`, and where to, while it is on its way.
pub fn order_of(fields: &BTreeMap<u64, Value>) -> Option<Order> {
    fields.get(&F_STEER).and_then(Order::read)
}

/// A way asked for thing `thing`, to be searched off the clock: for the steer `intent`, or for the world itself, a way
/// round.
pub struct DriveAsk {
    pub thing: Id,
    pub intent: Option<Id>,
    from: Pose,
    to: Xz,
    /// What is searched; nothing once that is known: all it read is let go of by whoever searches, not by the clock.
    seek: Option<Search>,
    /// What the clock says of it meanwhile.
    ends: Arc<Ends>,
    /// How often the way thread took it up, each time for a [`SLICE`]: what it cost, the same on any machine.
    #[cfg(debug_assertions)]
    turns: u32,
}

/// What the clock says to whoever searches a way.
#[derive(Default)]
struct Ends {
    /// Nobody asks for it any more: the search ends where it is.
    over: AtomicBool,
    /// Its steer waits hardly longer: what is known of it by now is asked for.
    now: AtomicBool,
}

/// #11936: a place a steer that names none could go to: the point asked for it and how near there will do, as the steer to
/// it asks them, and how far off that is, µm.
#[derive(Clone, Debug)]
pub struct Near {
    pub id: Id,
    pub to: Xz,
    near: i64,
    pub far: i64,
}

impl Near {
    /// Thing `id`, asked for with `params` ([`crate::carrier::point`]) from `here`.
    pub fn new(id: Id, here: Xz, params: &BTreeMap<u64, Value>) -> Option<Near> {
        let to = crate::carrier::point(params).ok()?;
        let square = |k: usize| i128::from(to[k] - here[k]) * i128::from(to[k] - here[k]);
        Some(Near {
            id,
            to,
            near: near(params).ok()?,
            far: i64::try_from((square(0) + square(1)).isqrt()).ok()?,
        })
    }

    /// How far off it is, whole metres.
    pub fn metres(&self) -> i64 {
        ((self.far + 500_000) / 1_000_000).max(1)
    }
}

/// #11936: a steer that names no place, on level ground: which places a way is still to be searched to, nearest first, and
/// those one was found to. It never sets the thing off: it is refused with what was found.
pub struct Where {
    /// The steer's form and its place argument, for the words.
    said: (String, String),
    asks: VecDeque<Near>,
    there: Vec<(Id, i64)>,
    /// Whether there may be a way to one it is not told of: its search ran out of time, or never began.
    unsure: bool,
    /// When it is answered with what is found by then, once it is asked; and when the search under way says what it knows.
    by: Option<Micros>,
    says: Micros,
    /// The roads of the ground, read once for all its searches.
    roads: Option<Arc<[way::Road]>>,
}

impl Where {
    /// The most places named.
    const NAMED: usize = 3;
    /// How long is searched at most, µs: to all of them, and to one, so that a long search to the nearest leaves the
    /// others their time.
    const LONG: Micros = 6_000_000;
    const SHARE: Micros = 1_500_000;

    pub fn new(said: (String, String), asks: Vec<Near>) -> Where {
        Where {
            said,
            asks: asks.into(),
            there: Vec::new(),
            unsure: false,
            by: None,
            says: Micros::MAX,
            roads: None,
        }
    }
}

/// Whether a thing of entry `entry` is driven on level ground, as [`Engine::drive_act`] drives it.
pub fn drives(entry: &Json) -> bool {
    says(entry).is_some()
}

/// How many poses the way thread tries, each with its share of the ground read, before it turns to what else is asked
/// of it.
const SLICE: usize = 8;

impl DriveAsk {
    /// Searches on: what it came to, once that is known.
    pub fn go_on(&mut self) -> Option<Found> {
        #[cfg(debug_assertions)]
        {
            self.turns += 1;
        }
        let found = match &mut self.seek {
            Some(_) if self.ends.over.load(Ordering::Relaxed) => Found::Unsure(None),
            Some(seek) if self.ends.now.load(Ordering::Relaxed) => seek.so_far(),
            Some(seek) => seek.go(SLICE)?,
            None => Found::Unsure(None),
        };
        self.seek = None;
        // For a test that asks what a search costs (#11214).
        #[cfg(debug_assertions)]
        if std::env::var_os("WORLDD_TEST_WAY_TURNS").is_some() {
            eprintln!("worldd: a way was searched in {} turns", self.turns);
        }
        Some(found)
    }
}

/// The way a thing that waits looks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Looks {
    No,
    /// To be asked for once it stands: where to and how near there will do, for the steer asked under way or for the world.
    Ask((Xz, i64), Option<Id>),
    /// Being searched, for the same.
    Out(Option<Id>),
    /// The way on from the end of the one it is on is searched for this steer: it goes on meanwhile.
    On(Id),
}

/// One thing on its way.
struct Drive {
    going: Moving,
    course: Course,
    order: Order,
    ground: Ground,
    /// The walkers' ground it was judged on, by its version, and up to when of its own time.
    judged: (u64, Micros),
    looks: Looks,
    /// Its course or its order is not written yet.
    unwritten: bool,
    /// It is at its end: put down at the engine's tick.
    ends: bool,
}

impl Drive {
    /// The clock of its course runs at `to` from `at` on, changed within `over`.
    fn clock(&mut self, at: Micros, to: i64, over: Micros) {
        let Ok(course) = self.course.clocked(at, to, over) else {
            return;
        };
        if let Ok(table) = course.load() {
            (self.course, self.going.table) = (course, table);
            self.unwritten = true;
        }
    }

    fn does(&mut self, does: Does) {
        self.unwritten |= self.order.does != does;
        self.order.does = does;
    }

    /// It gives up its way, for whoever it waited for.
    fn gives_up(&mut self) {
        let on = match self.order.does {
            Does::Waits { on, .. } | Does::Stops { on } => on,
            Does::Goes => None,
        };
        self.does(Does::Stops { on });
    }

    /// Whether it brakes and stands for the way it looks for.
    fn halts(&self) -> bool {
        matches!(self.looks, Looks::Ask(..) | Looks::Out(_))
    }

    /// Where a steer to `to` given at `now` goes on from without a stand: the end of its present way, when it goes, comes
    /// there within [`ON_FROM`] and `to` is onward of it there. None where it brakes for that steer and turns, and where it
    /// brakes or stands already: the way is searched from there.
    fn on_from(&self, to: Xz, now: Micros) -> Option<Pose> {
        let runs = self.course.going.clock.is_none_or(|k| k.to > 0);
        let goes = runs && !self.halts() && !self.ends && self.order.does == Does::Goes;
        let [phase, _] = self.going.span(now);
        let end = self.course.within;
        let near = phase < end && end - phase <= ON_FROM;
        let from = way::pose_of(&self.going.table, self.going.placed, end);
        (goes && near && way::onward(from, to)).then_some(from)
    }

    /// Whether it stands at `at`, having braked.
    fn still(&self, at: Micros) -> bool {
        let clock = self.course.going.clock.filter(|k| k.to == 0);
        clock.is_some_and(|k| at >= k.since.saturating_add(k.over))
    }
}

/// What the entry says of each place, its thing and its slot, with the fields the thing had then.
type Places = BTreeMap<(Id, u64), (Arc<BTreeMap<u64, Value>>, Option<Arc<Held>>)>;

/// The things on their way, and what is asked and come back for them.
#[derive(Default)]
pub(super) struct Road {
    on: BTreeMap<Id, Drive>,
    /// What each of them has booked at one step of the bodies, worked out once for it.
    spans: (Micros, BTreeMap<Id, Swept>),
    /// The loads let go of that the walkers' map does not have yet, with the boxes they stand on the open ground in.
    unmapped: Vec<(Id, Vec<[Xz; 4]>)>,
    /// Those put down that the walkers' map does not have where they stand yet: nobody walks into them meanwhile.
    parked: BTreeMap<Id, Swept>,
    /// The open ground as the walkers have it: its node, its version, its surface and its heights.
    ground: Option<(Id, u64, Surface, Option<Arc<Terrain>>)>,
    /// Who is on a thing there, as [`Engine::on_things`] gives them: read once for each step of the bodies.
    upon: Vec<(Id, Id, Vec<Xz>)>,
    /// When they were read.
    looked: Option<Micros>,
    /// What the entries say of the places somebody is in, kept from one look to the next.
    places: Option<(Arc<Json>, Places)>,
    asked: Vec<DriveAsk>,
    /// The steers whose ways are searched, each with its thing and what ends its search.
    searched: BTreeMap<Id, (Id, Arc<Ends>)>,
    /// The ways come back, by the steer that asked, with where the thing stood; and those the world asked for.
    found: BTreeMap<Id, (Pose, Found)>,
    /// #11936: the steers that name no place, and the next act the refusal of one named.
    wheres: BTreeMap<Id, Where>,
    where_next: Option<(Id, Box<replica::intents::NextStep>)>,
    /// How often another place near the point was looked for for a steer whose way is searched ([`AGAIN`]).
    again: BTreeMap<Id, u32>,
    /// The steers waiting for their way that a stop or a later steer overtook: refused when it comes.
    over: BTreeSet<Id>,
    back: Vec<(Id, Pose, Xz, Found)>,
    /// Those put down in what the engine wrote last, each as it was till then.
    down: BTreeMap<Id, Drive>,
    /// Those of which something the engine wrote last was not taken, and how often in a row that is so by now.
    refused: BTreeSet<Id>,
    tries: BTreeMap<Id, u32>,
    /// The bodies kept where they stand by ground a thing on its way has booked.
    holds: BTreeMap<Id, Hold>,
    /// #12047: those of them who step back, or have: for which thing, and where to.
    backs: BTreeMap<Id, (Id, Xz)>,
    /// Nobody searches ways any more.
    off: bool,
    /// Who is on the way into the thing steered now ([`Engine::steer_leaves`]), and since when the driver of each thing has
    /// waited for such.
    comers: Option<(Id, Vec<Id>)>,
    waited: BTreeMap<Id, Micros>,
}

/// A body kept where it stands: for which thing, since when, until when at most (none: no end of it is known), and what
/// of it it last said ([`F_LETS_BY`]): for which thing, and until when.
struct Hold {
    by: Id,
    since: Micros,
    until: Option<Micros>,
    said: Option<(Id, Option<Micros>)>,
}

/// What stops a thing: the course's own time it has to stand by, and whom or what it is (none: the ground).
pub(crate) type Met = Option<(Micros, Option<Id>)>;

fn nearest(met: &mut Met, by: Option<Micros>, who: Option<Id>) {
    if let Some(by) = by
        && met.is_none_or(|(first, _)| by < first)
    {
        *met = Some((by, who));
    }
}

/// Whether a driver told since `since` to wait for whoever gets in waits on at `now`; `since` is kept for the next time.
fn waits_on_for(since: &mut Micros, now: Micros) -> bool {
    if now - *since > WAITED {
        *since = now;
    }
    now - *since <= WAITS_IN
}

/// How long before its act's deadline a steer whose way is still searched is answered with what is known of it by then,
/// µs: enough for the search to end the slice it is at and for the answer to come back.
pub const SAYS: Micros = 500_000;

/// What a steer is told that has nothing back from its search by its act's deadline.
pub fn late() -> Refusal {
    refusal(
        "no-way-in-time",
        "no way there was found in time, and none is searched for any more; there may be one all the same; next: steer to a nearer place on the way first",
    )
}

/// How far from its point a steer lets the thing stand, parameter 2, µm: 0 where it says none.
fn near(params: &BTreeMap<u64, Value>) -> R<i64> {
    let Some(v) = params.get(&2) else {
        return Ok(0);
    };
    let far = as_int(v).filter(|far| (0..=way::Stand::ABOUT).contains(far));
    far.ok_or_else(|| {
        refusal(
            "steer-needs-a-distance",
            format!(
                "parameter 2: how far from the point another place will do, 0 to {} um; next: steer without it, to the point itself",
                way::Stand::ABOUT
            ),
        )
    })
}

/// Whether the walkers' ground was read with `thing` on its way, so without it.
fn away(town: &Town, thing: Id) -> bool {
    let n = town.tree.handle(thing).and_then(|h| town.tree.node(h));
    n.is_some_and(|n| sim::ground::scene::under_way(n.fields()))
}

/// The bodies on `ground` about a way.
fn near_way<'a>(
    c: &'a Controller,
    ground: Id,
    way: &Swept,
) -> impl Iterator<Item = &'a mover::Body> {
    let [lo, hi] = way.bounds;
    let middle = [0, 1].map(|k| lo[k] + (hi[k] - lo[k]) / 2);
    let far = (hi[0] - lo[0]).max(hi[1] - lo[1]) + 2_000_000;
    let near = c.near().bodies_within(ground, middle, far);
    near.into_iter().filter_map(move |(id, _)| c.body(id))
}

/// The boxes of thing `id` where it stands on `ground` in `tree`; none where it does not.
fn boxes_on(tree: &Tree, ground: Id, id: Id) -> Vec<Solid> {
    let on = tree.handle(ground).zip(tree.handle(id));
    on.filter(|&(g, h)| sim::ground::scene::fixed(tree, g, h))
        .and_then(|(g, h)| solids_under(tree, h, g).ok())
        .unwrap_or_default()
}

/// The ways on `ground` that say they are roads ([`replica::road`]).
pub(crate) fn roads_on(tree: &Tree, ground: Id) -> Vec<way::Road> {
    let Some(g) = tree.handle(ground) else {
        return Vec::new();
    };
    let road = |&h: &_| {
        let n = tree.node(h)?;
        let says = replica::road::read(n.fields().get(&replica::road::F_ROAD)?);
        let (says, drawn) = (says.ok()??, crate::lines::drawn(tree, h, g, &n)?);
        Some(way::Road {
            line: drawn.line,
            wide: drawn.width,
            both: says.both,
            left: says.left,
        })
    };
    let all = tree.children(g).unwrap_or(&[]).iter();
    all.filter_map(road).collect()
}

/// Points along the box on `ring` that cover it, and how far about each it reaches: so a long one is no wider than it is.
fn along(ring: &[Xz; 4]) -> (Vec<Xz>, i64) {
    let far = |p: Xz, q: Xz| {
        let d = [0, 1].map(|k| i128::from(p[k] - q[k]).pow(2));
        (d[0] + d[1]).isqrt() as i64 + 1
    };
    let mid = |p: Xz, q: Xz| [0, 1].map(|k| p[k] + (q[k] - p[k]) / 2);
    let [a, b, c, d] = *ring;
    let (from, to, wide) = match far(a, b) <= far(b, c) {
        true => (mid(a, b), mid(c, d), far(a, b)),
        false => (mid(b, c), mid(d, a), far(b, c)),
    };
    let long = far(from, to);
    let n = (long / wide.max(100_000) + 1).min(64);
    let on = |k: i64| [0, 1].map(|i| from[i] + (to[i] - from[i]) * (2 * k + 1) / (2 * n));
    let piece = [i128::from(long / (2 * n) + 1), i128::from(wide / 2 + 1)];
    let r = (piece[0].pow(2) + piece[1].pow(2)).isqrt() as i64 + 1;
    ((0..n).map(on).collect(), r)
}

/// `id` and all that holds it, up to the world, in `tree`.
fn with_what_holds(tree: &Tree, id: Id) -> BTreeSet<Id> {
    let up = |n: &Id| tree.node(tree.handle(*n)?)?.parent();
    std::iter::successors(Some(id), up).take(64).collect()
}

fn in_use() -> Refusal {
    refusal(
        GROUND_IN_USE,
        "something that is driven stands there or is about to go there; next: put it elsewhere, or ask again once that has gone on",
    )
}

/// Whether nobody passes under or over `b` on the open ground, whose heights are `tops` (none: flat at 0).
fn in_the_way(b: &Solid, tops: Option<&Terrain>) -> bool {
    in_the_way_at(
        b,
        [0, 1].map(|k| b.ring.iter().map(|p| p[k] / 4).sum()),
        tops,
    )
}

/// The same by how high the ground lies at `p`.
fn in_the_way_at(b: &Solid, p: Xz, tops: Option<&Terrain>) -> bool {
    let floor = tops.and_then(|t| t.height_at(p[0], p[1])).unwrap_or(0);
    sim::ground::blocks(b.y0, b.y1, true, floor)
}

/// The radius of `body`'s size, µm: how far it reaches about each point it takes up on the ground ([`takes_up`]).
fn radius(c: &Controller, body: Id) -> i64 {
    let build = c.build(body).unwrap_or(Build::STANDARD);
    build.size.radius_mm() * 1000
}

/// How far apart the points of a body that lies are at most, µm: so near that nothing that keeps its radius and
/// [`ROOM`] from each of them comes nearer than its radius to the line between two.
const APART: i64 = 150_000;

/// The points `body`, whose middle is at `at` on the ground's plan, takes up there: that one, and of one that lies the
/// line from its head to its feet, along `faces`, each end its size's radius short of it.
fn takes_up(c: &Controller, body: Id, at: Xz, faces: Vec3) -> Vec<Xz> {
    if c.input(body).is_none_or(|i| i.stance != Stance::Lie) {
        return vec![at];
    }
    let build = c.build(body).unwrap_or(Build::STANDARD);
    let half = (build.height_mm / 2 - build.size.radius_mm()).max(0) * 1000;
    let n = half / APART + 1;
    let d = [faces.x, faces.z].map(i128::from);
    let long = (d[0] * d[0] + d[1] * d[1]).isqrt().max(1) * i128::from(n);
    let on = |i: usize, k: i64| (d[i] * i128::from(half) * i128::from(k) / long) as i64;
    (-n..=n).map(|k| [0, 1].map(|i| at[i] + on(i, k))).collect()
}

/// [`takes_up`] of a body on the ground itself, at `at` there: it lies the way it faces.
fn stands_on(c: &Controller, b: &sim::mover::Body, at: Xz) -> Vec<Xz> {
    let faces = b.pose.orientation.rotate(AHEAD).unwrap_or(AHEAD);
    takes_up(c, b.id, at, faces)
}

/// The way a body faces in its own axes ([`sim::controller::facing_toward`]), 1 m long.
const AHEAD: Vec3 = Vec3 {
    x: 1_000_000,
    y: 0,
    z: 0,
};

/// What a thing's entry says of being driven over level ground.
struct Says {
    /// The number of the place it is driven from, in the entry's order.
    drive: u64,
    speed: i64,
    turn: Option<i64>,
    /// Half its width and half its length, by its bounds, µm.
    half: Option<Xz>,
}

fn says(entry: &Json) -> Option<Says> {
    let v = entry.get("vehicle")?;
    if v.get("ground").and_then(Json::str) != Some("level") {
        return None;
    }
    let um = |v: &Json| match v {
        Json::Int(n) => i64::try_from(*n).ok()?.checked_mul(1000),
        _ => None,
    };
    let drive = v.get("drive").and_then(Json::str)?;
    let slots = entry.get("slots").and_then(Json::obj)?;
    let drive = (1u64..).zip(slots).find(|(_, (s, _))| s == drive)?.0;
    let bounds = entry.get("geometry").and_then(|g| g.get("bounds_mm"));
    let half = match bounds.and_then(Json::arr) {
        Some([x, _, z]) => um(x).zip(um(z)).map(|(x, z)| [x / 2, z / 2]),
        _ => None,
    };
    Some(Says {
        drive,
        speed: v.get("speed_mm_s").and_then(um)?,
        turn: v.get("turn_mm").and_then(um),
        half,
    })
}

/// A box about `half` round a thing's own origin.
fn about([x, z]: Xz) -> Solid {
    Solid {
        ring: [[-x, -z], [x, -z], [x, z], [-x, z]],
        y0: 0,
        y1: 0,
        loose: false,
        lying: false,
    }
}

/// A driven thing: the number of the place it is driven from, and what it is to the ground.
struct Driven {
    drive: u64,
    make: Make,
    /// Where it was placed, on the open ground.
    at: Pose,
}

impl Engine {
    /// Whether thing `thing` is one its entry says is driven over level ground.
    pub(super) fn is_driven(&self, live: &Tree, thing: Id) -> bool {
        self.road.on.contains_key(&thing)
            || crate::edit_places::entry_and_slots(live, &self.entries, thing)
                .is_some_and(|(entry, _)| says(&entry).is_some())
    }

    /// The steer of `thing` that runs next would leave `who` behind, on their way into it as they are.
    pub(crate) fn steer_leaves(&mut self, thing: Id, who: Vec<Id>) {
        self.road.comers = Some((thing, who));
    }

    /// Who is on the way into `id`, which stands at `at` on `ground`, and so near that its driver `by` waits for them.
    fn still_comes(
        &mut self,
        c: &Controller,
        (id, at, ground): (Id, Xz, Id),
        by: Id,
        now: Micros,
    ) -> Option<Id> {
        let (_, who) = self.road.comers.take().filter(|(thing, _)| *thing == id)?;
        let near = |who: Id| {
            let (node, p) = sim::index::place_of(c.body(who)?);
            let off = [p[0] - at[0], p[1] - at[1]].map(i128::from);
            let most = i128::from(COMES);
            (node == ground && off[0] * off[0] + off[1] * off[1] <= most * most).then_some(who)
        };
        let who = who
            .into_iter()
            .filter(|who| *who != by)
            .find_map(near)
            .filter(|_| !self.road.on.contains_key(&id))?;
        // Kept when nobody comes any more: whoever breaks off and starts again holds it no longer than one who comes.
        let since = self.road.waited.entry(id).or_insert(now);
        waits_on_for(since, now).then_some(who)
    }

    /// Whether act `id` is a steer that waits for its way.
    pub(crate) fn steer_waits(&self, id: Id) -> bool {
        self.waiting
            .get(&id)
            .is_some_and(|a| a.verb == super::Verb::Steer)
    }

    /// The searches for the ways of steers that are `nearly_late` say what they know by now, and those whose share of a
    /// question for places is over ([`Where::SHARE`]).
    pub(crate) fn steers_say(&self, now: Micros, nearly_late: impl Fn(Id) -> bool) {
        let over = |i: &Id| self.road.wheres.get(i).is_some_and(|w| w.says <= now);
        let says = |i: &Id| nearly_late(*i) || over(i);
        for (_, (_, ends)) in self.road.searched.iter().filter(|(i, _)| says(i)) {
            ends.now.store(true, Ordering::Relaxed);
        }
    }

    /// Whether any thing is on its way: the world stays awake.
    pub(crate) fn driving(&self) -> bool {
        !self.road.on.is_empty()
    }

    /// Whether what the engine wrote last puts `thing` down with its riders in it, where they stay.
    pub(crate) fn puts_down(&self, thing: Id) -> bool {
        self.road.down.contains_key(&thing) || self.lines.puts_down(thing)
    }

    /// Of each of `effects`, the thing on its way whose own it is, or the line it goes on: what is written of one such thing
    /// or line stands or falls by itself. None: anything else.
    pub(crate) fn each_on_its_way(&self, effects: &[Effect]) -> Vec<Option<Id>> {
        let leaves = |e: &Effect| match &e.body {
            Body::Transfer(TransferRec::Leave { transfer, node, .. }) => Some((*transfer, *node)),
            _ => None,
        };
        let left: BTreeMap<Id, Id> = effects.iter().filter_map(leaves).collect();
        let goes = |thing: Id| {
            let driven = self.road.on.contains_key(&thing) || self.road.down.contains_key(&thing);
            let let_go = driven || self.lines.puts_down(thing);
            self.lines.of(thing).or(let_go.then_some(thing))
        };
        let of = |c: &Change| match c {
            Change::Set { node, .. } | Change::Reparent { node, .. } => Some(*node),
            _ => None,
        };
        let whose = |e: &Effect| match &e.body {
            Body::Changes(all) => {
                let thing = e.envelope.node;
                let own = all.iter().all(|c| of(&c.change) == Some(thing));
                goes(thing).filter(|_| own)
            }
            Body::Transfer(TransferRec::Leave { node, .. }) => goes(*node),
            Body::Transfer(TransferRec::Arrive { transfer, .. }) => goes(*left.get(transfer)?),
            _ => None,
        };
        effects.iter().map(whose).collect()
    }

    /// The world did not take `group`, for `why`: what each driven thing in it does there is written again at the next
    /// tick ([`Engine::drives_tick`]). Whether nothing else is in it and it was said before.
    pub(crate) fn drives_unwritten(&mut self, group: &[Effect], why: &Refusal) -> bool {
        let road = &self.road;
        let ours = |id: &Id| road.on.contains_key(id) || road.down.contains_key(id);
        let does = |c: &Change| match c {
            Change::Set { node, field, .. } => {
                Some(*node).filter(|id| [F_COURSE, F_STEER].contains(field) && ours(id))
            }
            _ => None,
        };
        let only = group.iter().all(|e| match &e.body {
            Body::Changes(all) => all.iter().all(|c| does(&c.change).is_some()),
            Body::Transfer(TransferRec::Leave { node, .. }) => ours(node),
            Body::Transfer(TransferRec::Arrive { .. }) => true,
            _ => false,
        });
        let changes = group.iter().filter_map(|e| match &e.body {
            Body::Changes(all) => Some(all),
            _ => None,
        });
        let things: BTreeSet<Id> = changes.flatten().filter_map(|c| does(&c.change)).collect();
        let first: Vec<bool> = (things.into_iter())
            .map(|id| self.road.not_written(id, why))
            .collect();
        only && !first.contains(&true)
    }

    /// The driven thing `thing`, resting on the open ground.
    fn driven(&self, live: &Tree, thing: Id, ground: Id) -> R<Driven> {
        let not = |why: &str| refusal("not-a-carrier", format!("{} {why}", show(thing)));
        let h = live.handle(thing).ok_or_else(|| not("is not here"))?;
        let node = live.node(h).ok_or_else(|| not("is not here"))?;
        let (entry, slots) = crate::edit_places::entry_and_slots(live, &self.entries, thing)
            .ok_or_else(|| not("is nothing to drive"))?;
        let says = says(&entry).ok_or_else(|| not("is nothing to drive"))?;
        let mut boxes = solids_under(live, h, h).unwrap_or_default();
        boxes.extend(says.half.map(about));
        let stands = slots.iter().map(|s| [s.stand.x, s.stand.z]).collect();
        let make = Make::new(&boxes, stands, says.turn, says.speed)
            .ok_or_else(|| not("has no size or no speed"))?;
        let place = node
            .place()
            .filter(|_| node.slot().is_none() && node.parent() == Some(ground))
            .ok_or_else(|| {
                refusal(
                    "not-on-open-ground",
                    format!(
                        "{} does not stand on the open ground; next: wheel it out onto the ground and set it down there",
                        show(thing)
                    ),
                )
            })?;
        let front = place.orientation.rotate(Vec3::new(1 << 20, 0, 0));
        let front = front.map_err(|e| not(&format!("is turned no way: {e:?}")))?;
        Ok(Driven {
            drive: says.drive,
            make,
            at: Pose {
                at: [place.position.x, place.position.z],
                yaw: sim::activity::places::yaw_of(front.x, front.z)?,
            },
        })
    }

    /// The ground thing `thing` is driven over, from `from` on: the walkers' own, its own boxes out of it.
    fn ground_for(&self, town: &Town, thing: Id, make: &Make, from: Pose) -> R<Ground> {
        let (surface, tops) = town
            .open_ground()
            .ok_or_else(|| refusal("not-on-open-ground", "the world has no open ground"))?;
        // Where it stood is cut out of the walkers' ground until that is read again without it.
        let own = match away(town, thing) {
            true => Vec::new(),
            false => crate::places::footprint(&town.tree, thing, town.ground),
        };
        let near = match own.iter().flatten().fold(None::<[Xz; 2]>, |b, p| {
            let [lo, hi] = b.unwrap_or([*p, *p]);
            let on = |k: usize| (lo[k].min(p[k]), hi[k].max(p[k]));
            let ((x0, x1), (z0, z1)) = (on(0), on(1));
            Some([[x0, z0], [x1, z1]])
        }) {
            Some([lo, hi]) => {
                let far = 1_000_000;
                let bb = [lo[0] - far, lo[1] - far, hi[0] + far, hi[1] + far];
                // What hangs over it all, or is stepped over, is no more in its way than in a walker's.
                let mut near = town.ground_solids_near(bb, thing);
                let tops = tops.as_deref();
                near.retain(|b| {
                    in_the_way(b, tops) || b.ring.iter().any(|p| in_the_way_at(b, *p, tops))
                });
                near
            }
            None => Vec::new(),
        };
        Ok(Ground {
            surface,
            tops,
            own,
            near,
            about: Vec::new(),
            from: Some((from.at, make.reach() + 1_000_000)),
            roads: Arc::default(),
        })
    }

    /// What stands still on the ground and is on no map, for thing `thing`'s way: the bodies, the loads held between
    /// bodies, and the other driven things.
    fn standing_about(
        &self,
        live: &Tree,
        c: &Controller,
        thing: Id,
        town: &Town,
        now: Micros,
    ) -> Vec<(Xz, i64)> {
        let ground = town.ground;
        let mut out = Vec::new();
        let mut take = |b: Id, points: Vec<Xz>| {
            let room = radius(c, b) + ROOM;
            out.extend(points.into_iter().map(|at| (at, room)));
        };
        for b in c.bodies().filter(|b| b.linear == Vec3::ZERO) {
            let (node, at) = sim::index::place_of(b);
            if node == ground {
                take(b.id, stands_on(c, b, at));
            }
        }
        let tops = town.open_ground().and_then(|g| g.1);
        for (b, on, points) in self.on_things(live, c, (ground, tops.as_deref()), now) {
            if on != thing {
                take(b, points);
            }
        }
        out.extend(self.loads_about(ground).map(|(_, at, r)| (at, r + ROOM)));
        let own = |id: Id| id == thing || self.lines.of(id) == Some(thing);
        let unmapped = self.road.unmapped.iter().filter(|(id, _)| !own(*id));
        for ring in unmapped.flat_map(|(_, boxes)| boxes) {
            let (points, r) = along(ring);
            out.extend(points.into_iter().map(|p| (p, r + ROOM)));
        }
        let others = self.road.on.iter().filter(|(id, _)| **id != thing);
        let others = others.map(|(_, d)| d.going.over(d.going.span(now)));
        let parked = self.road.parked.iter().filter(|(id, _)| **id != thing);
        for s in others.chain(parked.map(|(_, s)| s.clone())) {
            let (points, r) = s.points();
            out.extend(points.into_iter().map(|p| (p, r + ROOM)));
        }
        out
    }

    /// What stands or comes to stand about `to` for thing `id`, that is steered there, to leave it room: each other thing on
    /// its way where that ends, or where it is about to stand, told to stop or steered elsewhere; those put down that the
    /// walkers' map does not have yet; those with somebody in them, who are to get out; and what goes from stop to stop and
    /// stands there now. Of the world as it is now: so one that is steered elsewhere, stopped or gone comes to stand there no
    /// more.
    fn parked_about(
        &self,
        live: &Tree,
        slots: &Slots,
        town: &Town,
        (id, to): (Id, Xz),
        now: Micros,
    ) -> Arc<[Parked]> {
        let on = self.road.on.iter().filter(|(other, _)| **other != id);
        let on = on.map(|(_, d)| {
            let [_, stands] = d.going.span(now);
            let elsewhere = matches!(d.looks, Looks::Ask(_, Some(_)) | Looks::Out(Some(_)));
            let stops = d.ends || elsewhere || matches!(d.order.does, Does::Stops { .. });
            let end = if stops { stands } else { Micros::MAX };
            Parked {
                make: d.going.make.clone(),
                at: way::pose_of(&d.going.table, d.going.placed, end.min(d.course.within)),
            }
        });
        let put_down = self.road.parked.iter().filter(|(other, _)| **other != id);
        let put_down = put_down.filter_map(|(_, s)| {
            Some(Parked {
                make: s.make().clone(),
                at: s.poses().next()?.1,
            })
        });
        let about = |thing: Id| {
            let is = live.handle(thing).and_then(|h| live.node(h)?.place());
            let off = is.map(|p| [p.position.x - to[0], p.position.z - to[1]]);
            off.is_some_and(|off| off.iter().all(|v| v.abs() < ABOUT))
        };
        let with: BTreeSet<Id> = slots
            .seated()
            .into_iter()
            .map(|(_, thing, _)| thing)
            .collect();
        let with = with.into_iter().filter(|&thing| {
            let known = self.road.on.contains_key(&thing) || self.road.parked.contains_key(&thing);
            thing != id && !known && about(thing)
        });
        let with = with.filter_map(|thing| {
            let driven = self.driven(live, thing, town.ground).ok()?;
            Some(Parked {
                make: driven.make,
                at: driven.at,
            })
        });
        let lines = self.lines_that_stand(now).map(|(s, at)| Parked {
            make: s.make().clone(),
            at,
        });
        on.chain(put_down).chain(with).chain(lines).collect()
    }

    /// Whether thing `id`, a `make` steered as `order` says, may still come to stand where `poses` end: always where only
    /// the point itself will do; else where the ground is free as the walkers have it now, and it leaves all that stands or
    /// comes to stand there its room.
    fn leaves_room(
        &self,
        live: &Tree,
        slots: &Slots,
        town: &Town,
        (id, make, order): (Id, &Make, Order),
        poses: &[Pose],
        now: Micros,
    ) -> bool {
        let ends = poses.first().zip(poses.last()).filter(|_| order.near > 0);
        let Some((from, end)) = ends else {
            return true;
        };
        let parked = self.parked_about(live, slots, town, (id, order.to), now);
        let ground = self.ground_for(town, id, make, *from);
        ground.is_ok_and(|g| g.clear(make, *end)) && parked.iter().all(|p| p.leaves(make, *end, 0))
    }

    /// The things that go from stop to stop and stand now, with where: at a stop, or before somebody.
    fn lines_that_stand(&self, now: Micros) -> impl Iterator<Item = (Swept, Pose)> {
        let all = [[i64::MIN / 4; 2], [i64::MAX / 4; 2]];
        let on = self.lines.booked(now, Some(all)).into_iter();
        on.filter_map(|(_, s)| {
            let is = s.poses().next()?.1;
            let stands = s.poses().all(|(_, p)| p == is);
            stands.then_some((s, is))
        })
    }

    /// Whoever sits, lies or stands on a thing on `ground` and not on the ground itself: the body, that thing, and the
    /// points it takes up on the ground's plan now ([`takes_up`]); one that lies in a place there lies with its feet out
    /// of the place's front, as the page draws it. By that and not by its mark among the near, which stays where it sat down
    /// when what it sits on is moved. Not who is over the heads of those on the ground, or under it; nor who is taken
    /// along ([`sim::setdown::carried_away`]): what takes them along has its own ground.
    pub(super) fn on_things(
        &self,
        live: &Tree,
        c: &Controller,
        (ground, tops): (Id, Option<&Terrain>),
        now: Micros,
    ) -> Vec<(Id, Id, Vec<Xz>)> {
        let given = |thing: Id, slot: u64| self.held_in(live, (thing, slot)).map(|h| h.given);
        let front = |b: &sim::mover::Body| {
            let (frame, p) = (b.pose.frame, b.pose.position);
            let lies = c.input(b.id).is_some_and(|i| i.stance == Stance::Lie);
            let slot = frame.slot.filter(|_| lies)?;
            self.held_in(live, (frame.node, slot))?.front(p)
        };
        let on = |b: &sim::mover::Body| {
            let frame = b.pose.frame;
            if frame.node == ground || sim::setdown::carried_away(live, frame, now) {
                return None;
            }
            let mut p = sim::setdown::body_on(live, frame, b.pose.position, &given, now).ok()?;
            let own = || b.pose.orientation.rotate(AHEAD).ok();
            let mut faces = front(b).or_else(own)?;
            let mut node = frame.node;
            for _ in 0..64 {
                let n = live.node(live.handle(node)?)?;
                let is = n.place()?;
                p = is.position.plus(is.orientation.rotate(p).ok()?).ok()?;
                faces = is.orientation.rotate(faces).ok()?;
                if n.parent()? == ground {
                    let floor = tops.and_then(|t| t.height_at(p.x, p.z)).unwrap_or(0);
                    let near = (p.y - floor).abs() < sim::ground::BODY_HIGH * 1000;
                    return near.then(|| (b.id, node, takes_up(c, b.id, [p.x, p.z], faces)));
                }
                node = n.parent()?;
            }
            None
        };
        c.bodies().chain(c.resting()).filter_map(on).collect()
    }

    /// Each load held between bodies on `ground`: its crew, its middle on the ground and how far it reaches from there
    /// whichever way it is turned, µm.
    fn loads_about(&self, ground: Id) -> impl Iterator<Item = (Id, Xz, i64)> + '_ {
        let on = self
            .active_and_pending()
            .filter(move |(_, k)| k.ground == ground);
        on.filter_map(|(&crew, k)| {
            let at = (k.staged.map(|s| s.sample.0))
                .or_else(|| k.hoist.map(|h| h.at.0))
                .or_else(|| k.track.last().map(|t| t.1))?;
            Some((crew, [at.x, at.z], reach_of(&k.load)))
        })
    }

    /// Each thing that stands on the ground only between two of its ways, and whether somebody is about it: what is
    /// driven now, and every one that goes from stop to stop.
    pub(crate) fn comes_and_goes(&self) -> impl Iterator<Item = (Id, bool)> + '_ {
        let driven = self.road.on.keys().map(|&id| (id, true));
        driven.chain(self.lines.comes_and_goes())
    }

    /// What the walkers' ground is now, for the things on it ([`Engine::drive_on`]).
    /// What the walkers are owed of it yet, of the loads `owed`, is read from `live`.
    pub(crate) fn road_ground(&mut self, live: &Tree, town: &Town, owed: impl Iterator<Item = Id>) {
        self.road.unmapped.clear();
        if self.road.on.is_empty() && self.road.parked.is_empty() && self.lines.is_empty() {
            self.road.ground = None;
            return;
        }
        let tops = town.open_ground().and_then(|g| g.1);
        for id in owed {
            if self.road.on.contains_key(&id) || self.road.parked.contains_key(&id) {
                continue;
            }
            let boxes = boxes_on(live, town.ground, id).into_iter();
            let boxes = boxes.filter(|b| in_the_way(b, tops.as_deref()));
            let boxes: Vec<_> = boxes.map(|b| b.ring).collect();
            if !boxes.is_empty() {
                self.road.unmapped.push((id, boxes));
            }
        }
        let (node, version) = (town.ground, town.versions.of(town.ground));
        if (self.road.ground.as_ref()).is_some_and(|g| (g.0, g.1) == (node, version)) {
            return;
        }
        for (&id, d) in &mut self.road.on {
            if away(town, id) {
                d.ground.own.clear();
                d.ground.near.clear();
            }
        }
        self.road.ground = town
            .open_ground()
            .map(|(surface, tops)| (node, version, surface, tops));
    }

    /// What its thing's entry says of `place`: as kept while the entries and the thing's fields are the same, else read.
    fn held_in(&self, live: &Tree, place: (Id, u64)) -> Option<Arc<Held>> {
        let fields = live.node(live.handle(place.0)?)?.shared_fields();
        let entries = self.place_entries();
        let kept = self.road.places.as_ref();
        let kept = kept.filter(|(of, _)| Arc::ptr_eq(of, &entries));
        match kept.and_then(|(_, all)| all.get(&place)) {
            Some((of, held)) if Arc::ptr_eq(of, fields) => held.clone(),
            _ => crate::edit_places::held_of(live, &entries, place).map(Arc::new),
        }
    }

    /// Reads anew who is on the things on the ground, for [`Engine::met`].
    pub(super) fn look_upon(&mut self, live: &Tree, c: &Controller, now: Micros) {
        let mut places = Places::new();
        for b in c.bodies().chain(c.resting()) {
            let frame = b.pose.frame;
            let n = live.handle(frame.node).and_then(|h| live.node(h));
            if let (Some(slot), Some(n)) = (frame.slot, n) {
                let place = (frame.node, slot);
                (places.entry(place))
                    .or_insert_with(|| (Arc::clone(n.shared_fields()), self.held_in(live, place)));
            }
        }
        self.road.places = Some((self.place_entries(), places));
        let ground = self.road.ground.as_ref();
        let upon = ground.map(|g| self.on_things(live, c, (g.0, g.3.as_deref()), now));
        self.road.upon = upon.unwrap_or_default();
        self.road.looked = Some(now);
    }

    /// What is in the way of a thing that goes over `way`: those on things as last read ([`Engine::look_upon`]).
    fn met(&self, c: &Controller, thing: Id, way: &Swept, at: Micros) -> Met {
        let ground = self.road.ground.as_ref()?.0;
        let mut met: Met = None;
        for b in near_way(c, ground, way).chain(c.crossers()) {
            let (node, q) = sim::index::place_of(b);
            if node == ground {
                for q in stands_on(c, b, q) {
                    nearest(&mut met, way.meets(q, radius(c, b.id) + ROOM), Some(b.id));
                }
            }
        }
        // What a line hauls goes with it: neither it nor who is on it is in its way.
        let own = |id: Id| id == thing || self.lines.of(id) == Some(thing);
        for (body, on, points) in &self.road.upon {
            if !own(*on) {
                for &q in points {
                    nearest(&mut met, way.meets(q, radius(c, *body) + ROOM), Some(*body));
                }
            }
        }
        for (crew, q, r) in self.loads_about(ground) {
            nearest(&mut met, way.meets(q, r + ROOM), Some(crew));
        }
        let mut other = |id: Id, s: &Swept| {
            if id != thing && way.beside(s) {
                let (points, r) = s.points();
                for q in points {
                    nearest(&mut met, way.meets(q, r + ROOM), Some(id));
                }
            }
        };
        for (&id, d) in &self.road.on {
            if id != thing {
                other(id, &self.span_of(id, d, at));
            }
        }
        for (&id, s) in &self.road.parked {
            other(id, s);
        }
        for (id, s) in self.lines.booked(at, Some(way.bounds)) {
            other(id, &s);
        }
        for (id, boxes) in self.road.unmapped.iter().filter(|(id, _)| !own(*id)) {
            for ring in boxes {
                nearest(&mut met, way.before(ring), Some(*id));
            }
        }
        met
    }

    /// The ground `d`, which is thing `id`, has booked at `at`.
    fn span_of<'a>(&'a self, id: Id, d: &Drive, at: Micros) -> Cow<'a, Swept> {
        let (of, spans) = &self.road.spans;
        match spans.get(&id).filter(|_| *of == at) {
            Some(s) => Cow::Borrowed(s),
            None => Cow::Owned(d.going.over(d.going.span(at))),
        }
    }

    /// Whether the ground itself still has room for it all along `way`, read once for each pose on each version of it.
    fn walled(&self, d: &mut Drive, way: &Swept) -> Met {
        let (_, version, surface, tops) = self.road.ground.as_ref()?;
        if d.judged.0 != *version {
            (d.ground.surface, d.ground.tops) = (surface.clone(), tops.clone());
            d.judged = (*version, way.poses().next().map_or(0, |p| p.0));
        }
        let mut last = way.poses().next()?.0;
        for (t, p) in way.poses() {
            if t > d.judged.1 {
                if !d.ground.clear(&d.going.make, p) {
                    return Some((last, None));
                }
                d.judged.1 = t;
            }
            last = t;
        }
        None
    }

    /// One step of the bodies' clock, before they step to `at`: each thing on its way brakes, waits, or goes on.
    pub(super) fn drive_on(&mut self, live: &Tree, c: &Controller, at: Micros) {
        if !self.road.on.is_empty() {
            self.look_upon(live, c, at);
        }
        let ids: Vec<Id> = self.road.on.keys().copied().collect();
        let booked = |d: &Drive| d.going.over(d.going.span(at));
        let spans = self.road.on.iter().map(|(&id, d)| (id, booked(d)));
        self.road.spans = (at, spans.collect());
        for id in ids {
            if let Some(mut d) = self.road.on.remove(&id) {
                let clock = d.course.going.clock;
                self.drive_step(live, c, id, &mut d, at);
                if d.course.going.clock != clock {
                    self.road.spans.1.insert(id, booked(&d));
                }
                self.road.on.insert(id, d);
            }
        }
        self.lines_on(live, c, at);
    }

    /// The same step for each thing that goes from stop to stop (#10182): what is in its way is asked only of one with
    /// something that moves about it, its own riders left out.
    fn lines_on(&mut self, live: &Tree, c: &Controller, at: Micros) {
        /// How old what was read of those on things may be while nobody is near, µs: none goes farther in it than the
        /// room it is asked about in is wide.
        const OLD: Micros = 250_000;
        let Some(ground) = self.road.ground.as_ref().map(|g| g.0) else {
            return;
        };
        let all = self.lines.about(at);
        if all.is_empty() {
            return;
        }
        if (self.road.looked).is_none_or(|l| !(0..OLD).contains(&(at - l))) {
            self.look_upon(live, c, at);
        }
        let mut nears: BTreeMap<Id, bool> = BTreeMap::new();
        for &(id, p, far) in &all {
            if nears.get(&id).is_some_and(|near| *near) {
                continue;
            }
            let close = |q: Xz, r: i64| (0..2).all(|k| (p[k] - q[k]).abs() < far + r);
            let own = |thing: Id| self.lines.of(thing) == Some(id);
            let rides = |b: Id| c.body(b).is_some_and(|b| own(b.pose.frame.node));
            let about = c.near().bodies_within(ground, p, far);
            let mut upon = self.road.upon.iter().filter(|(_, on, _)| !own(*on));
            let near = about.iter().any(|&(b, _)| !rides(b))
                || upon.any(|(b, _, points)| points.iter().any(|&q| close(q, radius(c, *b))))
                || c.crossers().any(|b| close(sim::index::place_of(b).1, 0))
                || self.loads_about(ground).any(|(_, q, r)| close(q, r))
                || all.iter().any(|&(other, q, r)| other != id && close(q, r))
                || self.road.on.values().any(|d| {
                    let m = &d.going.make;
                    let [_, stops] = d.going.wants(0);
                    close(
                        d.going.at(at).at,
                        m.reach() + m.speed / 1_000 * (stops / 1_000),
                    )
                })
                || self
                    .road
                    .parked
                    .values()
                    .any(|s| close(s.bounds[0], 0) || close(s.bounds[1], 0));
            nears.insert(id, near);
        }
        for (id, near) in nears {
            if near && self.road.looked != Some(at) {
                self.look_upon(live, c, at);
            }
            let Some(mut line) = self.lines.take(id) else {
                continue;
            };
            line.nears(near);
            if let Err(r) = line.step(at, &|way| self.met(c, id, way, at)) {
                eprintln!("worldd: the line of {} does not brake: {r}", show(id));
            }
            self.lines.give(id, line);
        }
    }

    /// Whether anybody or anything that moves is where a line's thing is to be drawn onto its way, for each that asks.
    pub(crate) fn lines_asked(&mut self, live: &Tree, c: &Controller, now: Micros) {
        let asked = self.lines.asked();
        if self.road.ground.is_none() || asked.is_empty() {
            return;
        }
        self.look_upon(live, c, now);
        for (id, way) in asked {
            let met = self.met(c, id, &way, now);
            self.lines.answer(id, met);
        }
    }

    /// Whether the world stays awake for the things that go from stop to stop: one of them could come to a body
    /// that stands on its way, or is on something there; or one of them stops or sets off for who drives it.
    pub(crate) fn lines_awake(
        &self,
        live: &Tree,
        (c, slots): (&Controller, &Slots),
        ground: Id,
        gone: &dyn Fn(Id, Micros) -> bool,
    ) -> bool {
        self.lines.awake(slots, gone, &|now| {
            let on = c.bodies().filter_map(|b| {
                let (node, at) = sim::index::place_of(b);
                (node == ground).then(|| (b.id, stands_on(c, b, at)))
            });
            let tops = self.road.ground.as_ref().and_then(|g| g.3.as_deref());
            let upon = self.on_things(live, c, (ground, tops), now).into_iter();
            let upon = upon.filter(|(_, on, _)| self.lines.of(*on).is_none());
            let all = on.chain(upon.map(|(b, _, points)| (b, points)));
            all.flat_map(|(b, points)| {
                let room = radius(c, b) + ROOM;
                points.into_iter().map(move |q| (q, room))
            })
            .collect()
        })
    }

    /// The place `thing`, which goes from stop to stop, is driven from, where nobody drives it ([`crate::lines`]).
    pub(crate) fn alone(&self, thing: Id) -> Option<u64> {
        self.lines.alone(thing)
    }

    /// Whether what `body` drives from stop to stop stands at one for want of a driver ([`crate::lines::Lines::wheel_idle`]).
    pub(crate) fn wheel_idle(&self, slots: &Slots, body: Id) -> Option<bool> {
        self.lines.wheel_idle(slots, body)
    }

    fn drive_step(&self, live: &Tree, c: &Controller, id: Id, d: &mut Drive, at: Micros) {
        if d.ends {
            return;
        }
        let [phase, stands] = d.going.span(at);
        let still = d.still(at);
        let stops = |d: &Drive| matches!(d.order.does, Does::Stops { .. });
        let drives = live
            .handle(d.order.by)
            .and_then(|h| live.node(h))
            .is_some_and(|n| n.parent() == Some(id));
        if !drives && !stops(d) {
            d.does(Does::Stops { on: None });
        }
        if phase >= d.course.within || (still && stops(d)) {
            d.ends = true;
            return;
        }
        if still {
            self.drive_waits(live, c, id, d, phase, at);
            return;
        }
        let way = d.going.over([phase, stands.min(d.course.within)]);
        let mut met = self.met(c, id, &way, at);
        if let Some((by, _)) = self.walled(d, &way) {
            nearest(&mut met, Some(by), None);
        }
        let halts = stops(d) || d.halts();
        if d.course.going.clock.is_some_and(|k| k.to == 0) {
            // Braking: harder, when something has come nearer than where it would stand.
            if let Some((by, who)) = met
                && by + 50_000 < stands
            {
                d.clock(at, 0, d.going.within(at, by));
                self.drive_says(live, d, who, at);
            }
            return;
        }
        if met.is_none() && !halts {
            return;
        }
        // Where it stood last on this course: where its clock went on from there, or its start.
        if phase - d.course.going.clock.map_or(0, |k| k.phase) > GONE_ON {
            d.order.ways = 0;
        }
        let by = met.map_or(Micros::MAX / 4, |m| m.0);
        d.clock(at, 0, d.going.within(at, by));
        self.drive_says(live, d, met.and_then(|m| m.1), at);
    }

    /// It stands, or will, and says since when and for whom, unless it stops for good.
    fn drive_says(&self, live: &Tree, d: &mut Drive, on: Option<Id>, at: Micros) {
        if matches!(d.order.does, Does::Stops { .. }) {
            return;
        }
        let since = d.course.going.clock.map_or(at, |k| k.since + k.over);
        d.does(Does::Waits {
            since,
            until: since + WAITS,
            on: self.told_to_all(live, on),
            round: false,
        });
    }

    /// Until when thing `id`, `d`, which has stood since `since`, waits on at `at` for `who` before it looks for a way
    /// round; none where it looks now. It waits on for another that drives: beside that there is no way while it goes by.
    /// And of two that stand in each other's way the one with the lesser id goes first: two that both look at once get in
    /// each other's way again. [`WAITS_BY`] in all for one stand, whatever the other does.
    fn waits_on(
        &self,
        (id, d): (Id, &Drive),
        who: Option<Id>,
        since: Micros,
        at: Micros,
    ) -> Option<Micros> {
        let until = (at + WAITS).min(since + WAITS_BY);
        let who = who.filter(|_| until > at)?;
        let other = self.road.on.get(&who).filter(|o| !o.ends)?;
        let drives = other.course.going.clock.is_none_or(|k| k.to > 0);
        let first = || {
            let [from, to] = other.going.wants(other.going.span(at)[0]);
            let way = other.going.over([from, to.min(other.course.within)]);
            let (points, r) = d.going.over(d.going.span(at)).points();
            let waits = matches!(other.order.does, Does::Waits { .. });
            waits && points.iter().any(|&q| way.meets(q, r + ROOM).is_some())
        };
        (drives || (who < id && first())).then_some(until)
    }

    /// `on`, where a note everybody reads may name it ([`crate::closed::Closed::tells_of`]).
    fn told_to_all(&self, live: &Tree, on: Option<Id>) -> Option<Id> {
        let on = on?;
        let closed = crate::closed::Closed::of(self.entries.obj().unwrap_or(&[]));
        closed.tells_of(live, on, None).then_some(on)
    }

    /// It stands at `phase` of its course and waits: every [`LOOKS`] it looks whether it can go on.
    fn drive_waits(
        &self,
        live: &Tree,
        c: &Controller,
        id: Id,
        d: &mut Drive,
        phase: Micros,
        at: Micros,
    ) {
        if d.halts() {
            return;
        }
        let Does::Waits {
            since, until, on, ..
        } = d.order.does
        else {
            return self.drive_says(live, d, None, at);
        };
        let waited = at - since;
        if waited < LOOKS || waited % LOOKS >= way::STEP {
            return;
        }
        let [from, to] = d.going.wants(phase);
        let way = d.going.over([from, to.min(d.course.within)]);
        let mut met = self.met(c, id, &way, at);
        // The ground is judged anew from here: it was judged only up to where it was free.
        d.judged.1 = d.judged.1.min(phase);
        if let Some((by, _)) = self.walled(d, &way) {
            nearest(&mut met, Some(by), None);
        }
        let Some((_, who)) = met else {
            d.clock(at, FULL_RATE, d.going.brakes());
            d.does(Does::Goes);
            return;
        };
        let told = self.told_to_all(live, who);
        if at >= until
            && let Some(until) = self.waits_on((id, &*d), who, since, at)
        {
            d.does(Does::Waits {
                since,
                until,
                on: told,
                round: false,
            });
            return;
        }
        // Ground that has changed does not go out of the way.
        let waits = at < until && who.is_some();
        let round = !waits && d.order.ways < WAYS_MOST;
        if waits || round {
            if round || on != told {
                d.does(Does::Waits {
                    since,
                    until,
                    on: told,
                    round,
                });
            }
        } else {
            d.does(Does::Stops { on: told });
        }
        if round {
            d.order.ways += 1;
            d.looks = Looks::Ask((d.order.to, d.order.near), None);
        }
    }

    /// The ground each thing on its way has booked at `at`, and each just put down stands on.
    pub(super) fn booked(&self, at: Micros) -> Booked {
        let on = self.road.on.iter();
        let on = on.map(|(&id, d)| (id, self.span_of(id, d, at).into_owned(), 0));
        let parked = self.road.parked.iter().map(|(&id, s)| (id, s.clone(), 0));
        let next = |(&body, &(by, _)): (&Id, &(Id, Xz))| {
            let (_, ways) = self.wants(by, at)?;
            Some((
                body,
                ways.into_iter().map(|(s, more)| (by, s, more)).collect(),
            ))
        };
        Booked {
            ground: self.road.ground.as_ref().map(|g| g.0),
            by: on.chain(parked).chain(self.lines.kept_off(at)).collect(),
            next: self.road.backs.iter().filter_map(next).collect(),
        }
    }

    /// The ground thing `by`, on its way, goes over next at full speed, as walkers keep off it, and whether it stands before
    /// that for somebody or something. None of one that goes no farther.
    fn wants(&self, by: Id, at: Micros) -> Option<(bool, Vec<(Swept, i64)>)> {
        let Some(d) = self.road.on.get(&by) else {
            return self.lines.wants(by, at);
        };
        if d.ends || matches!(d.order.does, Does::Stops { .. }) {
            return None;
        }
        let [from, to] = d.going.wants(d.going.span(at)[0]);
        let way = d.going.over([from, to.min(d.course.within)]);
        Some((d.still(at), vec![(way, 0)]))
    }

    /// #12047: whoever is held on a walk by a thing that stands, and is in its way themselves, steps back: that thing waits
    /// for them, and they for it. They go by their own walk's pace to the nearest point clear of the ground it goes over
    /// next, and keep off that ground until it has gone by ([`Booked::next`]).
    pub(super) fn steps_back(
        &mut self,
        c: &Controller,
        controls: &mut [(Id, sim::controller::Driver, replica::pose::ControllerInput)],
        at: Micros,
    ) {
        if self.road.holds.is_empty() && self.road.backs.is_empty() {
            return;
        }
        let mut backs = std::mem::take(&mut self.road.backs);
        let Some((ground, _, surface, _)) = self.road.ground.as_ref() else {
            return;
        };
        let here = |body: Id| {
            let (node, q) = sim::index::place_of(c.body(body)?);
            (node == *ground).then_some(q)
        };
        let near = |ways: &[(Swept, i64)], q: Xz, room: i64| {
            ways.iter()
                .any(|(s, more)| s.nearer(q, room + more).is_some())
        };
        let clear = |ways: &[(Swept, i64)], body: Id, q: Xz| {
            let room = radius(c, body) + KEEPS + CLEARLY;
            // Nor does the way there lead nearer to anything that stands or comes: no step would be taken there.
            let booked = self.booked(at).by;
            let open = |p| surface.holds(p) && nears(&booked, [q, p], room).is_none();
            back_to(q, |p| !near(ways, p, room), open)
        };
        backs.retain(|&body, (by, _)| {
            let q = here(body).filter(|_| controls.iter().any(|v| v.0 == body));
            let ways = self.wants(*by, at);
            let far = radius(c, body) + KEEPS + STEP;
            q.zip(ways)
                .is_some_and(|(q, (_, ways))| near(&ways, q, far))
        });
        for (&body, hold) in &self.road.holds {
            if at - hold.since < LOOKS || backs.contains_key(&body) {
                continue;
            }
            let (Some(q), Some((true, ways))) = (here(body), self.wants(hold.by, at)) else {
                continue;
            };
            let room = radius(c, body) + ROOM;
            if ways.iter().any(|(s, _)| s.nearer(q, room).is_some())
                && let Some(to) = clear(&ways, body, q)
            {
                backs.insert(body, (hold.by, to));
            }
        }
        for (body, _, input) in controls {
            let Some((by, to)) = backs.get_mut(body) else {
                continue;
            };
            let (Some(q), Some((_, ways))) = (here(*body), self.wants(*by, at)) else {
                continue;
            };
            if !near(&ways, q, radius(c, *body) + KEEPS) {
                continue;
            }
            // There, and still not clear: its way has changed meanwhile.
            if apart(q, *to) < CLEARLY / 2
                && let Some(anew) = clear(&ways, *body, q)
            {
                *to = anew;
            }
            let (pace, d) = (
                apart([input.velocity.x, input.velocity.z], [0, 0]),
                apart(q, *to).max(1),
            );
            let on =
                |k: usize| (i128::from(to[k] - q[k]) * i128::from(pace) / i128::from(d)) as i64;
            input.velocity = Vec3::new(on(0), 0, on(1));
        }
        self.road.backs = backs;
    }

    /// Whom something that goes by keeps where they stand, as long as an end of that is known: their walks do not stall
    /// meanwhile. After it they do as before anything else in their way.
    pub(crate) fn let_by(&self) -> BTreeSet<Id> {
        let known = self.road.holds.iter().filter(|(_, h)| h.until.is_some());
        known.map(|(&id, _)| id).collect()
    }

    /// Who wants to go on and stands before ground that something on its way has booked says so, once it has stood a
    /// while: for which thing, since when and, where that is known, until when at most. Said anew only where that has
    /// changed.
    /// Not whoever has a part in an activity: its steps lead them, and say themselves what they wait for.
    fn drives_hold(&mut self, live: &Tree, c: &Controller, now: Micros) {
        let mut held: BTreeMap<Id, (Id, Xz, i64)> = BTreeMap::new();
        if let Some(ground) = self.road.ground.as_ref().map(|g| g.0) {
            // Whoever has stepped back for a thing lets it by until it has gone, whatever it has booked till then.
            for (&body, &(by, _)) in &self.road.backs {
                if let Some(b) = c.body(body) {
                    let q = sim::index::place_of(b).1;
                    held.insert(body, (by, q, radius(c, body) + KEEPS + STEP));
                }
            }
            let lines = self.lines.kept_off(now);
            let on = self.road.on.iter();
            let on = on.map(|(&id, d)| (id, self.span_of(id, d, now), 0));
            let lines = lines
                .iter()
                .map(|(id, s, more)| (*id, Cow::Borrowed(s), *more));
            for (id, way, more) in on.chain(lines) {
                for b in near_way(c, ground, &way) {
                    let wants = c.input(b.id).is_some_and(|i| i.velocity != Vec3::ZERO);
                    let (node, q) = sim::index::place_of(b);
                    let room = radius(c, b.id) + KEEPS + STEP;
                    if wants
                        && self.activities.works_in(b.id).is_none()
                        && node == ground
                        && b.linear == Vec3::ZERO
                        && way.nearer(q, room + more).is_some()
                    {
                        held.entry(b.id).or_insert((id, q, room));
                    }
                }
            }
        }
        let gone: Vec<Id> = (self.road.holds.keys().copied())
            .filter(|id| !held.contains_key(id))
            .collect();
        let mut says: Vec<(Id, Value)> = Vec::new();
        for id in gone {
            if self
                .road
                .holds
                .remove(&id)
                .is_some_and(|h| h.said.is_some())
            {
                says.push((id, Value::Map(BTreeMap::new())));
            }
        }
        for (id, (by, q, room)) in held {
            let was = self.road.holds.get(&id);
            let since = was.map_or(now, |h| h.since);
            let known = was.filter(|h| h.by == by).and_then(|h| h.until);
            let until = (known.filter(|&t| now < t)).or_else(|| self.gone_by(by, now, q, room));
            let mut said = was.and_then(|h| h.said);
            if now - since >= LOOKS && said != Some((by, until)) {
                said = Some((by, until));
                let told = self.told_to_all(live, Some(by));
                let told = told.map(|by| (1, by.to_value()));
                let until = until.map(|t| (3, int(t)));
                let what = [(2, int(since))].into_iter().chain(told).chain(until);
                says.push((id, Value::Map(what.collect())));
            }
            let hold = Hold {
                by,
                since,
                until,
                said,
            };
            self.road.holds.insert(id, hold);
        }
        for (id, what) in says {
            let what = vec![set(id, F_LETS_BY, what)];
            // One that has left the world meanwhile says nothing.
            self.out
                .extend(entry(live, id, what, now, Cause::World, Actor::World));
        }
    }

    /// Until when at most the thing `by` keeps whoever stands at `q` from going on: as long as it waits itself, else
    /// until the last of it is farther than `room` from there. None where no end of it is known: it has waited as long as
    /// it said, and looks for another way.
    fn gone_by(&self, by: Id, now: Micros, q: Xz, room: i64) -> Option<Micros> {
        let until = match self.road.on.get(&by) {
            None => self.lines.gone_by(by, now, q, room)? + way::AHEAD,
            Some(d) => match d.order.does {
                Does::Waits { until, .. } => until,
                Does::Goes | Does::Stops { .. } => {
                    let [phase, stands] = d.going.span(now);
                    let to = phase.saturating_add(GONE_ON).min(d.course.within);
                    let on = d.going.over([phase, to.max(stands)]);
                    let near = way::while_near(&d.going.make, on.poses(), q, room)?;
                    now + near - phase + d.going.late(now) + way::AHEAD
                }
            },
        };
        (now < until).then_some(until)
    }

    /// Whether anything is driven or was just put down, or goes from stop to stop: what is written then is asked of
    /// [`Engine::clear_of_driven`].
    pub(crate) fn any_booked(&self) -> bool {
        !self.road.on.is_empty() || !self.road.parked.is_empty() || !self.lines.is_empty()
    }

    /// Whether one that goes from stop to stop needs ground in `ring` at `now`, also with nobody near it; not one that is
    /// `its` own.
    fn line_needs(&self, ring: &[Xz; 4], its: impl Fn(Id) -> bool, now: Micros) -> bool {
        let about = [i64::min as fn(i64, i64) -> i64, i64::max]
            .map(|f| [0, 1].map(|k| ring.iter().skip(1).fold(ring[0][k], |a, p| f(a, p[k]))));
        let lines = self.lines.booked(now, Some(about));
        lines.iter().any(|(k, s)| !its(*k) && s.needs(ring))
    }

    /// Whether `carry`'s load, where it is lowered to, leaves each driven thing its room at `now`: its outline, and each box
    /// it and what is on it will have there, as [`Engine::clear_of_driven`] asks once it is written. Asked at each tick
    /// the load waits to land, so nothing is copied for it.
    pub(super) fn leaves_driven_room(&self, live: &Tree, carry: &Carry, now: Micros) -> R<()> {
        let Some(ground) = self.road.ground.as_ref().map(|g| g.0) else {
            return Ok(());
        };
        let (true, Some(h)) = (self.any_booked(), carry.hoist) else {
            return Ok(());
        };
        let (on, at, turn) = h.rest;
        let nodes = |id: Id| live.handle(id);
        let mut boxes = (nodes(carry.board).zip(nodes(on)).zip(nodes(ground)))
            .filter(|&((_, on), ground)| sim::ground::scene::fixed(live, ground, on))
            .and_then(|((load, on), ground)| solids_there(live, load, (on, at, turn), ground).ok())
            .unwrap_or_default();
        if carry.ground == ground {
            let (ring, [y0, y1]) = carry.lowering_outline(h.to, 0)?;
            boxes.push(Solid {
                ring,
                y0,
                y1,
                loose: false,
                lying: false,
            });
        }
        let mut its = with_what_holds(live, on);
        its.insert(carry.board);
        self.leave_room(&boxes, &its, &self.booked(now), now)
    }

    /// Whether `boxes` on the open ground leave each thing in `booked`, and each that goes from stop to stop, its room at
    /// `now`: `its` own ground is not asked.
    fn leave_room<'a>(
        &self,
        boxes: impl IntoIterator<Item = &'a Solid>,
        its: &BTreeSet<Id>,
        booked: &Booked,
        now: Micros,
    ) -> R<()> {
        let tops = self.road.ground.as_ref().and_then(|g| g.3.as_deref());
        let mut on = boxes.into_iter().filter(|b| in_the_way(b, tops));
        // All that a line hauls has its ground booked with its first one's: what stands on any of them stands on that.
        let own = |line: Id| {
            its.contains(&line) || its.iter().any(|&thing| self.lines.hauls(line, thing))
        };
        let needed = on.any(|b| {
            let mut others = booked.by.iter().filter(|(k, ..)| !own(*k));
            others.any(|(_, s, _)| s.needs(&b.ring)) || self.line_needs(&b.ring, own, now)
        });
        if needed { Err(in_use()) } else { Ok(()) }
    }

    /// Whether what stands anew on the ground in `preview`, of the things `changed` in it, leaves each driven thing its
    /// room at `now`: where it stands, where it is about to go, and beside it for each of its riders to step off.
    pub(crate) fn clear_of_driven(
        &self,
        live: &Tree,
        preview: &Tree,
        changed: &[Id],
        now: Micros,
    ) -> R<()> {
        let booked = self.booked(now);
        let Some(ground) = self.road.ground.as_ref().map(|g| g.0) else {
            return Ok(());
        };
        let own = |t: &Tree| {
            let n = t.handle(ground).and_then(|h| t.node(h));
            n.and_then(|n| n.fields().get(&sim::ground::scene::F_SOLIDS).cloned())
        };
        for &id in changed {
            // The whole ground is read only where its own boxes change, not for its tiles.
            if id == ground && own(live) == own(preview) {
                continue;
            }
            let key = |b: &Solid| (b.ring, b.y0, b.y1);
            let was: BTreeSet<_> = boxes_on(live, ground, id).iter().map(key).collect();
            let mut boxes = boxes_on(preview, ground, id);
            boxes.retain(|b| !was.contains(&key(b)));
            // One just put down stands on ground it has booked itself, and so does what is put on it.
            self.leave_room(&boxes, &with_what_holds(preview, id), &booked, now)?;
        }
        Ok(())
    }

    /// The driven things' part of the engine's tick: the ways come back are taken, those that have to be are asked for,
    /// those at their end are put down, and what changed is written.
    pub(super) fn drives_tick(
        &mut self,
        live: &Tree,
        c: &Controller,
        slots: &mut Slots,
        town: &Town,
        now: Micros,
    ) {
        self.drives_again(live, slots, now);
        if !self.road.on.is_empty() || !self.lines.is_empty() || !self.road.holds.is_empty() {
            self.drives_hold(live, c, now);
        }
        if self.road.on.is_empty() && self.road.parked.is_empty() {
            return;
        }
        let place = |t: &Tree, id: Id| {
            let n = t.node(t.handle(id)?)?;
            let gone = sim::ground::scene::under_way(n.fields());
            Some((n.parent(), n.slot(), n.place(), gone))
        };
        self.road
            .parked
            .retain(|&id, _| place(live, id).is_some_and(|p| place(&town.tree, id) != Some(p)));
        // One taken away while it brakes, its driver gone: brought back it stands, so its places do as well (#10360).
        self.road.on.retain(|&id, _| {
            let there = live.handle(id).is_some();
            if !there {
                slots.stands(id);
            }
            there
        });
        for (id, from, to, found) in std::mem::take(&mut self.road.back) {
            self.way_round(live, c, slots, town, (id, from, to, found), now);
        }
        let ids: Vec<Id> = self.road.on.keys().copied().collect();
        for id in ids {
            let Some(mut d) = self.road.on.remove(&id) else {
                continue;
            };
            // A steer asked under way whose time is over: nobody waits for its way.
            if let Looks::Ask(_, Some(i)) | Looks::Out(Some(i)) = d.looks
                && !self.waiting.contains_key(&i)
                && !self.road.found.contains_key(&i)
            {
                d.looks = Looks::No;
                d.does(Does::Stops { on: None });
            }
            // The same of one that goes on meanwhile: it goes to the end of the way it is on.
            if let Looks::On(i) = d.looks
                && !self.waiting.contains_key(&i)
                && !self.road.found.contains_key(&i)
            {
                d.looks = Looks::No;
            }
            self.drive_looks(live, c, slots, town, (id, &mut d), now);
            if d.ends {
                match self.drive_ends(live, slots, id, &d, now) {
                    Ok(()) => {
                        // It came to its end before it stood for a steer elsewhere: that is asked again from there.
                        if let Looks::Ask(_, Some(i)) = d.looks {
                            self.rerun.extend(self.waiting.remove(&i));
                        }
                        self.road.down.insert(id, d);
                        continue;
                    }
                    Err(r) => {
                        self.road.not_written(id, &r);
                    }
                }
            } else if std::mem::take(&mut d.unwritten) {
                let what = vec![
                    set(id, F_COURSE, d.course.to_value()),
                    set(id, F_STEER, d.order.to_value()),
                ];
                let written = entry(live, id, what, now, Cause::World, Actor::World)
                    .and_then(|e| slots.drives(id, &d.course).map(|()| e));
                match written {
                    Ok(e) => self.out.push(e),
                    Err(r) => {
                        self.road.not_written(id, &r);
                    }
                }
            }
            self.road.on.insert(id, d);
        }
    }

    /// What the world did not take of the last tick's is written again: one that was to be put down is still on its way and
    /// is put down again; one that was to set off never did; and one that goes on or brakes is put down where it is once
    /// that was not taken [`TRIES`] times in a row, since nobody sees what it does. It stands from then on, so that each
    /// try is at the same place.
    fn drives_again(&mut self, live: &Tree, slots: &mut Slots, now: Micros) {
        let mut down = std::mem::take(&mut self.road.down);
        let refused = std::mem::take(&mut self.road.refused);
        self.road.tries.retain(|id, _| refused.contains(id));
        for id in refused {
            let n = live.handle(id).and_then(|h| live.node(h));
            let goes = n.is_some_and(|n| order_of(n.fields()).is_some());
            if let Some(d) = down.remove(&id).filter(|_| goes) {
                self.road.parked.remove(&id);
                let _ = slots.drives(id, &d.course);
                self.road.on.insert(id, d);
            } else if goes && let Some(d) = self.road.on.get_mut(&id) {
                d.unwritten = true;
                if !d.ends && self.road.tries.get(&id).is_some_and(|n| *n >= TRIES) {
                    eprintln!("worldd: {} is put down where it is", show(id));
                    d.clock(now, 0, 0);
                    d.ends = true;
                }
            } else if let Some(d) = self.road.on.remove(&id) {
                slots.stands(id);
                let from = way::pose_of(&d.going.table, d.going.placed, 0);
                let stands = Swept::standing(&d.going.make, from);
                self.road.parked.insert(id, stands);
            }
        }
    }

    /// Once it stands, the way it looks for is asked for, from there.
    fn drive_looks(
        &mut self,
        live: &Tree,
        c: &Controller,
        slots: &Slots,
        town: &Town,
        (id, d): (Id, &mut Drive),
        now: Micros,
    ) {
        let Looks::Ask((to, near), intent) = d.looks else {
            return;
        };
        if d.ends || !d.still(now) {
            return;
        }
        let from = d.going.at(now);
        match self.ground_for(town, id, &d.going.make, from) {
            Ok(mut ground) if !self.road.off => {
                ground.about = self.standing_about(live, c, id, town, now);
                // It has waited: what goes from stop to stop and still stands is gone round as well.
                let lines = self.lines_that_stand(now).filter(|_| intent.is_none());
                for (s, _) in lines {
                    let (points, r) = s.points();
                    let points = points.into_iter().map(|p| (p, r + ROOM));
                    ground.about.extend(points);
                }
                ground.roads = roads_on(&town.tree, town.ground).into();
                let mut seek = Search::new(ground, d.going.make.clone(), from, to);
                if near > 0 {
                    seek = seek.near(near, self.parked_about(live, slots, town, (id, to), now));
                }
                self.road.ask(id, intent, (from, to), seek);
                d.looks = Looks::Out(intent);
            }
            _ => {
                d.looks = Looks::No;
                d.gives_up();
            }
        }
    }

    /// Thing `id` is put down where it stands on its course.
    fn drive_ends(
        &mut self,
        live: &Tree,
        slots: &mut Slots,
        id: Id,
        d: &Drive,
        now: Micros,
    ) -> R<()> {
        let (phase, _) = d.going.table.phase(now)?;
        let (at, _) = d.going.table.pose(phase);
        let pose = d.going.at(now);
        let transfer = self
            .mint
            .mint()
            .map_err(|e| refusal("id-counter-exhausted", e.to_string()))?;
        let world = (Cause::World, Actor::World);
        let mut out =
            crate::carrier::put_down(live, &self.header, transfer, id, at, pose.yaw, now, world)?;
        // Short of where it was steered it says so: where to, and who or what was in the way.
        let short = phase < d.course.within;
        let mut why = BTreeMap::from([
            (5, Value::Array(d.order.to.map(int).to_vec())),
            (6, Value::Uint(3)),
        ]);
        if let Does::Stops { on } = d.order.does {
            let on = self.told_to_all(live, on);
            why.extend(on.map(|on| (9, on.to_value())));
        }
        let what = vec![
            set(id, F_COURSE, Value::Map(BTreeMap::new())),
            set(
                id,
                F_STEER,
                Value::Map(if short { why } else { BTreeMap::new() }),
            ),
        ];
        out.push(entry(live, id, what, now, world.0, world.1)?);
        self.out.extend(out);
        slots.puts_down(id);
        self.road
            .parked
            .insert(id, Swept::standing(&d.going.make, pose));
        Ok(())
    }

    /// A way round come back for thing `id`, asked where it stood at `from`: it goes that way, or is put down.
    fn way_round(
        &mut self,
        live: &Tree,
        c: &Controller,
        slots: &mut Slots,
        town: &Town,
        (id, from, to, found): (Id, Pose, Xz, Found),
        now: Micros,
    ) {
        let Some(mut d) = self.road.on.remove(&id) else {
            return;
        };
        let asked = d.looks == Looks::Out(None) && d.order.to == to;
        if !asked || d.ends || d.going.at(now) != from {
            self.road.on.insert(id, d);
            return;
        }
        d.looks = Looks::No;
        // What it waits for drives by meanwhile, or goes first: it waits on for that, and this look for a way round is none.
        if let Does::Waits { since, .. } = d.order.does {
            let [phase, _] = d.going.span(now);
            let [first, last] = d.going.wants(phase);
            let way = d.going.over([first, last.min(d.course.within)]);
            let who = self.met(c, id, &way, now).and_then(|m| m.1);
            if let Some(until) = self.waits_on((id, &d), who, since, now) {
                d.order.ways = d.order.ways.saturating_sub(1);
                d.does(Does::Waits {
                    since,
                    until,
                    on: self.told_to_all(live, who),
                    round: false,
                });
                self.road.on.insert(id, d);
                return;
            }
        }
        if !matches!(found, Found::Way(_)) {
            let [x, z] = from.at.map(|v| v as f64 / 1e6);
            eprintln!(
                "worldd: {} finds no way round at ({x:.2}, {z:.2}) m: {found:?}",
                show(id)
            );
        }
        // The place it was to come to is another's by now: it looks for the next one, as for any other way round.
        let free = match &found {
            Found::Way(poses) => {
                self.leaves_room(live, slots, town, (id, &d.going.make, d.order), poses, now)
            }
            _ => true,
        };
        if !free && !matches!(d.order.does, Does::Stops { .. }) && d.order.ways < WAYS_MOST {
            d.order.ways += 1;
            d.unwritten = true;
            d.looks = Looks::Ask((to, d.order.near), None);
            self.road.on.insert(id, d);
            return;
        }
        if let Found::Way(poses) = found
            && free
            && !matches!(d.order.does, Does::Stops { .. })
        {
            let order = Order { to, ..d.order };
            let make = d.going.make.clone();
            let by = (Cause::World, Actor::World);
            match self.set_off(live, c, slots, town, (id, make, order), &poses, now, by) {
                Ok(()) => return,
                Err(r) => eprintln!("worldd: {} does not go round: {r}", show(id)),
            }
        }
        d.gives_up();
        self.road.on.insert(id, d);
    }

    /// Thing `id` sets off at `now` along `poses`: its course and its order written, its seats' places taken back.
    #[allow(clippy::too_many_arguments)]
    fn set_off(
        &mut self,
        live: &Tree,
        c: &Controller,
        slots: &mut Slots,
        town: &Town,
        (id, make, order): (Id, Make, Order),
        poses: &[Pose],
        now: Micros,
        (cause, actor): (Cause, Actor),
    ) -> R<()> {
        let from = *poses.first().ok_or_else(|| refusal("way-too-short", ""))?;
        let order = order.stands_at(poses);
        let ground = self.ground_for(town, id, &make, from)?;
        let course = way::course(poses, &make, |p| ground.height(p), now)?;
        let table = course.load()?;
        let version = town.versions.of(town.ground);
        let mut d = Drive {
            going: Moving {
                make,
                table,
                placed: from.yaw,
            },
            course,
            order: Order {
                does: Does::Goes,
                ..order
            },
            ground,
            judged: (version, 0),
            looks: Looks::No,
            unwritten: false,
            ends: false,
        };
        self.road.ground = town
            .open_ground()
            .map(|(surface, tops)| (town.ground, version, surface, tops));
        self.look_upon(live, c, now);
        // Somebody is in the way of its very first steps: it waits before it begins.
        let first = d.going.over(d.going.wants(0));
        if let Some((_, who)) = self.met(c, id, &first, now) {
            d.clock(now, 0, 0);
            self.drive_says(live, &mut d, who, now);
        }
        d.unwritten = false;
        let what = vec![
            set(id, F_COURSE, d.course.to_value()),
            set(id, F_STEER, d.order.to_value()),
        ];
        let e = entry(live, id, what, now, cause, actor)?;
        slots.drives(id, &d.course)?;
        self.out.push(e);
        self.road.parked.remove(&id);
        self.road.waited.remove(&id);
        self.road.spans.1.remove(&id);
        self.road.on.insert(id, d);
        Ok(())
    }

    /// Thing `id`, on its way, goes on along `poses` from the end of it, as `order` says: its course laid on and written.
    /// Not where it is about to stand at that end already, nor where what it would then book is not free: false.
    #[allow(clippy::too_many_arguments)]
    fn goes_on(
        &mut self,
        live: &Tree,
        c: &Controller,
        slots: &mut Slots,
        (id, order): (Id, Order),
        poses: &[Pose],
        now: Micros,
        (cause, actor): (Cause, Actor),
    ) -> R<bool> {
        self.look_upon(live, c, now);
        // One that has given up its way meanwhile, for whoever was in it, is put down where it stands.
        let stops = |d: &Drive| d.ends || matches!(d.order.does, Does::Stops { .. });
        if self.road.on.get(&id).is_none_or(stops) {
            return Ok(false);
        }
        let Some(mut d) = self.road.on.remove(&id) else {
            return Ok(false);
        };
        let went = self.laid_on(c, id, &d, poses, now);
        let Some((course, table, gone)) = went else {
            self.road.on.insert(id, d);
            return Ok(false);
        };
        let was = std::mem::replace(&mut d.course, course);
        let order = Order {
            does: d.order.does,
            ..order.stands_at(poses)
        };
        let what = vec![
            set(id, F_COURSE, d.course.to_value()),
            set(id, F_STEER, order.to_value()),
        ];
        let written = entry(live, id, what, now, cause, actor)
            .and_then(|e| slots.drives(id, &d.course).map(|()| e));
        let done = match written {
            Ok(e) => {
                self.out.push(e);
                (d.going.table, d.order) = (table, order);
                // Its own time is counted from where its course begins now; the ground from here on is judged anew.
                let [phase, _] = d.going.span(now);
                d.judged.1 = (d.judged.1 - gone).min(phase);
                (d.looks, d.unwritten) = (Looks::No, false);
                self.road.spans.1.remove(&id);
                Ok(true)
            }
            Err(r) => {
                d.course = was;
                Err(r)
            }
        };
        self.road.on.insert(id, d);
        done
    }

    /// The course of `d`, which is thing `id`, with `poses` laid on from its end, its table, and how much of the time of
    /// its own it had counted falls away. None where it is too late for that, or what it would book then is not free.
    fn laid_on(
        &self,
        c: &Controller,
        id: Id,
        d: &Drive,
        poses: &[Pose],
        now: Micros,
    ) -> Option<(Course, Table, Micros)> {
        let table = &d.going.table;
        let [phase, stands] = d.going.span(now);
        // One that brakes or stands does so where it was to; one that goes has two steps to go as it was.
        let brakes = table.clock.is_some_and(|k| k.to == 0);
        let by = if brakes { stands } else { phase + way::AHEAD };
        let height = |p| d.ground.height(p);
        let on = way::join(&d.course, table, by, poses, &d.going.make, height)?;
        let on = way::since(&on, &on.load().ok()?, now - KEPT);
        let going = Moving {
            table: on.load().ok()?,
            ..d.going.clone()
        };
        let [is, by] = going.span(now);
        let books = going.over([is, by]);
        let clear = |(_, p): (Micros, Pose)| d.ground.clear(&going.make, p);
        let free = brakes || (self.met(c, id, &books, now).is_none() && books.poses().all(clear));
        free.then_some((on, going.table, phase - is))
    }

    /// `a`, a steer, stop or land of driven thing `id`.
    pub(super) fn drive_act(
        &mut self,
        live: &Tree,
        c: &Controller,
        slots: &mut Slots,
        town: &Town,
        (a, id, ask): (&Act, Id, Ask),
        now: Micros,
    ) -> R<()> {
        let mut found = self.road.found.remove(&a.id);
        let again = self.road.again.remove(&a.id).unwrap_or(0);
        let nowhere = self.road.wheres.remove(&a.id);
        if self.road.over.remove(&a.id) {
            return Err(refusal(
                "steer-overtaken",
                format!(
                    "{} was told to stop or steered elsewhere since; next: ask again once it stands",
                    show(id)
                ),
            ));
        }
        let aboard = slots
            .seated()
            .iter()
            .any(|&(b, thing, _)| b == a.body && thing == id);
        if !aboard {
            return Err(refusal(
                "not-aboard",
                format!(
                    "{} is not aboard {}; next: sit down where it is driven from, then steer it",
                    show(a.body),
                    show(id)
                ),
            ));
        }
        if ask != Ask::Steer {
            self.road.overtaken(id, a.id);
            let Some(d) = self.road.on.get_mut(&id) else {
                return Err(refusal(
                    "not-moving",
                    format!("{} stands and stays; next: rise to get off", show(id)),
                ));
            };
            d.order.does = Does::Stops { on: None };
            // Said at once and by whom; the course it brakes on follows.
            let what = vec![set(id, F_STEER, d.order.to_value())];
            let by = (Cause::Intent(a.id), Actor::Soul(a.soul));
            self.out.push(entry(live, id, what, now, by.0, by.1)?);
            return Ok(());
        }
        let driven = self.driven(live, id, town.ground)?;
        if slots.in_place(id, driven.drive) != Some((a.body, true)) {
            return Err(refusal(
                "not-its-driver",
                format!(
                    "{} is a passenger: whoever sits where {} is driven from steers it; any rider may carrier:stop it",
                    show(a.body),
                    show(id)
                ),
            ));
        }
        if let Some(asked) = nowhere {
            return self.drive_where(live, c, slots, town, (a, id, &driven), (asked, found), now);
        }
        let to = crate::carrier::point(&a.params)?;
        let near = near(&a.params)?;
        let m = |v: i64| v as f64 / 1e6;
        // Under way it goes on there from the end of its way, when it is about to come to that and does not turn back for
        // it; else it brakes first, and the way there is searched from where it then stands.
        let moving = self.road.on.get(&id).map(|d| d.going.at(now));
        let on = self
            .road
            .on
            .get(&id)
            .is_some_and(|d| d.looks == Looks::On(a.id));
        let onward = self.road.on.get(&id).and_then(|d| d.on_from(to, now));
        let from = onward.or(moving).unwrap_or(driven.at);
        let far = |k: usize| i128::from(to[k] - from.at[k]) * i128::from(to[k] - from.at[k]);
        // Asked once: a way on that has come back was within it from the end it goes on from.
        if !on && far(0) + far(1) > i128::from(STEER_RANGE) * i128::from(STEER_RANGE) {
            return Err(refusal(
                "out-of-bounds",
                format!(
                    "({:.1}, {:.1}) m is more than {:.0} m from {}; next: steer to a place on the way first",
                    m(to[0]),
                    m(to[1]),
                    m(STEER_RANGE),
                    show(id)
                ),
            ));
        }
        let comes = self.still_comes(c, (id, driven.at.at, town.ground), a.body, now);
        let on_it = slots.unsettled(id).map(|who| (who, "is getting on or off"));
        if let Some((who, does)) = on_it.or(comes.map(|who| (who, "is on the way to get on"))) {
            let closed = crate::closed::Closed::of(self.entries.obj().unwrap_or(&[]));
            let who = match closed.tells_of(live, who, Some(a.body)) {
                true => show(who),
                false => "somebody".to_owned(),
            };
            return Err(refusal(
                "somebody-getting-on",
                format!("{who} {does} {}; next: wait 2 s, then ask again", show(id)),
            ));
        }
        let order = Order {
            by: a.body,
            to,
            does: Does::Goes,
            ways: 0,
            near,
            stands: None,
        };
        let by = (Cause::Intent(a.id), Actor::Soul(a.soul));
        // Where it was to come to stand is another's by now: the next place near there is looked for.
        if let Some((_, Found::Way(poses))) = &found
            && !self.leaves_room(live, slots, town, (id, &driven.make, order), poses, now)
        {
            found = match again < AGAIN {
                true => None,
                false => Some((from, Found::Taken(None))),
            };
            self.road
                .again
                .extend((again < AGAIN).then_some((a.id, again + 1)));
        }
        if on
            && let Some((_, Found::Way(poses))) = &found
            && self.goes_on(live, c, slots, (id, order), poses, now, by)?
        {
            return Ok(());
        }
        // A way on that came too late is as one that never came; that there is none holds as long as it is on its way.
        let of_use = |(p, f): &(Pose, Found)| match (on, f) {
            (true, Found::Way(_)) => false,
            (true, _) => true,
            (false, _) => *p == from,
        };
        let Some((asked, found)) = found.filter(of_use) else {
            if self.road.off {
                return Err(refusal("way-search-off", "no way can be searched for now"));
            }
            self.road.overtaken(id, a.id);
            if let Some(d) = self.road.on.get_mut(&id) {
                if d.ends || matches!(d.order.does, Does::Stops { .. }) {
                    return Err(refusal(
                        "stopping",
                        format!("{} is stopping; next: ask again once it stands", show(id)),
                    ));
                }
                // The way on is searched once: one that came back too late to be laid on is not asked for so again.
                d.looks = match onward {
                    Some(_) if !on => Looks::On(a.id),
                    _ => Looks::Ask((to, near), Some(a.id)),
                };
            }
            let stands = !self.road.on.contains_key(&id);
            if stands || onward.is_some() && !on {
                let mut ground = self.ground_for(town, id, &driven.make, from)?;
                ground.about = self.standing_about(live, c, id, town, now);
                ground.roads = roads_on(&town.tree, town.ground).into();
                // They got on where it set off, not at the end of its way: there they step off as anywhere.
                if let Some(d) = self.road.on.get(&id) {
                    ground.from = d.ground.from;
                }
                let mut seek = Search::new(ground, driven.make, from, to);
                if near > 0 {
                    seek = seek.near(near, self.parked_about(live, slots, town, (id, to), now));
                }
                self.road.ask(id, Some(a.id), (from, to), seek);
            }
            self.waiting.insert(a.id, a.clone());
            return Ok(());
        };
        let refused = match found {
            Found::Way(poses) => {
                let what = (id, driven.make, order);
                match self.set_off(live, c, slots, town, what, &poses, now, by) {
                    Ok(()) => return Ok(()),
                    Err(r) => r,
                }
            }
            Found::Unsure(near) => {
                let next = match near {
                    None => "; next: steer to a nearer place on the way first".to_owned(),
                    Some(p) if p == asked.at => {
                        ", but no way nearer than where it stands was found; next: rise, and go on on foot".to_owned()
                    }
                    Some(p) => format!(
                        "; next: steer to a nearer place on the way first; it can come to ({:.1}, {:.1}) m, the nearest place a way was found to, still {:.0} m from there",
                        m(p[0]),
                        m(p[1]),
                        m(p[0] - to[0]).hypot(m(p[1] - to[1])),
                    ),
                };
                refusal(
                    "no-way-in-time",
                    format!(
                        "no way from ({:.1}, {:.1}) m to ({:.1}, {:.1}) m was found in time; there may be one all the same{next}",
                        m(asked.at[0]),
                        m(asked.at[1]),
                        m(to[0]),
                        m(to[1]),
                    ),
                )
            }
            Found::Full(near) => {
                let size = [0, 1].map(|k| driven.make.half[k] * 2);
                refusal(
                    "no-way-for-its-size",
                    format!(
                        "{} ({:.1} m by {:.1} m) has no room at ({:.1}, {:.1}) m, whichever way it faces; next: carrier:steer to the nearest place that has, if it can come to ({:.1}, {:.1}) m",
                        show(id),
                        m(size[0]),
                        m(size[1]),
                        m(to[0]),
                        m(to[1]),
                        m(near[0]),
                        m(near[1]),
                    ),
                )
            }
            taken @ (Found::Taken(_) | Found::Kept(_)) => {
                let there = |p: Xz| format!("({:.1}, {:.1}) m", m(p[0]), m(p[1]));
                let next = match taken {
                    Found::Kept(p) => format!(
                        "it can come to {}, the nearest place a way was found to: carrier:steer there, or to where it was to go again once one of them has gone",
                        there(p)
                    ),
                    Found::Taken(Some(p)) => format!(
                        "carrier:steer to the nearest place that has room, if it can come to {}, or there again once one of them has gone",
                        there(p)
                    ),
                    _ => "carrier:steer to another place, or there again once one of them has gone"
                        .to_owned(),
                };
                refusal(
                    "place-taken",
                    format!(
                        "others stand or come to stand at ({:.1}, {:.1}) m before {}, and no other place within {:.1} m of there will do (none behind a wall or on a road is taken unasked); next: {next}",
                        m(to[0]),
                        m(to[1]),
                        show(id),
                        m(near),
                    ),
                )
            }
            Found::None(near) => {
                let size = [0, 1].map(|k| driven.make.half[k] * 2);
                let next = near.map_or_else(
                    || "it has no room to move off now: something or somebody stands too close to it; next: have them make room, or rise and wheel it to open ground".to_owned(),
                    |p| {
                        if p == asked.at {
                            return "no way nearer than where it stands was found; next: rise, and go on on foot".to_owned();
                        }
                        format!(
                            "it can come to ({:.1}, {:.1}) m, the nearest place a way was found to; next: carrier:steer there",
                            m(p[0]),
                            m(p[1])
                        )
                    },
                );
                refusal(
                    "no-way-for-its-size",
                    format!(
                        "from ({:.1}, {:.1}) m there is no way to ({:.1}, {:.1}) m wide and level enough for {} ({:.1} m by {:.1} m; it needs a way {:.1} m wide, so that its riders can step off beside it): {next}",
                        m(asked.at[0]),
                        m(asked.at[1]),
                        m(to[0]),
                        m(to[1]),
                        show(id),
                        m(size[0]),
                        m(size[1]),
                        m(driven.make.lane()),
                    ),
                )
            }
        };
        // One that braked for this steer stands on its way: it is put down there. One that went on goes to the end of it.
        if let Some(d) = self.road.on.get_mut(&id) {
            d.looks = Looks::No;
            if !on {
                d.does(Does::Stops { on: None });
            }
        }
        Err(match on {
            true => Refusal {
                detail: format!(
                    "{}; meanwhile it goes on to where it was steered",
                    refused.detail
                ),
                ..refused
            },
            false => refused,
        })
    }

    /// Whether thing `id` is not on its way.
    pub fn drive_stands(&self, id: Id) -> bool {
        !self.road.on.contains_key(&id)
    }

    /// #11936: the steer `intent` names no place: it is answered with where the thing can go.
    pub fn steers_nowhere(&mut self, intent: Id, asked: Where) {
        self.road.wheres.insert(intent, asked);
    }

    /// The next act the refusal of steer `intent` named, once.
    pub fn where_next(&mut self, intent: Id) -> Option<Box<replica::intents::NextStep>> {
        (self.road.where_next.take_if(|(id, _)| *id == intent)).map(|(_, next)| next)
    }

    /// #11936: `a`, a steer of thing `id` that names no place: asks a way to the next place, or refuses it with those one
    /// was found to. Each is searched and judged as the steer to it is ([`Engine::drive_act`]); nothing is set off, and no
    /// other steer is overtaken.
    #[allow(clippy::too_many_arguments)]
    fn drive_where(
        &mut self,
        live: &Tree,
        c: &Controller,
        slots: &Slots,
        town: &Town,
        (a, id, driven): (&Act, Id, &Driven),
        (mut asked, found): (Where, Option<(Pose, Found)>),
        now: Micros,
    ) -> R<()> {
        let from = driven.at;
        let nowhere = found.is_none() && asked.asks.is_empty();
        let by = *asked.by.get_or_insert(now.saturating_add(Where::LONG));
        if let Some((was, found)) = found
            && let Some(place) = asked.asks.pop_front()
        {
            asked.unsure |= was != from || matches!(found, Found::Unsure(_));
            if was == from
                && let Found::Way(poses) = &found
            {
                let order = Order {
                    by: a.body,
                    to: place.to,
                    does: Does::Goes,
                    ways: 0,
                    near: place.near,
                    stands: None,
                };
                let ground = self.ground_for(town, id, &driven.make, from)?;
                let goes = way::course(poses, &driven.make, |p| ground.height(p), now).is_ok();
                if goes
                    && self.leaves_room(live, slots, town, (id, &driven.make, order), poses, now)
                {
                    asked.there.push((place.id, place.metres()));
                }
            }
        }
        // Under way it would be asked from where it then stands, which nobody knows yet.
        let moving = !self.drive_stands(id);
        let enough = asked.there.len() >= Where::NAMED || now >= by;
        let next = (asked.asks.front()).filter(|_| !moving && !self.road.off);
        if let Some(place) = next.filter(|_| !enough).cloned() {
            let mut ground = self.ground_for(town, id, &driven.make, from)?;
            ground.about = self.standing_about(live, c, id, town, now);
            let roads = || roads_on(&town.tree, town.ground).into();
            ground.roads = asked.roads.get_or_insert_with(roads).clone();
            asked.says = by.min(now.saturating_add(Where::SHARE));
            let mut seek = Search::new(ground, driven.make.clone(), from, place.to);
            if place.near > 0 {
                let parked = self.parked_about(live, slots, town, (id, place.to), now);
                seek = seek.near(place.near, parked);
            }
            self.road.ask(id, Some(a.id), (from, place.to), seek);
            self.road.wheres.insert(a.id, asked);
            self.waiting.insert(a.id, a.clone());
            return Ok(());
        }
        if self.road.off && !moving && asked.there.is_empty() {
            return Err(refusal("way-search-off", "no way can be searched for now"));
        }
        let none = if moving {
            "it is on its way now; next: name a place, or ask again once it stands"
        } else if asked.unsure || next.is_some() {
            "no way to any of the nearest places about was found in time; there may be one all the same; next: name a place, as find names it"
        } else if nowhere {
            "no place to drive to was found about; next: name a thing, as find names it"
        } else {
            "no way was found to any of the nearest places about; next: name a place, as find names it"
        };
        let (form, key) = &asked.said;
        let told = crate::acts::told_where(id, (form, key), &asked.there, none);
        self.road.where_next = told.next.map(|next| (a.id, next));
        Err(told.refusal)
    }

    /// The ways asked for since the last call, to be searched off the clock.
    pub fn drives_asked(&mut self) -> Vec<DriveAsk> {
        std::mem::take(&mut self.road.asked)
    }

    /// A way come back: the steer waiting for it, to be run again; none for one the world asked for, taken at its next
    /// tick, or one nobody waits for.
    pub fn drive_back(&mut self, ask: DriveAsk, found: Found) -> Option<Act> {
        let Some(intent) = ask.intent else {
            self.road.back.push((ask.thing, ask.from, ask.to, found));
            return None;
        };
        self.road.searched.remove(&intent);
        let act = self.waiting.remove(&intent)?;
        self.road.found.insert(intent, (ask.from, found));
        Some(act)
    }

    /// Nobody searches ways any more: whatever waits for one of the world's is put down.
    pub fn drives_off(&mut self) {
        self.road.off = true;
        self.road.asked.clear();
        for d in self.road.on.values_mut() {
            if matches!(d.looks, Looks::Out(None)) {
                d.looks = Looks::No;
                d.gives_up();
            }
        }
    }

    /// After a start at `now`: every thing the log left on its way goes on from there, and one that looked for a way
    /// round asks for it again at once.
    pub fn drives_restored(
        &mut self,
        live: &Tree,
        c: &Controller,
        slots: &mut Slots,
        town: &Town,
        now: Micros,
    ) {
        let mut stack = vec![live.root()];
        while let Some(h) = stack.pop() {
            stack.extend(live.children(h).unwrap_or(&[]).iter().copied());
            let Some(n) = live.node(h) else { continue };
            if order_of(n.fields()).is_some() {
                self.drive_restored(live, slots, town, n.id());
            }
            // Whoever was kept standing is so still, or says at the next tick that it is not.
            if let Some(Value::Map(m)) = n.fields().get(&F_LETS_BY)
                && !m.is_empty()
            {
                let when = |k: u64| m.get(&k).and_then(as_int);
                let by = m.get(&1).and_then(|v| read_id(v).ok()).unwrap_or(n.id());
                let hold = Hold {
                    by,
                    since: when(2).unwrap_or(now),
                    until: when(3),
                    said: Some((by, when(3))),
                };
                self.road.holds.insert(n.id(), hold);
            }
        }
        for id in self.road.on.keys().copied().collect::<Vec<_>>() {
            if let Some(mut d) = self.road.on.remove(&id) {
                self.drive_looks(live, c, slots, town, (id, &mut d), now);
                self.road.on.insert(id, d);
            }
        }
    }

    fn drive_restored(&mut self, live: &Tree, slots: &mut Slots, town: &Town, id: Id) {
        let read = || -> R<Drive> {
            let gone = || refusal("not-a-carrier", show(id));
            let n = live
                .handle(id)
                .and_then(|h| live.node(h))
                .ok_or_else(gone)?;
            let order = order_of(n.fields()).ok_or_else(gone)?;
            let course = n.fields().get(&F_COURSE).and_then(Course::read);
            let course = course.ok_or_else(gone)?;
            let driven = self.driven(live, id, town.ground)?;
            let table = course.load()?;
            let from = way::pose_of(&table, driven.at.yaw, 0);
            Ok(Drive {
                ground: self.ground_for(town, id, &driven.make, from)?,
                going: Moving {
                    make: driven.make,
                    table,
                    placed: driven.at.yaw,
                },
                course,
                order,
                judged: (town.versions.of(town.ground), 0),
                looks: match order.does {
                    Does::Waits { round: true, .. } => Looks::Ask((order.to, order.near), None),
                    _ => Looks::No,
                },
                unwritten: false,
                ends: false,
            })
        };
        match read() {
            Ok(d) => {
                let _ = slots.drives(id, &d.course);
                self.road.on.insert(id, d);
            }
            Err(r) => eprintln!("worldd: {} does not go on its way: {r}", show(id)),
        }
    }
}

impl Road {
    /// What thing `id` does was not written, for `why`: that is counted, and said the first time in a row, which this then
    /// was.
    fn not_written(&mut self, id: Id, why: &Refusal) -> bool {
        UNWRITTEN.fetch_add(1, Ordering::Relaxed);
        let new = self.refused.insert(id);
        let tries = self.tries.entry(id).or_default();
        *tries += u32::from(new);
        let first = new && *tries == 1;
        if first {
            eprintln!(
                "worldd: what {} does was not written and is tried again: {why}",
                show(id)
            );
        }
        first
    }

    /// The steer `intent` waits no longer: nor does the way come back for it.
    pub(super) fn late(&mut self, intent: Id) {
        self.found.remove(&intent);
        self.wheres.remove(&intent);
        self.again.remove(&intent);
        self.over.remove(&intent);
        if let Some((_, ends)) = self.searched.remove(&intent) {
            ends.over.store(true, Ordering::Relaxed);
        }
    }

    /// A way for thing `id` is to be searched, for the steer `intent` or for the world itself.
    fn ask(&mut self, thing: Id, intent: Option<Id>, (from, to): (Pose, Xz), mut seek: Search) {
        let ends = Arc::<Ends>::default();
        if let Some(intent) = intent {
            self.searched.insert(intent, (thing, ends.clone()));
            seek = seek.asks_room();
        }
        self.asked.push(DriveAsk {
            thing,
            intent,
            from,
            to,
            seek: Some(seek),
            ends,
            #[cfg(debug_assertions)]
            turns: 0,
        });
    }

    /// Every steer that still waits for thing `id`'s way, asked where it stands or under way, is overtaken by `later`, a
    /// stop or another steer: it never sets the thing off, and its search ends, so it is answered at once.
    fn overtaken(&mut self, id: Id, later: Id) {
        if let Some(d) = self.on.get_mut(&id) {
            match d.looks {
                Looks::Ask((to, _), Some(intent)) if intent != later => {
                    d.looks = Looks::No;
                    let from = way::pose_of(&d.going.table, d.going.placed, 0);
                    let seek = Search::new(d.ground.clone(), d.going.make.clone(), from, to);
                    self.ask(id, Some(intent), (from, to), seek);
                }
                Looks::Out(Some(intent)) | Looks::On(intent) if intent != later => {
                    d.looks = Looks::No;
                }
                _ => {}
            }
        }
        for (&intent, (thing, ends)) in &self.searched {
            if *thing == id && intent != later {
                ends.over.store(true, Ordering::Relaxed);
                self.over.insert(intent);
            }
        }
    }
}

/// The ground booked at one step of the bodies, as the bodies' step asks for it ([`super::CarryJoint`]).
#[derive(Default)]
pub(super) struct Booked {
    /// The open ground they all lie on.
    ground: Option<Id>,
    /// Each with how much farther than from it alone walkers keep off it, µm.
    by: Vec<(Id, Swept, i64)>,
    /// #12047: what else those who have stepped back keep off, each by the body: the ground the thing they let by goes over
    /// next.
    next: BTreeMap<Id, Vec<(Id, Swept, i64)>>,
}

/// The thing in `by` whose ground something `room` across from its middle would come nearer to by going from `from` to
/// `to`: none where it stays clear of it all, or goes away from it.
fn nears(by: &[(Id, Swept, i64)], [from, to]: [Xz; 2], room: i64) -> Option<Id> {
    by.iter().find_map(|(id, s, more)| {
        let off = s.nearer(to, room + more)?;
        let was = s.nearer(from, i64::MAX / 4)?;
        (off < was).then_some(*id)
    })
}

fn apart(a: Xz, b: Xz) -> i64 {
    let d = [0, 1].map(|k| i128::from(a[k]) - i128::from(b[k]));
    (d[0] * d[0] + d[1] * d[1]).isqrt() as i64
}

/// How much farther than walkers keep from booked ground one who steps back from it goes, µm.
const CLEARLY: i64 = 50_000;

/// The nearest point to `q` that is `clear`, on a straight way over ground one may stand on (`open`), in one of sixteen
/// directions; none within [`BACK_MOST`].
fn back_to(q: Xz, clear: impl Fn(Xz) -> bool, open: impl Fn(Xz) -> bool) -> Option<Xz> {
    /// How far one steps back at most, and how much farther each point asked about is, µm.
    const BACK_MOST: i64 = 4_000_000;
    const BY: i64 = 50_000;
    /// The first quarter of the sixteen directions, parts per thousand along and across.
    const QUARTER: [Xz; 4] = [[1_000, 0], [924, 383], [707, 707], [383, 924]];
    let mut ways: Vec<Xz> = (QUARTER.iter())
        .flat_map(|&[a, b]| [[a, b], [-b, a], [-a, -b], [b, -a]])
        .collect();
    for k in 1..=BACK_MOST / BY {
        let on = |d: &Xz| [0, 1].map(|i| q[i] + d[i] * k * (BY / 1_000));
        ways.retain(|d| open(on(d)));
        if let Some(to) = ways.iter().map(on).find(|&p| clear(p)) {
            return Some(to);
        }
    }
    None
}

impl Booked {
    pub(super) fn any(&self) -> bool {
        !self.by.is_empty()
    }

    /// The thing whose booked ground a body's step on the open ground would bring it nearer to: it stands instead.
    pub(super) fn stops(
        &self,
        c: &Controller,
        [before, after]: &[sim::mover::Body; 2],
    ) -> Option<Id> {
        let [from, to] = [before, after].map(sim::index::place_of);
        let on = |p: Id| self.ground == Some(p);
        if !on(from.0) || !on(to.0) {
            return None;
        }
        let room = radius(c, after.id) + KEEPS;
        let steps = [from.1, to.1];
        nears(&self.by, steps, room).or_else(|| nears(self.next.get(&after.id)?, steps, room))
    }

    /// The same of a crew on `ground`: of each of its bodies, by its `steps`, and of its load, `reach` about the middle
    /// between the first two.
    pub(super) fn stops_crew(
        &self,
        c: &Controller,
        steps: &[[sim::mover::Body; 2]],
        reach: i64,
    ) -> Option<Id> {
        if let Some(id) = steps.iter().find_map(|s| self.stops(c, s)) {
            return Some(id);
        }
        let [a, b, ..] = steps else { return None };
        let on = |b: &sim::mover::Body| self.ground == Some(sim::index::place_of(b).0);
        if !a.iter().chain(b).all(on) {
            return None;
        }
        let middle = |k: usize| {
            let (p, q) = (sim::index::place_of(&a[k]).1, sim::index::place_of(&b[k]).1);
            [0, 1].map(|i| p[i] + (q[i] - p[i]) / 2)
        };
        nears(&self.by, [middle(0), middle(1)], reach + KEEPS)
    }
}

/// How far a load reaches from its middle whichever way it is turned, µm.
pub(super) fn reach_of(load: &sim::activity::carry::Load) -> i64 {
    let sq = |n: i64| i128::from(n) * i128::from(n);
    let h = load.half;
    (sq(h.x) + sq(h.y) + sq(h.z)).isqrt() as i64
}

#[cfg(test)]
mod tests;
