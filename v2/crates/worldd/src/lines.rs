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
//! - **What is in its way** ([`Lines::step`], before the bodies step). It books the ground it needs to come to a stand, as
//!   any driven thing does ([`Moving`]): no walker steps onto it, and while a body, a load, another thing's booked ground
//!   or something set down lies there it brakes and waits, and says for whom. It knows no way round. Between two stops it
//!   is put down after [`STANDS`], so its riders may get off there; nobody gets on. Its way free again for
//!   [`CLEAR`], and nobody getting off, it goes on, every time later by what it waited.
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
use sim::courses::driven::{Make, Moving, Pose, Swept};
use sim::courses::lines::{self, Boarding, Call, Do, Drawn, Line, Section};
use sim::ground::scene::{F_LINE, F_LINE_WIDTH, Solid, Xz, solids_under, xform_to};
use sim::slots::Slots;
use sim::walk::town::Town;

use crate::carrier::{entry, set};
use crate::engine::driven::Met;

type R<T> = Result<T, Refusal>;

/// How far off the way it is laid on, µm and millidegrees, a thing with riders in it may stand and still go on from there:
/// what a rounding makes, nothing that is seen.
const AS_ONE: (i64, i64) = (50_000, 1_000);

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
    make: Make,
    /// How high it is, µm.
    top: i64,
    door: Xz,
    way: Option<Drawn>,
    stops: Vec<(Id, Xz)>,
}

/// A line's thing as the world keeps it between ticks.
struct Kept {
    found: Option<Found>,
    under: Option<Under>,
    /// It is to be laid, for the first time or because what it was laid from changed.
    lay: bool,
    said: Calls,
    /// Where it was put down last.
    put: Vec3,
    /// Something was written for it, with this course: the next tick finds that in the tree, or goes on from what is there.
    wrote: Option<Option<Course>>,
    /// The ground it is to be drawn over to stand on its way, and what moves or is booked there, once that was asked
    /// ([`Lines::asked`]).
    draws: Option<(Swept, Option<Met>)>,
    /// Nothing is done for it before this world time.
    rest: Micros,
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

/// A line under way.
pub(crate) struct Under {
    course: Course,
    going: Moving,
    /// How high it is, µm.
    top: i64,
    line: Line,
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

