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
//! - **An edit under it.** It brakes on the way it had, is put down where it comes to stand, its course taken away, and
//!   is laid again from there. Where it cannot be, because its way or its stops are gone, it stays there as an ordinary
//!   thing that stands, says why by name, and its riders get off. With riders in it, it is never moved to a new way
//!   beside it.
//! - **A restart** finds course, calls and where it was last put down in the log and goes on with them. What a tick asks
//!   is where the course has it now and whether that is where it was put down, never whether an arrival was seen.
//!
//! A line with nothing to do costs one comparison a tick.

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
use sim::courses::driven::{Make, Pose};
use sim::courses::lines::{self, Boarding, Call, Do, Drawn, Line, Section};
use sim::ground::scene::{F_LINE, F_LINE_WIDTH, Xz, solids_under, xform_to};
use sim::slots::Slots;
use sim::walk::town::Town;

use crate::carrier::{entry, set};

type R<T> = Result<T, Refusal>;

/// How far off the way it is laid on, µm and millidegrees, a thing with riders in it may stand and still go on from there:
/// what a rounding makes, nothing that is seen.
const AS_ONE: (i64, i64) = (50_000, 1_000);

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
    /// Something was written for it: the next tick finds that in the tree, or goes on from what is there.
    wrote: bool,
    /// Nothing is done for it before this world time.
    rest: Micros,
}

/// A line under way.
struct Under {
    course: Course,
    table: Table,
    line: Line,
    /// Its clock is being stopped, or stands, for it to be laid again.
    halts: bool,
}

impl Under {
    fn new(course: Course, line: Line) -> R<Under> {
        Ok(Under {
            table: course.load()?,
            course,
            line,
            halts: false,
        })
    }

    /// Its clock goes to `rate` within `over` from `now`: the change of its course.
    fn clock(&mut self, thing: Id, now: Micros, rate: i64, over: Micros) -> R<Change> {
        self.course = self.course.clocked(now, rate, over)?;
        self.table = self.course.load()?;
        self.line.wake = now;
        Ok(set(thing, F_COURSE, self.course.to_value()))
    }

    /// Where it is at `now`, how it is turned, and whether it stands.
    fn here(&self, now: Micros) -> R<(Vec3, i64, bool)> {
        let (p, v) = self.table.at(now)?;
        Ok((p, self.table.yaw(now)?.unwrap_or(0), v == Vec3::ZERO))
    }
}

/// The lines of the world.
#[derive(Default)]
pub struct Lines {
    kept: BTreeMap<Id, Kept>,
    /// Whether the world was read for them.
    read: bool,
    /// Those put down in what the last tick wrote, their riders in them.
    down: BTreeSet<Id>,
}

/// What a tick of the lines reads of the world.
pub struct On<'a> {
    pub live: &'a Tree,
    pub kinds: &'a Json,
    pub town: &'a Town,
    pub now: Micros,
    pub tick: Micros,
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
            let p = x.point(Vec3::new(um(r.first()?)?, 0, um(r.get(1)?)?)).ok()?;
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

/// Every line of the world, by its thing, with what it is laid from: of the things that stand on the open ground.
fn find(live: &Tree, ground: Id, kinds: &Json) -> BTreeMap<Id, Found> {
    let mut out = BTreeMap::new();
    let Some(ground) = live.handle(ground) else {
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
        if calls_at.contains(&name)
            && let Some(p) = n.place()
        {
            stops.push((name, n.id(), [p.position.x, p.position.z]));
        }
    }
    for (h, entry, section) in lines {
        let Some(n) = node(h) else { continue };
        let Some(at) = n.place().map(|p| [p.position.x, p.position.z]) else {
            continue;
        };
        let boxes = solids_under(live, h, h).unwrap_or_default();
        let (Some(make), Some(door)) = (
            Make::new(&boxes, Vec::new(), section.turn, section.speed),
            door(entry),
        ) else {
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
    let p = *n.place().ok_or_else(gone)?;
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
            wrote: false,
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
            let line = Line {
                calls: calls.collect(),
                at: said.at,
                waiting: said.waits.map(|(who, _)| who),
                until: said.waits.and_then(|(_, until)| until),
                wake: Micros::MIN,
            };
            let as_laid = same.is_some_and(|(laid, calls)| {
                laid.course.stations == course.stations && calls == said.calls
            });
            let stops = stops_of(on.live, &said);
            if let Ok(under) = Under::new(course, line)
                && slots.calls(thing, &under.course, put, stops, waits).is_ok()
            {
                kept.under = Some(under);
                // One that was braking to be laid again when the world closed is.
                kept.lay = !as_laid || (stands && said.waits.is_none());
            }
        }
        kept.said = said;
        kept
    }

    /// Whether the tree has what is kept of it.
    fn stands_written(&self, live: &Tree, thing: Id) -> bool {
        let (course, said, put) = written(live, thing);
        course.as_ref() == self.under.as_ref().map(|u| &u.course)
            && said.unwrap_or_default() == self.said
            && put == self.put
    }
}

