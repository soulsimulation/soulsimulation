//! The lines of the world (#10182): the things whose entry says they go from stop to stop with their riders
//! ([`sim::courses::lines`]), laid from what stands in the world, put down at every stop, and kept waiting for whoever is
//! getting on or off. No code here names a kind.
//!
//! - **Laid** ([`Lines::tick`]) at the world's first tick and again when a creator's edit changed what a line was laid
//!   from: its own thing, its way, the stops beside it. The way is the drawn one nearest under the thing, of the kinds
//!   its entry goes along; the stops are the things of the kinds it calls at. Its door is the middle of
//!   where its riders step off to.
//! - **At each stop** one entry puts the thing down where it stands, its course still on it, and says which stop is next
//!   ([`replica::schedule::calls`]). Its places follow it there as they follow any thing that is moved, so a rider gets
//!   on and off at every stop by the rules for a thing that stands. One more entry as it leaves; none in between.
//! - **A wait** is one entry that stops its course's own clock and one that starts it. It waits at a stop for a body on
//!   its way into or out of a place of it, and for one that walks to a place it was given, so long as its entry says.
//! - **Who drives it** ([`driven`], #10926). One whose entry names the place it is driven from goes only while somebody sits
//!   there whose client is there too. With nobody there it stands at its stop, its clock stopped, and nothing is written
//!   until somebody does; between two stops it goes on to the next and stands there. It says so with the place's number
//!   ([`Calls::alone`]), it is got on and off as at any stop, and the world puts nobody there. Whoever sits there with
//!   their client gone is stood up beside it once it stands at a stop, so that another can drive it
//!   ([`Lines::wheel_idle`]); on its way they keep their place.
//! - **What is in its way** ([`Lines::step`], before the bodies step). It books the ground it needs to come to a stand, as
//!   any driven thing does ([`Moving`]): no walker steps onto it, and while a body, a load, another thing's booked ground
//!   or something set down lies there it brakes and waits, and says for whom. It knows no way round. Between two stops it
//!   is put down after [`STANDS`], so its riders may get off there; nobody gets on. Its way free again for
//!   [`CLEAR`], and nobody getting off, it goes on, every time later by what it waited.
//! - **What it hauls** ([`Behind`]): the things its entry says it takes with it that stand coupled behind it when it is laid.
//!   Each goes on a course of its own on the same clock, and is put down, waited for and looked out for as the first one
//!   is. One left without its first, because that was taken away, is put down where it is.
//! - **An edit under it.** It brakes on the way it had, is put down where it comes to stand, its course taken away, and
//!   is laid again from there. Where it cannot be, because its way or its stops are gone, it stays there as an ordinary
//!   thing that stands, says why by name, and its riders get off. With riders in it, it is never moved to a new way
//!   beside it; with nobody in it, it is drawn onto its way only where no body, load, booked ground or solid thing is
//!   between, and says who or that something is while it waits for that.
//! - **A restart** finds course, calls and where it was last put down in the log and goes on with them. What a tick asks
//!   is where the course has it now and whether that is where it was put down, never whether an arrival was seen.
//!
//! A line with nothing to do and nobody near costs one reading of where it is a step, and one question to the index of the
//! bodies. What stands on the ground ahead of it is read once for each version of that ground ([`Under::reads`]).

use std::collections::{BTreeMap, BTreeSet};

use replica::arrange::yaw_toward;
use replica::effects::{Actor, Cause, Change, Effect, Refusal};
use replica::encode::{Name, Value};
use replica::ids::Id;
use replica::pose::{Frame, Pose as Placed, Quat, Support, Vec3};
use replica::rules::json::Value as Json;
use replica::schedule::F_COURSE;
use replica::schedule::calls::{Call as Said, Calls, F_CALLS};
use replica::schedule::course::{Course, FULL_RATE, Table, turn};
use replica::sky::as_int;
use replica::time::Micros;
use replica::tree::{Handle, NodeRef, Tree};
use replica::world_model::show;
use sim::courses::driven::{Make, Moving, Pose, Swept, while_near};
use sim::courses::lines::{self, Boarding, Call, Car, Do, Drawn, Line, Section};
use sim::ground::scene::{F_LINE, F_LINE_WIDTH, Solid, Xz, solids_under, xform_to};
use sim::slots::Slots;
use sim::walk::town::Town;

use crate::carrier::{entry, set};
use crate::engine::driven::Met;

type R<T> = Result<T, Refusal>;

/// How far off the way it is laid on, µm and millidegrees, a thing with riders in it may stand and still go on from there:
/// what a rounding makes, nothing that is seen.
const AS_ONE: (i64, i64) = (50_000, 1_000);

/// How far it may be turned where it stands, millidegrees, and still be put back along its way with its riders in their
/// seats: one step of a creator's turn. Turned farther it stands until they have got off.
const A_TURN: i64 = 15_000;

/// How long its way must have been free before it goes on, µs: whoever stepped out of it has gone on.
const CLEAR: Micros = 500_000;
/// How long it stands between two stops for what is in its way before it is put down there, µs: as long as a stop lasts,
/// so a rider who wants out is never kept in longer than one.
const STANDS: Micros = 20_000_000;
/// How much of its way is read at a time for what stands on it, µs of its course: more than it goes in a tick, and little
/// enough to read in one.
const STRETCH: Micros = 2_000_000;
/// How much farther than it needs to stop anything may be and still be asked about, µm: what a body and a load it holds
/// reach, and what both go in a step.
const ABOUT: i64 = 4_000_000;
/// How often at most it says anew for whom it waits, µs: many go by in front of it one after the other.
const SAYS: Micros = 1_000_000;
/// How many stretches of a way are looked at together when two ways are compared ([`come_near`]).
const TOGETHER: usize = 16;

fn refusal(name: &'static str, detail: impl Into<String>) -> Refusal {
    Refusal {
        name,
        detail: detail.into(),
    }
}

/// What a line is laid from, as it stands in the world: the same again, and the line is the same.
#[derive(Clone, Debug, PartialEq)]
struct Found {
    section: Section,
    /// The thing itself, and whatever stands on its way that it would haul.
    things: Vec<Thing>,
    way: Option<Drawn>,
    stops: Vec<(Id, Xz)>,
}

/// A thing that goes along a line, or may.
#[derive(Clone, Debug, PartialEq)]
struct Thing {
    id: Id,
    make: Make,
    /// How high it is, µm.
    top: i64,
    /// Where the riders of each of its places step off to, in its own frame.
    doors: Vec<Xz>,
}

/// The ground `thing` is to be drawn over to stand on its way, and what moves or is booked there, once that was asked
/// ([`Lines::asked`]).
struct Draw {
    thing: Id,
    way: Swept,
    met: Option<Met>,
}

/// Where a thing was put, and which way it faces there.
type Put = (Vec3, Quat);

/// How long one that a creator turned where it stands is left so before it is drawn back onto its way: a thing is turned
/// step by step.
const TURNING: Micros = 5_000_000;

/// Whether what was put `was` and stands so `now` was only turned.
fn turned((was, from): &Put, (now, to): &Put) -> bool {
    was == now && from != to
}

/// Changes, by the thing they are written on.
type Changes = BTreeMap<Id, Vec<Change>>;

/// A line's thing as the world keeps it between ticks.
struct Kept {
    found: Option<Found>,
    under: Option<Under>,
    /// It is to be laid, for the first time or because what it was laid from changed.
    lay: bool,
    said: Calls,
    /// Where it was put down last.
    put: Put,
    /// Where those that it would haul stood that it does not.
    others: Vec<(Id, Put)>,
    /// What it hauls, or did when it was last under way and does again once it is laid anew: no other line takes them.
    hauls: Vec<Id>,
    /// Something was written for it, with this course: the next tick finds that in the tree, or goes on from what is there.
    wrote: Option<Option<Course>>,
    /// The ground it and what it hauls are to be drawn over to stand on their way.
    draws: Vec<Draw>,
    /// Nothing is done for it before this world time.
    rest: Micros,
    /// Until when it, or one that it would haul, is left as a creator turned it where it stands.
    turning: Micros,
}

/// What keeps a line standing on its way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Held {
    /// Whom or what it waits for, and when that was found.
    who: Id,
    said: Micros,
    /// Whether its way was asked about since, and since when nothing is in it any more.
    asked: bool,
    free: Option<Micros>,
    /// It was put down where it stands, between two stops.
    down: bool,
}

impl Held {
    fn by(who: Id, said: Micros) -> Held {
        Held {
            who,
            said,
            asked: false,
            free: None,
            down: false,
        }
    }
}

/// A thing hauled by the first one of a line.
struct Behind {
    thing: Id,
    course: Course,
    going: Moving,
    top: i64,
    /// The station of its course at which it stands at each call.
    stations: Vec<usize>,
    /// Where it was put down last.
    put: Put,
}

impl Behind {
    fn new(of: &Thing, speed: i64, course: Course, stations: Vec<usize>, put: Put) -> R<Behind> {
        let mut make = of.make.clone();
        make.speed = speed;
        Ok(Behind {
            thing: of.id,
            going: Moving {
                make,
                table: course.load()?,
                placed: 0,
            },
            course,
            top: of.top,
            stations,
            put,
        })
    }

    /// What is said of it: what is said of the line `first` hauls it on, at its own stations.
    fn says(&self, first: Id, said: &Calls) -> Calls {
        let calls = said
            .calls
            .iter()
            .zip(&self.stations)
            .map(|(c, &station)| Said { station, ..*c });
        Calls {
            calls: calls.collect(),
            behind: Some(first),
            ..said.clone()
        }
    }
}

/// Where a thing on `table` is at `now`, how it is turned, and whether it stands.
fn stands_at(table: &Table, now: Micros) -> R<(Vec3, i64, bool)> {
    let (p, v) = table.at(now)?;
    Ok((p, table.yaw(now)?.unwrap_or(0), v == Vec3::ZERO))
}

