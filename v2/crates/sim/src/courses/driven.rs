//! A thing driven over the ground (#4932): what room it needs, the way it can take, and the course it goes.
//!
//! One rule for every thing whose entry says it is driven on level ground, whatever it is: a bicycle, a car, a sofa on
//! wheels. Its size is its own boxes', its places its own slots', its speed and its turning circle its entry's.
//!
//! - **Room** ([`Make`], [`Ground::clear`]). The thing's outline is covered with points no farther apart than a standing
//!   body is wide, and at each of them a body must be able to stand on the walkers' own ground: what a walker would walk
//!   into, a wall, a stair, water, a bench, a way too narrow, stops the thing too, and no second map is kept. The place
//!   each rider steps off to must hold a body as well, so wherever it stops everybody can get out. Only the ground its
//!   own standing cut out of that map is judged by what else is about it.
//! - **Level enough** ([`SLOPE`], [`EDGE`]), over its own length and width.
//! - **The way** ([`Seek`]). Bends no tighter than its turning circle and straights, backing where it must, searched in
//!   slices off the clock. Where it cannot come to the point asked for, the nearest it can come to is found and said.
//! - **The course** ([`course`]): the way with its headings and its paces, from a stand to a stand, slower in a bend
//!   ([`BRAKE`], [`SIDEWAYS`]).
//!
//! Integers only (µm, µs, millidegrees), so every machine finds the same way.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, VecDeque};
use std::sync::Arc;

use replica::effects::Refusal;
use replica::kinds::sizes::Size;
use replica::pose::{Quat, Vec3};
use replica::schedule::course::{Course, FULL_RATE, Going, Shape, Station, Table, Way, turn};
use replica::time::Micros;

use crate::ground::cut_round;
use crate::ground::scene::{Solid, Terrain, Xz};
use crate::mover::Surface;

/// How a driven thing slows and speeds up, µm/s²: gently, as a careful driver does.
pub const BRAKE: i64 = 1_500_000;
/// How hard a bend may press its riders sideways, µm/s²: it goes round one no faster.
pub const SIDEWAYS: i64 = 1_500_000;
/// Its speed backwards, at most, µm/s: a walker's.
pub const BACKING: i64 = 1_000_000;
/// Its slowest pace, µm/s: from a stand and to one it goes its last steps so.
const CREEP: i64 = 300_000;
/// The steepest ground it takes: one up in this many along (or across), over its own length (or width). Its body is
/// drawn level, and wheelchair ramps and drives are built no steeper than this; a stair is one in two.
pub const SLOPE: i64 = 6;
/// The highest edge it rolls over, µm: a kerb's face is higher, a joint in a pavement lower.
pub const EDGE: i64 = 100_000;
/// The poses along a way are judged this far apart at most, µm, measured at the thing's farthest corner.
const POSES: i64 = 150_000;
/// How far a body can stand off its middle's point and still be sure of the ground between two judged poses, µm.
const COVERS: i64 = Size::Standard.radius_mm() * 1000 - 100_000;
/// The guide's squares, µm a side.
const SQUARE: i64 = 500_000;
/// How many squares the guide reads, and how many poses the way is tried from, before the search gives up. A town a
/// kilometre across has four million squares; a way there reads a few hundred thousand.
const SQUARES_MOST: usize = 1_500_000;
const TRIES_MOST: usize = 6_000;
/// A bend of a way is laid in pieces of this turn, millidegrees; the straight pieces between are within 5 mm of a
/// circle of a metre.
const PIECE: i64 = 11_250;

pub(super) fn sq(n: i64) -> i128 {
    i128::from(n) * i128::from(n)
}

/// The length of `d`, µm.
pub(super) fn len(d: Xz) -> i64 {
    (sq(d[0]) + sq(d[1])).isqrt() as i64
}

const ONE: i64 = 1 << 20;

/// The thing's own +x and +z (its front) turned by `yaw`, in the ground's frame, each [`ONE`] long.
pub(super) fn axes(yaw: i64) -> [Xz; 2] {
    let turned = |v: Vec3| {
        Quat::from_yaw_mdeg(yaw)
            .and_then(|q| q.rotate(v))
            .map_or([v.x, v.z], |p| [p.x, p.z])
    };
    [turned(Vec3::new(ONE, 0, 0)), turned(Vec3::new(0, 0, ONE))]
}

/// `p`, a point of the thing's own frame, where the thing stands at `at` turned so (`axes`).
pub(super) fn put(at: Xz, [right, ahead]: [Xz; 2], p: Xz) -> Xz {
    let one = |k: usize| {
        let d = i128::from(right[k]) * i128::from(p[0]) + i128::from(ahead[k]) * i128::from(p[1]);
        at[k] + (d >> 20) as i64
    };
    [one(0), one(1)]
}

/// Where a thing stands and how it is turned: its own origin on the ground, µm, and its front's yaw, millidegrees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pose {
    pub at: Xz,
    pub yaw: i64,
}

/// What a driven thing is, to the ground it goes over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Make {
    /// Its middle in its own frame, and half its width and half its length, µm.
    pub middle: Xz,
    pub half: Xz,
    /// Where its riders step off to, in its own frame.
    pub stands: Vec<Xz>,
    /// Its turning circle's radius and its full speed, µm and µm/s.
    pub turn: i64,
    pub speed: i64,
    /// The points that cover it, in its own frame.
    spots: Vec<Xz>,
}

impl Make {
    /// A thing of these `boxes` (its own frame), whose riders step off to `stands`, that turns on a circle of radius
    /// `turn` (its own length where its entry says none). `None` for a thing with no boxes or no speed.
    pub fn new(boxes: &[Solid], stands: Vec<Xz>, turn: Option<i64>, speed: i64) -> Option<Make> {
        let all = || boxes.iter().flat_map(|b| b.ring);
        let [x0, z0] = [all().map(|p| p[0]).min()?, all().map(|p| p[1]).min()?];
        let [x1, z1] = [all().map(|p| p[0]).max()?, all().map(|p| p[1]).max()?];
        if speed <= 0 {
            return None;
        }
        let half = [((x1 - x0) / 2).max(1), ((z1 - z0) / 2).max(1)];
        let middle = [(x0 + x1) / 2, (z0 + z1) / 2];
        // Squares of points: across in `n` rows, along as few as the rows leave room for.
        let rows = (1..=64).filter_map(|n| {
            let a = (half[0] + n - 1) / n;
            let b = (sq(COVERS) - sq(a)).max(0).isqrt() as i64;
            (b > 0).then(|| (n, (half[1] + b - 1) / b))
        });
        let (n, m) = rows.min_by_key(|(n, m)| n * m)?;
        let at = |k: i64, n: i64, half: i64| -half + half * (2 * k + 1) / n;
        let spots = (0..n)
            .flat_map(|i| (0..m).map(move |j| (i, j)))
            .map(|(i, j)| [middle[0] + at(i, n, half[0]), middle[1] + at(j, m, half[1])])
            .collect();
        Some(Make {
            middle,
            half,
            stands,
            turn: turn.unwrap_or(2 * half[1]).max(SQUARE),
            speed,
            spots,
        })
    }

