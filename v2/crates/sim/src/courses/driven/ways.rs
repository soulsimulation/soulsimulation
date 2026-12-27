//! Keeping to the roads (#4932): the way of a driven thing over ground with ways on it that say they are roads.
//!
//! - **Lanes.** A road wide enough for two of the thing has one on each side of its middle, each driven in its own
//!   direction; a narrower one, and one driven in one direction, has one, along its middle. Which side is kept to is the
//!   road's own fact.
//! - **The plan** ([`plan`]). Roads join where their lines cross or one ends on another's width. A metre off the roads
//!   counts as [`OFF`] on them: so it comes onto them where that helps, at a slant, and leaves them for the last stretch.
//!   Where they do not help there is no plan. A point on a road is come to in the lane, beside it as the road is driven there:
//!   nobody is stood in the middle of a road.
//! - **The lane driven** ([`Track`]) is that line with a bend at each corner: as wide as the thing's speed wants, and
//!   passing the corner by no more than [`INSIDE`], so it stays on the road.
//! - **The way** ([`Search`]). Over the ground to the road, and from it to the point, it is searched as anywhere
//!   ([`Seek`]). On the road each pose of the lane is judged as any other; past something that stands in it the thing goes
//!   aside, no farther and no longer than it has to, and back into its lane. Where there is no room beside it, it goes round
//!   as over open ground; where that does not come through either, or not soon ([`SPENDS`]), the whole way is searched as
//!   if there were no road. So a road never takes a way from anybody.
//! - **Room at the point** ([`Stand`]) is asked for a steer before any way is looked for ([`Search::asks_room`]); for a point
//!   on a road only once no way by the roads was found, since it is come to in the lane beside it.
//! - **Another place near the point** ([`Search::near`]), where the steer allows one and something stands or comes to stand
//!   at the point: the nearest with room ([`Stand`]), and for a point on a road the first one back along the lane. Where no
//!   way leads to it the next is tried, [`PLACES`] in all; with none to any, the nearest place it can come to is named.
//! - **No long way about.** One by the roads that takes more than [`OFF`] times as long as over the ground is not gone.
//!
//! Without a road on the ground it is [`Seek`] alone.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::*;
use crate::activity::places::yaw_of;

/// A metre off the roads counts as so many on them.
const OFF: i64 = 3;
/// How far down the road it comes onto it from beside it, in thousandths of how far that is: the cheapest for [`OFF`].
const SLANT: i64 = 354;
/// What going from one road into another counts, µm: of two ways as long it takes the one with fewer corners.
const CORNER: i64 = 10_000_000;
/// How much wider than the thing half a road is at least where each half is a lane, µm.
const SPARE: i64 = 600_000;
/// How far a bend passes a corner of the lane at most, µm, unless its turning circle takes more.
const INSIDE: i64 = 1_000_000;
/// How much of the lane is read at a time, and how much of it, read and free, is held back for going round what stands
/// farther on, µm.
const READS: i64 = 64_000_000;
const HOLDS: i64 = 20_000_000;
/// Over how much of its lane it goes aside of it, or back into it, µm: the first of these there is room for. And by how much
/// farther aside it tries each time, µm, to how much more than its own width at most.
const SHIFTS: [i64; 4] = [15_000_000, 12_000_000, 9_000_000, 6_000_000];
const ASIDE: i64 = 500_000;
const ASIDES: i64 = 4_000_000;
/// How many places near the point are tried where a steer lets the thing stand at another than that.
const PLACES: usize = 3;
/// How long the piece of the lane may be that something takes up, µm.
const ROUND: i64 = 80_000_000;
/// What the search by the roads may spend ([`Seek::spent`]), some 2 s for a car and 6 s for a wagon 8 m long: so there is time
/// left for the one as if there were none before the act that waits for it is over. And what the one beside it may.
const SPENDS: usize = 40_000;
const BESIDE: usize = 20_000;
/// How far down the lane it aims to come into it, µm.
const INTO: [i64; 8] = [
    8_000_000, 12_000_000, 16_000_000, 24_000_000, 32_000_000, 48_000_000, 64_000_000, 96_000_000,
];
/// How far off its lane it may come in a bend back into it, µm.
const PAST: i64 = 300_000;
/// How often it is tried to come into its lane over the ground, each time from the same place to a point twice as far down
/// it: turned about to one close by, it faces too far off the lane to bend into it.
const TRIES: usize = 4;
/// Turned by less than this it faces down its lane, millidegrees; and by how much more it may be turned as it comes into it:
/// so much the lane itself bends over a few metres.
const FACES: i64 = 2_000;
const RESTS: i64 = 10_000;

/// A way that is a road.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Road {
    /// Its middle line in the ground's frame, and its width, µm.
    pub line: Vec<Xz>,
    pub wide: i64,
    /// Whether it is driven in both directions, or only as its line runs; and whether on its left side.
    pub both: bool,
    pub left: bool,
}

fn apart(a: Xz, b: Xz) -> i64 {
    len([b[0] - a[0], b[1] - a[1]])
}

/// The direction from `a` to `b`, a million long.
fn unit(a: Xz, b: Xz) -> Xz {
    let l = i128::from(apart(a, b).max(1));
    [0, 1].map(|k| (i128::from(b[k] - a[k]) * 1_000_000 / l) as i64)
}

/// `by` µm from `at` in direction `way`.
fn on(at: Xz, way: Xz, by: i64) -> Xz {
    [0, 1].map(|k| at[k] + (i128::from(way[k]) * i128::from(by) / 1_000_000) as i64)
}

/// The sine and the cosine of the turn from one direction to another, in millionths.
fn sine(a: Xz, b: Xz) -> i64 {
    (a[0] * b[1] - a[1] * b[0]) / 1_000_000
}
fn cosine(a: Xz, b: Xz) -> i64 {
    (a[0] * b[0] + a[1] * b[1]) / 1_000_000
}

/// The yaw of a thing whose front is in direction `way`.
pub(super) fn facing([x, z]: Xz) -> Option<i64> {
    // Given by where its own +x is, a quarter turn from its front.
    yaw_of(z, -x).ok()
}

/// The line `aside` µm to the right of `line` as it runs (to the left, less than 0).
fn beside(line: &[Xz], aside: i64) -> Vec<Xz> {
    let mut out: Vec<Xz> = Vec::new();
    for (k, p) in line.iter().enumerate() {
        let from = k.checked_sub(1).map(|j| unit(line[j], *p));
        let to = line.get(k + 1).map(|q| unit(*p, *q));
        let (Some(a), Some(b)) = (from.or(to), to.or(from)) else {
            continue;
        };
        // The right of a direction (x, z), seen from above, is (-z, x); in a corner both sides' lines meet farther out.
        let wide = (1_000_000 + cosine(a, b)).max(200_000);
        let out_by = |k: usize| {
            let right = [-a[1] - b[1], a[0] + b[0]][k];
            (i128::from(right) * i128::from(aside) / i128::from(wide)) as i64
        };
        let q = [p[0] + out_by(0), p[1] + out_by(1)];
        // On the inside of a sharp corner a short piece would run back.
        if out.last().is_none_or(|l| cosine(unit(*l, q), a) > 0) {
            out.push(q);
        }
    }
    out
}

