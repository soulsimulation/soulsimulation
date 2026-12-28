//! A crew's way with room for its load (#6034): asked before a build sends its crew off with a part, so that a crew is
//! never led into a step its load would be refused, and never lifts the same part again and again at the same post.
//!
//! - **The question is the step's own.** Every pose is checked as a step of the carry is ([`super::way`], #6152's rule
//!   for what the load began in, [`super::depth_in`]), each carrier's body against the boxes a body meets, and both the
//!   load and the carriers against the bodies that stand still because they hold something. Bodies that may walk off
//!   are left out: the walk waits for them.
//! - **The end is exact:** where the crew is sent, facing as the part goes in. It is asked for first; with no room
//!   there no way leads there, and that is proven.
//! - **One walk** straight there is tried first ([`led`]: the front goes straight, the heading turns with it). Else the
//!   search of [`super::turn`] over the same lattice, its way then shortened to the fewest such walks found clear.
//! - **As the crew really goes.** On a walk its back trails its place ([`trailing`]), and the load is turned with it. A walk
//!   longer than a step of the lattice is asked for that way too ([`Room::really_goes`]); where it is not clear, the way
//!   is walked in shorter ones.
//! - **Its estimate knows the way round.** How far the middle has yet to go past the boxes the load meets, by a flood from
//!   the end ([`Room::left`]), and how far the crew has yet to turn, whichever is more. The front's distance alone, which
//!   a turn through a door asks for, fills the whole pocket before a post that stands between the carriers first.
//! - **Two tries:** with [`turn::MARGIN`] of room round the load, then with none.
//! - **Two names for no way.** `carry-load-blocked` is proven: every pose the crew can reach was tried, or its end is
//!   not clear. `carry-unproven` is not: the search gave up, or left its band.
//! - **Poses are its two end carriers' own places.** The load is where it is held off them ([`super::Carry::held`]: one
//!   taken from opposite sides lies across their line), and a side carrier keeps its place in their frame.
//! - **Off the clock,** as every route search is; worldd asks it of its way thread.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use replica::pose::{Quat, Vec3};
use skills::close::TICK;

use super::trail::trailing;
use super::turn::{Ends, GREED, Lattice, MARGIN, STEP, State, off_segment, turn_from};
use super::{
    Fixed, Load, Meets, Quad, R, SWEEP_STEP, bounds, depth_in, len, outline, outline_at, refuse,
    scale, way, yaw_toward,
};
use crate::ground::scene::Xz;
use crate::ground::{BODY_HIGH, BODY_LOW, CUT_ROOM, HUMAN_RADIUS};

/// How far beyond half the span the middle may stray from the straight way, µm: round the end of a row of bays.
const AROUND: i64 = 6_000_000;
/// How near a box the estimate lets the middle come, µm: more than half a step across the lattice, or it would leak through a
/// wall between two of its points.
const CLOSE: i64 = STEP * 3 / 4;
/// How many poses are tried before the search gives up, and says so.
pub const BUDGET: usize = 10_000;
/// The most of them tried with room to spare round the load.
const SPARE: usize = 2_000;
/// How many are tried in one go of a search that shares its thread ([`Search::go`]).
pub const SLICE: usize = 200;
/// The longest piece of a walk checked at once, µm: of the front's way and the back's turn together. The load is swept
/// within it as finely as a step sweeps it, the carriers' bodies are checked at its end.
const PIECE: i64 = 2 * SWEEP_STEP;

/// How far past where a walk's poses have it anything of the crew may come while its back trails, µm: with no box so near,
/// how it trails is not worked out.
const TRAILS: i64 = 1_000_000;

/// A body that stands still while the crew passes: where, how near the load's outline may come to it, and how near a
/// carrier may, µm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Standing {
    pub at: Xz,
    pub load: i64,
    pub carrier: i64,
}

/// What a crew asks: how it holds its load, where it stands and is sent, and what stands about it. All of it on the
/// ground's plan, µm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub load: Load,
    /// How far apart the carry has its ends ([`super::Carry::span`]).
    pub span: i64,
    /// The load's node off its carriers' middle ([`super::Carry::held`]).
    pub held: Option<(Vec3, Quat)>,
    /// Each side carrier's place in its end carriers' frame, `[along, across]` ([`super::Carry::place_of`]).
    pub sides: Vec<[i64; 2]>,
    /// Each carrier's radius, in the order of [`Ask::highs`]: a narrow one goes where a wide one it carries with does not.
    pub radii: Vec<i64>,
    /// How far over their feet something must be to be over each carrier's head ([`Room::high`], #8145): its end
    /// carriers', then its sides'.
    ///
    /// [`Room::high`]: crate::ground::scene::Room::high
    pub highs: Vec<i64>,
    /// Where its end carriers stand, and where they are sent.
    pub from: Ends,
    pub to: Ends,
    /// What the load is in where it stands now ([`super::Carry::began_in`]; none before its first step, which reads it):
    /// met once it has left it, and before that only where it would go deeper.
    pub began: Option<Vec<Quad>>,
    /// The bodies that stand still.
    pub standing: Vec<Standing>,
    /// The boxes of the parts seated on the ground that a body would walk into: its walk stops short of them (#5571).
    pub seated: Vec<Quad>,
    /// How far ahead of each carrier its walk looks for one of those, µm.
    pub ahead: i64,
    /// How fast its front walks, µm a second.
    pub pace: i64,
}