    /// The points that cover the thing where it stands at `p`: every point of it is within a standing body's radius of
    /// one.
    pub fn covers(&self, p: Pose) -> impl Iterator<Item = Xz> + '_ {
        let axes = axes(p.yaw);
        self.spots.iter().map(move |&s| put(p.at, axes, s))
    }

    /// How far `q` is from the thing where it stands at `p`, µm: 0 in it.
    pub fn off(&self, p: Pose, q: Xz) -> i64 {
        self.off_by(p.at, axes(p.yaw), q)
    }

    fn off_by(&self, at: Xz, [right, ahead]: [Xz; 2], q: Xz) -> i64 {
        let d = [q[0] - at[0], q[1] - at[1]];
        let along = |a: Xz| {
            ((i128::from(a[0]) * i128::from(d[0]) + i128::from(a[1]) * i128::from(d[1])) >> 20)
                as i64
        };
        let out = |k: usize, v: i64| ((v - self.middle[k]).abs() - self.half[k]).max(0);
        len([out(0, along(right)), out(1, along(ahead))])
    }

    /// How far its farthest corner is from its origin, µm.
    pub fn reach(&self) -> i64 {
        len([0, 1].map(|k| self.middle[k].abs() + self.half[k]))
    }

    /// The poses between `a` and `b`, `b` among them, no corner going farther than [`POSES`] from one to the next.
    fn between(&self, a: Pose, b: Pose) -> impl Iterator<Item = Pose> + use<> {
        let by = turn(a.yaw, b.yaw);
        let far = len([b.at[0] - a.at[0], b.at[1] - a.at[1]])
            + (i128::from(self.reach()) * i128::from(by.abs()) * 17_454 / 1_000_000_000) as i64;
        let n = far / POSES + 1;
        let part = move |a: i64, d: i64, k: i64| {
            a + (i128::from(d) * i128::from(k) / i128::from(n)) as i64
        };
        (1..=n).map(move |k| Pose {
            at: [0, 1].map(|i| part(a.at[i], b.at[i] - a.at[i], k)),
            yaw: part(a.yaw, by, k).rem_euclid(360_000),
        })
    }
}

/// The ground a thing is driven over, as the walkers have it now: shared, so it can be read off the clock.
#[derive(Clone)]
pub struct Ground {
    pub surface: Surface,
    pub tops: Option<Arc<Terrain>>,
    /// Where the thing's own boxes cut that ground (they lie where the walkers' map last had it), and every other box
    /// about them.
    pub own: Vec<[Xz; 4]>,
    pub near: Vec<Solid>,
    /// What stands on that ground and is on no map, a body or a thing set down since: a point and the room round it, µm.
    pub about: Vec<(Xz, i64)>,
    /// Where the thing stood when its driver set off, and how near it a place to step off is not asked for: they got on
    /// there, however narrow it is beside it.
    pub from: Option<(Xz, i64)>,
}

/// What a search has read of the walkers' ground, by squares of an eighth of a metre: a body can stand all over one, or
/// nowhere on it, or it is asked for each point. It says what the surface says, sooner: a search asks for the same few
/// metres again and again.
#[derive(Default)]
struct Seen {
    /// The squares by blocks of 32 by 32: 0 for one not read yet, else 1 for all, 2 for none, 3 for ask.
    blocks: Vec<Box<[u8; 1024]>>,
    of: BTreeMap<Square, usize>,
    /// The block asked for last.
    last: Option<(Square, usize)>,
}

impl Seen {
    const SIDE: i64 = 125_000;

    fn holds(&mut self, surface: &Surface, p: Xz) -> bool {
        let [x, z] = p.map(|v| v.div_euclid(Self::SIDE));
        let block = (x >> 5, z >> 5);
        let n = match self.last {
            Some((b, n)) if b == block => n,
            _ => *self.of.entry(block).or_insert_with(|| {
                self.blocks.push(Box::new([0; 1024]));
                self.blocks.len() - 1
            }),
        };
        self.last = Some((block, n));
        let known = &mut self.blocks[n][((x & 31) * 32 + (z & 31)) as usize];
        if *known == 0 {
            let [x, z] = [x, z].map(|v| v * Self::SIDE);
            let all = surface.holds_all([x, z, x + Self::SIDE - 1, z + Self::SIDE - 1]);
            *known = all.map_or(3, |all| if all { 1 } else { 2 });
        }
        *known == 1 || (*known == 3 && surface.holds(p))
    }
}

/// How far `p` is from the four-sided outline `ring`, µm: 0 in it.
fn off_ring(ring: &[Xz; 4], p: Xz) -> i64 {
    let cross = |a: Xz, b: Xz| {
        i128::from(b[0] - a[0]) * i128::from(p[1] - a[1])
            - i128::from(b[1] - a[1]) * i128::from(p[0] - a[0])
    };
    let sides = [0, 1, 2, 3].map(|k| (ring[k], ring[(k + 1) % 4]));
    let turns = sides.map(|(a, b)| cross(a, b).signum());
    if turns.iter().all(|t| *t >= 0) || turns.iter().all(|t| *t <= 0) {
        return 0;
    }
    let to = |(a, b): (Xz, Xz)| {
        let d = [b[0] - a[0], b[1] - a[1]];
        let l = sq(d[0]) + sq(d[1]);
        let t =
            i128::from(p[0] - a[0]) * i128::from(d[0]) + i128::from(p[1] - a[1]) * i128::from(d[1]);
        let t = t.clamp(0, l);
        let on = |k: usize| {
            a[k] + if l == 0 {
                0
            } else {
                (i128::from(d[k]) * t / l) as i64
            }
        };
        len([p[0] - on(0), p[1] - on(1)])
    };
    sides.map(to).into_iter().min().unwrap_or(0)
}