/// A line under way.
pub(crate) struct Under {
    course: Course,
    going: Moving,
    /// How high it is, µm.
    top: i64,
    line: Line,
    /// What it hauls, the nearest first.
    behind: Vec<Behind>,
    /// Its clock is being stopped, or stands, for it to be laid again.
    halts: bool,
    held: Option<Held>,
    /// Its course, or for whom it waits, is not written yet.
    unwritten: bool,
    /// Whether anything that moves is near enough to be asked about ([`Lines::step`]).
    near: bool,
    /// The first thing that stands on its way, and by when of its course's own time it has to stand; and up to when its
    /// way was read, from when, on which version of the ground.
    wall: Option<(Micros, Id)>,
    read: [Micros; 2],
    ground: Option<u64>,
}

impl Under {
    pub(crate) fn nears(&mut self, near: bool) {
        self.near = near;
    }

    fn new(course: Course, line: Line, make: Make, top: i64, behind: Vec<Behind>) -> R<Under> {
        Ok(Under {
            going: Moving {
                make,
                table: course.load()?,
                placed: 0,
            },
            course,
            top,
            line,
            behind,
            halts: false,
            held: None,
            unwritten: false,
            near: true,
            wall: None,
            read: [0; 2],
            ground: None,
        })
    }

    fn table(&self) -> &Table {
        &self.going.table
    }

    /// Its clock goes to `rate` within `over` from `now`.
    fn clock(&mut self, now: Micros, rate: i64, over: Micros) -> R<()> {
        let course = self.course.clocked(now, rate, over)?;
        for b in &mut self.behind {
            b.course.going.clock = course.going.clock;
            b.going.table = b.course.load()?;
        }
        self.going.table = course.load()?;
        self.course = course;
        self.line.wake = now;
        self.unwritten = true;
        Ok(())
    }

    /// Since when its clock stands, or will: none while it runs.
    fn stood(&self) -> Option<Micros> {
        let clock = self.course.going.clock.filter(|k| k.to == 0)?;
        Some(clock.since.saturating_add(clock.over))
    }

    /// Where it is at `now`, how it is turned, and whether it stands.
    fn here(&self, now: Micros) -> R<(Vec3, i64, bool)> {
        stands_at(self.table(), now)
    }

    /// The thing itself, `thing`, and all it hauls.
    fn all(&self, thing: Id) -> impl Iterator<Item = Id> + '_ {
        [thing]
            .into_iter()
            .chain(self.behind.iter().map(|b| b.thing))
    }

    fn goings(&self) -> impl Iterator<Item = (&Moving, i64)> {
        let behind = self.behind.iter().map(|b| (&b.going, b.top));
        [(&self.going, self.top)].into_iter().chain(behind)
    }

    /// Puts what it hauls down where each is at `now`.
    fn puts_behind(
        &mut self,
        live: &Tree,
        slots: &mut Slots,
        now: Micros,
        out: &mut Changes,
    ) -> R<()> {
        for b in &mut self.behind {
            let (at, yaw, _) = stands_at(&b.going.table, now)?;
            b.put = (at, facing(yaw)?);
            out.entry(b.thing)
                .or_default()
                .push(put_down(live, b.thing, b.put)?);
            slots.puts(b.thing, at);
        }
        Ok(())
    }

    /// Writes its course, and theirs that it hauls, and says them to the slots. `put`: where the first was put down last;
    /// `waits`: how long it waits at a stop.
    fn writes(
        &mut self,
        on: &On<'_>,
        slots: &mut Slots,
        thing: Id,
        said: &Calls,
        (put, waits): (Put, Micros),
        out: &mut Changes,
    ) -> R<()> {
        self.offers(on, slots, thing, said, (put, waits))?;
        out.entry(thing)
            .or_default()
            .push(set(thing, F_COURSE, self.course.to_value()));
        for b in &self.behind {
            let course = set(b.thing, F_COURSE, b.course.to_value());
            out.entry(b.thing).or_default().push(course);
        }
        self.unwritten = false;
        Ok(())
    }

    /// Says its course, and theirs that it hauls, to the slots ([`Under::writes`]).
    fn offers(
        &self,
        on: &On<'_>,
        slots: &mut Slots,
        thing: Id,
        said: &Calls,
        (put, waits): (Put, Micros),
    ) -> R<()> {
        // The stops are the same for all of them, but for the stations.
        slots.calls(thing, &self.course, put.0, stops_of(on.live, said), waits)?;
        for b in &self.behind {
            slots.calls(
                b.thing,
                &b.course,
                b.put.0,
                stops_of(on.live, &b.says(thing, said)),
                waits,
            )?;
        }
        Ok(())
    }

    /// The end of its stand at the stop it is at at `phase`, both of its course's own time: the first end of all of them that
    /// stand there, for each on its own way comes and leaves some µs sooner or later than the next. None between two, for any.
    fn stand(&self, phase: Micros) -> Option<Micros> {
        let one = |t: &Table| {
            let into = phase.rem_euclid(t.period);
            let leg = &t.legs[t.legs.partition_point(|l| l.start <= into).checked_sub(1)?];
            leg.stop.map(|_| phase - into + leg.start + leg.dur)
        };
        let mut ends = self.goings().map(|(g, _)| one(&g.table));
        let first = ends.next()??;
        ends.try_fold(first, |least, end| Some(least.min(end?)))
    }

    /// The last of its stand at the stop it is at at `phase`, or at the next it comes to, both of its course's own time: by
    /// then it stands, whatever it brakes for. So it comes to stand between two stops or at one, and never rolls off a
    /// stop with its clock stopped, nor does anything it hauls.
    fn latest(&self, phase: Micros) -> Micros {
        let one = |t: &Table| {
            let into = phase.rem_euclid(t.period);
            let on = t.legs.partition_point(|l| l.start <= into).max(1) - 1;
            let begins = phase - into;
            let laps = [(&t.legs[on..], begins), (&t.legs[..], begins + t.period)];
            let mut legs = (laps.into_iter()).flat_map(|(l, at)| l.iter().map(move |l| (l, at)));
            let stop = legs.find(|(l, _)| l.stop.is_some());
            stop.map_or(Micros::MAX, |(l, at)| at + l.start + l.dur - 1)
        };
        let all = self.goings().map(|(g, _)| one(&g.table));
        all.min().unwrap_or(Micros::MAX)
    }

    /// The ground it and all it hauls go over in a span of its course's own time, in two where a lap ends in it: each with
    /// the time its lap begins.
    fn over(&self, span: [Micros; 2]) -> Vec<(Micros, Swept)> {
        self.goings().flat_map(|(g, _)| laps(g, span)).collect()
    }

    /// The same as walkers keep off it, each with how much farther than from that one alone, µm (#12047). Between two stops
    /// that is as far as from the widest of them: whoever let a narrow one by would else stand in the way of a wider one
    /// behind it, and each would wait for the other. At a stop it is nothing: there they step up to each to get on.
    fn kept_off(&self, span: [Micros; 2]) -> Vec<(Swept, i64)> {
        let wide = |going: &Moving| going.make.half[0];
        let widest = self.goings().map(|(g, _)| wide(g)).max().unwrap_or(0);
        let between = self.stand(span[0]).is_none();
        let more = |going: &Moving| if between { widest - wide(going) } else { 0 };
        self.goings()
            .flat_map(|(g, _)| laps(g, span).into_iter().map(move |(_, s)| (s, more(g))))
            .collect()
    }

    /// The first thing in its way in a span of its course's own time, beyond the stop it stands at, and by when of that
    /// time it has to stand.
    fn first(&self, [from, to]: [Micros; 2], met: &dyn Fn(&Swept) -> Met) -> Option<(Micros, Id)> {
        let from = self.stand(from).unwrap_or(from);
        let mut first = self.wall.filter(|(by, _)| *by < to);
        if self.near && from < to {
            for (begins, way) in self.over([from, to]) {
                if let Some((by, Some(who))) = met(&way)
                    && first.is_none_or(|(least, _)| begins + by < least)
                {
                    first = Some((begins + by, who));
                }
            }
        }
        first
    }

    /// One step of the bodies' clock, before they step to `at`: it brakes for what is in its way, harder where that has
    /// come nearer, and while it stands finds out whether its way is free. It goes on at a tick ([`Kept::goes`]).
    pub(crate) fn step(&mut self, at: Micros, met: &dyn Fn(&Swept) -> Met) -> R<()> {
        // It stands at a stop for whoever gets on: what is ahead of it is asked once it goes.
        if self.line.waiting.is_some() {
            return Ok(());
        }
        let [phase, stands] = self.going.span(at);
        let Some(stood) = self.stood() else {
            if let Some((by, who)) = self.first([phase, stands], met) {
                let by = by.min(self.latest(phase));
                self.clock(at, 0, self.going.within(at, by))?;
                self.held = Some(Held::by(who, at));
            }
            return Ok(());
        };
        if at < stood {
            if let Some((by, who)) = self.first([phase, stands], met)
                && by.min(self.latest(phase)) + 50_000 < stands
            {
                let by = by.min(self.latest(phase));
                self.clock(at, 0, self.going.within(at, by))?;
                self.held.get_or_insert(Held::by(who, at));
            }
            return Ok(());
        }
        if self.held.is_none() {
            return Ok(());
        }
        let first = self.first(self.going.wants(phase), met);
        if let Some(held) = &mut self.held {
            held.asked = true;
            match first {
                None => {
                    held.free.get_or_insert(at);
                }
                Some((_, who)) => {
                    held.free = None;
                    if who != held.who && at - held.said >= SAYS {
                        (held.who, held.said) = (who, at);
                        self.unwritten = true;
                    }
                }
            }
        }
        Ok(())
    }

    /// Reads what stands on the next stretch of its way: at once as far as it needs to stop, then a stretch a tick until
    /// it has read a whole lap, and nothing more until the ground changes.
    fn reads(&mut self, on: &On<'_>, thing: Id) {
        let Ok((phase, _)) = self.table().phase(on.now) else {
            return;
        };
        let version = on.town.versions.of(on.town.ground);
        if self.ground != Some(version) {
            (self.ground, self.read, self.wall) = (Some(version), [phase; 2], None);
        }
        let from = self.read[1].max(phase);
        if self.wall.is_some() || from - self.read[0] >= self.table().period {
            return;
        }
        let to = (from + STRETCH).max(self.going.wants(phase)[1] + STRETCH);
        self.read[1] = to;
        let tops = on.town.open_ground().and_then(|(_, tops)| tops);
        let own = self.table().at(on.now).map_or(0, |(p, _)| p.y);
        let height = |p: Xz| {
            tops.as_ref()
                .and_then(|t| t.height_at(p[0], p[1]))
                .unwrap_or(own)
        };
        let mut wall: Option<(Micros, Id)> = None;
        for (going, top) in self.goings() {
            for (begins, way) in laps(going, [from, to]) {
                let [lo, hi] = way.bounds;
                let boxes = on.town.boxes_near([lo[0], lo[1], hi[0], hi[1]], thing);
                let boxes = boxes.filter(|(id, _)| self.behind.iter().all(|b| b.thing != *id));
                let boxes: Vec<(Id, &Solid)> = boxes.collect();
                if let Some((by, whose)) = lines::blocked(&going.make, &way, &boxes, top, height)
                    && wall.is_none_or(|(least, _)| begins + by < least)
                {
                    wall = Some((begins + by, whose));
                }
            }
        }
        self.wall = wall;
    }

    /// Where it is at `at`, and all it hauls, and how far about each anything has to be for it to matter now.
    fn about(&self, at: Micros) -> impl Iterator<Item = (Xz, i64)> + '_ {
        self.goings().map(move |(going, _)| {
            let make = &going.make;
            let stops = i128::from(make.speed) * i128::from(going.wants(0)[1]) / 1_000_000;
            (going.at(at).at, make.reach() + stops as i64 + ABOUT)
        })
    }
}

