//! #8406: judge the crew's actual proposed steps and the load between its samples, before either is committed.
use super::turning::near_chord;
use replica::ids::Id;
use replica::kinds::sizes::Size;
use replica::pose::{NORM_TOLERANCE, Quat, UNIT, Vec3};
use replica::tree::Tree;
use sim::activity::carry::{Carry, Load, Quad};
use sim::controller::{Controller, Stance};
use sim::ground::{BODY_HIGH, BODY_LOW, cut_round};
use sim::mover::Body;

type Sample = (Vec3, Quat);

#[derive(Clone, Copy)]
pub(super) struct Path {
    feet: [Vec3; 2],
    size: Size,
    height: i64,
    // How much farther than its radius it may reach every way on the plan ([`beyond`]).
    length: i64,
}

/// How much farther than its radius `body` may reach from its root every way on the plan, µm: nothing for one that stands.
/// One that lies on the ground has its root in its middle ([`sim::host::met`]) and reaches half its length either way, as
/// one that sits in a place does with its legs out. One that lies in a place may have its root at either end, as in
/// assembly::others: its full length.
pub(super) fn beyond(c: &Controller, body: &Body) -> Option<i64> {
    let build = c.build(body.id)?;
    let height = build.height_mm.checked_mul(1000)?;
    let lies = c.input(body.id)?.stance == Stance::Lie;
    let half = height / 2 - build.size.radius_mm() * 1000;
    Some(match (body.pose.frame.slot.is_some(), lies) {
        (true, true) => height,
        (true, false) => if crate::l21_mut("wide") || crate::l21_mut("widepose") { height } else { height / 2 },
        (false, true) => c.lies_along(body).map_or(height, |_| half.max(0)),
        (false, false) => 0,
    })
}

impl Path {
    /// A family node without a controller row stands at its recorded
    /// position. Reserve the same length as for a seated body in a slot.
    pub(super) fn recorded(
        at: Vec3,
        build: replica::kinds::sizes::Build,
        slotted: bool,
    ) -> Option<Self> {
        let height = build.height_mm.checked_mul(1000)?;
        Some(Self {
            feet: [at; 2],
            size: build.size,
            height,
            length: if slotted { height } else { 0 },
        })
    }
}

/// #9097: each place a body in the controller is held in (its thing and slot), with that place's point in its thing's
/// frame now, as [`sim::setdown::body_on`] reads it: the point its thing lists, else its entry's (`points`); for a seat
/// that runs round its thing, where its run has it. None when that is not known (nothing gives it, or its thing is away
/// on its own course). Read once per tick, not once per body per crew.
pub(super) type PlacesAt = std::collections::BTreeMap<(Id, u64), Option<Vec3>>;

/// The point a place's entry gives (a thing, its slot), as [`sim::setdown::SlotPoints`] gives it, for as long as `'a`.
pub(super) type EntryPoints<'a> = dyn Fn(&Tree, Id, u64) -> Option<sim::setdown::Given> + 'a;

/// [`PlacesAt`] for the bodies `c` holds, at world time `now`.
pub(super) fn places_at(
    tree: &Tree,
    c: &Controller,
    points: Option<&EntryPoints<'_>>,
    now: i64,
) -> PlacesAt {
    places_of(tree, c, c.ids(), points, now)
}

/// [`places_at`] for the bodies `ids` alone.
pub(super) fn places_of(
    tree: &Tree,
    c: &Controller,
    ids: impl Iterator<Item = Id>,
    points: Option<&EntryPoints<'_>>,
    now: i64,
) -> PlacesAt {
    let mut out = PlacesAt::new();
    for id in ids {
        let Some(frame) = c.body(id).map(|b| b.pose.frame) else {
            continue;
        };
        let Some(slot) = frame.slot else { continue };
        out.entry((frame.node, slot))
            .or_insert_with(|| place_now(tree, frame, points, now));
    }
    out
}

/// Where the place `frame` names is in its thing's frame at world time `now`, as [`PlacesAt`] has it: read for one body
/// alone by a check that is asked now and then (who is under a load, in a turn's way, #9224), not once a tick.
pub(super) fn place_now(
    tree: &Tree,
    frame: replica::pose::Frame,
    points: Option<&EntryPoints<'_>>,
    now: i64,
) -> Option<Vec3> {
    let given = |thing: Id, slot: u64| points.and_then(|f| f(tree, thing, slot));
    if sim::setdown::carried_away(tree, frame, now) {
        return None;
    }
    sim::setdown::body_on(tree, frame, Vec3::ZERO, &given, now).ok()
}

/// What tells where a body in a place is (#9224): the points the things' entries give, and the world's time.
#[derive(Clone, Copy)]
pub(super) struct PlacesNow<'a> {
    pub points: &'a EntryPoints<'a>,
    pub now: i64,
}

/// #9097: whether body `id` is held in a place whose point `places_at` has as not known (its thing away on its own
/// course, a place nothing gives a point for). Such a body is left out of every room check, never in everyone's way.
pub(super) fn place_unknown(c: &Controller, places_at: &PlacesAt, id: Id) -> bool {
    c.body(id).is_some_and(|b| {
        b.pose
            .frame
            .slot
            .and_then(|slot| places_at.get(&(b.pose.frame.node, slot)))
            .is_some_and(Option::is_none)
    })
}

/// A body's root already includes its support offset. Use the actual slot and frame, including
/// for a seated worker or one on an adjoining floor whose local coordinates are unrelated. A body in a place is where
/// `places_at` has that place (#9097), else at the point its thing lists.
fn point(tree: &Tree, ground: Id, m: Body, places_at: Option<&PlacesAt>) -> Option<Vec3> {
    let frame = m.pose.frame;
    let mut p = m.pose.position;
    if let Some(slot) = frame.slot {
        let at = match places_at.and_then(|s| s.get(&(frame.node, slot))) {
            Some(known) => (*known)?,
            None => sim::ground::scene::slot_point(tree, tree.handle(frame.node)?, slot)?,
        };
        p = p.plus(at).ok()?;
    }
    if frame.node == ground {
        Some(p)
    } else {
        crate::swing::into_frame(tree, frame.node, p, ground)
    }
}

fn dot(a: Vec3, b: Vec3) -> i128 {
    i128::from(a.x) * i128::from(b.x)
        + i128::from(a.y) * i128::from(b.y)
        + i128::from(a.z) * i128::from(b.z)
}

/// How near two bodies' roots come on the plan before they meet, µm. None past what can be counted.
fn room(a: &Path, b: &Path) -> Option<i64> {
    (a.size.apart_mm(b.size) * 1000)
        .checked_add(a.length)?
        .checked_add(b.length)
}

/// Whether `b`, which stands still, stays out of the way of `a` wherever that goes within `by` µm of where it is now
/// on the plan. By the square round it, so one near a corner of that is still counted as near.
pub(super) fn apart_by(a: &Path, b: &Path, by: i64) -> bool {
    let Some(room) = room(a, b).and_then(|r| r.checked_add(by)) else {
        return false;
    };
    let ([p, _], [q, _]) = (a.feet, b.feet);
    let far = |p: i64, q: i64| (i128::from(p) - i128::from(q)).abs() > i128::from(room);
    far(p.x, q.x) || far(p.z, q.z)
}

pub(super) fn apart(a: Path, b: Path) -> bool {
    let relative = |i: usize| b.feet[i].minus(a.feet[i]).ok();
    let (Some(p), Some(q)) = (relative(0), relative(1)) else {
        return false;
    };
    if p.y.min(q.y) >= a.height || p.y.max(q.y) <= -b.height {
        return true;
    }
    let Some(room) = room(&a, &b) else {
        return false;
    };
    // A legacy overlap can open up or stand still, never close further along the chord.
    if p.y < a.height
        && p.y > -b.height
        && p.x.unsigned_abs() < room as u64
        && p.z.unsigned_abs() < room as u64
        && near_chord(p, p, Vec3::ZERO, room)
    {
        let u = Vec3::new(p.x, 0, p.z);
        return dot(u, q) >= dot(u, u);
    }
    !near_chord(p, q, Vec3::ZERO, room)
}

// Micrometres allowed for rounding transformed coordinates.
pub(super) const SWEEP_ROUNDING: i64 = 4;

pub(super) struct Sweep {
    centres: [Vec3; 2],
    still: Option<[Vec3; 3]>,
    axes: Vec<(Vec3, i128)>,
    // A release aside crosses at its old height before it descends.
    descent: Option<Box<Sweep>>,
    // Where a load going down comes to rest, and the heights it fills there.
    rest: Option<(Quad, [i64; 2])>,
    // Where it hangs while its descent is stopped, by the world's own record of the refusal ([`Carry::descent_stopped`]).
    stopped: Option<Quad>,
}