impl Ground {
    /// Whether a body could stand at `p`, the thing itself out of the way.
    fn open(&self, p: Xz) -> bool {
        self.surface.holds(p) || self.was_on(p)
    }

    /// Whether only the thing itself, where the walkers' map last had it, keeps a body from standing at `p`.
    fn was_on(&self, p: Xz) -> bool {
        let body = Size::Standard.radius_mm();
        let clear = |s: &Solid| off_ring(&s.ring, p) >= body * 1000;
        self.own.iter().any(|r| cut_round(r, p, body)) && self.near.iter().all(clear)
    }

    /// The ground's height at `p`, µm.
    pub fn height(&self, p: Xz) -> i64 {
        let h = self.tops.as_ref().and_then(|t| t.height_at(p[0], p[1]));
        h.unwrap_or(0)
    }

    /// Whether the thing can stand at `p`: there is room for all of it and beside it for each rider that steps off, and
    /// the ground under it is level enough.
    pub fn clear(&self, make: &Make, p: Pose) -> bool {
        self.clear_by(make, p, |q| self.open(q))
    }

    fn clear_by(&self, make: &Make, p: Pose, mut open: impl FnMut(Xz) -> bool) -> bool {
        let axes = axes(p.yaw);
        let near = |(q, r): (Xz, i64)| len([p.at[0] - q[0], p.at[1] - q[1]]) <= r;
        let stands: &[Xz] = if self.from.is_some_and(near) {
            &[]
        } else {
            &make.stands
        };
        self.about.iter().all(|(q, r)| make.off(p, *q) >= *r)
            && (make.spots.iter().chain(stands)).all(|&s| open(put(p.at, axes, s)))
            && self.level(make, p, axes)
    }

    fn level(&self, make: &Make, p: Pose, axes: [Xz; 2]) -> bool {
        if self.tops.is_none() {
            return true;
        }
        let line = |k: usize| {
            let n = 2 * make.half[k] / 200_000 + 1;
            let at = |j: i64| {
                let mut q = make.middle;
                q[k] += -make.half[k] + 2 * make.half[k] * j / n;
                self.height(put(p.at, axes, q))
            };
            let hs: Vec<i64> = (0..=n).map(at).collect();
            (hs[0] - hs[n as usize]).abs() * SLOPE <= 2 * make.half[k]
                && hs.windows(2).all(|w| (w[0] - w[1]).abs() <= EDGE)
        };
        line(0) && line(1)
    }

    /// Whether the thing can go from `a` to `b`, straight, turning evenly.
    fn passes(&self, make: &Make, a: Pose, b: Pose) -> bool {
        make.between(a, b).all(|p| self.clear(make, p))
    }

    /// The first place, and the time of the course's own when it is there, where a thing that goes the whole of `table`
    /// has no room; `None` for a course that is free.
    pub fn first_blocked(&self, make: &Make, table: &Table, placed: i64) -> Option<(Micros, Pose)> {
        let first = passing(table, make, placed, 0).next()?;
        let mut last = first.1;
        if !self.clear(make, last) {
            return Some(first);
        }
        for (phase, p) in passing(table, make, placed, 0) {
            if !self.passes(make, last, p) {
                return Some((phase, p));
            }
            last = p;
        }
        None
    }
}

/// The poses a thing goes through on `table` from `from` µs of the course's own time on, each with its time, close
/// enough that none of its points goes farther than [`POSES`] between them; to the end of a lap. `placed` is its yaw on
/// a course that says none.
pub fn passing(
    table: &Table,
    make: &Make,
    placed: i64,
    from: Micros,
) -> impl Iterator<Item = (Micros, Pose)> {
    let far = make.reach();
    // One leg after the other, as they are asked for: a long way costs no more than the part of it that is read.
    let first = table.legs.partition_point(|l| l.start + l.dur <= from);
    let times = table.legs[first..].iter().flat_map(move |leg| {
        let by = leg.yaw.map_or(0, |(a, b)| turn(a, b).abs());
        let goes = len([leg.to.x - leg.from.x, leg.to.z - leg.from.z])
            + (i128::from(far) * i128::from(by) * 17_454 / 1_000_000_000) as i64;
        // One that stands or only waits there is one pose.
        let n = if goes == 0 { 1 } else { goes / POSES + 1 };
        let at = move |k: i64| {
            leg.start + (i128::from(leg.dur) * i128::from(k) / i128::from(n)) as i64
        };
        (0..n).map(at).filter_map(move |t| match goes {
            0 => Some(t.max(from)),
            _ => (t >= from).then_some(t),
        })
    });
    times.map(move |t| (t, pose_of(table, placed, t)))
}

/// A thing on its way, as everything about it has to know it: what it is and the course it goes.
///
/// It **books** the ground it needs to come to a stand ([`Moving::booked`]) and goes on only where that is free; nobody
/// steps onto what is booked. So at every tick there is a way to stop short of whatever is in front, and none is needed
/// for what comes from the side. A thing that waits books only where it stands.
#[derive(Clone, Debug)]
pub struct Moving {
    pub make: Make,
    pub table: Table,
    /// The heading its node was placed with, of a course that says none.
    pub placed: i64,
}

/// One step of the bodies, µs.
pub const STEP: Micros = 50_000;

/// How far ahead of the time it is read for the booked ground reaches, µs: two steps of the bodies, so what is booked at
/// one step has room for braking begun at the next.
const AHEAD: Micros = 2 * STEP;

impl Moving {
    /// The time the thing takes to brake from its full speed to a stand, or to come up to it, µs.
    pub fn brakes(&self) -> Micros {
        self.make.speed * 1_000_000 / BRAKE
    }

    /// Where it is at world time `t`.
    pub fn at(&self, t: Micros) -> Pose {
        let phase = self.table.phase(t).map_or(0, |(p, _)| p);
        pose_of(&self.table, self.placed, phase)
    }

