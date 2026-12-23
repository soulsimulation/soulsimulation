//! Ways for a body higher than the ground is cut for (#9691). The walkers' ground is cut for a standing body
//! ([`crate::ground::BODY_HIGH`]); a higher one is held to the room over its own head at each step
//! ([`Surface::check_headroom`], #8397). A route found on that ground alone may lead it under a branch it does not fit
//! under. So its route search asks, of each leg over the open ground, whether the body gets along it: by the line
//! itself, or by a way round what hangs too low over it ([`Tall::round`]). A leg with neither is none. The line it then
//! walks goes by the same points.
//!
//! A body the ground is cut for asks nothing of this ([`Tall::of`]): its search is the one it had.
//!
//! Integers, µm, in the ground's frame.

use super::town::{ON_POINT, sq, walk};
use crate::controller::Controller;
use crate::ground::scene::Xz;
use crate::ground::{BODY_HIGH, SQUARE};
use crate::mover::{Body, Surface};
use crate::routes::{PatchAt, Room};
use replica::effects::Refusal;
use replica::ids::Id;
use replica::pose::Vec3;
use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

/// How far beside what hangs too low a way round it goes: past the distance a walker turns a corner early
/// ([`super::town::AT_CORNER`]). What hangs there is already grown by the body's radius.
const ASIDE: i64 = 150_000;
/// How far beside a line a way round is looked for.
const ABOUT: i64 = 2_000_000;

/// A body too high for the ground's own cut, on the open ground `node`.
pub(crate) struct Tall<'a> {
    surface: &'a Surface,
    node: Id,
    body: Body,
    /// The squares asked about, and whether anything there hangs too low.
    low: RefCell<BTreeMap<(i32, i32), bool>>,
}

impl<'a> Tall<'a> {
    /// `body` on the open ground `node`, whose surface is `surface`: none for one the ground is cut for.
    pub(crate) fn of(surface: Option<&'a Surface>, node: Id, body: &Body) -> Option<Tall<'a>> {
        if body.extent() <= BODY_HIGH * 1000 {
            return None;
        }
        surface.map(|surface| Tall {
            surface,
            node,
            body: *body,
            low: RefCell::default(),
        })
    }

    /// Refused by name where something hangs too low over `goal` itself (µm, `node`'s frame): no way ends there.
    pub(crate) fn check_goal(&self, node: Id, goal: Vec3) -> Result<(), Refusal> {
        let at = [goal.x, goal.z];
        if node == self.node && !self.surface.room_over(&self.body, at, at) {
            return Err(Refusal {
                name: "no-route",
                detail: "not enough headroom".to_owned(),
            });
        }
        Ok(())
    }

    /// The points to go by from `a` to `b`, so that nothing on the way hangs too low: none needed where the straight
    /// line is clear, `None` where neither it nor a way beside what hangs there will do.
    pub(crate) fn round(&self, a: Xz, b: Xz) -> Option<Vec<Xz>> {
        if self.surface.room_over(&self.body, a, b) {
            return Some(Vec::new());
        }
        self.by(a, b, &[])
    }

    /// The shortest way from `a` to `b`, not straight, by points beside what hangs too low about it and by `corners`.
    fn by(&self, a: Xz, b: Xz, corners: &[Xz]) -> Option<Vec<Xz>> {
        let under = |p| !self.surface.room_over(&self.body, p, p);
        if under(a) || under(b) {
            return None;
        }
        let about = [
            a[0].min(b[0]) - ABOUT,
            a[1].min(b[1]) - ABOUT,
            a[0].max(b[0]) + ABOUT,
            a[1].max(b[1]) + ABOUT,
        ];
        let mut at = vec![a, b];
        for [x, z, u, v] in self.surface.too_low(&self.body, about) {
            let (x, z, u, v) = (x - ASIDE, z - ASIDE, u + ASIDE, v + ASIDE);
            at.extend([[x, z], [u, z], [u, v], [x, v]]);
        }
        at.extend(corners);
        at.retain(|&p| !under(p));
        // The least first, by its way so far, the leg and the straight rest. A leg is walked only when it is the least
        // left, so most never are.
        let n = at.len();
        let (mut far, mut from, mut done) = (vec![0; n], vec![0; n], vec![false; n]);
        let mut legs = BinaryHeap::new();
        let mut u = 0;
        loop {
            done[u] = true;
            for w in (1..n).filter(|&w| !done[w]) {
                // Not the straight line, which is refused already.
                if (u, w) != (0, 1) {
                    let c = far[u] + length(at[u], at[w]);
                    legs.push(Reverse((c + length(at[w], b), c, w, u)));
                }
            }
            let (c, w, v) = loop {
                let Reverse((_, c, w, v)) = legs.pop()?;
                if !done[w]
                    && self.surface.room_over(&self.body, at[v], at[w])
                    && walks(self.surface, &self.body, at[v], at[w])
                {
                    break (c, w, v);
                }
            };
            (far[w], from[w], u) = (c, v, w);
            if w == 1 {
                break;
            }
        }
        let (mut way, mut k) = (Vec::new(), from[1]);
        while k != 0 {
            way.push(at[k]);
            k = from[k];
        }
        way.reverse();
        Some(way)
    }
}

impl Room for Tall<'_> {
    const ASKS: bool = true;

    fn over(&self, at: &PatchAt) -> bool {
        let Some(sq) = at.square.filter(|_| at.node == self.node) else {
            return false;
        };
        *self.low.borrow_mut().entry(sq).or_insert_with(|| {
            let side = SQUARE * 1000;
            let (x, z) = (i64::from(sq.0) * side, i64::from(sq.1) * side);
            let all = [x, z, x + side, z + side];
            !self.surface.too_low(&self.body, all).is_empty()
        })
    }

    fn stands(&self, p: [i64; 2]) -> bool {
        let p = p.map(|v| v * 1000);
        self.surface.room_over(&self.body, p, p)
    }

    fn leads(&self, line: &[[i64; 2]]) -> bool {
        let um = |p: [i64; 2]| p.map(|v| v * 1000);
        line.windows(2)
            .all(|w| self.round(um(w[0]), um(w[1])).is_some())
    }

    fn past(&self, line: &[[i64; 2]], corners: &[[i64; 2]]) -> Option<Vec<[i64; 2]>> {
        let um = |p: [i64; 2]| p.map(|v| v * 1000);
        let (&a, &b) = (line.first()?, line.last()?);
        let corners: Vec<Xz> = corners.iter().map(|&c| um(c)).collect();
        let by = self.by(um(a), um(b), &corners)?;
        let by = by.into_iter().map(|p| p.map(|v| v / 1000));
        Some([a].into_iter().chain(by).chain([b]).collect())
    }
}

fn length(a: Xz, b: Xz) -> i64 {
    let d = |k: usize| i128::from(b[k] - a[k]).pow(2);
    (d(0) + d(1)).isqrt() as i64
}

/// Whether `body`, were it at `from`, walks straight to `to` on the surface `s`: the controller's dry run.
pub(super) fn walks(s: &Surface, body: &Body, from: Xz, to: Xz) -> bool {
    let start = Vec3::new(from[0], body.pose.position.y, from[1]);
    let at = |b: &Body, p: Xz| {
        let q = b.pose.position;
        i128::from(q.x - p[0]).pow(2) + i128::from(q.z - p[1]).pow(2) <= sq(ON_POINT)
    };
    let way = walk([to[0] - from[0], to[1] - from[1]]);
    s.land(body, start).is_ok_and(|b| {
        at(&b, from) && Controller::probe(s, &b, way, 1_000_000, 0).is_ok_and(|b| at(&b, to))
    })
}