/// The ground `going` goes over in a span of its course's own time, in two where a lap ends in it: each with the time its
/// lap begins.
fn laps(going: &Moving, [from, to]: [Micros; 2]) -> Vec<(Micros, Swept)> {
    let lap = going.table.period;
    let begins = from - from.rem_euclid(lap);
    let (a, b) = (from - begins, to - begins);
    let mut out = vec![(begins, going.over([a, b.min(lap)]))];
    if b > lap {
        out.push((begins + lap, going.over([0, b - lap])));
    }
    out
}

/// The line a thing goes along, without its stops, and how far about it the thing reaches, µm.
type Way = (Vec<Xz>, i64);

/// A way in pieces of [`TOGETHER`] stretches, each with its least and its greatest corner.
fn pieces(line: &[Xz]) -> Vec<(&[Xz], [Xz; 2])> {
    let from = (0..line.len().saturating_sub(1)).step_by(TOGETHER);
    from.map(|k| {
        let piece = &line[k..line.len().min(k + TOGETHER + 1)];
        let corners = piece.iter().fold([piece[0]; 2], |[lo, hi], p| {
            [
                [lo[0].min(p[0]), lo[1].min(p[1])],
                [hi[0].max(p[0]), hi[1].max(p[1])],
            ]
        });
        (piece, corners)
    })
    .collect()
}

/// Whether two ways come nearer each other than both their things reach. Only pieces whose corners come that near are
/// compared point by point: no two points are nearer than the corners about them.
fn come_near((a, far): &Way, (b, reach): &Way) -> bool {
    let (room, others) = (far + reach, pieces(b));
    pieces(a).iter().any(|(p, [lo, hi])| {
        others.iter().any(|(q, [least, most])| {
            (0..2).all(|i| least[i] - hi[i] < room && lo[i] - most[i] < room)
                && lines::apart(p, q) < room
        })
    })
}

/// A thing that says it goes on a line that does not have it.
#[derive(Clone, Copy, Debug)]
struct Stray {
    /// A creator put it elsewhere or turned it: it stands there.
    moved: bool,
    /// When it was let go last.
    wrote: Option<Micros>,
}

/// The lines of the world.
#[derive(Default)]
pub struct Lines {
    kept: BTreeMap<Id, Kept>,
    /// Whether the world was read for them.
    read: bool,
    /// Those put down in what the last tick wrote, their riders in them.
    down: BTreeSet<Id>,
    /// Those that say they go on a line that has none of them, until the world shows that they say so no more.
    strays: BTreeMap<Id, Stray>,
    /// Those of them, and of what a line laid anew hauls no more, that stand where they were let go since: the walkers
    /// learn of it as of a stop.
    left: BTreeSet<Id>,
    /// When it was last asked whether the world has to stay awake for them, and the answer ([`Lines::awake`]).
    awake: std::sync::Mutex<Option<(Micros, bool)>>,
    /// The ways of all under way as they were compared last, and whether two of them come near each other
    /// ([`Lines::meet`]).
    met: std::sync::Mutex<Option<(Vec<Vec<Way>>, bool)>>,
    /// The time of the last tick.
    now: Micros,
}

/// What a tick of the lines reads of the world.
pub struct On<'a> {
    pub live: &'a Tree,
    pub kinds: &'a Json,
    pub town: &'a Town,
    pub now: Micros,
    pub tick: Micros,
    /// Whether everybody may be told of the one with this id ([`crate::closed::Closed::tells_of`]): it says for whom it
    /// waits on its own node, which every reader of it has.
    pub told: &'a dyn Fn(Id) -> bool,
    /// Whether the client of the body with this id is gone ([`crate::away::Away::is_gone`]).
    pub gone: &'a dyn Fn(Id) -> bool,
}

/// Whether somebody drives `thing`, or its entry says it goes by itself: somebody sits in the place it is driven from, and
/// their client is not `gone`.
fn driven(section: &Section, slots: &Slots, gone: &dyn Fn(Id) -> bool, thing: Id) -> bool {
    section.driver.is_none_or(|place| {
        let there = slots.in_place(thing, place);
        there.is_some_and(|(who, sits)| sits && !gone(who))
    })
}

/// The number a field holds, mm, in µm.
fn um(v: &Value) -> Option<i64> {
    as_int(v)?.checked_mul(1000)
}

/// The drawn line of the node at `h` in the frame of `ground`, and its width. One placed at its parent's origin is drawn
/// in its parent's frame, as every reader of a drawn thing has it.
pub(crate) fn drawn(live: &Tree, h: Handle, ground: Handle, n: &NodeRef<'_>) -> Option<Drawn> {
    let Value::Array(rows) = n.fields().get(&F_LINE)? else {
        return None;
    };
    let x = xform_to(live, h, ground).ok()?;
    let line = rows
        .iter()
        .map(|r| {
            let Value::Array(r) = r else { return None };
            let p = x
                .point(Vec3::new(um(r.first()?)?, 0, um(r.get(1)?)?))
                .ok()?;
            Some([p.x, p.z])
        })
        .collect::<Option<Vec<Xz>>>()?;
    let width = n.fields().get(&F_LINE_WIDTH).and_then(um).unwrap_or(0);
    (line.len() >= 2).then_some(Drawn { line, width })
}

/// Where the riders of each of a thing's places step off to, in its own frame.
fn doors(entry: &Json) -> Vec<Xz> {
    let mm = |v: Option<&Json>| match v {
        Some(Json::Int(n)) => i64::try_from(*n).ok()?.checked_mul(1000),
        _ => None,
    };
    let stand = |slot: &Json| -> Option<Xz> {
        let at = entry.get("points")?.get(slot.get("stand")?.str()?)?;
        let at = at.get("at_mm")?.arr()?;
        Some([mm(at.first())?, mm(at.get(2))?])
    };
    let slots = entry.get("slots").and_then(Json::obj).unwrap_or(&[]).iter();
    slots
        .filter(|(_, s)| s.get("admits").and_then(Json::str) == Some("body"))
        .filter_map(|(_, s)| stand(s))
        .collect()
}

/// What the thing at `h` is to the ground it goes over, by its own boxes, and how high it is, µm.
fn made(live: &Tree, h: Handle, turn: Option<i64>, speed: i64) -> Option<(Make, i64)> {
    let boxes = solids_under(live, h, h).unwrap_or_default();
    let top = boxes.iter().map(|b| b.y1).max()?;
    Some((Make::new(&boxes, Vec::new(), turn, speed)?, top))
}

