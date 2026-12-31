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
//! - **Room for each other** ([`Parked`]). Where a steer lets it stand at another place near the point ([`Search::near`]),
//!   it comes to one that leaves whatever stands or comes to stand there its own room, each with its riders beside it.
//! - **Level enough** ([`SLOPE`], [`EDGE`]), over its own length and width.
//! - **The way** ([`Seek`]). Bends no tighter than its turning circle, and wider for its speed where there is room, and
//!   straights, backing where it must, searched in slices off the clock along a line over the open ground. There is said to be no way only where the ground does not join
//!   the two; then the nearest it can come to is found and said.
//! - **Roads** ([`Search`]). Where the ground has ways that say they are roads it goes by them, on the side they say.
//! - **The course** ([`course`]): the way with its headings and its paces, from a stand to a stand, slower in a bend
//!   ([`BRAKE`], [`SIDEWAYS`]).
//!
//! Integers only (µm, µs, millidegrees), so every machine finds the same way.

use std::sync::Arc;

use replica::effects::Refusal;
use replica::kinds::sizes::Size;
use replica::pose::{Quat, Vec3};
use replica::schedule::course::{Course, FULL_RATE, Going, Shape, Station, Table, Way, turn};
use replica::time::Micros;

use crate::ground::scene::{Solid, Terrain, Xz};
use crate::ground::{CUT_ROOM, cut_round};
use crate::mover::Surface;