impl Sweep {
    pub(super) fn held(tree: &Tree, carry: &Carry, samples: [Sample; 2]) -> Option<Self> {
        let mut sweep = Self::reserved(tree, carry, samples)?;
        if let Some(h) = carry.hoist.filter(|_| carry.lowering()) {
            let outline = |at| carry.lowering_outline(at, 0).ok();
            sweep.rest = outline(h.to);
            sweep.stopped = outline(h.at)
                .filter(|_| carry.descent_stopped())
                .map(|(ring, _)| ring);
        }
        Some(sweep)
    }

    fn reserved(tree: &Tree, carry: &Carry, samples: [Sample; 2]) -> Option<Self> {
        let node = tree.node(tree.handle(carry.board)?)?;
        if node.parent() != Some(carry.activity) {
            return None;
        }
        let slot = node.place()?;
        let at = |line| Self::new(&carry.load, (slot.position, slot.orientation), line);
        let Some(h) = carry.hoist.filter(|_| carry.lowering()) else {
            return at(samples);
        };
        // Lowering advances on the world's clock, outside crew admission. A
        // walker ending under a high sample could be hit by the next sample.
        // Reserve both remaining legs of across_then_down, separately so a
        // short body beneath the high crossing can still walk clear.
        let over = (Vec3::new(h.to.0.x, h.at.0.y, h.to.0.z), h.at.1);
        let mut down = at([over, h.to])?;
        // Reversing a tilted lift can raise intermediate samples to keep the
        // lowest corner on or above the floor. Twice the sum of the half
        // extents bounds the correction between any two turns.
        let half = carry.load.half;
        let correction = if h.from.1 == h.to.1 {
            0
        } else {
            2 * (half.x + half.y + half.z)
        };
        down.reserve(correction)?;
        if over == h.at {
            return Some(down);
        }
        let via = carry.remaining_corner();
        let mut across = at([via.unwrap_or(h.at), over])?;
        across.reserve(0)?;
        across.descent = Some(Box::new(down));
        if let Some(corner) = via {
            let mut first = at([h.at, corner])?;
            first.reserve(0)?;
            first.descent = Some(Box::new(across));
            return Some(first);
        }
        Some(across)
    }

    /// Cover every sample of this leg for the entire pedestrian step.
    /// A synchronous sweep alone would compare only matching times.
    pub(super) fn reserve(&mut self, rise: i64) -> Option<()> {
        let [a, b] = self.centres;
        let d = b.minus(a).ok()?;
        let mid = a.plus(Vec3::new(d.x / 2, d.y / 2, d.z / 2)).ok()?;
        let (u, v) = (a.minus(mid).ok()?, b.minus(mid).ok()?);
        for (axis, extent) in &mut self.axes {
            *extent += dot(*axis, u).abs().max(dot(*axis, v).abs())
                + i128::from(axis.y).abs() * i128::from(rise);
        }
        self.centres = [mid; 2];
        Some(())
    }

    /// Bound the rotating material over the whole tick. A corner at radius R moving through angle t
    /// leaves the chord by at most R*(1-cos(t/2)). The absolute dot of the two unit quaternions gives
    /// that cosine on the short arc. Round out for the admitted norm band and integer projections.
    pub(super) fn new(
        load: &Load,
        (position, turn): Sample,
        [(p, a), (q, b)]: [Sample; 2],
    ) -> Option<Self> {
        // A tilted part can be held by its foot. Its centre swings about
        // the crew origin along with every corner of the material.
        let offset = position.plus(turn.rotate(load.middle).ok()?).ok()?;
        if [offset.x, offset.y, offset.z]
            .into_iter()
            .any(|n| n.unsigned_abs() > 1 << 50)
        {
            return None;
        }
        let centre = |p: Vec3, q: Quat| p.plus(q.rotate(offset).ok()?).ok();
        let centres = [centre(p, a)?, centre(q, b)?];
        let h = load.half;
        // Keep the corner radius, norm products and even full-range translations in i128.
        if [h.x, h.y, h.z]
            .into_iter()
            .any(|n| !(0..=1 << 50).contains(&n))
        {
            return None;
        }
        let radius = dot(h, h).isqrt() + dot(offset, offset).isqrt() + 2;
        let swing = arc_excess(a, b, radius);
        let sides = |frame: Quat| {
            let o = frame.then(turn).ok()?;
            Some([
                o.rotate(Vec3::new(h.x, 0, 0)).ok()?,
                o.rotate(Vec3::new(0, h.y, 0)).ok()?,
                o.rotate(Vec3::new(0, 0, h.z)).ok()?,
            ])
        };
        let (first, last) = (sides(a)?, sides(b)?);
        let basis = [
            Vec3::new(UNIT, 0, 0),
            Vec3::new(0, UNIT, 0),
            Vec3::new(0, 0, UNIT),
        ];
        let mut axes = Vec::new();
        for u in basis.into_iter().chain(first).chain(last) {
            if u == Vec3::ZERO {
                continue;
            }
            let extent = |s: [Vec3; 3]| s.into_iter().map(|v| dot(u, v).abs()).sum::<i128>();
            let pad = (dot(u, u).isqrt() + 1) * (swing + i128::from(SWEEP_ROUNDING));
            axes.push((u, extent(first).max(extent(last)) + pad));
        }
        Some(Self {
            centres,
            still: (a == b && p == q).then_some(first),
            axes,
            descent: None,
            rest: None,
            stopped: None,
        })
    }

    /// For a stationary load, the whole box can lie behind the
    /// walker even when no single face separates a rounded corner.
    /// If every point is behind the plane normal to this step, its
    /// distance from the walker cannot decrease anywhere on the step.
    pub(super) fn opens(&self, p: Path) -> bool {
        let Some(sides) = self.still else {
            return false;
        };
        let Ok(d) = p.feet[1].minus(p.feet[0]) else {
            return false;
        };
        let Ok(r) = p.feet[0].minus(self.centres[0]) else {
            return false;
        };
        if d.y != 0 || d == Vec3::ZERO || self.descent.is_some() {
            return false;
        }
        dot(r, d) >= sides.iter().map(|v| dot(*v, d).abs()).sum::<i128>()
    }

    /// The corners of a still load's outline on the plan, seen from `place`; those inside the outline too, for one that
    /// leans. None when it moves, or is too far off (their products must fit).
    fn corners(&self, place: Vec3) -> Option<Vec<Vec3>> {
        let mut out = vec![self.centres[0].minus(place).ok()?];
        for side in self.still? {
            out = out
                .into_iter()
                .flat_map(|p| [p.plus(side).ok(), p.minus(side).ok()])
                .collect::<Option<_>>()?;
        }
        for p in &mut out {
            p.y = 0;
        }
        out.sort_unstable_by_key(|p| (p.x, p.z));
        out.dedup();
        out.iter()
            .all(|p| p.x.unsigned_abs().max(p.z.unsigned_abs()) < 1 << 40)
            .then_some(out)
    }

    /// #8774: a body that already overlaps a load held still and level may take a step that brings it no nearer the
    /// load's outline on the plan: any step while it is under the load, and one away from it or along it from beside its
    /// edge. One clear of the load as the step begins stays clear ([`Sweep::clear`]).
    fn leaves(&self, p: Path) -> bool {
        let (Some(sides), None) = (self.still, &self.descent) else {
            return false;
        };
        let (Ok(d), Ok(r)) = (p.feet[1].minus(p.feet[0]), p.feet[0].minus(self.centres[0])) else {
            return false;
        };
        let flat = |v: Vec3| (i128::from(v.x).pow(2) + i128::from(v.z).pow(2)).isqrt();
        let level = |v: &&Vec3| i128::from(v.y).abs() * 1000 <= flat(**v);
        if sides.iter().filter(level).count() != 2 {
            return false;
        }
        let stands = Path {
            feet: [p.feet[0]; 2],
            ..p
        };
        if self.clear(stands) {
            return false;
        }
        // The way out from the nearest point of the outline, one part along each side: none while it is under the load.
        let away: i128 = sides
            .iter()
            .filter(level)
            .map(|v| {
                let v = Vec3::new(v.x, 0, v.z);
                let half = flat(v).max(1);
                let off = dot(r, v);
                let past = (off.abs() / half - half).max(0);
                past * off.signum() * dot(d, v) / half
            })
            .sum();
        away >= 0
    }