    /// The course's own time it is at at world time `t`, and the time at which it is at a stand when it brakes a step
    /// after `t`: what is booked. Both the same for one that stands.
    pub fn span(&self, t: Micros) -> [Micros; 2] {
        let Ok((phase, rate)) = self.table.phase(t) else {
            return [0, 0];
        };
        if let Some(c) = self.table.clock
            && c.to == 0
        {
            let end = c.since.saturating_add(c.over).max(t);
            return [phase, self.table.phase(end).map_or(phase, |(p, _)| p)];
        }
        if rate == 0 && self.table.clock.is_none() {
            return [phase, phase];
        }
        let (then, rate) = (self.table.phase(t.saturating_add(AHEAD))).unwrap_or((phase, rate));
        [phase, then.saturating_add(self.stops(rate))]
    }

    /// How much of the course's own time goes by while it brakes to a stand from `rate` parts per million.
    fn stops(&self, rate: i64) -> Micros {
        let full = i128::from(FULL_RATE);
        (i128::from(self.brakes()) * i128::from(rate) * i128::from(rate) / (2 * full * full)) as i64
    }

    /// What it would book on its way at full speed from the course's own time `phase`: what has to be free before one
    /// that waits goes on.
    pub fn wants(&self, phase: Micros) -> [Micros; 2] {
        [phase, phase.saturating_add(AHEAD + self.stops(FULL_RATE))]
    }

    /// The ground it goes over in a span of the course's own time, both its ends among it.
    pub fn over(&self, [from, to]: [Micros; 2]) -> Swept {
        let one = |t| (t, pose_of(&self.table, self.placed, t));
        let mut poses = vec![one(from)];
        if to > from {
            let on = passing(&self.table, &self.make, self.placed, from);
            poses.extend(on.take_while(|(t, _)| *t < to).filter(|(t, _)| *t > from));
            poses.push(one(to));
        }
        Swept::new(&self.make, &poses)
    }

    /// The course's clock from `t` on for braking to a stand no later than at the course's own time `by` (all it needs
    /// at [`BRAKE`] when that is sooner): how long it takes, µs of the world. 0 where it must stand at once.
    pub fn within(&self, t: Micros, by: Micros) -> Micros {
        let Ok((phase, rate)) = self.table.phase(t) else {
            return 0;
        };
        let gentle = (i128::from(self.brakes()) * i128::from(rate) / i128::from(FULL_RATE)) as i64;
        // A rate falling evenly to nothing goes half as far as it would have.
        let left = i128::from((by - phase).max(0)) * 2 * i128::from(FULL_RATE);
        let hard = left / i128::from(rate.max(1));
        gentle.min(Micros::try_from(hard).unwrap_or(gentle))
    }
}

/// The ground a thing goes over, or stands on: its outline at each of its poses on the way.
#[derive(Clone, Debug)]
pub struct Swept {
    make: Make,
    /// Each pose with the course's own time of it and the thing's axes there.
    poses: Vec<(Micros, Pose, [Xz; 2])>,
    /// The least and the most of the ground about them all.
    pub bounds: [Xz; 2],
}

impl Swept {
    fn new(make: &Make, poses: &[(Micros, Pose)]) -> Swept {
        let r = make.reach();
        let end = |k: usize, by: i64| {
            let all = poses.iter().map(move |(_, p)| p.at[k] + by);
            if by < 0 { all.min() } else { all.max() }.unwrap_or(0)
        };
        Swept {
            bounds: [[end(0, -r), end(1, -r)], [end(0, r), end(1, r)]],
            poses: poses.iter().map(|&(t, p)| (t, p, axes(p.yaw))).collect(),
            make: make.clone(),
        }
    }

    /// The ground a thing that stands at `p` is on.
    pub fn standing(make: &Make, p: Pose) -> Swept {
        Swept::new(make, &[(0, p)])
    }

    /// Each pose, with the course's own time of it.
    pub fn poses(&self) -> impl Iterator<Item = (Micros, Pose)> + '_ {
        self.poses.iter().map(|&(t, p, _)| (t, p))
    }

    /// How far `q` is from `bounds`, µm: no farther than it is from the ground itself.
    fn about(&self, q: Xz) -> i64 {
        let [lo, hi] = self.bounds;
        len([0, 1].map(|k| (lo[k] - q[k]).max(q[k] - hi[k]).max(0)))
    }

    /// Whether `q` is nearer than `room` to it, µm; and if so, how near.
    pub fn nearer(&self, q: Xz, room: i64) -> Option<i64> {
        if self.about(q) >= room {
            return None;
        }
        let off = |(_, p, a): &(Micros, Pose, [Xz; 2])| self.make.off_by(p.at, *a, q);
        self.poses.iter().map(off).min().filter(|d| *d < room)
    }

    /// The course's own time by which the thing must stand not to come nearer than `room` to `q`, µm: that of the last
    /// pose before the first that is nearer. `None` where it comes no nearer.
    pub fn meets(&self, q: Xz, room: i64) -> Option<Micros> {
        if self.about(q) >= room {
            return None;
        }
        let k = (self.poses.iter()).position(|(_, p, a)| self.make.off_by(p.at, *a, q) < room)?;
        Some(self.poses[k.saturating_sub(1)].0)
    }

    /// Whether the walkers' ground, cut round a box that stands on `ring`, would leave the thing no room somewhere on it,
    /// or no place there for one of its riders to step off to.
    pub fn needs(&self, ring: &[Xz; 4]) -> bool {
        self.before(ring).is_some()
    }

    /// The course's own time by which the thing must stand not to need the ground of a box on `ring`
    /// ([`Swept::needs`]), µs: that of the last pose before the first that does. `None` where it needs none of it.
    pub fn before(&self, ring: &[Xz; 4]) -> Option<Micros> {
        let far = self.make.stands.iter().map(|s| len(*s)).max();
        let far = far.unwrap_or(0) + 1_000_000;
        let [lo, hi] = self.bounds;
        let off = |k: usize| {
            let on = ring.iter().map(|p| p[k]);
            on.clone().min() > Some(hi[k] + far) || on.max() < Some(lo[k] - far)
        };
        if off(0) || off(1) {
            return None;
        }
        let body = Size::Standard.radius_mm();
        let all = || self.make.spots.iter().chain(&self.make.stands);
        let on = |(_, p, a): &(Micros, Pose, [Xz; 2])| {
            all().any(|&s| cut_round(ring, put(p.at, *a, s), body))
        };
        let k = self.poses.iter().position(on)?;
        Some(self.poses[k.saturating_sub(1)].0)
    }

    /// Points that cover all of it, and how far about each it reaches at most, µm.
    pub fn points(&self) -> (Vec<Xz>, i64) {
        // Every second pose and the last: the ground between two is within one step of a pose of one of them.
        let last = self.poses.len().saturating_sub(1);
        let some = self.poses.iter().enumerate();
        let some = some.filter(|(k, _)| k % 2 == 0 || *k == last);
        let points = some.flat_map(|(_, &(_, p, a))| {
            let make = &self.make;
            make.spots.iter().map(move |&s| put(p.at, a, s))
        });
        (points.collect(), COVERS + POSES)
    }

    /// Whether the ground about both could meet.
    pub fn beside(&self, other: &Swept) -> bool {
        let ([a, b], [c, d]) = (self.bounds, other.bounds);
        (0..2).all(|k| a[k] <= d[k] && c[k] <= b[k])
    }
}