/// A side of a road as it is driven: its line in that direction, and how far along it each point is.
struct Lane {
    road: usize,
    at: Vec<Xz>,
    gone: Vec<i64>,
}

impl Lane {
    fn new(road: usize, at: Vec<Xz>) -> Option<Lane> {
        let mut gone = vec![0];
        for w in at.windows(2) {
            gone.push(gone[gone.len() - 1] + apart(w[0], w[1]));
        }
        (at.len() > 1).then_some(Lane { road, at, gone })
    }

    /// The point `by` µm along it, straight on past its ends, and the direction there.
    fn on(&self, by: i64) -> (Xz, Xz) {
        let k = self.gone.partition_point(|g| *g <= by);
        let k = k.clamp(1, self.at.len() - 1);
        let way = unit(self.at[k - 1], self.at[k]);
        (on(self.at[k - 1], way, by - self.gone[k - 1]), way)
    }

    /// Of each straight piece of it: how far along it is beside `p`, `slant` thousandths of how far off `p` is farther on.
    fn beside(&self, p: Xz, slant: i64) -> impl Iterator<Item = i64> + '_ {
        (1..self.at.len()).map(move |k| {
            let (a, way) = (self.at[k - 1], unit(self.at[k - 1], self.at[k]));
            let d = [p[0] - a[0], p[1] - a[1]].map(i128::from);
            let w = way.map(i128::from);
            let along = ((d[0] * w[0] + d[1] * w[1]) / 1_000_000) as i64;
            let off = ((d[1] * w[0] - d[0] * w[1]) / 1_000_000).abs() as i64;
            (self.gone[k - 1] + along + off * slant / 1_000).clamp(self.gone[k - 1], self.gone[k])
        })
    }

    /// How far along it is nearest to `p`.
    fn nearest(&self, p: Xz) -> i64 {
        let all = self.beside(p, 0);
        all.min_by_key(|by| (apart(self.on(*by).0, p), *by))
            .unwrap_or(0)
    }
}

/// The lanes of `roads` for a thing so wide, µm: none of a road narrower than it.
fn lanes(roads: &[Road], wide: i64) -> Vec<Lane> {
    let mut out = Vec::new();
    for (n, r) in roads.iter().enumerate().filter(|(_, r)| r.wide >= wide) {
        let mut line = r.line.clone();
        line.dedup_by(|a, b| apart(*a, *b) < 10_000);
        let half = r.wide / 2;
        let aside = match r.both && half >= wide + SPARE {
            true if r.left => -half / 2,
            true => half / 2,
            false => 0,
        };
        out.extend(Lane::new(n, beside(&line, aside)));
        if r.both {
            line.reverse();
            out.extend(Lane::new(n, beside(&line, aside)));
        }
    }
    out
}

/// Where the lines from `a` to `b` and from `c` to `d` cross.
fn crossing([a, b]: [Xz; 2], [c, d]: [Xz; 2]) -> Option<Xz> {
    let by = |p: Xz, q: Xz, r: Xz, s: Xz| {
        let ([x, z], [u, w]) = ([q[0] - p[0], q[1] - p[1]], [s[0] - r[0], s[1] - r[1]]);
        i128::from(x) * i128::from(w) - i128::from(z) * i128::from(u)
    };
    let all = by(a, b, c, d);
    let (t, u) = (by(a, c, c, d), by(a, c, a, b));
    let within = |n: i128| n * all.signum() >= 0 && n * all.signum() <= all.abs();
    let at = |k: usize| a[k] + (i128::from(b[k] - a[k]) * (t * 1_000_000 / all) / 1_000_000) as i64;
    (all != 0 && within(t) && within(u)).then(|| [at(0), at(1)])
}

/// Where two roads meet: where their lines cross, or one ends on the other's width.
fn joints(roads: &[Road]) -> Vec<(usize, usize, Xz)> {
    let bounds = |r: &Road| {
        let end = |k: usize| {
            let on = r.line.iter().map(move |p| p[k]);
            (on.clone().min().unwrap_or(0), on.max().unwrap_or(0))
        };
        [end(0), end(1)]
    };
    let all: Vec<_> = roads.iter().map(bounds).collect();
    let mut out = Vec::new();
    for (i, a) in roads.iter().enumerate() {
        for (j, b) in roads.iter().enumerate().skip(i + 1) {
            let near = (a.wide + b.wide) / 2;
            if (0..2).any(|k| all[i][k].0 > all[j][k].1 + near || all[j][k].0 > all[i][k].1 + near)
            {
                continue;
            }
            let mut at: Vec<Xz> = Vec::new();
            let mut take = |p: Xz| {
                if at.iter().all(|q| apart(*q, p) > near) {
                    at.push(p);
                }
            };
            // Of a long road only the pieces that come by the other: most of them do not.
            let by = |n: usize, p: Xz, q: Xz| {
                let on = |k: usize| (all[n][k].0 - near, all[n][k].1 + near);
                (0..2).all(|k| p[k].min(q[k]) <= on(k).1 && p[k].max(q[k]) >= on(k).0)
            };
            for v in a.line.windows(2).filter(|v| by(j, v[0], v[1])) {
                for w in b.line.windows(2).filter(|w| by(i, w[0], w[1])) {
                    crossing([v[0], v[1]], [w[0], w[1]]).map(&mut take);
                }
            }
            for (x, n, y) in [(a, j, b), (b, i, a)] {
                let ends = [x.line.first(), x.line.last()].into_iter().flatten();
                let ends: Vec<Xz> = ends.copied().filter(|p| by(n, *p, *p)).collect();
                if ends.is_empty() {
                    continue;
                }
                let Some(y) = Lane::new(0, y.line.clone()) else {
                    continue;
                };
                for end in ends {
                    let p = y.on(y.nearest(end)).0;
                    if apart(p, end) <= near {
                        take(p);
                    }
                }
            }
            out.extend(at.into_iter().map(|p| (i, j, p)));
        }
    }
    out
}

/// A stretch of a lane that is driven: from where along it to where.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Leg {
    lane: usize,
    from: i64,
    to: i64,
}

