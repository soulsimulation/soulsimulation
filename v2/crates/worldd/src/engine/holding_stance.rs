//! A standing holder keeps both hands on the part while rounding its end.
//! Check the actual supported steps again as the world takes them.
use super::ByRevision;
use super::{Engine, carry_room, fixed_seated, holds_on, root_at, stance_reaches, stands, turning};
use replica::ids::Id;
use replica::kinds::sizes::Build;
use replica::pose::{Quat, Vec3};
use replica::time::Micros;
use replica::tree::Tree;
use sim::activity::carry::{Fixed, grips};
use sim::controller::{Controller, Track};
use sim::ground::scene::{Xform, slot_point, xform_to};
use sim::mover::Body;
use sim::walk::town::Town;
use std::collections::BTreeMap;

pub(super) fn inverse(x: Xform, p: Vec3) -> Option<Vec3> {
    let [w, i, j, k] = x.rot.parts();
    let inv = Quat::new(w, -i, -j, -k)
        .or_else(|_| Quat::new(-w, i, j, k))
        .ok()?;
    inv.rotate(p.minus(x.pos).ok()?).ok()
}

pub(super) fn part_pose(tree: &Tree, part: Id, ground: Id) -> Option<Xform> {
    xform_to(tree, tree.handle(part)?, tree.handle(ground)?).ok()
}

/// A separating axis for the entire step of a round body against a fixed outline.
/// On a normal to any edge, both endpoints must clear every corner on the same
/// side by a radius. Projection is linear between the endpoints. Round the
/// normal's length up and keep uncertain contacts blocked.
fn apart_on_edge(q: &sim::activity::carry::Quad, a: Vec3, b: Vec3, radius: i64) -> bool {
    (0..4).any(|i| {
        let ([x, z], [u, v]) = (q[i], q[(i + 1) % 4]);
        let (nx, nz) = (i128::from(v) - i128::from(z), i128::from(x) - i128::from(u));
        // With components at most 2^60 the squared length is at most 2^121,
        // and even a full-range i64 point projects to at most 2^124 in magnitude.
        // The largest body's radius is under 2^21 µm. Ignore an unusable axis.
        if nx.abs().max(nz.abs()) > 1 << 60 {
            return false;
        }
        let pad = i128::from(radius) * ((nx * nx + nz * nz).isqrt() + 1);
        let project = |x: i64, z: i64| nx * i128::from(x) + nz * i128::from(z);
        let (p, t) = (project(a.x, a.z), project(b.x, b.z));
        q.iter().all(|&[x, z]| project(x, z) + pad < p.min(t))
            || q.iter().all(|&[x, z]| project(x, z) - pad > p.max(t))
    })
}

/// The root's actual step, enclosed by a rectangle. Keep the walking cutoff
/// previously applied while collecting the boxes. Loads use their own height
/// span and can meet material below this step.
fn clear(fixed: &Fixed, build: Build, a: Vec3, b: Vec3) -> bool {
    let r = build.size.radius_mm() * 1000;
    let (l, h) = (a.x.min(b.x) - r, a.x.max(b.x) + r);
    let (n, f) = (a.z.min(b.z) - r, a.z.max(b.z) + r);
    let band = [
        build.hover_mm.max(sim::ground::BODY_LOW) * 1000,
        (build.hover_mm + build.height_mm) * 1000,
    ];
    let bounds = [[l, n], [h, n], [h, f], [l, f]];
    // Keep the spatial index and height band. Each successful separation
    // excludes one distinct outline from the next query, even if several
    // solids share it. With no hit the first query ends the check.
    let mut apart = Vec::new();
    while let Some(q) = fixed.hit_but(&bounds, band, &apart) {
        if !apart_on_edge(q, a, b, r) {
            return false;
        }
        apart.push(*q);
    }
    true
}

/// One holder's own swept body, including the other holders and workers outside its activity. A body in a place is
/// where `places_at` has it (#9097); one whose place is not known is left out, as a carry's step leaves it out.
fn body_clear(
    tree: &Tree,
    ground: Id,
    c: &Controller,
    path: &dyn Fn(Id) -> Option<[Body; 2]>,
    id: Id,
    places_at: &carry_room::PlacesAt,
) -> bool {
    carry_room::body_path(tree, ground, c, path, id, Some(places_at))
        .is_some_and(|p| body_met(p, others(tree, ground, c, path, id, places_at)).is_none())
}

/// Another body, and the way it goes meanwhile: none when that can't be read, and it is in the way of every step.
type Other = (Id, Option<carry_room::Path>);

/// Every body but `id`, in order.
fn others<'a>(
    tree: &'a Tree,
    ground: Id,
    c: &'a Controller,
    path: &'a dyn Fn(Id) -> Option<[Body; 2]>,
    id: Id,
    places_at: &'a carry_room::PlacesAt,
) -> impl Iterator<Item = Other> + 'a {
    let known = move |b: &Id| *b != id && !carry_room::place_unknown(c, places_at, *b);
    c.ids().filter(known).map(move |b| {
        let way = carry_room::body_path(tree, ground, c, path, b, Some(places_at));
        (b, way)
    })
}

/// The first of `others` in the way of a step.
fn body_met(step: carry_room::Path, others: impl IntoIterator<Item = Other>) -> Option<Id> {
    let meets = |(_, way): &Other| way.is_none_or(|q| !carry_room::apart(step, q));
    others.into_iter().find(meets).map(|(b, _)| b)
}

/// The bodies that `body`, who holds a part, can meet from anywhere its hands still reach it, each standing where it
/// stands now: read once for all the ways judged at one moment, however many bodies the world has.
pub(super) fn standing_near(
    tree: &Tree,
    ground: Id,
    c: &Controller,
    body: Id,
    places_at: &carry_room::PlacesAt,
) -> Vec<Other> {
    // Where it stands and where it goes both lie within reach of the same hold.
    const ABOUT: i64 = 2 * sim::activity::carry::GRIP_REACH + carry_room::SWEEP_ROUNDING;
    let still = |b: Id| Some([*c.body(b)?; 2]);
    let own = carry_room::body_path(tree, ground, c, &still, body, Some(places_at));
    let far = |(_, way): &Other| {
        (own.as_ref().zip(way.as_ref())).is_some_and(|(a, b)| carry_room::apart_by(a, b, ABOUT))
    };
    others(tree, ground, c, &still, body, places_at)
        .filter(|o| !far(o))
        .collect()
}