/// Where a thing on `table` is when `phase` µs of the course's own time have gone.
pub fn pose_of(table: &Table, placed: i64, phase: Micros) -> Pose {
    let (at, yaw) = table.pose(phase);
    Pose {
        at: [at.x, at.z],
        yaw: yaw.unwrap_or(placed),
    }
}

/// One of the guide's squares, and the same with what is to be read next: the least the whole way can be, how far it is.
type Square = (i64, i64);
type Next = Reverse<(i64, i64, Square)>;

/// The squares next to a square.
const ROUND: [Square; 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];

/// How many squares the guide may still read: in all, and before the search lets others have their turn.
struct May {
    left: usize,
    now: usize,
}

/// What the guide says of a square: that; that there is no way there, or none within what it may read; or that it has to
/// read on first, in the next slice.
enum Read<T> {
    Is(T),
    No,
    Later,
}

/// How far each square of the ground about a point is from it, the way the thing's middle can go: read from the point
/// toward where it is asked for, and no farther.
struct Guide {
    to: Xz,
    toward: (i64, i64),
    open: BinaryHeap<Next>,
    best: BTreeMap<Square, i64>,
    done: BTreeMap<Square, i64>,
    /// Whether a square is free, asked once.
    free: BTreeMap<Square, bool>,
    seen: Seen,
}

/// The least way between two squares, all of them free: straight and across.
fn least(a: (i64, i64), b: (i64, i64)) -> i64 {
    let [x, z] = [(a.0 - b.0).abs(), (a.1 - b.1).abs()];
    let (most, least) = (x.max(z), x.min(z));
    (most - least) * 1000 + least * 1414
}

/// How many squares away the nearest one with room for a round as wide as the thing may be from where the thing stands.
fn beyond(make: &Make) -> i64 {
    make.half[0] / SQUARE + 1
}

/// The squares within `n` of one, itself left out, the nearest first.
fn within(n: i64) -> Vec<Square> {
    let mut out: Vec<Square> = (-n..=n)
        .flat_map(|x| (-n..=n).map(move |z| (x, z)))
        .filter(|s| *s != (0, 0))
        .collect();
    out.sort_by_key(|s| (least((0, 0), *s), *s));
    out
}

impl Guide {
    fn new(to: Xz, toward: Xz) -> Guide {
        let mut g = Guide {
            to,
            toward: (0, 0),
            open: BinaryHeap::new(),
            best: BTreeMap::from([((0, 0), 0)]),
            done: BTreeMap::new(),
            free: BTreeMap::new(),
            seen: Seen::default(),
        };
        g.toward = g.square(toward);
        g.open.push(Reverse((least((0, 0), g.toward), 0, (0, 0))));
        g
    }

    fn square(&self, p: Xz) -> (i64, i64) {
        let k = |i: usize| (p[i] - self.to[i] + SQUARE / 2).div_euclid(SQUARE);
        (k(0), k(1))
    }

    fn middle(&self, s: (i64, i64)) -> Xz {
        [self.to[0] + s.0 * SQUARE, self.to[1] + s.1 * SQUARE]
    }

    /// Whether a round as wide as the thing has room at square `s`: it goes along its length, so its width is what its
    /// way needs, however short it is.
    fn free(&mut self, ground: &Ground, make: &Make, s: (i64, i64)) -> bool {
        if let Some(f) = self.free.get(&s) {
            return *f;
        }
        let m = self.middle(s);
        let round = make.half[0] - COVERS;
        let ring = [
            [0, 1],
            [1, 0],
            [0, -1],
            [-1, 0],
            [1, 1],
            [1, -1],
            [-1, 1],
            [-1, -1],
        ];
        let least = make.half[0];
        let seen = &mut self.seen;
        let mut open = |p: Xz| seen.holds(&ground.surface, p) || ground.was_on(p);
        let free = open(m)
            && (ground.about.iter()).all(|(q, r)| len([m[0] - q[0], m[1] - q[1]]) >= r + least)
            && (round <= 0
                || ring.iter().all(|d| {
                    let r = if d[0] != 0 && d[1] != 0 {
                        round * 7 / 10
                    } else {
                        round
                    };
                    open([m[0] + d[0] * r, m[1] + d[1] * r])
                }));
        self.free.insert(s, free);
        free
    }

    /// Reads on until square `s` is reached: how far it is, in thousandths of a square's side.
    fn far(&mut self, ground: &Ground, make: &Make, s: Square, may: &mut May) -> Read<i64> {
        loop {
            if let Some(d) = self.done.get(&s) {
                return Read::Is(*d);
            }
            let Some(&Reverse((_, g, at))) = self.open.peek() else {
                return Read::No;
            };
            if self.done.contains_key(&at) {
                self.open.pop();
                continue;
            }
            if may.left == 0 {
                return Read::No;
            }
            if may.now == 0 {
                return Read::Later;
            }
            may.left -= 1;
            may.now -= 1;
            self.open.pop();
            self.done.insert(at, g);
            // Beside a wall a thing has room as it is turned there and a round has none: from such a point it is read on
            // from the nearest squares that have.
            let wide = at == (0, 0) && !self.free(ground, make, at);
            let round = if wide {
                within(beyond(make))
            } else {
                ROUND.to_vec()
            };
            for (x, z) in round {
                let next = (at.0 + x, at.1 + z);
                let g = g + least((0, 0), (x, z));
                if self.done.contains_key(&next)
                    || self.best.get(&next).is_some_and(|b| *b <= g)
                    || !self.free(ground, make, next)
                {
                    continue;
                }
                self.best.insert(next, g);
                self.open
                    .push(Reverse((g + least(next, self.toward), g, next)));
            }
        }
    }