/// What keeps a crew from where it is sent ([`stopped_by`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// Its carrier of this place in the crew would walk into this box.
    Carrier(usize, Quad),
    /// Its load would meet this box.
    Load(Quad),
    /// This one of the bodies that stand still ([`Ask::standing`]).
    Standing(usize),
}

/// How far `p` is from the convex quad `q` on the plan, µm: 0 inside it or on its edge.
pub fn quad_distance(q: &Quad, p: Xz) -> i64 {
    if crate::ground::scene::within(q, p, 0) {
        return 0;
    }
    (0..4)
        .map(|k| off_segment(p, q[k], q[(k + 1) % 4]))
        .min()
        .unwrap_or(i64::MAX)
}

/// Whether a body that goes from `from` to `to` comes nearer the box `q` than `r` (#5571): one already nearer may walk
/// off or along it, never further in.
pub fn walks_into(q: &Quad, from: Xz, to: Xz, r: i64) -> bool {
    // Each walk checks every seated box at every step. An entire box at least r away on
    // either axis cannot meet the strict distance test, even at a rounded edge projection.
    if (0..2).any(|i| {
        q.iter()
            .all(|p| i128::from(p[i]) <= i128::from(to[i]) - i128::from(r))
            || q.iter()
                .all(|p| i128::from(p[i]) >= i128::from(to[i]) + i128::from(r))
    }) {
        return false;
    }
    let now = quad_distance(q, to);
    now < r && {
        let was = quad_distance(q, from);
        was >= r || now < was
    }
}

/// A search for a crew's way, gone on with a slice at a time, so that a long one keeps no other crew waiting.
pub struct Search {
    margin: i64,
    budget: usize,
    seek: Option<Seek>,
    /// The poses tried at the margin before.
    before: usize,
}

/// Where a search at one margin has got to.
struct Seek {
    lattice: Lattice,
    band: i64,
    left: BTreeMap<(i64, i64), i64>,
    best: BTreeMap<State, (i64, Option<State>)>,
    open: BinaryHeap<Reverse<(i64, i64, State)>>,
    tried: usize,
    cut: bool,
}

impl Search {
    pub fn new(budget: usize) -> Search {
        Search {
            margin: MARGIN,
            budget,
            seek: None,
            before: 0,
        }
    }

    /// At most `slice` more poses of the way for `ask` on `fixed`, the same two each time. The answer, once there is one.
    pub fn go(&mut self, ask: &Ask, fixed: &Fixed, slice: usize) -> Option<R<Vec<Ends>>> {
        crate::commit::off_clock();
        let room = match Room::new(ask, fixed, self.margin) {
            Ok(room) => room,
            Err(why) => return Some(Err(why)),
        };
        let spare = self.margin > 0;
        let budget = if spare {
            self.budget.min(SPARE)
        } else {
            self.budget
        };
        let said = match &mut self.seek {
            Some(seek) => room.seek(seek, slice, budget),
            None => match room.begin() {
                Ok(Ok(way)) => Some(Ok(way)),
                Ok(Err(seek)) => {
                    self.seek = Some(seek);
                    None
                }
                Err(why) => Some(Err(why)),
            },
        };
        if spare && matches!(said, Some(Err(_))) {
            self.before = self.tried();
            (self.margin, self.seek) = (0, None);
            return None;
        }
        said
    }

    /// How many poses it has tried.
    pub fn tried(&self) -> usize {
        self.before + self.seek.as_ref().map_or(0, |s| s.tried)
    }
}

/// The crew's way: the poses of its end carriers it walks through, [`Ask::from`] first and [`Ask::to`] last, each reached
/// from the last by one walk ([`led`]).
pub fn room_way(ask: &Ask, fixed: &Fixed, budget: usize) -> R<Vec<Ends>> {
    let mut search = Search::new(budget);
    loop {
        if let Some(said) = search.go(ask, fixed, SLICE) {
            return said;
        }
    }
}