    /// Check a crossing against both the material and each carrier at rest.
    /// Moving crews subsequently check their joint sweeps against the admitted steps.
    pub(super) fn passes(
        &self,
        tree: &Tree,
        ground: Id,
        c: &Controller,
        step: [Body; 2],
        mut crew: impl Iterator<Item = Id> + Clone,
    ) -> bool {
        let me = step[0].id;
        if crew.clone().any(|id| id == me) {
            return true;
        }
        let path = |id| {
            if id == me {
                Some(step)
            } else {
                Some([*c.body(id)?; 2])
            }
        };
        let Some(walker) = body_path(tree, ground, c, &path, me, None) else {
            return false;
        };
        !self.enters_landing(walker)
            && (self.clear(walker)
                || self.opens(walker)
                || self.leaves(walker)
                || self.lets_out(walker))
            && crew.all(|id| {
                body_path(tree, ground, c, &path, id, None)
                    .is_some_and(|other| apart(walker, other))
            })
    }

    /// #9652: whether a step brings a body from outside it into the room a load going down needs where it comes to rest.
    /// The descent and the landing wait for anyone in that room (`setdown::descent_blockers`, by the same
    /// [`cut_round`]), and it is wider than the distance [`Sweep::clear`] keeps. One let in there stood in the load's
    /// way and was kept from going on by the load, each waiting for the other. One already inside may go on or out.
    fn enters_landing(&self, p: Path) -> bool {
        let Some((ring, [low, high])) = &self.rest else {
            return false;
        };
        let inside = |feet: Vec3| {
            *high > feet.y + BODY_LOW * 1000
                && *low < feet.y + BODY_HIGH * 1000
                && cut_round(ring, [feet.x, feet.z], p.size.radius_mm())
        };
        inside(p.feet[1]) && !inside(p.feet[0])
    }

    /// #9652: a step out of the way of a load whose descent has stopped, by a body in its way as the step begins (one
    /// the world set there meanwhile). Its descent goes on once that body is out, and every step was refused it, so
    /// each waited for the other. The step takes it farther from the way the load has left, and no nearer to where the
    /// load hangs or to where it comes to rest. While the load goes down nobody is let out like this.
    fn lets_out(&self, p: Path) -> bool {
        let (Some(hangs), Some((lies, _))) = (&self.stopped, &self.rest) else {
            return false;
        };
        let stands = Path {
            feet: [p.feet[0]; 2],
            ..p
        };
        if self.clear(stands) {
            return false;
        }
        // On the plan, along each side of the outline, which does not turn on its way down.
        let sides = [1, 3].map(|k| [lies[k][0] - lies[0][0], lies[k][1] - lies[0][1]]);
        let on_sides = |[x, z]: [i64; 2]| {
            sides.map(|[u, w]| {
                let long = (i128::from(u).pow(2) + i128::from(w).pow(2)).isqrt();
                let along = i128::from(x) * i128::from(u) + i128::from(z) * i128::from(w);
                (along / long.max(1), long / 2)
            })
        };
        let [from, to] = [hangs, lies].map(|r| [0, 1].map(|i| r[0][i] / 2 + r[2][i] / 2));
        let way = on_sides([to[0] - from[0], to[1] - from[1]]).map(|(n, _)| n.abs() / 2);
        // How far a body's feet are past an outline of these sides about `middle`, `more` longer to each end, squared;
        // and how far from its middle.
        let far = |feet: Vec3, middle: [i64; 2], more: [i128; 2]| {
            let [a, b] = on_sides([feet.x - middle[0], feet.z - middle[1]]);
            let past = |(n, half): (i128, i128), more: i128| (n.abs() - half - more).max(0);
            (
                past(a, more[0]).pow(2) + past(b, more[1]).pow(2),
                a.0.pow(2) + b.0.pow(2),
            )
        };
        let [a, b] = p.feet;
        let nearer = |middle| far(b, middle, [0; 2]).0 < far(a, middle, [0; 2]).0;
        let middle = [0, 1].map(|i| from[i] / 2 + to[i] / 2);
        let (was, is) = (far(a, middle, way), far(b, middle, way));
        !nearer(from) && !nearer(to) && (is.0 > was.0 || is.0 == 0 && was.0 == 0 && is.1 > was.1)
    }

    /// Project the outsider's full upright cylinder, relative to the moving centre. Separating on
    /// one fixed axis throughout the tick is sufficient. An uncertain sweep is held.
    pub(super) fn clear(&self, outsider: Path) -> bool {
        if self.descent.as_ref().is_some_and(|s| !s.clear(outsider)) {
            return false;
        }
        let relative = |i: usize| outsider.feet[i].minus(self.centres[i]).ok();
        let (Some(p), Some(q)) = (relative(0), relative(1)) else {
            return false;
        };
        self.axes.iter().any(|&(u, extent)| {
            let (a, b) = (dot(p, u), dot(q, u));
            let span = i128::from(u.y) * i128::from(outsider.height);
            let flat = Vec3::new(u.x, 0, u.z);
            let breadth = (dot(flat, flat).isqrt() + 1)
                * (i128::from(outsider.size.radius_mm() * 1000) + i128::from(outsider.length));
            a.min(b) + span.min(0) >= extent + breadth
                || a.max(b) + span.max(0) <= -extent - breadth
        })
    }
}

/// Other crews may move only outside the material already swept in this tick
/// and the material still at rest. A held step leaves the original sweep intact.
pub(super) fn avoids(
    loads: &std::collections::BTreeMap<Id, (Id, Option<Sweep>)>,
    key: Id,
    tree: &Tree,
    controller: &Controller,
    path: &dyn Fn(Id) -> Option<[Body; 2]>,
    mut ids: impl Iterator<Item = Id>,
) -> bool {
    ids.all(|id| {
        loads.iter().all(|(&other, (ground, load))| {
            key == other
                || load.as_ref().is_some_and(|sweep| {
                    body_path(tree, *ground, controller, path, id, None)
                        .is_some_and(|body| sweep.clear(body) && !sweep.enters_landing(body))
                })
        })
    })
}

pub(super) fn body_path(
    tree: &Tree,
    ground: Id,
    controller: &Controller,
    path: &dyn Fn(Id) -> Option<[Body; 2]>,
    id: Id,
    places_at: Option<&PlacesAt>,
) -> Option<Path> {
    let [from, to] = path(id)?;
    let build = controller.build(id)?;
    let height = build.height_mm.checked_mul(1000)?;
    let length = beyond(controller, &from)?.max(beyond(controller, &to)?);
    Some(Path {
        feet: [
            point(tree, ground, from, places_at)?,
            point(tree, ground, to, places_at)?,
        ],
        size: build.size,
        height,
        length,
    })
}

/// One leg of a load's way aside: all it takes up on it, and the load still where the leg begins and where it ends.
struct Leg {
    sweep: Sweep,
    ends: [Sweep; 2],
}

impl Leg {
    fn new(load: &Load, held: Sample, [from, to]: [Sample; 2]) -> Option<Leg> {
        Some(Leg {
            sweep: Sweep::new(load, held, [from, to])?,
            ends: [
                Sweep::new(load, held, [from; 2])?,
                Sweep::new(load, held, [to; 2])?,
            ],
        })
    }

    /// The corners of its outline on the plan at both ends, seen from `place`: what it sweeps lies between them. None
    /// when it turns on the way, or is too far off to be judged.
    fn corners(&self, place: Vec3) -> Option<Vec<Vec3>> {
        let [from, to] = &self.ends;
        if from.still? != to.still? {
            return None;
        }
        let mut out = from.corners(place)?;
        out.extend(to.corners(place)?);
        Some(out)
    }
}

/// #9665: whether a load that already hangs within the room of one who sits there (their whole length every way) may go
/// its way out of it. Without this a load that somebody sat down beside could go nowhere. It never meets the body's own
/// upright cylinder; within their whole length of their place it comes, on its way across, only where it hangs now or
/// behind that ([`only_behind`]), so not where their legs may be; and its way down is clear of all of that room. For one
/// who lies there, or stands, the load waits.
fn goes_away(legs: &[Leg], body: Path, stance: Stance) -> bool {
    let Some((down, across)) = legs.split_last() else {
        return false;
    };
    let place = body.feet[0];
    let upright = Path { length: 0, ..body };
    stance == Stance::Sit
        && body.length > 0
        && down.sweep.clear(body)
        && across.iter().all(|leg| {
            leg.sweep.clear(body)
                || leg.sweep.clear(upright)
                    && legs[0].ends[0]
                        .corners(place)
                        .zip(leg.corners(place))
                        .is_some_and(|(hangs, sweeps)| only_behind(&hangs, &sweeps, body.length))
        })
}