/// Every line of the world, by its thing, with what it is laid from: of the things that stand on the open ground. `of`: the
/// line a thing goes on.
fn find(on: &On<'_>, of: &dyn Fn(Id) -> Option<Id>) -> BTreeMap<Id, Found> {
    let (live, kinds) = (on.live, on.kinds);
    let mut out = BTreeMap::new();
    let Some(ground) = live.handle(on.town.ground) else {
        return out;
    };
    // The kinds that go so, first: in most worlds there is none.
    let going: BTreeMap<&str, (&Json, Section)> = (kinds.obj().unwrap_or(&[]).iter())
        .filter_map(|(name, entry)| Some((name.as_str(), (entry, Section::of(entry)?))))
        .collect();
    if going.is_empty() {
        return out;
    }
    let on_ground = live.children(ground).unwrap_or(&[]);
    let node = |h: Handle| live.node(h);
    let name = |n: &NodeRef<'_>| import_eden::entry_name(n.kind().as_str(), n.fields()).to_owned();
    let lines: Vec<(Handle, &Json, Section)> = on_ground
        .iter()
        .filter_map(|&h| {
            let (entry, section) = going.get(name(&node(h)?).as_str())?;
            Some((h, *entry, section.clone()))
        })
        .collect();
    if lines.is_empty() {
        return out;
    }
    // What they go along, call at and haul, each read once for all of them.
    let kinds_of = |pick: &dyn Fn(&Section) -> &Vec<String>| -> BTreeSet<String> {
        lines.iter().flat_map(|(.., s)| pick(s).clone()).collect()
    };
    let (along, calls_at) = (kinds_of(&|s| &s.along), kinds_of(&|s| &s.calls_at));
    let hauls = kinds_of(&|s| &s.hauls);
    let (mut ways, mut stops, mut hauled) = (Vec::new(), Vec::new(), Vec::new());
    for &h in on_ground {
        let Some(n) = node(h) else { continue };
        let name = name(&n);
        if along.contains(&name)
            && let Some(d) = drawn(live, h, ground, &n)
        {
            ways.push((name.clone(), d));
        }
        // Its stops are told to everybody, so one that not everybody may be told of is none of them.
        if calls_at.contains(&name)
            && let Some(p) = n.place()
            && (on.told)(n.id())
        {
            stops.push((name.clone(), n.id(), [p.position.x, p.position.z]));
        }
        // Each of them says which one it goes behind, so only those that everybody may be told of go together. One that
        // goes by itself is hauled by none.
        if hauls.contains(&name)
            && !going.contains_key(name.as_str())
            && (on.told)(n.id())
            && let Some(p) = n.place()
            && let Some(entry) = kinds.get(&name)
            && let Some((make, top)) = made(live, h, None, 1)
        {
            let thing = Thing {
                id: n.id(),
                make,
                top,
                doors: doors(entry),
            };
            // One that another line hauls stands nowhere: where it was put down last says nothing of where it is.
            let says = || Calls::read(n.fields().get(&F_CALLS)?)?.behind;
            let behind = of(n.id()).or_else(says);
            let at = [p.position.x, p.position.z];
            hauled.push((name, at, behind, thing));
        }
    }
    for (h, entry, section) in lines {
        let Some(n) = node(h) else { continue };
        let Some(at) = n.place().map(|p| [p.position.x, p.position.z]) else {
            continue;
        };
        let Some((make, top)) = made(live, h, section.turn, section.speed) else {
            continue;
        };
        // The nearest way under it.
        let way = ways
            .iter()
            .filter(|(k, _)| section.along.contains(k))
            .map(|(_, d)| (lines::off(&d.line, at), d))
            .filter(|(off, d)| *off <= d.width / 2 + lines::OFF)
            .min_by_key(|(off, _)| *off)
            .map(|(_, d)| d.clone());
        // Of its stops only those about its way: another line's are none of its own.
        let reach = make.half[0] + make.middle[0].abs() + lines::BESIDE;
        let near = |p: Xz, reach: i64| {
            let way = way.as_ref();
            way.is_some_and(|d| lines::off(&d.line, p) <= reach + d.width / 2)
        };
        let told = (on.told)(n.id());
        let behind = hauled.iter().filter(|(k, p, of, _)| {
            told && section.hauls.contains(k)
                && of.is_none_or(|line| line == n.id())
                && near(*p, lines::OFF)
        });
        let behind: Vec<Thing> = behind.map(|(.., t)| t.clone()).collect();
        // Beside the widest of them.
        let widest = behind
            .iter()
            .map(|t| t.make.half[0] + t.make.middle[0].abs() + lines::BESIDE);
        let reach = widest.fold(reach, i64::max);
        let stops = stops
            .iter()
            .filter(|(k, _, p)| section.calls_at.contains(k) && near(*p, reach))
            .map(|(_, id, p)| (*id, *p))
            .collect();
        let itself = Thing {
            id: n.id(),
            make,
            top,
            doors: doors(entry),
        };
        let found = Found {
            section,
            things: [itself].into_iter().chain(behind).collect(),
            way,
            stops,
        };
        out.insert(n.id(), found);
    }
    out
}

/// The stops of the line `c`, as the slots keep them: each one's station, its thing and that thing's place.
pub(crate) fn stops_of(live: &Tree, c: &Calls) -> Vec<(usize, Id, Vec3)> {
    let place = |id: Id| Some(live.node(live.handle(id)?)?.place()?.position);
    (c.calls.iter())
        .filter_map(|c| Some((c.station, c.stop, place(c.stop)?)))
        .collect()
}

/// Where the node `thing` is placed, in its parent's frame.
fn placed(live: &Tree, thing: Id) -> R<(Placed, Pose)> {
    let gone = || refusal("not-a-carrier", show(thing));
    let n = (live.handle(thing).and_then(|h| live.node(h))).ok_or_else(gone)?;
    let p = n.place().ok_or_else(gone)?;
    let front = p.orientation.rotate(Vec3::new(0, 0, 1_000_000));
    let front = front.map_err(|e| refusal("not-a-carrier", format!("its turn: {e:?}")))?;
    let pose = Pose {
        at: [p.position.x, p.position.z],
        yaw: yaw_toward(front.x, front.z, 0).unwrap_or(0),
    };
    Ok((
        Placed {
            frame: Frame {
                node: n.parent().ok_or_else(gone)?,
                slot: n.slot(),
            },
            position: p.position,
            orientation: p.orientation,
            support: p.support,
        },
        pose,
    ))
}

/// The way a thing faces that is turned to `yaw`, millidegrees.
fn facing(yaw: i64) -> R<Quat> {
    Quat::from_yaw_mdeg(yaw).map_err(|e| refusal("not-a-carrier", format!("its turn: {e:?}")))
}

/// `thing` put down there, facing so, on the ground it goes over: one change, whoever sits in it with it.
fn put_down(live: &Tree, thing: Id, (at, orientation): Put) -> R<Change> {
    let (was, _) = placed(live, thing)?;
    Ok(Change::Reparent {
        node: thing,
        from: was.frame,
        pose: Placed {
            frame: was.frame,
            position: at,
            orientation,
            support: Support::Surface {
                surface: was.frame.node,
                height: 0,
            },
        },
    })
}

/// What the tree has of the line of `thing`: its course, what is said of it, and where it stands.
fn written(live: &Tree, thing: Id) -> (Option<Course>, Option<Calls>, Put) {
    let node = live.handle(thing).and_then(|h| live.node(h));
    let field = |f: u64| node.as_ref().and_then(|n| n.fields().get(&f));
    let place = node.as_ref().and_then(|n| n.place());
    (
        field(F_COURSE).and_then(Course::read),
        field(F_CALLS).and_then(Calls::read),
        place.map_or((Vec3::ZERO, Quat::IDENTITY), |p| {
            (p.position, p.orientation)
        }),
    )
}

/// What the tree says goes on a line, each with what is said of it: of the things that stand on the open ground.
fn said_of(live: &Tree, ground: Id) -> Vec<(Id, Calls)> {
    let on_ground = live
        .handle(ground)
        .and_then(|h| live.children(h))
        .unwrap_or(&[]);
    let on = on_ground.iter().filter_map(|&h| live.node(h));
    on.filter_map(|n| Some((n.id(), Calls::read(n.fields().get(&F_CALLS)?)?)))
        .filter(|(_, c)| !c.calls.is_empty())
        .collect()
}

impl Kept {
    /// What is hauled by `thing` on `course` as the tree has it: each on a course of its own, that is its, and calls as often
    /// as the first, `calls` times a lap.
    fn hauled(on: &On<'_>, thing: Id, course: &Course, speed: i64, calls: usize) -> Vec<Behind> {
        let mut out = Vec::new();
        for (id, said) in said_of(on.live, on.town.ground) {
            let (Some(own), _, put) = written(on.live, id) else {
                continue;
            };
            let h = on.live.handle(id).filter(|_| said.behind == Some(thing));
            let one = h
                .and_then(|h| made(on.live, h, None, speed))
                .map(|(make, top)| Thing {
                    id,
                    make,
                    top,
                    doors: Vec::new(),
                });
            if (own.t0, own.going.clock, said.calls.len()) != (course.t0, course.going.clock, calls)
            {
                continue;
            }
            let stations = said.calls.iter().map(|c| c.station).collect();
            out.extend(one.and_then(|t| Behind::new(&t, speed, own, stations, put).ok()));
        }
        out
    }

    /// The line of `thing` as the log has it, when it runs one: its course and its calls. Laid again when that is not what
    /// stands in the world now.
    fn restored(on: &On<'_>, slots: &mut Slots, thing: Id, found: Option<Found>) -> Kept {
        let waits = found.as_ref().map_or(0, |f| f.section.waits);
        let (course, said, put) = written(on.live, thing);
        let mut kept = Kept {
            found,
            under: None,
            lay: true,
            said: Calls::default(),
            put,
            others: Vec::new(),
            hauls: Vec::new(),
            wrote: None,
            draws: Vec::new(),
            rest: Micros::MIN,
            turning: Micros::MIN,
        };
        slots.stands(thing);
        kept.others = kept.left_out(on.live);
        let Some(said) = said else {
            return kept;
        };
        if let Some(course) = course
            && !said.calls.is_empty()
        {
            let stands = course.going.clock.is_some_and(|c| c.to == 0);
            let same = kept.found.as_ref().and_then(|f| f.lay(on, thing).ok());
            let calls = said.calls.iter().map(|c| Call {
                station: c.station,
                stop: 0,
            });
            // At a stop it waits for one who gets on or off, or walks to it; else it is held by what is before it, there
            // or between two stops.
            let since = course.going.clock.map_or(on.now, |c| c.since);
            // Or for nobody, and somebody to drive it.
            let alone = said.alone.is_some() && said.at.is_some() && stands;
            let waited = said.waits.filter(|_| !alone);
            let boards = waited.filter(|_| said.at.is_some()).and_then(|w| {
                let crossing = slots.unsettled(thing).map(|who| (who, None));
                let walks = w.1.map(|until| (w.0.unwrap_or(thing), Some(until)));
                walks.or(crossing)
            });
            let line = Line {
                calls: calls.collect(),
                at: said.at,
                waiting: boards.map(|(who, _)| who),
                walks: boards.is_some_and(|(_, until)| until.is_some()),
                until: boards.map(|(_, until)| until.unwrap_or(since.saturating_add(waits))),
                alone: said.alone.is_some(),
                stands: alone,
                wake: Micros::MIN,
            };
            // One whose entry says no line any more brakes as what it was.
            let make = match &kept.found {
                Some(f) => Some((f.things[0].make.clone(), f.things[0].top)),
                None => (on.live.handle(thing)).and_then(|h| made(on.live, h, None, course.speed)),
            };
            let speed = make.as_ref().map_or(course.speed, |(m, _)| m.speed);
            let behind = Kept::hauled(on, thing, &course, speed, said.calls.len());
            let as_laid = same.is_some_and(|(laid, calls)| {
                let own = |b: &lines::Behind| {
                    let id = kept.found.as_ref().map(|f| f.things[b.car].id);
                    let is =
                        |k: &Behind| Some(k.thing) == id && k.course.stations == b.course.stations;
                    behind.iter().any(is)
                };
                laid.course.stations == course.stations
                    && calls == said.calls
                    && laid.behind.len() == behind.len()
                    && laid.behind.iter().all(own)
            });
            if let Some((make, top)) = make
                && let Ok(mut under) = Under::new(course, line, make, top, behind)
                && under.offers(on, slots, thing, &said, (put, waits)).is_ok()
            {
                // It stood for this one, between two stops put down there or not yet. Whether its way is free is asked
                // anew, half a second long.
                under.held = waited
                    .filter(|_| boards.is_none())
                    .map(|(who, until)| Held {
                        down: said.at.is_none() && until.is_none(),
                        ..Held::by(who.unwrap_or(thing), on.now)
                    });
                for id in under.all(thing) {
                    slots.shuts(id, under.line.until);
                    slots.stays(id, under.line.alone);
                }
                kept.hauls = under.behind.iter().map(|b| b.thing).collect();
                kept.under = Some(under);
                // One that was braking to be laid again when the world closed is.
                kept.lay = !as_laid || (stands && said.waits.is_none());
            }
        }
        kept.said = said;
        kept.others = kept.left_out(on.live);
        kept
    }