/// What keeps a holder from a stand, or from the way there (#11474).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::engine) enum Kept {
    /// Its hands don't reach the part from there.
    Reach,
    /// It can't walk there: no ground for it, or none that leads there.
    Ground,
    /// Something at rest is in its way.
    Thing,
    /// This body is in its way.
    Body(Id),
}

/// One holder where it stands, and all its steps are judged against: the one judge of a holder's way, for the stance
/// the world gives it and for the list of its stands ([`super::holder_stands`]).
pub(super) struct Holder<'a> {
    pub(super) tree: &'a Tree,
    pub(super) c: &'a Controller,
    pub(super) town: &'a Town,
    pub(super) walls: &'a Fixed,
    pub(super) places_at: &'a carry_room::PlacesAt,
    /// Who stands near it ([`standing_near`]).
    pub(super) others: Vec<Other>,
    pub(super) dt: Micros,
    pub(super) now: Micros,
    pub(super) body: Id,
    pub(super) build: Build,
    pub(super) ground: Id,
    pub(super) feet: Vec3,
    /// Its hands on the part, on `ground`.
    pub(super) hands: [Vec3; 2],
}

impl Holder<'_> {
    /// Its way along `line`, and each place on it, the last first; or what keeps it from it.
    pub(super) fn way(&self, line: Vec<Vec3>) -> Result<(Track, Vec<Vec3>), Kept> {
        let (c, body) = (self.c, self.body);
        if !stance_reaches(self.feet, &line, self.hands) {
            return Err(Kept::Reach);
        }
        let line = line
            .into_iter()
            .map(|p| root_at(c, body, p).map_err(|_| Kept::Ground))
            .collect::<Result<Vec<_>, _>>()?;
        let track = Track {
            link: None,
            line,
            speed: crate::assembly::SET_IN_PACE,
            to: self.ground,
            arrive: None,
            hold: false,
        };
        let trace = turning::check_track_support(c, body, &track, self.town, self.dt, self.now)
            .map_err(|_| Kept::Ground)?;
        for w in trace.windows(2) {
            let (from, to) = (w[0].pose.position, w[1].pose.position);
            if !stance_reaches(to, &[], self.hands) {
                return Err(Kept::Reach);
            }
            if !clear(self.walls, self.build, from, to) {
                return Err(Kept::Thing);
            }
            let step = |_| Some([w[0], w[1]]);
            let at = Some(self.places_at);
            let met = match carry_room::body_path(self.tree, self.ground, c, &step, body, at) {
                Some(step) => body_met(step, self.others.iter().copied()),
                None => Some(body),
            };
            if let Some(met) = met {
                return Err(Kept::Body(met));
            }
        }
        Ok((
            track,
            trace.into_iter().rev().map(|m| m.pose.position).collect(),
        ))
    }
}

/// The controller alone moves the holder. Keep the supported trace for comparison
/// at admission, including when a controller tick goes across the bend.
pub(super) struct Stance {
    activity: Id,
    part: Id,
    grip: grips::Hold,
    build: Build,
    pub(super) ground: Id,
    pose: Xform,
    version: u64,
    face: Vec3,
    trace: Vec<Vec3>,
    stopped: bool,
    generation: u64,
}

impl Stance {
    /// The stance of holder `h`, whose `hold` is on `part` as it stands at `pose`: along `trace` (its end first), facing
    /// `face` once there.
    pub(super) fn of(
        h: &Holder<'_>,
        (activity, part, grip): (Id, Id, grips::Hold),
        (pose, face): (Xform, Vec3),
        trace: Vec<Vec3>,
    ) -> Self {
        Stance {
            activity,
            part,
            grip,
            build: h.build,
            ground: h.ground,
            pose,
            version: h.town.versions.of(h.ground),
            face,
            trace,
            stopped: false,
            generation: 0,
        }
    }

    /// The world has taken it up: the track it drives is `generation`.
    pub(super) fn taken(mut self, generation: u64) -> Self {
        self.generation = generation;
        self
    }

    pub(super) fn check_ground(&mut self, v: &sim::ground::Versions) {
        self.stopped |= self.version != v.of(self.ground);
    }

    fn current(&self, tree: &Tree, c: &Controller) -> bool {
        c.build(self.grip.body) == Some(self.build)
            && part_pose(tree, self.part, self.ground)
                .is_some_and(|x| x.pos == self.pose.pos && x.rot == self.pose.rot)
            && holds_on(tree, self.activity).is_some_and(|h| {
                h.phase == grips::HELD && h.load == self.part && h.holds.contains(&self.grip)
            })
    }

    pub(super) fn arrived(&self) -> bool {
        self.trace.len() == 1
    }

    pub(super) fn installed(&self, c: &Controller) -> bool {
        c.activity_track_generation(self.grip.body, self.activity) == Some(self.generation)
            && c.track_line(self.grip.body).and_then(|l| l.last()) == self.trace.first()
    }

    pub(super) fn admit(
        &mut self,
        tree: &Tree,
        c: &Controller,
        walls: Option<&Fixed>,
        loads: &BTreeMap<Id, (Id, Option<carry_room::Sweep>)>,
        path: &dyn Fn(Id) -> Option<[Body; 2]>,
        places_at: &carry_room::PlacesAt,
    ) -> bool {
        let b = self.grip.body;
        if !self.installed(c) {
            return true;
        }
        let matches = path(b).is_some_and(|[a, z]| {
            let mut trace = self.trace.iter().rev();
            a.pose.frame == z.pose.frame
                && a.pose.frame.node == self.ground
                && a.pose.support == z.pose.support
                && trace.next() == Some(&a.pose.position)
                && trace.next() == Some(&z.pose.position)
                && walls.is_some_and(|f| clear(f, self.build, a.pose.position, z.pose.position))
        });
        if self.stopped
            || !matches
            || !self.current(tree, c)
            || !body_clear(tree, self.ground, c, path, b, places_at)
            || !carry_room::avoids(loads, b, tree, c, path, std::iter::once(b))
        {
            self.stopped = true;
            return false;
        }
        self.trace.pop();
        true
    }

