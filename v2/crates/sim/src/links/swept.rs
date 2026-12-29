//! The room a body needs along a crossing (#8412): whether a body whose feet follow a line from one walking surface
//! to another meets a solid on the way. A crossing's two ends standing clear says nothing of what lies between them:
//! a wall across the middle of the line, a post beside it or a soffit over it stops a whole body though both ends
//! are open floor.
//!
//! - **The body.** A disc of `reach` µm round its centre on the ground plane, from [`BODY_LOW`] to [`BODY_HIGH`]
//!   above its feet, whatever its class: the span a box blocks a body on a floor by (`ground`'s cut), taken here above
//!   the line's own height at each point, so a tread or the far floor's edge under the feet is no obstacle and a
//!   soffit the head would meet part-way up is one.
//! - **The line and the solids** are in one frame, µm: the crossing's line as the mover follows it, and the boxes of
//!   whatever stands near it ([`Solid`]: a quadrilateral outline, from `y0` to `y1`).
//! - **Exact, both ways.** Each stretch of the line is cut to the part where the body's span meets the box's, and
//!   that part's distance to the outline is compared with `reach` in whole numbers; nothing is sampled, so a thin
//!   board is not stepped over between samples, and the line reversed meets the same solids.
//!
//! - **A crossing is held against the body itself** ([`no_room`]), its class's radius without the clearance the floors
//!   are cut with (`ground::clearance`): a line that is fixed asks no room to stand or turn beside it (#9127). What
//!   carries the crossing is told with that clearance too, so a crossing the wider disc has room on, the body has.
//! - **What carries the crossing is no obstacle on it.** A flight's own body is a box as coarse as any other (a whole
//!   flight is one box from the floor to the ceiling, its treads inside it), and a body on the flight's line is inside
//!   that box all the way up. No entry says which box that is, so it is told by its geometry alone, whatever it is
//!   and whoever owns it ([`carries`]): wherever the body meets it, the body is on its way over its top, and it is
//!   never under it. Each pass of the line over the solid's outline on which the body meets it brings the feet to
//!   no lower than a step below the solid's top, where a box on a floor stops blocking a body; or climbs more of
//!   it than it leaves undone and reaches that height within the body's reach beyond it; or is the lower run of a
//!   climb that goes on, after a level stretch off the solid, on a pass
//!   that does. Beside the solid the body meets it only within its own width of such a pass. And nowhere over its
//!   outline is any of the body's span below its underside. [`in_the_way`] leaves such a solid out. A table, a
//!   partition and a soffit are never that: the line leaves them with their tops still standing over the feet, or
//!   passes under.
//!   Nor is a floor with no opening for its flight, or a shelf across a ladder: the line comes out on its top, but
//!   through it from below. Nor a wall crossed on the level with a ladder just beyond it, a table at a flight's
//!   foot, the first block of the next flight up that the feet barely rise over, or a wall whose face the body
//!   walks in before climbing onto it (#8893). The limits of telling by geometry: a box the line climbs by more
//!   than it leaves undone, and out-climbs within the body's reach of leaving it, is taken for a coarse box under
//!   the climb, whatever it is (at the foot of a 35° flight a block 600 mm deep up to about 830 mm high); a pass
//!   that climbs more than a step and ends level with the start of a carried pass over the same solid is taken
//!   for the lower run of that climb, though nothing says the two runs lie side by side; and beside a carried
//!   pass the body may meet the solid for its own width along the line.
//!
//! Not here: which solids are near a crossing (`Building::read_checked` gives the owning building's and what stands
//! in it, and what stands about it on the open ground and on other things, #8498).

use crate::ground::scene::Solid;
use crate::ground::{BODY_HIGH, BODY_LOW, MARGIN};
use replica::pose::Vec3;

/// How much the feet may rise or fall, µm, between two passes over one solid for the line to count as level
/// between them: a landing's own unevenness, and the rise of a line round a corner a few millimetres outside the
/// solid's edge (facts are whole millimetres, so a line that turns at the end of a flight's own box can turn just
/// outside it).
const LEVEL: i64 = 10_000;

/// A solid met on a crossing: its place in the solids given, and the first stretch of the line that meets it (0 is
/// from the line's first point to its second).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Met {
    pub stretch: usize,
    pub solid: usize,
}

/// The solids a body of `reach` µm meets as its feet follow `line`, each once at the first stretch that meets it, in
/// the line's order. A line of one point is the body standing there.
pub fn met(line: &[Vec3], solids: &[Solid], reach: i64) -> Vec<Met> {
    let mut out = Vec::new();
    for (k, s) in solids.iter().enumerate() {
        let first = match line {
            [] => None,
            [p] => stretch_meets(*p, *p, s, reach).then_some(0),
            _ => line
                .windows(2)
                .position(|w| stretch_meets(w[0], w[1], s, reach)),
        };
        if let Some(stretch) = first {
            out.push(Met { stretch, solid: k });
        }
    }
    out.sort();
    out
}

/// Whether a body of `reach` µm following `line` meets none of `solids`.
pub fn clear(line: &[Vec3], solids: &[Solid], reach: i64) -> bool {
    met(line, solids, reach).is_empty()
}

/// The solids in a body's way on `line`: those it meets ([`met`]) that do not carry the line ([`carries`]).
pub fn in_the_way(line: &[Vec3], solids: &[Solid], reach: i64) -> Vec<Met> {
    let mut out = met(line, solids, reach);
    out.retain(|m| !carries(line, &solids[m.solid], reach));
    out
}

/// How far a body of `radius` mm following a crossing's `line` gets into what is in its way among `solids`, µm
/// ([`depth`]); none where it has room.
///
/// In its way is what the body itself meets and what carries the line neither for it nor for it with its clearance:
/// [`carries`] forgives a wider body some boxes it does not forgive a narrower one (a coarse box the feet get over
/// within the body's reach of leaving it), so by one of the two alone a crossing with room for the wider disc could be
/// refused the body in it. That clearance is the whole [`MARGIN`] for every body, also for one that goes nearer to a wall
/// (#11952): it asks how far the feet get over a coarse box, not how near a wall may be. With the smaller one, a ladder up
/// a frame that a medium body had climbed was shut to it.
pub fn no_room(line: &[Vec3], solids: &[Solid], radius: i64) -> Option<i64> {
    let (body, clear) = (radius * 1000, (radius + MARGIN) * 1000);
    let mut way = in_the_way(line, solids, body);
    way.retain(|m| !carries(line, &solids[m.solid], clear));
    let of = way.iter().map(|m| depth(line, &solids[m.solid], body));
    of.max()
}

/// How far apart the points of a line are that [`depth`] looks at, µm.
const DEPTH_STEP: i64 = 10_000;