impl Found {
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
        let height = |p: Xz| tops.as_ref().and_then(|t| t.height_at(p[0], p[1])).unwrap_or(own);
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
        if !std::mem::replace(&mut self.read, true) {
            self.read_again(on, slots);
        }
        let mut out = Vec::new();
        for (&thing, kept) in &mut self.kept {
            if std::mem::take(&mut kept.wrote) && !kept.stands_written(on.live, thing) {
                eprintln!("worldd: what the line of {} wrote was refused", show(thing));
                *kept = Kept::restored(on, slots, thing, kept.found.take());
                kept.rest = on.now + 1_000_000;
            }
            // Most ticks: nothing to lay and nothing due.
            let due = kept.lay || kept.under.as_ref().is_some_and(|u| on.now >= u.line.wake);
            if !due || on.now < kept.rest {
                continue;
            }
            let was = kept.put;
            let changes = kept.tick(on, slots, thing, coming);
            let written = changes.and_then(|c| match c.is_empty() {
                true => Ok(None),
                false => entry(on.live, thing, c, on.now, Cause::World, Actor::World).map(Some),
            });
            match written {
                Ok(None) => (),
                Ok(Some(e)) => {
                    kept.wrote = true;
                    if kept.put != was {
                        self.down.insert(thing);
                    }
                    out.push(e);
                }
                Err(r) => {
                    eprintln!("worldd: the line of {} is left as it is: {r}", show(thing));
                    kept.lay = false;
                    kept.wrote = true;
                    kept.rest = on.now + 1_000_000;
                }
            }
        }
        out
    }

    /// Whether what the last tick wrote puts `thing` down with its riders in it, where they stay.
    pub fn puts_down(&self, thing: Id) -> bool {
        self.down.contains(&thing)
    }

    /// Reads what every line is laid from: a new one is to be laid, one whose way, stops or own thing changed again.
    fn read_again(&mut self, on: &On<'_>, slots: &mut Slots) {
        let mut found = find(on.live, on.town.ground, on.kinds);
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
        for (thing, f) in found {
            let kept = Kept::restored(on, slots, thing, Some(f));
            self.kept.insert(thing, kept);
        }
    }
}

impl Kept {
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
        let mut out = Vec::new();
        let Some(found) = &self.found else {
            ends(&mut out);
            out.extend(self.says(thing, Calls::default()));
            return Ok(out);
        };
        // With somebody in it, it goes on from where it stands and is moved nowhere.
        let aboard = slots.holder(thing).is_some();
        let laid = found.lay(on, thing).and_then(|(laid, calls)| {
            let (_, here) = placed(on.live, thing)?;
            let at_stop = if aboard { AS_ONE.0 } else { lines::MEET };
            let course = lines::begun(&laid, &found.make, here, at_stop, on.now)?;
            let under = Under::new(course, Line::new(laid.calls))?;
            let (to, yaw, _) = under.here(on.now)?;
            let far = lines::off(&[here.at], [to.x, to.z]);
            if aboard && (far > AS_ONE.0 || turn(yaw, here.yaw).abs() > AS_ONE.1) {
                return Err(refusal(
                    lines::OFF_WAY,
                    format!(
                        "it stands {} mm off its way with somebody in it: it goes on once they have got off",
                        far / 1000
                    ),
                ));
            }
            Ok((under, calls, to, yaw))
        });
        let (under, calls, to, yaw) = match laid {
            Ok(l) => l,
            Err(r) => {
                // Asked again when somebody has got off, or an edit changed something.
                self.lay = r.name == lines::OFF_WAY && aboard;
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
            next: under.line.next(&under.table, on.now),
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
            if u.halts {
                return Ok(Vec::new());
            }
            u.halts = true;
            let over = lines::slowing(u.course.speed);
            let change = u.clock(thing, on.now, 0, over)?;
            slots.calls(thing, &u.course, self.put, stops_of(on.live, &self.said), 0)?;
            return Ok(vec![change]);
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

    /// The tick of a line under way: what it does at a stop.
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
        let boarding = || match (slots.unsettled(thing), coming(thing)) {
            (Some(who), _) => Boarding::Crossing(who),
            (None, Some(who)) => Boarding::Coming(who),
            (None, None) => Boarding::None,
        };
        let waits = found.section.waits;
        let Some(does) = u.line.due(&u.table, on.now, on.tick, waits, boarding) else {
            return Ok(Vec::new());
        };
        let mut said = self.said.clone();
        let mut out = Vec::new();
        match does {
            Do::Arrives(k) => {
                let (at, yaw) = lines::at_call(&u.course, &u.line.calls[k]);
                out.push(put_down(on.live, thing, at, yaw.unwrap_or(0))?);
                slots.puts(thing, at);
                self.put = at;
                said.at = Some(k);
                said.next = u.line.next(&u.table, on.now);
                said.waits = None;
            }
            Do::Leaves(k) => {
                said.at = None;
                said.next = Some(k);
                said.waits = None;
            }
            Do::Waits(who) => {
                out.push(u.clock(thing, on.now, 0, 0)?);
                said.waits = Some((who, u.line.until));
            }
            Do::Goes => {
                out.push(u.clock(thing, on.now, FULL_RATE, 0)?);
                said.waits = None;
            }
        }
        if matches!(does, Do::Waits(_) | Do::Goes) {
            slots.calls(thing, &u.course, self.put, stops_of(on.live, &said), waits)?;
        }
        out.extend(self.says(thing, said));
        Ok(out)
    }
}
