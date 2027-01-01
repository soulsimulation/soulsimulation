//! Steering a rowing punt (#3603), or anything else on a course a rider is seated in (a balloon): today's
//! `carrier_steer` (`apps/web/src/things/vehicles/carrier.ts`) as engine verbs ([`crate::engine`]) on the thing, from a
//! rider seated in it. No code here names a kind: a thing on a course ([`replica::schedule::F_COURSE`]) is steered.
//!
//! - **Always home.** Every course an ask writes ends at the thing's home, its own loop's first station, where riders
//!   get off, and is flown at its own pace when that is faster than rowing (a balloon's 3 m/s; a punt rows at 0.6
//!   m/s). Its holds are in the course, so the formula alone brings it home: a hold runs out with no tick, a sleeping
//!   world or a restart, and a rider refused on the way is told when it is back there (`sim::slots`).
//! - **`carrier:steer`**, parameter 1 a point `[x, z]` (or `[x, y, z]`) µm in the thing's parent's frame: one straight
//!   leg from where it is now, over water deep enough to float it, ending 3 m short of the first shore on the way
//!   (`sim::courses::punts::reach`), a boat's whole width and length clear of what is about ([`crate::hulls`]); it holds
//!   there [`HOLD`] (today's 120 s), then goes back along its wake and round the rest of the lap it left, to its home.
//! - **`carrier:stop`**: holds it where it is for [`HOLD`], then on home as the course it was on goes (back along its
//!   wake and round the rest of its lap when that one did not end at home). Refused `not-aloft` while it still stands
//!   at its own loop's boarding stop.
//! - **`carrier:land`**: on home at once, as the course it is on goes, its hold skipped; a second land never makes the
//!   way longer. A thing still on its own course is already on its way to its stop and is refused `on-its-course`,
//!   saying when it is back there (first-day round 3: a land mid-flight once sent a balloon round its whole ring at
//!   rowing pace, its rider held aboard nearly half an hour with no word of when). A punt lets riders off only at its
//!   own bank: a land with a point (parameter 1, as a steer's) more than 6 m from its home is refused
//!   `no-landing-spot`, as today's is.
//! - **Written once.** Each is one entry on the thing: its course set to the new one, run once
//!   ([`replica::schedule::course::Shape::Once`]) from now, and its steer ([`replica::schedule::F_STEER`]: who steers,
//!   the loop it left and when, the wake). A replay or a restart reads the same course; [`restore`] hands each course
//!   to the slots again. Its riders are carried because their frame is its slot; nothing is written per tick.
//! - **Handing over** (#12171). Whoever steers or lands it does so until it first stands: out where it was steered to, or
//!   at its home. From then on, and from a stop on, nobody does, and any rider's steer, land or stop is taken: they are
//!   the one who steers from there. That moment is read from the course, so it is the same after a restart.
//! - **Refusals** keep today's names: `not-aboard` (the body is not seated in it), `steered` (another rider still
//!   aboard has a steer or a landing under way: who, for how long and what helps), `out-of-bounds` (more than 1200 m
//!   from its home), `no-water-route` (no open water that way), `no-landing-spot`, `not-aloft`, `on-its-course`, and
//!   `steer-needs-a-point` for a steer with no point. Nothing moves on a refusal.
//! - **Home again.** A steered thing standing at its home with nobody aboard takes up its own loop again from that
//!   moment ([`settle`]), its boarding stop first: an entry of the world's. A course logged before holds were written
//!   into it (standing away from home for good) is still sent home after [`HOLD`] by [`settle`].

use std::collections::{BTreeMap, BTreeSet};

use replica::effects::Change;
use replica::effects::{Actor, Body, Cause, ChangeRec, Effect, Envelope, Header, Refusal, Rest};
use replica::encode::Value;
use replica::ids::Id;
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::rules::json::Value as Json;
use replica::schedule::calls::{Calls, F_CALLS};
use replica::schedule::course::{Course, place_at};
use replica::schedule::{F_COURSE, F_SEAT_COURSES, F_STEER};
use replica::sky::as_int;
use replica::time::Micros;
use replica::tree::Tree;
use replica::world_model::show;
use sim::courses::punts::{self, STEER_RANGE, Steer};
use sim::slots::Slots;

type R<T> = Result<T, Refusal>;

