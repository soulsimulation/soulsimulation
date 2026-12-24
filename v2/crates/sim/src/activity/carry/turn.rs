//! A long load turned through a door (0.135 R2, #2814): when the straight way to a lift's destination clips fixed
//! geometry, a search over the load's poses finds a way that turns it, or the lift is refused by name.
//!
//! - **A pose** is the carry's middle on a lattice of [`STEP`] round the middle at the lift, and its heading, one of
//!   [`TURNS`] about the heading at the lift. The carriers stand as the carry's frame has them ([`super::Carry`]'s
//!   pose): in line, half their span either side of the middle. So a pose is exactly where the two would stand.
//! - **A move** is one lattice step of the middle (eight ways) or one turn about it. Each is checked with C7's own
//!   check ([`super::way`]: the load's outline between its carriers at every [`super::SWEEP_STEP`] of either end, as
//!   it is held, at its own height), the load grown by [`MARGIN`] each way so two carriers walking it a little out of
//!   step stay legal; and each carrier's body, a square of [`BODY_HALF`] about it, against the boxes a walking body
//!   meets ([`Fixed::hit`]), at the same steps. No move goes through forbidden geometry, so neither does the way.
//! - **The search** is a weighted A* (cost: how far the farther end moves; estimate: [`GREED`] times the front's
//!   distance to the destination), in a fixed order, so the same world gives the same way. The middle stays within [`ROOM`] beyond half the span of
//!   the straight way (from the back, to the front, to the destination). It ends when the front is within [`STEP`]
//!   of the destination. Every pose of that band tried, none there: `carry-load-blocked`, before the lift. More than
//!   `budget` poses tried: `carry-unproven`. [`BUDGET`] is small, so a lift is answered soon: a way through a door
//!   near the lift, not a long way round (a destination beyond it is refused unproven; lift for the door's far side,
//!   then lift again).
//! - **Off the clock.** The search is a route search: it calls `crate::commit::off_clock`, so on the world's clock
//!   thread it panics in a debug build and is counted in a release build. worldd's engine asks it of its own thread
//!   and answers the lift when the way comes back; the same inputs give the same way on any thread.
//! - **The way is the world's** ([`super::Carry::way`]): kept on the carry at the lift and said to its audience
//!   (`souls:carry-way`), so its carriers walk it pose by pose; each tick is still checked by C7's check.
//!
//! Not here: carriers that swing about their grips (the group held in line is the load plus both reaches and both
//! bodies, so a 2 m board cannot round a corner between 1.2 m corridors: #2814's corner, proposed as a task); three
//! carriers or more turning; stairs.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use replica::pose::{Quat, Vec3};

use super::{Fixed, Load, Quad, R, SWEEP_STEP, len, pose_refusal, refuse, scale, way};
use crate::ground::scene::Xz;

/// The lattice's step for the carry's middle, µm.
pub const STEP: i64 = 200_000;
/// How many headings the lattice has, about the heading at the lift: 15 degrees apart.
pub const TURNS: i64 = 24;
/// How much the load is grown each way while a way is searched, µm: two carriers walking it a little out of step,
/// each tick still checked by C7 against its own outline, stay clear.
pub const MARGIN: i64 = 100_000;
/// Half the side of the square a carrier's body takes up while a way is searched, µm: the body's 0.28 m and 50 mm.
pub const BODY_HALF: i64 = 330_000;
/// The same for the body alone, µm: what a crew that already stands nearer to something than [`BODY_HALF`] takes its
/// first step out by.
const BODY_ALONE: i64 = 280_000;
/// How far beyond half the span the middle may stray from the straight way, µm.
pub const ROOM: i64 = 2_000_000;
/// How many poses the search tries before it gives up as unproven. It bounds how long a lift waits for its way, off
/// the clock: measured in release at about 20 µs a pose on a ground of posts every 1.5 m
/// (`r2_a_sealed_destination_never_holds_the_clock`), a few milliseconds at most. A door near the lift takes about a
/// hundred.
pub const BUDGET: usize = 200;
/// How much the estimate counts against the cost so far: more than one, so the search heads for the destination
/// and tries few poses (a weighted A*; the way found is legal, not always the shortest).
pub const GREED: i64 = 2;

/// A pose on the lattice: the middle's steps along x and z from the middle at the lift, and the heading's.
pub(super) type State = (i64, i64, i64);