/// Whether the crew's one walk from where it stands to `to` is clear, as [`room_way`] judges one with no room to spare.
pub fn walk_clear(ask: &Ask, fixed: &Fixed) -> bool {
    Room::new(ask, fixed, 0).is_ok_and(|room| room.walks(ask.from, ask.to))
}

/// The first thing that keeps the crew from where it is sent: there, or else on its one walk there. None where only the
/// way round is closed, or what stops the load is not one box.
pub fn stopped_by(ask: &Ask, fixed: &Fixed) -> Option<Stop> {
    let room = Room::new(ask, fixed, 0).ok()?;
    room.stop(ask.from, ask.to, ask.to).or_else(|| {
        let poses = led(ask.from, ask.to, 100)?;
        let on = poses.windows(2).find_map(|w| room.stop(w[0], w[0], w[1]));
        let swung = || room.swings_into(ask.from, ask.to).ok()?;
        let real = || room.trail(ask.from, ask.to);
        on.or_else(|| room.ahead(&poses).map(|(k, f)| Stop::Carrier(k, f)))
            .or_else(|| swung().map(Stop::Standing))
            .or_else(|| (real().windows(2)).find_map(|w| room.stop(w[0], w[0], w[1])))
    })
}

/// The poses of one crew walk from `from` to `to`, `n` after the first: the front straight there, the heading turned
/// with it from its heading now to its heading there. None when it turns by a quarter turn or more.
pub fn led(from: Ends, to: Ends, n: i64) -> Option<Vec<Ends>> {
    let h = |e: Ends| [e.0[0] - e.1[0], e.0[1] - e.1[1]];
    let (h0, h1) = (h(from), h(to));
    if i128::from(h0[0]) * i128::from(h1[0]) + i128::from(h0[1]) * i128::from(h1[1]) <= 0 {
        return None;
    }
    let span = len(h0).max(1);
    let lerp =
        |a: i64, b: i64, k: i64| a + (i128::from(b - a) * i128::from(k) / i128::from(n)) as i64;
    let at = |k: i64| {
        let p = [lerp(from.0[0], to.0[0], k), lerp(from.0[1], to.0[1], k)];
        let v = [lerp(h0[0], h1[0], k), lerp(h0[1], h1[1], k)];
        let v = scale(v, span, len(v).max(1));
        (p, [p[0] - v[0], p[1] - v[1]])
    };
    Some((0..=n).map(at).collect())
}

/// `place`, `[along, across]`, as an offset on the plan with the frame heading along `h`.
fn across(place: [i64; 2], h: Xz) -> Xz {
    let l = i128::from(len(h).max(1));
    let [a, c] = place.map(i128::from);
    let [x, z] = h.map(i128::from);
    [((a * x - c * z) / l) as i64, ((a * z + c * x) / l) as i64]
}

/// Where `p` stands in the frame of end carriers at `e`: `[along, across]` from their middle.
pub fn place(e: Ends, p: Xz) -> [i64; 2] {
    let h = [e.0[0] - e.1[0], e.0[1] - e.1[1]].map(i128::from);
    let l = (h[0] * h[0] + h[1] * h[1]).isqrt().max(1);
    let d = [p[0] - (e.0[0] + e.1[0]) / 2, p[1] - (e.0[1] + e.1[1]) / 2].map(i128::from);
    [
        ((d[0] * h[0] + d[1] * h[1]) / l) as i64,
        ((d[1] * h[0] - d[0] * h[1]) / l) as i64,
    ]
}

/// The point of the ground at that `place` with the end carriers at `e`.
pub fn at_place(e: Ends, place: [i64; 2]) -> Xz {
    let d = across(place, [e.0[0] - e.1[0], e.0[1] - e.1[1]]);
    [(e.0[0] + e.1[0]) / 2 + d[0], (e.0[1] + e.1[1]) / 2 + d[1]]
}

/// What a crew's way is judged by, at one margin.
struct Room<'a> {
    ask: &'a Ask,
    fixed: &'a Fixed,
    /// The load grown by the margin each way.
    fat: Load,
    /// How much more than its radius a carrier keeps from a box that the walkers' ground is cut round, and from a seated
    /// part, which it is not cut round.
    body: i64,
    walk: i64,
    /// The node off its carriers' middle, `[along, across]`, and its own line in their frame.
    off: [i64; 2],
    line: [i64; 2],
    /// The seated parts within reach of any way: the rest of a full ground is not asked again at every pose.
    seated: Vec<Quad>,
    /// What the load is in where it stands now, and how deep.
    began: Vec<(Quad, i64)>,
    /// What the grown load is in where it stands now: for these the load itself is asked for.
    near: Vec<Quad>,
    /// How far the load and the nearest carrier are from each standing body now: nearer than its room, they may only
    /// move off.
    close: Vec<(i64, i64)>,
    /// No corner of the load is further from its node than this, however the crew is turned.
    round: i64,
}