    /// How far `p` is, µm, by its square or the nearest one beside it that is reached, and that square.
    fn at(&mut self, ground: &Ground, make: &Make, p: Xz, may: &mut May) -> Read<(i64, Square)> {
        let s = self.square(p);
        // A pose with room can lie on a square whose middle has none, or where a round as wide as the thing has none.
        for (x, z) in [(0, 0)].into_iter().chain(within(beyond(make))) {
            let s = (s.0 + x, s.1 + z);
            if s != (0, 0) && !self.free(ground, make, s) {
                continue;
            }
            match self.far(ground, make, s, may) {
                Read::Is(d) => {
                    let m = self.middle(s);
                    return Read::Is((d * (SQUARE / 1000) + len([p[0] - m[0], p[1] - m[1]]), s));
                }
                Read::Later => return Read::Later,
                Read::No => {}
            }
        }
        Read::No
    }

    /// The points down the way from square `s`, 4, 8, 16, 32 and 64 m on, the last first.
    fn ahead(&self, mut s: (i64, i64)) -> Vec<Xz> {
        let mut out = Vec::new();
        let mut gone = 0;
        let mut next = 4_000_000 / SQUARE;
        while let Some(d) = self.done.get(&s) {
            if gone == next {
                out.push(self.middle(s));
                next *= 2;
            }
            if next * SQUARE > 64_000_000 {
                break;
            }
            let down = ROUND
                .iter()
                .map(|(x, z)| (s.0 + x, s.1 + z))
                .filter_map(|n| Some((*self.done.get(&n)?, n)))
                .min();
            match down {
                Some((n, at)) if n < *d => s = at,
                _ => break,
            }
            gone += 1;
        }
        out.reverse();
        out
    }
}

/// A pose a way was tried from: where, how it came there, and how far it has come.
struct Tried {
    pose: Pose,
    from: Option<(usize, Vec<Pose>)>,
    gone: i64,
    back: bool,
}

/// A step from a pose tried, by its number: the poses on, how far it had come with what turning round costs, and whether
/// it goes backward.
type Step = (usize, Vec<Pose>, i64, bool);

/// What a search came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// A way to the point asked for: the poses it goes through, the first where the thing stands.
    Way(Vec<Pose>),
    /// None; and about the nearest place to it that the thing can come to: one it was found a way to, within its own
    /// length of the nearest square of ground that is joined to where it stands. That may be where it stands.
    None(Option<Xz>),
}

/// The search for a way, in slices ([`Seek::go`]).
pub struct Seek {
    pub ground: Ground,
    pub make: Make,
    from: Pose,
    to: Xz,
    guide: Guide,
    may: May,
    tried: Vec<Tried>,
    /// Steps there is room for, in the order they were found, until the guide has said how far their ends are.
    new: VecDeque<Step>,
    open: BinaryHeap<Reverse<(i64, usize)>>,
    been: BTreeMap<(i64, i64, i64), i64>,
    tries: usize,
    /// How many points the lines tried from the last pose asked for.
    points: usize,
    /// Set once no way to the point asked for was found: the search is for the nearest place, and this says so.
    short: bool,
    nearest: Option<(i64, Xz)>,
    /// The ground read from where the thing stands, once nothing is left to try, and what may be read of it.
    out: Option<(Guide, May)>,
}

/// How many squares a slice of the search reads at most for each of its poses.
const SQUARES_A_POSE: usize = 128;

impl Seek {
    pub fn new(ground: Ground, make: Make, from: Pose, to: Xz) -> Seek {
        let mut s = Seek {
            guide: Guide::new(to, from.at),
            ground,
            make,
            from,
            to,
            may: May {
                left: SQUARES_MOST,
                now: 0,
            },
            tried: Vec::new(),
            new: VecDeque::new(),
            open: BinaryHeap::new(),
            been: BTreeMap::new(),
            tries: TRIES_MOST,
            points: 0,
            short: false,
            nearest: None,
            out: None,
        };
        s.tried.push(Tried {
            pose: from,
            from: None,
            gone: 0,
            back: false,
        });
        s.open.push(Reverse((0, 0)));
        s
    }

    /// Goes on by `slice` poses at most, and by [`SQUARES_A_POSE`] squares of the ground for each, or as many points of
    /// it as those have: what it came to, once that is known. Where a slice ends changes nothing of what is found.
    pub fn go(&mut self, slice: usize) -> Option<Found> {
        let mut now = slice * SQUARES_A_POSE;
        for _ in 0..slice {
            if now == 0 {
                return None;
            }
            if self.out.is_some() {
                return self.ended(now);
            }
            self.may.now = now;
            while let Some(new) = self.new.pop_front() {
                if let Err(new) = self.step(new) {
                    self.new.push_front(new);
                    return None;
                }
            }
            let next = self.open.pop().filter(|_| self.tries > 0);
            let Some(Reverse((rest, k))) = next else {
                return self.ended(self.may.now);
            };
            let pose = self.tried[k].pose;
            let way = if self.there(pose) {
                Some(self.way(k, Vec::new()))
            } else {
                let read = (self.guide).at(&self.ground, &self.make, pose.at, &mut self.may);
                match read {
                    Read::Is((far, square)) => self.onward(k, far, square),
                    Read::No => None,
                    Read::Later => {
                        self.open.push(Reverse((rest, k)));
                        return None;
                    }
                }
            };
            self.tries -= 1;
            if let Some(way) = way {
                return Some(if self.short {
                    Found::None(way.last().map(|p| p.at))
                } else {
                    Found::Way(way)
                });
            }
            now = (self.may.now).saturating_sub(std::mem::take(&mut self.points) / 9);
        }
        None
    }

    /// Nothing left to try. The first time it is searched again for the nearest place to the point asked for that is
    /// joined to where the thing stands; that failing too, for the nearest pose the way was tried from. It reads `now`
    /// squares at most before it goes on in the next slice.
    fn ended(&mut self, now: usize) -> Option<Found> {
        let tried = self.nearest.map(|(_, at)| at);
        if self.short {
            return Some(Found::None(tried));
        }
        // From where it stands, square by square toward the point, as far as it goes.
        let (out, may) = self.out.get_or_insert_with(|| {
            let left = SQUARES_MOST / 8;
            (Guide::new(self.from.at, self.to), May { left, now })
        });
        may.now = now;
        let aim = out.toward;
        if let Read::Later = out.far(&self.ground, &self.make, aim, may) {
            return None;
        }
        let near = out
            .done
            .keys()
            .min_by_key(|s| (least(**s, aim), **s))
            .copied();
        let near = near.filter(|s| *s != (0, 0)).map(|s| out.middle(s));
        let Some(near) = near.or(tried) else {
            return Some(Found::None(None));
        };
        *self = Seek::new(self.ground.clone(), self.make.clone(), self.from, near);
        self.short = true;
        self.tries = TRIES_MOST / 4;
        None
    }