/// Where each carrier stands, `(front, back)` on the open ground's plan, µm.
pub type Ends = (Xz, Xz);

fn square(p: Xz, d: Xz, half: i64) -> Quad {
    let u = scale(d, half, len(d));
    let n = [-u[1], u[0]];
    [
        [p[0] + u[0] + n[0], p[1] + u[1] + n[1]],
        [p[0] + u[0] - n[0], p[1] + u[1] - n[1]],
        [p[0] - u[0] - n[0], p[1] - u[1] - n[1]],
        [p[0] - u[0] + n[0], p[1] - u[1] + n[1]],
    ]
}

/// Whether both carriers' bodies stay clear of what a walking body meets as they walk from `a` to `b`, at every
/// twice [`SWEEP_STEP`] of either: a body between two of those is within half that, 50 mm, of one, and the square
/// checked there is 50 mm wider than the body's 0.28 m.
fn bodies_clear(fixed: &Fixed, a: Ends, b: Ends) -> bool {
    bodies_clear_by(BODY_HALF, fixed, a, b)
}

/// [`bodies_clear`] with each body's square `half` a side.
fn bodies_clear_by(half: i64, fixed: &Fixed, a: Ends, b: Ends) -> bool {
    let moved = |p: Xz, q: Xz| len([q[0] - p[0], q[1] - p[1]]);
    let n = moved(a.0, b.0)
        .max(moved(a.1, b.1))
        .div_euclid(2 * SWEEP_STEP)
        + 1;
    let between = |p: Xz, q: Xz, k: i64| {
        let d = scale([q[0] - p[0], q[1] - p[1]], k, n);
        [p[0] + d[0], p[1] + d[1]]
    };
    (0..=n).all(|k| {
        let (f, r) = (between(a.0, b.0, k), between(a.1, b.1, k));
        let d = [f[0] - r[0], f[1] - r[1]];
        fixed.hit(&square(f, d, half)).is_none() && fixed.hit(&square(r, d, half)).is_none()
    })
}

/// The distance from `p` to the segment `a`–`b`, µm.
pub(super) fn off_segment(p: Xz, a: Xz, b: Xz) -> i64 {
    let d = [i128::from(b[0] - a[0]), i128::from(b[1] - a[1])];
    let v = [i128::from(p[0] - a[0]), i128::from(p[1] - a[1])];
    let dd = d[0] * d[0] + d[1] * d[1];
    let t = if dd == 0 {
        0
    } else {
        (v[0] * d[0] + v[1] * d[1]).clamp(0, dd)
    };
    let q = [
        a[0] + (d[0] * t / dd.max(1)) as i64,
        a[1] + (d[1] * t / dd.max(1)) as i64,
    ];
    len([p[0] - q[0], p[1] - q[1]])
}

/// The poses of a search about where a crew stands: its middle [`STEP`] apart, [`TURNS`] headings.
pub(super) struct Lattice {
    middle: Xz,
    /// Half the carriers' span, µm.
    pub(super) half: i64,
    halves: Vec<Xz>,
}

impl Lattice {
    pub(super) fn new((front, back): Ends) -> R<Lattice> {
        let middle = [(front[0] + back[0]) / 2, (front[1] + back[1]) / 2];
        let h = Vec3::new(front[0] - middle[0], 0, front[1] - middle[1]);
        let halves = (0..TURNS)
            .map(|k| {
                let v = Quat::from_yaw_mdeg(k * 360_000 / TURNS)
                    .and_then(|q| q.rotate(h))
                    .map_err(pose_refusal)?;
                Ok([v.x, v.z])
            })
            .collect::<R<_>>()?;
        Ok(Lattice {
            middle,
            half: len([h.x, h.z]),
            halves,
        })
    }

    /// The step of the middle nearest `p`.
    pub(super) fn nearest(&self, p: Xz) -> (i64, i64) {
        let at = |i: usize| (p[i] - self.middle[i] + STEP / 2).div_euclid(STEP);
        (at(0), at(1))
    }

    pub(super) fn middle_of(&self, s: State) -> Xz {
        [self.middle[0] + s.0 * STEP, self.middle[1] + s.1 * STEP]
    }