/// What a stop of the plan was come to from.
#[derive(Clone, Copy)]
enum By {
    /// Over the ground, onto its lane so far along.
    Ground(i64),
    /// Another stop: along its lane, or round a corner.
    Stop(usize),
}

/// Which lanes a thing that stands at `from` drives, one after the other, to come to `to`: `None` where going straight over
/// the ground counts no more.
fn legs(roads: &[Road], lanes: &[Lane], make: &Make, from: Pose, to: Xz) -> Option<Vec<Leg>> {
    // Each lane's corners in their order, twice: as it is come to along the lane, and as it is turned into there.
    let mut stops: Vec<(usize, i64, usize)> = Vec::new();
    let joints = joints(roads);
    for (n, &(a, b, at)) in joints.iter().enumerate() {
        for (k, l) in lanes.iter().enumerate() {
            if l.road == a || l.road == b {
                stops.push((k, l.nearest(at), n));
            }
        }
    }
    stops.sort_unstable();
    // The stops at each crossing.
    let mut meet = vec![Vec::new(); joints.len()];
    for (m, s) in stops.iter().enumerate() {
        meet[s.2].push(m);
    }
    let front = axes(from.yaw)[1].map(|v| v * 1_000_000 / ONE);
    let mut best = vec![(i64::MAX, By::Ground(0)); 2 * stops.len()];
    let mut open = BinaryHeap::new();
    // Where it may come onto each lane, and where leave it, and what that counts.
    let onto = lanes.iter().map(|l| {
        let all = l.beside(from.at, SLANT).map(|by| {
            let (p, way) = l.on(by);
            // Facing the other way it has to turn about first.
            let about = make.turn / 1_000 * (1_000_000 - cosine(front, way)) / 1_000;
            (by, OFF * (apart(from.at, p) + about))
        });
        all.collect()
    });
    let onto: Vec<Vec<(i64, i64)>> = onto.collect();
    let offs = lanes.iter().map(|l| {
        let all = l.beside(to, -SLANT);
        all.map(|off| (off, OFF * apart(l.on(off).0, to))).collect()
    });
    let offs: Vec<Vec<(i64, i64)>> = offs.collect();
    for (s, &(lane, by, _)) in stops.iter().enumerate() {
        let come = onto[lane].iter().filter(|o| o.0 <= by);
        if let Some((cost, at)) = come.map(|(at, c)| (c + by - at, *at)).min() {
            best[2 * s] = (cost, By::Ground(at));
            open.push(Reverse((cost, 2 * s)));
        }
    }
    let mut end: Option<(i64, Leg, By)> = None;
    let ends = |end: &mut Option<(i64, Leg, By)>, cost: i64, lane: usize, at: i64, by: By| {
        for (off, more) in offs[lane].iter().filter(|o| o.0 >= at) {
            let all = cost + (off - at) + more;
            if end.as_ref().is_none_or(|e| all < e.0) {
                let leg = Leg {
                    lane,
                    from: at,
                    to: *off,
                };
                *end = Some((all, leg, by));
            }
        }
    };
    for (k, all) in onto.iter().enumerate() {
        for &(at, cost) in all {
            ends(&mut end, cost, k, at, By::Ground(at));
        }
    }
    // What counts no less than straight on over the ground, or than what is found, is not gone after.
    let straight = OFF * apart(from.at, to);
    while let Some(Reverse((cost, n))) = open.pop() {
        if cost >= end.map_or(straight, |e| e.0.min(straight)) {
            break;
        }
        if cost > best[n].0 {
            continue;
        }
        let (lane, at, joint) = stops[n / 2];
        ends(&mut end, cost, lane, at, By::Stop(n));
        let mut take = |m: usize, cost: i64| {
            if cost < best[m].0 {
                best[m] = (cost, By::Stop(n));
                open.push(Reverse((cost, m)));
            }
        };
        if let Some(next) = stops.get(n / 2 + 1).filter(|s| s.0 == lane) {
            take(2 * (n / 2 + 1), cost + next.1 - at);
        }
        if n % 2 == 1 {
            continue;
        }
        let way = lanes[lane].on(at).1;
        for &m in &meet[joint] {
            let s = stops[m];
            let turn = cosine(way, lanes[s.0].on(s.1).1);
            // No sharper than by 135 degrees.
            if lanes[s.0].road != lanes[lane].road && turn > -707_000 {
                take(2 * m + 1, cost + if turn < 866_000 { CORNER } else { 0 });
            }
        }
    }
    let (cost, mut leg, mut by) = end?;
    if cost >= straight {
        return None;
    }
    let mut out = Vec::new();
    loop {
        match by {
            By::Ground(at) => {
                out.push(Leg { from: at, ..leg });
                break;
            }
            By::Stop(n) => {
                let (lane, at, _) = stops[n / 2];
                if lane != leg.lane {
                    out.push(leg);
                    leg = Leg {
                        lane,
                        from: at,
                        to: at,
                    };
                }
                leg.from = at;
                by = best[n].1;
            }
        }
    }
    out.reverse();
    Some(out)
}

/// The point of the road's middle beside `p`, if that is on the road.
fn middle_of(road: &Road, p: Xz) -> Option<Xz> {
    let line = Lane::new(0, road.line.clone())?;
    let middle = line.on(line.nearest(p)).0;
    (apart(middle, p) <= road.wide / 2).then_some(middle)
}

/// To which side a thing at `p` in its lane has the middle of its road: 1 its own +x, -1 the other. In the middle itself, that
/// on which the others drive.
fn inward(roads: &[Road], p: Pose) -> i64 {
    let on = roads
        .iter()
        .filter_map(|r| Some((middle_of(r, p.at)?, r.left)));
    let near = on.min_by_key(|(m, _)| apart(*m, p.at));
    let Some((middle, left)) = near else {
        return 1;
    };
    let d = [middle[0] - p.at[0], middle[1] - p.at[1]];
    let own = axes(p.yaw)[0];
    let by = (i128::from(own[0]) * i128::from(d[0]) + i128::from(own[1]) * i128::from(d[1])) >> 20;
    match by {
        ..=-100_000 => -1,
        100_000.. => 1,
        _ if left => -1,
        _ => 1,
    }
}