    fn keep(&mut self, tree: &Tree, c: &mut Controller, town: &Town) -> bool {
        let b = self.grip.body;
        if !self.installed(c) {
            if !c.carried(b)
                && self.arrived()
                && self.current(tree, c)
                && c.body(b).is_some_and(|m| m.pose.position == self.trace[0])
                && let Ok((_, at)) = stands(c, b)
                && let Some(f) = sim::controller::facing_toward(at, self.face)
            {
                let _ = c.face(b, f);
            }
            return false;
        }
        if !self.stopped && self.current(tree, c) {
            return true;
        }
        // No retry or ownership transfer. Cancel only the track still ours and
        // keep the exact current footing. An unrelated replacement is untouched.
        self.stopped = true;
        if let Some(floors) = c.build(b).and_then(|v| town.surfaces_for(v.size))
            && let Ok(Some(cancel)) = c.prepare_activity_track_cancel(b, self.activity, floors)
        {
            c.cancel_activity_track(cancel);
        }
        self.installed(c)
    }
}

/// Check an authorized holder on the same controller and class surfaces as
/// a turn. Try the direct way, then rounding the end. There is no reroute
/// once installed, and no change to the part or to any other worker.
struct Approach<'a> {
    side: Side,
    tree: &'a Tree,
    town: &'a Town,
    dt: Micros,
    now: Micros,
    activity: Id,
    part: Id,
    /// #9097: where each body in a place is, read once for the tick.
    places_at: &'a carry_room::PlacesAt,
    /// Where the part's entry stands its holders (`crew.hold_mm`, µm, the left's then the right's) and the side of
    /// its plane they stand on, when it says ([`Engine::hold_said`], #9091).
    said: Option<([Vec3; 2], i64)>,
}

impl Approach<'_> {
    fn preview(&self, c: &Controller, grip: grips::Hold, walls: &Fixed) -> Option<(Track, Stance)> {
        let body = grip.body;
        let build = c.build(body)?;
        let (ground, feet) = stands(c, body).ok()?;
        let x = part_pose(self.tree, self.part, ground)?;
        // #9091: the place the entry says, as the build took the part there; else HOLD_STAND beyond its edge.
        let (at, face) = match self.said {
            Some((places, side)) => {
                let said = places[usize::from(grip.hands[0].x >= 0)];
                grips::stance_said(
                    &grip,
                    build.size,
                    said,
                    if side == 0 { said.z } else { side },
                )?
            }
            None => grips::stance_for(&grip, build.size)?,
        };
        let local = inverse(x, feet)?;
        let flat = |p: Vec3| x.point(p).ok().map(|p| Vec3::new(p.x, feet.y, p.z));
        let (to, face, round) = (flat(at)?, flat(face)?, flat(Vec3::new(at.x, 0, local.z))?);
        let [Ok(a), Ok(b)] = grip.hands.map(|p| x.point(p)) else {
            return None;
        };
        if [a, b]
            .iter()
            .any(|p| p.y - feet.y > sim::slots::standing_reach(build))
        {
            return None;
        }
        let holder = Holder {
            tree: self.tree,
            c,
            town: self.town,
            walls,
            places_at: self.places_at,
            others: standing_near(self.tree, ground, c, body, self.places_at),
            dt: self.dt,
            now: self.now,
            body,
            build,
            ground,
            feet,
            hands: [a, b],
        };
        let preview = |line: Vec<Vec3>| holder.way(line).ok();
        let (track, trace) = if self.side.out != 0 {
            let r = build.size.radius_mm() * 1000;
            let contact = grip.hands[0].x;
            let margin = (contact - at.x).abs().max(r);
            let z = self.side.middle + self.side.out * (self.side.half + margin);
            let inner = contact.signum() * (contact.abs() - r).max(margin);
            if contact == 0 || inner.abs() >= at.x.abs() {
                return None;
            }
            let bend = flat(Vec3::new(at.x, 0, z))?;
            if self.side.outside {
                if feet == bend {
                    return None;
                }
                preview(vec![bend]).or_else(|| preview(vec![round, bend]))?
            } else {
                let end = flat(Vec3::new(inner, 0, z))?;
                let inside = self.side.inset(contact, inner, build).and_then(flat);
                if inside.unwrap_or(end) == feet {
                    return None;
                }
                let follow = |target: Option<Vec3>| {
                    let line = |mut via: Vec<Vec3>| {
                        via.extend(target);
                        preview(via)
                    };
                    if feet == end {
                        return target.and_then(|p| preview(vec![p]));
                    }
                    // A switch to the other face must go back around the end.
                    line(vec![bend, end]).or_else(|| line(vec![round, bend, end]))
                };
                inside
                    .and_then(|v| follow(Some(v)))
                    .or_else(|| follow(None))?
            }
        } else {
            preview(vec![to]).or_else(|| preview(vec![round, to]))?
        };
        let hold = (self.activity, self.part, grip);
        let stance = Stance::of(&holder, hold, (x, face), trace);
        Some((track, stance))
    }
}

#[derive(Clone, Copy)]
struct Side {
    outside: bool,
    x: i64,
    carrier: Option<replica::kinds::sizes::Size>,
    middle: i64,
    half: i64,
    out: i64,
}

impl Side {
    /// Whether one who stands at `at` in the part's own frame, its hands on the part at `contact` along it, is in front
    /// of its free face: past that face, and in from the end.
    fn in_front(self, at: Vec3, contact: i64) -> bool {
        self.out * (at.z - self.middle) > self.half && at.x.abs() < contact.abs()
    }

