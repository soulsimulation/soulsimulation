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
//! - **Two tries:** with [`turn::MARGIN`] of room round the load, then with none.
//! - **A refusal says whether it is proven** ([`NoWay::proven`]): every pose the crew can reach was tried, or its end is
//!   not clear. A search that gave up or left its band proves nothing.
//! - **Off the clock,** as every route search is; worldd asks it of its way thread.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use replica::effects::Refusal;
use replica::pose::{Quat, Vec3};

use super::turn::{BODY_HALF, Ends, GREED, Lattice, MARGIN, ROOM, STEP, State, bodies_clear};
use super::turn::{off_segment, turn_from};
use super::{Fixed, Load, Quad, R, depth_in, len, outline, outline_at, scale, way, yaw_toward};
use crate::ground::HUMAN_RADIUS;
use crate::ground::scene::Xz;

/// How many poses are tried at each margin before the search gives up.
pub const BUDGET: usize = 1_000;
/// The longest piece of a walk checked at once, µm: of the front's way and the back's turn together.
const PIECE: i64 = 100_000;

/// A body that stands still while the crew passes: where, how near the load's outline may come to it, and how near a
/// carrier may, µm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Standing {
    pub at: Xz,
    pub load: i64,
    pub carrier: i64,
}

/// Why a crew has no way: the refusal, and whether it is proven that there is none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoWay {
    pub refusal: Refusal,
    pub proven: bool,
}

/// The way of a crew whose carriers stand at `from` to where they stand at `to` (µm on the ground's plan): the poses it
/// walks through, `from` first and `to` last, each reached from the last by one walk ([`led`]). `began` is what its load
/// is in where it stands now ([`super::Carry::began_in`]): met only where it would go deeper.
pub fn room_way(
    load: &Load,
    fixed: &Fixed,
    (from, to): (Ends, Ends),
    began: &[Quad],
    standing: &[Standing],
    budget: usize,
) -> Result<Vec<Ends>, NoWay> {
    crate::commit::off_clock();
    let at = |margin| {
        let room = Room::new(load, fixed, from, (began, standing), margin).map_err(unread)?;
        room.search(from, to, budget)
    };
    at(MARGIN).or_else(|_| at(0))
}

fn unread(refusal: Refusal) -> NoWay {
    NoWay {
        refusal,
        proven: false,
    }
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

/// The carry's node with its carriers at `e`: between them, turned along their line.
fn node(load: &Load, e: Ends) -> R<(Vec3, Quat)> {
    let middle = |k: usize| (e.0[k] + e.1[k]) / 2;
    Ok((
        Vec3::new(middle(0), load.carried, middle(1)),
        yaw_toward([e.0[0] - e.1[0], e.0[1] - e.1[1]])?,
    ))
}

/// What a crew's way is judged by, at one margin.
struct Room<'a> {
    load: &'a Load,
    /// The load grown by the margin each way.
    fat: Load,
    fixed: &'a Fixed,
    /// Half the side of a carrier's square.
    body: i64,
    began: &'a [Quad],
    /// How deep the load is in each of `began` where it stands now.
    deep: Vec<i64>,
    /// What the grown load is in where it stands now: for these the load itself is asked for.
    near: Vec<Quad>,
    standing: &'a [Standing],
    /// How far the load and the nearer carrier are from each standing body now: nearer than its room, they may only
    /// move off.
    close: Vec<(i64, i64)>,
}

