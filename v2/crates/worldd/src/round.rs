//! Who sits facing whom hears them farther off (#12145): four benches round a fire, two across a wide room. Ordinary
//! talk carries 5 m over the floor, and two who sit across from each other at a fire sit farther apart than that. So a
//! line said by a Soul that sits reaches, besides whoever is within that, each who sits up to [`ROUND`] from it when
//! the two have each other in front ([`Bodies::round`]).
//!
//! - **In front**: within 65 degrees of the way its place faces ([`AHEAD`]). Across from each other, or on the next
//!   side of a ring; not side by side in a row, one behind the other, or with a back to the rest. What they sit round
//!   is not asked: a fire, a table, a stage or nothing.
//! - **No wall between**: the straight line from head to head meets no wall of a building (its own boxes, as walkers go
//!   round them). A table, a fire or a lamp is no wall; a doorway is a gap in one, its door open or shut.
//! - **Only while both sit**, on one floor. One who gets up, or stands or walks by, hears and is heard as far as
//!   anybody ([`sim::speech::LEAVE`]), from the next line on. A place that moves (a ride, a boat) is not asked.
//! - **When.** Worked out for the tick a line is said in, beside where its places are ([`crate::views::placed`]), and
//!   told to the view tier with that tick's record: the log says nothing of it, no form of it is stored and nothing is
//!   kept from one line to the next.
//! - **Cost.** Nothing for a speaker on its feet, or with nobody who sits facing it between talk's own reach and
//!   [`ROUND`]; else one look at the walls near them.

use std::collections::{BTreeMap, BTreeSet};

use replica::effects::{Effect, Event};
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::solid::{F_SOLIDS, now};
use replica::pose::{Quat, Vec3};
use replica::speech::{SAID, Said};
use replica::world_model::Audience;
use sim::controller::Stance;
use sim::ground::scene::xform_to;
use sim::reach::crosses;
use sim::slots::slot_front;
use sim::walk::town::Town;

use crate::bodies::Bodies;
use crate::words::SAY_REACH_MM;

/// Each who says something in a tick while it sits, and who hears it besides those near it.
pub type Round = BTreeMap<Id, BTreeSet<Id>>;

/// How far apart two who sit facing each other hear each other's ordinary talk, µm, over the floor. Inclusive. The
/// widest ring of benches in Eden is a little over 7 m across.
pub const ROUND: i64 = 8_000_000;
/// How much of the way to another must lie straight ahead of a sitter that has them in front, in thousandths: the
/// cosine of 65 degrees. On Eden's rings two on neighbouring sides that talk does not reach are up to 50 degrees off.
const AHEAD: i128 = 423;
/// How far over its seat a sitter's head is, µm: at 1.2 m on a bench.
const HEAD: i64 = 750_000;

/// One who sits: where its head is, in the frame of its floor, and which way its place faces there.
struct Sitter {
    body: Id,
    head: Vec3,
    front: Vec3,
}

impl Sitter {
    fn faces(&self, other: &Sitter) -> bool {
        let to = over_the_floor(self.head, other.head);
        let front = over_the_floor(Vec3::ZERO, self.front);
        let ahead = front[0] * to[0] + front[1] * to[1];
        let far = |v: [i128; 2]| v[0] * v[0] + v[1] * v[1];
        ahead > 0 && ahead * ahead * 1_000_000 >= AHEAD * AHEAD * far(front) * far(to)
    }
}

/// The way from `a` to `b` over the floor, x and z µm.
fn over_the_floor(a: Vec3, b: Vec3) -> [i128; 2] {
    [
        i128::from(b.x) - i128::from(a.x),
        i128::from(b.z) - i128::from(a.z),
    ]
}

/// A box that may stand between two heads: whose it is, its corners over the floor, its foot and its top, µm.
struct Stands {
    of: Id,
    ring: [[i64; 2]; 4],
    foot: i64,
    top: i64,
}

impl Stands {
    /// Whether it stands in the way from head `a` to head `b`: over the lower and the higher one.
    fn parts(&self, a: Vec3, b: Vec3) -> bool {
        self.foot < a.y.min(b.y)
            && self.top > a.y.max(b.y)
            && crosses(&self.ring, [a.x, a.z], [b.x, b.z])
    }
}

/// The least x and z, then the most, that `heads` lie within, µm.
fn bounds(heads: &[Vec3]) -> [i64; 4] {
    let none = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
    heads.iter().fold(none, |b, h| {
        [b[0].min(h.x), b[1].min(h.z), b[2].max(h.x), b[3].max(h.z)]
    })
}