impl<'a> Room<'a> {
    fn new(ask: &'a Ask, fixed: &'a Fixed, margin: i64) -> R<Room<'a>> {
        let h = ask.load.half;
        let fat = Load {
            half: Vec3::new(h.x + margin, h.y + margin, h.z + margin),
            ..ask.load
        };
        let axis = Vec3::new(1 << 20, 0, 0);
        let (off, line) = match ask.held {
            Some((d, t)) => {
                let v = t.rotate(axis).map_err(super::pose_refusal)?;
                ([d.x, d.z], [v.x, v.z])
            }
            None => ([0, 0], [axis.x, 0]),
        };
        let mut room = Room {
            ask,
            fixed,
            fat,
            // Where the walkers' ground is cut round a box, less the 1 mm that rounds it: nearer, no carrier's own walk
            // takes it there.
            body: (CUT_ROOM - 1) * 1000 + margin / 2,
            walk: margin / 2,
            off,
            line,
            seated: Vec::new(),
            began: Vec::new(),
            near: Vec::new(),
            close: Vec::new(),
            round: 0,
        };
        // A way strays at most [`AROUND`] and a pose from the straight line between its ends, the crew about it.
        let far = 2 * AROUND + 2 * ask.span + room.body + ask.ahead;
        let on = |i: usize| {
            let ends = [ask.from.0[i], ask.from.1[i], ask.to.0[i], ask.to.1[i]];
            let (lo, hi) = (ends.iter().min(), ends.iter().max());
            [
                lo.copied().unwrap_or(0) - far,
                hi.copied().unwrap_or(0) + far,
            ]
        };
        let (x, z) = (on(0), on(1));
        let reached = |q: &&Quad| {
            let b = bounds(q);
            b[0] <= x[1] && b[2] >= x[0] && b[1] <= z[1] && b[3] >= z[0]
        };
        room.seated = ask.seated.iter().filter(reached).copied().collect();
        let (plan, band) = fat.as_held()?;
        let node = room.node(ask.from);
        let q = outline(node.0, node.1, &plan);
        while let Some(f) = fixed.hit_but(&q, band, &room.near) {
            room.near.push(*f);
        }
        let at = room.pose(ask.from)?;
        let boxes = match &ask.began {
            Some(boxes) => boxes.clone(),
            // As a carry's first step reads them.
            None => fixed.hits(&room.outline(ask.from)?),
        };
        room.began = boxes
            .into_iter()
            .map(|f| Ok((f, depth_in(fixed, &ask.load, at, &f)?)))
            .collect::<R<_>>()?;
        let (corners, _) = outline_at(&ask.load, at, 0)?;
        let off = corners.iter().map(|c| len([c[0] - at.0.x, c[1] - at.0.z]));
        // A turn rounds a corner by a few micrometres.
        room.round = off.max().unwrap_or(0) + 1_000;
        room.close = ask
            .standing
            .iter()
            .map(|s| room.off_body(ask.from, s))
            .collect::<R<_>>()?;
        Ok(room)
    }

    /// The ends of the load's node with its end carriers at `e`, as a carry's step reads them.
    fn node(&self, e: Ends) -> Ends {
        let h = [e.0[0] - e.1[0], e.0[1] - e.1[1]];
        let d = across(self.off, h);
        let c = [(e.0[0] + e.1[0]) / 2 + d[0], (e.0[1] + e.1[1]) / 2 + d[1]];
        let u = across(self.line, h);
        let u = scale(u, self.ask.span / 2, len(u).max(1));
        ([c[0] + u[0], c[1] + u[1]], [c[0] - u[0], c[1] - u[1]])
    }

    /// The node's pose there.
    fn pose(&self, e: Ends) -> R<(Vec3, Quat)> {
        let n = self.node(e);
        Ok((
            Vec3::new(
                (n.0[0] + n.1[0]) / 2,
                self.ask.load.carried,
                (n.0[1] + n.1[1]) / 2,
            ),
            yaw_toward([n.0[0] - n.1[0], n.0[1] - n.1[1]])?,
        ))
    }

    /// How far over its feet something must be to be over the head of carrier `k`.
    fn high(&self, k: usize) -> i64 {
        let own = self.ask.highs.get(k).copied();
        own.unwrap_or(BODY_HIGH * 1000)
    }

    /// The radius of carrier `k`.
    fn radius(&self, k: usize) -> i64 {
        let own = self.ask.radii.get(k).copied();
        own.unwrap_or(HUMAN_RADIUS * 1000)
    }

    /// Where each carrier stands.
    fn bodies(&self, e: Ends) -> impl Iterator<Item = Xz> + '_ {
        let sides = self.ask.sides.iter().map(move |&p| at_place(e, p));
        [e.0, e.1].into_iter().chain(sides)
    }

    /// How far the load's own outline and the nearest carrier are from `s`, µm.
    fn off_body(&self, e: Ends, s: &Standing) -> R<(i64, i64)> {
        let (q, _) = outline_at(&self.ask.load, self.pose(e)?, 0)?;
        let side = |k: usize| {
            let (a, b) = (q[k], q[(k + 1) % 4]);
            i128::from(b[0] - a[0]) * i128::from(s.at[1] - a[1])
                - i128::from(b[1] - a[1]) * i128::from(s.at[0] - a[0])
        };
        let inside = (0..4).all(|k| side(k) >= 0) || (0..4).all(|k| side(k) <= 0);
        let edge = (0..4).map(|k| off_segment(s.at, q[k], q[(k + 1) % 4]));
        let load = if inside { 0 } else { edge.min().unwrap_or(0) };
        let far = self
            .bodies(e)
            .map(|p| len([p[0] - s.at[0], p[1] - s.at[1]]));
        Ok((load, far.min().unwrap_or(i64::MAX)))
    }

    /// What keeps the crew's carriers from going from `a` to `b`, or its load from `b`'s room by a body: a box a body
    /// meets, by the rule their walk is stopped by ([`walks_into`]), or a body that stands still.
    fn kept(&self, a: Ends, b: Ends) -> R<Option<Stop>> {
        for (k, (p, q)) in self.bodies(a).zip(self.bodies(b)).enumerate() {
            let [r, walk] = [self.body, self.walk].map(|more| self.radius(k) + more);
            let near = self.fixed.near([q[0] - r, q[1] - r, q[0] + r, q[1] + r]);
            let boxes = near.into_iter().filter_map(|n| {
                let ([lo, hi], f) = (self.fixed.heights[n], &self.fixed.quads[n]);
                let met = lo < self.high(k) && hi > BODY_LOW * 1000;
                (met && !self.seated.contains(f)).then_some((f, r, lo >= BODY_HIGH * 1000))
            });
            let seated = self.seated.iter().map(|f| (f, walk, false));
            // Where it is sent to stand nearer a box than the ground is cut round it, that is how near it may come: but
            // no step is let under what hangs too low for a head (#8145).
            let meets = |(f, r, hangs): &(&Quad, i64, bool)| {
                walks_into(f, p, q, *r)
                    && (*hangs || {
                        let end = self.bodies(self.ask.to).map(|e| quad_distance(f, e)).min();
                        walks_into(f, p, q, (*r).min(end.unwrap_or(*r)).max(walk))
                    })
            };
            if let Some((f, ..)) = boxes.chain(seated).find(meets) {
                return Ok(Some(Stop::Carrier(k, *f)));
            }
        }
        Ok(self.by_standing(b)?.map(Stop::Standing))
    }

    /// The first of the bodies that stand still which the crew at `e` is too near.
    fn by_standing(&self, e: Ends) -> R<Option<usize>> {
        let n = self.node(e);
        let node = [(n.0[0] + n.1[0]) / 2, (n.0[1] + n.1[1]) / 2];
        let far = |p: Xz, s: &Standing| len([p[0] - s.at[0], p[1] - s.at[1]]);
        for (k, (s, was)) in self.ask.standing.iter().zip(&self.close).enumerate() {
            // Too far off for any turn of the load to matter: its own outline is not worked out.
            if far(node, s) >= self.round + s.load && self.bodies(e).all(|p| far(p, s) >= s.carrier)
            {
                continue;
            }
            let now = self.off_body(e, s)?;
            if now.0 < s.load.min(was.0) || now.1 < s.carrier.min(was.1) {
                return Ok(Some(k));
            }
        }
        Ok(None)
    }

    /// The body that stands still which one walk from `a` to `b` comes too near with its back trailing ([`trailing`]).
    /// Such a body never makes room, so a load that swings into it stands there for good.
    fn swings_into(&self, a: Ends, b: Ends) -> R<Option<usize>> {
        // The whole crew and its load stay within two spans of its front.
        let near =
            |s: &Standing| off_segment(s.at, a.0, b.0) < 2 * self.ask.span + s.load.max(s.carrier);
        if !self.ask.standing.iter().any(near) {
            return Ok(None);
        }
        for e in trailing(a, b, self.ask.pace) {
            if let Some(k) = self.by_standing(e)? {
                return Ok(Some(k));
            }
        }
        Ok(None)
    }

    /// What keeps the crew from going from `a` to `b`, its load there from `held`.
    fn stop(&self, a: Ends, held: Ends, b: Ends) -> Option<Stop> {
        if let Some(stop) = self.kept(a, b).ok()? {
            return Some(stop);
        }
        self.load_goes(held, b).err()?;
        let but: Vec<Quad> = self.still_in(held).ok()?.iter().map(|b| b.0).collect();
        let (own, (front, back)) = (Meets::of(&self.ask.load).ok()?, self.node(b));
        let met = (self.fixed).hit_but(&own.at(front, back), own.band, &but);
        met.map(|f| Stop::Load(*f))
    }

    /// The load's outline as a step reads it.
    fn outline(&self, e: Ends) -> R<Quad> {
        let n = self.node(e);
        Ok(outline(n.0, n.1, &self.ask.load.as_held()?.0))
    }

    /// What the load is in at `e` of what it began in, as a carry's step keeps them: one it has left is met again.
    fn still_in(&self, e: Ends) -> R<Vec<(Quad, i64)>> {
        if self.began.is_empty() {
            return Ok(Vec::new());
        }
        let on = self.fixed.hits(&self.outline(e)?);
        let still = self.began.iter().filter(|(f, _)| on.contains(f));
        Ok(still.copied().collect())
    }

    /// Whether the load may go from `a` to `b`: clear of every box but those it is still in from where it began, and no
    /// deeper in those.
    fn load_goes(&self, a: Ends, b: Ends) -> R<()> {
        let began = self.still_in(a)?;
        let but: Vec<Quad> = began.iter().map(|(f, _)| *f).collect();
        way(self.fixed, &self.ask.load, self.node(a), self.node(b), &but)?;
        let at = self.pose(b)?;
        for (f, was) in &began {
            if depth_in(self.fixed, &self.ask.load, at, f)? > *was {
                return refuse(
                    "carry-load-blocked",
                    "it would go deeper into what it is in where it stands",
                );
            }
        }
        Ok(())
    }

    /// Whether the crew may go from `a` to `b`, a piece at most [`PIECE`] long.
    fn goes(&self, a: Ends, b: Ends) -> bool {
        way(
            self.fixed,
            &self.fat,
            self.node(a),
            self.node(b),
            &self.near,
        )
        .is_ok()
            && self.load_goes(a, b).is_ok()
            && self.kept(a, b).is_ok_and(|stop| stop.is_none())
    }

    /// The seated part one walk through `poses` would be stopped at, and by which carrier, as the walk's own guard looks
    /// for it (#5571): from rest straight toward that carrier's place at the end, then on along its way, always
    /// [`Ask::ahead`] far and no further than that place.
    fn ahead(&self, poses: &[Ends]) -> Option<(usize, Quad)> {
        let (first, last) = (*poses.first()?, *poses.last()?);
        if self.seated.is_empty() {
            return None;
        }
        let steps = std::iter::once((first, last)).chain(poses.windows(2).map(|w| (w[0], w[1])));
        for (a, b) in steps {
            for (k, ((p, q), end)) in
                (self.bodies(a).zip(self.bodies(b)).zip(self.bodies(last))).enumerate()
            {
                let d = [q[0] - p[0], q[1] - p[1]];
                let far = self.ask.ahead.min(len([end[0] - p[0], end[1] - p[1]]));
                let d = scale(d, far, len(d).max(1));
                let to = [p[0] + d[0], p[1] + d[1]];
                let walk = self.radius(k) + self.walk;
                if let Some(f) = self.seated.iter().find(|f| walks_into(f, p, to, walk)) {
                    return Some((k, *f));
                }
            }
        }
        None
    }

    /// Whether one walk takes the crew from `a` to `b`.
    fn walks(&self, a: Ends, b: Ends) -> bool {
        let turned = [
            (b.0[0] - b.1[0]) - (a.0[0] - a.1[0]),
            (b.0[1] - b.1[1]) - (a.0[1] - a.1[1]),
        ];
        let far = len([b.0[0] - a.0[0], b.0[1] - a.0[1]]) + len(turned);
        led(a, b, far / PIECE + 1).is_some_and(|poses| {
            self.ahead(&poses).is_none()
                && poses.windows(2).all(|w| self.goes(w[0], w[1]))
                && matches!(self.swings_into(a, b), Ok(None))
                && self.really_goes(a, b)
        })
    }

    /// Whether the crew goes from `a` to `b` clear of every box as it really does, its back trailing: with little room to
    /// spare its load is turned enough to meet a post, or its back walks at a box, that its places clear. True of a walk
    /// no longer than a step of the lattice: its back is hardly off its place, and a way may always be walked in those.
    fn really_goes(&self, a: Ends, b: Ends) -> bool {
        let middle = |e: Ends| [(e.0[0] + e.1[0]) / 2, (e.0[1] + e.1[1]) / 2];
        let (m, n) = (middle(a), middle(b));
        let turned = [
            (b.0[0] - b.1[0]) - (a.0[0] - a.1[0]),
            (b.0[1] - b.1[1]) - (a.0[1] - a.1[1]),
        ];
        // A step goes at most 1.42 [`STEP`] or turns by 15 degrees, a chord of 0.26 of the span.
        if len([n[0] - m[0], n[1] - m[1]]) <= STEP * 3 / 2 && len(turned) <= self.ask.span * 3 / 10
        {
            return true;
        }
        let far = self.round.max(self.ask.span) + TRAILS;
        let near = |i: usize| [m[i].min(n[i]) - far, m[i].max(n[i]) + far];
        let ([x0, x1], [z0, z1]) = (near(0), near(1));
        if self.fixed.near([x0, z0, x1, z1]).is_empty() && self.seated.is_empty() {
            return true;
        }
        (self.trail(a, b).windows(2)).all(|w| {
            self.load_goes(w[0], w[1]).is_ok()
                && self.kept(w[0], w[1]).is_ok_and(|stop| stop.is_none())
        })
    }

    /// Where the crew really is on one walk from `a` to `b`, a tick at a time ([`trailing`]), and there at its end. Nothing
    /// where its front only turns. With its front there, a back that is a tick from its place is at it: a follow goes a
    /// little past a place that stops, a body does not where something stands.
    fn trail(&self, a: Ends, b: Ends) -> Vec<Ends> {
        let tick = self.ask.pace * TICK / 1_000_000;
        let there = |e: &Ends| e.0 == b.0 && len([b.1[0] - e.1[0], b.1[1] - e.1[1]]) <= tick;
        let real = trailing(a, b, self.ask.pace);
        if real.is_empty() {
            return real;
        }
        let on = real.into_iter().take_while(|e| !there(e));
        std::iter::once(a).chain(on).chain([b]).collect()
    }

    /// What the load meets where it is sent, or on its one walk there.
    fn met(&self, from: Ends, to: Ends) -> R<()> {
        let poses = led(from, to, 100).unwrap_or_else(|| vec![to, to]);
        poses
            .windows(2)
            .try_for_each(|w| self.load_goes(w[0], w[1]))
    }

    /// The way where one walk is it, or else a search that has tried nothing yet. Refused where the crew cannot stand
    /// where it is sent.
    fn begin(&self) -> R<Result<Vec<Ends>, Seek>> {
        let (from, to) = (self.ask.from, self.ask.to);
        self.met(to, to)?;
        // A carrier that comes to stand nearer a thing than it may, from further off, cannot by any way.
        if self.kept(from, to)?.is_some() {
            let [x, z] = to.0.map(|v| v / 1000);
            return refuse(
                "carry-load-blocked",
                format!("no room for its carriers where it is sent, ({x}, {z}) mm"),
            );
        }
        if self.walks(from, to) {
            return Ok(Ok(vec![from, to]));
        }
        let lattice = Lattice::new(from)?;
        let band = lattice.half + AROUND;
        let start: State = (0, 0, 0);
        Ok(Err(Seek {
            left: self.left(&lattice, band)?,
            lattice,
            band,
            best: BTreeMap::from([(start, (0, None))]),
            open: BinaryHeap::from([Reverse((0, 0, start))]),
            tried: 0,
            cut: false,
        }))
    }

    /// `seek` gone on with: at most `slice` poses more, `budget` in all.
    fn seek(&self, seek: &mut Seek, slice: usize, budget: usize) -> Option<R<Vec<Ends>>> {
        let (from, to) = (self.ask.from, self.ask.to);
        let Seek {
            lattice,
            band,
            left,
            best,
            open,
            tried,
            cut,
        } = seek;
        let band = *band;
        let ahead = [to.0[0] - to.1[0], to.0[1] - to.1[1]];
        let guess = |s: State, e: Ends| {
            // Where the flood did not come, further than anywhere it did.
            let far = left.get(&(s.0, s.1)).copied().unwrap_or(4 * band);
            // The chord its front has yet to turn through, both ends at one middle.
            let h = [e.0[0] - e.1[0], e.0[1] - e.1[1]];
            let turn = len([ahead[0] - h[0], ahead[1] - h[1]]) / 2;
            GREED * far.max(turn)
        };
        let start: State = (0, 0, 0);
        let until = *tried + slice;
        while let Some(Reverse((f, g, s))) = open.pop() {
            if best.get(&s).is_some_and(|b| b.0 < g) {
                continue;
            }
            if *tried >= budget {
                *cut = true;
                break;
            }
            if *tried >= until {
                open.push(Reverse((f, g, s)));
                return None;
            }
            let here = match s == start {
                true => from,
                false => lattice.ends(s),
            };
            let near = len([here.0[0] - to.0[0], here.0[1] - to.0[1]]) <= 2 * STEP;
            if near && self.walks(here, to) {
                let mut poses: Vec<Ends> = turn_from(best, s)
                    .into_iter()
                    .map(|s| lattice.ends(s))
                    .collect();
                poses[0] = from;
                poses.push(to);
                return Some(Ok(self.shortened(&poses)));
            }
            *tried += 1;
            for (n, cost) in lattice.next(s) {
                let ng = g + cost;
                if best.get(&n).is_some_and(|b| b.0 <= ng) {
                    continue;
                }
                let there = lattice.ends(n);
                if !self.walks(here, there) {
                    continue;
                }
                let c = lattice.middle_of(n);
                if off_segment(c, from.1, from.0).min(off_segment(c, from.0, to.0)) > band {
                    *cut = true;
                    continue;
                }
                best.insert(n, (ng, Some(s)));
                open.push(Reverse((ng + guess(n, there), ng, n)));
            }
        }
        // What the straight way meets says more than a count of poses: it names the box.
        let straight = self
            .met(from, to)
            .err()
            .map_or(String::new(), |r| format!("; straight on, {}", r.detail));
        let [x, z] = to.0.map(|v| v / 1000);
        Some(refuse(
            match *cut {
                true => "carry-unproven",
                false => "carry-load-blocked",
            },
            format!(
                "no way with room for the load to ({x}, {z}) mm{}, {tried} poses tried{straight}",
                if *cut { " found" } else { "" },
            ),
        ))
    }

    /// How far each step of the lattice's middle is from where the crew is sent, µm, going round the boxes its load or its
    /// carriers meet ([`CLOSE`]), but for those the middle is as near where it stands or is sent. An estimate: nothing is proven by it.
    fn left(&self, lattice: &Lattice, band: i64) -> R<BTreeMap<(i64, i64), i64>> {
        const DIAG: i64 = STEP * 1_414_214 / 1_000_000;
        let (from, to) = (self.ask.from, self.ask.to);
        let (_, high) = self.ask.load.as_held()?;
        let middle = |e: Ends| [(e.0[0] + e.1[0]) / 2, (e.0[1] + e.1[1]) / 2];
        let ends = [middle(from), middle(to)];
        // What one of them walks under does not shut the crew's middle out: which of them goes there is not known here.
        let high_of = (0..2 + self.ask.sides.len()).map(|k| self.high(k)).min();
        let body = [BODY_LOW * 1000, high_of.unwrap_or(BODY_HIGH * 1000)];
        let shut = |c: Xz| {
            let near = (self.fixed).near([c[0] - CLOSE, c[1] - CLOSE, c[0] + CLOSE, c[1] + CLOSE]);
            near.into_iter().any(|n| {
                let ([lo, hi], f) = (self.fixed.heights[n], &self.fixed.quads[n]);
                let met = [high, body].iter().any(|h| lo < h[1] && hi > h[0]);
                let closes = |p: Xz| quad_distance(f, p) < CLOSE;
                met && closes(c) && !ends.into_iter().any(closes)
            })
        };
        let end = lattice.nearest(ends[1]);
        let mut best = BTreeMap::from([(end, 0i64)]);
        let mut open = BinaryHeap::from([Reverse((0i64, end))]);
        while let Some(Reverse((d, (i, j)))) = open.pop() {
            if best.get(&(i, j)).is_some_and(|b| *b < d) {
                continue;
            }
            for (a, b) in (-1..=1).flat_map(|a| (-1..=1).map(move |b| (a, b))) {
                let n = (i + a, j + b);
                let far = d + if a != 0 && b != 0 { DIAG } else { STEP };
                if best.get(&n).is_some_and(|b| *b <= far) {
                    continue;
                }
                let c = lattice.middle_of((n.0, n.1, 0));
                if off_segment(c, from.1, from.0).min(off_segment(c, from.0, to.0)) > band
                    || shut(c)
                {
                    continue;
                }
                best.insert(n, far);
                open.push(Reverse((far, n)));
            }
        }
        Ok(best)
    }

    /// `poses`, each reached from the last, as fewer walks: from each, the farthest one that one walk reaches.
    fn shortened(&self, poses: &[Ends]) -> Vec<Ends> {
        let mut out = vec![poses[0]];
        let mut at = 0;
        while at + 1 < poses.len() {
            at = (at + 2..poses.len())
                .rev()
                .find(|&k| self.walks(poses[at], poses[k]))
                .unwrap_or(at + 1);
            out.push(poses[at]);
        }
        out
    }
}
