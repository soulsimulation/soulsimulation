//! Who sits round one thing hears the others (#12145): a fire with a bench on each side, a long table. Ordinary talk
//! carries 5 m over the floor, and two who sit across from each other at a fire sit farther apart than that. So a line
//! said by a Soul that sits reaches, besides whoever is within that, each who sits with the same thing first in front of
//! them ([`Bodies::round`]), up to [`ROUND`] from it.
//!
//! - **The same thing in front.** What a sitter has in front of it is the first thing its seat faces, at most [`AHEAD`]
//!   away and as wide as itself: any thing, named by no kind. A place of the thing itself counts by the same rule: a log
//!   laid round a fire faces it, a stool of a table the table. Whoever sits beside it with their back to it has something
//!   else in front, or nothing.
//! - **Not in front**: what lies on the floor and is looked over ([`LOW`]), and a small thing somebody put down
//!   ([`SMALL`]). A building, with the walls between its rooms, a door and what nobody sitting sees over ([`HIGH`]) end
//!   the look: two who face one wall from its two sides sit round nothing.
//! - **What holds the seat is not sat round.** A larger thing the seat is a part of or stands on (a pavilion, a
//!   terrace) ends the look where it is first in front, and what else it holds is told apart from it: two on benches of
//!   one pavilion hear each other over its table, never because the pavilion is the same.
//! - **Only while it sits.** One who gets up, or stands or walks by, hears and is heard as far as anybody
//!   ([`sim::speech::LEAVE`]), from the next line on. A place that moves (a ride, a boat) is not asked.
//! - **When.** Worked out for the tick a line is said in, beside where its places are ([`crate::views::placed`]), and
//!   told to the view tier with that tick's record: the log says nothing of it, and no form of it is stored.
//! - **Cost.** Nothing for a speaker on its feet, or with nobody who sits between talk's own reach and [`ROUND`] from
//!   it; else one look at what stands ahead of it, and one at what stands ahead of those who face the same thing.

use std::collections::{BTreeMap, BTreeSet};

use replica::effects::{Effect, Event};
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::solid::{F_SOLIDS, Solid, now, tilted};
use replica::pose::{Quat, Vec3};
use replica::speech::{SAID, Said};
use replica::tree::{Handle, Tree};
use replica::world_model::{Audience, plain};
use sim::controller::Stance;
use sim::ground::scene::{FLOOR, Xform, carried, under_top, xform_to};
use sim::slots::slot_front;
use sim::walk::town::Town;

use crate::bodies::Bodies;
use crate::words::SAY_REACH_MM;

/// Each who says something in a tick while it sits, and who hears it besides those near it.
pub type Round = BTreeMap<Id, BTreeSet<Id>>;

/// How far apart two who sit round one thing hear each other's ordinary talk, µm, over the floor. Inclusive.
pub const ROUND: i64 = 8_000_000;
/// How far ahead of a seat the thing its sitter has in front of it may begin, µm.
const AHEAD: i64 = 4_000_000;
/// Half as wide as a sitter looks ahead, µm: its own width, so a fire's few logs are not looked past.
const HALF: i64 = 250_000;
/// What ends lower than this over the floor is looked over, µm: a rug, an edging.
const LOW: i64 = 100_000;
/// What reaches this high over the floor is not seen over by one who sits, µm.
const HIGH: i64 = 1_200_000;
/// A thing no wider than this, µm, was put down there: a bag, a ball.
const SMALL: i64 = 400_000;
/// A seat's own legs and arms end nearer in front of its sitter than this, µm: only what of its own thing reaches
/// farther is in front of it.
const OWN: i64 = 600_000;

/// One who sits: where on its floor, on what, and which way.
struct Sitter {
    body: Id,
    /// The thing it sits on.
    on: Id,
    /// The larger things that one is a part of or stands on.
    over: Vec<Id>,
    /// The floor's height there, µm.
    level: i64,
    /// Its place's point on the floor, x and z µm.
    at: [i64; 2],
    /// The way it faces there, a metre long, µm.
    front: [i64; 2],
}