    /// Whether the tree has what is kept of it, and `with` for its course.
    fn stands_written(&self, live: &Tree, thing: Id, with: Option<&Course>) -> bool {
        let (course, said, put) = written(live, thing);
        let behind = self.under.iter().flat_map(|u| &u.behind);
        course.as_ref() == with
            && said.unwrap_or_default() == self.said
            && put == self.put
            && behind
                .into_iter()
                .all(|b| written(live, b.thing).2 == b.put)
    }

    /// Where those that it would haul stand that it does not.
    fn left_out(&self, live: &Tree) -> Vec<(Id, Put)> {
        let goes = |id: Id| {
            self.under
                .iter()
                .any(|u| u.behind.iter().any(|b| b.thing == id))
        };
        let things = self.found.iter().flat_map(|f| f.things.iter().skip(1));
        things
            .filter(|t| !goes(t.id))
            .map(|t| (t.id, written(live, t.id).2))
            .collect()
    }
}

/// What solid thing stands where `thing`, made so and so high, is drawn over `way` to its line: none of `all`, that are
/// drawn with it.
fn between(
    on: &On<'_>,
    all: &[Id],
    (thing, make, top): (Id, &Make, i64),
    way: &Swept,
) -> Option<Option<Id>> {
    let [lo, hi] = way.bounds;
    let boxes = on.town.boxes_near([lo[0], lo[1], hi[0], hi[1]], thing);
    let boxes: Vec<(Id, &Solid)> = boxes.filter(|(id, _)| !all.contains(id)).collect();
    let tops = on.town.open_ground().and_then(|(_, tops)| tops);
    let own = placed(on.live, thing).map_or(0, |(p, _)| p.position.y);
    let height = |p: Xz| {
        tops.as_ref()
            .and_then(|t| t.height_at(p[0], p[1]))
            .unwrap_or(own)
    };
    let met = lines::blocked(make, way, &boxes, top, height);
    met.map(|(_, whose)| Some(whose))
}

impl Found {
    /// Whether a line laid from this that hauls `hauls` is laid from `other` too: what it could haul besides is not asked.
    fn same(&self, other: &Found, hauls: &[Id]) -> bool {
        let own = |f: &Found| -> Vec<Thing> {
            let all = f.things.iter().enumerate();
            let all = all.filter(|(k, t)| *k == 0 || hauls.contains(&t.id));
            all.map(|(_, t)| t.clone()).collect()
        };
        (&self.section, &self.way, &self.stops) == (&other.section, &other.way, &other.stops)
            && own(self) == own(other)
    }

    /// The line laid from this: its course from its first call, and its calls as they are said.
    fn lay(&self, on: &On<'_>, thing: Id) -> R<(lines::Laid, Vec<Said>)> {
        let Some(way) = &self.way else {
            return Err(refusal(
                lines::NO_WAY,
                format!(
                    "no way it goes along ({}) lies under {}",
                    self.section.along.join(", "),
                    show(thing)
                ),
            ));
        };
        let own = placed(on.live, thing)?.0.position.y;
        let tops = on.town.open_ground().and_then(|(_, tops)| tops);
        let height = |p: Xz| {
            tops.as_ref()
                .and_then(|t| t.height_at(p[0], p[1]))
                .unwrap_or(own)
        };
        let at: Vec<Xz> = self.stops.iter().map(|(_, p)| *p).collect();
        let car = |t: &Thing| -> R<Car> {
            Ok(Car {
                make: t.make.clone(),
                at: placed(on.live, t.id)?.1,
                doors: t.doors.clone(),
            })
        };
        let cars = self.things.iter().map(car).collect::<R<Vec<Car>>>()?;
        let laid = lines::lay(&self.section, &cars, way, &at, height)?;
        let calls = laid.calls.iter().map(|c| Said {
            station: c.station,
            stop: self.stops[c.stop].0,
        });
        let calls = calls.collect();
        Ok((laid, calls))
    }
}

impl Lines {
    /// A creator's edit was committed: what the lines are laid from is read again at the next tick.
    pub fn edited(&mut self) {
        self.read = false;
    }

    /// The lines' part of a tick: each one's changes, one entry a thing. `coming`: the first body that walks to a place of
    /// a thing it was given.
    pub fn tick(
        &mut self,
        on: &On<'_>,
        slots: &mut Slots,
        coming: &dyn Fn(Id) -> Option<Id>,
    ) -> Vec<Effect> {
        self.down.clear();
        self.now = on.now;
        if !std::mem::replace(&mut self.read, true) {
            self.read_again(on, slots);
        }
        let mut out = self.leave(on, slots);
        // Which line each of them is hauled on, as the lines are laid one after the other.
        let hauled = |(&line, k): (&Id, &Kept)| -> Vec<(Id, Id)> {
            k.hauls.iter().map(|&thing| (thing, line)).collect()
        };
        let mut on_line: BTreeMap<Id, Id> = self.kept.iter().flat_map(hauled).collect();
        for (&thing, kept) in &mut self.kept {
            if let Some(with) = kept.wrote.take()
                && !kept.stands_written(on.live, thing, with.as_ref())
            {
                eprintln!("worldd: what the line of {} wrote was refused", show(thing));
                *kept = Kept::restored(on, slots, thing, kept.found.take());
                kept.rest = on.now + 1_000_000;
            }
            if let Some(u) = &mut kept.under {
                u.reads(on, thing);
            }
            // Most ticks: nothing to lay and nothing due.
            let asks = |u: &Under| on.now >= u.line.wake || u.unwritten || u.held.is_some();
            let due = kept.lay
                || kept.under.as_ref().is_some_and(asks)
                || kept.turns(slots, on.gone, thing);
            if !due || on.now < kept.rest {
                continue;
            }
            let hauls = |k: &Kept| -> Vec<Id> {
                let all = k.under.iter().flat_map(|u| &u.behind);
                all.map(|b| b.thing).collect()
            };
            let had = hauls(kept);
            if let Some(f) = kept.found.as_mut().filter(|_| kept.under.is_none()) {
                let free = |id: Id| on_line.get(&id).is_none_or(|line| *line == thing);
                f.things.retain(|t| free(t.id));
                // One that is let go now stands where the world shows it next.
                if f.things.iter().any(|t| self.strays.contains_key(&t.id)) {
                    continue;
                }
            }
            let changes = kept.tick(on, slots, thing, coming);
            let held = on_line.len();
            on_line.retain(|id, line| *line != thing || kept.hauls.contains(id));
            // One that has come free may be hauled by another.
            self.read &= on_line.len() == held;
            on_line.extend(kept.hauls.iter().map(|&id| (id, thing)));
            // What it hauls no more stands where it was put down: the walkers, and whatever goes on a line, learn of it.
            let has = hauls(kept);
            self.left.extend(had.iter().filter(|id| !has.contains(id)));
            let with = || kept.under.as_ref().map(|u| u.course.clone());
            let written = changes.and_then(|all| {
                let one = |(id, c)| entry(on.live, id, c, on.now, Cause::World, Actor::World);
                let down = |c: &Change| match c {
                    Change::Reparent { node, .. } => Some(*node),
                    _ => None,
                };
                let down: Vec<Id> = all.values().flatten().filter_map(down).collect();
                Ok((down, all.into_iter().map(one).collect::<R<Vec<Effect>>>()?))
            });
            match written {
                Ok((_, all)) if all.is_empty() => (),
                Ok((down, all)) => {
                    kept.wrote = Some(with());
                    self.down.extend(down);
                    out.extend(all);
                }
                Err(r) => {
                    eprintln!("worldd: the line of {} is left as it is: {r}", show(thing));
                    kept.wrote = Some(with());
                    kept.lay = false;
                    kept.rest = on.now + 1_000_000;
                }
            }
        }
        out
    }

    /// The line `thing` goes on: its own, or that of the one that hauls it.
    pub(crate) fn of(&self, thing: Id) -> Option<Id> {
        let goes = |k: &Kept| k.found.is_some() || k.under.is_some();
        if self.kept.get(&thing).is_some_and(goes) {
            return Some(thing);
        }
        let hauls = |(id, k): (&Id, &Kept)| k.hauls.contains(&thing).then_some(*id);
        self.kept.iter().find_map(hauls)
    }

    /// Whether none is under way or asks for the ground to its way.
    pub fn is_empty(&self) -> bool {
        self.kept
            .values()
            .all(|k| k.under.is_none() && k.draws.is_empty())
    }

    /// The things to be drawn onto their ways, each with the ground it goes over there: whoever knows the bodies, the
    /// loads and what is booked [answers](Lines::answer) before the tick.
    pub(crate) fn asked(&self) -> Vec<(Id, Swept)> {
        let asks = self.kept.values().flat_map(|k| &k.draws);
        asks.map(|d| (d.thing, d.way.clone())).collect()
    }

    pub(crate) fn answer(&mut self, thing: Id, met: Met) {
        let mut asks = self.kept.values_mut().flat_map(|k| &mut k.draws);
        if let Some(d) = asks.find(|d| d.thing == thing) {
            d.met = Some(met);
        }
    }

