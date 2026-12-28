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
//!   both are on their way home, one goes back after twice that to where it last stood, lets the other by there, and goes
//!   on home. Where something lies there for good, one that somebody steered waits as long as it would hold where its steer
//!   ends ([`HOLD`]), and goes home then. One whose way home itself is shut waits there, looking again: it never goes
//!   through what is in its way.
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
use sim::courses::punts::{self, Hull, Steer, first_box, takes_up};
use sim::ground::scene::Solid;
use sim::slots::Slots;

use super::About;
use crate::carrier::{HOLD, entry, set};
use crate::closed::Closed;
use crate::courses::Waters;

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
/// How long after a look for a way round found none it looks for one again.
const AGAIN: Micros = 5_000_000;
/// To how many of the points it still comes through it looks for a way: a round turns every few metres.
const POINTS: usize = 8;

/// The world's word on a boat that waits on its way, for whoever sits in it (#11671), on the boat: `{1: the boat}`, and as
/// it stands there 2 what it waits for, none where not everybody may be told of it; 3 how far ahead that is, mm, where it
/// is straight ahead; 4: 1 when that is under way itself, and passes; 5 when it goes home at the latest, world µs, where
/// it does. As it waits no more, 6: 1 it goes on, 2 it goes round what lies there, 3 it goes home, 4 it goes back to let
/// the other by.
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
    /// Those that wait, and whose riders were told.
    told: BTreeSet<Id>,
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
                .filter(|(_, t)| t.id != self.id && t.ground == self.ground)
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

    /// Back as it came to where it last stood, or its course began, for [`WAITS`], to let another by there, and on from there
    /// as it goes now. `None` where that is less than its own length away.
    fn makes_way(&self) -> Option<Vec<(Vec3, Micros)>> {
        let legs = &self.table.legs;
        let come = legs.partition_point(|l| l.start <= self.phase);
        let come = legs[..come].iter().rev().take_while(|l| l.stop.is_none());
        let mut way: Vec<(Vec3, Micros)> = come.map(|l| (l.from, 0)).collect();
        let again: Vec<_> = way.iter().rev().skip(1).copied().collect();
        let (stood, stays) = way.last_mut()?;
        *stays = WAITS;
        if apart(self.at, *stood) < 2 * self.hull.half[1] {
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
    Brakes,
    Goes,
    /// Another way from where it is.
    Way(Turns, Vec<(Vec3, Micros)>),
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
    /// The waters of each ground a way round was looked for on.
    waters: BTreeMap<Id, Option<Waters>>,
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
        return Vec::new();
    }
    boats.sort_by_key(|b| (b.waits(), b.id));
    known.none.retain(|id, _| boats.iter().any(|b| b.id == *id));
    let waits = |id: &Id| boats.iter().any(|b| b.id == *id && b.waits().is_some());
    known.told.retain(waits);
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
        waters: BTreeMap::new(),
    };
    let mut out = Vec::new();
    for b in &boats {
        let does = match b.waits() {
            _ if b.calls => Does::On,
            None if b.goes() => look.under_way(b),
            Some(_) if b.stands(now) => look.waiting(b),
            _ => continue,
        };
        let off = matches!(does, Does::Way(..));
        let word = match &does {
            Does::Waits(n) if known.told.insert(b.id) => look.waits_word(b, *n),
            Does::Goes if known.told.remove(&b.id) => Some(over(b.id, 1)),
            Does::Way(why, _) if known.told.remove(&b.id) => Some(over(b.id, *why as u64)),
            _ => None,
        };
        // One that sets off lies there no longer, for those that look after it.
        if off || matches!(does, Does::Goes) {
            let own = look.taken.iter_mut().filter(|t| t.id == b.id);
            own.for_each(|t| (t.lies, t.waits) = (false, false));
        }
        let (takes, course) = match does {
            Does::On if b.waits().is_some() => (0, None),
            Does::Waits(_) => (0, None),
            Does::On => (NEEDS, None),
            // One that has just been sent off has hardly any way on yet.
            Does::Brakes => (BRAKES, b.course.clocked(now, 0, BRAKES.min(b.phase)).ok()),
            Does::Goes => (NEEDS, b.course.clocked(now, FULL_RATE, BRAKES).ok()),
            Does::Way(_, way) => {
                let course = punts::once_through(b.at, &way, now, b.course.speed);
                (0, course.ok())
            }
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
    /// long enough on its way out; or waits on.
    fn waiting(&mut self, b: &Boat) -> Does {
        let Some(n) = b.meets(2 * NEEDS, &self.taken, true) else {
            self.none.remove(&b.id);
            return Does::Goes;
        };
        if !self.taken[n].lies {
            return Does::Waits(n);
        }
        if let Some(way) = self.round(b) {
            return Does::Way(Turns::Round, way);
        }
        let Some(n) = b.meets(2 * NEEDS, &self.taken, false) else {
            return Does::Goes;
        };
        if !self.taken[n].lies {
            return Does::Waits(n);
        }
        let waited = b.waits().map_or(0, |since| self.now - since);
        let (why, way) = match b.back(self.now) {
            Some(back) => (Turns::Home, (waited >= self.most(b, n)).then_some(back)),
            None if waited >= 2 * WAITS && self.waits_for(n, b) => (Turns::MakesWay, b.makes_way()),
            None => (Turns::Home, None),
        };
        way.map_or(Does::Waits(n), |way| Does::Way(why, way))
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
    /// [`AGAIN`] of a look that found none.
    fn round(&mut self, b: &Boat) -> Option<Vec<(Vec3, Micros)>> {
        if self.none.get(&b.id).is_some_and(|t| self.now - t < AGAIN) {
            return None;
        }
        let found = [b.hull.out(), b.hull]
            .into_iter()
            .find_map(|hull| self.way_round(b, hull));
        match &found {
            Some(_) => self.none.remove(&b.id),
            None => self.none.insert(b.id, self.now),
        };
        found
    }

    /// [`Look::round`] for `hull`, all of the boat or its hull alone, looked for now. Its own way is kept as far as it is
    /// open, a corner before what lies there too; from there it goes round to the end of the leg that is shut, or to one
    /// after it, or else straight from where it is.
    fn way_round(&mut self, b: &Boat, hull: Hull) -> Option<Vec<(Vec3, Micros)>> {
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
        let there = super::boxes(live, about, (b.id, b.ground), bb, self.now);
        let others = self.taken.iter();
        let others = others.filter(|t| t.id != b.id && t.ground == b.ground);
        let (mut solids, out): (Vec<&Solid>, Vec<&Solid>) = (there.iter())
            .map(|l| (&l.solid, &l.out))
            .chain(others.map(|t| (&t.solid, &t.out)))
            .unzip();
        if hull == b.hull.out() {
            solids.clone_from(&out);
        }
        let open = |from: Vec3, to: Vec3| {
            let on = [to.x, to.z];
            (from == b.home || punts::clear_at(from, on, hull, &solids))
                && punts::reach_whole(ground, from, on, hull, &solids) == Ok(to)
        };
        let mut from = b.at;
        let own =
            (rest[..far].iter()).take_while(|(p, _)| open(std::mem::replace(&mut from, *p), *p));
        let own = own.count();
        let corner = rest[..own].last().map_or(b.at, |(p, _)| *p);
        let round = |kept: usize, from: Vec3| {
            (own..far).find_map(|n| {
                let to = rest[n].0;
                let turns = match n > own && open(from, to) {
                    true => Vec::new(),
                    false => punts::round(ground, from, [to.x, to.z], hull, (&solids, &out))?,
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
                // Not round one thing: among all that lie there, to the end of the leg that is shut, or of the last.
                let last = far.checked_sub(1).filter(|n| *n > own);
                let mut ends = (own < far).then_some(own).into_iter().chain(last);
                ends.find_map(|n| {
                    let to = rest[n].0;
                    let turns = punts::among(ground, b.at, [to.x, to.z], hull, &solids)?;
                    let turns = turns.into_iter().filter(|p| *p != to).map(|p| (p, 0));
                    let on = turns.chain(rest[n..].iter().copied());
                    Some(stays.iter().copied().chain(on).collect())
                })
            })
    }
}