/// The line of the lanes a thing drives from `from` to `to`, corner by corner, and whether it stands at the end of it, `to`
/// being on that road; `None` where no road helps.
fn plan(roads: &[Road], make: &Make, from: Pose, to: Xz) -> Option<(Vec<Xz>, bool)> {
    let lanes = lanes(roads, 2 * make.half[0]);
    let mut legs = legs(roads, &lanes, make, from, to)?;
    let last = legs.last_mut()?;
    let l = &lanes[last.lane];
    let stands = middle_of(&roads[l.road], to).is_some();
    if stands {
        last.to = l.nearest(to).max(last.from);
    }
    let mut out: Vec<Xz> = Vec::new();
    let half = |l: &Leg| roads[lanes[l.lane].road].wide / 2;
    for (k, leg) in legs.iter().enumerate() {
        let l = &lanes[leg.lane];
        let next = legs.get(k + 1);
        // On the other road's own width it is in the corner, whatever its line does there.
        let first = k.checked_sub(1).map_or(0, |j| half(&legs[j]));
        let last = next.map_or(0, half);
        if k == 0 {
            out.push(l.on(leg.from).0);
        }
        let inner = l.gone.iter().zip(&l.at);
        let inner = inner.filter(|(g, _)| **g > leg.from + first && **g < leg.to - last);
        out.extend(inner.map(|(_, p)| *p));
        let Some(n) = next else {
            out.push(l.on(leg.to).0);
            break;
        };
        let (a, way) = l.on(leg.to - last);
        let (b, then) = lanes[n.lane].on(n.from + half(leg));
        let by = sine(way, then);
        // Its two lanes meet in the corner; two that run on in one line are joined by a slant.
        if by.abs() > 173_000 {
            let d = [b[0] - a[0], b[1] - a[1]];
            let far =
                i128::from(d[0]) * i128::from(then[1]) - i128::from(d[1]) * i128::from(then[0]);
            out.push(on(a, way, (far / i128::from(by)) as i64));
        } else {
            out.extend([a, b]);
        }
    }
    out.dedup_by(|a, b| apart(*a, *b) < SQUARE);
    let all: i64 = out.windows(2).map(|w| apart(w[0], w[1])).sum();
    (all > 3 * make.turn).then_some((out, stands))
}

/// The lane driven, its bends in it: its poses, and how far along it each is.
struct Track(Vec<(i64, Pose)>);

impl Track {
    /// The lane along `line`. Where that begins or ends too near a corner for the bend there, it begins at the corner, or
    /// goes past it straight to its end: the road is not left for the last few metres before one.
    fn along(seek: &Seek, mut line: Vec<Xz>) -> Option<Track> {
        loop {
            if let Some(track) = Track::new(seek, &line) {
                return Some(track);
            }
            let n = line.len().checked_sub(2).filter(|n| *n > 0)?;
            let (first, last) = (apart(line[0], line[1]), apart(line[n], line[n + 1]));
            if first.min(last) > 2 * seek.make.turn {
                return None;
            }
            line.remove(if first <= last { 0 } else { n });
        }
    }

    fn new(seek: &Seek, line: &[Xz]) -> Option<Track> {
        let ways: Vec<Xz> = line.windows(2).map(|w| unit(w[0], w[1])).collect();
        let far: Vec<i64> = line.windows(2).map(|w| apart(w[0], w[1])).collect();
        let mut pose = Pose {
            at: line[0],
            yaw: facing(*ways.first()?)?,
        };
        let turns = seek.make.turn;
        let mut out = vec![(0, pose)];
        let mut wide = turns;
        for k in 1..line.len() {
            // How far before the corner the bend begins, and its radius: so wide that it passes the corner by [`INSIDE`],
            // that its pace is full, or that it has room beside the corners next to it.
            let (before, next) = match ways.get(k) {
                None => (0, turns),
                Some(way) => {
                    let tan = sine(ways[k - 1], *way).abs() * 1_000_000
                        / (1_000_000 + cosine(ways[k - 1], *way)).max(1);
                    let past = (1_000_000_000_000 + sq(tan)).isqrt() as i64 - 1_000_000;
                    let most = i128::from(INSIDE) * 1_000_000 / i128::from(past.max(1));
                    let wide = most.min(i128::from(full(&seek.make))) as i64;
                    let end = |k: usize, whole: bool| if whole { far[k] } else { far[k] / 2 };
                    let room = end(k - 1, k == 1).min(end(k, k + 2 == line.len()));
                    let by = |wide: i64| (i128::from(wide) * i128::from(tan) / 1_000_000) as i64;
                    let before = by(wide).min(room).max(by(turns));
                    let wide = i128::from(before) * 1_000_000 / i128::from(tan.max(1));
                    let wide = if tan < 1_000 {
                        full(&seek.make)
                    } else {
                        wide as i64
                    };
                    (before, wide.max(turns))
                }
            };
            let on = seek.toward(pose, on(line[k], ways[k - 1], -before), wide)?;
            // Not round about to a point too near for its bend.
            if turned(pose, &on) > 150_000 {
                return None;
            }
            for p in on {
                let (gone, last) = out[out.len() - 1];
                out.push((gone + apart(last.at, p.at), p));
            }
            pose = out[out.len() - 1].1;
            wide = next;
        }
        Some(Track(out))
    }

    fn all(&self) -> i64 {
        self.0[self.0.len() - 1].0
    }

    /// Where the thing is `by` µm along it.
    fn pose(&self, by: i64) -> Pose {
        let k = self
            .0
            .partition_point(|p| p.0 <= by)
            .clamp(1, self.0.len() - 1);
        let ((a, from), (b, to)) = (self.0[k - 1], self.0[k]);
        let (by, all) = ((by - a).clamp(0, b - a), (b - a).max(1));
        let part = |v: i64| (i128::from(v) * i128::from(by) / i128::from(all)) as i64;
        Pose {
            at: [0, 1].map(|k| from.at[k] + part(to.at[k] - from.at[k])),
            yaw: (from.yaw + part(turn(from.yaw, to.yaw))).rem_euclid(360_000),
        }
    }

    /// Its poses past `from` as far as `to`, that among them.
    fn over(&self, from: i64, to: i64) -> impl Iterator<Item = (i64, Pose)> + '_ {
        let a = self.0.partition_point(|p| p.0 <= from);
        let b = self.0.partition_point(|p| p.0 < to).max(a);
        self.0[a..b].iter().copied().chain([(to, self.pose(to))])
    }
}

/// The radius on which a bend is gone through at full speed, µm; no less than its turning circle's.
fn full(make: &Make) -> i64 {
    let wide = i128::from(make.speed) * i128::from(make.speed) / i128::from(SIDEWAYS);
    (wide as i64).max(make.turn)
}

/// How much it turns in all from `pose` along `line`, millidegrees.
fn turned(pose: Pose, line: &[Pose]) -> i64 {
    let ends = std::iter::once(&pose).chain(line).zip(line);
    ends.map(|(a, b)| turn(a.yaw, b.yaw).abs()).sum()
}