    /// Whether two of them come so near each other on their ways that one could stand in the other's: asleep each goes by
    /// its course alone, so the world stays awake for them. It is asked once a second, and worked out again only when the
    /// ways are others than they were then, whatever changed them.
    fn meet(&self) -> bool {
        let way = |(going, _): (&Moving, i64)| {
            let legs = going.table.legs.iter().filter(|l| l.stop.is_none());
            let line: Vec<Xz> = legs
                .flat_map(|l| [[l.from.x, l.from.z], [l.to.x, l.to.z]])
                .collect();
            (line, going.make.reach())
        };
        let ways: Vec<Vec<Way>> = (self.under_way())
            .map(|(_, u)| u.goings().map(way).collect())
            .collect();
        let mut last = self.met.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, meet)) = last.as_ref().filter(|(of, _)| *of == ways) {
            return *meet;
        }
        let meet = ways.iter().enumerate().any(|(k, own)| {
            let mut others = ways[k + 1..].iter().flatten();
            others.any(|b| own.iter().any(|a| come_near(a, b)))
        });
        *last = Some((ways, meet));
        meet
    }

    fn under_way(&self) -> impl Iterator<Item = (Id, &Under)> {
        self.kept
            .iter()
            .filter_map(|(&id, k)| Some((id, k.under.as_ref()?)))
    }

    /// Each one, and all it hauls, and whether somebody is about where it is: always, for one that runs no line and stands.
    pub(crate) fn comes_and_goes(&self) -> impl Iterator<Item = (Id, bool)> + '_ {
        let all = self.kept.iter().flat_map(|(&id, k)| {
            let near = k.under.as_ref().is_none_or(|u| u.near);
            let behind = k.under.iter().flat_map(|u| &u.behind).map(|b| b.thing);
            [id].into_iter().chain(behind).map(move |id| (id, near))
        });
        all.chain(self.left.iter().map(|&id| (id, true)))
    }

    /// Where each one under way is at `at`, and how far about there anything has to be for it to matter now, µm; as often as
    /// it is things one behind the other.
    pub(crate) fn about(&self, at: Micros) -> Vec<(Id, Xz, i64)> {
        let all = self
            .under_way()
            .flat_map(|(id, u)| u.about(at).map(move |(p, far)| (id, p, far)));
        all.collect()
    }

    /// The line of `thing` for its step, taken out from among the others, until it is given back.
    pub(crate) fn take(&mut self, thing: Id) -> Option<Under> {
        self.kept.get_mut(&thing)?.under.take()
    }

    pub(crate) fn give(&mut self, thing: Id, under: Under) {
        if let Some(k) = self.kept.get_mut(&thing) {
            k.under = Some(under);
        }
    }

    /// Whether `thing` is hauled on the line of `first`.
    pub(crate) fn hauls(&self, first: Id, thing: Id) -> bool {
        let kept = self.kept.get(&first);
        kept.is_some_and(|k| k.hauls.contains(&thing))
    }

    /// The ground each one has booked at `at`: of those with somebody near, or of those that could come between the two
    /// corners `about`.
    pub(crate) fn booked(&self, at: Micros, about: Option<[Xz; 2]>) -> Vec<(Id, Swept)> {
        let asked = |u: &Under| match about {
            None => u.near,
            Some([lo, hi]) => {
                let meets = |(p, far): (Xz, i64)| {
                    (0..2).all(|k| p[k] + far >= lo[k] && p[k] - far <= hi[k])
                };
                u.about(at).any(meets)
            }
        };
        self.under_way()
            .filter(|(_, u)| asked(u))
            .flat_map(|(id, u)| {
                u.over(u.going.span(at))
                    .into_iter()
                    .map(move |(_, s)| (id, s))
            })
            .collect()
    }

    /// The ground each one with somebody near has booked at `at`, as walkers keep off it: with how much farther than from
    /// that one alone, µm ([`Under::kept_off`]).
    pub(crate) fn kept_off(&self, at: Micros) -> Vec<(Id, Swept, i64)> {
        let near = self.under_way().filter(|(_, u)| u.near);
        near.flat_map(|(id, u)| {
            let ways = u.kept_off(u.going.span(at));
            ways.into_iter().map(move |(s, more)| (id, s, more))
        })
        .collect()
    }

    /// The ground the line of `thing` goes over next at full speed, as walkers keep off it, and whether it stands before
    /// that for somebody or something. None at a stop, and where it runs no line.
    pub(crate) fn wants(&self, thing: Id, at: Micros) -> Option<(bool, Vec<(Swept, i64)>)> {
        let u = self.kept.get(&thing)?.under.as_ref()?;
        let phase = u.going.span(at)[0];
        if u.line.waiting.is_some() || u.stand(phase).is_some() {
            return None;
        }
        let stands = u.held.is_some() && u.stood().is_some_and(|stood| at >= stood);
        Some((stands, u.kept_off(u.going.wants(phase))))
    }

    /// The place `thing` is driven from, where nobody drives it now; none of one that goes by itself, or runs no line.
    pub(crate) fn alone(&self, thing: Id) -> Option<u64> {
        self.kept.get(&thing)?.said.alone
    }

    /// Whether the thing that `body` sits in, where that is driven from, stands at a stop for want of a driver by now: that
    /// place can be given to somebody else there. None for a body that has no such place. Before the lines are read, as a
    /// world starts, that is not known of anybody who sits in a thing: not yet, so that they are asked about again.
    pub(crate) fn wheel_idle(&self, slots: &Slots, body: Id) -> Option<bool> {
        let thing = slots.held_by(body)?;
        if !self.read {
            return Some(false);
        }
        let kept = self.kept.get(&thing)?;
        let place = kept.found.as_ref()?.section.driver?;
        let (who, _) = slots.in_place(thing, place)?;
        (who == body).then(|| kept.under.as_ref().is_some_and(|u| u.line.stands))
    }

    /// Until when at most `thing` keeps whoever stands at `q` from going on: where it stands for somebody, as long as it
    /// says so itself, else until it and all it hauls are farther than `room` from there, its stand at a stop with it.
    /// None where it knows of no end.
    pub(crate) fn gone_by(&self, thing: Id, at: Micros, q: Xz, room: i64) -> Option<Micros> {
        let k = self.kept.get(&thing)?;
        let u = k.under.as_ref()?;
        if u.stood().is_some() {
            return k.said.waits.and_then(|(_, until)| until);
        }
        let phase = u.going.span(at)[0];
        // Each of them by itself, and the last to have gone. A narrower one behind a wider is in the way as well: whoever
        // steps up to it stands before it again.
        let wide = u.goings().map(|(g, _)| g.make.half[0]).max().unwrap_or(0);
        let gone = |(going, _): (&Moving, i64)| {
            let ways = laps(going, [phase, phase + STANDS + STANDS]);
            let poses =
                (ways.iter()).flat_map(|(from, w)| w.poses().map(move |(t, p)| (from + t, p)));
            while_near(&going.make, poses, q, room + wide - going.make.half[0])
        };
        let near = u.goings().filter_map(gone).max()?;
        Some(at + near - phase + u.going.late(at))
    }

    /// Whether the world has to stay awake for its lines, found out once a second of its time: while one has something to do,
    /// or could come to what stands on its way. `standing`: every body that stands on the ground, and the room about it.
    /// With nobody and nothing on its way a line goes by its course alone, and is found where that has it.
    pub(crate) fn awake(
        &self,
        slots: &Slots,
        gone: &dyn Fn(Id, Micros) -> bool,
        standing: &dyn Fn(Micros) -> Vec<(Xz, i64)>,
    ) -> bool {
        // One that is being let go, first.
        if self.kept.is_empty() || !self.strays.is_empty() {
            return !self.strays.is_empty();
        }
        // One that somebody has begun to drive, or that nobody drives any more, and one that goes to the stop it is to stand
        // at: asleep it would go on past it.
        let gone = |who: Id| gone(who, self.now);
        let turns = |(id, k): (&Id, &Kept)| k.turns(slots, &gone, *id) || k.goes_alone();
        if self.kept.iter().any(turns) {
            return true;
        }
        let now = self.now;
        let mut last = self.awake.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, awake)) = *last
            && (0..1_000_000).contains(&(now - at))
        {
            return awake;
        }
        let awake = self.kept.values().any(|k| k.awake(&|| standing(now))) || self.meet();
        *last = Some((now, awake));
        awake
    }

    /// Whether what the last tick wrote puts `thing` down with its riders in it, where they stay.
    pub fn puts_down(&self, thing: Id) -> bool {
        self.down.contains(&thing)
    }

    /// Reads what every line is laid from: a new one is to be laid, one whose way, stops or own things changed again.
    fn read_again(&mut self, on: &On<'_>, slots: &mut Slots) {
        let mut found = find(on, &|thing| self.of(thing));
        let strays = &mut self.strays;
        self.kept.retain(|thing, kept| {
            if on.live.handle(*thing).is_none() {
                slots.stands(*thing);
                return false;
            }
            let now = found.remove(thing);
            kept.lay |= match (&kept.found, &now) {
                (Some(was), Some(now)) => !was.same(now, &kept.hauls),
                (was, now) => was.is_some() != now.is_some(),
            };
            kept.found = now;
            // A creator put it elsewhere, or turned it where it stands: it is on no way any more, and is laid anew.
            let put = written(on.live, *thing).2;
            let mut turning = turned(&kept.put, &put);
            if kept.put != put {
                kept.put = put;
                kept.under = None;
                kept.lay = true;
                slots.stands(*thing);
                slots.moved_in_use(*thing);
            }
            // The same of one that it hauls: it goes on without it.
            if let Some(u) = &mut kept.under {
                let was = u.behind.len();
                u.behind.retain(|b| {
                    let there = on.live.handle(b.thing).is_some();
                    let now = written(on.live, b.thing).2;
                    let moved = there && now != b.put;
                    if moved {
                        turning |= turned(&b.put, &now);
                        let stray = Stray { moved, wrote: None };
                        strays.insert(b.thing, stray);
                    }
                    there && !moved
                });
                kept.lay |= u.behind.len() != was;
                kept.hauls = u.behind.iter().map(|b| b.thing).collect();
            }
            // One that it could haul has come, stands elsewhere or faces another way.
            let others = kept.left_out(on.live);
            kept.lay |= others.iter().any(|o| !kept.others.contains(o));
            let was = |id: Id| kept.others.iter().find(|o| o.0 == id);
            turning |= (others.iter()).any(|(id, now)| was(*id).is_some_and(|w| turned(&w.1, now)));
            if turning {
                kept.turning = on.now + TURNING;
            }
            kept.others = others;
            true
        });
        for (thing, f) in found {
            let kept = Kept::restored(on, slots, thing, Some(f));
            self.kept.insert(thing, kept);
        }
        // Whatever says it goes on a line that no line has: one whose entry has none any more, or whose first is gone. Those
        // that go behind another after all that do not: what one of these hauls is its own again.
        let mut said = said_of(on.live, on.town.ground);
        said.sort_by_key(|(_, c)| c.behind.is_some());
        for (thing, said) in said {
            let goes = |(id, k): (&Id, &Kept)| {
                let hauls = k.under.iter().flat_map(|u| &u.behind);
                *id == thing || hauls.into_iter().any(|b| b.thing == thing)
            };
            if self.kept.iter().any(goes) || self.strays.contains_key(&thing) {
                continue;
            }
            if said.behind.is_some() {
                let stray = Stray {
                    moved: false,
                    wrote: None,
                };
                self.strays.insert(thing, stray);
            } else {
                let kept = Kept::restored(on, slots, thing, None);
                self.kept.insert(thing, kept);
            }
        }
    }

    /// Lets go of what no line hauls any more: each is put down where its course has it, but for one a creator put
    /// elsewhere, and stands there as any thing does.
    fn leave(&mut self, on: &On<'_>, slots: &mut Slots) -> Vec<Effect> {
        let mut out = Vec::new();
        let hauled = |id: Id| {
            let mut all = self
                .kept
                .values()
                .flat_map(|k| &k.under)
                .flat_map(|u| &u.behind);
            all.any(|b| b.thing == id)
        };
        self.left
            .retain(|&thing| on.live.handle(thing).is_some() && !hauled(thing));
        let mut strays = std::mem::take(&mut self.strays);
        let all = strays.len();
        strays.retain(|&thing, _| {
            let (course, said, _) = written(on.live, thing);
            let says = course.is_some() || said.is_some_and(|c| !c.calls.is_empty());
            on.live.handle(thing).is_some() && says
        });
        // One that has come free may be hauled by another.
        self.read &= strays.len() == all;
        for (&thing, stray) in &mut strays {
            if stray.wrote.is_some_and(|at| on.now - at < 1_000_000) {
                continue;
            }
            if stray.wrote.replace(on.now).is_some() {
                eprintln!("worldd: letting go of {} was refused", show(thing));
            }
            self.left.insert(thing);
            let there = |c: Course| -> R<Change> {
                let (at, yaw, _) = stands_at(&c.load()?, on.now)?;
                put_down(on.live, thing, (at, facing(yaw)?))
            };
            let course = written(on.live, thing).0.filter(|_| !stray.moved);
            let mut changes: Vec<Change> = course.and_then(|c| there(c).ok()).into_iter().collect();
            if changes.is_empty() {
                slots.stands(thing);
                slots.moved_in_use(thing);
            } else {
                self.down.insert(thing);
                slots.puts_down(thing);
            }
            changes.push(set(thing, F_COURSE, Value::Map(BTreeMap::new())));
            changes.push(set(thing, F_CALLS, Calls::default().to_value()));
            match entry(on.live, thing, changes, on.now, Cause::World, Actor::World) {
                Ok(e) => out.push(e),
                Err(r) => eprintln!("worldd: {} is left on its course: {r}", show(thing)),
            }
        }
        self.strays = strays;
        out
    }
}