/// How near and how far the part of the box `ring` lies that is within `half` of the line from `at` along `front`,
/// µm along it: less than 0 behind. `None` when no part of it does.
fn ahead(ring: &[[i64; 2]; 4], at: [i64; 2], front: [i64; 2], half: i64) -> Option<(i64, i64)> {
    let [fx, fz] = front.map(i128::from);
    let half = i128::from(half);
    // Each corner as far ahead and as far to the side.
    let c = ring.map(|[x, z]| {
        let from = |v: i64, i: usize| i128::from(v) - i128::from(at[i]);
        let (dx, dz) = (from(x, 0), from(z, 1));
        let a_metre = |v: i128| v / 1_000_000;
        (a_metre(dx * fx + dz * fz), a_metre(dx * fz - dz * fx))
    });
    let mut found: Option<(i128, i128)> = None;
    let mut take = |a: i128| {
        let (lo, hi) = found.unwrap_or((a, a));
        found = Some((lo.min(a), hi.max(a)));
    };
    for (i, &(a, side)) in c.iter().enumerate() {
        let (b, other) = c[(i + 1) % 4];
        if side.abs() <= half {
            take(a);
        }
        for edge in [-half, half] {
            if (side < edge) != (other < edge) {
                take(a + (b - a) * (edge - side) / (other - side));
            }
        }
    }
    let (lo, hi) = found?;
    Some((i64::try_from(lo).ok()?, i64::try_from(hi).ok()?))
}

impl Sitter {
    /// How far in front of it the box begins and ends, µm. One that begins beside or behind it (the next chair, a table
    /// over its knees) is in front only where it lies straight ahead.
    fn before(&self, b: &Solid) -> Option<(i64, i64)> {
        let (lo, hi) = ahead(&b.ring, self.at, self.front, HALF)?;
        if lo > 0 {
            return Some((lo, hi));
        }
        let (_, hi) = ahead(&b.ring, self.at, self.front, 0)?;
        (hi > 0).then_some((0, hi))
    }

    /// The first thing in front of it among `boxes`; `None` when nothing is, or something it cannot see over, or that
    /// holds its seat.
    fn faces(&self, boxes: &[(Id, Solid)]) -> Option<Id> {
        let first = (boxes.iter())
            .filter(|(_, b)| b.y1 > self.level + LOW && b.y0 < self.level + HIGH)
            .filter_map(|(t, b)| {
                let (lo, hi) = self.before(b)?;
                let own = *t == self.on && (lo == 0 || hi < OWN);
                (lo <= AHEAD && !own).then_some((lo, *t, b.y1))
            })
            .min()?;
        let (_, thing, top) = first;
        (top < self.level + HIGH && !self.over.contains(&thing)).then_some(thing)
    }

    /// The part of the floor it looks over for that.
    fn looks(&self) -> Bounds {
        let [(x, u), (z, v)] =
            [0, 1].map(|i| (self.at[i], self.at[i] + self.front[i] * (AHEAD / 1_000_000)));
        let (least, most) = ([x.min(u), z.min(v)], [x.max(u), z.max(v)]);
        [
            least[0] - HALF,
            least[1] - HALF,
            most[0] + HALF,
            most[1] + HALF,
        ]
    }
}

/// A part of a floor: its least x and z, then its most, µm.
type Bounds = [i64; 4];

/// Holds nothing; what [`joined`] starts from.
const NOWHERE: Bounds = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];

fn joined(a: Bounds, b: Bounds) -> Bounds {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

fn meet(a: Bounds, b: Bounds) -> bool {
    a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3]
}

fn bounds(boxes: &[Solid]) -> Bounds {
    let corners = boxes.iter().flat_map(|b| b.ring);
    corners.fold(NOWHERE, |w, [x, z]| joined(w, [x, z, x, z]))
}

/// The larger things on `floor` that `thing` is a part of or stands on.
fn holders(tree: &Tree, thing: Id, floor: Id) -> Vec<Id> {
    let up = |id: Id| tree.node(tree.handle(id)?)?.parent();
    let below = |id: &Id| *id != floor;
    std::iter::successors(up(thing).filter(below), |id| up(*id).filter(below)).collect()
}

/// A box's numbers as its thing's record lists them, µm: its middle, its half sizes, its turn, its foot and top.
fn numbers(row: &Value) -> [i64; 7] {
    let mut n = [0_i64; 7];
    if let Value::Array(row) = row {
        for (n, v) in n.iter_mut().zip(row) {
            let mm = match v {
                Value::Uint(u) => i64::try_from(*u).unwrap_or(0),
                Value::Nint(u) => -1 - i64::try_from(*u).unwrap_or(0),
                _ => 0,
            };
            *n = mm.saturating_mul(1_000);
        }
    }
    n
}