/// #11082: whether a crew that walks with its load, which hangs within the room of `body` or at the edge of it, takes it
/// away from there by this step: nowhere nearer them than it hangs now, or behind that ([`only_behind`]). They stand, sit
/// or lie still. Without this a crew whose load came up against somebody who stays could go nowhere with it.
fn goes_off(tree: &Tree, carry: &Carry, [from, to]: [Sample; 2], body: Path) -> bool {
    let place = body.feet[0];
    let corners = |at: Sample| Sweep::held(tree, carry, [at; 2])?.corners(place);
    let hangs_and_sweeps = || {
        let hangs = corners(from)?;
        let mut sweeps = corners(to)?;
        sweeps.extend(&hangs);
        Some((hangs, sweeps))
    };
    let room = body.size.radius_mm() * 1000 + body.length;
    !crate::l21_mut("nogoesoff")
        && carry.hoist.is_none()
        && body.feet[1] == place
        && hangs_and_sweeps().is_some_and(|(hangs, sweeps)| only_behind(&hangs, &sweeps, room))
}

/// Whether all that lies between the points `sweeps` and nearer than `reach` to the origin lies between the points
/// `hangs`, or behind that as seen from the origin. What does is bounded by the lines through two of `hangs` and the
/// origin that have all of `hangs` on one side and the origin not on that side: the edges that face it, and the two
/// sight lines past the ends. Past each of these in turn, nothing swept may be nearer than `reach`.
fn only_behind(hangs: &[Vec3], sweeps: &[Vec3], reach: i64) -> bool {
    // How far `p` is to one side of the line from `a` to `b`, times that line's length.
    let side = |[a, b]: [Vec3; 2], p: Vec3| {
        let d = |u: i64, v: i64| i128::from(u) - i128::from(v);
        d(b.x, a.x) * d(p.z, a.z) - d(b.z, a.z) * d(p.x, a.x)
    };
    let mut ends = hangs.to_vec();
    ends.push(Vec3::ZERO);
    let bounds: Vec<[Vec3; 2]> = ends
        .iter()
        .flat_map(|&a| ends.iter().map(move |&b| [a, b]))
        .filter(|&[a, b]| {
            a != b && side([a, b], Vec3::ZERO) <= 0 && hangs.iter().all(|&h| side([a, b], h) >= 0)
        })
        .collect();
    // With none, the load hangs over the origin itself.
    !bounds.is_empty()
        && bounds.into_iter().all(|line| {
            let (past, within): (Vec<_>, Vec<_>) = sweeps
                .iter()
                .map(|&p| (p, side(line, p)))
                .partition(|&(_, n)| n < 0);
            // The corners of the part past the line: those of the sweep there, and where its sides cross the line.
            let mut part: Vec<Vec3> = past.iter().map(|&(p, _)| p).collect();
            for &(p, m) in &past {
                for &(q, n) in &within {
                    let on =
                        |u: i64, v: i64| u + ((i128::from(v) - i128::from(u)) * m / (m - n)) as i64;
                    part.push(Vec3::new(on(p.x, q.x), 0, on(p.z, q.z)));
                }
            }
            part.iter().enumerate().all(|(i, &p)| {
                part[i..]
                    .iter()
                    .all(|&q| !near_chord(p, q, Vec3::ZERO, reach))
            })
        })
}

/// A world-directed offset has no moving crew to admit it. Check every
/// occupied body against each remaining leg, including the vertical one.
pub(super) fn offset_free(
    tree: &Tree,
    c: &Controller,
    carry: &Carry,
    places: &PlacesAt,
    original: Option<&super::contact::Contacts>,
) -> bool {
    offset_barred(tree, c, carry, places, original).is_ok()
}

/// [`offset_free`], else the first body that bars it, or none where it cannot be judged.
pub(super) fn offset_barred(
    tree: &Tree,
    c: &Controller,
    carry: &Carry,
    places: &PlacesAt,
    original: Option<&super::contact::Contacts>,
) -> Result<(), Option<Id>> {
    let h = carry.hoist.ok_or(None)?;
    let node = tree.handle(carry.board).and_then(|x| tree.node(x));
    let node = node.ok_or(None)?;
    let Some(slot) = node
        .place()
        .filter(|_| node.parent() == Some(carry.activity))
    else {
        return Err(None);
    };
    let held = (slot.position, slot.orientation);
    let mut leg = Vec::with_capacity(3);
    let mut from = h.at;
    let over = (Vec3::new(h.to.0.x, h.at.0.y, h.to.0.z), h.at.1);
    for to in carry.remaining_corner().into_iter().chain([over, h.to]) {
        if from == to && to != h.to {
            continue;
        }
        let Some(s) = Leg::new(&carry.load, held, [from, to]) else {
            return Err(None);
        };
        leg.push(s);
        from = to;
    }
    let barring = c.ids().find(|&id| {
        !body_path(
            tree,
            carry.ground,
            c,
            &|k| Some([*c.body(k)?; 2]),
            id,
            Some(places),
        )
        .is_some_and(|path| {
            leg.iter().all(|s| s.sweep.clear(path))
                || c.input(id).is_some_and(|i| goes_away(&leg, path, i.stance))
                || (leg.len() == 2
                    && leg[1].sweep.clear(path)
                    && original.is_some_and(|pair| pair.opens(tree, c, carry, id)))
        })
    });
    barring.map_or(Ok(()), |id| Err(Some(id)))
}

/// A piece of a crew's walk: each member's feet at its start and its end, and its load's samples there.
pub(super) type Piece = (Vec<(Id, [Vec3; 2])>, [Sample; 2]);

/// A piece with the room its load takes on it, read once however many workers and places are asked for.
pub(super) type Swept = (Piece, Option<Sweep>);

pub(super) fn swept(tree: &Tree, carry: &Carry, piece: Piece) -> Swept {
    let material = Sweep::held(tree, carry, piece.1);
    (piece, material)
}

/// Advisory clearance for a joined worker and a crew that walks one straight piece on one ground.
pub(super) fn walk_clearance(
    c: &Controller,
    carry: &Carry,
    ((crew, _), material): &Swept,
    (walker, feet): (Id, [Vec3; 2]),
) -> Option<bool> {
    let body = |id, feet| {
        let from = c.body(id)?;
        let build = c.build(id)?;
        let length = beyond(c, from)?;
        (from.pose.frame.node == carry.ground && from.pose.frame.slot.is_none()).then(|| Path {
            feet,
            size: build.size,
            height: build.height_mm * 1000,
            length,
        })
    };
    let walking = body(walker, feet)?;
    let material = material.as_ref()?;
    for &(id, way) in crew {
        if !apart(body(id, way)?, walking) {
            return Some(false);
        }
    }
    Some(material.clear(walking))
}

type Entries<'a> = (
    &'a std::collections::BTreeMap<String, Load>,
    &'a std::collections::BTreeMap<String, Vec<sim::activity::carry::grips::Grip>>,
);

// Like the material sweep, allow for the arc between the two samples. Relative
// translation is linear, so a bound at both ends covers the whole chord.
fn arc_excess(a: Quat, b: Quat, radius: i128) -> i128 {
    if a == b {
        return 0;
    }
    let cos: i128 = a
        .parts()
        .into_iter()
        .zip(b.parts())
        .map(|(u, v)| i128::from(u) * i128::from(v))
        .sum();
    let norm = i128::from(UNIT).pow(2) + NORM_TOLERANCE;
    (radius * (norm - cos.abs() + 16 * i128::from(UNIT)) + norm - 1) / norm
}

fn contact_clear(
    sweep: &Sweep,
    path: Path,
    support: [Vec3; 2],
    height: i64,
    hands: [Vec3; 2],
    samples: [Sample; 2],
) -> Option<bool> {
    use sim::activity::carry::GRIP_REACH;
    if !sweep.clear(path) {
        return Some(false);
    }
    for hand in hands {
        if [hand.x, hand.y, hand.z]
            .into_iter()
            .any(|v| v.unsigned_abs() > 1 << 50)
        {
            return None;
        }
        let radius = dot(hand, hand).isqrt() + 1;
        let pad = arc_excess(samples[0].1, samples[1].1, radius)
            + if samples[0].1 == samples[1].1 { 0 } else { 4 };
        let available = i128::from(GRIP_REACH) - pad;
        for ((p, q), feet) in samples.into_iter().zip(support) {
            let d = p.plus(q.rotate(hand).ok()?).ok()?.minus(feet).ok()?;
            let v = Vec3::new(d.x, 0, d.z);
            if i128::from(v.x).abs() > available
                || i128::from(v.z).abs() > available
                || dot(v, v) > available * available
                || i128::from(d.y) + pad > i128::from(height)
            {
                return Some(false);
            }
        }
    }
    Some(true)
}