/// How a driven thing slows and speeds up, µm/s²: gently, as a careful driver does.
pub const BRAKE: i64 = 1_500_000;
/// The fastest a driven thing goes, µm/s, and the widest circle one turns on, µm: 30 m/s and 1 km, as an entry may say at
/// most (`tools/entry/format.mjs`). One kept from before that says more goes by these.
pub const FASTEST: i64 = 30_000_000;
pub const WIDEST: i64 = 1_000_000_000;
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
/// How far a body keeps from a box, µm.
const BODY: i64 = Size::Standard.radius_mm() * 1000;
/// How far from a thing's own boxes the ground cut round them reaches at most, µm: the corners of that cut are less than
/// a tenth farther off than its sides.
const CUT: i64 = (Size::Standard.radius_mm() + CUT_ROOM + 1) * 1100;
/// Twice how near its origin comes to the point it is steered to, µm; and its shortest step straight on.
const SQUARE: i64 = 500_000;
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
    /// `turn` (its own length where its entry says none), no wider than [`WIDEST`], and goes no faster than [`FASTEST`],
    /// whatever its entry says. `None` for a thing with no boxes or no speed.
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
            turn: turn.unwrap_or(2 * half[1]).clamp(SQUARE, WIDEST),
            speed: speed.min(FASTEST),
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

    /// Whether the line `e` comes within a millimetre of the box round its [`Make::spots`] where it stands at `p`.
    fn meets(&self, p: Pose, axes: [Xz; 2], e: &[Xz; 2]) -> bool {
        let [a, b] = e.map(|q| {
            let d = [q[0] - p.at[0], q[1] - p.at[1]];
            [0, 1].map(|k| ((axes[k][0] * d[0] + axes[k][1] * d[1]) >> 20) - self.middle[k])
        });
        let half = self.half.map(|h| h + 1_000);
        if (0..2).any(|k| a[k].min(b[k]) > half[k] || a[k].max(b[k]) < -half[k]) {
            return false;
        }
        let [ax, az, bx, bz] = [a[0], a[1], b[0], b[1]].map(i128::from);
        let far = i128::from(half[0]) * (bz - az).abs() + i128::from(half[1]) * (bx - ax).abs();
        (ax * bz - az * bx).abs() <= far
    }

    /// Where its middle is when it stands at `p`.
    fn mid(&self, p: Pose) -> Xz {
        put(p.at, axes(p.yaw), self.middle)
    }

    /// How wide a straight way between two walls has to be for it, µm: for all of it, and beside it for each rider to step
    /// off to.
    pub fn lane(&self) -> i64 {
        let across = || self.spots.iter().chain(&self.stands).map(|s| s[0]);
        let wide = across().max().zip(across().min()).map_or(0, |(a, b)| a - b);
        wide + 2 * (Size::Standard.radius_mm() + CUT_ROOM) * 1000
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

/// A thing that stands at a place or is on its way to stand there, and is on no map of it: whatever else comes to stand
/// leaves it room there. What only goes by that place is in nobody's way by this, before it stands or after.
#[derive(Clone, Debug)]
pub struct Parked {
    pub make: Make,
    pub at: Pose,
}

impl Parked {
    /// Whether a thing of `make` that stands at `p` leaves this one room and has room beside it, `more` µm besides: once
    /// the walkers' ground is cut round either, all of the other and its riders' places beside it are on that ground, so
    /// everybody can get out and each can move off.
    pub fn leaves(&self, make: &Make, p: Pose, more: i64) -> bool {
        let far = |m: &Make| {
            let stands = m.stands.iter().map(|s| len(*s)).max();
            m.reach().max(stands.unwrap_or(0))
        };
        let room = CUT + more;
        let off = len([0, 1].map(|k| p.at[k] - self.at.at[k]));
        if off >= far(make) + far(&self.make) + room {
            return true;
        }
        let free = |(one, at): (&Make, Pose), (other, there): (&Make, Pose)| {
            let axes = axes(at.yaw);
            let mut points = one.spots.iter().chain(&one.stands);
            points.all(|&s| other.off(there, put(at.at, axes, s)) >= room)
        };
        let (new, this) = ((make, p), (&self.make, self.at));
        free(new, this) && free(this, new)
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
    /// The ways on it that are roads ([`Search`]).
    pub roads: Arc<[Road]>,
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
        let body = Size::Standard.radius_mm();
        self.surface.holds(p)
            || (self.own.iter().any(|r| cut_round(r, p, body))
                && self.near.iter().all(|s| off_ring(&s.ring, p) >= BODY))
    }

    /// Whether what the thing's own boxes cut out of the walkers' ground may come within `by` of `p`. There a body may
    /// stand off that ground too, and nothing in it says where that ends: each point has to be asked ([`Ground::open`]).
    fn own_near(&self, p: Xz, by: i64) -> bool {
        self.own.iter().any(|r| off_ring(r, p) <= CUT + by)
    }

    /// The ground's height at `p`, µm.
    pub fn height(&self, p: Xz) -> i64 {
        let h = self.tops.as_ref().and_then(|t| t.height_at(p[0], p[1]));
        h.unwrap_or(0)
    }

    /// Whether the thing can stand at `p`: there is room for all of it and beside it for each rider that steps off, and
    /// the ground under it is level enough.
    pub fn clear(&self, make: &Make, p: Pose) -> bool {
        let axes = axes(p.yaw);
        let open = |q| self.open(q);
        self.apart(make, p) && self.room(make, p, axes, open) && self.level(make, p, axes)
    }

    /// Of what stands about on no map, all that comes within `by` of `p`, and little that does not: told by its place
    /// alone, so what is farther off is never measured. A thing on its way is there with a thousand points and more.
    fn about_near(&self, p: Xz, by: i64) -> impl Iterator<Item = (Xz, i64)> + '_ {
        let near = move |(q, r): &(Xz, i64)| (0..2).all(|k| (p[k] - q[k]).abs() < r + by);
        self.about.iter().copied().filter(near)
    }

    /// Whether it keeps off all that stands about on the ground and is on no map.
    fn apart(&self, make: &Make, p: Pose) -> bool {
        // A millimetre more than its farthest corner, for what its axes are rounded by.
        let mut near = self.about_near(p.at, make.reach() + 1_000);
        near.all(|(q, r)| make.off(p, q) >= r)
    }

    /// Whether the walkers' ground has room for it, and for those who step off it, where `open` says whether a body could
    /// stand at a point ([`Ground::open`]). They are asked first: they are few, and stand farthest out.
    fn room(&self, make: &Make, p: Pose, axes: [Xz; 2], mut open: impl FnMut(Xz) -> bool) -> bool {
        self.beside(make, p, axes, &mut open)
            && (make.spots.iter()).all(|&s| open(put(p.at, axes, s)))
    }

    /// Whether it has room beside it for those who step off it.
    fn beside(
        &self,
        make: &Make,
        p: Pose,
        axes: [Xz; 2],
        mut open: impl FnMut(Xz) -> bool,
    ) -> bool {
        let near = |(q, r): (Xz, i64)| len([p.at[0] - q[0], p.at[1] - q[1]]) <= r;
        self.from.is_some_and(near) || (make.stands.iter()).all(|&s| open(put(p.at, axes, s)))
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
        let at =
            move |k: i64| leg.start + (i128::from(leg.dur) * i128::from(k) / i128::from(n)) as i64;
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
pub const AHEAD: Micros = 2 * STEP;

impl Moving {
    /// The time the thing takes to brake from its full speed to a stand, or to come up to it, µs.
    pub fn brakes(&self) -> Micros {
        self.make.speed * 1_000_000 / BRAKE
    }

    /// How much later than by its course's own time it is anywhere at most, from world time `t` on, while it still comes up
    /// to its full speed, µs.
    pub fn late(&self, t: Micros) -> Micros {
        let up = self.table.clock.filter(|k| k.to > 0);
        up.map_or(0, |k| (k.since.saturating_add(k.over) - t).max(0) / 2)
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
#[derive(Clone, Debug, PartialEq)]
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

    /// The ground a thing goes over that is drawn straight from `from` to `to` and turned the shorter way on it: all but
    /// where it stands before, no two poses farther apart than [`POSES`].
    pub fn drawn(make: &Make, from: Pose, to: Pose) -> Swept {
        let by = turn(from.yaw, to.yaw);
        let on = [0, 1].map(|k| to.at[k] - from.at[k]);
        let goes = len(on)
            + (i128::from(make.reach()) * i128::from(by.abs()) * 17_454 / 1_000_000_000) as i64;
        let n = goes / POSES + 1;
        let part = |d: i64, k: i64| (i128::from(d) * i128::from(k) / i128::from(n)) as i64;
        let poses = (1..=n).map(|k| {
            let at = [0, 1].map(|i| from.at[i] + part(on[i], k));
            let yaw = from.yaw + part(by, k);
            (k, Pose { at, yaw })
        });
        Swept::new(make, &poses.collect::<Vec<_>>())
    }

    /// What goes over it.
    pub fn make(&self) -> &Make {
        &self.make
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

/// The last time of `poses` that the thing is within `room` of `q`, µm, the first time it comes by; none where it does not.
pub fn while_near(
    make: &Make,
    poses: impl Iterator<Item = (Micros, Pose)>,
    q: Xz,
    room: i64,
) -> Option<Micros> {
    let near = |(_, p): &(Micros, Pose)| make.off(*p, q) <= room;
    let by = poses.skip_while(|p| !near(p)).take_while(near);
    by.last().map(|(t, _)| t)
}

/// Where a thing on `table` is when `phase` µs of the course's own time have gone.
pub fn pose_of(table: &Table, placed: i64, phase: Micros) -> Pose {
    let (at, yaw) = table.pose(phase);
    Pose {
        at: [at.x, at.z],
        yaw: yaw.unwrap_or(placed),
    }
}

/// What a search came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// A way to the point asked for: the poses it goes through, the first where the thing stands.
    Way(Vec<Pose>),
    /// None; and a place the thing can come to, the nearest to the point that a way was found to: within its own length
    /// of the nearest ground read that is joined to where it stands. That may be where it stands. No place: not one step
    /// from where it stands has room.
    None(Option<Xz>),
    /// None within what one search may read and try, so there may be one all the same; and a place on the ground read
    /// that the thing can come to, the nearest it was found a way to.
    Unsure(Option<Xz>),
    /// It has no room at the point itself, whichever way it faces ([`Stand`]); and the nearest place where it has. No way
    /// was looked for, to either.
    Full(Xz),
    /// It would have room at the point but for what stands or comes to stand there before it ([`Parked`]), and no other
    /// place as near as the steer allows will do; and the nearest where it has room, if there is one close by: farther
    /// off, or behind a wall or on a road, where it is not stood unasked.
    Taken(Option<Xz>),
    /// The same, there being such places and no way to any that was tried; and the nearest to the point that a way was
    /// found to, where it has room beside all that.
    Kept(Xz),
}

mod blocks;
#[cfg(test)]
mod judge;
mod seek;
mod ways;
pub use seek::{Room, Seek, Stand};
pub use ways::{Road, Search};

/// The course that goes the way `poses` once from world time `t0`, over the heights `y` gives, from a stand to a stand:
/// no faster than `make` goes, slower in its bends and backwards, slowed and sped up at [`BRAKE`]. `way-too-short` for
/// a way that goes nowhere.
pub fn course(
    poses: &[Pose],
    make: &Make,
    y: impl Fn(Xz) -> i64,
    t0: Micros,
) -> Result<Course, Refusal> {
    let (stations, ways) = laid(poses, make, y, 0).ok_or_else(|| Refusal {
        name: "way-too-short",
        detail: "it stands there already".into(),
    })?;
    timed(Course {
        stations,
        shape: Shape::Once,
        speed: make.speed,
        t0,
        within: 0,
        going: Going { ways, clock: None },
    })
}

/// `c`, run once, with the time it comes to its end as the one within which it always stops.
fn timed(mut c: Course) -> Result<Course, Refusal> {
    c.within = Micros::MAX / 8;
    c.within = c.load()?.legs.last().map_or(1, |l| l.start.max(1));
    Ok(c)
}

/// `course`, on `table`, with `poses` laid on from its end: a thing under way on it then goes on there without a stand.
/// What it goes of it up to the course's own time `by` stays as it is, with its times and its clock; from its first station
/// after that it goes as if both ways had been one from the start. `None` where it ends before that, and where `poses` do
/// not begin at its end.
pub fn join(
    course: &Course,
    table: &Table,
    by: Micros,
    poses: &[Pose],
    make: &Make,
    y: impl Fn(Xz) -> i64,
) -> Option<Course> {
    let (ways, n) = (&course.going.ways, course.stations.len());
    // One leg a station, the stand at its end among them: so is every course laid here.
    if course.shape != Shape::Once || ways.len() != n || table.legs.len() != n {
        return None;
    }
    let k = table.legs.iter().position(|l| l.start >= by.max(1))?;
    let pose = |k: usize| Pose {
        at: [course.stations[k].at.x, course.stations[k].at.z],
        yaw: ways[k].yaw,
    };
    if k + 1 >= n || *poses.first()? != pose(n - 1) {
        return None;
    }
    let rest: Vec<Pose> = (k..n - 1).map(pose).chain(poses.iter().copied()).collect();
    let (on, paced) = laid(&rest, make, y, ways[k - 1].pace.min(ways[k].pace))?;
    let mut c = course.clone();
    c.stations.truncate(k);
    c.stations.extend(on);
    c.going.ways.truncate(k);
    c.going.ways.extend(paced);
    timed(c).ok()
}

/// Whether `to` lies onward of a thing that stands at `p`: at most 120 degrees off its front.
pub fn onward(p: Pose, to: Xz) -> bool {
    let [_, ahead] = axes(p.yaw);
    let d = [to[0] - p.at[0], to[1] - p.at[1]];
    let on = i128::from(ahead[0]) * i128::from(d[0]) + i128::from(ahead[1]) * i128::from(d[1]);
    2 * on >= -i128::from(ONE) * i128::from(len(d))
}

/// `course`, on `table`, without the legs that were over by world time `t`, so that one that is joined again and again does
/// not grow: from `t` on it is at the same places at the same times. All of it while its clock does not run as the
/// world's.
pub fn since(course: &Course, table: &Table, t: Micros) -> Course {
    let clock = course.going.clock;
    let runs = clock.is_none_or(|k| k.to == FULL_RATE && t >= k.since.saturating_add(k.over));
    let (Ok((phase, _)), true) = (table.phase(t), runs) else {
        return course.clone();
    };
    let k = table.legs.partition_point(|l| l.start <= phase) - 1;
    let whole = course.shape == Shape::Once
        && table.legs.len() == course.stations.len()
        && course.going.ways.len() == course.stations.len();
    if !whole || k == 0 || k + 1 >= course.stations.len() {
        return course.clone();
    }
    let mut c = course.clone();
    c.stations.drain(..k);
    c.going.ways.drain(..k);
    c.going.clock = None;
    c.t0 = t - (phase - table.legs[k].start);
    timed(c).unwrap_or_else(|_| course.clone())
}

/// The stations of the way `poses`, over the heights `y` gives, and how it goes from each: from the speed `from`, µm/s, to
/// a stand. `None` for a way that goes nowhere, and for one on which it would have to brake harder than at [`BRAKE`].
fn laid(
    poses: &[Pose],
    make: &Make,
    y: impl Fn(Xz) -> i64,
    from: i64,
) -> Option<(Vec<Station>, Vec<Way>)> {
    // Pieces of a metre at most: where each ends, how fast it may go, and whether it goes backward.
    let mut ends: Vec<Pose> = vec![*poses.first()?];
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
        return None;
    }
    // The speed at each end: `from` at the first, a stand at the last and where it changes between forward and back, and
    // nowhere more than braking from there or speeding up to there allows.
    let mut at: Vec<i64> = vec![0; ends.len()];
    at[0] = from;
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
    // Between two pieces it slows down by no more than over one of them.
    if up(at[0], 1_000_000) < from {
        return None;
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
    let stations = keep.iter().map(|&k| Station {
        at: Vec3::new(ends[k].at[0], heights[k], ends[k].at[1]),
        dwell: 0,
    });
    let ways = keep.iter().map(|&k| Way {
        yaw: ends[k].yaw,
        pace: paces[k.min(paces.len() - 1)],
    });
    Some((stations.collect(), ways.collect()))
}

#[cfg(test)]
mod tests;