/// How far from its middle a box of these numbers reaches at most, however it and its thing are turned.
fn reach([_, _, hx, hz, _, y0, y1]: [i64; 7]) -> i64 {
    let high = y0.saturating_abs().max(y1.saturating_abs());
    [hz, high].into_iter().fold(hx, i64::saturating_add)
}

/// Where the frame of `child`, which `h` holds, lies when that of `h` lies at `x`.
fn within(tree: &Tree, child: Handle, h: Handle, x: &Xform) -> Option<Xform> {
    let c = xform_to(tree, child, h).ok()?;
    Some(Xform {
        pos: x.point(c.pos).ok()?,
        rot: x.rot.then(c.rot).ok()?,
    })
}

/// The boxes that stand on a floor near a part of it, in its frame, each with its thing.
struct Near<'a> {
    tree: &'a Tree,
    /// The things that hold the seat of somebody who is asked about: what each of them holds is a thing of its own.
    over: &'a BTreeSet<Id>,
    bb: Bounds,
    out: Vec<(Id, Solid)>,
}

impl Near<'_> {
    fn far(&self, at: Vec3, reach: i64) -> bool {
        let [least, most] = [-reach, reach].map(|r| [at.x, at.z].map(|v| v.saturating_add(r)));
        !meet([least[0], least[1], most[0], most[1]], self.bb)
    }

    /// What `h` holds, whose frame lies at `x`.
    fn held(&mut self, h: Handle, x: &Xform) {
        let tree = self.tree;
        for &k in tree.children(h).unwrap_or(&[]) {
            // A floor of a building is asked about by itself.
            let floor = (tree.node(k)).is_some_and(|n| plain(n.kind().as_str()) == FLOOR);
            if !floor
                && !carried(tree, k)
                && let Some(x) = within(tree, k, h, x)
            {
                self.look(k, &x);
            }
        }
    }

    /// `h`, whose frame lies at `x`: a thing with what it holds, or, of one that holds a seat, a room or another frame
    /// that is nothing to look at itself, each of the things it holds.
    fn look(&mut self, h: Handle, x: &Xform) {
        let Some(n) = self.tree.node(h) else { return };
        let (id, fields) = (n.id(), n.fields());
        let solid = fields.contains_key(&F_SOLIDS);
        if solid && !self.over.contains(&id) {
            if !self.far(x.pos, widest(self.tree, h)) {
                let mut boxes = Vec::new();
                self.whole(h, x, &mut boxes);
                self.thing(id, boxes);
            }
            return;
        }
        if solid {
            self.out
                .extend(own(self.tree, h, x).into_iter().map(|b| (id, b)));
        }
        self.held(h, x);
    }

    /// The boxes of `h`, whose frame lies at `x`, and of all it holds.
    fn whole(&self, h: Handle, x: &Xform, out: &mut Vec<Solid>) {
        let tree = self.tree;
        out.extend(own(tree, h, x));
        for &k in tree.children(h).unwrap_or(&[]) {
            if !carried(tree, k)
                && let Some(x) = within(tree, k, h, x)
            {
                self.whole(k, &x, out);
            }
        }
    }

    /// Takes thing `id` with all its `boxes`, if it is near and wider than what somebody put down there.
    fn thing(&mut self, id: Id, boxes: Vec<Solid>) {
        let w = bounds(&boxes);
        if meet(w, self.bb) && (w[2] - w[0] > SMALL || w[3] - w[1] > SMALL) {
            self.out.extend(boxes.into_iter().map(|b| (id, b)));
        }
    }

    /// The own boxes of building `h`, whose frame lies at `x`: its walls, only those near.
    fn walls(&mut self, h: Handle, x: &Xform) {
        let Some(n) = self.tree.node(h) else { return };
        let Some(Value::Array(rows)) = n.fields().get(&F_SOLIDS) else {
            return;
        };
        let near = |row: &&Value| {
            let n = numbers(row);
            (x.point(Vec3::new(n[0], 0, n[1]))).is_ok_and(|at| !self.far(at, reach(n)))
        };
        let near = rows.iter().filter(near).cloned().collect();
        let fields = BTreeMap::from([(F_SOLIDS, Value::Array(near))]);
        let boxes = now(&fields, x.pos, x.rot).unwrap_or_default();
        self.out.extend(boxes.into_iter().map(|b| (n.id(), b)));
    }
}