// Only the pair with two explicitly opposed contacts uses this lift. Read
// the entry in its own frame and the actual assigned hands in the held frame.
fn side_contacts(
    tree: &Tree,
    stance: impl Fn(Id) -> Option<([Vec3; 2], i64)>,
    carry: &Carry,
    entries: Entries<'_>,
    crew: &[(Id, Path)],
    sweep: &Sweep,
    samples: [Sample; 2],
) -> Option<bool> {
    use super::ByRevision;
    let n = tree.node(tree.handle(carry.board)?)?;
    let kind = n.kind().as_str();
    let Some(grips) = entries.1.for_kind(kind) else {
        return Some(true);
    };
    if grips.len() != 2 || grips.iter().any(|g| g.hand_offsets.is_none()) {
        return Some(true);
    }
    let load = entries.0.for_kind(kind)?;
    let inside = n.place()?;
    // A standing take uses the edges at hand height instead of the
    // authored offsets for a load held along its length.
    if !load.has_side_pair(grips).ok()? || load.lies_along(inside.orientation).ok()?.is_none() {
        return Some(true);
    }
    let holds = super::holds_on(tree, carry.activity)?;
    if holds.load != carry.board || crew.len() != 2 {
        return Some(false);
    }
    let local = |p| {
        inside
            .position
            .plus(inside.orientation.rotate(p).ok()?)
            .ok()
    };
    for &(id, path) in crew {
        let hold = holds.of(id)?;
        if !crate::assembly::authored_hands(grips, hold) {
            return Some(false);
        }
        let (support, reach) = stance(id)?;
        let hands = [local(hold.hands[0])?, local(hold.hands[1])?];
        if !contact_clear(sweep, path, support, reach, hands, samples)? {
            return Some(false);
        }
    }
    Some(true)
}

/// Whether `carry`'s crew and its load may take this step, else the body they would meet (#9219): none named when it is
/// not a body that stops them, or its place cannot be read.
#[allow(clippy::too_many_arguments)]
pub(super) fn met(
    tree: &Tree,
    controller: &Controller,
    path: &dyn Fn(Id) -> Option<[Body; 2]>,
    carry: &Carry,
    ends: [Id; 2],
    sample: Option<&[Sample; 2]>,
    entries: Entries<'_>,
    places_at: &PlacesAt,
) -> Result<(), Option<Id>> {
    let body = |id| body_path(tree, carry.ground, controller, path, id, Some(places_at));
    let mut crew = Vec::new();
    for id in ends.into_iter().chain(carry.sides.iter().map(|s| s.0)) {
        let Some(p) = body(id) else {
            return Err(None);
        };
        crew.push((id, p));
    }
    let load = match sample {
        Some(&s) => {
            let Some(sweep) = Sweep::held(tree, carry, s) else {
                return Err(None);
            };
            // Judge reach from the supporting surface in the crew frame.
            // Collision tests use the actual root, including any hover.
            let stance = |id| {
                let at = |mut m: Body| {
                    m.pose.position = super::feet(&m)?;
                    point(tree, carry.ground, m, Some(places_at))
                };
                let [a, b] = path(id)?;
                Some((
                    [at(a)?, at(b)?],
                    sim::slots::standing_reach(controller.build(id)?),
                ))
            };
            if side_contacts(tree, stance, carry, entries, &crew, &sweep, s) != Some(true) {
                return Err(None);
            }
            Some((sweep, s))
        }
        None => None,
    };
    for id in controller.ids() {
        if crew.iter().any(|(who, _)| *who == id) {
            continue;
        }
        // #9097: one whose place is not known (its thing away on its own course, a place nothing gives a point for) is
        // left out, as the follower guard and a put leave it out: one such body never holds every crew in the world.
        let Some(other) = body(id) else {
            if place_unknown(controller, places_at, id) {
                continue;
            }
            return Err(None);
        };
        if crew.iter().any(|(_, p)| !apart(*p, other))
            || (load.as_ref())
                .is_some_and(|(s, at)| !s.clear(other) && !goes_off(tree, carry, *at, other))
        {
            return Err(Some(id));
        }
    }
    Ok(())
}

/// [`met`], whichever body it is.
#[allow(clippy::too_many_arguments)]
pub(super) fn clear(
    tree: &Tree,
    controller: &Controller,
    path: &dyn Fn(Id) -> Option<[Body; 2]>,
    carry: &Carry,
    ends: [Id; 2],
    sample: Option<&[Sample; 2]>,
    entries: Entries<'_>,
    places_at: &PlacesAt,
) -> bool {
    met(
        tree, controller, path, carry, ends, sample, entries, places_at,
    )
    .is_ok()
}

/// For a plain walk that would bring the long side through a standing body, take the crew
/// lengthways past it first. These are directions for a walker's input, never positions to install.
/// One bounded attempt per walk. A moving obstacle or a timeout gives control back to the walk.
pub(super) struct Pass {
    pub walk: Id,
    other: Id,
    at: Vec3,
    /// The carry's ground: the frame its corners are in.
    ground: Id,
    corners: Vec<Vec3>,
    until: i64,
}

impl Pass {
    /// #9122: every body is read in the carry's ground's frame, whatever node it stands on ([`super::point_in`]): a
    /// bystander just inside a doorway is passed round as one on the carry's own ground is.
    pub fn new(
        tree: &Tree,
        c: &Controller,
        carry: &Carry,
        led: super::Led,
        back: Id,
        now: i64,
    ) -> Option<Self> {
        let goal = led.goal?;
        // The ground's move to the root is built once for every body read here.
        let on = super::Onto::of(carry.ground);
        let placed = |m: &sim::mover::Body| super::point_in(tree, &on, m, m.pose.position);
        let f = placed(c.body(led.front)?)?;
        let k = placed(c.body(back)?)?;
        let mid = Vec3::new((f.x + k.x) / 2, f.y, (f.z + k.z) / 2);
        let delta = goal.minus(f).ok()?;
        let [go, cross] = Carry::place_of(f, k, mid.plus(delta).ok()?);
        let (plan, band) = carry.load.as_held().ok()?;
        let width = c.build(led.front)?.size;
        // Allow a fifth of a second of travel for the trailing end to follow the change of direction.
        let margin = super::CREW_PACE / 5;
        for other in c.ids() {
            if other == led.front || other == back || carry.sides.iter().any(|x| x.0 == other) {
                continue;
            }
            let m = c.body(other)?;
            let Some(p) = placed(m) else {
                continue;
            };
            let build = c.build(other)?;
            if m.pose.frame.slot.is_some()
                || m.linear != Vec3::ZERO
                || i128::from(p.y) >= i128::from(f.y) + i128::from(band[1])
                || i128::from(p.y) + i128::from(build.height_mm) * 1000
                    <= i128::from(f.y) + i128::from(band[0])
            {
                continue;
            }
            let [along, side] = Carry::place_of(f, k, p);
            let room = width
                .apart_mm(build.size)
                .max(c.build(back)?.size.apart_mm(build.size))
                * 1000;
            let r = build.size.radius_mm() * 1000;
            let edge = (plan.half_width + r).max(room) + margin;
            if side == 0
                || side.signum() != cross.signum()
                || side.abs() > edge
                || cross.abs() < side.abs() + edge
                || along.abs() > plan.half_length + r
            {
                continue;
            }
            // If the end has already passed by the time the side reaches the obstacle, keep the straight walk.
            let before = (side.abs() - plan.half_width - r).max(0);
            if i128::from(go.abs()) * i128::from(before)
                > i128::from(cross.abs()) * i128::from(along * go.signum() + plan.half_length + r)
            {
                continue;
            }
            let to = along
                + (go - along).signum()
                    * ((super::apart(f, k) / 2 + room).max(plan.half_length + r) + margin);
            if go == along {
                continue;
            }
            let corner = |x| {
                let [u, v] = super::on_plan([to, x], [f.x - k.x, f.z - k.z]);
                f.plus(Vec3::new(u, 0, v)).ok()
            };
            let n = side.signum() * edge;
            return Some(Self {
                walk: led.walk,
                other,
                // As it is written: [`Pass::velocity`] asks only whether it has moved.
                at: m.pose.position,
                ground: carry.ground,
                corners: vec![corner(side + n)?, corner(side - n)?],
                until: now.saturating_add(8_000_000),
            });
        }
        None
    }