/// From a line to one `off` µm beside it to the thing's own +x (to its other side, less than 0), over `long` µm of it, in two
/// bends that are alike: for each pose how far along, how far aside, and how far turned off the line, millidegrees. `None`
/// where that takes a bend tighter than `turns`.
fn shift(off: i64, long: i64, turns: i64) -> Option<Vec<(i64, i64, i64)>> {
    let d = off.abs().max(1);
    let wide = ((sq(d) + sq(long)) / (4 * i128::from(d))) as i64;
    let most = 2 * facing([d, long])?;
    if wide < turns || most > 90_000 {
        return None;
    }
    let of = |sine: i64| (i128::from(wide) * i128::from(sine) / i128::from(ONE)) as i64;
    let n = (long / 1_500_000).max(most / PIECE) + 1;
    let bend = |k: i64| {
        let by = most * k / n;
        let [sine, cosine] = axes(by)[1];
        (of(sine), of(ONE - cosine), by)
    };
    let to = off.signum();
    let first = (1..=n)
        .map(bend)
        .map(|(on, by, turn)| (on, to * by, to * turn));
    let then = (0..n).rev().map(bend);
    let then = then.map(|(on, by, turn)| (long - on, to * (d - by), to * turn));
    Some(first.chain(then).collect())
}

/// `pose`, `off` µm aside to its own +x and turned by `by`.
fn aside(pose: Pose, off: i64, by: i64) -> Pose {
    let left = axes(pose.yaw)[0];
    Pose {
        at: [0, 1]
            .map(|k| pose.at[k] + (i128::from(left[k]) * i128::from(off) / i128::from(ONE)) as i64),
        yaw: (pose.yaw + by).rem_euclid(360_000),
    }
}

/// What a thing that goes by the roads does next.
enum Does {
    /// Comes into its lane so far along or later; how often the ground was searched for a way to it.
    Joins(i64, usize),
    /// Goes over the ground to its lane there, for the so manieth time.
    Goes(Box<Seek>, i64, usize),
    /// Drives its lane, so far along.
    Drives(i64),
    /// Goes from its lane to the point.
    Leaves(Box<Seek>),
}

/// The search for a way by the roads.
struct ByRoad {
    track: Track,
    /// How far along the lane it leaves it, or stands in it.
    leaves: i64,
    stands: bool,
    to: Xz,
    /// What is found of the way, and how much of it there was where it last set off over the ground.
    way: Vec<Pose>,
    kept: usize,
    does: Does,
    /// What the searches over the ground spent that are over.
    spent: usize,
}

/// What a step of that search came to.
enum Step {
    On,
    Way(Vec<Pose>),
    /// It does not come through by the roads.
    Not,
}

impl ByRoad {
    /// `near`: how far from the point another place will do, and what stands or comes to stand about there.
    fn new(seek: &Seek, from: Pose, to: Xz, near: Option<(i64, &[Parked])>) -> Option<ByRoad> {
        let (line, stands) = plan(&seek.ground.roads, &seek.make, from, to)?;
        let track = Track::along(seek, line)?;
        let last = track.all() - if stands { 0 } else { seek.make.turn };
        let mut leaves = last;
        if let Some((near, kept)) = near.filter(|_| stands) {
            // In its lane beside the point, or as little before that as there is room for it.
            let all = (0..).map(|k| last - k * SQUARE).take_while(|by| {
                let is = track.pose(*by).at;
                *by == last || (*by > 0 && apart(is, to) <= near)
            });
            let mut all = all.map(|by| (by, track.pose(by)));
            let free = |p| {
                let mut kept = kept.iter();
                seek.ground.clear(&seek.make, p) && kept.all(|k| k.leaves(&seek.make, p, 0))
            };
            leaves = all.find(|(_, p)| free(*p))?.0;
        }
        Some(ByRoad {
            leaves,
            stands,
            track,
            to,
            way: vec![from],
            kept: 1,
            does: Does::Joins(0, 0),
            spent: 0,
        })
    }

    fn last(&self) -> Pose {
        self.way[self.way.len() - 1]
    }

    /// What it may still spend.
    fn left(&self, seek: &Seek) -> usize {
        SPENDS.saturating_sub(self.spent + seek.spent())
    }

    /// The search over the ground from where it is to `aim`.
    fn seeks(&self, seek: &Seek, aim: Xz) -> Box<Seek> {
        let over = Seek::new(seek.ground.clone(), seek.make.clone(), self.last(), aim);
        Box::new(over.within(self.left(seek)))
    }

    fn step(&mut self, seek: &mut Seek, slice: usize) -> Step {
        if self.left(seek) == 0 {
            return Step::Not;
        }
        match &mut self.does {
            Does::Joins(from, tried) => {
                let (from, tried) = (*from, *tried);
                let off = apart(self.last().at, self.track.pose(from).at);
                let mut joined = self.joins(seek, from, (2 * off).max(8 * seek.make.turn));
                if joined.is_none() {
                    // Again from where it set off: to a point farther down its lane, and at last as far down it as it takes.
                    self.way.truncate(self.kept);
                    if tried == TRIES {
                        joined = self.joins(seek, from, i64::MAX);
                    }
                }
                if let Some((line, by)) = joined {
                    self.way.extend(line);
                    self.does = Does::Drives(by);
                } else if tried == TRIES {
                    return Step::Not;
                } else {
                    let aim = match tried {
                        0 => self.toward_it(&seek.make),
                        _ => {
                            let far = (2 * seek.make.turn) << tried;
                            self.track.pose((from + far).min(self.leaves)).at
                        }
                    };
                    self.does = self.over(seek, aim, from, tried + 1);
                }
            }
            Does::Goes(over, by, tried) => match over.go(slice) {
                None => {}
                Some(Found::Way(way)) => {
                    let (by, tried) = (*by, *tried);
                    self.spent += over.spent();
                    self.way.extend(way.into_iter().skip(1));
                    self.does = Does::Joins(by, tried);
                }
                Some(_) => return Step::Not,
            },
            Does::Drives(by) => {
                let by = *by;
                return self.drives(seek, by);
            }
            Does::Leaves(over) => match over.go(slice) {
                None => {}
                Some(Found::Way(way)) => {
                    self.way.extend(way.into_iter().skip(1));
                    return self.whole(seek);
                }
                Some(_) => return Step::Not,
            },
        }
        Step::On
    }

    /// The way found, once it is whole. Each part of it stops at its end where the whole goes on: it goes into other poses.
    fn whole(&mut self, seek: &mut Seek) -> Step {
        match seek.slips(&self.way) {
            Some(_) => Step::Not,
            None => Step::Way(std::mem::take(&mut self.way)),
        }
    }

    /// Over the ground from where it is to `aim`, and there into its lane from `by` along it on.
    fn over(&mut self, seek: &Seek, aim: Xz, by: i64, tried: usize) -> Does {
        self.kept = self.way.len();
        Does::Goes(self.seeks(seek, aim), by, tried)
    }