/// The boxes near `heads`, points of `floor`, and those points, all in one frame: on the open ground those of all that
/// stands there, on a floor of a building its building's own, in its frame. `None` on any other floor.
fn boxes(town: &Town, floor: Id, heads: Vec<Vec3>) -> Option<(Vec<Stands>, Vec<Vec3>)> {
    if floor == town.ground {
        let near = town
            .boxes_near(bounds(&heads), floor)
            .map(|(of, b)| Stands {
                of,
                ring: b.ring,
                foot: b.y0,
                top: b.y1,
            });
        return Some((near.collect(), heads));
    }
    let tree = &town.tree;
    let of = (town.buildings.iter()).find(|b| b.floors.contains_key(&floor))?;
    let of = of.thing;
    let building = tree.handle(of)?;
    let x = xform_to(tree, tree.handle(floor)?, building).ok()?;
    let heads: Vec<Vec3> = (heads.into_iter())
        .map(|h| x.point(h).ok())
        .collect::<Option<_>>()?;
    let bb = bounds(&heads);
    let near = |row: &&Value| {
        let [x, z, hx, hz] = numbers(row);
        let far = hx + hz;
        x - far <= bb[2] && bb[0] <= x + far && z - far <= bb[3] && bb[1] <= z + far
    };
    let rows = match tree.node(building)?.fields().get(&F_SOLIDS) {
        Some(Value::Array(rows)) => rows.iter().filter(near).cloned().collect(),
        _ => Vec::new(),
    };
    let near = BTreeMap::from([(F_SOLIDS, Value::Array(rows))]);
    let near = now(&near, Vec3::ZERO, Quat::IDENTITY).ok()?.into_iter();
    let near = near.map(|b| Stands {
        of,
        ring: b.ring,
        foot: b.y0,
        top: b.y1,
    });
    Some((near.collect(), heads))
}

/// A box's middle and half sizes as its thing's record lists them, µm.
fn numbers(row: &Value) -> [i64; 4] {
    let mut n = [0_i64; 4];
    if let Value::Array(row) = row {
        for (n, v) in n.iter_mut().zip(row) {
            let mm = match v {
                Value::Uint(u) => i64::try_from(*u).unwrap_or(0),
                Value::Nint(u) => -1 - i64::try_from(*u).unwrap_or(0),
                _ => 0,
            };
            *n = mm.clamp(-1_000_000_000, 1_000_000_000) * 1_000;
        }
    }
    n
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
        let off = at.facing.rotate(at.spot(k)).ok()?;
        let over = Vec3::new(off.x, off.y + HEAD, off.z);
        Some(Sitter {
            body,
            head: at.point.plus(over).ok()?,
            front: at.facing.rotate(slot_front(yaw).ok()?).ok()?,
        })
    }

    /// Who hears the ordinary talk of `speaker` because the two sit facing each other, farther off than talk is sure to
    /// carry by itself: nobody when it does not sit.
    pub fn round(&self, speaker: Id) -> BTreeSet<Id> {
        let seated: BTreeSet<Id> = (self.slots.seated().into_iter())
            .filter(|(.., stance)| *stance == Stance::Sit)
            .map(|(body, ..)| body)
            .collect();
        let me = self.sitter(speaker, &seated);
        let Some((me, place)) = me.zip(self.slots.held_place(speaker)) else {
            return BTreeSet::new();
        };
        let far = |r: i64| i128::from(r) * i128::from(r);
        let apart = |at: [i64; 2]| {
            let [x, z] = over_the_floor(me.head, Vec3::new(at[0], 0, at[1]));
            (far(sim::speech::ENTER)..=far(ROUND)).contains(&(x * x + z * z))
        };
        let facing: Vec<Sitter> = (self.slots.in_places_on(place.floor, speaker).into_iter())
            .filter(|(_, at)| apart(*at))
            .filter_map(|(body, _)| self.sitter(body, &seated))
            .filter(|o| me.faces(o) && o.faces(&me))
            .collect();
        if facing.is_empty() {
            return BTreeSet::new();
        }
        let heads = [&me].into_iter().chain(&facing).map(|s| s.head).collect();
        let Some((boxes, heads)) = boxes(&self.town, place.floor, heads) else {
            return BTreeSet::new();
        };
        let building = |of: Id| self.town.buildings.iter().any(|b| b.thing == of);
        let wall = |b: Vec3| (boxes.iter()).any(|w| w.parts(heads[0], b) && building(w.of));
        (facing.iter().zip(&heads[1..]))
            .filter(|(_, head)| !wall(**head))
            .map(|(o, _)| o.body)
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
