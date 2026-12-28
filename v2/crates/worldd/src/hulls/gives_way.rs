//! A boat under way keeps off the others (#11552): it goes round one that lies in its way, and waits for one that comes
//! across it. It is a boat by where it is, never by its kind: a thing on a course that keeps to one height, its home on
//! water that floats it. A balloon's course rises, so none of this asks anything of it.
//!
//! - **One look a second** ([`LOOKS`]) at everything afloat, and only where something of it is under way. Each takes up
//!   the water it needs to come to a stand ([`NEEDS`]), all of its width and length, one after the other: those that go
//!   first, by their ids, then those that wait, the longest first. What another has taken up, none goes into.
//! - **Round** what lies there ([`punts::round`]), or among several that lie close to each other ([`punts::among`]), seen as
//!   far ahead as [`SEES`], so it turns out before it comes to a stand. What lies there is a boat at its home, one that holds or waits, and nothing that goes.
//! - **With their oars out** they keep off each other, where they have the room; where there is room for their hulls alone
//!   ([`Hull::out`]), one goes on by another that lies there, and lies there while another goes by.
//! - **Waiting** is the clock of its course at a stand ([`Course::clocked`]): one entry to brake, one to go on once its
//!   way is free. So its riders stay with it, every reader has it where it stands, and a restart goes on from there.
//! - **Of two that meet**, one brakes, lies there, and the other goes round it. Where there is no room to pass and they wait
//!   for each other, one on its way out goes home the way it came after [`WAITS`], and the other goes on behind it. Where
//!   both are on their way home, the one with less far to go back does so after twice that, however far it is: to where it
//!   last stood, or, where the other comes by there, along the other's way to the first place beside it. It lets the other
//!   by there, and goes on home. Where neither has such a place, whoever sits in either is told so, and both look again:
//!   only a rider can turn one of them then. Where something lies there for good, one
//!   that somebody steered waits as long as it would hold where its steer ends ([`HOLD`]), and goes home then. One whose way
//!   home itself is shut waits there, looking again: it never goes through what is in its way.
//! - **Whoever sits in it is told** (#11671), once each: what it waits for as it stands there, and what it does as it goes
//!   on ([`WAITING`]).
//! - **On a round** it is brought back to its lane, and home, by a course run once, as a steered one is
//!   ([`replica::schedule::F_STEER`], steered by itself), and takes up its round again there
//!   ([`crate::carrier::settle`]).

use std::collections::{BTreeMap, BTreeSet};

use replica::effects::{Actor, Cause, Effect, Event, Rest};
use replica::encode::{Name, Value};
use replica::ids::Id;
use replica::pose::Vec3;
use replica::schedule::course::{Course, FULL_RATE, Table, place_at};
use replica::schedule::{F_COURSE, F_STEER};
use replica::time::Micros;
use replica::tree::Tree;
use replica::world_model::show;
use sim::courses::punts::{self, Hull, Steer, There, first_box, takes_up};
use sim::ground::scene::Solid;
use sim::ground::{Terrain, Water};
use sim::slots::Slots;

use super::About;
use crate::carrier::{HOLD, entry, set};
use crate::closed::Closed;
use crate::courses::Waters;

/// What a way is looked for on: the waters of a ground, its land, and that with what stands on it.
type Ground<'a> = (&'a [Water], Option<&'a Terrain>, Option<&'a Terrain>);

/// How often everything afloat is looked at, µs.
pub const LOOKS: Micros = 1_000_000;
/// How long one that brakes takes to come to a stand, and one that goes on to be at its pace.
const BRAKES: Micros = 2_000_000;
/// What a boat takes up of its way, µs of it: until the look after the next, and to a stand from there.
pub const NEEDS: Micros = 2 * LOOKS + BRAKES;
/// How far ahead it sees what lies there, µs of its way.
const SEES: Micros = 12_000_000;
/// How long it waits on its way out for one that waits too, or on its own round, before it goes home instead.
pub const WAITS: Micros = 20_000_000;
/// How long after a look for a way round found none it looks for one again; [`SEEKS`] once it has no place either to let
/// another by.
const AGAIN: Micros = 5_000_000;
/// To how many of the points it still comes through it looks for a way: a round turns every few metres.
const POINTS: usize = 8;
/// At how many points along the way of the other a place beside it is looked for, a metre apart or more.
const PLACES: i64 = 240;
/// How long a place found, or none, counts for one that waits on, before it looks again.
const SEEKS: Micros = 20_000_000;
/// What is nearer than this is no way of its own, µm.
const SHORT: i64 = 500_000;

/// The world's word on a boat that waits on its way, for whoever sits in it (#11671), on the boat: `{1: the boat}`, and as
/// it stands there 2 what it waits for, none where not everybody may be told of it; 3 how far ahead that is, mm, where it
/// is straight ahead; 4: 1 when that is under way itself, and passes; 5 when it goes home at the latest, world µs, where
/// it does; 7: 1, in a word of its own, once neither of two that wait for each other has a place to let the other by. As it
/// waits no more, 6: 1 it goes on, 2 it goes round what lies there, 3 it goes home, 4 it goes back to let the other by.
pub const WAITING: &str = "souls:way-waiting";

/// What is known of the things on a course from one look to the next. All of it is read again after a start.
#[derive(Default)]
pub struct Afloat {
    looked: Option<Micros>,
    /// Those steered, and when, until each has been looked at on its new course.
    asked: BTreeMap<Id, Micros>,
    /// Whether each floats, by where its home is; for the ground of this version.
    floats: (u64, BTreeMap<Id, (Vec3, bool)>),
    /// When each last found no way round.
    none: BTreeMap<Id, Micros>,
    /// Those that wait, and whose riders were told; and whether also that neither can let the other by.
    told: BTreeMap<Id, bool>,
    /// Where those that wait for each other on their way home could let the other by.
    places: BTreeMap<Id, Place>,
    /// Those that took a way past others that wait ([`Boat::past`]), until they go on or go another way; and, not taken,
    /// those that could not begin it where they lie, until they have looked for one by all of them again.
    past: BTreeMap<Id, bool>,
}

/// Where one lets the other it waits for by, as it was looked for `since` then: how far that is for it, µm, and its way
/// there and on from there ([`Look::lets_by`]); `None` where there is no such place.
struct Place {
    since: Micros,
    other: Id,
    way: Option<(i64, Vec<(Vec3, Micros)>)>,
}