    pub(super) fn ends(&self, s: State) -> Ends {
        let c = self.middle_of(s);
        let v = self.halves[s.2 as usize];
        ([c[0] + v[0], c[1] + v[1]], [c[0] - v[0], c[1] - v[1]])
    }

    /// The moves from `s`, each with its cost: one step of the middle, eight ways, or one turn about it.
    pub(super) fn next(&self, s: State) -> impl Iterator<Item = (State, i64)> + use<> {
        const DIAG: i64 = STEP * 1_414_214 / 1_000_000;
        let steps = [
            (1, 0, STEP),
            (-1, 0, STEP),
            (0, 1, STEP),
            (0, -1, STEP),
            (1, 1, DIAG),
            (1, -1, DIAG),
            (-1, 1, DIAG),
            (-1, -1, DIAG),
        ];
        let turns = [1, TURNS - 1].map(|d| {
            let k = (s.2 + d) % TURNS;
            let (a, b) = (self.halves[s.2 as usize], self.halves[k as usize]);
            ((s.0, s.1, k), len([b[0] - a[0], b[1] - a[1]]))
        });
        steps
            .map(|(i, j, cost)| ((s.0 + i, s.1 + j, s.2), cost))
            .into_iter()
            .chain(turns)
    }
}

/// The states from a search's start to `s`, in order.
pub(super) fn turn_from(best: &BTreeMap<State, (i64, Option<State>)>, s: State) -> Vec<State> {
    let mut out = vec![s];
    while let Some(&(_, Some(p))) = best.get(&out[out.len() - 1]) {
        out.push(p);
    }
    out.reverse();
    out
}

/// A way for `load`, its carriers at `front` and `back`, to carry its front to within [`STEP`] of `to` (each on the
/// open ground's plan, µm), turning it as the fixed geometry needs: every pose from the lift to the end, as where the
/// carriers stand, the first where they stand now. Refused `carry-load-blocked` when no way exists within [`ROOM`]
/// of the straight way, `carry-unproven` when more than `budget` poses were tried.
pub fn turn_way(
    load: &Load,
    fixed: &Fixed,
    front: Xz,
    back: Xz,
    to: Xz,
    budget: usize,
) -> R<Vec<Ends>> {
    search(load, fixed, front, back, to, budget).0
}

/// [`turn_way`], and how many poses it tried.
pub fn search(
    load: &Load,
    fixed: &Fixed,
    front: Xz,
    back: Xz,
    to: Xz,
    budget: usize,
) -> (R<Vec<Ends>>, usize) {
    crate::commit::off_clock();
    let mut tried = 0usize;
    let r = search_counted(load, fixed, (front, back), (to, None), budget, &mut tried);
    (r, tried)
}

/// [`turn_way`] to a whole pose (#7793): the way ends with the front within [`STEP`] of `to`'s and the back within
/// [`STEP`] of its own, so the load is turned at its end as it is to be laid, and with the rest of the way there free:
/// a crew sent to a pose it cannot stand in walks up to what is in the way and is held there. None when both carriers
/// walk straight there, the load and their bodies clear of `fixed` all the way.
pub fn way_between(
    load: &Load,
    fixed: &Fixed,
    from: Ends,
    to: Ends,
    budget: usize,
) -> R<Option<Vec<Ends>>> {
    crate::commit::off_clock();
    let straight = |a: Ends| way(fixed, load, a, to, &[]).is_ok() && bodies_clear(fixed, a, to);
    if straight(from) {
        return Ok(None);
    }
    if !straight(to) {
        return refuse(
            "carry-load-blocked",
            "where it is to be laid, the load or a carrier meets fixed geometry".to_owned(),
        );
    }
    search_counted(load, fixed, from, (to.0, Some(to.1)), budget, &mut 0).map(Some)
}

/// `load` grown by [`MARGIN`] each way.
fn grown(load: &Load) -> Load {
    let h = load.half;
    Load {
        half: Vec3::new(h.x + MARGIN, h.y + MARGIN, h.z + MARGIN),
        ..*load
    }
}

/// Whether `fat`, held between carriers who stand at `e`, and their bodies are clear of `fixed`.
fn pose_fits(fat: &Load, fixed: &Fixed, e: Ends) -> bool {
    way(fixed, fat, e, e, &[]).is_ok() && bodies_clear(fixed, e, e)
}