impl Kept {
    /// Whether somebody has begun to drive it since that was asked last, or nobody drives it any more.
    fn turns(&self, slots: &Slots, gone: &dyn Fn(Id) -> bool, thing: Id) -> bool {
        let (Some(u), Some(f)) = (&self.under, &self.found) else {
            return false;
        };
        !self.lay && driven(&f.section, slots, gone, thing) == u.line.alone
    }

    /// Whether it goes to its next stop with nobody driving it, to stand there.
    fn goes_alone(&self) -> bool {
        let goes = |u: &Under| u.line.alone && !u.line.stands && u.stood().is_none();
        self.under.as_ref().is_some_and(goes)
    }

    /// Whether it has something to do, or could come to what stands on its way ([`Lines::awake`]).
    fn awake(&self, standing: &dyn Fn() -> Vec<(Xz, i64)>) -> bool {
        let Some(u) = &self.under else {
            return self.lay;
        };
        if self.lay || u.unwritten || u.line.waiting.is_some() {
            return true;
        }
        if u.line.stands {
            return false;
        }
        if u.stood().is_some() {
            // Put down, or at a stop, it stays there for as long as what is in its way does.
            let stays = |h: Held| h.asked && h.free.is_none() && (h.down || self.said.at.is_some());
            return !u.held.is_some_and(stays);
        }
        if u.wall.is_some() || u.read[1] - u.read[0] < u.table().period {
            return true;
        }
        let on = |going: &Moving, p: Xz, r: i64| {
            let far = going.make.reach();
            let legs = going.table.legs.iter().filter(|l| l.stop.is_none());
            let mut near = legs.filter(|l| {
                let line = [[l.from.x, l.from.z], [l.to.x, l.to.z]];
                lines::off(&line, p) < far + r
            });
            near.any(|l| {
                going
                    .over([l.start, l.start + l.dur])
                    .nearer(p, r)
                    .is_some()
            })
        };
        let standing = standing();
        u.goings()
            .any(|(going, _)| standing.iter().any(|&(p, r)| on(going, p, r)))
    }

    /// What is said of it now, and of each it hauls, when it is not what was said last.
    fn says(&mut self, thing: Id, said: Calls, out: &mut Changes) {
        if self.said == said {
            return;
        }
        self.said = said;
        let mut say = |id: Id, said: &Calls| {
            out.entry(id)
                .or_default()
                .push(set(id, F_CALLS, said.to_value()));
        };
        say(thing, &self.said);
        for b in self.under.iter().flat_map(|u| &u.behind) {
            say(b.thing, &b.says(thing, &self.said));
        }
    }

    fn tick(
        &mut self,
        on: &On<'_>,
        slots: &mut Slots,
        thing: Id,
        coming: &dyn Fn(Id) -> Option<Id>,
    ) -> R<Changes> {
        match (self.under.is_some(), self.lay) {
            (false, true) => self.begins(on, slots, thing),
            (true, true) => self.ends(on, slots, thing),
            (true, false) => self.goes(on, slots, thing, coming),
            (false, false) => Ok(Changes::new()),
        }
    }

    /// Lays the line of a thing that stands, and sets it going from where it stands; says why not when it cannot be.
    fn begins(&mut self, on: &On<'_>, slots: &mut Slots, thing: Id) -> R<Changes> {
        // Not under somebody who is getting on or off, and not before its places have followed it here.
        let settled = |slots: &Slots, id: Id| slots.unsettled(id).is_none() && !slots.follows(id);
        if !settled(slots, thing) {
            return Ok(Changes::new());
        }
        // A course it was left on goes with the line it had.
        let ends = |out: &mut Changes| {
            if written(on.live, thing).0.is_some() {
                let none = set(thing, F_COURSE, Value::Map(BTreeMap::new()));
                out.entry(thing).or_default().push(none);
            }
        };
        let (mut out, mut again) = (Changes::new(), false);
        let (draws, turning) = (std::mem::take(&mut self.draws), self.turning);
        let Some(found) = &self.found else {
            self.lay = false;
            self.hauls.clear();
            ends(&mut out);
            self.says(thing, Calls::default(), &mut out);
            return Ok(out);
        };
        let laid = found.lay(on, thing).and_then(|(laid, calls)| {
            // With somebody in any of them it goes on from where it stands. One with somebody in it is moved nowhere, and
            // turned back by a step at most; one that nobody is in is drawn onto its way whoever is in the others.
            let all = || {
                [thing]
                    .into_iter()
                    .chain(laid.behind.iter().map(|b| found.things[b.car].id))
            };
            let aboard = all().any(|id| slots.holder(id).is_some());
            let ready = all().all(|id| settled(slots, id));
            let (_, here) = placed(on.live, thing)?;
            let at_stop = if aboard { AS_ONE.0 } else { lines::MEET };
            let first = &found.things[0];
            let course = lines::begun(&laid, &first.make, here, at_stop, on.now)?;
            let mut behind = Vec::new();
            for (own, b) in laid.follow(&course).into_iter().zip(&laid.behind) {
                let of = &found.things[b.car];
                let put = written(on.live, of.id).2;
                behind.push(Behind::new(
                    of,
                    first.make.speed,
                    own,
                    b.stations.clone(),
                    put,
                )?);
            }
            let mut line = Line::new(laid.calls);
            line.drives(driven(&found.section, slots, on.gone, thing));
            let under = Under::new(course, line, first.make.clone(), first.top, behind)?;
            // Where each stands, and where it is to stand.
            let (mut to, mut asks) = (Vec::new(), Vec::new());
            for (id, (going, top)) in under.all(thing).zip(under.goings()) {
                let (at, yaw, _) = stands_at(&going.table, on.now)?;
                let (was, here) = placed(on.live, id)?;
                to.push((id, (was.position, was.orientation), (at, facing(yaw)?)));
                let far = lines::off(&[here.at], [at.x, at.z]);
                let by = turn(yaw, here.yaw).abs();
                if far <= AS_ONE.0 && by <= AS_ONE.1 {
                    continue;
                }
                let off = |why: &str| {
                    let turned = match by > AS_ONE.1 {
                        true => format!(" and turned {} degrees from it", by / 1000),
                        false => String::new(),
                    };
                    let who = match id == thing {
                        true => "it".to_owned(),
                        false => show(id),
                    };
                    let words =
                        format!("{who} stands {} mm off its way{turned}, {why}", far / 1000);
                    refusal(lines::OFF_WAY, words)
                };
                let held = slots.holder(id).is_some();
                if held && (far > AS_ONE.0 || by > A_TURN + AS_ONE.1) {
                    again = true;
                    return Err(off(
                        "with somebody in it: it goes on once they have got off",
                    ));
                }
                if !held && by > AS_ONE.1 && on.now < turning {
                    again = true;
                    return Err(off(
                        "as it was turned there just now: it goes back onto it once it is left so",
                    ));
                }
                let on_way = Pose {
                    at: [at.x, at.z],
                    yaw,
                };
                let way = Swept::drawn(&going.make, here, on_way);
                let known = draws.iter().find(|d| d.thing == id && d.way == way);
                let Some(met) = known.and_then(|d| d.met) else {
                    asks.push(Draw {
                        thing: id,
                        way,
                        met: None,
                    });
                    continue;
                };
                let all: Vec<Id> = under.all(thing).collect();
                let solid = || between(on, &all, (id, &going.make, top), &way);
                if let Some(who) = met.map(|m| m.1).or_else(solid) {
                    let who = match who.filter(|who| (on.told)(*who)) {
                        Some(who) => show(who),
                        None => "somebody or something".to_owned(),
                    };
                    again = true;
                    return Err(off(&format!(
                        "with {who} in between: it goes on once that is free"
                    )));
                }
            }
            Ok((under, calls, to, asks, ready))
        });
        let (mut under, calls, to) = match laid {
            // Somebody is getting on or off one of them: asked again shortly.
            Ok((.., false)) => {
                self.rest = on.now + 500_000;
                return Ok(out);
            }
            Ok((under, calls, to, asks, true)) if asks.is_empty() => (under, calls, to),
            // Drawn there at the next tick, once it is known who is between.
            Ok((_, _, _, asks, true)) => {
                self.draws = asks;
                return Ok(out);
            }
            Err(r) => {
                // Asked again when somebody has got off or gone, or an edit changed something.
                self.lay = again;
                self.rest = on.now + 1_000_000;
                self.others = self.left_out(on.live);
                if !again {
                    self.hauls.clear();
                }
                let fault = Name::new(r.name).map(|n| (n, r.detail));
                let said = Calls {
                    fault,
                    ..Calls::default()
                };
                ends(&mut out);
                self.says(thing, said, &mut out);
                return Ok(out);
            }
        };
        self.lay = false;
        let said = Calls {
            at: None,
            next: under.line.next(under.table(), on.now),
            calls,
            alone: found.section.driver.filter(|_| under.line.alone),
            ..Calls::default()
        };
        under.writes(
            on,
            slots,
            thing,
            &said,
            (self.put, found.section.waits),
            &mut out,
        )?;
        for (id, was, at) in to {
            if was != at {
                let down = put_down(on.live, id, at)?;
                out.entry(id).or_default().push(down);
                slots.puts(id, at.0);
                match under.behind.iter_mut().find(|b| b.thing == id) {
                    Some(b) => b.put = at,
                    None => self.put = at,
                }
            }
        }
        for id in under.all(thing) {
            slots.stays(id, under.line.alone);
        }
        self.hauls = under.behind.iter().map(|b| b.thing).collect();
        self.under = Some(under);
        self.others = self.left_out(on.live);
        // Said of all of them, each at its own stations.
        self.said = Calls::default();
        self.says(thing, said, &mut out);
        Ok(out)
    }