    pub fn velocity(&mut self, c: &Controller, who: Id, input: Vec3, now: i64) -> Option<Vec3> {
        if now >= self.until
            || c.body(self.other)
                .is_none_or(|m| m.pose.position != self.at || m.linear != Vec3::ZERO)
        {
            self.corners.clear();
        }
        // The corners and the velocity are in the carry's ground's frame: a leader on another node walks straight.
        let who = c.body(who)?;
        if who.pose.frame.node != self.ground {
            return None;
        }
        let f = who.pose.position;
        let pace = super::apart(input, Vec3::ZERO);
        while let Some(p) = self.corners.last() {
            if super::apart(f, *p) > 100_000 {
                let d = super::apart(f, *p).saturating_add(1);
                let component = |n: i64| (i128::from(n) * i128::from(pace) / i128::from(d)) as i64;
                return Some(Vec3::new(component(p.x - f.x), 0, component(p.z - f.z)));
            }
            self.corners.pop();
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(p: Vec3, q: Vec3) -> Path {
        Path {
            feet: [p, q],
            size: Size::Standard,
            height: 1_750_000,
            length: 0,
        }
    }

    #[test]
    fn opposite_side_holds_need_room_and_both_hands_through_each_step() {
        let load = Load {
            half: Vec3::new(1_300_000, 990_000, 450_000),
            middle: Vec3::ZERO,
            ..Load::board()
        };
        let p = (Vec3::new(0, 1_050_000, 0), Quat::IDENTITY);
        let origin = (Vec3::ZERO, Quat::IDENTITY);
        let samples = [p, p];
        let sweep = Sweep::new(&load, origin, samples).unwrap();
        for sign in [-1, 1] {
            let at = |x, z| Vec3::new(sign * x, 0, sign * z);
            let hands = [at(770_000, 431_000), at(1_130_000, 431_000)];
            let feet = at(950_000, 915_000);
            let allowed = |path, height, hands| {
                contact_clear(&sweep, path, path.feet, height, hands, samples).unwrap()
            };
            let reach = 2_000_000;
            let clear = path(feet, at(970_000, 935_000));
            assert!(allowed(clear, reach, hands));
            assert!(!allowed(clear, 1_049_999, hands));
            // A floating root clears the material but cannot add its hover to reach.
            let root = Vec3::new(feet.x, 1_450_000, feet.z);
            let high = [(Vec3::new(0, 2_100_000, 0), p.1); 2];
            let raised = Sweep::new(&load, origin, high).unwrap();
            let floating = path(root, root);
            assert!(raised.clear(floating));
            let check = |floor| contact_clear(&raised, floating, floor, 2_060_000, hands, high);
            assert_eq!(check([feet; 2]), Some(false));
            let on = Vec3::new(feet.x, 40_000, feet.z);
            assert_eq!(check([on, feet]), Some(false));
            assert_eq!(check([on; 2]), Some(true));
            // Growing the separation by half a metre puts just the far hand beyond reach.
            let lag = path(feet, at(1_130_000, 1_088_000));
            assert!(allowed(lag, reach, [hands[1]; 2]));
            assert!(!allowed(lag, reach, hands));
            assert!(!allowed(lag, reach, [hands[1], hands[0]]));
            // Closing up by 800 mm instead takes the body inside the load.
            let close = path(feet, at(662_000, 637_000));
            assert!(!allowed(close, reach, hands));
            let turn = Quat::from_yaw_mdeg(sign * 2_000).unwrap();
            let samples = [p, (p.0, turn)];
            let arc = Sweep::new(&load, origin, samples).unwrap();
            let step = path(feet, turn.rotate(feet).unwrap());
            assert_eq!(
                contact_clear(&arc, step, step.feet, reach, hands, samples),
                Some(true)
            );
        }
    }

    #[test]
    fn body_chords_keep_contact_allow_escape_and_respect_different_elevations() {
        let along = path(Vec3::ZERO, Vec3::new(1_000_000, 0, 0));
        let point = |x, y, z| path(Vec3::new(x, y, z), Vec3::new(x, y, z));
        assert!(apart(along, point(500_000, 0, 560_000)));
        assert!(!apart(along, point(500_000, 0, 559_999)));
        assert!(apart(along, point(500_000, 1_750_000, 0)));
        assert!(!apart(along, point(500_000, 1_749_999, 0)));
        assert!(apart(along, point(-300_000, 0, 0)));
        assert!(!apart(along, point(300_000, 0, 0)));
    }

    #[test]
    fn a_turn_sweeps_the_corner_but_can_pass_above_a_shorter_body() {
        let p = Vec3::new(0, 1_000_000, 0);
        let a = (p, Quat::IDENTITY);
        let b = (p, Quat::from_yaw_mdeg(90_000).unwrap());
        let q = Vec3::new(660_000, 0, -660_000);
        let mut other = path(q, q);
        let sweep =
            |samples| Sweep::new(&Load::board(), (Vec3::ZERO, Quat::IDENTITY), samples).unwrap();
        assert!(sweep([a, a]).clear(other));
        assert!(sweep([b, b]).clear(other));
        assert!(!sweep([a, b]).clear(other));
        other.height = 600_000;
        assert!(sweep([a, b]).clear(other));
    }

    #[test]
    fn an_upright_load_can_turn_about_its_foot_instead_of_its_middle() {
        // A 1.4 m part tilted 24 degrees, with its foot in the crew slot.
        let tilt = Quat::new(1_050_277_989, 223_243_478, 0, 0).unwrap();
        let half = Vec3::new(50_000, 700_000, 50_000);
        let middle = Vec3::new(0, half.y, 0);
        let load = Load {
            half,
            middle,
            turn: tilt,
            above: tilt.rotate(middle).unwrap().y,
            ..Load::board()
        };
        let a = (Vec3::new(0, 150_000, 0), Quat::IDENTITY);
        let b = (a.0, Quat::from_yaw_mdeg(30_000).unwrap());
        let sweep = Sweep::new(&load, (Vec3::ZERO, tilt), [a, b]).unwrap();
        let bystander = Vec3::new(400_000, 0, 693_000);
        assert!(!sweep.clear(path(bystander, bystander)));
        let away = Vec3::new(1_200_000, 0, 693_000);
        assert!(sweep.clear(path(away, away)));
    }

    /// #8774: a body under a board held still may step off any way; from beside its edge, away or along; one clear of it
    /// may not come under it, and none of this holds for a load that moves or leans.
    #[test]
    fn i8774_a_body_under_a_held_load_may_leave_and_one_beside_it_may_not_enter() {
        // 2.4 m along x, 1.2 m along z, 40 mm thick, held 1 m up; a standard body keeps its radius from it.
        let load = Load {
            half: Vec3::new(1_200_000, 20_000, 600_000),
            middle: Vec3::ZERO,
            ..Load::board()
        };
        let origin = (Vec3::ZERO, Quat::IDENTITY);
        let r = Size::Standard.radius_mm() * 1000;
        for yaw in [0, 30_000] {
            let turn = Quat::from_yaw_mdeg(yaw).unwrap();
            let held = (Vec3::new(0, 1_000_000, 0), turn);
            let still = Sweep::new(&load, origin, [held; 2]).unwrap();
            let step = |x, z, dx, dz| {
                let at = |x, z| turn.rotate(Vec3::new(x, 0, z)).unwrap();
                path(at(x, z), at(x + dx, z + dz))
            };
            for (dx, dz) in [
                (70_000, 0),
                (-70_000, 0),
                (0, 70_000),
                (0, -70_000),
                (50_000, -50_000),
            ] {
                let p = step(300_000, 200_000, dx, dz);
                assert!(!still.clear(p) && still.leaves(p), "{yaw}: {dx}, {dz}");
            }
            let beside = 600_000 + r / 2;
            for (dx, dz, may) in [
                (0, 70_000, true),
                (50_000, 50_000, true),
                (0, -70_000, false),
                (50_000, -50_000, false),
            ] {
                let p = step(0, beside, dx, dz);
                assert_eq!(still.leaves(p), may, "{yaw}: beside, {dx}, {dz}");
            }
            // Clear of it, a step under it is refused, and one that stays clear needs no leave.
            let near = 600_000 + r + 20_000;
            let p = step(0, near, 0, -70_000);
            assert!(!still.clear(p) && !still.opens(p) && !still.leaves(p));
            assert!(still.clear(step(0, near, 70_000, 0)));
            // The load moves, or leans.
            let on = (held.0.plus(Vec3::new(50_000, 0, 0)).unwrap(), turn);
            let moving = Sweep::new(&load, origin, [held, on]).unwrap();
            assert!(!moving.leaves(step(300_000, 200_000, 0, 70_000)));
        }
        let lean = Quat::new(1_050_277_989, 223_243_478, 0, 0).unwrap();
        let leaning = (Vec3::new(0, 1_000_000, 0), lean);
        let sweep = Sweep::new(&load, origin, [leaning; 2]).unwrap();
        assert!(!sweep.leaves(path(Vec3::ZERO, Vec3::new(0, 0, 70_000))));
    }

    /// #9665: a load that hangs within the wide room of one who sits there may go away from them, not nearer, not through
    /// them, not to a place still within that room, and to the side only farther from them than their whole length. For one
    /// who lies there it waits.
    #[test]
    fn i9665_a_load_goes_away_from_one_who_sits_beside_it() {
        let load = Load {
            half: Vec3::new(300_000, 300_000, 200_000),
            middle: Vec3::ZERO,
            ..Load::board()
        };
        let origin = (Vec3::ZERO, Quat::IDENTITY);
        let at = |x, y, z| (Vec3::new(x, y, z), Quat::IDENTITY);
        let hangs = at(0, 320_000, 0);
        let goes_by = |stops: &[[i64; 2]], sits: Path, stance: Stance| {
            let mut from = hangs;
            let mut legs = Vec::new();
            for [x, z] in stops {
                let to = at(*x, 320_000, *z);
                legs.push(Leg::new(&load, origin, [from, to]).unwrap());
                from = to;
            }
            let down = (Vec3::new(from.0.x, 300_000, from.0.z), from.1);
            legs.push(Leg::new(&load, origin, [from, down]).unwrap());
            assert!(!legs[0].ends[0].clear(sits) || sits.length == 0);
            goes_away(&legs, sits, stance)
        };
        let goes = |stops: &[[i64; 2]], sits: Path| goes_by(stops, sits, Stance::Sit);
        let sitter = |x, z| Path {
            height: 700_000,
            length: 700_000,
            ..path(Vec3::new(x, 0, z), Vec3::new(x, 0, z))
        };
        let r = Size::Standard.radius_mm() * 1000;
        let sits = sitter(1_000_000, 0);
        let room = 300_000 + r + 700_000;
        let out = -(room - 1_000_000) - 20_000;
        assert!(goes(&[[out, 0]], sits), "away");
        assert!(goes(&[[out / 2, 0], [out, 100_000]], sits), "in two legs");
        assert!(
            !goes(&[[out + 40_000, 0]], sits),
            "still within its room there"
        );
        assert!(!goes(&[], sits), "straight down within its room");
        assert!(!goes(&[[100_000, 0], [out, 0]], sits), "nearer first");
        assert!(!goes(&[[2_000_000 - out, 0]], sits), "through it");
        assert!(
            !goes(&[[0, 600_000], [400_000, 600_000], [out, 0]], sits),
            "nearer on its second leg"
        );
        assert!(
            !goes(&[[out - 700_000, 0]], sitter(300_000 + r / 2, 0)),
            "it meets the body itself"
        );
        assert!(
            !goes(&[[out, 0]], Path { length: 0, ..sits }),
            "one who stands is judged as before"
        );
        for stance in [Stance::Lie, Stance::Stand] {
            assert!(!goes_by(&[[out, 0]], sits, stance), "beside one who lies");
        }
        // Half a metre from the place, where their legs may be beside the load.
        let near = sitter(800_000, 0);
        let far = -(room - 800_000) - 20_000;
        assert!(goes(&[[far, 0]], near), "straight away from near by");
        assert!(goes(&[[far, 0], [far, 600_000]], near), "then to the side");
        assert!(
            !goes(&[[0, 600_000], [far, 600_000]], near),
            "sideways past them"
        );
        assert!(!goes(&[[far, 900_000]], near), "aslant past them");
        // Farther off than their whole length, but within the room kept round them.
        assert!(
            goes(&[[0, 600_000], [out, 600_000]], sitter(1_200_000, 0)),
            "sideways beyond their reach"
        );
    }

    /// #11082: beside somebody who stands, a long load goes on away from them, turning as its leader goes first, and
    /// neither nearer nor along past them with an end that swings in.
    #[test]
    fn i11082_a_load_goes_on_away_from_one_who_stands_beside_it() {
        let load = Load {
            half: Vec3::new(1_900_000, 70_000, 45_000),
            middle: Vec3::ZERO,
            ..Load::board()
        };
        let origin = (Vec3::ZERO, Quat::IDENTITY);
        let room = Size::Standard.radius_mm() * 1000;
        let at = |x, z, mdeg| {
            let turn = Quat::from_yaw_mdeg(mdeg).unwrap();
            (Vec3::new(x, 1_000_000, z), turn)
        };
        let corners = |s: Sample| {
            let hangs = Sweep::new(&load, origin, [s; 2]).unwrap();
            hangs.corners(Vec3::ZERO).unwrap()
        };
        let goes = |from: Sample, to: Sample| {
            let (hangs, mut sweeps) = (corners(from), corners(to));
            sweeps.extend(&hangs);
            only_behind(&hangs, &sweeps, room)
        };
        // Its side 10 mm within the room round them.
        let beside = at(0, room + 35_000, 0);
        assert!(goes(beside, at(0, room + 85_000, 0)), "straight away");
        // Round its follower's end, 1.9 m off: the leader goes first.
        for (side, mdeg) in [(1, 359_500), (-1, 500)] {
            let (x, z) = (-side * 72, 16_580);
            assert!(goes(beside, at(x, room + 35_000 + z, mdeg)), "end {side}");
        }
        assert!(!goes(beside, at(0, room + 30_000, 0)), "nearer");
        assert!(!goes(beside, at(0, room + 35_000, 500)), "about its middle");
        // Its end beside them: no step brings the rest of it along past them, nearer than it hangs.
        let end = at(-1_900_000 - room - 20_000, 60_000, 0);
        assert!(!goes(end, at(-1_850_000 - room, 60_000, 0)), "toward them");
    }

    /// #9652: a step from outside into the room a load needs where it comes to rest is held, though it stays clear of the
    /// load by a radius; one that is inside may go on or out. A load lying below the knee cuts no ground round it: a
    /// step there is held by nothing but the radius.
    #[test]
    fn i9652_a_step_into_the_room_of_a_landing_is_held_and_one_inside_may_go_out() {
        // 0.6 m across x, 2 m along z and 0.6 m high, on its way from 0.75 m up to the floor.
        let load = Load {
            half: Vec3::new(300_000, 300_000, 1_000_000),
            middle: Vec3::ZERO,
            ..Load::board()
        };
        let origin = (Vec3::ZERO, Quat::IDENTITY);
        let ring = [
            [-300_000, -1_000_000],
            [300_000, -1_000_000],
            [300_000, 1_000_000],
            [-300_000, 1_000_000],
        ];
        let down = |high: i64| {
            let at = |y| (Vec3::new(0, y, 0), Quat::IDENTITY);
            let mut s = Sweep::new(&load, origin, [at(1_050_000), at(300_000)]).unwrap();
            s.reserve(0).unwrap();
            s.rest = Some((ring, [0, high]));
            s
        };
        let gap = |from: i64, to: i64| {
            let at = |g: i64| Vec3::new(300_000 + g, 0, 0);
            path(at(from), at(to))
        };
        let sweep = down(600_000);
        for (from, to, held) in [
            // As in the run that stopped the load: 347 mm off, a first step of 34 mm.
            (347_000, 313_000, true),
            (400_000, 345_000, false),
            (400_000, 330_000, true),
            (320_000, 300_000, false),
            (300_000, 360_000, false),
        ] {
            let p = gap(from, to);
            assert!(sweep.clear(p), "{from} to {to}: clear of the load itself");
            assert_eq!(sweep.enters_landing(p), held, "{from} to {to}");
        }
        assert!(!down(BODY_LOW * 1000).enters_landing(gap(347_000, 313_000)));
    }

    /// #9652: a body in the way of a load that goes down, 1.2 m aside and then straight down, is let out by the crew's
    /// own check once the world has refused the descent, half way down and half way across: each step that takes it
    /// farther passes, one that keeps or shrinks how far it is does not, nor one toward the hanging load. While the
    /// load goes down every such step is refused, as before.
    #[test]
    fn i9652_one_inside_walks_out_of_a_descent_that_has_stopped() {
        use super::super::Engine;
        use super::super::turning::support_tests::{fixture, town};
        use sim::controller::Joint;
        let start = Vec3::new(3_000_000, 0, 1_200_000);
        for part in [1, 3] {
            let (mut e, mut tree, c, act) = fixture(Some(start), 400_000);
            let key = act.target.unwrap();
            let town = town(&e, &tree, &act);
            let who = c
                .ids()
                .find(|&id| c.body(id).unwrap().pose.position == start)
                .unwrap();
            let held = e.carries.get_mut(&key).unwrap();
            held.load.half.y = 300_000;
            held.load.rest = 300_000;
            held.aside = Some([0, 1_200_000]);
            let (ground, t0) = (held.ground, 6_020_000);
            let (_, end) = held
                .release(&tree, t0, ground, None, "souls:carry-blocked")
                .unwrap()
                .unwrap();
            let now = t0 + (end - t0) * part / 4;
            assert!(!held.lower(&mut tree, now, || unreachable!()).unwrap());
            let h = held.hoist.unwrap();
            let half = held.load.half;
            println!(
                "{part}: from {:?}, hangs {:?}, to {:?}",
                h.from.0, h.at.0, h.to.0
            );
            assert!(h.at != h.from && h.at.0.y >= h.to.0.y, "under way");
            let aside = h.at.0.z != h.to.0.z;
            assert_eq!(aside, part == 1, "half way across, then half way down");
            let to = h.to.0;
            let step = |e: &mut Engine, x: i64, z: i64, dx: i64, dz: i64| {
                let step = [(x, z), (x + dx, z + dz)].map(|(x, z)| {
                    let mut m = *c.body(who).unwrap();
                    m.pose.position = Vec3::new(to.x + x, 0, to.z + z);
                    m
                });
                let mut joint = e.joint(&tree, &town.versions);
                joint.crews(now + 50_000);
                joint.passes(&c, step)
            };
            let edge = half.z + 100_000;
            let out = [
                (0, 0, 0, 50_000),
                (0, 0, 50_000, 0),
                (300_000, 50_000, 0, 50_000),
                (0, edge, 0, 50_000),
                (400_000, edge, 30_000, 40_000),
                (half.x + 100_000, 0, 50_000, 0),
            ];
            let not = [
                // Along the edge, back to it, under the load again, and back to its middle.
                (400_000, edge, 50_000, 0),
                (0, edge, 0, -50_000),
                (0, half.z + 10_000, 0, -50_000),
                (300_000, 50_000, -50_000, 0),
                (300_000, 50_000, 0, 0),
            ];
            for &(x, z, dx, dz) in out.iter().chain(&not) {
                assert!(
                    !step(&mut e, x, z, dx, dz),
                    "{part}: goes down, {x} {z} {dx} {dz}"
                );
            }
            let refused = super::super::refusal(replica::edit::BURIES, "somebody is there");
            let held = e.carries.get_mut(&key).unwrap();
            assert!(!held.adjust_descent(now + 50_000, Err(refused)));
            for (x, z, dx, dz) in out {
                assert!(step(&mut e, x, z, dx, dz), "{part}: out, {x} {z} {dx} {dz}");
            }
            for (x, z, dx, dz) in not {
                assert!(
                    !step(&mut e, x, z, dx, dz),
                    "{part}: not out, {x} {z} {dx} {dz}"
                );
            }
            // One clear of it is let in no more than before.
            let clear = half.z + 400_000;
            assert!(!step(&mut e, 0, clear, 0, -100_000), "{part}: from outside");
            if aside {
                // Between where it hangs and where it goes: not toward the hanging load.
                let hangs = h.at.0.z - to.z;
                let near = hangs + half.z + 100_000;
                assert!(!step(&mut e, 0, near, 0, -50_000), "toward the load");
                assert!(step(&mut e, 0, near, 50_000, 0), "along it, out of its way");
            }
            let held = e.carries.get_mut(&key).unwrap();
            assert!(held.adjust_descent(now + 100_000, Ok(0)));
            for (x, z, dx, dz) in out {
                assert!(
                    !step(&mut e, x, z, dx, dz),
                    "{part}: goes on, {x} {z} {dx} {dz}"
                );
            }
        }
    }

    #[test]
    fn a_body_at_full_length_needs_room_for_both_carrier_and_load() {
        let upright = path(Vec3::ZERO, Vec3::ZERO);
        let long = Path {
            length: upright.height,
            ..upright
        };
        let at = |z| Vec3::new(0, 0, z);
        let across = |z| path(at(3_000_000), at(z));
        assert!(apart(upright, across(1_500_000)));
        assert!(!apart(long, across(2_309_999)));
        assert!(apart(long, across(2_310_000)));
        let sample = (Vec3::new(0, 1_000_000, 1_500_000), Quat::IDENTITY);
        let load = Load::board();
        let sweep = Sweep::new(&load, load.held().unwrap(), [sample; 2]).unwrap();
        assert!(sweep.clear(upright));
        assert!(!sweep.clear(long));
        let height = i64::MAX / 1000 * 1000;
        let tall = Path {
            height,
            length: height,
            ..upright
        };
        assert!(!apart(tall, across(3_000_000)));
        assert!(!sweep.clear(tall));
    }

    /// #10258: a crew keeps further off one who lies than one who walks alone does: neither a holder nor its load comes
    /// within a walker's room of the head, the middle or the feet, whichever way it comes.
    #[test]
    fn i10258_a_crew_keeps_off_the_head_and_the_feet_of_one_who_lies() {
        let height = 1_700_000;
        let lies = Path {
            feet: [Vec3::ZERO; 2],
            size: Size::Standard,
            height,
            // As [`beyond`] has it for one on the ground.
            length: height / 2 - Size::Standard.radius_mm() * 1000,
        };
        let points = [-570_000, 0, 570_000];
        let mut held = 0;
        for x in (-4_000_000..=4_000_000).step_by(100_000) {
            for z in (-4_000_000..=4_000_000).step_by(100_000) {
                let at = Vec3::new(x, 0, z);
                let nearest = points
                    .iter()
                    .map(|p| (i128::from(x).pow(2) + i128::from(z - p).pow(2)).isqrt())
                    .min()
                    .unwrap();
                let holder = Path {
                    feet: [at; 2],
                    length: 0,
                    ..lies
                };
                if nearest < 315_000 {
                    held += 1;
                    // From half a metre further out, a step of a tick to there.
                    let out = Vec3::new(x * 2, 0, z * 2 + 4_000_000);
                    let step = Path {
                        feet: [out, at],
                        ..holder
                    };
                    assert!(!apart(step, lies), "a holder comes to {x}, {z}");
                }
            }
        }
        assert!(held > 50, "{held} places looked at");
    }

    /// #9097 (R2): one joint serves every tick of the controller the bodies catch up in. A Soul seated between two of
    /// them, in a place its thing lists no point for, is read at the next: it does not hold the crew as one whose place
    /// was never asked about. Read once a joint, it held the crew for the rest of the step.
    #[test]
    fn i9097_a_body_seated_between_two_ticks_of_one_joint_holds_no_crew() {
        use super::super::turning::support_tests::{fixture, humanoid, town};
        use replica::kinds::sizes::Build;
        use replica::pose::Support;
        use sim::controller::Joint;
        let (mut e, tree, mut c, act) = fixture(None, 400_000);
        let key = act.target.unwrap();
        let town = town(&e, &tree, &act);
        let mut seated = *c.body(act.body).unwrap();
        let mut joint = e.joint(&tree, &town.versions);
        let mut admitted = |c: &Controller, at| {
            let crews = joint.crews(at);
            assert!(crews.iter().any(|(k, _)| *k == key), "its crew is asked");
            joint.admit(key, at, c, &|id| Some([*c.body(id)?; 2]))
        };
        assert!(admitted(&c, 6_050_000), "nobody seated");
        seated.id = Id::new(replica::ids::Scope([0x97; 16]), 1).unwrap();
        seated.pose.frame.slot = Some(1);
        seated.pose.support = Support::Slot;
        seated.pose.position = Vec3::ZERO;
        c.add_built(humanoid(), seated, Build::STANDARD).unwrap();
        assert!(admitted(&c, 6_100_000), "one seated since the last tick");
    }
}