impl Afloat {
    /// Somebody steers `boat` at `now`: everything is looked at as soon as its new course is in the world, a tick or two
    /// later, not only in the next second.
    pub fn look_soon(&mut self, boat: Id, now: Micros) {
        self.asked.insert(boat, now);
    }
}

/// Whether a thing on `course` with its `home` there floats on `waters`, and keeps to their height.
pub fn floats((waters, terrain): &Waters, course: &Course, home: Vec3) -> bool {
    course.stations.iter().all(|s| s.at.y == home.y)
        && punts::floats_at(waters, terrain.as_ref(), home.x, home.z) == Some(home.y)
}

/// One boat as it is at a look.
struct Boat {
    id: Id,
    ground: Id,
    /// It goes from stop to stop, by a clock that is not this one's to change: it is in the others' way, and never kept
    /// from its own.
    calls: bool,
    course: Course,
    table: Table,
    steer: Option<Steer>,
    home: Vec3,
    hull: Hull,
    /// How much of its lap has gone, µs of its course's own time.
    phase: Micros,
    at: Vec3,
    /// The box it takes up where it is, and the same with its oars out.
    lies: Option<[Solid; 2]>,
}

impl Boat {
    /// Since when it waits, or brakes to wait.
    fn waits(&self) -> Option<Micros> {
        self.table.clock.filter(|c| c.to == 0).map(|c| c.since)
    }

    /// Whether it has come to a stand by `now`, if it brakes.
    fn stands(&self, now: Micros) -> bool {
        let brakes = self.table.clock.filter(|c| c.to == 0);
        brakes.is_none_or(|c| now - c.since >= c.over)
    }

    /// Whether it is under way, or sets off before the look after the next.
    fn goes(&self) -> bool {
        self.waits().is_none() && !self.legs(NEEDS).is_empty()
    }

    /// The straight ways it goes in the next `by` µs of its course's own time.
    fn legs(&self, by: Micros) -> Vec<(Vec3, Vec3)> {
        let legs = &self.table.legs;
        let mut k = legs.partition_point(|l| l.start <= self.phase).max(1) - 1;
        let (mut into, mut left, mut out) = (self.phase - legs[k].start, by, Vec::new());
        while left > 0 {
            let l = &legs[k];
            let goes = (l.dur - into).min(left).max(1);
            if l.stop.is_none() && l.from != l.to {
                let end = match into + goes >= l.dur {
                    true => l.to,
                    false => self.table.pose(l.start + into + goes).0,
                };
                out.push((self.table.pose(l.start + into).0, end));
            }
            (left, into, k) = (left - goes, 0, (k + 1) % legs.len());
        }
        out
    }

    /// The water it takes up in the next `by` µs of its way.
    fn takes(&self, by: Micros) -> impl Iterator<Item = Taken> {
        let legs = self.legs(by).into_iter();
        legs.filter_map(move |(a, b)| {
            let one = |hull| takes_up(a, [b.x, b.z], apart(a, b), hull);
            Some(Taken {
                id: self.id,
                ground: self.ground,
                solid: one(self.hull)?,
                out: one(self.hull.out())?,
                lies: false,
                waits: false,
            })
        })
    }

    /// The first of `taken` it comes to in the next `by` µs of its way: on its ground, its own left out. What lies beside
    /// it where it is, is in its way only as its way brings it nearer ([`first_box`]); what lies beside its berth is not
    /// as it comes home, where it could set off from there past it. With the oars of both `out`, or by their hulls alone.
    fn meets(&self, by: Micros, taken: &[Taken], out: bool) -> Option<usize> {
        self.meets_any(by, taken, out, |_| true)
    }

    /// [`Boat::meets`], of those of `taken` alone that are `of` what is asked for.
    fn meets_any(
        &self,
        by: Micros,
        taken: &[Taken],
        out: bool,
        of: impl Fn(&Taken) -> bool,
    ) -> Option<usize> {
        let hull = if out { self.hull.out() } else { self.hull };
        let front = hull.half[1];
        for (n, (a, b)) in self.legs(by).into_iter().enumerate() {
            let len = apart(a, b);
            // A leg after the first begins somewhere on its way: from so far back there that nothing lies beside it.
            let back = if n == 0 { 0 } else { 2 * front };
            let from = short_of(b, a, len + back);
            let near = |t: &Taken| {
                let solid = [if out { &t.out } else { &t.solid }];
                let (_, near) = first_box(from, [b.x, b.z], hull, &solid)?;
                let berth =
                    b == self.home && first_box(b, [from.x, from.z], hull, &solid).is_none();
                (near < back + len + front && !berth).then_some(near)
            };
            let met = (taken.iter().enumerate())
                .filter(|(_, t)| t.id != self.id && t.ground == self.ground && of(t))
                .filter_map(|(n, t)| Some((near(t)?, !t.lies, n)));
            // Of two as near what lies there, which can be gone round.
            if let Some((_, _, n)) = met.min() {
                return Some(n);
            }
        }
        None
    }

    /// The points it still comes through, each with how long it stands there, to the end of its course: its home, where it
    /// goes round and round.
    fn rest(&self) -> Vec<(Vec3, Micros)> {
        let mut out: Vec<(Vec3, Micros)> = Vec::new();
        let last = self.table.legs.len() - 1;
        for (n, l) in self.table.legs.iter().enumerate() {
            if l.start + l.dur <= self.phase {
                continue;
            }
            match l.stop {
                None => out.push((l.to, 0)),
                // Where a course run once ends it stands for good: no hold of its own.
                Some(_) if n == last => {}
                Some(_) => {
                    let left = l.dur - (self.phase - l.start).max(0);
                    match out.last_mut() {
                        Some(p) if p.0 == l.from => p.1 = left,
                        _ => out.push((l.from, left)),
                    }
                }
            }
        }
        out
    }

    /// The way back home as it came, for one on its way out: as a steered one goes back when its hold is over, and the
    /// other way round on its own round. `None` for one that is on its way home already.
    fn back(&self, now: Micros) -> Option<Vec<(Vec3, Micros)>> {
        let still = |p: Vec3| (p, 0);
        if let Some(s) = &self.steer {
            let homeward = punts::rest_of(&self.course, now, HOLD).is_some();
            let come = punts::come(s, &self.course, now, HOLD);
            return (!homeward).then(|| punts::back(&come).into_iter().map(still).collect());
        }
        let come = self.table.legs.iter().filter(|l| l.start <= self.phase);
        let mut way: Vec<Vec3> = come.filter(|l| l.stop.is_none()).map(|l| l.from).collect();
        way.reverse();
        (way.last() == Some(&self.home)).then(|| way.into_iter().map(still).collect())
    }