/// The boxes of `h` alone, whose frame lies at `x`: those its record lists, and, as the ground has it
/// ([`under_top`]), the one under what its legs hold up. A table lists its four legs and nothing between them.
fn own(tree: &Tree, h: Handle, x: &Xform) -> Vec<Solid> {
    let Some(n) = tree.node(h) else {
        return Vec::new();
    };
    let mut boxes = now(n.fields(), x.pos, x.rot).unwrap_or_default();
    if !boxes.is_empty()
        && !tilted(x.rot).unwrap_or(true)
        && let Some(([x0, z0, x1, z1], y0, y1)) = under_top(tree, h)
    {
        let corner = |[u, v]: [i64; 2]| x.point(Vec3::new(u, 0, v)).ok().map(|p| [p.x, p.z]);
        let corners = [[x0, z0], [x1, z0], [x1, z1], [x0, z1]].map(corner);
        if let [Some(a), Some(b), Some(c), Some(d)] = corners {
            boxes.push(Solid {
                ring: [a, b, c, d],
                y0: y0 + x.pos.y,
                y1: y1 + x.pos.y,
            });
        }
    }
    boxes
}

/// How far from its own middle thing `h` reaches at most with all it holds, however they are turned, µm.
fn widest(tree: &Tree, h: Handle) -> i64 {
    let Some(n) = tree.node(h) else { return 0 };
    let across = |x: i64, z: i64| x.saturating_abs().saturating_add(z.saturating_abs());
    let mut most = 0;
    if let Some(Value::Array(rows)) = n.fields().get(&F_SOLIDS) {
        for n in rows.iter().map(numbers) {
            most = most.max(across(n[0], n[1]).saturating_add(reach(n)));
        }
    }
    for &k in tree.children(h).unwrap_or(&[]) {
        if !carried(tree, k)
            && let Ok(x) = xform_to(tree, k, h)
        {
            let off = across(x.pos.x, x.pos.z).saturating_add(x.pos.y.saturating_abs());
            most = most.max(off.saturating_add(widest(tree, k)));
        }
    }
    most
}

/// The boxes that stand on `floor` near `bb`, in its frame, each with its thing: a floor of a building with the
/// building's walls, which hang on it and not on the floor.
fn standing_on(town: &Town, floor: Id, over: &BTreeSet<Id>, bb: Bounds) -> Vec<(Id, Solid)> {
    let tree = &town.tree;
    let Some(on) = tree.handle(floor) else {
        return Vec::new();
    };
    let mut near = Near {
        tree,
        over,
        bb,
        out: Vec::new(),
    };
    if floor == town.ground {
        let mut things: BTreeMap<Id, Vec<Solid>> = BTreeMap::new();
        for (t, b) in town.boxes_near(bb, floor) {
            let boxes = things.entry(t).or_default();
            if !over.contains(&t) {
                boxes.push(Solid {
                    ring: b.ring,
                    y0: b.y0,
                    y1: b.y1,
                });
            }
        }
        for (t, boxes) in things {
            if !over.contains(&t) {
                near.thing(t, boxes);
            } else if let Some(h) = tree.handle(t)
                && let Some(x) = within(tree, h, on, &Xform::IDENTITY)
            {
                near.look(h, &x);
            }
        }
        return near.out;
    }
    near.held(on, &Xform::IDENTITY);
    let of = (town.buildings.iter()).find(|b| b.floors.contains_key(&floor));
    if let Some(h) = of.and_then(|b| tree.handle(b.thing))
        && let Some(x) = back(tree, on, h)
    {
        near.walls(h, &x);
        near.held(h, &x);
    }
    near.out
}

/// Where the frame of building `h` lies in that of its floor `on`.
fn back(tree: &Tree, on: Handle, h: Handle) -> Option<Xform> {
    let x = xform_to(tree, on, h).ok()?;
    let [qw, qx, qy, qz] = x.rot.parts();
    Some(Xform {
        pos: x.back(Vec3::ZERO).ok()?,
        // A half turn is its own way back, and one of the two is not how a turn is written.
        rot: (Quat::new(qw, -qx, -qy, -qz))
            .or_else(|_| Quat::new(-qw, qx, qy, qz))
            .ok()?,
    })
}