impl<'a> Room<'a> {
    fn new(
        load: &'a Load,
        fixed: &'a Fixed,
        from: Ends,
        (began, standing): (&'a [Quad], &'a [Standing]),
        margin: i64,
    ) -> R<Room<'a>> {
        let h = load.half;
        let fat = Load {
            half: Vec3::new(h.x + margin, h.y + margin, h.z + margin),
            ..*load
        };
        let (plan, band) = fat.as_held()?;
        let q = outline(from.0, from.1, &plan);
        let mut near = Vec::new();
        while let Some(f) = fixed.hit_but(&q, band, &near) {
            near.push(*f);
        }
        let mut room = Room {
            load,
            fat,
            fixed,
            // A hair inside a body's radius where no room is asked for, as a point aside is judged (#5533).
            body: match margin {
                0 => HUMAN_RADIUS * 1000 - 10_000,
                _ => BODY_HALF,
            },
            began,
            deep: Vec::new(),
            near,
            standing,
            close: Vec::new(),
        };
        let at = node(load, from)?;
        room.deep = began
            .iter()
            .map(|f| depth_in(fixed, load, at, f))
            .collect::<R<_>>()?;
        room.close = standing
            .iter()
            .map(|s| room.off(from, s))
            .collect::<R<_>>()?;
        Ok(room)
    }

    /// How far the load's own outline and the nearer carrier are from `s` with the carriers at `e`, µm.
    fn off(&self, e: Ends, s: &Standing) -> R<(i64, i64)> {
        let (q, _) = outline_at(self.load, node(self.load, e)?, 0)?;
        let side = |k: usize| {
            let (a, b) = (q[k], q[(k + 1) % 4]);
            i128::from(b[0] - a[0]) * i128::from(s.at[1] - a[1])
                - i128::from(b[1] - a[1]) * i128::from(s.at[0] - a[0])
        };
        let inside = (0..4).all(|k| side(k) >= 0) || (0..4).all(|k| side(k) <= 0);
        let edge = (0..4).map(|k| off_segment(s.at, q[k], q[(k + 1) % 4]));
        let load = if inside { 0 } else { edge.min().unwrap_or(0) };
        let far = |p: Xz| len([p[0] - s.at[0], p[1] - s.at[1]]);
        Ok((load, far(e.0).min(far(e.1))))
    }

    /// Whether the crew may stand at `e`: its load no deeper in what it began in, and off the bodies that stand still.
    fn stands(&self, e: Ends) -> R<bool> {
        let at = node(self.load, e)?;
        for (f, was) in self.began.iter().zip(&self.deep) {
            if depth_in(self.fixed, self.load, at, f)? > *was {
                return Ok(false);
            }
        }
        for (s, was) in self.standing.iter().zip(&self.close) {
            let now = self.off(e, s)?;
            if now.0 < s.load.min(was.0) || now.1 < s.carrier.min(was.1) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether the crew may go from `a` to `b`, both carriers straight.
    fn goes(&self, a: Ends, b: Ends) -> bool {
        way(self.fixed, &self.fat, a, b, &self.near).is_ok()
            && way(self.fixed, self.load, a, b, self.began).is_ok()
            && bodies_clear(self.fixed, a, b, self.body)
            && self.stands(b).unwrap_or(false)
    }

    /// Whether one walk takes the crew from `a` to `b`.
    fn walks(&self, a: Ends, b: Ends) -> bool {
        let turned = [
            (b.0[0] - b.1[0]) - (a.0[0] - a.1[0]),
            (b.0[1] - b.1[1]) - (a.0[1] - a.1[1]),
        ];
        let far = len([b.0[0] - a.0[0], b.0[1] - a.0[1]]) + len(turned);
        led(a, b, far / PIECE + 1)
            .is_some_and(|poses| poses.windows(2).all(|w| self.goes(w[0], w[1])))
    }

    fn search(&self, from: Ends, to: Ends, budget: usize) -> Result<Vec<Ends>, NoWay> {
        if let Err(refusal) = way(self.fixed, self.load, to, to, self.began) {
            return Err(NoWay {
                refusal,
                proven: true,
            });
        }
        if self.walks(from, to) {
            return Ok(vec![from, to]);
        }
        let lattice = Lattice::new(from).map_err(unread)?;
        let band = lattice.half + ROOM;
        let guess = |e: Ends| GREED * len([e.0[0] - to.0[0], e.0[1] - to.0[1]]);
        let start: State = (0, 0, 0);
        let mut best: BTreeMap<State, (i64, Option<State>)> = BTreeMap::from([(start, (0, None))]);
        let mut open = BinaryHeap::from([Reverse((guess(from), 0i64, start))]);
        let (mut tried, mut cut) = (0usize, false);
        while let Some(Reverse((_, g, s))) = open.pop() {
            if best.get(&s).is_some_and(|b| b.0 < g) {
                continue;
            }
            let here = lattice.ends(s);
            let near = len([here.0[0] - to.0[0], here.0[1] - to.0[1]]) <= 2 * STEP;
            if near && self.walks(here, to) {
                let states = turn_from(&best, s);
                let mut poses: Vec<Ends> = states.iter().map(|&s| lattice.ends(s)).collect();
                poses[0] = from;
                poses.push(to);
                return Ok(self.shortened(&poses));
            }
            tried += 1;
            if tried > budget {
                return Err(unread(Refusal {
                    name: "carry-unproven",
                    detail: format!("{budget} poses tried and no way with room for the load found"),
                }));
            }
            for (n, cost) in lattice.next(s) {
                let ng = g + cost;
                if best.get(&n).is_some_and(|b| b.0 <= ng) {
                    continue;
                }
                let there = lattice.ends(n);
                if !self.goes(here, there) {
                    continue;
                }
                let c = lattice.middle_of(n);
                if off_segment(c, from.1, from.0).min(off_segment(c, from.0, to.0)) > band {
                    cut = true;
                    continue;
                }
                best.insert(n, (ng, Some(s)));
                open.push(Reverse((ng + guess(there), ng, n)));
            }
        }
        // What the straight way meets says more than a count of poses: the box is named.
        let straight = led(from, to, 100).and_then(|poses| {
            poses
                .windows(2)
                .find_map(|w| way(self.fixed, self.load, w[0], w[1], self.began).err())
        });
        Err(NoWay {
            refusal: Refusal {
                name: "carry-load-blocked",
                detail: format!(
                    "no way with room for the load to ({}, {}) mm, {tried} poses tried{}",
                    to.0[0] / 1000,
                    to.0[1] / 1000,
                    straight.map_or(String::new(), |r| format!("; straight on, {}", r.detail))
                ),
            },
            proven: !cut,
        })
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