    /// Its course from `now` on `way`, which was looked for without those that wait ([`Look::waiting`]), among what is
    /// `taken`. It begins at its pace where it lies, before the next look: so none where it would turn into one that waits,
    /// and where it would come to anybody at once it takes the course up at a stand, moves nowhere, and waits by that one.
    fn past(&self, way: &[(Vec3, Micros)], taken: &[Taken], now: Micros) -> Option<Course> {
        let first = way.iter().map(|(p, _)| *p).find(|p| *p != self.at)?;
        let others = taken.iter();
        let others = others.filter(|t| t.waits && t.id != self.id && t.ground == self.ground);
        let others: Vec<&Solid> = others.map(|t| &t.solid).collect();
        if !punts::clear_at(self.at, [first.x, first.z], self.hull, &others) {
            return None;
        }
        let course = punts::once_through(self.at, way, now, self.course.speed).ok()?;
        let on = Boat {
            table: course.load().ok()?,
            course,
            steer: None,
            phase: 0,
            lies: None,
            ..*self
        };
        match on.meets(NEEDS, taken, false) {
            Some(_) => on.course.clocked(now, 0, 0).ok(),
            None => Some(on.course),
        }
    }

    /// Back as it came to where it last stood, or its course began, for [`WAITS`] or more, to let another by there, and on
    /// from there as it goes now. `None` where that is less than its own length away, and where it would lie in the way that
    /// `clear` looks along: whether one may lie at a point, its front that way.
    fn stands_back(&self, clear: impl Fn(Vec3, [i64; 2]) -> bool) -> Option<Vec<(Vec3, Micros)>> {
        let legs = &self.table.legs;
        let come = legs.partition_point(|l| l.start <= self.phase);
        let come = legs[..come].iter().rev().take_while(|l| l.stop.is_none());
        let mut way: Vec<(Vec3, Micros)> = come.map(|l| (l.from, 0)).collect();
        let again: Vec<_> = way.iter().rev().skip(1).copied().collect();
        let before = way.iter().rev().map(|(p, _)| *p);
        let before = before
            .chain([self.at])
            .find(|p| Some(*p) != way.last().map(|l| l.0));
        let (stood, stays) = way.last_mut()?;
        *stays = WAITS;
        let front = before.map(|p| [stood.x - p.x, stood.z - p.z])?;
        if apart(self.at, *stood) < 2 * self.hull.half[1] || !clear(*stood, front) {
            return None;
        }
        way.extend(again.into_iter().chain(self.rest()));
        Some(way)
    }
}

/// Water somebody has taken up: whose, on which ground and where, by its hull and with its oars out; whether it lies
/// there, going nowhere; and whether that is because it waits.
struct Taken {
    id: Id,
    ground: Id,
    solid: Solid,
    out: Solid,
    lies: bool,
    waits: bool,
}

/// How far `a` and `b` are apart on the water, µm.
fn apart(a: Vec3, b: Vec3) -> i64 {
    let d = [b.x - a.x, b.z - a.z].map(i128::from);
    (d[0] * d[0] + d[1] * d[1]).isqrt() as i64
}

/// How long the way from `from` through `points` is, µm.
fn length(from: Vec3, points: impl Iterator<Item = Vec3>) -> i64 {
    let mut at = from;
    points
        .map(|p| apart(std::mem::replace(&mut at, p), p))
        .sum()
}

/// The point `far` before `end` on the way to it from `from`.
fn short_of(end: Vec3, from: Vec3, far: i64) -> Vec3 {
    let len = i128::from(apart(from, end).max(1));
    let part = |d: i64| (i128::from(d) * i128::from(far) / len) as i64;
    Vec3::new(
        end.x - part(end.x - from.x),
        end.y,
        end.z - part(end.z - from.z),
    )
}

/// Every boat of `live` at `now`; whether one floats is kept in `floats`.
fn afloat(
    live: &Tree,
    about: About<'_>,
    slots: &Slots,
    floats: &mut BTreeMap<Id, (Vec3, bool)>,
    now: Micros,
) -> Vec<Boat> {
    let mut waters: BTreeMap<Id, Option<Waters>> = BTreeMap::new();
    let mut out = Vec::new();
    for (id, calls) in slots.on_a_course() {
        let Some(n) = live.handle(id).and_then(|h| live.node(h)) else {
            continue;
        };
        let fields = n.fields();
        let (Some(course), Some(ground), Some(placed)) = (
            fields.get(&F_COURSE).and_then(Course::read),
            n.parent().filter(|_| n.slot().is_none()),
            n.place(),
        ) else {
            continue;
        };
        let steer = fields.get(&F_STEER).and_then(Steer::read);
        let first = course.stations.first().map_or(placed.position, |s| s.at);
        let home = steer.as_ref().map_or(first, Steer::home);
        let known = floats.get(&id).filter(|(at, _)| *at == home);
        let floating = known.map(|(_, f)| *f).unwrap_or_else(|| {
            let w = waters
                .entry(ground)
                .or_insert_with(|| punts::waters_of(live, ground).ok());
            let f = w.as_ref().is_some_and(|w| self::floats(w, &course, home));
            floats.insert(id, (home, f));
            f
        });
        let (true, Ok(table)) = (floating, course.load()) else {
            continue;
        };
        let Ok((gone, _)) = table.phase(now) else {
            continue;
        };
        let phase = gone % table.period.max(1);
        let entry = crate::edit_places::entry_of(live, about.entries, n.kind().as_str(), fields);
        let hull = super::size(live, entry.as_deref(), id).unwrap_or(Hull::ROUND);
        let (at, _) = place_at(fields, placed.position, now);
        // Which way it lies: as it came there, and at its home as it was placed.
        let came = (table.legs.iter().rev())
            .find(|l| l.stop.is_none() && l.start <= phase && l.from != l.to)
            .filter(|_| at != home)
            .map(|l| [l.to.x - l.from.x, l.to.z - l.from.z]);
        let front = came.or_else(|| {
            let ahead = Vec3::new(0, 0, 1_000_000);
            let ahead = placed.orientation.rotate(ahead).ok()?;
            Some([ahead.x, ahead.z])
        });
        let lies = front.and_then(|d| {
            let one = |hull| takes_up(at, [at.x + d[0], at.z + d[1]], 0, hull);
            Some([one(hull)?, one(hull.out())?])
        });
        out.push(Boat {
            id,
            ground,
            calls,
            course,
            table,
            steer,
            home,
            hull,
            phase,
            at,
            lies,
        });
    }
    out
}