/// Whether a crew that stands at `ends` can hold `load` there and be found a way with it: the first pose of the
/// search ([`way_between`]) is one of its poses (#7794).
pub fn stands_clear(load: &Load, fixed: &Fixed, ends: Ends) -> bool {
    pose_fits(&grown(load), fixed, ends)
}

fn search_counted(
    load: &Load,
    fixed: &Fixed,
    (front, back): Ends,
    (to, back_to): (Xz, Option<Xz>),
    budget: usize,
    tried: &mut usize,
) -> R<Vec<Ends>> {
    let fat = grown(load);
    let lattice = Lattice::new((front, back))?;
    let ends = |s: State| lattice.ends(s);
    let band = lattice.half + ROOM;
    let within = |s: State| {
        let c = lattice.middle_of(s);
        off_segment(c, back, front).min(off_segment(c, front, to)) <= band
    };
    let fits = |e: Ends| pose_fits(&fat, fixed, e);
    // How far the farther of the ends asked for has to go.
    let left = |e: Ends| {
        let off = |p: Xz, t: Xz| len([p[0] - t[0], p[1] - t[1]]);
        off(e.0, to).max(back_to.map_or(0, |t| off(e.1, t)))
    };
    let goal = |e: Ends| {
        let free = |b: Xz| {
            way(fixed, load, e, (to, b), &[]).is_ok() && bodies_clear(fixed, e, (to, b))
        };
        left(e) <= STEP && back_to.is_none_or(free)
    };
    let guess = |e: Ends| GREED * left(e);

    let start: State = (0, 0, 0);
    let first = (front, back);
    // #7794: a crew under way may stand nearer to something than the search keeps it: it was held up there. It takes its
    // first step as it is, the load and the bodies at their own size, to a pose that fits.
    let close = !fits(first);
    let steps_out = |a: Ends, b: Ends| {
        way(fixed, load, a, b, &[]).is_ok() && bodies_clear_by(BODY_ALONE, fixed, a, b)
    };
    if close && (back_to.is_none() || !steps_out(first, first)) {
        return refuse(
            "carry-load-blocked",
            "where it is lifted, the load or a carrier meets fixed geometry".to_owned(),
        );
    }
    let mut best: BTreeMap<State, (i64, Option<State>)> = BTreeMap::from([(start, (0, None))]);
    let mut fit: BTreeMap<State, bool> = BTreeMap::from([(start, true)]);
    let mut open = BinaryHeap::from([Reverse((guess(ends(start)), 0i64, start))]);
    while let Some(Reverse((_, g, s))) = open.pop() {
        if best.get(&s).is_some_and(|b| b.0 < g) {
            continue;
        }
        let here = ends(s);
        if goal(here) {
            let way_back = turn_from(&best, s);
            let mut out = vec![first];
            // A run of the same step is one straight walk for both carriers: only its ends are kept.
            for w in way_back.windows(3) {
                let d1 = (w[1].0 - w[0].0, w[1].1 - w[0].1, w[1].2 - w[0].2);
                let d2 = (w[2].0 - w[1].0, w[2].1 - w[1].1, w[2].2 - w[1].2);
                if d1 != d2 || d1.2 != 0 {
                    out.push(ends(w[1]));
                }
            }
            if way_back.len() > 1 {
                out.push(here);
            }
            return Ok(out);
        }
        *tried += 1;
        if *tried > budget {
            return refuse(
                "carry-unproven",
                format!("{budget} poses tried and no way found yet"),
            );
        }
        for (n, cost) in lattice.next(s) {
            let ng = g + cost;
            if best.get(&n).is_some_and(|b| b.0 <= ng) || !within(n) {
                continue;
            }
            let there = ends(n);
            let ok = *fit.entry(n).or_insert_with(|| fits(there));
            let free = || {
                if close && s == start {
                    return steps_out(here, there);
                }
                way(fixed, &fat, here, there, &[]).is_ok() && bodies_clear(fixed, here, there)
            };
            if !ok || !free() {
                continue;
            }
            best.insert(n, (ng, Some(s)));
            open.push(Reverse((ng + guess(there), ng, n)));
        }
    }
    refuse(
        "carry-load-blocked",
        format!(
            "no way turns it to ({}, {}) mm within {} mm of the straight way ({} poses tried)",
            to[0] / 1000,
            to[1] / 1000,
            band / 1000,
            *tried
        ),
    )
}