/// How far a body of `reach` µm gets into `s` at the worst as its feet follow `line`, µm: at a point, the least it
/// would have to move, aside, up or down, to be clear of it. Looked at every [`DEPTH_STEP`] along the line and at its
/// corners: it says which of two crossings is the worse one, never whether a body has room ([`in_the_way`] does).
pub fn depth(line: &[Vec3], s: &Solid, reach: i64) -> i64 {
    let one = [line.first().copied().unwrap_or(Vec3::ZERO); 2];
    let stretches: Vec<[Vec3; 2]> = match line {
        [] => return 0,
        [_] => vec![one],
        _ => line.windows(2).map(|w| [w[0], w[1]]).collect(),
    };
    let mut worst = 0;
    for [a, b] in stretches {
        let (dx, dy, dz) = (b.x - a.x, b.y - a.y, b.z - a.z);
        let sq = |v: i64| i128::from(v) * i128::from(v);
        let long = ((sq(dx) + sq(dy) + sq(dz)) as u128).isqrt() as i64;
        let n = long / DEPTH_STEP + 1;
        for k in 0..=n {
            let p = Vec3::new(a.x + dx * k / n, a.y + dy * k / n, a.z + dz * k / n);
            worst = worst.max(depth_at(p, s, reach));
        }
    }
    worst
}

/// [`depth`] of a body with its feet at `p`.
fn depth_at(p: Vec3, s: &Solid, reach: i64) -> i64 {
    // Up until the solid's top is what the feet step over; down until its underside is over the head.
    let up = s.y1 - p.y - BODY_LOW * 1000;
    let down = p.y + BODY_HIGH * 1000 - s.y0;
    if up <= 0 || down <= 0 {
        return 0;
    }
    let ring = s.ring.map(|c| [i128::from(c[0]), i128::from(c[1])]);
    let at: P = [i128::from(p.x), i128::from(p.z)];
    let edge = (0..4)
        .map(|k| off_edge(at, ring[k], ring[(k + 1) % 4]))
        .min();
    let edge = (edge.unwrap_or(0) as u128).isqrt() as i64;
    let aside = if inside(&ring, at) {
        reach + edge
    } else {
        reach - edge
    };
    aside.min(up).min(down).max(0)
}

/// The squared distance from `p` to the segment `a`–`b`, rounded down.
fn off_edge(p: P, a: P, b: P) -> i128 {
    let (ex, ez) = (b[0] - a[0], b[1] - a[1]);
    let (px, pz) = (p[0] - a[0], p[1] - a[1]);
    let l2 = ex * ex + ez * ez;
    let dot = px * ex + pz * ez;
    if l2 == 0 || dot <= 0 {
        return px * px + pz * pz;
    }
    if dot >= l2 {
        let (qx, qz) = (p[0] - b[0], p[1] - b[1]);
        return qx * qx + qz * qz;
    }
    let c = px * ez - pz * ex;
    c * c / l2
}