/// What a boat does at a look.
enum Does {
    /// It goes on as it is, or stands as it stands.
    On,
    /// It stands and waits for that one of what is taken up.
    Waits(usize),
    /// It waits for that one, which waits for it, and neither has a place to let the other by.
    Stuck(usize),
    Brakes,
    Goes,
    /// Another way from where it is.
    Way(Turns, Vec<(Vec3, Micros)>),
    /// This course, past others that wait ([`Boat::past`]).
    Past(Course),
}

/// Why it goes another way, by its number in [`WAITING`].
#[derive(Clone, Copy)]
enum Turns {
    Round = 2,
    Home = 3,
    MakesWay = 4,
}

/// One look at everything afloat, at `now`.
struct Look<'a> {
    live: &'a Tree,
    about: About<'a>,
    now: Micros,
    boats: &'a [Boat],
    /// What each has taken up of the water so far.
    taken: Vec<Taken>,
    /// When each last found no way round.
    none: &'a mut BTreeMap<Id, Micros>,
    /// Where each could let another by.
    places: &'a mut BTreeMap<Id, Place>,
    /// The waters of each ground a way round was looked for on.
    waters: BTreeMap<Id, Option<Waters>>,
    /// Whose way was looked for among many this time, or a place for it to let another by, and whether the one looked for
    /// now has to come later for it.
    sought: Option<Id>,
    later: bool,
    /// Whether the way looked for now leaves out those that wait themselves ([`Look::waiting`]).
    past: bool,
    /// Those that took such a way already, or could not ([`Afloat::past`]).
    once: &'a mut BTreeMap<Id, bool>,
}

/// One look at everything afloat at `now`: the entries of those that brake, go on, go round or go back, their courses
/// handed to the slots; one that leaves its round for it is one of the `steered` from then on. Nothing between two looks.
pub fn look(
    live: &Tree,
    about: About<'_>,
    slots: &mut Slots,
    (known, steered): (&mut Afloat, &mut BTreeSet<Id>),
    now: Micros,
) -> Vec<Effect> {
    let turn = |t: Micros| t.div_euclid(LOOKS);
    let since = |id: &Id| {
        let n = live.node(live.handle(*id)?)?;
        Some(n.fields().get(&F_COURSE).and_then(Course::read)?.t0)
    };
    let waiting = known.asked.len();
    (known.asked).retain(|id, asked| since(id) < Some(*asked) && now - *asked < LOOKS);
    let asked = known.asked.len() < waiting;
    if known.looked.is_some_and(|l| turn(l) == turn(now)) && !asked {
        return Vec::new();
    }
    known.looked = Some(now);
    let version = about.town.versions.of(about.town.ground);
    if known.floats.0 != version {
        known.floats = (version, BTreeMap::new());
    }
    let mut boats = afloat(live, about, slots, &mut known.floats.1, now);
    if !boats.iter().any(|b| b.goes() || b.waits().is_some()) {
        known.none.clear();
        known.told.clear();
        known.places.clear();
        known.past.clear();
        return Vec::new();
    }
    boats.sort_by_key(|b| (b.waits(), b.id));
    known.none.retain(|id, _| boats.iter().any(|b| b.id == *id));
    let waits = |id: &Id| boats.iter().any(|b| b.id == *id && b.waits().is_some());
    known.told.retain(|id, _| waits(id));
    known.places.retain(|id, _| waits(id));
    let under_way = |id: &Id| boats.iter().any(|b| b.id == *id && b.goes());
    known.past.retain(|id, _| waits(id) || under_way(id));
    // Where each of them is, whatever it does.
    let is = |b: &Boat| {
        let [solid, out] = b.lies.clone()?;
        Some(Taken {
            id: b.id,
            ground: b.ground,
            solid,
            out,
            lies: !b.goes() && b.stands(now),
            waits: b.waits().is_some(),
        })
    };
    let mut look = Look {
        live,
        about,
        now,
        boats: &boats,
        taken: boats.iter().filter_map(is).collect(),
        none: &mut known.none,
        places: &mut known.places,
        waters: BTreeMap::new(),
        sought: None,
        later: false,
        past: false,
        once: &mut known.past,
    };
    let mut out = Vec::new();
    for b in &boats {
        let does = match b.waits() {
            _ if b.calls => Does::On,
            None if b.goes() => look.under_way(b),
            Some(_) if b.stands(now) => look.waiting(b),
            _ => continue,
        };
        // One that takes up its way at a stand waits on, by another one than before: its riders are told at the next look.
        let stands = matches!(&does, Does::Past(course) if course.going.clock.is_some());
        let off = matches!(does, Does::Way(..) | Does::Past(_));
        match does {
            Does::Goes | Does::Way(..) => {
                look.once.remove(&b.id);
            }
            Does::Past(_) => {
                look.once.insert(b.id, true);
            }
            _ => {}
        }
        let word = match &does {
            Does::Waits(n) if !known.told.contains_key(&b.id) => {
                known.told.insert(b.id, false);
                look.waits_word(b, *n)
            }
            Does::Stuck(n) if known.told.insert(b.id, true) != Some(true) => {
                look.waits_word(b, *n).map(|mut word| {
                    word.fields.insert(7, Value::Uint(1));
                    word
                })
            }
            Does::Goes if known.told.remove(&b.id).is_some() => Some(over(b.id, 1)),
            Does::Way(why, _) if known.told.remove(&b.id).is_some() => {
                Some(over(b.id, *why as u64))
            }
            Does::Past(_) if known.told.remove(&b.id).is_some() && !stands => {
                Some(over(b.id, Turns::Round as u64))
            }
            _ => None,
        };
        // One that sets off lies there no longer, for those that look after it.
        if off && !stands || matches!(does, Does::Goes) {
            let own = look.taken.iter_mut().filter(|t| t.id == b.id);
            own.for_each(|t| (t.lies, t.waits) = (false, false));
        }
        let (takes, course) = match does {
            Does::On if b.waits().is_some() => (0, None),
            Does::Waits(_) | Does::Stuck(_) => (0, None),
            Does::On => (NEEDS, None),
            // One that has just been sent off has hardly any way on yet.
            Does::Brakes => (BRAKES, b.course.clocked(now, 0, BRAKES.min(b.phase)).ok()),
            Does::Goes => (NEEDS, b.course.clocked(now, FULL_RATE, BRAKES).ok()),
            Does::Way(_, way) => {
                let course = punts::once_through(b.at, &way, now, b.course.speed);
                (0, course.ok())
            }
            Does::Past(course) => (0, Some(course)),
        };
        look.taken.extend(b.takes(takes));
        let Some(course) = course else {
            if let Some(word) = word {
                let e = entry(live, b.id, Vec::new(), now, Cause::World, Actor::World);
                out.extend(e.map(|e| said(e, word)).ok());
            }
            continue;
        };
        let mut changes = vec![set(b.id, F_COURSE, course.to_value())];
        if off && b.steer.is_none() {
            let itself = Steer {
                by: b.id,
                own: punts::left_at(&b.course, now),
                left: now,
                wake: vec![b.at],
            };
            changes.push(set(b.id, F_STEER, itself.to_value()));
        }
        let written = entry(live, b.id, changes, now, Cause::World, Actor::World)
            .and_then(|e| slots.moving(b.id, &course, b.home).map(|()| e));
        match (written, course.load()) {
            (Ok(e), Ok(table)) => {
                out.push(match word {
                    Some(word) => said(e, word),
                    None => e,
                });
                if off {
                    steered.insert(b.id);
                }
                if off && !stands {
                    // What it takes up of its new way, for those that look after it.
                    let on = Boat {
                        course,
                        table,
                        steer: None,
                        phase: 0,
                        lies: None,
                        ..*b
                    };
                    look.taken.extend(on.takes(NEEDS));
                }
            }
            (Err(r), _) | (_, Err(r)) => {
                eprintln!("worldd: {} keeps its course: {r}", show(b.id));
            }
        }
    }
    out
}