    /// Whether the thing standing at `p` has come to the point asked for. The nearest place is only named: it lies
    /// beside what is in the way, where the middle of a long thing may never come, so its own length from there will do.
    fn there(&self, p: Pose) -> bool {
        let near = if self.short { self.make.reach() } else { 0 };
        len([p.at[0] - self.to[0], p.at[1] - self.to[1]]) <= near + SQUARE / 2
    }

    /// Tries on from pose `k`, which is `far` from the point by the guide's `square`: the whole way, when one step from
    /// it ends there.
    fn onward(&mut self, k: usize, far: i64, square: Square) -> Option<Vec<Pose>> {
        let (pose, gone, back) = (self.tried[k].pose, self.tried[k].gone, self.tried[k].back);
        if self.nearest.is_none_or(|(d, _)| far < d) && k > 0 {
            self.nearest = Some((far, pose.at));
        }
        // Straight to the point, turning toward it first; then to places down the guide's way, the farthest first: one
        // that is reached makes the nearer ones needless.
        let mut aims = vec![self.to];
        aims.extend(self.guide.ahead(square));
        for (n, aim) in aims.into_iter().enumerate() {
            let Some(line) = self.toward(pose, aim) else {
                continue;
            };
            if self.goes(pose, &line) {
                if n == 0 {
                    return Some(self.way(k, line));
                }
                self.new.push_back((k, line, gone, false));
                break;
            }
        }
        // A bend either way and a short straight, onward and back.
        for backward in [false, true] {
            for side in [0, -1, 1] {
                let line = self.piece(pose, side, backward);
                if self.goes(pose, &line) {
                    let turned = if backward == back { 0 } else { 2_000_000 };
                    self.new.push_back((k, line, gone + turned, backward));
                }
            }
        }
        None
    }

    /// Whether the thing has room all along `line` from pose `from`. Every pose is read, those far apart first: a long
    /// line that is walled is so found out with few of them.
    fn goes(&mut self, from: Pose, line: &[Pose]) -> bool {
        let (ground, seen) = (&self.ground, &mut self.guide.seen);
        let mut open = |p: Xz| {
            self.points += 1;
            seen.holds(&ground.surface, p) || ground.was_on(p)
        };
        let ends = std::iter::once(&from).chain(line).zip(line);
        let poses: Vec<Pose> = ends.flat_map(|(a, b)| self.make.between(*a, *b)).collect();
        [(16, 16), (4, 16), (1, 4)].into_iter().all(|(by, read)| {
            let mut some = (0..poses.len()).step_by(by);
            some.all(|k| {
                (by < read && k % read == 0) || ground.clear_by(&self.make, poses[k], &mut open)
            })
        })
    }

    /// Notes a step from pose `k` along `line`, unless its end was come to as cheaply before or is on no way; given back
    /// while the guide has not read that far.
    fn step(&mut self, (k, line, gone, back): Step) -> Result<(), Step> {
        let Some(&end) = line.last() else {
            return Ok(());
        };
        let mut at = self.tried[k].pose.at;
        let mut far = 0;
        for p in &line {
            far += len([p.at[0] - at[0], p.at[1] - at[1]]);
            at = p.at;
        }
        // Backward costs three times its way: a driver goes back only where it must.
        let come = gone + if back { 3 * far } else { far };
        let cell = |v: i64| v.div_euclid(SQUARE / 2);
        let key = (
            cell(end.at[0]),
            cell(end.at[1]),
            end.yaw.rem_euclid(360_000) / 15_000,
        );
        if self.been.get(&key).is_some_and(|g| *g <= come) {
            return Ok(());
        }
        let read = (self.guide).at(&self.ground, &self.make, end.at, &mut self.may);
        let rest = match read {
            Read::Is((rest, _)) => rest,
            Read::No => return Ok(()),
            Read::Later => return Err((k, line, gone, back)),
        };
        self.been.insert(key, come);
        self.tried.push(Tried {
            pose: end,
            from: Some((k, line)),
            gone: come,
            back,
        });
        self.open.push(Reverse((come + rest, self.tried.len() - 1)));
        Ok(())
    }

    /// The poses to pose `k`, and `last` on from there.
    fn way(&self, mut k: usize, last: Vec<Pose>) -> Vec<Pose> {
        let mut lines = vec![&last];
        while let Some((from, line)) = &self.tried[k].from {
            lines.push(line);
            k = *from;
        }
        let mut out = vec![self.from];
        out.extend(lines.into_iter().rev().flatten().copied());
        out
    }

    /// `pose` turned by `by` on its turning circle, going forward (or back).
    fn turned(&self, pose: Pose, by: i64, backward: bool) -> Pose {
        let yaw = (pose.yaw + by).rem_euclid(360_000);
        let ([a, _], [b, _]) = (axes(pose.yaw), axes(yaw));
        // Forward with the yaw growing it circles a point off its own +x; else one off its -x.
        let r = if (by > 0) != backward {
            self.make.turn
        } else {
            -self.make.turn
        };
        let on = |k: usize| ((i128::from(a[k] - b[k]) * i128::from(r)) >> 20) as i64;
        Pose {
            at: [pose.at[0] + on(0), pose.at[1] + on(1)],
            yaw,
        }
    }

    /// One step of the search: a bend to a side (or straight on, `side` 0), forward or back.
    fn piece(&self, pose: Pose, side: i64, backward: bool) -> Vec<Pose> {
        if side == 0 {
            let far = (self.make.turn * 2 / 5).max(SQUARE);
            let far = if backward { -far } else { far };
            return vec![Pose {
                at: put(pose.at, axes(pose.yaw), [0, far]),
                yaw: pose.yaw,
            }];
        }
        let half = self.turned(pose, side * PIECE, backward);
        vec![half, self.turned(pose, side * 2 * PIECE, backward)]
    }