/// Whether `s` carries `line` for a body of `reach` µm: wherever the body meets it, the body is on its way over
/// its top, and it is never under it.
///
/// - A **pass** is one unbroken part of the line over the solid's outline. A pass is **carried** when:
///   - on it the feet come no lower than a step ([`BODY_LOW`]) below the solid's top, where a box on a floor stops
///     blocking a body: the body walks onto the top, or out over it; or
///   - on it the feet rise by more than the top still stands over them at their highest, and no further than the
///     body's reach along the line from it (on the plan) the feet stand no lower than a step below the top: a
///     coarse box under a climb whose last rise lies just beyond it. A pass on which the line climbs less than it
///     leaves undone (a wall crossed on the level, a table at a flight's foot, a block the feet barely rise over)
///     is not carried, however soon the line climbs past its top afterwards: a ladder just beyond a wall rises
///     with no length on the plan; or
///   - it is the lower run of a climb that goes on: on it the feet rise by more than a step, it ends at its
///     highest, the line is level ([`LEVEL`]) from there to the next pass over the solid (before or after it on
///     the line), which starts at its lowest, and that pass is carried. Two runs over one box with the landing
///     between them outside it, or a corner just outside the box's edge. A line that climbs between two passes
///     is not carried on the lower by the higher (a wall gone through and then passed over), and a pass on the
///     level is no run of a climb (a box or a platform walked through, then climbed from its foot).
/// - Every pass on which the body's span meets the solid's is carried.
/// - Everywhere else the body meets the solid, it is beside it and arriving at a carried pass or leaving one: no
///   further along the line (on the plan) than the body's width, twice its reach, from that pass. A line that
///   keeps the body in a wall's face for longer than that is not carried by the wall, though it climbs onto it
///   in the end. A ladder beside a deck is: it rises on one spot of the plan.
/// - Nowhere the line passes over the outline do the feet stand more than a step below the solid's underside: there
///   part of the body's span would be under it, and what is over a body does not carry it.
///
/// Such a solid is what the body climbs (a flight's own body, the floor it lands on); one the line passes beside,
/// under, up through from below, or through and away from while its top still stands higher is not.
///
/// The distance along the line is its length on the plan, each stretch's rounded up to a whole µm and each part's
/// ends rounded inwards; a height on a pass is rounded against the pass. So rounding only ever refuses. The same
/// both ways.
///
/// Cost: one walk over the line's stretches, then [`stretch_meets`] once more for each part of a stretch that lies
/// further than the body's width from every carried pass.
pub fn carries(line: &[Vec3], s: &Solid, reach: i64) -> bool {
    let ring = s.ring.map(|c| [i128::from(c[0]), i128::from(c[1])]);
    // Which way round the outline runs; one of no area carries nothing.
    let turn: i128 = (0..4)
        .map(|k| {
            let (c, e) = (ring[k], ring[(k + 1) % 4]);
            c[0] * e[1] - c[1] * e[0]
        })
        .sum::<i128>()
        .signum();
    if turn == 0 {
        return false;
    }
    let top = i128::from(s.y1);
    let least = top - i128::from(BODY_LOW) * 1000;
    // The feet's height below which part of the body's span is under the solid's underside.
    let under = i128::from(s.y0) - i128::from(BODY_LOW) * 1000;
    // The part of a stretch over the outline, as fractions of it: from `t0` to `t1`, each (above, below).
    let over = |p: P, q: P| -> Option<[(i128, i128); 2]> {
        let (mut t0, mut t1): ((i128, i128), (i128, i128)) = ((0, 1), (1, 1));
        for k in 0..4 {
            let (c, e) = (ring[k], ring[(k + 1) % 4]);
            let (f0, f1) = (turn * cross(c, e, p), turn * cross(c, e, q));
            if f0 < 0 && f1 < 0 {
                return None;
            }
            if f0 < 0 {
                let t = (-f0, f1 - f0);
                if t.0 * t0.1 > t0.0 * t.1 {
                    t0 = t;
                }
            } else if f1 < 0 {
                let t = (f0, f0 - f1);
                if t.0 * t1.1 < t1.0 * t.1 {
                    t1 = t;
                }
            }
        }
        (t0.0 * t1.1 <= t1.0 * t0.1).then_some([t0, t1])
    };
    // The part of a stretch where the feet stand at `least` or higher, as fractions of it.
    let high = |ay: i128, by: i128| -> Option<[(i128, i128); 2]> {
        match (ay >= least, by >= least) {
            (true, true) => Some([(0, 1), (1, 1)]),
            (false, false) => None,
            (false, true) => Some([(least - ay, by - ay), (1, 1)]),
            (true, false) => Some([(0, 1), (ay - least, ay - by)]),
        }
    };
    // Each part as a span of the distance walked along the line, µm, its ends rounded inwards.
    let mut highs: Vec<[i128; 2]> = Vec::new();
    let mut passes: Vec<Pass> = Vec::new();
    // The pass that reaches the end of the stretch before, to go on with.
    let mut open: Option<usize> = None;
    // The feet's lowest and highest since the last pass ended, each rounded outwards.
    let mut gap: Option<[i128; 2]> = None;
    // The feet's height below which the body's span is wholly under the solid.
    let clear_under = i128::from(s.y0) - i128::from(BODY_HIGH) * 1000;
    let mut walked: i128 = 0;
    let ends = |from: i128, len: i128, [t0, t1]: [(i128, i128); 2]| -> [i128; 2] {
        let lo = from + (t0.0 * len + t0.1 - 1).div_euclid(t0.1);
        let hi = from + (t1.0 * len).div_euclid(t1.1);
        [lo, hi]
    };
    let one = [line.first().copied().unwrap_or(Vec3::ZERO); 2];
    let stretches: Vec<[Vec3; 2]> = match line {
        [] => return false,
        [_] => vec![one],
        _ => line.windows(2).map(|w| [w[0], w[1]]).collect(),
    };
    // Each stretch's start as the distance walked, and its length on the plan.
    let mut marks: Vec<[i128; 2]> = Vec::with_capacity(stretches.len());
    for &[a, b] in &stretches {
        let p: P = [i128::from(a.x), i128::from(a.z)];
        let q: P = [i128::from(b.x), i128::from(b.z)];
        let l2 = ((q[0] - p[0]).pow(2) + (q[1] - p[1]).pow(2)) as u128;
        let len = l2.isqrt() as i128;
        let len = len + i128::from((len * len) as u128 != l2);
        marks.push([walked, len]);
        let part = over(p, q);
        // Under it anywhere, it carries nothing: the feet rise evenly, so they are lowest at an end of the part.
        let (ay, by) = (i128::from(a.y), i128::from(b.y));
        let below = |&(n, d): &(i128, i128)| ay * d + (by - ay) * n < under * d;
        if part.is_some_and(|ends| ends.iter().any(below)) {
            return false;
        }
        let before = open.take();
        if let Some(t) = part {
            // The feet at each end of the part, as (above, below), below positive; and rounded down and up.
            let feet = |&(n, d): &(i128, i128)| (ay * d + (by - ay) * n, d);
            let down = |f: (i128, i128)| f.0.div_euclid(f.1);
            let up = |f: (i128, i128)| -(-f.0).div_euclid(f.1);
            let (f0, f1) = (feet(&t[0]), feet(&t[1]));
            // Against the heights between which the body's span meets the solid's.
            let meets = (f0.0 < least * f0.1 || f1.0 < least * f1.1)
                && (f0.0 > clear_under * f0.1 || f1.0 > clear_under * f1.1);
            // On the pass: the lowest rounded up and the highest rounded down, so its rise is never overstated.
            let (low, high) = (up(f0).min(up(f1)), down(f0).max(down(f1)));
            let [lo, hi] = ends(walked, len, t);
            let k = match before {
                // The pass that ended the stretch before goes on from this one's start.
                Some(k) => {
                    let pass = &mut passes[k];
                    pass.span[1] = hi;
                    pass.meets |= meets;
                    pass.low = pass.low.min(low);
                    pass.high = pass.high.max(high);
                    k
                }
                None => {
                    let level = gap.is_some_and(|g| {
                        g[1].max(up(f0)) - g[0].min(down(f0)) <= i128::from(LEVEL)
                    });
                    passes.push(Pass {
                        span: [lo, hi],
                        meets,
                        low,
                        high,
                        level,
                        first: [down(f0), up(f0)],
                        last: [0, 0],
                    });
                    passes.len() - 1
                }
            };
            passes[k].last = [down(f1), up(f1)];
            gap = Some([down(f1).min(by), up(f1).max(by)]);
            if t[1].0 == t[1].1 {
                open = Some(k);
            }
        } else if let Some(g) = gap.as_mut() {
            *g = [g[0].min(by), g[1].max(by)];
        }
        if let Some(t) = high(ay, by) {
            let [lo, hi] = ends(walked, len, t);
            if lo <= hi {
                highs.push([lo, hi]);
            }
        }
        walked += len;
    }
    let r = i128::from(reach);
    let mut carried: Vec<bool> = passes
        .iter()
        .map(|pass| {
            let o = pass.span;
            o[0] <= o[1]
                && (pass.high >= least
                    || (pass.high - pass.low > top - pass.high
                        && highs.iter().any(|h| h[0] - o[1] < r && o[0] - h[1] < r)))
        })
        .collect();
    // The lower run of a climb that goes on, level between, on a carried pass: up the line and down it, until
    // nothing changes (a climb of several runs).
    let (step, level) = (i128::from(BODY_LOW) * 1000, i128::from(LEVEL));
    // Whether `low`, ending at `end`, is the lower run and `up`, starting at `start`, goes on from it.
    let goes_on = |low: &Pass, end: [i128; 2], up: &Pass, start: [i128; 2]| {
        low.high - low.low > step && low.high - end[0] <= level && start[1] - up.low <= level
    };
    loop {
        let mut changed = false;
        for k in 1..passes.len() {
            let (a, b) = (&passes[k - 1], &passes[k]);
            if !b.level || carried[k - 1] == carried[k] {
                continue;
            }
            let lower_first = carried[k] && goes_on(a, a.last, b, b.first);
            let lower_second = carried[k - 1] && goes_on(b, b.first, a, a.last);
            if lower_first || lower_second {
                carried[k - 1] = true;
                carried[k] = true;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    if !carried.contains(&true)
        || passes
            .iter()
            .zip(&carried)
            .any(|(pass, c)| pass.meets && !*c)
    {
        return false;
    }
    // The parts of the line further along it than the body's width from every carried pass, as spans of the distance
    // walked (an end of `None` is the line's): the body meets the solid on none of them.
    let mut near_a_pass: Vec<[i128; 2]> = passes
        .iter()
        .zip(&carried)
        .filter(|(_, c)| **c)
        .map(|(pass, _)| [pass.span[0] - 2 * r, pass.span[1] + 2 * r])
        .collect();
    near_a_pass.sort();
    let mut far: Vec<[Option<i128>; 2]> = Vec::new();
    let mut reached: Option<i128> = None;
    for [lo, hi] in near_a_pass {
        match reached {
            None => far.push([None, Some(lo)]),
            Some(to) if lo > to => far.push([Some(to), Some(lo)]),
            Some(_) => {}
        }
        reached = Some(reached.map_or(hi, |to| to.max(hi)));
    }
    far.push([reached, None]);
    for (&[a, b], &[from, len]) in stretches.iter().zip(&marks) {
        for &[lo, hi] in &far {
            let u0 = lo.map_or(from, |lo| lo.max(from));
            let u1 = hi.map_or(from + len, |hi| hi.min(from + len));
            if u0 > u1 {
                continue;
            }
            // The stretch's point `u` µm along the line, to the nearest µm.
            let at = |u: i128| -> Vec3 {
                let n = u - from;
                let part = |v: i64, w: i64| {
                    let (v, w) = (i128::from(v), i128::from(w));
                    (v + ((w - v) * n * 2 + len).div_euclid(2 * len)) as i64
                };
                Vec3::new(part(a.x, b.x), part(a.y, b.y), part(a.z, b.z))
            };
            let whole = len == 0 || (u0 == from && u1 == from + len);
            let (c, e) = if whole { (a, b) } else { (at(u0), at(u1)) };
            if stretch_meets(c, e, s, reach) {
                return false;
            }
        }
    }
    true
}

/// One unbroken part of a line over a solid's outline ([`carries`]).
struct Pass {
    /// From where to where along the line, µm walked on the plan, the ends rounded inwards; emptied by the rounding,
    /// it is carried by nothing of its own.
    span: [i128; 2],
    /// Whether the body's span meets the solid's on it.
    meets: bool,
    /// The feet's lowest height on it, rounded up, and their highest, rounded down, µm.
    low: i128,
    high: i128,
    /// Whether the line is level ([`LEVEL`]) from the pass before to this one.
    level: bool,
    /// The feet where it starts and where it ends, µm, each rounded down and up.
    first: [i128; 2],
    last: [i128; 2],
}

type P = [i128; 2];

/// Whether the body meets `s` anywhere on the stretch from `a` to `b`.
fn stretch_meets(a: Vec3, b: Vec3, s: &Solid, reach: i64) -> bool {
    // The feet's heights at which the body's span meets the box's: strictly between these.
    let lo = i128::from(s.y0) - i128::from(BODY_HIGH) * 1000;
    let hi = i128::from(s.y1) - i128::from(BODY_LOW) * 1000;
    let (ay, by) = (i128::from(a.y), i128::from(b.y));
    // The stretch by its rise: the feet stand at `ay ± n` for `n` in 0..=d.
    let d = (by - ay).abs();
    let (n0, n1, d) = if d == 0 {
        if ay <= lo || ay >= hi {
            return false;
        }
        (0, 1, 1)
    } else {
        let (from, to) = if by > ay {
            (lo - ay, hi - ay)
        } else {
            (ay - hi, ay - lo)
        };
        if from >= to || from >= d || to <= 0 {
            return false;
        }
        (from.max(0), to.min(d), d)
    };
    let at = |n: i128| -> P {
        let part = |u: i64, v: i64| {
            let (u, v) = (i128::from(u), i128::from(v));
            u + ((v - u) * n * 2 + d).div_euclid(2 * d)
        };
        [part(a.x, b.x), part(a.z, b.z)]
    };
    let (p, q) = (at(n0), at(n1));
    let ring = s.ring.map(|c| [i128::from(c[0]), i128::from(c[1])]);
    let r = i128::from(reach);
    // Far off: the outline's bounds and the stretch's, apart by the reach or more on an axis.
    for axis in 0..2 {
        let (lo, hi) = (p[axis].min(q[axis]) - r, p[axis].max(q[axis]) + r);
        let (c0, c1) = ring.iter().fold((i128::MAX, i128::MIN), |m, c| {
            (m.0.min(c[axis]), m.1.max(c[axis]))
        });
        if c1 <= lo || c0 >= hi {
            return false;
        }
    }
    if inside(&ring, p) || inside(&ring, q) {
        return true;
    }
    (0..4).any(|k| {
        let (c, e) = (ring[k], ring[(k + 1) % 4]);
        crosses(p, q, c, e) || near(p, c, e, r) || near(q, c, e, r) || near(c, p, q, r)
    })
}

fn cross(o: P, a: P, b: P) -> i128 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// Whether `p` lies inside the outline, whichever way round it runs (its edge is [`near`]'s).
fn inside(ring: &[P; 4], p: P) -> bool {
    let mut sign = 0;
    for k in 0..4 {
        let c = cross(ring[k], ring[(k + 1) % 4], p).signum();
        if c != 0 {
            if sign != 0 && c != sign {
                return false;
            }
            sign = c;
        }
    }
    sign != 0
}

/// Whether the segments `p`–`q` and `a`–`b` cross, each passing through the other.
fn crosses(p: P, q: P, a: P, b: P) -> bool {
    cross(p, q, a).signum() * cross(p, q, b).signum() < 0
        && cross(a, b, p).signum() * cross(a, b, q).signum() < 0
}

/// Whether `p` is nearer than `r` to the segment `a`–`b`.
fn near(p: P, a: P, b: P, r: i128) -> bool {
    let (ex, ez) = (b[0] - a[0], b[1] - a[1]);
    let (px, pz) = (p[0] - a[0], p[1] - a[1]);
    let l2 = ex * ex + ez * ez;
    let dot = px * ex + pz * ez;
    if l2 == 0 || dot <= 0 {
        return px * px + pz * pz < r * r;
    }
    if dot >= l2 {
        let (qx, qz) = (p[0] - b[0], p[1] - b[1]);
        return qx * qx + qz * qz < r * r;
    }
    let c = px * ez - pz * ex;
    c * c < r * r * l2
}

#[cfg(test)]
mod tests {
    use super::*;

    const MM: i64 = 1000;
    /// A standard body with its clearance, µm.
    const REACH: i64 = 340 * MM;

    /// A box from `x0` to `x1` and `z0` to `z1`, `y0` to `y1` high, mm.
    fn solid(x: [i64; 2], z: [i64; 2], y: [i64; 2]) -> Solid {
        Solid {
            ring: [
                [x[0] * MM, z[0] * MM],
                [x[1] * MM, z[0] * MM],
                [x[1] * MM, z[1] * MM],
                [x[0] * MM, z[1] * MM],
            ],
            y0: y[0] * MM,
            y1: y[1] * MM,
            loose: false,
            lying: false,
        }
    }

    /// Two small surfaces 400 mm apart in height: a crossing 2 m long from the lower, at 0, up to the upper.
    fn ascent() -> Vec<Vec3> {
        vec![Vec3::new(0, 0, 0), Vec3::new(2000 * MM, 400 * MM, 0)]
    }

    fn back(line: &[Vec3]) -> Vec<Vec3> {
        line.iter().rev().copied().collect()
    }

    /// Met on the way up and on the way back alike.
    fn both(solids: &[Solid]) -> bool {
        let up = !clear(&ascent(), solids, REACH);
        let down = !clear(&back(&ascent()), solids, REACH);
        assert_eq!(up, down, "the way back meets what the way up meets");
        up
    }

    #[test]
    fn an_open_ascent_and_its_return_are_clear() {
        // A wall at the reach on each side, a ceiling the highest head only reaches, and a tread under the feet,
        // its top where the line passes over its middle: nothing met.
        let around = [
            solid([-500, 2500], [340, 400], [0, 3000]),
            solid([-500, 2500], [-400, -340], [0, 3000]),
            solid([-500, 2500], [-400, 400], [2200, 2300]),
            solid([900, 1100], [-400, 400], [0, 200]),
        ];
        assert!(!both(&around));
    }

    #[test]
    fn a_low_soffit_over_the_middle_is_met_though_both_ends_are_clear() {
        // 1900 mm over the lower surface, from 800 to 1200 mm along: at 1000 mm the feet are 200 up, the head 2000.
        let soffit = [solid([800, 1200], [-400, 400], [1900, 2000])];
        assert!(both(&soffit));
        let ends = [ascent()[0], ascent()[1]];
        assert!(clear(&ends[..1], &soffit, REACH) && clear(&ends[1..], &soffit, REACH));
        // The body is under it until its edge is 340 mm past the soffit's far end, 1540 mm along, its head at 2108:
        // a soffit there or higher is cleared all the way, one a little lower is met by the body's back.
        assert!(!both(&[solid([800, 1200], [-400, 400], [2108, 2200])]));
        assert!(both(&[solid([800, 1200], [-400, 400], [2100, 2200])]));
    }

    #[test]
    fn a_post_beside_the_middle_is_met_within_the_bodys_reach_only() {
        // A 100 mm post, its near face 300 mm from the line: inside a standard body with its clearance.
        assert!(both(&[solid([950, 1050], [300, 400], [0, 3000])]));
        // At the reach exactly, and beyond: clear.
        assert!(!both(&[solid([950, 1050], [340, 440], [0, 3000])]));
        // A smaller body passes the nearer post.
        let near_post = [solid([950, 1050], [300, 400], [0, 3000])];
        assert!(clear(&ascent(), &near_post, 260 * MM));
    }

    #[test]
    fn a_thing_across_the_middle_is_met_though_both_ends_are_clear() {
        // A table 750 mm high across the line from 900 to 1100 mm along; a board 2 mm thick the same.
        for across in [
            solid([900, 1100], [-600, 600], [0, 750]),
            solid([999, 1001], [-600, 600], [0, 2500]),
        ] {
            let one = [across];
            assert!(both(&one));
            assert!(clear(&ascent()[..1], &one, REACH) && clear(&ascent()[1..], &one, REACH));
        }
    }

    #[test]
    fn what_the_feet_step_over_is_not_met_and_what_stands_higher_is() {
        // A board across the line 1000 mm along. The body first reaches it with its centre 660 mm along, its feet 132
        // up: a top no more than 220 over those feet is stepped over all the way, a higher one is met.
        let low = |top| [solid([1000, 1002], [-600, 600], [0, top])];
        assert!(!both(&low(351)));
        assert!(both(&low(353)));
    }

    #[test]
    fn what_the_body_walks_out_over_the_top_of_carries_it_and_is_not_in_the_way() {
        // A flight's own body: one box under the whole rise, from the lower floor to the upper, as wide as the
        // flight. The body is inside it all the way up and comes out on its top.
        let flight = solid([0, 2000], [-475, 475], [0, 400]);
        // The floor the flight lands on: a slab beyond its top.
        let landing = solid([2000, 4000], [-1500, 1500], [250, 400]);
        // A table across the middle, a wall across it, and a soffit over it: passed below their tops, or under.
        let table = solid([900, 1100], [-600, 600], [0, 950]);
        let wall = solid([999, 1001], [-600, 600], [0, 2500]);
        let soffit = solid([800, 1200], [-400, 400], [1900, 2000]);
        let all = [flight, landing, table, wall, soffit];
        for line in [ascent(), back(&ascent())] {
            assert!(carries(&line, &all[0], REACH) && carries(&line, &all[1], REACH));
            assert!(!carries(&line, &all[2], REACH) && !carries(&line, &all[3], REACH));
            assert!(!carries(&line, &all[4], REACH));
            // The landing's top is never more than a step over the feet: not met. The flight's own body is.
            let meets: Vec<usize> = met(&line, &all, REACH).iter().map(|m| m.solid).collect();
            assert_eq!(
                meets,
                vec![0, 2, 3, 4],
                "the body is inside the flight's own box"
            );
            let way: Vec<usize> = in_the_way(&line, &all, REACH)
                .iter()
                .map(|m| m.solid)
                .collect();
            assert_eq!(
                way,
                vec![2, 3, 4],
                "only what does not carry it is in its way"
            );
        }
        // A box beside the line, its top at the line's height: the line never passes over it.
        assert!(!carries(
            &ascent(),
            &solid([0, 2000], [100, 475], [0, 400]),
            REACH
        ));
    }

    #[test]
    fn a_coarse_box_the_line_leaves_below_its_top_carries_it_only_within_the_bodys_reach() {
        // The line rises 1 in 5. A box under its first 1500 mm: the centre leaves it with the feet 300 up. Within
        // the body's reach along the line (340 mm, 68 mm of rise) the feet reach 368: a top less than 220 over that
        // carries the line, as a coarse flight box does whose line's last rise is on the landing beyond; a higher
        // one does not, and neither does the same box under a smaller body, whose reach ends sooner.
        let coarse = |to, top| solid([0, to], [-475, 475], [0, top]);
        for line in [ascent(), back(&ascent())] {
            assert!(carries(&line, &coarse(1500, 587), REACH));
            assert!(!carries(&line, &coarse(1500, 589), REACH));
            assert!(!carries(&line, &coarse(1500, 587), 260 * MM));
            assert!(in_the_way(&line, &[coarse(1500, 587)], REACH).is_empty());
            // So a crossing over it has room for the standard body, 280 mm in radius, though its own disc alone is not
            // carried: the clearance never costs the body a crossing. A box 2 mm higher is in its way.
            assert!(!carries(&line, &coarse(1500, 587), 280 * MM));
            assert_eq!(no_room(&line, &[coarse(1500, 587)], 280), None);
            assert!(no_room(&line, &[coarse(1500, 589)], 280).is_some());
            assert_eq!(in_the_way(&line, &[coarse(1500, 589)], REACH).len(), 1);
            // The same for a medium body, 390 mm, with the whole margin, though it may stand 3 mm from a wall (#11952): by
            // that alone the box would be in its way.
            let near = crate::ground::with_clearance(390) * MM;
            assert!(near < 400 * MM && !carries(&line, &coarse(1500, 599), near));
            assert_eq!(no_room(&line, &[coarse(1500, 599)], 390), None);
            // A box under the first 1000 mm only: the line climbs 200 of it. With its top a step over the feet
            // where the centre leaves, the body walks out over it. Higher, the line leaves more of it undone
            // than it climbed, and the box is in the way, though the feet come within a step of its top inside
            // the body's reach beyond it (up to 487).
            assert!(carries(&line, &coarse(1000, 419), REACH));
            assert!(!carries(&line, &coarse(1000, 421), REACH));
            assert!(!carries(&line, &coarse(1000, 487), REACH));
        }
    }

    #[test]
    fn what_the_line_passes_through_and_then_rises_beside_does_not_carry_it() {
        // A line that crosses the end of a long low wall, turns, and climbs along it 300 mm from its face: the body
        // stays within reach of the wall and its feet end over the wall's top, but further along the line than the
        // body's reach from where the centre left the wall. The wall is in the way.
        let wall = solid([-100, 0], [-3000, 100], [0, 800]);
        let line = [
            Vec3::new(-600 * MM, 0, 0),
            Vec3::new(300 * MM, 0, 0),
            Vec3::new(300 * MM, 1000 * MM, -2500 * MM),
        ];
        for line in [line.to_vec(), back(&line)] {
            assert!(!carries(&line, &wall, REACH));
            assert_eq!(
                in_the_way(&line, std::slice::from_ref(&wall), REACH).len(),
                1
            );
        }
        // A switchback: the lower run passes through a low wall, the upper run passes back beside it, 300 mm off,
        // with the feet over its top. Near on the plan, far along the line: in the way.
        let low = solid([900, 1100], [-600, 150], [0, 800]);
        let turn = [
            Vec3::new(0, 0, 0),
            Vec3::new(2000 * MM, 400 * MM, 0),
            Vec3::new(2000 * MM, 400 * MM, 450 * MM),
            Vec3::new(0, 800 * MM, 450 * MM),
        ];
        for line in [turn.to_vec(), back(&turn)] {
            assert!(!carries(&line, &low, REACH));
            assert_eq!(
                in_the_way(&line, std::slice::from_ref(&low), REACH).len(),
                1
            );
        }
    }

    #[test]
    fn what_the_body_passes_under_never_carries_it() {
        // A floor with no opening for its flight: a slab from 150 mm under the upper floor to its top, over the
        // flight from 100 mm along and over the landing. The line comes out on its top, but first passes under it
        // with the head through it: in the way. The same slab cut back to where the feet are a step under its
        // underside (they stand at 30 mm or higher from 150 mm along) is stepped up into and carries the line.
        let slab = |from| solid([from, 4000], [-1500, 1500], [250, 400]);
        for line in [ascent(), back(&ascent())] {
            assert!(!carries(&line, &slab(100), REACH));
            assert_eq!(in_the_way(&line, &[slab(100)], REACH).len(), 1);
            assert!(carries(&line, &slab(150), REACH));
            assert!(in_the_way(&line, &[slab(150)], REACH).is_empty());
        }
        // A line straight up through a shelf, onto a deck beside it: the shelf is passed under, the deck is not.
        let up = [
            Vec3::new(0, 0, 0),
            Vec3::new(0, 3000 * MM, 0),
            Vec3::new(600 * MM, 3000 * MM, 0),
        ];
        let shelf = solid([-300, 300], [-300, 300], [1000, 1200]);
        let deck = solid([200, 2000], [-1000, 1000], [2800, 3000]);
        for line in [up.to_vec(), back(&up)] {
            assert!(!carries(&line, &shelf, REACH));
            assert!(carries(&line, &deck, REACH));
            let way: Vec<usize> = in_the_way(&line, &[shelf.clone(), deck.clone()], REACH)
                .iter()
                .map(|m| m.solid)
                .collect();
            assert_eq!(way, vec![0]);
        }
    }

    #[test]
    fn one_pass_over_its_top_excuses_no_other_meeting_of_the_same_solid() {
        // A wall a metre high across the way: the line goes through it at floor level, climbs beside it, and comes
        // back over it with the feet 200 mm under its top. The second pass alone would be carried; the first is
        // through the wall, so the wall is in the way, read either way.
        let wall = solid([1000, 1100], [-400, 1400], [0, 1000]);
        let through_and_over = [
            Vec3::new(0, 0, 0),
            Vec3::new(2000 * MM, 0, 0),
            Vec3::new(2000 * MM, 800 * MM, 1000 * MM),
            Vec3::new(0, 800 * MM, 1000 * MM),
        ];
        for line in [through_and_over.to_vec(), back(&through_and_over)] {
            assert_eq!(met(&line, std::slice::from_ref(&wall), REACH).len(), 1);
            assert!(!carries(&line, &wall, REACH));
            assert_eq!(
                in_the_way(&line, std::slice::from_ref(&wall), REACH).len(),
                1
            );
        }
        // The pass over its top by itself (the line from beside the wall on) is carried.
        assert!(carries(&through_and_over[1..], &wall, REACH));
        // Past the wall's end within the body's reach, never over it, then away and back over its top: the first
        // meeting has no pass of its own, so the wall is in the way. Two metres clear of its end it is carried.
        let past_and_over = |z: i64| {
            [
                Vec3::new(0, 0, z * MM),
                Vec3::new(2000 * MM, 0, z * MM),
                Vec3::new(4000 * MM, 0, 5000 * MM),
                Vec3::new(4000 * MM, 800 * MM, 1000 * MM),
                Vec3::new(0, 800 * MM, 1000 * MM),
            ]
        };
        for line in [past_and_over(-600).to_vec(), back(&past_and_over(-600))] {
            assert!(!carries(&line, &wall, REACH));
        }
        for line in [past_and_over(-2400).to_vec(), back(&past_and_over(-2400))] {
            assert!(carries(&line, &wall, REACH));
            assert!(in_the_way(&line, std::slice::from_ref(&wall), REACH).is_empty());
        }
    }

    #[test]
    fn a_corner_just_outside_a_solid_does_not_part_the_climb_over_it() {
        // A flight in one box, 2700 mm high: the line climbs along it, turns at its end and leaves over its side. The
        // feet come within a step of the top 450 mm past the corner, further than the body's reach. Turning on the
        // box's end or a few millimetres outside it (its facts are whole millimetres) the line is level from the
        // pass before the corner to the one after it, which is carried, so both are. Turning 20 mm outside it, the
        // line climbs 45 mm between the two, and the first is through the box.
        let flight = solid([0, 3000], [-475, 475], [0, 2700]);
        let turns_at = |x: i64| {
            [
                Vec3::new(0, 0, 0),
                Vec3::new(x * MM, 2200 * MM, 0),
                Vec3::new((x - 400) * MM, 2800 * MM, 900 * MM),
            ]
        };
        for (x, carried) in [
            (2999, true),
            (3000, true),
            (3001, true),
            (3003, true),
            (3020, false),
        ] {
            for line in [turns_at(x).to_vec(), back(&turns_at(x))] {
                assert_eq!(carries(&line, &flight, REACH), carried, "turning at {x} mm");
            }
        }
        // A wall gone through at floor level, then passed back over from 100 mm beyond it: still in the way.
        let wall = solid([1000, 1100], [-400, 1400], [0, 1000]);
        let line = [
            Vec3::new(0, 0, 0),
            Vec3::new(1200 * MM, 0, 0),
            Vec3::new(1200 * MM, 800 * MM, 1000 * MM),
            Vec3::new(0, 800 * MM, 1000 * MM),
        ];
        for line in [line.to_vec(), back(&line)] {
            assert!(!carries(&line, &wall, REACH));
        }
        // A low wall gone through at floor level and passed back over 200 mm higher, a step under its top: the
        // line is not level between the two passes, so the second does not carry the first.
        let low = solid([1000, 1100], [-400, 1400], [0, 400]);
        let line = [
            Vec3::new(0, 0, 0),
            Vec3::new(2000 * MM, 0, 0),
            Vec3::new(2000 * MM, 200 * MM, 1000 * MM),
            Vec3::new(0, 200 * MM, 1000 * MM),
        ];
        for line in [line.to_vec(), back(&line)] {
            assert!(!carries(&line, &low, REACH));
            assert!(carries(&line[2..], &low, REACH) || carries(&line[..2], &low, REACH));
        }
    }

    /// A line by its points, mm.
    fn line_mm(points: &[[i64; 3]]) -> Vec<Vec3> {
        points
            .iter()
            .map(|p| Vec3::new(p[0] * MM, p[1] * MM, p[2] * MM))
            .collect()
    }

    /// Whether `s` is in the way of a standard body on `line`, asked both ways.
    fn blocks(line: &[Vec3], s: &Solid) -> bool {
        let one = std::slice::from_ref(s);
        let way = !in_the_way(line, one, REACH).is_empty();
        assert_eq!(
            way,
            !in_the_way(&back(line), one, REACH).is_empty(),
            "the same both ways"
        );
        way
    }

    #[test]
    fn a_wall_crossed_on_the_level_is_in_the_way_though_a_ladder_stands_just_beyond_it() {
        // #8893, case 1. The line goes through a wall at floor level and straight up a ladder 100 mm past it. The
        // ladder has no length on the plan, so the feet are over the wall's top "within the body's reach along
        // the line" of the pass through it; but on that pass the line climbs nothing of the wall. With the ladder
        // 400 mm past the wall it is the same wall.
        for top in [1000, 2500] {
            let wall = solid([1000, 1100], [-1000, 1000], [0, top]);
            for ladder in [1200, 1500] {
                let line = line_mm(&[[0, 0, 0], [ladder, 0, 0], [ladder, 3000, 0]]);
                assert!(blocks(&line, &wall), "ladder at {ladder}, wall {top} high");
            }
        }
        // The ladder alone, beside the wall and never through it, then onto the wall's top: nothing in the way.
        let wall = solid([1000, 1100], [-1000, 1000], [0, 1000]);
        let line = line_mm(&[[800, 0, 0], [800, 1000, 0], [1050, 1000, 0]]);
        assert!(!blocks(&line, &wall));
    }

    #[test]
    fn a_table_at_the_foot_of_a_flight_is_in_the_way() {
        // #8893, case 2. A table 660 mm high and 300 deep stands on the first 300 mm of a flight that rises 7 in
        // 10. The centre leaves it with the feet 210 up, and 329 mm further the feet are a step under its top:
        // inside the body's reach. But the line climbed 210 mm of the table and left 450 undone.
        let line = line_mm(&[[-1000, 0, 0], [0, 0, 0], [4000, 2800, 0]]);
        assert!(blocks(&line, &solid([0, 300], [-500, 500], [0, 660])));
        assert!(blocks(&line, &solid([0, 400], [-500, 500], [0, 660])));
        // The flight's own box under the whole climb, and a first step 420 mm high the body walks out over: neither.
        assert!(!blocks(&line, &solid([0, 4000], [-500, 500], [0, 2800])));
        assert!(!blocks(&line, &solid([0, 300], [-500, 500], [0, 420])));
    }

    #[test]
    fn a_wall_whose_face_the_body_walks_in_is_in_the_way_though_the_line_climbs_onto_it() {
        // #8893, case 3. The line runs 4 m along a wall's face, 100 mm from it, with a standard body 240 mm in the
        // wall; then straight up beside it and onto its top. The climb and the step onto the top by themselves are
        // a ladder beside a deck, and carried. The walk along the face is not part of arriving at that pass.
        let wall = solid([0, 5000], [-200, 0], [0, 1000]);
        let along = |from: i64| {
            line_mm(&[
                [from, 0, 100],
                [4000, 0, 100],
                [4000, 1000, 100],
                [4000, 1000, -100],
            ])
        };
        assert!(blocks(&along(0), &wall));
        assert!(!blocks(&along(0)[1..], &wall));
        // The body's own width, 680 mm, along the line from the pass over the top (it begins 100 mm from the
        // ladder): 500 mm along the face is within it, 600 mm is not.
        assert!(!blocks(&along(3500), &wall));
        assert!(blocks(&along(3400), &wall));
    }

    #[test]
    fn a_block_the_feet_barely_rise_over_is_in_the_way() {
        // #8893, case 4. The first block of the next flight up, 3000 to 3300 mm high, stands where a flight
        // arrives. The feet pass over it from 2895 to 3005 mm, its top through the shin, and 299 mm after the
        // centre leaves it they are a step under its top. The line climbs 110 mm over it and leaves 295 undone.
        // No word about the floor the line arrives on is used: the same block is in the way wherever it stands.
        let line = line_mm(&[[0, 2895, 0], [436, 3005, 0], [1936, 3383, 0]]);
        assert!(blocks(&line, &solid([0, 436], [-500, 500], [3000, 3300])));
        // A kerb the feet come within a step of the top of while over it is walked out over.
        assert!(!blocks(&line, &solid([0, 436], [-500, 500], [3000, 3220])));
    }

    #[test]
    fn two_runs_over_one_box_with_the_landing_outside_it_are_carried() {
        // #8893, case 5. A flight of two runs in one box, 2700 mm high: up to half its height, out onto a half
        // landing beyond its end, and back over it to its top. The first run leaves the box 1350 mm under its top
        // and never comes near it, but the line is level from that pass to the second, which walks out on the top.
        let flight = solid([0, 3000], [-1000, 1000], [0, 2700]);
        let runs = |out: i64, up: i64| {
            line_mm(&[
                [0, 0, -500],
                [3000, 1350 - up, -500],
                [out, 1350 - up, -500],
                [out, 1350 + up, 500],
                [3000, 1350 + up, 500],
                [0, 2700, 500],
            ])
        };
        assert!(!blocks(&runs(3400, 0), &flight));
        // A landing that rises 8 mm is level; one that rises 100 mm is a climb outside the box, and the first run
        // is through it.
        assert!(!blocks(&runs(3400, 4), &flight));
        assert!(blocks(&runs(3400, 50), &flight));
        // The landing's far side within the body's reach of the box's end, a metre along the line from either run:
        // the body is in the box's end there.
        assert!(!blocks(&runs(3341, 0), &flight));
        assert!(blocks(&runs(3339, 0), &flight));
    }

    #[test]
    fn a_pass_on_the_level_through_a_solid_is_in_the_way_though_the_line_then_climbs_it() {
        // Found by the read of #8893's first cure. A flight's box, 2700 mm high: the line goes straight through it
        // on the level, round its foot, and up it. It is level from the pass through the box to the pass up it,
        // but the first climbs nothing: it is not the lower run of that climb. The same near the foot, in the
        // middle and near the top end.
        let flight = solid([0, 3000], [-500, 500], [0, 2700]);
        for x in [300, 1500, 2500] {
            let line = line_mm(&[
                [x, 0, -1500],
                [x, 0, 1500],
                [-500, 0, 1500],
                [-500, 0, 0],
                [0, 0, 0],
                [3000, 2700, 0],
                [3500, 2700, 0],
            ]);
            assert!(blocks(&line, &flight), "through it at {x}");
            assert!(!blocks(&line[3..], &flight), "the climb alone");
        }
        // A platform 3 m square and 1 m high, crossed 1 m inside its edge on the level, then climbed by a ramp
        // inside its outline 1.5 m away.
        let platform = solid([0, 3000], [0, 3000], [0, 1000]);
        let line = line_mm(&[
            [-1000, 0, 1000],
            [4000, 0, 1000],
            [4000, 0, 2500],
            [3000, 0, 2500],
            [1000, 1000, 2500],
            [1000, 1000, 1500],
        ]);
        assert!(blocks(&line, &platform));
        assert!(!blocks(&line[2..], &platform), "the ramp alone");
        // Two runs over one box, the landing outside it (case 5), with a lower run that climbs `h` mm: a step or
        // less is not a run of the climb, more is.
        let two = solid([0, 3000], [-1000, 1000], [0, 2700]);
        let runs = |h: i64| {
            line_mm(&[
                [0, 0, -500],
                [3000, h, -500],
                [3400, h, -500],
                [3400, h, 500],
                [3000, h, 500],
                [0, 2700, 500],
            ])
        };
        assert!(blocks(&runs(200), &two));
        assert!(blocks(&runs(220), &two));
        assert!(!blocks(&runs(230), &two));
    }

    #[test]
    fn a_line_with_a_corner_names_the_stretch_that_meets() {
        let line = [
            Vec3::new(0, 0, 0),
            Vec3::new(1000 * MM, 0, 0),
            Vec3::new(1000 * MM, 400 * MM, 2000 * MM),
        ];
        let solids = [
            solid([5000, 5100], [0, 100], [0, 3000]),
            solid([700, 1300], [950, 1050], [0, 3000]),
        ];
        assert_eq!(
            met(&line, &solids, REACH),
            vec![Met {
                stretch: 1,
                solid: 1
            }]
        );
        assert_eq!(
            met(&back(&line), &solids, REACH),
            vec![Met {
                stretch: 0,
                solid: 1
            }]
        );
    }

    #[test]
    fn an_outline_turned_on_the_plan_is_met_by_its_edge() {
        // A square post turned 45°, its nearest corner 300 mm from the line; then the same 400 mm off.
        let post = |z: i64| Solid {
            ring: [
                [1000 * MM, z * MM],
                [1100 * MM, (z + 100) * MM],
                [1000 * MM, (z + 200) * MM],
                [900 * MM, (z + 100) * MM],
            ],
            y0: 0,
            y1: 3000 * MM,
            loose: false,
            lying: false,
        };
        assert!(both(&[post(300)]));
        assert!(!both(&[post(400)]));
    }

    #[test]
    fn how_far_a_body_gets_into_a_thing_is_the_least_it_would_move_to_be_clear() {
        // Beside the line, its face 338 mm away: 2 mm inside the reach.
        let post = solid([950, 1050], [338, 438], [0, 2500]);
        // Across it: from the middle the nearest way out is over its front, half its 200 mm and the reach.
        let wall = solid([900, 1100], [-600, 600], [0, 2500]);
        // Over it, 1900 mm up. The head comes higher into it the further up the line, and the body further out from
        // under it: 173 mm of either where the two are as much, 167 mm past its far side.
        let soffit = solid([800, 1200], [-600, 600], [1900, 2500]);
        for line in [ascent(), back(&ascent())] {
            assert_eq!(depth(&line, &post, REACH), 2 * MM);
            assert_eq!(depth(&line, &wall, REACH), 440 * MM);
            let under = depth(&line, &soffit, REACH);
            assert!((160 * MM..=174 * MM).contains(&under), "{under}");
            // Out of reach, over the head, and under the feet's step.
            for clear in [
                solid([950, 1050], [342, 442], [0, 2500]),
                solid([800, 1200], [-600, 600], [2300, 2500]),
                solid([800, 1200], [-600, 600], [0, 200]),
            ] {
                assert_eq!(depth(&line, &clear, REACH), 0);
            }
        }
        assert_eq!(depth(&[], &post, REACH), 0, "no line");
    }
}