    /// The point from which a thing that comes over the ground bends into its lane; the lane itself, when it is beside it.
    fn toward_it(&self, make: &Make) -> Xz {
        let (from, lane) = (self.last(), self.track.pose(0));
        let far = apart(from.at, lane.at);
        if far < 4 * make.turn {
            return self.track.pose((2 * make.turn).min(self.leaves)).at;
        }
        let (way, then) = (unit(from.at, lane.at), axes(lane.yaw)[1]);
        let then = then.map(|v| v * 1_000_000 / ONE);
        let tan = sine(way, then).abs() * 1_000_000 / (1_000_000 + cosine(way, then)).max(1);
        let before = (i128::from(full(make)) * i128::from(tan) / 1_000_000) as i64;
        on(lane.at, way, -before.min(far / 2))
    }

    /// From where it stands into its lane, not before `from` along it nor more than `most` past that, in a bend as wide as
    /// there is room for: its way, and how far along the lane it is then. So it does not go along beside its road for long.
    fn joins(&self, seek: &mut Seek, from: i64, most: i64) -> Option<(Vec<Pose>, i64)> {
        let pose = self.last();
        let (turns, full) = (seek.make.turn, full(&seek.make));
        let mut wides = vec![full, full / 2, full / 4];
        wides.retain(|w| *w > turns);
        wides.push(turns);
        // How far aside it comes in a bend of this radius that turns it by so much.
        let aside = |wide: i64, by: i64| {
            let off = ONE - axes(by.abs().min(90_000))[1][1];
            (i128::from(wide) * i128::from(off) / i128::from(ONE)) as i64
        };
        for wide in wides {
            for down in INTO {
                let far = from + down;
                if far > self.leaves || down > most {
                    break;
                }
                let lane = self.track.pose(far);
                let Some(mut line) = seek.toward(pose, lane.at, wide) else {
                    continue;
                };
                let end = line.last().map_or(pose, |p| *p);
                let by = turn(lane.yaw, end.yaw);
                // Coming from the lane's own +x it still faces off to the other side; turned back to that, it went past.
                let right = axes(lane.yaw)[0];
                let d = [pose.at[0] - lane.at[0], pose.at[1] - lane.at[1]];
                let off = i128::from(right[0]) * i128::from(d[0])
                    + i128::from(right[1]) * i128::from(d[1]);
                let past = off.signum() * i128::from(by) > 0;
                if aside(if past { wide } else { turns }, by) > PAST
                    || turned(pose, &line) > 200_000
                    || !seek.goes(pose, &line)
                {
                    continue;
                }
                // Then straight, in as many short bends as it takes to face down the lane.
                let (mut at, mut last) = (far, end);
                for _ in 0..3 {
                    let next = (at + INTO[1]).min(self.leaves);
                    if turn(self.track.pose(at).yaw, last.yaw).abs() < FACES || next == at {
                        break;
                    }
                    let on = seek.toward(last, self.track.pose(next).at, turns);
                    let Some(on) = on.filter(|on| turned(last, on) < 90_000) else {
                        break;
                    };
                    if !seek.goes(last, &on) {
                        break;
                    }
                    (at, last) = (next, on.last().map_or(last, |p| *p));
                    line.extend(on);
                }
                // What is left of that it turns along the lane, not in a jump: as wide as it goes at full speed, or as there
                // is lane for.
                let rest = turn(last.yaw, self.track.pose(at).yaw).abs();
                let over = |wide: i64| (i128::from(wide) * i128::from(rest) / 57_296) as i64;
                let by = (at + over(full)).min(self.leaves);
                if rest > RESTS || by - at < over(turns) {
                    continue;
                }
                if by > at {
                    let on = self.track.pose(by);
                    if !seek.goes(last, &[on]) {
                        continue;
                    }
                    line.push(on);
                }
                return Some((line, by));
            }
        }
        None
    }

    /// How far along its lane it has room from `by` on, at most to `to`.
    fn free(&self, seek: &mut Seek, by: i64, to: i64) -> i64 {
        let (mut at, mut last) = (by, self.last());
        for (next, p) in self.track.over(by, to) {
            if !seek.goes(last, &[p]) {
                let poses: Vec<Pose> = seek.make.between(last, p).collect();
                let k = poses.iter().position(|p| !seek.clear(*p)).unwrap_or(0);
                return at + (next - at) * k as i64 / poses.len().max(1) as i64;
            }
            (at, last) = (next, p);
        }
        to
    }

    /// Its poses from `from` along its lane, `off` aside of it, by one of [`shift`].
    fn shifts(&self, from: i64, off: i64, by: &[(i64, i64, i64)]) -> Vec<Pose> {
        let on = |(on, by, turn): &_| aside(self.track.pose(from + on), off + by, *turn);
        by.iter().map(on).collect()
    }

    /// Past what stands in its lane where that is free no farther than `free`: aside of it as late and as little as there is
    /// room for, first toward the middle of its road, along there, and back into the lane as soon as that has room again. Its
    /// way from its lane at `by`, and how far along the lane it is back in it.
    fn passes(&self, seek: &mut Seek, by: i64, free: i64) -> Option<(Vec<Pose>, i64)> {
        let turns = seek.make.turn;
        let most = (free + ROUND).min(self.leaves);
        let far = (2 * seek.make.half[0] + ASIDES) / ASIDE;
        let first = inward(&seek.ground.roads, self.track.pose(free)) * ASIDE;
        for off in (1..=far).flat_map(|k| [k * first, -k * first]) {
            // Beside what stands there it has room, or it is not worth a look.
            let there = self.track.pose((free + SQUARE).min(most));
            if !seek.clear(aside(there, off, 0)) {
                continue;
            }
            let shapes = |off: i64| {
                let all = SHIFTS.map(|long| shift(off, long, turns).map(|by| (long, by)));
                all.into_iter().flatten().collect::<Vec<_>>()
            };
            let (over, back) = (shapes(off), shapes(-off));
            let begins = (0..=(free - by) / (2 * SQUARE)).map(|k| free - 2 * k * SQUARE);
            let mut all = begins.flat_map(|from| over.iter().map(move |by| (from, by)));
            let out = all.find_map(|(from, (long, by))| {
                let line = self.shifts(from, 0, by);
                let free = from + long < most && seek.goes(self.track.pose(from), &line);
                free.then_some((from, from + long, line))
            });
            let Some((from, mut at, line)) = out else {
                continue;
            };
            let on = self.track.over(by, from).map(|p| p.1);
            let mut way: Vec<Pose> = on.filter(|_| from > by).collect();
            way.extend(line);
            while at < most {
                let last = way[way.len() - 1];
                let back = back.iter().find_map(|(long, by)| {
                    let to = at + long;
                    let on = (0..=SHIFTS[0] / SQUARE).map(|k| to + k * SQUARE);
                    let mut on = on.take_while(|on| *on <= self.leaves);
                    let free = to <= self.leaves && on.all(|on| seek.clear(self.track.pose(on)));
                    let line = self.shifts(at, off, by);
                    (free && seek.goes(last, &line)).then_some((to, line))
                });
                if let Some((to, line)) = back {
                    way.extend(line);
                    return Some((way, to));
                }
                let next = (at + SQUARE).min(most);
                let on = self.track.over(at, next);
                let on: Vec<Pose> = on.map(|(_, p)| aside(p, off, 0)).collect();
                if !seek.goes(last, &on) {
                    break;
                }
                way.extend(on);
                at = next;
            }
        }
        None
    }