    /// The bend from `pose` that brings its front to face `aim`, and the straight there; `None` for a point inside its
    /// turning circle.
    fn toward(&self, pose: Pose, aim: Xz) -> Option<Vec<Pose>> {
        // Which side the point lies of the front, seen from pose `p`: +, its own +x; 0, straight on.
        let side = |p: Pose| {
            let [right, ahead] = axes(p.yaw);
            let d = [aim[0] - p.at[0], aim[1] - p.at[1]];
            let dot =
                |a: Xz| i128::from(a[0]) * i128::from(d[0]) + i128::from(a[1]) * i128::from(d[1]);
            (dot(right), dot(ahead))
        };
        let (off, on) = side(pose);
        let mut line = Vec::new();
        let mut end = pose;
        // Off by less than a thousandth of the way it is straight on.
        if on <= 0 || off.abs() * 1000 > on {
            let to = if off >= 0 { 1 } else { -1 };
            let past = |by: i64| {
                let (off, on) = side(self.turned(pose, to * by, false));
                off * i128::from(to) <= 0 && on > 0
            };
            let mut hi = (1..=32).map(|k| k * PIECE).find(|by| past(*by))?;
            let mut lo = hi - PIECE;
            line.extend(
                (1..)
                    .map(|k| k * PIECE)
                    .take_while(|by| *by <= lo)
                    .map(|by| self.turned(pose, to * by, false)),
            );
            while hi - lo > 1 {
                let mid = (lo + hi) / 2;
                if past(mid) { hi = mid } else { lo = mid }
            }
            end = self.turned(pose, to * hi, false);
            line.push(end);
        }
        if end.at != aim {
            line.push(Pose {
                at: aim,
                yaw: end.yaw,
            });
        }
        Some(line)
    }
}

/// The course that goes the way `poses` once from world time `t0`, over the heights `y` gives, from a stand to a stand:
/// no faster than `make` goes, slower in its bends and backwards, slowed and sped up at [`BRAKE`]. `way-too-short` for
/// a way that goes nowhere.
pub fn course(
    poses: &[Pose],
    make: &Make,
    y: impl Fn(Xz) -> i64,
    t0: Micros,
) -> Result<Course, Refusal> {
    let none = || Refusal {
        name: "way-too-short",
        detail: "it stands there already".into(),
    };
    // Pieces of a metre at most: where each ends, how fast it may go, and whether it goes backward.
    let mut ends: Vec<Pose> = vec![*poses.first().ok_or_else(none)?];
    let mut most: Vec<(i64, bool)> = Vec::new();
    for w in poses.windows(2) {
        let [a, b] = [w[0], w[1]];
        let d = [b.at[0] - a.at[0], b.at[1] - a.at[1]];
        let far = len(d);
        if far == 0 {
            continue;
        }
        let by = turn(a.yaw, b.yaw);
        let ahead = axes(a.yaw)[1];
        let back =
            i128::from(ahead[0]) * i128::from(d[0]) + i128::from(ahead[1]) * i128::from(d[1]) < 0;
        let mut cap = if back {
            BACKING.min(make.speed)
        } else {
            make.speed
        };
        if by != 0 {
            // The bend's radius is its way over its turn: v² = a·r.
            let v2 =
                i128::from(SIDEWAYS) * i128::from(far) * 57_295_780 / (i128::from(by.abs()) * 1000);
            cap = cap.min(v2.isqrt() as i64).max(CREEP.min(make.speed));
        }
        let n = (far + 999_999) / 1_000_000;
        for k in 1..=n {
            let part = |a: i64, d: i64| a + (i128::from(d) * i128::from(k) / i128::from(n)) as i64;
            ends.push(Pose {
                at: [part(a.at[0], d[0]), part(a.at[1], d[1])],
                yaw: part(a.yaw, by).rem_euclid(360_000),
            });
            most.push((cap, back));
        }
    }
    if most.is_empty() {
        return Err(none());
    }
    // The speed at each end: a stand at the first and the last and where it changes between forward and back, and
    // nowhere more than braking from there or speeding up to there allows.
    let mut at: Vec<i64> = vec![0; ends.len()];
    for k in 1..most.len() {
        if most[k - 1].1 == most[k].1 {
            at[k] = most[k - 1].0.min(most[k].0);
        }
    }
    let far: Vec<i64> = ends
        .windows(2)
        .map(|w| len([w[1].at[0] - w[0].at[0], w[1].at[1] - w[0].at[1]]))
        .collect();
    let up = |v: i64, d: i64| (sq(v) + 2 * i128::from(BRAKE) * i128::from(d)).isqrt() as i64;
    for k in 1..at.len() {
        at[k] = at[k].min(up(at[k - 1], far[k - 1]));
    }
    for k in (0..at.len() - 1).rev() {
        at[k] = at[k].min(up(at[k + 1], far[k]));
    }
    let paces: Vec<i64> = (0..most.len())
        .map(|k| ((at[k] + at[k + 1]) / 2).clamp(CREEP.min(make.speed), most[k].0))
        .collect();
    let heights: Vec<i64> = ends.iter().map(|p| y(p.at)).collect();
    // Pieces that go on as the one before did are one.
    let mut keep = vec![0];
    for k in 1..most.len() {
        let from = *keep.last().unwrap_or(&0);
        let same = paces[k] == paces[from]
            && ends[from].yaw == ends[k + 1].yaw
            && (from..=k).all(|j| ends[j].yaw == ends[from].yaw)
            && (from + 1..=k).all(|j| {
                let n = (k + 1 - from) as i64;
                let level =
                    heights[from] + (heights[k + 1] - heights[from]) * (j - from) as i64 / n;
                (heights[j] - level).abs() <= 20_000
            });
        if !same {
            keep.push(k);
        }
    }
    keep.push(most.len());
    let mut c = Course {
        stations: keep
            .iter()
            .map(|&k| Station {
                at: Vec3::new(ends[k].at[0], heights[k], ends[k].at[1]),
                dwell: 0,
            })
            .collect(),
        shape: Shape::Once,
        speed: make.speed,
        t0,
        within: Micros::MAX / 8,
        going: Going {
            ways: keep
                .iter()
                .map(|&k| Way {
                    yaw: ends[k].yaw,
                    pace: paces[k.min(paces.len() - 1)],
                })
                .collect(),
            clock: None,
        },
    };
    c.within = c.load()?.legs.last().map_or(1, |l| l.start.max(1));
    Ok(c)
}

#[cfg(test)]
mod tests;