    /// Leave room for the incoming end carrier between the holder and
    /// the connection. For loose stock, plan for a peer of the same size.
    /// Admission still checks every real body and both hands on each step.
    fn inset(self, contact: i64, inner: i64, build: Build) -> Option<Vec3> {
        let radius = build.size.radius_mm() * 1000;
        let gap = build.size.apart_mm(self.carrier.unwrap_or(build.size)) * 1000;
        let limit = self.x * contact.signum() - gap;
        if limit >= inner.abs() || limit <= radius {
            return None;
        }
        // On this face, intersect the strip clear of the part with the
        // reach circle around the contact. Keep space for a second holder
        // at the opposite end. Aim inside both intervals, away from tangency.
        let near = self.half + radius;
        let reach = i128::from(sim::activity::carry::GRIP_REACH).pow(2);
        let span = |d: i64| {
            (reach - i128::from(d).pow(2))
                .checked_isqrt()
                .and_then(|s| i64::try_from(s).ok())
        };
        let pair = build.size.apart_mm(build.size) * 500;
        let min = pair.max(contact.abs() - span(self.middle + self.out * near)?);
        if min >= limit {
            return None;
        }
        let x = (min + limit) / 2;
        let far = span(contact.abs() - x)? - self.out * self.middle;
        if far <= near {
            return None;
        }
        Some(Vec3::new(
            contact.signum() * x,
            0,
            self.middle + self.out * ((near + far) / 2),
        ))
    }
}

/// How often the holders of a take-apart's standing parts are looked at with nothing under way
/// ([`Engine::holders_due`]).
const HOLDERS_AGAIN: Micros = 1_000_000;

/// Nearer than this to the plane through the origin of what it is seated in, a part is level with it, µm: 1 mm, as a
/// Soul's client counts it (`carry.mjs`, `LEVEL`), so the rounding of a turned pose picks no side.
const LEVEL: i64 = 1_000;

/// The side of its plane a seated part's holders stand on, for its middle `off` µm from that origin along its own z:
/// away from it, + when level.
fn outer_side(off: i64) -> i64 {
    if off <= -LEVEL { -1 } else { 1 }
}

/// The face of a standing part, by its sign along the part's own z, that nothing `hangs` on (its - face, then its +)
/// while something does on the other: 0 where there is none.
fn free_face(hangs: [bool; 2]) -> i64 {
    match hangs {
        [true, false] => 1,
        [false, true] => -1,
        _ => 0,
    }
}