    /// Brings a line whose way or stops changed to a stand on the way it had, puts it down there and takes its course
    /// away: it is laid again from there at a later tick.
    fn ends(&mut self, on: &On<'_>, slots: &mut Slots, thing: Id) -> R<Changes> {
        let mut out = Changes::new();
        let Some(u) = &mut self.under else {
            return Ok(out);
        };
        let (at, yaw, _) = u.here(on.now)?;
        let still = |g: &Moving| stands_at(&g.table, on.now).is_ok_and(|(.., stands)| stands);
        let all_still = u.goings().all(|(g, _)| still(g));
        if !all_still {
            // It may brake already, for what is in its way.
            if !std::mem::replace(&mut u.halts, true) && u.stood().is_none() {
                let over = u.going.within(on.now, Micros::MAX / 4);
                u.clock(on.now, 0, over)?;
            }
            if u.unwritten {
                u.writes(on, slots, thing, &self.said, (self.put, 0), &mut out)?;
            }
            return Ok(out);
        }
        self.put = (at, facing(yaw)?);
        out.entry(thing)
            .or_default()
            .push(put_down(on.live, thing, self.put)?);
        u.puts_behind(on.live, slots, on.now, &mut out)?;
        let all: Vec<Id> = u.all(thing).collect();
        self.under = None;
        self.said = Calls::default();
        for id in all {
            slots.puts_down(id);
            let own = out.entry(id).or_default();
            own.push(set(id, F_COURSE, Value::Map(BTreeMap::new())));
            own.push(set(id, F_CALLS, self.said.to_value()));
        }
        Ok(out)
    }

    /// The tick of a line under way: what it does at a stop, and what it does about what is in its way.
    fn goes(
        &mut self,
        on: &On<'_>,
        slots: &mut Slots,
        thing: Id,
        coming: &dyn Fn(Id) -> Option<Id>,
    ) -> R<Changes> {
        let mut out = Changes::new();
        let (Some(u), Some(found)) = (&mut self.under, &self.found) else {
            return Ok(out);
        };
        let waits = found.section.waits;
        let mut said = self.said.clone();
        let all: Vec<Id> = u.all(thing).collect();
        let unsettled = |slots: &Slots| all.iter().find_map(|id| slots.unsettled(*id));
        let between = u.stand(u.table().phase(on.now)?.0).is_none();
        u.line.drives(driven(&found.section, slots, on.gone, thing));
        // At a stop with nobody to drive it, it stands whatever is in its way or goes out of it.
        if let (Some(held), Some(stood)) = (u.held, u.stood())
            && on.now >= stood
            && (between || !u.line.alone)
        {
            let free = held.free.is_some_and(|f| on.now - f >= CLEAR);
            if free && !between {
                // From here on it waits for whoever gets on no longer than at any stop.
                u.line.until.get_or_insert(on.now.saturating_add(waits));
            }
            if free
                && u.line.waiting.is_none()
                && unsettled(slots).is_none()
                && !all.iter().any(|id| slots.follows(*id))
            {
                u.held = None;
                // From a stop its course speeds up by itself.
                let over = if between { u.going.brakes() } else { 0 };
                u.clock(on.now, FULL_RATE, over)?;
            } else if between && !held.down && on.now - stood >= STANDS {
                let (at, yaw, _) = u.here(on.now)?;
                self.put = (at, facing(yaw)?);
                out.entry(thing)
                    .or_default()
                    .push(put_down(on.live, thing, self.put)?);
                slots.puts(thing, at);
                u.puts_behind(on.live, slots, on.now, &mut out)?;
                u.held = Some(Held { down: true, ..held });
            }
        }
        let boarding = || match (unsettled(slots), all.iter().find_map(|id| coming(*id))) {
            (Some(who), _) => Boarding::Crossing(who),
            (None, Some(who)) => Boarding::Coming(who),
            (None, None) => Boarding::None,
        };
        let waited = u.line.waiting;
        match u.line.due(&u.going.table, on.now, on.tick, waits, boarding) {
            None => (),
            Some(Do::Arrives(k)) => {
                let (at, yaw) = lines::at_call(&u.course, &u.line.calls[k]);
                self.put = (at, facing(yaw.unwrap_or(0))?);
                out.entry(thing)
                    .or_default()
                    .push(put_down(on.live, thing, self.put)?);
                slots.puts(thing, at);
                for b in &mut u.behind {
                    let own = Call {
                        station: b.stations[k],
                        stop: 0,
                    };
                    let (at, yaw) = lines::at_call(&b.course, &own);
                    b.put = (at, facing(yaw.unwrap_or(0))?);
                    let down = put_down(on.live, b.thing, b.put)?;
                    out.entry(b.thing).or_default().push(down);
                    slots.puts(b.thing, at);
                }
                said.at = Some(k);
                said.next = u.line.next(u.table(), on.now);
            }
            Some(Do::Leaves(k)) => {
                said.at = None;
                said.next = Some(k);
            }
            // Once its clock stands it is left so, whoever it waits for next: since when it stands says until when.
            Some(Do::Waits(_)) if u.stood().is_some() => (),
            Some(Do::Waits(_)) => u.clock(on.now, 0, 0)?,
            Some(Do::Stands) => {
                u.held = None;
                if u.stood().is_none() {
                    u.clock(on.now, 0, 0)?;
                }
            }
            // Not while something stands before it, or whoever just got on or off is still beside it: that is asked first.
            Some(Do::Goes) => {
                let crossed = waited.filter(|_| !u.line.walks);
                match u.held.or(crossed.map(|who| Held::by(who, on.now))) {
                    Some(held) => {
                        u.held = Some(Held {
                            asked: false,
                            free: None,
                            ..held
                        });
                    }
                    None => u.clock(on.now, FULL_RATE, 0)?,
                }
            }
        }
        let waits_for = match (u.line.waiting, u.held, u.stood()) {
            (Some(who), ..) => Some((who, u.line.until.filter(|_| u.line.walks))),
            (None, Some(held), Some(stood)) => {
                let until = (between && !held.down).then(|| stood + STANDS);
                Some((held.who, until))
            }
            _ => None,
        };
        // Whom not everybody may be told of is not named; nor is the thing itself, which stands for one it did not name
        // before the world was closed.
        let told = |who: &Id| *who != thing && (on.told)(*who);
        said.waits = waits_for.map(|(who, until)| (Some(who).filter(told), until));
        // It waits for somebody to drive it, and nobody knows until when.
        if u.line.stands {
            said.waits = Some((None, None));
        }
        said.alone = found.section.driver.filter(|_| u.line.alone);
        if u.unwritten {
            u.writes(on, slots, thing, &said, (self.put, waits), &mut out)?;
        }
        for id in &all {
            slots.shuts(*id, u.line.until);
            slots.stays(*id, u.line.alone);
        }
        self.says(thing, said, &mut out);
        Ok(out)
    }
}

#[cfg(test)]
mod tests;