/// `e` with `word` for whoever sits in the boat.
fn said(e: Effect, word: Event) -> Effect {
    Effect {
        events: Some(vec![word]),
        ..e
    }
}

/// The word that `boat` waits no more, and does `what`.
fn over(boat: Id, what: u64) -> Event {
    word(BTreeMap::from([
        (1, boat.to_value()),
        (6, Value::Uint(what)),
    ]))
}

fn word(fields: BTreeMap<u64, Value>) -> Event {
    Event {
        name: Name::new(WAITING).unwrap_or_else(|| unreachable!("a name")),
        fields,
        changes: Vec::new(),
        rest: Rest::new(),
    }
}

impl Look<'_> {
    /// The word that `b` stands and waits for what took up `n`.
    fn waits_word(&self, b: &Boat, n: usize) -> Option<Event> {
        let taken = &self.taken[n];
        let mut fields = BTreeMap::from([(1, b.id.to_value())]);
        let closed = Closed::of(self.about.entries.obj().unwrap_or(&[]));
        if closed.tells_of(self.live, taken.id, None) {
            fields.insert(2, taken.id.to_value());
        }
        let ahead = b.legs(2 * NEEDS).into_iter().next().and_then(|(from, to)| {
            let (_, near) = first_box(from, [to.x, to.z], b.hull.out(), &[&taken.out])?;
            u64::try_from((near - b.hull.half[1]) / 1_000).ok()
        });
        fields.extend(ahead.map(|mm| (3, Value::Uint(mm))));
        fields.extend((!taken.lies).then_some((4, Value::Uint(1))));
        if taken.lies && b.back(self.now).is_some() {
            let home = b.waits()? + self.most(b, n);
            fields.insert(5, Value::Uint(u64::try_from(home).ok()?));
        }
        Some(word(fields))
    }

    /// How long `b` waits at most on its way out for what took up `n` and lies there, before it goes home.
    fn most(&self, b: &Boat, n: usize) -> Micros {
        match self.taken[n].waits || b.steer.is_none() {
            true => WAITS,
            false => HOLD,
        }
    }

    /// What one under way does: goes on, round what lies there, or brakes. By what lies there it goes on as it goes, its
    /// hull clear, where there is no room for the oars of both.
    fn under_way(&mut self, b: &Boat) -> Does {
        let near = b.meets(NEEDS, &self.taken, true);
        let lies = |n: &usize| self.taken[*n].lies;
        let seen = near.or_else(|| b.meets(SEES, &self.taken, true).filter(lies));
        let Some(n) = seen else {
            self.none.remove(&b.id);
            return Does::On;
        };
        if self.taken[n].lies {
            if let Some(way) = self.round(b) {
                return Does::Way(Turns::Round, way);
            }
            if b.meets(NEEDS, &self.taken, false).is_none() {
                return Does::On;
            }
        }
        match near {
            Some(_) => Does::Brakes,
            None => Does::On,
        }
    }

    /// What one that stands and waits does: goes on once twice what it needs of its way is free, so that it does not
    /// brake again and again behind a slower one; round what lies there, or by it, its hull clear; home, when it has waited
    /// long enough on its way out; or waits on. On its way home behind what lies there for good, whose way round is shut only
    /// by one that waits too, as by one that waits for it, it comes up to that one after twice [`WAITS`]: there one of the two
    /// makes way. So too where that one is the nearer of the two: else it would make way again and again for one that can't
    /// come by.
    fn waiting(&mut self, b: &Boat) -> Does {
        let Some(n) = b.meets(2 * NEEDS, &self.taken, true) else {
            self.none.remove(&b.id);
            return Does::Goes;
        };
        if !self.taken[n].lies {
            return Does::Waits(n);
        }
        let waited = b.waits().map_or(0, |since| self.now - since);
        let homeward = waited >= 2 * WAITS && b.back(self.now).is_none();
        // In place of the look for a way by all of them, which found none until now: one look costs as much as before.
        // Once, until it has come on otherwise: never from one side of what lies there to the other and back.
        let once = self.once.get(&b.id).copied();
        let for_good = |t: &Taken| t.lies && !t.waits;
        self.past = homeward
            && once.is_none()
            && (b.meets_any(2 * NEEDS, &self.taken, true, for_good)).is_some();
        let round = self.round(b);
        match (std::mem::take(&mut self.past), round) {
            (false, Some(way)) => return Does::Way(Turns::Round, way),
            (true, Some(way)) => match b.past(&way, &self.taken, self.now) {
                Some(course) => return Does::Past(course),
                None => {
                    self.none.insert(b.id, self.now);
                    self.once.insert(b.id, false);
                }
            },
            // Looked for now, by all of them, and none found.
            (false, None) if once == Some(false) && self.none.get(&b.id) == Some(&self.now) => {
                self.once.remove(&b.id);
            }
            (_, None) => {}
        }
        let Some(n) = b.meets(2 * NEEDS, &self.taken, false) else {
            return Does::Goes;
        };
        if !self.taken[n].lies {
            return Does::Waits(n);
        }
        let (why, way) = match b.back(self.now) {
            Some(back) => (Turns::Home, (waited >= self.most(b, n)).then_some(back)),
            None if homeward && self.waits_for(n, b) => return self.makes_way(b, n),
            None => (Turns::Home, None),
        };
        way.map_or(Does::Waits(n), |way| Does::Way(why, way))
    }

    /// What `b` does where the one that took up `n` waits for it too, and both are on their way home: the one of them with
    /// less far to go to a place where it lets the other by goes there. Each looks for its own ([`Look::lets_by`]), again
    /// after [`SEEKS`], and one boat a look: that takes long, as a way among many does.
    fn makes_way(&mut self, b: &Boat, n: usize) -> Does {
        let boats = self.boats;
        let Some(other) = boats.iter().find(|o| o.id == self.taken[n].id) else {
            return Does::Waits(n);
        };
        // Only what was looked for since both stand as they do.
        let (now, stood) = (self.now, b.waits().max(other.waits()));
        let counts = |p: &&Place, to: Id| {
            p.other == to && now - p.since < SEEKS && stood.is_some_and(|stood| p.since >= stood)
        };
        if !self.places.get(&b.id).is_some_and(|p| counts(&p, other.id)) {
            if self.sought.is_some() {
                return Does::Waits(n);
            }
            self.sought = Some(b.id);
            let place = Place {
                since: now,
                other: other.id,
                way: self.lets_by(b, other),
            };
            self.places.insert(b.id, place);
        }
        let own = self.places.get(&b.id).map(|p| &p.way);
        let its = self.places.get(&other.id).filter(|p| counts(p, b.id));
        match (own, its.map(|p| &p.way)) {
            (Some(Some((far, way))), Some(its)) => {
                let first = |(its, _): &(i64, Vec<_>)| (*far, b.id) < (*its, other.id);
                match its.as_ref().is_none_or(first) {
                    true => Does::Way(Turns::MakesWay, way.clone()),
                    false => Does::Waits(n),
                }
            }
            (Some(None), Some(None)) => Does::Stuck(n),
            _ => Does::Waits(n),
        }
    }

    /// How far `b` has to go to where it lets `other` by, µm, and its way there and on from there: to where it last stood
    /// ([`Boat::stands_back`]), or, where that is nearer and the other comes by there on its way, to the first place beside
    /// that way that is open to `b` there and back, along the other's own way, which leads on behind it. `None` where there
    /// is neither. Whether its own way back is still open is not asked: it brakes there as on any way.
    fn lets_by(&mut self, b: &Boat, other: &Boat) -> Option<(i64, Vec<(Vec3, Micros)>)> {
        let path: Vec<Vec3> = [other.at]
            .into_iter()
            .chain(other.rest().into_iter().map(|(p, _)| p))
            .take(POINTS)
            .collect();
        let legs = || path.windows(2).filter(|l| l[0] != l[1]);
        // Whether the other goes all its way by `b` as it lies at `p`, its front toward `d` from there: by the rule that it
        // is held by then.
        let left = (other.table.period - other.phase).max(1);
        let clear = |p: Vec3, d: [i64; 2]| {
            let one = |hull| takes_up(p, [p.x + d[0], p.z + d[1]], 0, hull);
            let lies = one(b.hull).zip(one(b.hull.out()));
            lies.is_some_and(|(solid, out)| {
                let lies = Taken {
                    id: b.id,
                    ground: b.ground,
                    solid,
                    out,
                    lies: true,
                    waits: false,
                };
                other.meets(left, &[lies], false).is_none()
            })
        };
        // It stands there until the other has come by, which sets off behind it, and may be slower; never as long as it
        // would hold where somebody steered it ([`punts::rest_of`]).
        let takes = |far: i64, boat: &Boat| {
            let us = i128::from(far) * 1_000_000 / i128::from(boat.course.speed.max(1));
            i64::try_from(us).unwrap_or(HOLD)
        };
        let stays = |far: i64| {
            let behind = far + apart(b.at, other.at);
            (WAITS + takes(behind, other) - takes(far, b)).clamp(WAITS, HOLD - LOOKS)
        };
        let back = b.stands_back(clear).and_then(|mut way| {
            let stood = way.iter().position(|(_, stays)| *stays > 0)?;
            let far = length(b.at, way[..=stood].iter().map(|(p, _)| *p));
            way[stood].1 = stays(far);
            Some((far, way))
        });
        let most = back.as_ref().map_or(i64::MAX, |(far, _)| *far);
        let off = b.hull.half[1] + other.hull.out().half[0] + punts::SPARE;
        let bow = other.hull.half[1] + punts::SPARE;
        let more = off + 2 * b.hull.half[1] + bow;
        let mut bb = [b.at.x - more, b.at.z - more, b.at.x + more, b.at.z + more];
        for p in &path {
            bb = [
                bb[0].min(p.x - more),
                bb[1].min(p.z - more),
                bb[2].max(p.x + more),
                bb[3].max(p.z + more),
            ];
        }
        let step = (length(other.at, path.iter().copied()) / PLACES).max(1_000_000);
        // Whether any of `boxes` is nearer than `side` to a leg of the other's way, or than `ends` before or behind it.
        let along = |l: &[Vec3], (side, ends): (i64, i64), boxes: &[&Solid]| {
            let middle = Vec3::new((l[0].x + l[1].x) / 2, l[0].y, (l[0].z + l[1].z) / 2);
            let strip = Hull {
                half: [side, apart(l[0], l[1]) / 2 + ends],
                wide: side,
            };
            !punts::clear_at(middle, [l[1].x, l[1].z], strip, boxes)
        };
        let lies = b.lies.as_ref().map(|[solid, _]| solid)?;
        let beside = self.with(b, b.hull, bb, |ground, there| {
            // All of it happens along that way: of a town beside it, only what stands there.
            let near = |all: &[&Solid]| -> Vec<Solid> {
                let near = all
                    .iter()
                    .filter(|s| legs().any(|l| along(l, (more, more), &[**s])));
                near.map(|s| (*s).clone()).collect()
            };
            let (boxes, boats) = (near(there.boxes), near(there.boats));
            let (boxes, boats) = (Vec::from_iter(&boxes), Vec::from_iter(&boats));
            let there = There {
                boxes: &boxes,
                out: &boxes,
                boats: &boats,
                berth: there.berth,
            };
            let open = |from: Vec3, to: Vec3| there.open(ground, (from, to), b.hull, false);
            // From where `b` comes to the leg looked along: itself, on the leg it lies on, then corner after corner of the
            // other's way. Before that leg it would have to go by the other. It lies on a leg too where the other's bow
            // comes to it at the end of that.
            let mut by: Option<Vec<Vec3>> = None;
            for l in legs() {
                if along(l, (other.hull.half[0] + punts::SPARE, bow), &[lies]) {
                    by = Some(Vec::new());
                }
                let Some(corners) = &mut by else {
                    continue;
                };
                let begins = corners.last().copied().unwrap_or(b.at);
                let len = apart(l[0], l[1]);
                let on = |far: i64, side: i64| {
                    let part =
                        |a: i64, b: i64| (i128::from(a) * i128::from(b) / i128::from(len)) as i64;
                    let d = [l[1].x - l[0].x, l[1].z - l[0].z];
                    let x = l[0].x + part(d[0], far) - part(d[1], side);
                    Vec3::new(x, l[0].y, l[0].z + part(d[1], far) + part(d[0], side))
                };
                let far = (0..=len).step_by(step as usize);
                let mut spots =
                    far.flat_map(|far| [off, -off].map(|side| (on(far, 0), on(far, side))));
                let found = spots.find_map(|(q, p)| {
                    let here = apart(begins, q) < SHORT;
                    let from = if here { begins } else { q };
                    let goes = apart(b.at, p) < most
                        && punts::floating(ground.0, ground.1, p.x, p.z)
                        && clear(p, [p.x - from.x, p.z - from.z])
                        && open(from, p)
                        && open(p, from)
                        && (here || open(begins, q));
                    goes.then_some(((!here).then_some(q), p))
                });
                if let Some((q, stands)) = found {
                    corners.extend(q);
                    let far = length(b.at, corners.iter().copied().chain([stands]));
                    let still = |p: &Vec3| (*p, 0);
                    let way = corners.iter().map(still).chain([(stands, stays(far))]);
                    let way = way
                        .chain(corners.iter().rev().map(still))
                        .chain([(b.at, 0)]);
                    let way = way.chain(b.rest()).collect();
                    return (far < most).then_some((far, way));
                }
                match apart(begins, l[1]) < SHORT || open(begins, l[1]) {
                    true => corners.push(l[1]),
                    false => by = None,
                }
            }
            None
        });
        beside.flatten().or(back)
    }

    /// Whether whoever took up `n` waits for `b` itself.
    fn waits_for(&self, n: usize, b: &Boat) -> bool {
        let other = self.boats.iter().find(|o| o.id == self.taken[n].id);
        let met = other
            .filter(|o| o.waits().is_some())
            .and_then(|o| o.meets(2 * NEEDS, &self.taken, false));
        met.is_some_and(|met| self.taken[met].id == b.id)
    }

    /// The way of `b` round what lies in it: back to its lane before the next point it goes to, or before one after that
    /// where the next is taken or too near. One that still stands sets off on it when it would have. With the oars of all
    /// clear where it has the room, else by their hulls where its own way is shut to those. Not looked for again within
    /// [`AGAIN`] of a look that found none; one that is to be looked for among many ([`punts::among`]) takes long, and is so
    /// for one boat a look, for the next one the look after.
    fn round(&mut self, b: &Boat) -> Option<Vec<(Vec3, Micros)>> {
        // One that has no place to let another by either waits for that one to move: it looks as seldom for both.
        let shut = self.places.get(&b.id).is_some_and(|p| p.way.is_none());
        let again = if shut { SEEKS } else { AGAIN };
        if self.none.get(&b.id).is_some_and(|t| self.now - t < again) {
            return None;
        }
        self.later = false;
        let mut hulls = vec![b.hull.out(), b.hull];
        hulls.dedup();
        let found = hulls.into_iter().find_map(|hull| self.way_round(b, hull));
        match &found {
            None if !self.later => self.none.insert(b.id, self.now),
            _ => self.none.remove(&b.id),
        };
        found
    }

    /// [`Look::round`] for `hull`, all of the boat or its hull alone, looked for now. Its own way is kept as far as it is
    /// open, a corner before what lies there too; from there it goes round to the end of the leg that is shut, or to one
    /// after it, or else straight from where it is.
    fn way_round(&mut self, b: &Boat, hull: Hull) -> Option<Vec<(Vec3, Micros)>> {
        let rest = b.rest();
        let stays = rest.iter().take_while(|(p, _)| *p == b.at).count();
        let (stays, rest) = rest.split_at(stays);
        // Never past a place it is to stand at: there it was steered.
        let holds = rest.iter().position(|(_, stands)| *stands > 0);
        let far = holds.map_or(POINTS, |n| n + 1).min(POINTS).min(rest.len());
        let more = punts::ASIDE + 2 * (hull.half[0] + hull.half[1]);
        let mut bb = [b.at.x - more, b.at.z - more, b.at.x + more, b.at.z + more];
        for (p, _) in &rest[..far] {
            bb = [
                bb[0].min(p.x - more),
                bb[1].min(p.z - more),
                bb[2].max(p.x + more),
                bb[3].max(p.z + more),
            ];
        }
        let (mut sought, mut later) = (self.sought, false);
        let found = self.with(b, hull, bb, |ground, there| {
            let open = |from: Vec3, to: Vec3| there.open(ground, (from, to), hull, from == b.home);
            let mut from = b.at;
            let own = (rest[..far].iter())
                .take_while(|(p, _)| open(std::mem::replace(&mut from, *p), *p));
            let own = own.count();
            let corner = rest[..own].last().map_or(b.at, |(p, _)| *p);
            let round = |kept: usize, from: Vec3| {
                (own..far).find_map(|n| {
                    let to = rest[n].0;
                    let turns = match n > own && open(from, to) {
                        true => Vec::new(),
                        false => punts::round(ground, from, [to.x, to.z], hull, there)?,
                    };
                    let turns = turns.into_iter().filter(|p| *p != to).map(|p| (p, 0));
                    let on = turns.chain(rest[n..].iter().copied());
                    let own = rest[..kept].iter().copied();
                    Some(stays.iter().copied().chain(own).chain(on).collect())
                })
            };
            round(own, corner)
                .or_else(|| (own > 0).then(|| round(0, b.at))?)
                .or_else(|| {
                    // Not round one thing: among all that lie there, to where the first leg that is shut ends, or the first
                    // after it that ends where nothing lies.
                    let free = |p: Vec3| {
                        let middle = Hull {
                            half: [0, 0],
                            wide: 0,
                        };
                        punts::clear_at(p, [b.at.x, b.at.z], middle, there.boxes)
                    };
                    let n = (own..far).find(|n| free(rest[*n].0))?;
                    if *sought.get_or_insert(b.id) != b.id {
                        later = true;
                        return None;
                    }
                    let to = rest[n].0;
                    let turns = punts::among(ground, b.at, [to.x, to.z], hull, there)?;
                    let turns = turns.into_iter().filter(|p| *p != to).map(|p| (p, 0));
                    let on = turns.chain(rest[n..].iter().copied());
                    Some(stays.iter().copied().chain(on).collect())
                })
        });
        self.sought = sought;
        self.later |= later;
        found?
    }

    /// What `ask` says of the ground of `b` and of what lies in `bb` on it, for `hull`, all of the boat or its hull alone.
    /// `None` where that ground has no water.
    fn with<R>(
        &mut self,
        b: &Boat,
        hull: Hull,
        bb: [i64; 4],
        ask: impl FnOnce(Ground<'_>, &There<'_>) -> R,
    ) -> Option<R> {
        let (live, about) = (self.live, self.about);
        let waters = self.waters.entry(b.ground);
        let waters = waters.or_insert_with(|| punts::waters_of(live, b.ground).ok());
        let (waters, terrain) = waters.as_ref()?;
        let tops = about.town.open_ground().and_then(|(_, tops)| tops);
        let ground = (
            &waters[..],
            terrain.as_ref(),
            tops.as_deref().or(terrain.as_ref()),
        );
        let there = super::boxes(live, about, (b.id, b.ground), bb, self.now);
        let others = self.taken.iter();
        let past = self.past;
        let others = others.filter(|t| t.id != b.id && t.ground == b.ground && !(past && t.waits));
        let waits = self.taken.iter().filter(|t| past && t.waits);
        let waits: BTreeSet<Id> = waits.map(|t| t.id).collect();
        let oars = hull == b.hull.out();
        let all: Vec<(bool, &Solid, &Solid)> = (there.iter().filter(|l| !waits.contains(&l.id)))
            .map(|l| (l.boat, if oars { &l.out } else { &l.solid }, &l.out))
            .chain(others.map(|t| (true, if oars { &t.out } else { &t.solid }, &t.out)))
            .collect();
        let solids: Vec<&Solid> = all.iter().map(|l| l.1).collect();
        let out: Vec<&Solid> = all.iter().map(|l| l.2).collect();
        let boats: Vec<&Solid> = all.iter().filter(|l| l.0).map(|l| l.1).collect();
        let there = There {
            boxes: &solids,
            out: &out,
            boats: &boats,
            berth: Some(b.home),
        };
        Some(ask(ground, &there))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: i64 = 1_000_000;

    fn id(n: u64) -> Id {
        Id::new(replica::ids::Scope([0x52; 16]), n).unwrap()
    }

    /// #11552: a way that was looked for without those that wait begins where one of them may lie: 1 m before its bow it is
    /// taken up at a stand, beside its stern, where that would turn into the other, not at all, and one far enough ahead is
    /// come up to and no farther. At no tenth of a second is its hull in the other's.
    #[test]
    fn a_way_past_one_that_waits_never_begins_in_it() {
        let hull = Hull {
            half: [700_000, 1_700_000],
            wide: 750_000,
        };
        let at = |x: i64, z: i64| Vec3::new(x, 0, z);
        let ahead = at(40 * M, 0);
        let course = punts::once_through(Vec3::ZERO, &[(ahead, 0)], 0, 1_500_000).unwrap();
        let boat = |course: Course, phase: Micros, at: Vec3| Boat {
            id: id(1),
            ground: id(9),
            calls: false,
            table: course.load().unwrap(),
            course,
            steer: None,
            home: ahead,
            hull,
            phase,
            at,
            lies: None,
        };
        let b = boat(course, 0, Vec3::ZERO);
        let waits = |x: i64, z: i64| {
            let one = |hull| takes_up(at(x, z), [x - M, z], 0, hull).unwrap();
            [Taken {
                id: id(2),
                ground: id(9),
                solid: one(hull),
                out: one(hull.out()),
                lies: true,
                waits: true,
            }]
        };
        let aside = [(at(2 * M, 8 * M), 0), (ahead, 0)];
        assert!(b.past(&aside, &waits(-M, -1_600_000), 0).is_none());
        assert!(b.past(&aside, &waits(-M, 1_600_000), 0).is_none());
        for (x, stands) in [(4_400_000, true), (14 * M, false)] {
            let taken = waits(x, 0);
            let mut course = b.past(&[(ahead, 0)], &taken, 0).expect("a way");
            assert_eq!(course.going.clock.is_some(), stands, "{x}");
            let mut last = Vec3::ZERO;
            for now in (0..30 * M).step_by(100_000) {
                let table = course.load().unwrap();
                let (is, _) = table.at(now).unwrap();
                let clear = punts::clear_at(is, [is.x + M, is.z], hull, &[&taken[0].solid]);
                assert!(clear, "{x}: in it at {is:?}, {now} us");
                let phase = table.phase(now).unwrap().0;
                let on = boat(course.clone(), phase, is);
                if now % LOOKS == 0
                    && on.waits().is_none()
                    && on.meets(NEEDS, &taken, true).is_some()
                {
                    course = course.clocked(now, 0, BRAKES.min(phase)).unwrap();
                }
                last = is;
            }
            assert_eq!(last == Vec3::ZERO, stands, "{x}: it ends at {last:?}");
        }
    }
}