impl Engine {
    /// Where `part`'s entry stands its holders (`crew.hold_mm`, µm), and the side of its plane they stand on: away
    /// from the origin of what it is seated in (the side its middle lies from there, in the part's own frame; level
    /// with it, +: [`outer_side`]), as a Soul's client does (`carry.mjs`, `holdSpot`); 0 when it is seated
    /// in nothing, each holder on the side its own z says, as the build stands it. `Ok(None)` only when the entry says
    /// no `hold_mm` (its holders stand at [`grips::stance_for`]); an entry that says it but cannot be placed is
    /// refused by name, never held from a second place (#9091).
    pub(super) fn hold_said(
        &self,
        t: &Tree,
        part: Id,
        ground: Id,
    ) -> Result<Option<([Vec3; 2], i64)>, &'static str> {
        let Some(node) = t.handle(part).and_then(|h| t.node(h)) else {
            return Err("part-unseen");
        };
        let kind = node.kind().as_str();
        let Some(entry) = self.entries.get(replica::world_model::plain(kind)) else {
            return Ok(None);
        };
        let Some([left, right]) = replica::kinds::crew::Crew::read(entry)
            .map_err(|_| "crew-unread")?
            .and_then(|c| c.hold_mm)
        else {
            return Ok(None);
        };
        let um = |p: [i64; 3]| {
            Some(Vec3::new(
                p[0].checked_mul(1000)?,
                0,
                p[2].checked_mul(1000)?,
            ))
        };
        let (Some(l), Some(r)) = (um(left), um(right)) else {
            return Err("hold-out-of-range");
        };
        let side = match node.parent().filter(|&p| p != ground) {
            Some(within) => {
                let from = part_pose(t, part, ground)
                    .zip(part_pose(t, within, ground))
                    .and_then(|(x, w)| inverse(x, w.pos))
                    .ok_or("hold-unplaced")?;
                let middle = self.loads.for_kind(kind).ok_or("hold-unloaded")?.middle;
                outer_side(middle.z - from.z)
            }
            None => 0,
        };
        Ok(Some(([l, r], side)))
    }

    fn incoming(
        &self,
        t: &Tree,
        (activity, part): (Id, Id),
        ground: Id,
        initial: bool,
    ) -> Option<(Side, Option<Id>)> {
        let id = t.handle(part)?;
        let node = t.node(id)?;
        let load = self.loads.for_kind(node.kind().as_str())?;
        let (middle, half) = (load.middle.z, load.half.z);
        let mut side = Side {
            outside: false,
            x: 0,
            carrier: None,
            middle,
            half,
            out: 0,
        };
        let Some(slot) = node.slot() else {
            return Some((side, None));
        };
        let site = node.parent()?;
        let parent = t.handle(site)?;
        let x = xform_to(t, id, parent).ok()?;
        let frame = part_pose(t, site, ground)?;
        let asm = self.asm.as_ref()?;
        let plan = t.node(parent)?;
        let kind = plan.kind().as_str();
        let connections = |n| asm.structure().plan_joins(kind, n);
        let joins = connections(slot);
        // An overhead connection still needs room for the workers beneath it.
        // A support on the far end can itself carry a continuation.
        // Keep the end stances when either support needs both faces.
        let depth = |n| inverse(x, slot_point(t, parent, n)?).map(|p| p.z);
        // Whether it, or the support at the far end of what joins it, has connections on both its faces.
        let both_faces = || {
            let supports = connections(slot)
                .into_iter()
                .flat_map(&connections)
                .chain([slot]);
            for support in supports {
                if support != slot
                    && !self
                        .rules
                        .kinds
                        .get(kind)?
                        .slots
                        .get(&support)?
                        .iter()
                        .any(|k| asm.structure().stands(k))
                {
                    continue;
                }
                let centre = depth(support)?;
                let mut sign = 0;
                for linked in connections(support) {
                    let delta = depth(linked)? - centre;
                    if delta.abs() <= half {
                        continue;
                    }
                    if sign != 0 && sign != delta.signum() {
                        return Some(true);
                    }
                    sign = delta.signum();
                }
            }
            Some(false)
        };
        // #9142: a take-apart brings nothing here. Its holders stand in front of the face that nothing hangs on, in
        // from the end: whoever takes out what hangs on the other face stands at its end, past the edge.
        if self.of_take_apart(t, activity) && both_faces()? {
            let mut hangs = [false; 2];
            for n in joins {
                if crate::assembly::in_slot(t, site, n).is_none() {
                    continue;
                }
                let local = inverse(x, slot_point(t, parent, n)?)?;
                let dz = local.z - middle;
                if dz.abs() > half {
                    hangs[usize::from(dz > 0)] = true;
                    side.x = local.x;
                }
            }
            side.out = free_face(hangs);
            // Once a second while they do not stand there ([`Engine::holders_due`]), and for each part under way:
            // somebody may have been in the way.
            let under_way = || {
                let mut loads = self.carries.values();
                loads.find(|c| c.ground == ground && !c.lowering())
            };
            let again = (!initial && side.out != 0).then(under_way).flatten();
            return Some((side, again.map(|c| c.board)));
        }
        // Only the nearest compatible approach selects a side. All candidates
        // still pass the controller preview, with their actual grips and body.
        let mut best = None;
        let mut dist = i128::MAX;
        for n in joins {
            let point = slot_point(t, parent, n)?;
            let local = inverse(x, point)?;
            let dz = local.z - middle;
            if dz.abs() <= half {
                continue;
            }
            let aim = frame.point(point).ok()?;
            let mut check = |thing: Id, p: Vec3, range: i64| {
                let d = (i128::from(p.x) - i128::from(aim.x)).pow(2)
                    + (i128::from(p.z) - i128::from(aim.z)).pow(2);
                if d <= dist
                    && d < i128::from(range).pow(2)
                    && asm
                        .goal_admits(t, &self.rules, site, n, Some(thing))
                        .is_ok()
                {
                    // Equidistant stock at opposing connections supplies no safe side.
                    if d == dist {
                        if side.out != -dz.signum() {
                            side.out = 0;
                            best = None;
                        }
                        return;
                    }
                    dist = d;
                    best = Some(thing);
                    side.out = -dz.signum();
                    side.x = local.x;
                }
            };
            for c in self.carries.values().filter(|c| c.ground == ground) {
                // Let a moving load come within its length plus two grips'
                // reach. A crew already lowering is leaving the approach.
                if !c.lowering()
                    && let Some((_, at, _)) = c.track.last()
                {
                    check(
                        c.board,
                        *at,
                        2 * (c.load.half_length + sim::activity::carry::GRIP_REACH),
                    )
                }
            }
            // Loose material within a pair of reaches can lift in place.
            // Read it once, when the support is first held.
            if initial {
                for &child in t.children(t.handle(ground)?)?.iter() {
                    let stock = t.node(child)?;
                    if stock.slot().is_some()
                        || self.loads.for_kind(stock.kind().as_str()).is_none()
                    {
                        continue;
                    }
                    if let Some(at) = part_pose(t, stock.id(), ground) {
                        check(stock.id(), at.pos, 2 * sim::activity::carry::GRIP_REACH)
                    }
                }
            }
        }
        // Leave the opposite connection free as well. A carrier can pass when we stay beyond the end of the support.
        side.outside = best.is_some() && both_faces()?;
        Some((side, best))
    }

    /// Whether crew `activity` works for a take-apart.
    pub(super) fn of_take_apart(&self, t: &Tree, activity: Id) -> bool {
        super::steps::member_parent(t, activity)
            .and_then(|a| t.node(t.handle(a)?))
            .is_some_and(|a| self.member_takes_apart(a.kind()))
    }

    /// #9142: the crews of a take-apart that are looked at on the tick at `now`, once in [`HOLDERS_AGAIN`]: who holds a
    /// standing part goes in front of its free face with nothing under way. What comes out next may find no place for
    /// its carriers until the holder has gone from the end.
    pub(super) fn holders_due(&self, t: &Tree, now: Micros) -> Vec<Id> {
        let tick = self.controller_tick.unwrap_or(0);
        if now.rem_euclid(HOLDERS_AGAIN) >= tick {
            return Vec::new();
        }
        let mut ids = self.activities.ids();
        ids.retain(|a| self.of_take_apart(t, *a));
        ids
    }

    pub(super) fn stance_walks(
        &mut self,
        live: &Tree,
        c: &mut Controller,
        town: &Town,
        now: Micros,
    ) {
        self.stance_face.retain(|_, s| s.keep(live, c, town));
        let mut pending = std::mem::take(&mut self.stances);
        let initial = pending.clone();
        if !self.carries.is_empty() {
            pending.extend(self.activities.ids());
        }
        let due = self.holders_due(live, now);
        pending.extend(due.iter().copied());
        let mut released = std::collections::BTreeSet::new();
        // Keep the stance until the transfer or its return has finished.
        // A shared support needs its end free again for the next approach.
        self.approaching.retain(|activity, (p, outside)| {
            if self.carries.values().any(|c| c.board == *p)
                || live
                    .handle(*p)
                    .and_then(|h| live.node(h)?.parent())
                    .is_some_and(|crew| self.asm.as_ref().is_some_and(|a| a.busy(crew)))
            {
                return true;
            }
            if *outside
                && live
                    .handle(*p)
                    .is_some_and(|h| live.node(h).is_some_and(|n| n.slot().is_some()))
            {
                pending.insert(*activity);
                released.insert(*activity);
            }
            false
        });
        let Some(dt) = self.controller_tick else {
            return;
        };
        let mut fixed = BTreeMap::new();
        let mut places_at = None;
        for activity in pending {
            let Some(h) = holds_on(live, activity).filter(|h| h.phase == grips::HELD) else {
                continue;
            };
            if self.half_width(live, h.load).is_none() {
                continue;
            };
            let Some(members) = self.activities.members(activity) else {
                continue;
            };
            let Some(ground) = h
                .holds
                .first()
                .and_then(|g| stands(c, g.body).ok())
                .map(|a| a.0)
            else {
                continue;
            };
            let fresh = initial.contains(&activity);
            if !fresh
                && (self.approaching.contains_key(&activity)
                    || h.holds
                        .iter()
                        .any(|g| self.stance_face.contains_key(&g.body)))
            {
                continue;
            }
            // Only looked at: nothing is under way, and one who stands where it should stays there.
            let mut looked = false;
            let Some((mut side, best)) = self.incoming(live, (activity, h.load), ground, fresh)
            else {
                continue;
            };
            if let Some(p) = best {
                self.approaching.insert(activity, (p, side.outside));
                side.carrier = self
                    .carries
                    .iter()
                    .find(|(_, load)| load.board == p)
                    .and_then(|(id, _)| self.activities.members(*id))
                    .into_iter()
                    .flatten()
                    .filter_map(|m| c.build(m.body).map(|b| b.size))
                    .max_by_key(|s| s.radius_mm());
            } else if !fresh && !released.contains(&activity) {
                if side.out == 0 || !due.contains(&activity) {
                    continue;
                }
                looked = true;
            }
            // #9091: an entry that says where its holders stand is held there or not at all.
            let said = match self.hold_said(live, h.load, ground) {
                Ok(said) => said,
                Err(why) => {
                    eprintln!(
                        "worldd: holding-stance.{why}: {}",
                        replica::world_model::show(h.load)
                    );
                    continue;
                }
            };
            let places_at = &*places_at.get_or_insert_with(|| {
                carry_room::places_at(live, c, Some(&*self.slot_points()), now)
            });
            let approach = Approach {
                side,
                tree: live,
                town,
                dt,
                now,
                activity,
                part: h.load,
                places_at,
                said,
            };
            for grip in h.holds {
                let body = grip.body;
                if c.carried(body) || !members.iter().any(|m| m.body == body) {
                    continue;
                }
                // #11474: one its own build was refused for is moved by [`Engine::holders_give_way`] alone from then on.
                if self.stands_tried.contains_key(&body) {
                    continue;
                }
                let Ok((ground, feet)) = stands(c, body) else {
                    continue;
                };
                let in_front = || {
                    let x = part_pose(live, h.load, ground)?;
                    Some(side.in_front(inverse(x, feet)?, grip.hands[0].x))
                };
                if looked && in_front().unwrap_or(true) {
                    continue;
                }
                let Ok((walls, _)) = fixed
                    .entry(ground)
                    .or_insert_with(|| fixed_seated(live, &self.loads, ground))
                else {
                    continue;
                };
                if let Some((track, stance)) = approach.preview(c, grip, walls)
                    && c.carry_for_activity(body, activity, track).is_ok()
                    && let Some(generation) = c.activity_track_generation(body, activity)
                {
                    self.stance_face.insert(body, stance.taken(generation));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::turning::support_tests::{fixture, humanoid, town};
    use super::*;

    /// #9091: a part under 1 mm off the middle of what it stands in is level with it: +, as a Soul's client has it.
    #[test]
    fn i9091_a_part_under_a_millimetre_off_level_is_held_on_its_plus_side() {
        for off in [0, 1, 1_448_000, -1, -999] {
            assert_eq!(outer_side(off), 1, "{off}");
        }
        for off in [-1_000, -1_448_000] {
            assert_eq!(outer_side(off), -1, "{off}");
        }
    }

    /// #9142: who holds a part of a take-apart stands on the face that nothing hangs on, and at its end while something
    /// hangs on both or on neither.
    #[test]
    fn i9142_a_holder_of_a_take_apart_stands_on_the_free_face() {
        let faces = [[true, false], [false, true], [true, true], [false, false]];
        assert_eq!(faces.map(free_face), [1, -1, 0, 0]);
    }

    /// #9142: at the part's end, or round its corner, one is not yet in front of the free face; nor on the other face.
    #[test]
    fn i9142_a_holder_is_in_front_of_the_free_face_once_it_is_in_from_the_end() {
        for out in [-1, 1] {
            let side = Side {
                outside: false,
                x: 600_000,
                carrier: None,
                middle: 0,
                half: 50_000,
                out,
            };
            for contact in [-610_000, 610_000_i64] {
                let end = contact.signum() * 960_000;
                let stands = |x, z| side.in_front(Vec3::new(x, 0, out * z), contact);
                assert!(!stands(end, 0), "at its end");
                assert!(!stands(end, 390_000), "round the corner");
                assert!(stands(contact.signum() * 350_000, 390_000), "in front");
                assert!(!stands(contact.signum() * 350_000, -390_000), "behind");
            }
        }
    }

    #[test]
    fn inset_needs_space_for_both_workers_on_either_face() {
        use replica::kinds::sizes::Size;
        for sign in [-1, 1] {
            let x = sign * 850_000;
            let hand = sign * 900_000;
            let inner = sign * 620_000;
            for out in [-1, 1] {
                let mut side = Side {
                    outside: false,
                    x,
                    carrier: Some(Size::Standard),
                    middle: 0,
                    half: 50_000,
                    out,
                };
                for size in [Size::Small, Size::Standard] {
                    let build = Build {
                        size,
                        ..Build::STANDARD
                    };
                    let p = side.inset(hand, inner, build).unwrap();
                    assert!(out * p.z > side.half + size.radius_mm() * 1000);
                    assert!(sign * (x - p.x) > size.apart_mm(Size::Standard) * 1000);
                    assert!(2 * p.x.abs() >= size.apart_mm(size) * 1000);
                    assert!(
                        (hand - p.x).pow(2) + p.z.pow(2) <= sim::activity::carry::GRIP_REACH.pow(2)
                    );
                }
                side.carrier = Some(Size::Medium);
                assert!(side.inset(hand, inner, Build::STANDARD).is_none());
                side.carrier = Some(Size::Standard);
                side.half = 300_000;
                assert!(side.inset(hand, inner, Build::STANDARD).is_none());
            }
        }
    }

    #[test]
    fn i9304_an_unusable_axis_cannot_grant_clearance() {
        let large = [
            [i64::MIN, i64::MIN],
            [i64::MAX, i64::MIN],
            [i64::MAX, i64::MAX],
            [i64::MIN, i64::MAX],
        ];
        assert!(!apart_on_edge(&large, Vec3::ZERO, Vec3::ZERO, 280_000));
    }

    /// A holder rounds a partition 350 mm from its end. At 37 degrees a
    /// world-aligned square around its 280 mm radius projects 392 mm.
    #[test]
    fn i9304_a_holder_rounds_a_turned_partition_but_cannot_cut_through_it() {
        for yaw in [0, 37_000, 200_000] {
            let turn = Quat::from_yaw_mdeg(yaw).unwrap();
            let point = |x, z| turn.rotate(Vec3::new(x, 0, z)).unwrap();
            let wall = [
                [-600_000, -40_000],
                [600_000, -40_000],
                [600_000, 40_000],
                [-600_000, 40_000],
            ]
            .map(|[x, z]| {
                let p = point(x, z);
                [p.x, p.z]
            });
            let fixed = Fixed::with_heights(vec![wall], vec![[0, 2_000_000]]);
            let at = point(950_000, 0);
            let bend = point(950_000, 390_000);
            let end = point(350_000, 390_000);
            assert!(clear(&fixed, Build::STANDARD, at, bend), "{yaw}");
            assert!(clear(&fixed, Build::STANDARD, bend, end), "{yaw}");
            assert!(!clear(&fixed, Build::STANDARD, at, end), "{yaw}");
            assert!(
                !clear(&fixed, Build::STANDARD, at, point(870_000, 0)),
                "{yaw}"
            );
            let second = [
                [935_000, 150_000],
                [965_000, 150_000],
                [965_000, 160_000],
                [935_000, 160_000],
            ]
            .map(|[x, z]| {
                let p = point(x, z);
                [p.x, p.z]
            });
            let both = Fixed::with_heights(vec![wall, second], vec![[0, 2_000_000]; 2]);
            assert!(!clear(&both, Build::STANDARD, at, bend), "{yaw}");
        }
    }

    #[test]
    fn a_low_strip_blocks_the_load_before_it_blocks_a_step() {
        let [a, b] = [-310_000, 310_000].map(|x| Vec3::new(x, 0, 0));
        let strip = [
            [-1_000, -40_000],
            [1_000, -40_000],
            [1_000, 40_000],
            [-1_000, 40_000],
        ];
        let step = sim::ground::BODY_LOW * 1000;
        for top in [102_000, step, step + 1] {
            let fixed = Fixed::with_heights(vec![strip], vec![[0, top]]);
            assert!(fixed.hit_but(&strip, [60_000, 2_040_000], &[]).is_some());
            assert_eq!(clear(&fixed, Build::STANDARD, a, b), top <= step);
            assert!(clear(
                &fixed,
                Build {
                    hover_mm: 300,
                    ..Build::STANDARD
                },
                a,
                b
            ));
        }
    }

    #[test]
    fn material_across_the_middle_blocks_an_otherwise_clear_stance() {
        let fixed = Fixed::with_heights(
            vec![[
                [-1_000, -40_000],
                [1_000, -40_000],
                [1_000, 40_000],
                [-1_000, 40_000],
            ]],
            vec![[1_500_000, 1_600_000]],
        );
        let [a, b] = [-310_000, 310_000].map(|x| Vec3::new(x, 0, 0));
        for p in [a, b] {
            assert!(clear(&fixed, Build::STANDARD, p, p));
        }
        assert!(!clear(&fixed, Build::STANDARD, a, b));
        assert!(clear(
            &fixed,
            Build {
                height_mm: 1400,
                ..Build::STANDARD
            },
            a,
            b
        ));
    }

    /// #9097 (R112): a Soul seated in a place its thing lists no point for no longer stops every standing holder.
    /// Where its place's entry puts it (`places_at`), where the holder steps it is in its way; 6 m off it is not; where that is
    /// not known, it is left out, as a carry's step leaves it out. Read as before (the point its thing lists, none), it
    /// stopped every holder in the world, wherever it sat.
    #[test]
    fn i9097_a_body_in_a_place_its_thing_lists_no_point_for_stops_no_holder() {
        let (_, tree, mut c, act) = fixture(None, 400_000);
        let b = act.body;
        let ground = c.body(b).unwrap().pose.frame.node;
        let mut seated = *c.body(b).unwrap();
        seated.id = Id::new(replica::ids::Scope([0x97; 16]), 1).unwrap();
        seated.pose.frame.slot = Some(1);
        seated.pose.support = replica::pose::Support::Slot;
        seated.pose.position = Vec3::ZERO;
        c.add_built(humanoid(), seated, Build::STANDARD).unwrap();
        // The holder steps 1 m along z.
        let path = |id| {
            let m = *c.body(id)?;
            let mut n = m;
            if id == b {
                n.pose.position.z += 1_000_000;
            }
            Some([m, n])
        };
        let clear = |p: &carry_room::PlacesAt| body_clear(&tree, ground, &c, &path, b, p);
        let at = |p: Option<Vec3>| carry_room::PlacesAt::from([((ground, 1), p)]);
        assert!(
            !clear(&Default::default()),
            "read as before: stopped wherever it sits"
        );
        let [_, to] = path(b).unwrap();
        assert!(
            !clear(&at(Some(to.pose.position))),
            "where the holder steps, where its entry puts it"
        );
        assert!(clear(&at(Some(Vec3::new(0, 0, 6_000_000)))), "6 m off");
        assert!(clear(&at(None)), "where it is is not known");
    }

    /// Whoever is left out of [`standing_near`] can't be met anywhere the holder's hands still reach its hold; one it
    /// could meet there is in it, and one some metres off is not, or every step would be judged against a whole world.
    #[test]
    fn i11474_who_a_holder_cannot_meet_is_left_out_of_its_steps() {
        let (mut left, mut kept) = (0, 0);
        for k in 0..60 {
            let far = 1_000_000 + 40_000 * k;
            for at in [(far, 0), (far, far), (0, -far)] {
                let first = fixture(None, 400_000);
                let feet = first.2.body(first.3.body).unwrap().pose.position;
                let third = Vec3::new(feet.x + at.0, feet.y, feet.z + at.1);
                let (_, tree, c, act) = fixture(Some(third), 400_000);
                let b = act.body;
                let ground = c.body(b).unwrap().pose.frame.node;
                let other = c.ids().find(|o| {
                    let p = c.body(*o).unwrap().pose.position;
                    (p.x, p.z) == (third.x, third.z)
                });
                let other = other.unwrap();
                let near = standing_near(&tree, ground, &c, b, &Default::default());
                let near = near.iter().any(|o| o.0 == other);
                // From one side of a hold it can just reach to the other.
                let reach = 2 * sim::activity::carry::GRIP_REACH;
                let mut meets = false;
                for to in [(reach, 0), (reach, reach), (0, -reach)] {
                    let step = |id| {
                        let m = *c.body(id)?;
                        let mut n = m;
                        if id == b {
                            n.pose.position.x += to.0;
                            n.pose.position.z += to.1;
                        }
                        Some([m, n])
                    };
                    let step = carry_room::body_path(&tree, ground, &c, &step, b, None).unwrap();
                    let still = |id: Id| Some([*c.body(id)?; 2]);
                    let still = carry_room::body_path(&tree, ground, &c, &still, other, None);
                    meets |= body_met(step, [(other, still)]).is_some();
                }
                assert!(near || !meets, "{at:?}");
                assert!(!near || far < 3_000_000, "{at:?}");
                left += usize::from(!near);
                kept += usize::from(near && meets);
            }
        }
        assert!(left > 0 && kept > 0, "{left} {kept}");
    }

    #[test]
    fn two_clear_ticks_can_have_an_unsafe_body_chord() {
        let (_, tree, c, act) = fixture(Some(Vec3::new(1_470_000, 0, 559_500)), 400_000);
        let b = act.body;
        let ground = c.body(b).unwrap().pose.frame.node;
        let path = |id| {
            let m = *c.body(id)?;
            let mut n = m;
            if id == b {
                n.pose.position.z += 20_000;
            }
            if m.pose.position.z == 559_500 {
                n.pose.position.x += 60_000;
                n.pose.position.z += 20_000;
            }
            Some([m, n])
        };
        for k in 0..2 {
            assert!(body_clear(
                &tree,
                ground,
                &c,
                &|id| Some([path(id)?[k]; 2]),
                b,
                &Default::default()
            ));
        }
        assert!(!body_clear(
            &tree,
            ground,
            &c,
            &path,
            b,
            &Default::default()
        ));
    }

    #[test]
    fn an_interrupted_stance_ends_only_the_owned_track_at_real_support() {
        use replica::effects::{Actor, Cause};
        enum Stop {
            ChangedMap,
            Replacement,
            Reinstalled,
            SetDown,
            Leave,
        }
        for stop in [
            Stop::ChangedMap,
            Stop::Replacement,
            Stop::Reinstalled,
            Stop::SetDown,
            Stop::Leave,
        ] {
            let (mut e, mut tree, mut c, act) = fixture(None, 400_000);
            let activity = act.target.unwrap();
            let mut town = town(&e, &tree, &act);
            let b = act.body;
            let before = c.body(b).unwrap().pose;
            let ground = before.frame.node;
            let transfer = Id::new(replica::ids::Scope([19; 16]), 1).unwrap();
            e.carries
                .remove(&activity)
                .unwrap()
                .set_down_here(&mut tree, 5_000_000, ground, None, transfer)
                .unwrap();
            let mut h = holds_on(&tree, activity).unwrap();
            h.phase = grips::HELD.into();
            e.activities.next = tree.next();
            e.activities
                .carry_grips(
                    &mut tree,
                    activity,
                    &h,
                    (5_000_000, Actor::World, Cause::World),
                )
                .unwrap();
            let mut to = before.position;
            to.z += 300_000;
            let track = Track {
                link: None,
                line: vec![to],
                speed: crate::assembly::SET_IN_PACE,
                to: ground,
                arrive: None,
                hold: false,
            };
            let trace =
                turning::check_track_support(&c, b, &track, &town, 50_000, 5_000_000).unwrap();
            let mut s = Stance {
                activity,
                part: h.load,
                grip: h.of(b).unwrap().clone(),
                build: c.build(b).unwrap(),
                ground,
                pose: part_pose(&tree, h.load, ground).unwrap(),
                version: town.versions.of(ground),
                face: Vec3::ZERO,
                trace: trace.iter().rev().map(|m| m.pose.position).collect(),
                stopped: false,
                generation: 0,
            };
            c.carry_for_activity(b, activity, track.clone()).unwrap();
            s.generation = c.activity_track_generation(b, activity).unwrap();
            let path = |id| {
                if id == b {
                    Some([trace[0], trace[1]])
                } else {
                    Some([*c.body(id)?; 2])
                }
            };
            assert!(s.admit(
                &tree,
                &c,
                Some(&Fixed::new(Vec::new())),
                &BTreeMap::new(),
                &path,
                &Default::default()
            ));
            c.step(&town.surfaces, 50_000, 5_000_000);
            let stopped = c.body(b).unwrap().pose;
            assert_ne!(stopped.position, before.position);
            let replace = matches!(stop, Stop::Replacement | Stop::Reinstalled);
            if matches!(stop, Stop::Reinstalled) {
                c.carry_for_activity(b, activity, track).unwrap();
            } else if replace {
                c.carry_on(b, track).unwrap();
            }
            if matches!(stop, Stop::Leave) {
                h.holds.retain(|g| g.body != b);
                e.activities.next = tree.next();
                e.activities
                    .carry_grips(
                        &mut tree,
                        activity,
                        &h,
                        (5_050_000, Actor::World, Cause::World),
                    )
                    .unwrap();
                assert!(!s.current(&tree, &c));
            } else if matches!(stop, Stop::SetDown) {
                let [a, z] = [trace[1], trace[2]];
                let pos = stopped.position;
                let x = pos.x;
                let edge = pos.z + s.build.size.radius_mm() * 1000 + 1_000;
                let fixed = Fixed::new(vec![[
                    [x - 1_000, edge],
                    [x + 1_000, edge],
                    [x + 1_000, edge + 1_000],
                    [x - 1_000, edge + 1_000],
                ]]);
                assert!(clear(&fixed, s.build, pos, pos));
                let path = |id| {
                    if id == b {
                        Some([a, z])
                    } else {
                        Some([*c.body(id)?; 2])
                    }
                };
                assert!(!s.admit(
                    &tree,
                    &c,
                    Some(&fixed),
                    &BTreeMap::new(),
                    &path,
                    &Default::default()
                ));
            } else {
                town.versions.bump([&ground]);
                s.check_ground(&town.versions);
            }
            if !matches!(stop, Stop::Leave) {
                assert!(s.stopped);
            }
            assert!(!s.keep(&tree, &mut c, &town));
            assert_eq!(c.carried(b), replace);
            assert_eq!(c.body(b).unwrap().pose, stopped);
            assert_eq!(stopped.support, before.support);
        }
    }
}
