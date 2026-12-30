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
//!   ([`SMALL`]). A building, a door and what nobody sitting sees over ([`HIGH`]) end the look: two who face one wall
//!   from its two sides sit round nothing.
//! - **Only while it sits.** One who gets up, or stands or walks by, hears and is heard as far as anybody
//!   ([`sim::speech::LEAVE`]), from the next line on. A place that moves (a ride, a boat) is not asked.
//! - **When.** Worked out for the tick a line is said in, beside where its places are ([`crate::views::placed`]), and
//!   told to the view tier with that tick's record: the log says nothing of it, and no form of it is stored.
//! - **Cost.** Nothing for a speaker on its feet, or with nobody who sits between talk's own reach and [`ROUND`] from
//!   it; else one look at the boxes that stand near it.

use std::collections::{BTreeMap, BTreeSet};

use replica::effects::{Effect, Event};
use replica::ids::Id;
use replica::speech::{SAID, Said};
use replica::world_model::Audience;
use sim::controller::Stance;
use sim::ground::scene::{F_SOLIDS, Solid, solids_under};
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

/// One who sits: where, on what, over which floor, and which way.
struct Sitter {
    body: Id,
    /// The thing it sits on.
    on: Id,
    /// The floor's node and its height, µm.
    floor: Id,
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

    /// The first thing in front of it among `boxes`; `None` when nothing is, or something it cannot see over.
    fn faces(&self, boxes: &[(Id, Solid)], small: &BTreeSet<Id>) -> Option<Id> {
        let first = (boxes.iter())
            .filter(|(t, b)| {
                b.y1 > self.level + LOW && b.y0 < self.level + HIGH && !small.contains(t)
            })
            .filter_map(|(t, b)| {
                let (lo, hi) = self.before(b)?;
                let own = *t == self.on && (lo == 0 || hi < OWN);
                (lo <= AHEAD && !own).then_some((lo, *t, b.y1))
            })
            .min()?;
        let (_, thing, top) = first;
        (top < self.level + HIGH).then_some(thing)
    }
}

/// The boxes that stand on `floor` near `bb` (x and z, µm: least, then most), in its frame, each with its thing: of the
/// open ground those near it, of a floor of a building all that stand in its rooms.
fn standing_on(town: &Town, floor: Id, bb: [i64; 4]) -> Vec<(Id, Solid)> {
    if floor == town.ground {
        let near = town.boxes_near(bb, floor);
        return near.map(|(t, b)| (t, b.clone())).collect();
    }
    let tree = &town.tree;
    let Some(on) = tree.handle(floor) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut next = tree.children(on).unwrap_or(&[]).to_vec();
    while let Some(h) = next.pop() {
        let Some(n) = tree.node(h) else { continue };
        if n.fields().contains_key(&F_SOLIDS) {
            let boxes = solids_under(tree, h, on).unwrap_or_default();
            out.extend(boxes.into_iter().map(|b| (n.id(), b)));
        } else {
            // A room, or another frame that is nothing to look at itself.
            next.extend(tree.children(h).unwrap_or(&[]).iter().copied());
        }
    }
    out
}

/// The things among `boxes` that are no wider than [`SMALL`] either way.
fn small(boxes: &[(Id, Solid)]) -> BTreeSet<Id> {
    let mut wide: BTreeMap<Id, [i64; 4]> = BTreeMap::new();
    for (t, b) in boxes {
        let w = wide
            .entry(*t)
            .or_insert([i64::MAX, i64::MAX, i64::MIN, i64::MIN]);
        for [x, z] in b.ring {
            *w = [w[0].min(x), w[1].min(z), w[2].max(x), w[3].max(z)];
        }
    }
    wide.retain(|_, w| w[2] - w[0] <= SMALL && w[3] - w[1] <= SMALL);
    wide.into_keys().collect()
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
            floor: at.floor,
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
        let far = ROUND + AHEAD;
        let [x, z] = me.at;
        let boxes = standing_on(&self.town, floor, [x - far, z - far, x + far, z + far]);
        let small = small(&boxes);
        let Some(thing) = me.faces(&boxes, &small) else {
            return none();
        };
        if built(&self.town, thing) {
            return none();
        }
        (others.iter())
            .filter(|o| o.faces(&boxes, &small) == Some(thing))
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