fn refusal(name: &'static str, detail: impl Into<String>) -> Refusal {
    Refusal {
        name,
        detail: detail.into(),
    }
}

/// What a rider asks of the punt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Steer,
    Land,
    Stop,
}

/// How long a steered punt holds where a steer or a stop left it before it rows home by itself, µs (today's
/// `STEER_HOVER`).
pub const HOLD: Micros = 120_000_000;
/// How near its home a land's point must be, µm: a punt lets riders off only at its own bank (today's 6 m).
pub const LAND_NEAR: i64 = 6_000_000;

/// One entry on `node` of `changes`, caused by `cause`, acted by `actor`.
pub(crate) fn entry(
    tree: &Tree,
    node: Id,
    changes: Vec<Change>,
    now: Micros,
    cause: Cause,
    actor: Actor,
) -> R<Effect> {
    let audience = tree
        .handle(node)
        .and_then(|h| tree.node(h))
        .map(|n| n.audience())
        .ok_or_else(|| refusal("not-a-carrier", show(node)))?;
    Ok(Effect {
        envelope: Envelope {
            sequence: 0,
            at: now,
            cause,
            actor,
            audience,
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
    })
}

/// Thing `thing` on a course is put down where it is: at `at` and turned to `yaw` in its parent's frame, on that ground,
/// whoever sits in it with it. Its entries, the leave under the new id `transfer`; its course is the caller's to end.
#[allow(clippy::too_many_arguments)]
pub fn put_down(
    live: &Tree,
    header: &Header,
    transfer: Id,
    thing: Id,
    at: Vec3,
    yaw: i64,
    now: Micros,
    (cause, actor): (Cause, Actor),
) -> R<Vec<Effect>> {
    let node = live.handle(thing).and_then(|h| live.node(h));
    let node = node.ok_or_else(|| refusal("not-a-carrier", show(thing)))?;
    let ground = node
        .parent()
        .filter(|_| node.slot().is_none())
        .ok_or_else(|| {
            refusal(
                "not-a-carrier",
                format!("{} stands on no ground", show(thing)),
            )
        })?;
    let pose = Pose {
        frame: Frame {
            node: ground,
            slot: None,
        },
        position: at,
        orientation: Quat::from_yaw_mdeg(yaw)
            .map_err(|e| refusal("not-a-carrier", format!("its turn: {e:?}")))?,
        support: Support::Surface {
            surface: ground,
            height: 0,
        },
    };
    let entries = sim::slots::hands::transfer_at(header, thing, node.audience(), pose, transfer);
    Ok(entries
        .into_iter()
        .map(|(node, audience, body)| Effect {
            envelope: Envelope {
                sequence: 0,
                at: now,
                cause,
                actor,
                audience,
                node,
            },
            body,
            events: None,
            rest: Rest::new(),
        })
        .collect())
}

pub(crate) fn set(node: Id, field: u64, to: Value) -> Change {
    Change::Set {
        node,
        field,
        to,
        by: None,
    }
}

/// A steer's point, parameter 1: `[x, z]` or `[x, y, z]` µm.
pub(crate) fn point(params: &BTreeMap<u64, Value>) -> R<[i64; 2]> {
    let bad = || {
        refusal(
            "steer-needs-a-point",
            "parameter 1: [x, z] um in the boat's frame",
        )
    };
    let Some(Value::Array(p)) = params.get(&1) else {
        return Err(bad());
    };
    match p.as_slice() {
        [x, z] | [x, _, z] => Ok([as_int(x).ok_or_else(bad)?, as_int(z).ok_or_else(bad)?]),
        _ => Err(bad()),
    }
}

/// Where a thing on a course can be steered to from where it is: what judges its steer, and what names the places it can
/// go to when a steer names none (#11936), so that a place named is one the steer takes it to.
pub struct Leads {
    /// Where it is, in the frame it moves in.
    pub here: Vec3,
    home: Vec3,
    punt: Id,
    ground: Option<Id>,
    /// The waters of its ground; none where it has no ground or they cannot be read.
    water: Option<crate::courses::Waters>,
    /// How large it is, a boat; none for anything else on a course, which goes as a point.
    hull: Option<punts::Hull>,
    /// What is left to look at for all the places it is asked about ([`punts::LOOKS`]).
    looks: std::cell::Cell<i64>,
}

impl Leads {
    /// Of `punt` at `now`; none for a thing on no course, and for one that goes from stop to stop, which nobody steers.
    pub fn of(live: &Tree, entries: &Json, punt: Id, now: Micros) -> Option<Leads> {
        let node = live.node(live.handle(punt)?)?;
        let fields = node.fields();
        if fields.get(&F_CALLS).and_then(Calls::read).is_some() {
            return None;
        }
        let course = fields.get(&F_COURSE).and_then(Course::read)?;
        let steering = fields.get(&F_STEER).and_then(Steer::read);
        let placed = node.place().map_or(Vec3::ZERO, |p| p.position);
        let (here, _) = place_at(fields, placed, now);
        Some(Leads::from(
            live,
            entries,
            punt,
            here,
            home(&course, steering.as_ref()),
        ))
    }

    /// As [`Leads::of`] gives them for one that lies at `here`, its home, for a test on a tree with no courses.
    #[cfg(test)]
    pub(crate) fn lying(live: &Tree, entries: &Json, punt: Id, here: Vec3) -> Leads {
        Leads::from(live, entries, punt, here, here)
    }

    fn from(live: &Tree, entries: &Json, punt: Id, here: Vec3, home: Vec3) -> Leads {
        let ground = (live.handle(punt).and_then(|h| live.node(h))).and_then(|n| n.parent());
        Leads {
            here,
            home,
            punt,
            ground,
            hull: crate::hulls::hull(live, entries, punt),
            water: ground.and_then(|g| punts::waters_of(live, g).ok()),
            looks: std::cell::Cell::new(punts::LOOKS),
        }
    }

    /// How far its front is ahead of its middle, which is what comes to where it is steered.
    pub fn ahead(&self) -> i64 {
        self.hull.map_or(0, |h| h.half[1])
    }

    /// Why it goes nowhere at all, one too large to be steered.
    pub fn too_large(&self) -> Option<Refusal> {
        crate::hulls::too_large(self.punt, self.hull?)
    }

    /// Where a steer toward `to` ends as far as the water alone says, all of a boat on it: there, or short of the first
    /// shore on the way; or why it goes nowhere. What stands in the way is told when it is steered ([`Leads::steer`]).
    pub fn to(&self, to: [i64; 2]) -> R<Vec3> {
        self.in_range(to)?;
        let end = self.water.as_ref().and_then(|(waters, terrain)| {
            let terrain = terrain.as_ref();
            match self.hull {
                Some(hull) => {
                    let on = (&waters[..], terrain, terrain);
                    punts::reach_whole(on, self.here, to, hull, &[], &self.looks).ok()
                }
                None => punts::reach(waters, terrain, self.here, to),
            }
        });
        end.ok_or_else(|| no_water(to))
    }

    /// Where `rider`'s steer toward `to` at `now` ends, a boat's whole width and length clear of all that is `about`; or
    /// why it goes nowhere.
    fn steer(
        &self,
        live: &Tree,
        about: crate::hulls::About<'_>,
        rider: Id,
        to: [i64; 2],
        now: Micros,
    ) -> R<Vec3> {
        self.in_range(to)?;
        let (Some(ground), Some(waters)) = (self.ground, &self.water) else {
            return Err(no_water(to));
        };
        let on = (self.punt, ground);
        crate::hulls::way(live, about, rider, on, waters, (self.here, to), now)
            .map_err(|why| why.unwrap_or_else(|| no_water(to)))
    }

    /// Refused when `to` is further from home than it can travel.
    fn in_range(&self, to: [i64; 2]) -> R<()> {
        let far = |d: i64| i128::from(d) * i128::from(d);
        if far(to[0] - self.home.x) + far(to[1] - self.home.z) <= far(STEER_RANGE) {
            return Ok(());
        }
        Err(refusal(
            "out-of-bounds",
            format!(
                "({:.0}, {:.0}) m is outside the world {} can travel",
                to[0] as f64 / 1e6,
                to[1] as f64 / 1e6,
                show(self.punt)
            ),
        ))
    }
}

/// Refused: no water leads toward `to`.
fn no_water(to: [i64; 2]) -> Refusal {
    refusal(
        "no-water-route",
        format!(
            "there is no open water from here toward ({:.0}, {:.0}) m",
            to[0] as f64 / 1e6,
            to[1] as f64 / 1e6
        ),
    )
}

/// The stop a thing on `course`, steered by `steering` when it is, goes back to.
fn home(course: &Course, steering: Option<&Steer>) -> Vec3 {
    steering.map_or_else(
        || course.stations.first().map_or(Vec3::ZERO, |s| s.at),
        Steer::home,
    )
}

/// Until when the order that set `course` going is under way (#12171): the thing first stands then, where it was steered
/// to or at its home. For a stop that is at once.
fn under_way_until(course: &Course) -> R<Option<Micros>> {
    let stops = course.load()?.next(course.t0, None, 1);
    Ok(stops.first().map(|s| s.arrives))
}

/// `body` steers or lands `punt` at `now` on `live`, the seats in `slots`: the punt's entry, its new course handed to
/// the slots. `None` for `punt` is refused `steer-needs-a-boat`. A steer of a boat keeps all of it clear of what is
/// `about` ([`crate::hulls`]).
#[allow(clippy::too_many_arguments)]
pub fn act(
    live: &Tree,
    about: crate::hulls::About<'_>,
    slots: &mut Slots,
    ask: Ask,
    body: Id,
    punt: Option<Id>,
    params: &BTreeMap<u64, Value>,
    now: Micros,
    by: (Cause, Actor),
) -> R<Effect> {
    let punt = punt.ok_or_else(|| refusal("steer-needs-a-boat", "a target node"))?;
    let node = live
        .handle(punt)
        .and_then(|h| live.node(h))
        .ok_or_else(|| refusal("not-a-carrier", show(punt)))?;
    let fields = node.fields();
    let course = fields
        .get(&F_COURSE)
        .and_then(Course::read)
        .ok_or_else(|| {
            refusal(
                "not-a-carrier",
                format!("{} moves on no course", show(punt)),
            )
        })?;
    let aboard = slots
        .seated()
        .iter()
        .any(|&(b, thing, _)| b == body && thing == punt);
    if !aboard {
        return Err(refusal(
            "not-aboard",
            format!("{} is not seated in {}", show(body), show(punt)),
        ));
    }
    // #10182: one that goes from stop to stop is nobody's to steer, whoever drives it (#10926): it stands at its next stop, and
    // every one gets off there.
    if fields.get(&F_CALLS).and_then(Calls::read).is_some() {
        let when = slots.leavable(punt, now).err().map_or_else(
            || format!("{} stands at a stop: rise to get off", show(punt)),
            |r| r.detail,
        );
        return Err(refusal(
            "on-its-course",
            format!("it goes from stop to stop on its own way, wherever it is asked to; {when}"),
        ));
    }
    let steering = fields.get(&F_STEER).and_then(Steer::read);
    if let Some(s) = &steering
        && s.by != body
        && slots.holders(punt).contains(&s.by)
        && let Some(until) = under_way_until(&course)?.filter(|t| *t > now)
    {
        return Err(refusal(
            "steered",
            format!(
                "{} is steering {on} and it is under way for another {} s; next: ask them to send carrier:stop on {on}, \
                 or wait until it stands, then send this again",
                show(s.by),
                (until - now + 999_999) / 1_000_000,
                on = show(punt),
            ),
        ));
    }
    let placed = node.place().map_or(Vec3::ZERO, |p| p.position);
    let (here, _) = place_at(fields, placed, now);
    let home = home(&course, steering.as_ref());
    let far = |d: i64| i128::from(d) * i128::from(d);
    let reached = match ask {
        Ask::Steer => {
            let leads = Leads::from(live, about.entries, punt, here, home);
            Some(leads.steer(live, about, body, point(params)?, now)?)
        }
        Ask::Land => {
            if params.contains_key(&1) {
                let to = point(params)?;
                if far(to[0] - home.x) + far(to[1] - home.z) > far(LAND_NEAR) {
                    return Err(refusal(
                        "no-landing-spot",
                        format!(
                            "{} lets riders off only at its own bank; land with no point to row back there",
                            show(punt)
                        ),
                    ));
                }
            }
            None
        }
        Ask::Stop => None,
    };
    let (next, s) = plan(ask, punt, &course, steering, body, here, reached, now)?;
    let e = entry(
        live,
        punt,
        vec![
            set(punt, F_COURSE, next.to_value()),
            set(punt, F_STEER, s.to_value()),
        ],
        now,
        by.0,
        by.1,
    )?;
    slots.moving(punt, &next, home)?;
    Ok(e)
}

/// What `body`'s `ask` of `punt` at `now` makes its course, from `course` (the one it is on), `steering` (its steer,
/// when it is steered), `here` (where it is) and, for a steer, `reached` (where the leg ends): the new course and the
/// steer it is written with.
#[allow(clippy::too_many_arguments)]
pub fn plan(
    ask: Ask,
    punt: Id,
    course: &Course,
    steering: Option<Steer>,
    body: Id,
    here: Vec3,
    reached: Option<Vec3>,
    now: Micros,
) -> R<(Course, Steer)> {
    let steered = steering.is_some();
    let mut s = steering.unwrap_or(Steer {
        by: body,
        own: course.clone(),
        left: now,
        wake: Vec::new(),
    });
    s.by = body;
    // Landed with riders still in it, it stands at its home as one that was never steered: the wake and the lap of the
    // trip before are behind it, and its way home on the next is back along that one alone.
    if steered && here == s.home() {
        s.wake.clear();
        s.own.t0 = now;
        s.left = now;
    }
    // Every course a rider's ask writes ends at its home, flown at the thing's own pace when that is faster than
    // rowing (a balloon's 3 m/s), so a rider is never held away from the stop it leaves at, by a hold or a restart.
    let speed = punts::ROWING.max(s.own.speed);
    let home = s.home();
    // At its home itself, not above it on the way up (a balloon) or down.
    let at_home = |p: &Vec3| *p == home;
    // The way home from here: on as the course it is on goes, when that ends at its home; else back along its wake
    // and round the rest of the lap it left.
    let way_home = |s: &Steer| -> Vec<(Vec3, Micros)> {
        let pts = if at_home(&here) {
            vec![home]
        } else {
            match punts::rest_of(course, now) {
                Some(r) if r.last().is_some_and(at_home) => r,
                _ => punts::back(s),
            }
        };
        pts.into_iter().map(|p| (p, 0)).collect()
    };
    let next = match ask {
        Ask::Steer => {
            s.wake.push(here);
            let mut pts = vec![(reached.unwrap_or(here), HOLD)];
            pts.extend(punts::back(&s).into_iter().map(|p| (p, 0)));
            punts::once_through(here, &pts, now, speed)?
        }
        Ask::Land if !steered => {
            // On its own course it is already on its way to its stop: nothing to land from.
            let t = course.load()?;
            let back = t
                .next(now, Some(0), 1)
                .first()
                .map(|st| st.arrives.max(now));
            return Err(refusal(
                "on-its-course",
                match back {
                    Some(b) if b <= now => {
                        format!("{} is at its stop: rise to get off", show(punt))
                    }
                    Some(b) => format!(
                        "{} flies its own course and lets riders off only at its stop; rise there: back at its stop in {} s",
                        show(punt),
                        (b - now + 999_999) / 1_000_000
                    ),
                    None => format!("{} flies its own course to its stop", show(punt)),
                },
            ));
        }
        Ask::Land => punts::once_through(here, &way_home(&s), now, speed)?,
        Ask::Stop => {
            let boarding = !steered
                && course
                    .load()
                    .is_ok_and(|t| matches!(t.stopped(now), Ok(Some(st)) if st.station == 0));
            if boarding {
                return Err(refusal(
                    "not-aloft",
                    format!("{} has not left yet", show(punt)),
                ));
            }
            let mut pts = vec![(here, HOLD)];
            pts.extend(way_home(&s));
            s.wake.push(here);
            punts::once_through(here, &pts, now, speed)?
        }
    };
    Ok((next, s))
}

/// The home of a thing on a course ([`act`]): its steer's, else its course's first station. `None` on none.
pub fn home_of(fields: &BTreeMap<u64, Value>) -> Option<Vec3> {
    let course = fields.get(&F_COURSE).and_then(Course::read)?;
    let steer = fields.get(&F_STEER).and_then(Steer::read);
    let first = || course.stations.first().map(|s| s.at);
    steer.map(|s| s.home()).or_else(first)
}

/// `r`, the refusal of an act on `thing` ([`act`]), in words of its own for what is on no course: a boat, which lies where
/// nothing floats it, and a thing whose kind says of no way to be driven (a chair, whatever it rolls on).
pub fn aground(live: &Tree, entries: &Json, thing: Option<Id>, r: Refusal) -> Refusal {
    let node = thing.and_then(|t| live.node(live.handle(t)?));
    let still = |n: &replica::tree::NodeRef<'_>| home_of(n.fields()).is_none();
    let Some(n) = node.filter(|n| r.name == "not-a-carrier" && still(n)) else {
        return r;
    };
    let kind = n.kind().as_str();
    let Some(entry) = crate::edit_places::entry_of(live, entries, kind, n.fields()) else {
        return r;
    };
    if crate::courses::boat_speed(&entry).is_some() {
        return refusal(
            "not-a-carrier",
            format!(
                "{} lies on no open water that is {} mm deep or more, so it does not float and goes nowhere; next: whoever \
                 placed it moves it to deeper water",
                show(n.id()),
                sim::courses::punts::FLOAT_DEPTH / 1_000
            ),
        );
    }
    if entry.get("vehicle").is_some() {
        return r;
    }
    let own = match replica::kinds::defined::entry_named(live, kind) {
        Some(_) => {
            "; whoever made its kind can give it a vehicle section, which says how it is driven"
        }
        None => "",
    };
    refusal(
        "not-a-carrier",
        format!(
            "{} is not a thing one drives: it stays where it is put; next: rise, then walk or take one that is driven{own}",
            show(n.id())
        ),
    )
}

/// Whether `a` and `b` are one place on the ground, whatever their heights: a boat's home lies on the water, and it is put
/// down on the bed.
pub fn one_place(a: Vec3, b: Vec3) -> bool {
    (a.x, a.z) == (b.x, b.z)
}

/// #11169: `thing` takes up `course`, its own where it was put down, from `now` ([`Slots::give_course`]): at its home, so
/// a balloon stands there for its boarding minute first. With no course it goes on none any more: a boat put on dry
/// ground. What it was on before, and who steered it, is over with either. Nothing for one that is gone, that stands
/// elsewhere by now, or that has its home there already and goes on its course: it goes on as it goes. While somebody is
/// aboard one that is on a course it goes on with them too, and is given this one when it is empty: its water may be
/// taken away while they are out on it, and it jumps nowhere with them.
pub fn begin(
    live: &Tree,
    slots: &mut Slots,
    (thing, course): (Id, Option<Course>),
    now: Micros,
) -> Option<Effect> {
    let n = live.handle(thing).and_then(|h| live.node(h))?;
    let (at, fields) = (n.place()?.position, n.fields());
    let had = home_of(fields);
    if had.is_some() && !slots.holders(thing).is_empty() {
        slots.give_course(thing, course);
        return None;
    }
    let none = || Value::Map(BTreeMap::new());
    let mut changes = match &course {
        None => {
            had?;
            vec![set(thing, F_COURSE, none())]
        }
        Some(c) => {
            let home = c.stations.first()?.at;
            if !one_place(home, at) {
                eprintln!(
                    "worldd: {} moved before its course was given: none given",
                    show(thing)
                );
                return None;
            }
            if had.is_some_and(|h| one_place(h, home)) && slots.moves(thing) {
                return None;
            }
            let c = Course {
                t0: now,
                ..c.clone()
            };
            if let Err(r) = slots.moving(thing, &c, home) {
                eprintln!("worldd: {}'s course is not given: {r}", show(thing));
                return None;
            }
            vec![set(thing, F_COURSE, c.to_value())]
        }
    };
    if fields.get(&F_STEER).and_then(Steer::read).is_some() {
        changes.push(set(thing, F_STEER, none()));
    }
    if course.is_none() {
        slots.stands(thing);
    }
    entry(live, thing, changes, now, Cause::World, Actor::World)
        .inspect_err(|r| eprintln!("worldd: {}'s course is not written: {r}", show(thing)))
        .ok()
}

/// The steered punts of `steered` that stand at their home at `now` with nobody aboard take up their own loop again
/// from `now`: one entry of the world's each, their courses handed to the slots. A punt no longer steered is dropped.
pub fn settle(
    live: &Tree,
    slots: &mut Slots,
    steered: &mut BTreeSet<Id>,
    now: Micros,
) -> Vec<Effect> {
    let mut out = Vec::new();
    let mut done = Vec::new();
    for &punt in steered.iter() {
        let Some(node) = live.handle(punt).and_then(|h| live.node(h)) else {
            done.push(punt);
            continue;
        };
        let (Some(s), Some(course)) = (
            node.fields().get(&F_STEER).and_then(Steer::read),
            node.fields().get(&F_COURSE).and_then(Course::read),
        ) else {
            done.push(punt);
            continue;
        };
        let home = s.home();
        let Ok(t) = course.load() else { continue };
        let stopped = matches!(t.stopped(now), Ok(Some(_)));
        let at_home = t.at(now).is_ok_and(|(p, _)| p == home);
        if stopped
            && !at_home
            && now >= course.t0.saturating_add(course.within).saturating_add(HOLD)
        {
            // The hold ran out: rowed home along its wake, its rider (if any) carried.
            let (here, _) = t.at(now).unwrap_or((home, Vec3::ZERO));
            let way: Vec<(Vec3, Micros)> = punts::back(&s).into_iter().map(|p| (p, 0)).collect();
            let speed = punts::ROWING.max(s.own.speed);
            let back = punts::once_through(here, &way, now, speed).and_then(|c| {
                let e = entry(
                    live,
                    punt,
                    vec![set(punt, F_COURSE, c.to_value())],
                    now,
                    Cause::World,
                    Actor::World,
                )?;
                slots.moving(punt, &c, home)?;
                Ok(e)
            });
            match back {
                Ok(e) => out.push(e),
                Err(r) => eprintln!("worldd: {} holds where it is: {r}", show(punt)),
            }
            continue;
        }
        if !(stopped && at_home && slots.holders(punt).is_empty()) {
            continue;
        }
        let own = Course { t0: now, ..s.own };
        let e = entry(
            live,
            punt,
            vec![
                set(punt, F_COURSE, own.to_value()),
                set(punt, F_STEER, Value::Map(BTreeMap::new())),
            ],
            now,
            Cause::World,
            Actor::World,
        );
        match (e, slots.moving(punt, &own, home)) {
            (Ok(e), Ok(())) => {
                out.push(e);
                done.push(punt);
            }
            (Err(r), _) | (_, Err(r)) => eprintln!("worldd: {} keeps its course: {r}", show(punt)),
        }
    }
    for p in done {
        steered.remove(&p);
    }
    out
}

/// After a start: every thing on a course in `live` is handed to the slots with its course as the log left it, its home
/// its own loop's first station; the steered ones are returned. The world's own node is no thing and is not asked: its
/// field of [`F_SEAT_COURSES`]' number is the date of its sky ([`replica::sky::F_SKY_DATE`]), which a start would empty.
pub fn restore(live: &Tree, slots: &mut Slots) -> R<BTreeSet<Id>> {
    let mut steered = BTreeSet::new();
    let mut stack = live.children(live.root()).unwrap_or(&[]).to_vec();
    while let Some(h) = stack.pop() {
        stack.extend(live.children(h).unwrap_or(&[]).iter().copied());
        let Some(n) = live.node(h) else { continue };
        // #10108: the courses of its seats as an earlier start wrote them. Its entry may be another since, with none.
        if n.fields().contains_key(&F_SEAT_COURSES) {
            slots.runs_written(n.id());
        }
        let Some(course) = n.fields().get(&F_COURSE).and_then(Course::read) else {
            continue;
        };
        // One that goes from stop to stop stands where it was last put down; its stops are said by `crate::lines`.
        if let Some(c) = n.fields().get(&F_CALLS).and_then(Calls::read) {
            let stops = crate::lines::stops_of(live, &c);
            let home = n.place().map_or(Vec3::ZERO, |p| p.position);
            slots.calls(n.id(), &course, home, stops, 0)?;
            slots.stays(n.id(), c.alone.is_some());
            continue;
        }
        // One somebody drives over the ground is the engine's to go on with ([`crate::engine::driven`]).
        if crate::engine::driven::order_of(n.fields()).is_some() {
            slots.drives(n.id(), &course)?;
            continue;
        }
        let home = match n.fields().get(&F_STEER).and_then(Steer::read) {
            Some(s) => {
                steered.insert(n.id());
                s.home()
            }
            None => course.stations.first().map_or(Vec3::ZERO, |s| s.at),
        };
        slots.moving(n.id(), &course, home)?;
    }
    Ok(steered)
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::ids::Scope;

    /// A boat steered again and again while it rows (#4932) goes on from where it is each time: it stands only where the
    /// last leg ends. What a thing driven over the ground does before the end of its way is no matter of its.
    #[test]
    fn a_boat_steered_anew_under_way_stands_nowhere_between() {
        const M: i64 = 1_000_000;
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        let at = |x: i64, z: i64| Vec3::new(x * M, 0, z * M);
        let own = punts::once_through(at(0, 0), &[(at(0, 10), 0)], 0, punts::ROWING).unwrap();
        let (mut course, mut steer) = (own, None);
        let (mut now, mut stood) = (5 * M, 0);
        for to in [at(0, 20), at(15, 25), at(-10, 5), at(-10, -30), at(30, -30)] {
            let here = course.load().unwrap().at(now).unwrap().0;
            let (ask, by) = (Ask::Steer, id(2));
            let (next, s) = plan(ask, id(1), &course, steer, by, here, Some(to), now).unwrap();
            assert_eq!(next.t0, now, "on at once");
            let table = next.load().unwrap();
            assert_eq!(table.at(now).unwrap().0, here, "from where it is");
            for t in (now..now + 6 * M).step_by(50_000) {
                stood += usize::from(table.at(t).unwrap().0 == table.at(t + 50_000).unwrap().0);
            }
            (course, steer, now) = (next, Some(s), now + 6 * M);
        }
        assert_eq!(stood, 0, "ticks it stood in while it was steered on");
        // With nobody steering it on it comes to the last place, and holds there.
        let table = course.load().unwrap();
        let comes = (now..).step_by(50_000).take(10_000);
        let end = comes
            .map(|t| table.at(t).unwrap().0)
            .find(|p| *p == at(30, -30));
        assert!(end.is_some(), "it comes to where it was steered last");
    }

    /// #12171: a second trip from the bank with the riders still in it comes home along its own wake, by its home once and
    /// last, and never round the first trip again: a boat that waits at its bank, and a balloon first steered in mid-lap,
    /// whose lap it then flew to its end; after a stop out there and after a landing on the way.
    #[test]
    fn i12171_a_second_trip_never_goes_round_the_first_again() {
        use replica::schedule::course::{Shape, Station};
        const M: i64 = 1_000_000;
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        let at = |x: i64, z: i64| Vec3::new(x * M, 0, z * M);
        let stands = |at, s: i64| Station { at, dwell: s * M };
        let lap = |stations| Course {
            stations,
            shape: Shape::Loop,
            speed: punts::ROWING,
            t0: 0,
            within: 1_000 * M,
            going: Default::default(),
        };
        let boat = lap(vec![stands(at(0, 0), 600), stands(at(0, 1), 0)]);
        let balloon = lap(vec![
            stands(at(0, 0), 60),
            stands(at(20, 0), 0),
            stands(at(20, 20), 0),
        ]);
        // Steered 5 s in, on its bank; 80 s in, on its lap's first leg.
        for (own, first) in [(boat, 5 * M), (balloon, 80 * M)] {
            let here = |c: &Course, t| c.load().unwrap().at(t).unwrap().0;
            let ask = |ask, c: &Course, s, to, t| {
                plan(ask, id(1), c, s, id(2), here(c, t), to, t).unwrap()
            };
            let far = Some(at(-10, 10));
            let (c, s) = ask(Ask::Steer, &own, None, far, first);
            let (c, s) = ask(Ask::Land, &c, Some(s), None, first + 5 * M);
            let landed = c.t0 + c.within + M;
            assert_eq!(here(&c, landed), at(0, 0), "landed");

            let to = at(-20, 0);
            let (out, s) = ask(Ask::Steer, &c, Some(s), Some(to), landed);
            let way: Vec<Vec3> = out.stations.iter().map(|s| s.at).collect();
            assert_eq!(way, [at(0, 0), to, at(0, 0)], "out and home");
            for what in [Ask::Stop, Ask::Land] {
                let t = landed + 5 * M;
                let (c, _) = ask(what, &out, Some(s.clone()), None, t);
                let way: Vec<Vec3> = c.stations.iter().map(|s| s.at).collect();
                assert_eq!(way, [here(&out, t), at(0, 0)], "{what:?}: straight home");
            }
        }
    }
}