    /// Drives its lane on from `by`: as far as it is free, and past what stands in it.
    fn drives(&mut self, seek: &mut Seek, by: i64) -> Step {
        let to = (by + READS).min(self.leaves);
        let free = if by < to { self.free(seek, by, to) } else { to };
        let stop = if free == self.leaves {
            free
        } else {
            (free - HOLDS).max(by)
        };
        if stop > by {
            let on: Vec<Pose> = self.track.over(by, stop).map(|p| p.1).collect();
            self.way.extend(on);
        }
        if stop == self.leaves {
            if self.stands {
                return self.whole(seek);
            }
            self.does = Does::Leaves(self.seeks(seek, self.to));
            return Step::On;
        }
        if free == to {
            self.does = Does::Drives(stop);
            return Step::On;
        }
        if let Some((line, on)) = self.passes(seek, stop, free) {
            self.way.extend(line);
            self.does = Does::Drives(on);
            return Step::On;
        }
        // No room beside the lane: over the ground to the first place past it where the lane has room again, for some metres.
        let most = (free + ROUND).min(self.leaves);
        let mut on = (free + SQUARE..most).step_by(SQUARE as usize);
        let on = on.find(|on| (0..=8).all(|k| seek.clear(self.track.pose(on + k * SQUARE))));
        self.does = match on {
            Some(on) => {
                let aim = self.track.pose((on + 4 * SQUARE).min(self.leaves)).at;
                self.over(seek, aim, on, 1)
            }
            None if most == self.leaves => Does::Leaves(self.seeks(seek, self.to)),
            None => return Step::Not,
        };
        Step::On
    }
}

/// The search for a driven thing's way, in slices ([`Search::go`]): by the roads of its ground where they help, else over
/// the ground alone.
pub struct Search {
    seek: Seek,
    from: Pose,
    /// Where it looks for a way to now: the point asked for, or another place near it.
    to: Xz,
    asked: Xz,
    /// The way by the roads, once that is begun; and whether that is over.
    road: Option<Box<ByRoad>>,
    over: bool,
    /// The way found by the roads and how long it takes, while one over the ground is looked for beside it.
    way: Option<(Vec<Pose>, Micros)>,
    /// Whether the thing has room at the point at all, while that is still to be asked ([`Search::asks_room`]); and whether
    /// the point is on a road.
    room: Option<Stand>,
    on_road: bool,
    /// How far from the point another place will do, µm, and what stands or comes to stand about there ([`Search::near`]);
    /// the other places near the point, once one of them is gone to; and what is known of those no way led to.
    near: Option<(i64, Arc<[Parked]>)>,
    others: Option<Stand>,
    failed: Failed,
}

thread_local! { static SPENT: std::cell::Cell<u64> = const { std::cell::Cell::new(0) }; }

/// The places near the point that no way led to.
#[derive(Clone, Copy, Debug, Default)]
struct Failed {
    places: usize,
    /// The nearest to the point that a way was found to instead, over the ground or by the roads.
    came: Option<Xz>,
    /// Whether there may be a way to one of them all the same ([`Found::Unsure`]).
    unsure: bool,
}

impl Search {
    pub fn new(ground: Ground, make: Make, from: Pose, to: Xz) -> Search {
        Search {
            over: ground.roads.is_empty(),
            seek: Seek::new(ground, make, from, to),
            from,
            to,
            asked: to,
            road: None,
            way: None,
            room: None,
            on_road: false,
            near: None,
            others: None,
            failed: Failed::default(),
        }
    }

    /// The same, that keeps nothing of the ground it read ([`super::blocks::Blocks::forgets`]).
    #[cfg(test)]
    pub(super) fn forgets(mut self) -> Search {
        self.seek.blocks.forgets = true;
        self
    }

    /// How many blocks of the ground were judged for the place it looks for a way to now.
    #[cfg(test)]
    pub(super) fn read(&self) -> usize {
        self.seek.blocks.read
    }

    /// The same, that says [`Found::Full`] of a point where the thing has no room, and looks for no way there.
    pub fn asks_room(mut self) -> Search {
        if self.room.is_none() {
            let (ground, make) = (&self.seek.ground, &self.seek.make);
            self.on_road = (ground.roads.iter()).any(|r| middle_of(r, self.to).is_some());
            self.room = Some(Stand::new(ground.clone(), make.clone(), self.to));
        }
        self
    }

    /// The same for a steer that lets the thing stand anywhere within `near` µm of the point: at the point where it can,
    /// else at the nearest place with room for it that leaves all of `kept`, what stands or comes to stand about there,
    /// its own. On its way there none of those is in its way.
    pub fn near(self, near: i64, kept: Arc<[Parked]>) -> Search {
        let near = near.min(Stand::ABOUT);
        let mut search = self.asks_room();
        search.room = search.room.map(|room| room.near(near, kept.clone()));
        search.near = Some((near, kept));
        search
    }

    /// What is known of the room at the point: `None` where a way is looked for now.
    fn stands(&mut self, room: Room) -> Option<Found> {
        let at = match room {
            Room::At(at) if self.failed.places == 0 || at != self.asked => at,
            // There were other places, and no way was found to any.
            _ if self.failed.places > 0 => return Some(self.cut_off()),
            Room::At(at) => at,
            Room::Full(near) => return Some(Found::Full(near)),
            Room::Taken(near) => return Some(Found::Taken(near)),
        };
        let room = self.room.take();
        if at != self.to {
            self.seek.elsewhere(at);
            (self.to, self.others) = (at, room);
        }
        None
    }

    /// What a search over the ground came to: with no way to a place near the point the next one is asked for, `None`, if
    /// there may be more.
    fn ends(&mut self, found: Found) -> Option<Found> {
        let (Found::None(came) | Found::Unsure(came)) = found else {
            return Some(found);
        };
        self.comes_to(came);
        let unsure = matches!(found, Found::Unsure(_));
        let Some(mut others) = self.others.take() else {
            return Some(match unsure {
                true => Found::Unsure(self.failed.came),
                false => Found::None(self.failed.came),
            });
        };
        self.failed.places += 1;
        self.failed.unsure |= unsure;
        others.fails(self.to);
        self.room = Some(others);
        (self.failed.places >= PLACES).then(|| self.cut_off())
    }