    fn new(course: Course, line: Line, make: Make, top: i64) -> R<Under> {
        Ok(Under {
            going: Moving {
                make,
                table: course.load()?,
                placed: 0,
            },
            course,
            top,
            line,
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
        let (p, v) = self.table().at(now)?;
        Ok((p, self.table().yaw(now)?.unwrap_or(0), v == Vec3::ZERO))
    }

    /// The end of its stand at the stop it is at at `phase`, both of its course's own time; none between two.
    fn stand(&self, phase: Micros) -> Option<Micros> {
        let t = self.table();
        let into = phase.rem_euclid(t.period);
        let leg = &t.legs[t.legs.partition_point(|l| l.start <= into).checked_sub(1)?];
        leg.stop.map(|_| phase - into + leg.start + leg.dur)
    }

    /// The last of its stand at the stop it is at at `phase`, or at the next it comes to, both of its course's own time: by
    /// then it stands, whatever it brakes for. So it comes to stand between two stops or at one, and never rolls off a
    /// stop with its clock stopped.
    fn latest(&self, phase: Micros) -> Micros {
        let t = self.table();
        let into = phase.rem_euclid(t.period);
        let on = t.legs.partition_point(|l| l.start <= into).max(1) - 1;
        let begins = phase - into;
        let laps = [(&t.legs[on..], begins), (&t.legs[..], begins + t.period)];
        let mut legs = (laps.into_iter()).flat_map(|(l, at)| l.iter().map(move |l| (l, at)));
        let stop = legs.find(|(l, _)| l.stop.is_some());
        stop.map_or(Micros::MAX, |(l, at)| at + l.start + l.dur - 1)
    }

    /// The ground it goes over in a span of its course's own time, in two where a lap ends in it: each with the time its
    /// lap begins.
    fn over(&self, [from, to]: [Micros; 2]) -> Vec<(Micros, Swept)> {
        let lap = self.table().period;
        let begins = from - from.rem_euclid(lap);
        let (a, b) = (from - begins, to - begins);
        let mut out = vec![(begins, self.going.over([a, b.min(lap)]))];
        if b > lap {
            out.push((begins + lap, self.going.over([0, b - lap])));
        }
        out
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
        for (begins, way) in self.over([from, to]) {
            let [lo, hi] = way.bounds;
            let boxes = on.town.boxes_near([lo[0], lo[1], hi[0], hi[1]], thing);
            let boxes: Vec<(Id, &Solid)> = boxes.collect();
            if let Some((by, whose)) =
                lines::blocked(&self.going.make, &way, &boxes, self.top, height)
            {
                self.wall = Some((begins + by, whose));
                return;
            }
        }
    }

    /// Where it is at `at`, and how far about there anything has to be for it to matter now.
    fn about(&self, at: Micros) -> (Xz, i64) {
        let make = &self.going.make;
        let stops = i128::from(make.speed) * i128::from(self.going.wants(0)[1]) / 1_000_000;
        (self.going.at(at).at, make.reach() + stops as i64 + ABOUT)
    }
}

/// The lines of the world.
#[derive(Default)]
pub struct Lines {
    kept: BTreeMap<Id, Kept>,
    /// Whether the world was read for them, and whether it ever was.
    read: bool,
    known: bool,
    /// Those put down in what the last tick wrote, their riders in them.
    down: BTreeSet<Id>,
    /// When it was last asked whether the world has to stay awake for them, and the answer ([`Lines::awake`]).
    awake: std::sync::Mutex<Option<(Micros, bool)>>,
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
}

/// The number a field holds, mm, in µm.
fn um(v: &Value) -> Option<i64> {
    as_int(v)?.checked_mul(1000)
}

/// The drawn line of the node at `h` in the frame of `ground`, and its width. One placed at its parent's origin is drawn
/// in its parent's frame, as every reader of a drawn thing has it.
fn drawn(live: &Tree, h: Handle, ground: Handle, n: &NodeRef<'_>) -> Option<Drawn> {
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

/// Where a thing's riders step off to, in its own frame: the middle of its places' stand points, which are all on one side
/// of it.
fn door(entry: &Json) -> Option<Xz> {
    let mm = |v: Option<&Json>| match v {
        Some(Json::Int(n)) => i64::try_from(*n).ok()?.checked_mul(1000),
        _ => None,
    };
    let stand = |slot: &Json| -> Option<Xz> {
        let at = entry.get("points")?.get(slot.get("stand")?.str()?)?;
        let at = at.get("at_mm")?.arr()?;
        Some([mm(at.first())?, mm(at.get(2))?])
    };
    let slots = entry.get("slots")?.obj()?.iter();
    let all = slots
        .filter(|(_, s)| s.get("admits").and_then(Json::str) == Some("body"))
        .map(|(_, s)| stand(s))
        .collect::<Option<Vec<Xz>>>()?;
    let side = all.first()?[0].signum();
    if side == 0 || all.iter().any(|p| p[0].signum() != side) {
        return None;
    }
    let n = i64::try_from(all.len()).ok()?;
    Some([0, 1].map(|k| all.iter().map(|p| p[k]).sum::<i64>() / n))
}

/// What the thing at `h` is to the ground it goes over, by its own boxes, and how high it is, µm.
fn made(live: &Tree, h: Handle, turn: Option<i64>, speed: i64) -> Option<(Make, i64)> {
    let boxes = solids_under(live, h, h).unwrap_or_default();
    let top = boxes.iter().map(|b| b.y1).max()?;
    Some((Make::new(&boxes, Vec::new(), turn, speed)?, top))
}

/// Every line of the world, by its thing, with what it is laid from: of the things that stand on the open ground.
fn find(on: &On<'_>) -> BTreeMap<Id, Found> {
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
    // What they go along and call at, each read once for all of them.
    let of = |pick: &dyn Fn(&Section) -> &Vec<String>| -> BTreeSet<String> {
        lines.iter().flat_map(|(.., s)| pick(s).clone()).collect()
    };
    let (along, calls_at) = (of(&|s| &s.along), of(&|s| &s.calls_at));
    let (mut ways, mut stops) = (Vec::new(), Vec::new());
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
            stops.push((name, n.id(), [p.position.x, p.position.z]));
        }
    }
    for (h, entry, section) in lines {
        let Some(n) = node(h) else { continue };
        let Some(at) = n.place().map(|p| [p.position.x, p.position.z]) else {
            continue;
        };
        let made = made(live, h, section.turn, section.speed);
        let (Some((make, top)), Some(door)) = (made, door(entry)) else {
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
        let near = |p: Xz| {
            let way = way.as_ref();
            way.is_some_and(|d| lines::off(&d.line, p) <= reach + d.width / 2)
        };
        let stops = stops
            .iter()
            .filter(|(k, _, p)| section.calls_at.contains(k) && near(*p))
            .map(|(_, id, p)| (*id, *p))
            .collect();
        let found = Found {
            section,
            make,
            top,
            door,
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

/// `thing` put down at `at`, turned to `yaw`, on the ground it goes over: one change, whoever sits in it with it.
fn put_down(live: &Tree, thing: Id, at: Vec3, yaw: i64) -> R<Change> {
    let (was, _) = placed(live, thing)?;
    let orientation = Quat::from_yaw_mdeg(yaw)
        .map_err(|e| refusal("not-a-carrier", format!("its turn: {e:?}")))?;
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
fn written(live: &Tree, thing: Id) -> (Option<Course>, Option<Calls>, Vec3) {
    let node = live.handle(thing).and_then(|h| live.node(h));
    let field = |f: u64| node.as_ref().and_then(|n| n.fields().get(&f));
    let place = node.as_ref().and_then(|n| n.place());
    (
        field(F_COURSE).and_then(Course::read),
        field(F_CALLS).and_then(Calls::read),
        place.map_or(Vec3::ZERO, |p| p.position),
    )
}

impl Kept {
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
            wrote: None,
            draws: None,
            rest: Micros::MIN,
        };
        slots.stands(thing);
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
            let boards = said.waits.filter(|_| said.at.is_some()).and_then(|w| {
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
                wake: Micros::MIN,
            };
            let as_laid = same.is_some_and(|(laid, calls)| {
                laid.course.stations == course.stations && calls == said.calls
            });
            let stops = stops_of(on.live, &said);
            // One whose entry says no line any more brakes as what it was.
            let make = match &kept.found {
                Some(f) => Some((f.make.clone(), f.top)),
                None => (on.live.handle(thing)).and_then(|h| made(on.live, h, None, course.speed)),
            };
            if let Some((make, top)) = make
                && let Ok(mut under) = Under::new(course, line, make, top)
                && slots.calls(thing, &under.course, put, stops, waits).is_ok()
            {
                // It stood for this one, between two stops put down there or not yet. Whether its way is free is asked
                // anew, half a second long.
                under.held = said
                    .waits
                    .filter(|_| boards.is_none())
                    .map(|(who, until)| Held {
                        down: said.at.is_none() && until.is_none(),
                        ..Held::by(who.unwrap_or(thing), on.now)
                    });
                slots.shuts(thing, under.line.until);
                kept.under = Some(under);
                // One that was braking to be laid again when the world closed is.
                kept.lay = !as_laid || (stands && said.waits.is_none());
            }
        }
        kept.said = said;
        kept
    }

    /// Whether the tree has what is kept of it, and `with` for its course.
    fn stands_written(&self, live: &Tree, thing: Id, with: Option<&Course>) -> bool {
        let (course, said, put) = written(live, thing);
        course.as_ref() == with && said.unwrap_or_default() == self.said && put == self.put
    }
}

impl Found {
    /// What solid thing stands where `thing` is drawn over `way` to its line.
    fn between(&self, on: &On<'_>, thing: Id, way: &Swept) -> Option<Option<Id>> {
        let [lo, hi] = way.bounds;
        let boxes = on.town.boxes_near([lo[0], lo[1], hi[0], hi[1]], thing);
        let boxes: Vec<(Id, &Solid)> = boxes.collect();
        let tops = on.town.open_ground().and_then(|(_, tops)| tops);
        let own = placed(on.live, thing).map_or(0, |(p, _)| p.position.y);
        let height = |p: Xz| {
            tops.as_ref()
                .and_then(|t| t.height_at(p[0], p[1]))
                .unwrap_or(own)
        };
        let met = lines::blocked(&self.make, way, &boxes, self.top, height);
        met.map(|(_, whose)| Some(whose))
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
        let laid = lines::lay(&self.section, &self.make, self.door, way, &at, height)?;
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
        let mut out = Vec::new();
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
            let due = kept.lay || kept.under.as_ref().is_some_and(asks);
            if !due || on.now < kept.rest {
                continue;
            }
            let was = kept.put;
            let changes = kept.tick(on, slots, thing, coming);
            let with = || kept.under.as_ref().map(|u| u.course.clone());
            let written = changes.and_then(|c| match c.is_empty() {
                true => Ok(None),
                false => entry(on.live, thing, c, on.now, Cause::World, Actor::World).map(Some),
            });
            match written {
                Ok(None) => (),
                Ok(Some(e)) => {
                    kept.wrote = Some(with());
                    if kept.put != was {
                        self.down.insert(thing);
                    }
                    out.push(e);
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

    /// Whether `thing` is one that goes from stop to stop.
    pub(crate) fn has(&self, thing: Id) -> bool {
        self.kept.contains_key(&thing)
    }

    /// Whether none is under way or asks for the ground to its way.
    pub fn is_empty(&self) -> bool {
        self.kept
            .values()
            .all(|k| k.under.is_none() && k.draws.is_none())
    }

    /// The things to be drawn onto their ways, each with the ground it goes over there: whoever knows the bodies, the
    /// loads and what is booked [answers](Lines::answer) before the tick.
    pub(crate) fn asked(&self) -> Vec<(Id, Swept)> {
        let asks = |(&id, k): (&Id, &Kept)| Some((id, k.draws.as_ref()?.0.clone()));
        self.kept.iter().filter_map(asks).collect()
    }

    pub(crate) fn answer(&mut self, thing: Id, met: Met) {
        if let Some((_, answer)) = self.kept.get_mut(&thing).and_then(|k| k.draws.as_mut()) {
            *answer = Some(met);
        }
    }

    /// Whether two of them come so near each other on their ways that one could stand in the other's: asleep each goes by
    /// its course alone, so the world stays awake for them.
    fn meet(&self) -> bool {
        let way = |(_, u): (Id, &Under)| {
            let legs = u.table().legs.iter().filter(|l| l.stop.is_none());
            let line: Vec<Xz> = legs
                .flat_map(|l| [[l.from.x, l.from.z], [l.to.x, l.to.z]])
                .collect();
            (line, u.going.make.reach())
        };
        let ways: Vec<(Vec<Xz>, i64)> = self.under_way().map(way).collect();
        ways.iter().enumerate().any(|(k, (a, far))| {
            let mut others = ways[k + 1..].iter();
            others.any(|(b, r)| lines::apart(a, b) < far + r)
        })
    }

    fn under_way(&self) -> impl Iterator<Item = (Id, &Under)> {
        self.kept
            .iter()
            .filter_map(|(&id, k)| Some((id, k.under.as_ref()?)))
    }

    /// Each one, and whether somebody is about where it is: always, for one that runs no line and stands.
    pub(crate) fn comes_and_goes(&self) -> impl Iterator<Item = (Id, bool)> + '_ {
        let near = |k: &Kept| k.under.as_ref().is_none_or(|u| u.near);
        self.kept.iter().map(move |(&id, k)| (id, near(k)))
    }

    /// Where each one under way is at `at`, and how far about there anything has to be for it to matter now, µm.
    pub(crate) fn about(&self, at: Micros) -> Vec<(Id, Xz, i64)> {
        let one = |(id, u): (Id, &Under)| {
            let (p, far) = u.about(at);
            (id, p, far)
        };
        self.under_way().map(one).collect()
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

    /// The ground each one has booked at `at`: of those with somebody near, or of those that could come between the two
    /// corners `about`.
    pub(crate) fn booked(&self, at: Micros, about: Option<[Xz; 2]>) -> Vec<(Id, Swept)> {
        let asked = |u: &Under| match about {
            None => u.near,
            Some([lo, hi]) => {
                let (p, far) = u.about(at);
                (0..2).all(|k| p[k] + far >= lo[k] && p[k] - far <= hi[k])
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

    /// Until when at most `thing` keeps whoever stands at `q` from going on: as long as it stands for whoever is in its
    /// way, else until the last of it is farther than `room` from there, its stand at a stop with it.
    pub(crate) fn gone_by(&self, thing: Id, at: Micros, q: Xz, room: i64) -> Option<Micros> {
        let u = self.kept.get(&thing)?.under.as_ref()?;
        if let (Some(_), Some(stood)) = (u.held, u.stood()) {
            return Some(stood + STANDS);
        }
        let phase = u.going.span(at)[0];
        let ways = u.over([phase, phase + STANDS + STANDS]);
        let near = ways.iter().flat_map(|(begins, way)| {
            let near = way.poses().filter(|(_, p)| u.going.make.off(*p, q) <= room);
            near.map(move |(t, _)| begins + t)
        });
        Some(near.max().map_or(at, |t| at + t - phase))
    }

    /// Whether the world has to stay awake for its lines, found out once a second of its time: while one has something to do,
    /// or could come to what stands on its way. `standing`: every body that stands on the ground, and the room about it.
    /// With nobody and nothing on its way a line goes by its course alone, and is found where that has it.
    pub(crate) fn awake(&self, standing: &dyn Fn(Micros) -> Vec<(Xz, i64)>) -> bool {
        if self.kept.is_empty() {
            return false;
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

    /// Reads what every line is laid from: a new one is to be laid, one whose way, stops or own thing changed again.
    fn read_again(&mut self, on: &On<'_>, slots: &mut Slots) {
        let mut found = find(on);
        self.kept.retain(|thing, kept| {
            if on.live.handle(*thing).is_none() {
                slots.stands(*thing);
                return false;
            }
            let now = found.remove(thing);
            if kept.found != now {
                kept.found = now;
                kept.lay = true;
            }
            // A creator put it elsewhere: it is on no way any more, and is laid anew from there.
            let put = written(on.live, *thing).2;
            if kept.put != put {
                kept.put = put;
                kept.under = None;
                kept.lay = true;
                slots.stands(*thing);
                slots.moved_in_use(*thing);
            }
            true
        });
        // One the log has on its way whose entry says no line any more is brought to a stand and put down.
        let left = match std::mem::replace(&mut self.known, true) {
            true => Vec::new(),
            false => under_way(on.live, on.town.ground),
        };
        for thing in left {
            if !found.contains_key(&thing) {
                let kept = Kept::restored(on, slots, thing, None);
                self.kept.insert(thing, kept);
            }
        }
        for (thing, f) in found {
            let kept = Kept::restored(on, slots, thing, Some(f));
            self.kept.insert(thing, kept);
        }
    }
}

/// The things on `ground` that go from stop to stop as the log has it.
fn under_way(live: &Tree, ground: Id) -> Vec<Id> {
    let ground = live.handle(ground);
    let all = ground.and_then(|h| live.children(h)).unwrap_or(&[]);
    let calls = |n: &NodeRef<'_>| n.fields().get(&F_CALLS).and_then(Calls::read);
    all.iter()
        .filter_map(|&h| live.node(h))
        .filter(|n| calls(n).is_some_and(|c| !c.calls.is_empty()))
        .map(|n| n.id())
        .collect()
}

impl Kept {
    /// Whether it has something to do, or could come to what stands on its way ([`Lines::awake`]).
    fn awake(&self, standing: &dyn Fn() -> Vec<(Xz, i64)>) -> bool {
        let Some(u) = &self.under else {
            return self.lay;
        };
        if self.lay || u.unwritten || u.line.waiting.is_some() {
            return true;
        }
        if u.stood().is_some() {
            // Put down, or at a stop, it stays there for as long as what is in its way does.
            let stays = |h: Held| h.asked && h.free.is_none() && (h.down || self.said.at.is_some());
            return !u.held.is_some_and(stays);
        }
        if u.wall.is_some() || u.read[1] - u.read[0] < u.table().period {
            return true;
        }
        let far = u.going.make.reach();
        let on = |p: Xz, r: i64| {
            let legs = u.table().legs.iter().filter(|l| l.stop.is_none());
            let mut near = legs.filter(|l| {
                let line = [[l.from.x, l.from.z], [l.to.x, l.to.z]];
                lines::off(&line, p) < far + r
            });
            near.any(|l| {
                u.going
                    .over([l.start, l.start + l.dur])
                    .nearer(p, r)
                    .is_some()
            })
        };
        standing().into_iter().any(|(p, r)| on(p, r))
    }

    /// What is said of it now, as a change, when it is not what was said last.
    fn says(&mut self, thing: Id, said: Calls) -> Option<Change> {
        (self.said != said).then(|| {
            self.said = said;
            set(thing, F_CALLS, self.said.to_value())
        })
    }

    fn tick(
        &mut self,
        on: &On<'_>,
        slots: &mut Slots,
        thing: Id,
        coming: &dyn Fn(Id) -> Option<Id>,
    ) -> R<Vec<Change>> {
        match (self.under.is_some(), self.lay) {
            (false, true) => self.begins(on, slots, thing),
            (true, true) => self.ends(on, slots, thing),
            (true, false) => self.goes(on, slots, thing, coming),
            (false, false) => Ok(Vec::new()),
        }
    }

    /// Lays the line of a thing that stands, and sets it going from where it stands; says why not when it cannot be.
    fn begins(&mut self, on: &On<'_>, slots: &mut Slots, thing: Id) -> R<Vec<Change>> {
        // Not under somebody who is getting on or off, and not before its places have followed it here.
        if slots.unsettled(thing).is_some() || slots.follows(thing) {
            return Ok(Vec::new());
        }
        self.lay = false;
        // A course it was left on goes with the line it had.
        let ends = |out: &mut Vec<Change>| {
            if written(on.live, thing).0.is_some() {
                out.push(set(thing, F_COURSE, Value::Map(BTreeMap::new())));
            }
        };
        let (mut out, mut again) = (Vec::new(), false);
        let Some(found) = &self.found else {
            ends(&mut out);
            out.extend(self.says(thing, Calls::default()));
            return Ok(out);
        };
        // With somebody in it, it goes on from where it stands and is moved nowhere.
        let aboard = slots.holder(thing).is_some();
        let draws = self.draws.take();
        let laid = found.lay(on, thing).and_then(|(laid, calls)| {
            let (_, here) = placed(on.live, thing)?;
            let at_stop = if aboard { AS_ONE.0 } else { lines::MEET };
            let course = lines::begun(&laid, &found.make, here, at_stop, on.now)?;
            let under = Under::new(course, Line::new(laid.calls), found.make.clone(), found.top)?;
            let (to, yaw, _) = under.here(on.now)?;
            let far = lines::off(&[here.at], [to.x, to.z]);
            let by = turn(yaw, here.yaw).abs();
            let drawn = far > AS_ONE.0 || by > AS_ONE.1;
            let off = |why: &str| {
                let turned = match by > AS_ONE.1 {
                    true => format!(" and turned {} degrees from it", by / 1000),
                    false => String::new(),
                };
                let words = format!("it stands {} mm off its way{turned}, {why}", far / 1000);
                refusal(lines::OFF_WAY, words)
            };
            if drawn && aboard {
                again = true;
                return Err(off(
                    "with somebody in it: it goes on once they have got off",
                ));
            }
            if drawn {
                let on_way = Pose {
                    at: [to.x, to.z],
                    yaw,
                };
                let way = Swept::drawn(&found.make, here, on_way);
                let Some((_, Some(met))) = draws.filter(|(asked, _)| *asked == way) else {
                    return Ok(Err(way));
                };
                if let Some(who) = met.map(|m| m.1).or_else(|| found.between(on, thing, &way)) {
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
            Ok(Ok((under, calls, to, yaw)))
        });
        let (under, calls, to, yaw) = match laid {
            Ok(Ok(l)) => l,
            Ok(Err(way)) => {
                // Drawn there at the next tick, once it is known who is between.
                self.draws = Some((way, None));
                self.lay = true;
                return Ok(out);
            }
            Err(r) => {
                // Asked again when somebody has got off or gone, or an edit changed something.
                self.lay = again;
                self.rest = on.now + 1_000_000;
                let fault = Name::new(r.name).map(|n| (n, r.detail));
                let said = Calls {
                    fault,
                    ..Calls::default()
                };
                ends(&mut out);
                out.extend(self.says(thing, said));
                return Ok(out);
            }
        };
        let said = Calls {
            at: None,
            next: under.line.next(under.table(), on.now),
            calls,
            ..Calls::default()
        };
        out.push(set(thing, F_COURSE, under.course.to_value()));
        let was = self.put;
        let stops = stops_of(on.live, &said);
        slots.calls(thing, &under.course, was, stops, found.section.waits)?;
        if was != to {
            out.push(put_down(on.live, thing, to, yaw)?);
            slots.puts(thing, to);
            self.put = to;
        }
        self.under = Some(under);
        out.extend(self.says(thing, said));
        Ok(out)
    }

    /// Brings a line whose way or stops changed to a stand on the way it had, puts it down there and takes its course
    /// away: it is laid again from there at a later tick.
    fn ends(&mut self, on: &On<'_>, slots: &mut Slots, thing: Id) -> R<Vec<Change>> {
        let Some(u) = &mut self.under else {
            return Ok(Vec::new());
        };
        let (at, yaw, stands) = u.here(on.now)?;
        if !stands {
            // It may brake already, for what is in its way.
            if !std::mem::replace(&mut u.halts, true) && u.stood().is_none() {
                let over = u.going.within(on.now, Micros::MAX / 4);
                u.clock(on.now, 0, over)?;
            }
            if !std::mem::take(&mut u.unwritten) {
                return Ok(Vec::new());
            }
            slots.calls(thing, &u.course, self.put, stops_of(on.live, &self.said), 0)?;
            return Ok(vec![set(thing, F_COURSE, u.course.to_value())]);
        }
        self.under = None;
        self.put = at;
        let down = put_down(on.live, thing, at, yaw)?;
        slots.stands(thing);
        slots.moved_in_use(thing);
        let gone = set(thing, F_COURSE, Value::Map(BTreeMap::new()));
        let mut out = vec![down, gone];
        out.extend(self.says(thing, Calls::default()));
        Ok(out)
    }

    /// The tick of a line under way: what it does at a stop, and what it does about what is in its way.
    fn goes(
        &mut self,
        on: &On<'_>,
        slots: &mut Slots,
        thing: Id,
        coming: &dyn Fn(Id) -> Option<Id>,
    ) -> R<Vec<Change>> {
        let (Some(u), Some(found)) = (&mut self.under, &self.found) else {
            return Ok(Vec::new());
        };
        let waits = found.section.waits;
        let mut said = self.said.clone();
        let mut out = Vec::new();
        let between = u.stand(u.table().phase(on.now)?.0).is_none();
        if let (Some(held), Some(stood)) = (u.held, u.stood())
            && on.now >= stood
        {
            let free = held.free.is_some_and(|f| on.now - f >= CLEAR);
            if free && !between {
                // From here on it waits for whoever gets on no longer than at any stop.
                u.line.until.get_or_insert(on.now.saturating_add(waits));
            }
            if free
                && u.line.waiting.is_none()
                && slots.unsettled(thing).is_none()
                && !slots.follows(thing)
            {
                u.held = None;
                // From a stop its course speeds up by itself.
                let over = if between { u.going.brakes() } else { 0 };
                u.clock(on.now, FULL_RATE, over)?;
            } else if between && !held.down && on.now - stood >= STANDS {
                let (at, yaw, _) = u.here(on.now)?;
                out.push(put_down(on.live, thing, at, yaw)?);
                slots.puts(thing, at);
                self.put = at;
                u.held = Some(Held { down: true, ..held });
            }
        }
        let boarding = || match (slots.unsettled(thing), coming(thing)) {
            (Some(who), _) => Boarding::Crossing(who),
            (None, Some(who)) => Boarding::Coming(who),
            (None, None) => Boarding::None,
        };
        let waited = u.line.waiting;
        match u.line.due(&u.going.table, on.now, on.tick, waits, boarding) {
            None => (),
            Some(Do::Arrives(k)) => {
                let (at, yaw) = lines::at_call(&u.course, &u.line.calls[k]);
                out.push(put_down(on.live, thing, at, yaw.unwrap_or(0))?);
                slots.puts(thing, at);
                self.put = at;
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
        if u.unwritten {
            slots.calls(thing, &u.course, self.put, stops_of(on.live, &said), waits)?;
            out.push(set(thing, F_COURSE, u.course.to_value()));
            u.unwritten = false;
        }
        slots.shuts(thing, u.line.until);
        out.extend(self.says(thing, said));
        Ok(out)
    }
}

#[cfg(test)]
mod tests;