/// Whether `thing` is a building or stands in a doorway of one.
fn built(town: &Town, thing: Id) -> bool {
    (town.buildings.iter())
        .any(|b| b.thing == thing || b.links.iter().any(|l| l.door == Some(thing)))
}

impl Bodies {
    /// `body`, if it sits: not on its way into its place or out of it, and not in one that moves.
    fn sitter(&self, body: Id, seated: &BTreeSet<Id>) -> Option<Sitter> {
        let at = self.slots.held_place(body)?;
        if !seated.contains(&body) || self.slots.moves(at.thing) {
            return None;
        }
        let (_, _, k) = self.slots.spot_of(body)?;
        let turned = at.turns.get(k as usize).copied().unwrap_or(0);
        let yaw = at.yaw.rem_euclid(360_000) + turned.rem_euclid(360_000);
        let front = at.facing.rotate(slot_front(yaw).ok()?).ok()?;
        let off = at.facing.rotate(at.spot(k)).ok()?;
        Some(Sitter {
            body,
            on: at.thing,
            over: holders(&self.town.tree, at.thing, at.floor),
            level: at.point.y - at.place.height,
            at: [at.point.x + off.x, at.point.z + off.z],
            front: [front.x, front.z],
        })
    }

    /// Who hears the ordinary talk of `speaker` because they sit round one thing with it, farther off than talk is
    /// sure to carry by itself: nobody when it does not sit, or sits round nothing.
    pub fn round(&self, speaker: Id) -> BTreeSet<Id> {
        let none = BTreeSet::new;
        let Some(place) = self.slots.held_place(speaker) else {
            return none();
        };
        let floor = place.floor;
        let seated: BTreeSet<Id> = (self.slots.seated().into_iter())
            .filter(|(.., stance)| *stance == Stance::Sit)
            .map(|(body, ..)| body)
            .collect();
        let Some(me) = self.sitter(speaker, &seated) else {
            return none();
        };
        let apart = |at: [i64; 2]| {
            let d = |i: usize| i128::from(at[i]) - i128::from(me.at[i]);
            d(0) * d(0) + d(1) * d(1)
        };
        let within = |r: i64| i128::from(r) * i128::from(r);
        let others: Vec<Sitter> = (self.slots.in_places_on(floor, speaker).into_iter())
            .filter(|(_, at)| (within(sim::speech::ENTER)..=within(ROUND)).contains(&apart(*at)))
            .filter_map(|(body, _)| self.sitter(body, &seated))
            .collect();
        if others.is_empty() {
            return none();
        }
        let over: BTreeSet<Id> = (others.iter().chain([&me]))
            .flat_map(|s| s.over.iter().copied())
            .collect();
        let mut its = standing_on(&self.town, floor, &over, me.looks());
        let Some(thing) = me.faces(&its) else {
            return none();
        };
        if built(&self.town, thing) {
            return none();
        }
        // Of those who sit near most have something else ahead (in a hall the seats of the next row): the thing's own
        // boxes tell it, before anybody asks what stands between.
        its.retain(|(t, _)| *t == thing);
        let others: Vec<Sitter> = (others.into_iter())
            .filter(|o| o.faces(&its) == Some(thing))
            .collect();
        if others.is_empty() {
            return none();
        }
        let bb = (others.iter()).fold(NOWHERE, |bb, o| joined(bb, o.looks()));
        let boxes = standing_on(&self.town, floor, &over, bb);
        (others.iter())
            .filter(|o| o.faces(&boxes) == Some(thing))
            .map(|o| o.body)
            .collect()
    }

    /// [`Bodies::round`] of each whose ordinary talk to everyone is among `effects`, a tick's.
    pub fn rounds(&self, effects: &[Effect]) -> Round {
        let says = |e: &&Effect| {
            let to = e.envelope.audience;
            let ordinary = |v: &Event| {
                v.name.as_str() == SAID
                    && Said::read(&v.to_value(), to).is_ok_and(|s| s.reach_mm == SAY_REACH_MM)
            };
            to == Audience::Everyone && e.events.iter().flatten().any(ordinary)
        };
        let speakers: BTreeSet<Id> = (effects.iter().filter(says))
            .map(|e| e.envelope.node)
            .collect();
        (speakers.into_iter())
            .map(|s| (s, self.round(s)))
            .filter(|(_, hear)| !hear.is_empty())
            .collect()
    }
}