    /// A way was found to `at`: kept, if it is nearer to the point than any before.
    fn comes_to(&mut self, at: Option<Xz>) {
        let came = self.failed.came.into_iter().chain(at);
        self.failed.came = came.min_by_key(|p| apart(*p, self.asked));
    }

    /// It came by the roads as far as `way` leads, and no farther.
    fn came_by_road(&mut self, way: &[Pose]) {
        let off = |p: &Pose| apart(p.at, self.asked);
        let nearer = (way.last()).filter(|p| off(p) <= off(&self.from) - SQUARE);
        if let Some(end) = nearer
            && self.seek.lets_off(*end)
            && self.seek.slips(way).is_none()
        {
            self.comes_to(Some(end.at));
        }
    }

    /// What is known by now, for whoever waits no longer: the way by the roads, where a shorter one was still looked for; or
    /// the nearest place it can come to.
    pub fn so_far(&mut self) -> Found {
        if let Some((way, _)) = self.way.take() {
            return Found::Way(way);
        }
        if let Some(road) = self.road.take() {
            self.came_by_road(&road.way);
        }
        if let Found::Unsure(came) = self.seek.so_far() {
            self.comes_to(came);
        }
        self.failed.unsure = true;
        self.room = self.others.take().or(self.room.take());
        self.cut_off()
    }

    /// No way leads to any place near the point: the nearest to it that the thing can come to is named, never one that
    /// was just found to be out of its reach. Not where that is another's, nor, the point being taken, where it stands.
    fn cut_off(&self) -> Found {
        let Failed { came, unsure, .. } = self.failed;
        let taken = self.room.as_ref().is_some_and(|r| r.taken);
        let leaves = |at: Xz| self.room.as_ref().is_none_or(|r| r.leaves(at));
        match came {
            Some(at) if at != self.from.at && !leaves(at) => Found::Taken(None),
            Some(at) if taken && at != self.from.at => Found::Kept(at),
            Some(_) if taken => Found::Taken(None),
            _ if unsure => Found::Unsure(came),
            _ => Found::None(came),
        }
    }

    /// Goes on by `slice` poses at most: what it came to, once that is known.
    pub fn go(&mut self, slice: usize) -> Option<Found> {
        let was = self.says();
        let t0 = std::time::Instant::now();
        let out = self.go_(slice);
        SPENT.with(|s| s.set(s.get() + t0.elapsed().as_micros() as u64));
        let is = self.says();
        if was != is || out.is_some() {
            let ms = SPENT.with(|s| s.get()) / 1000;
            println!("TRACE {ms} ms {is} asked {} read {} out {}", self.seek.asked, self.seek.blocks.read, out.is_some());
        }
        if out.is_some() { SPENT.with(|s| s.set(0)); }
        out
    }

    fn says(&self) -> String {
        let road = self.road.as_ref().map(|r| {
            let does = match &r.does {
                Does::Joins(by, t) => format!("joins {by} try {t}"),
                Does::Goes(o, by, t) => format!("goes {by} try {t} lines {} stage {} spent {} read {}", o.lines, o.stage_is(), o.spent() / 5000, o.blocks.read / 100000),
                Does::Drives(by) => format!("drives {by}"),
                Does::Leaves(o) => format!("leaves lines {} stage {} spent {}", o.lines, o.stage_is(), o.spent() / 5000),
            };
            format!("ROAD {does} leaves at {} stands {} all spent {}", r.leaves, r.stands, r.spent)
        });
        format!("to {:?} room {} over {} failed {} lines {} stage {} way {} {}", self.to, self.room.is_some(), self.over, self.failed.places, self.seek.lines, self.seek.stage_is(), self.way.is_some(), road.unwrap_or_default())
    }

    fn go_(&mut self, slice: usize) -> Option<Found> {
        // A point on a road is come to in the lane beside it: what stands at the point itself is asked only once that fails.
        if let Some(room) = self.room.as_mut().filter(|_| self.over || !self.on_road) {
            let room = room.go(slice)?;
            return self.stands(room);
        }
        if self.over {
            let found = self.seek.go(slice)?;
            let found = self.better(found);
            return self.ends(found);
        }
        if self.road.is_none() {
            let near = self.near.as_ref().map(|(near, kept)| (*near, &**kept));
            self.road = ByRoad::new(&self.seek, self.from, self.to, near).map(Box::new);
            self.over = self.road.is_none();
            return None;
        }
        let step = self.road.as_mut()?.step(&mut self.seek, slice);
        let road = match step {
            Step::On => return None,
            _ => self.road.take()?,
        };
        self.over = true;
        match step {
            Step::On => None,
            Step::Way(way) => {
                self.room = None;
                self.judges(way)
            }
            Step::Not => {
                self.came_by_road(&road.way);
                self.seek.afresh();
                None
            }
        }
    }

    /// The way found by the roads; or nothing yet, if it may be a long way about: then one over the ground to where it ends
    /// is looked for too.
    fn judges(&mut self, way: Vec<Pose>) -> Option<Found> {
        let end = way.last().map_or(self.to, |p| p.at);
        let Some(takes) = self.seek.takes(&way) else {
            return Some(Found::Way(way));
        };
        // Over the ground it is there no sooner than straight on at its full speed.
        let make = self.seek.make.clone();
        let straight = i128::from(apart(self.from.at, end)) * 1_000_000 / i128::from(make.speed);
        if i128::from(takes) <= i128::from(OFF) * straight {
            return Some(Found::Way(way));
        }
        let ground = self.seek.ground.clone();
        self.seek = Seek::new(ground, make, self.from, end).within(BESIDE);
        self.way = Some((way, takes));
        None
    }

    /// Of the way by the roads and what was found beside it, that to go.
    fn better(&mut self, found: Found) -> Found {
        let Some((way, takes)) = self.way.take() else {
            return found;
        };
        match found {
            Found::Way(over)
                if self.seek.takes(&over).is_some_and(|t| OFF * t < takes)
                    && over.last().is_some_and(|end| self.keeps(*end)) =>
            {
                Found::Way(over)
            }
            _ => Found::Way(way),
        }
    }

    /// Whether, standing at `end`, it leaves what stands or comes to stand about there its room.
    fn keeps(&self, end: Pose) -> bool {
        let mut kept = self.near.iter().flat_map(|(_, kept)| kept.iter());
        kept.all(|k| k.leaves(&self.seek.make, end, 0))
    }
}
