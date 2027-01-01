//! A moving node's track (Engine v2 N12, #2737; moved here from `sim::courses` by E7, #2756): the formula the node
//! stores as data and every copy reads, so the world, the client and the page compute the same positions and the
//! same timetable from it. Nothing is stepped or written per tick, and no timetable is stored: [`Table::next`] reads
//! the next stops from the formula.
//!
//! - **The formula.** A [`Course`] is a list of stations (a point in the parent's frame, µm, and a dwell, µs: a
//!   stop dwells, a waypoint does not), a shape (a loop, or a line there and back), a speed and a start time. Loaded
//!   ([`Course::load`]) it is a fixed [`Table`] of legs, each a dwell or a straight move, with whole-microsecond
//!   durations. The node's position at world time `t` is read from the table by integer interpolation, one rounding
//!   per number (T4 rule 3). Orientation is constant (T4 rule 8), but for a course that says its headings; no platform
//!   `sin` or `cos` is used.
//! - **Headings and paces** (#4932). A course may say, for each station, the heading the frame has there and the speed of
//!   the leg that leaves it ([`Way`], [`Going::ways`]): a thing driven over the ground turns as it goes, slows before a
//!   bend and comes to a stand. Between two stations the heading turns evenly, the shorter way round; two stations at one
//!   point with two headings are a turn on the spot, at [`TURN_RATE`]. A course that says none keeps the heading its
//!   node was placed with and goes at its one speed, as every course did before.
//! - **Its own clock** (#4932). A course may say how its own time runs against the world's ([`Clock`], [`Going::clock`]):
//!   slowed to a stand, the frame brakes and waits on its way; run up again, it goes on from there. One entry to brake
//!   and one to go on, none between ([`Course::clocked`]). A frame that waits between its stations is at no stop.
//! - **Stops.** A loaded track states the time within which a stop is always reached (`within`); a table with a gap
//!   between stops longer than that, or with no stop, is refused at load as `track-no-stop-within`.
//! - **Once** (#3603): a track run through its stations one time, after which the frame stands at its last station
//!   for good: a punt rowed to where a rider steered it, or back to its bank. Its last station is a stop that never
//!   ends.
//! - **Stored** as the node's field [`super::F_COURSE`]: `{1: [[[x, y, z], dwell], ...], 2: shape (1 a loop, 2 there
//!   and back, 3 once), 3: speed µm/s, 4: start µs, 5: within µs}` ([`Course::to_value`], [`Course::read`]), and
//!   what it says of its going: `6: [[yaw mdeg, µm/s], ...]`, one a station, `7: [since µs, phase µs, from ppm, to ppm,
//!   over µs]`, its clock. A course that says either has its shape written as 4, 5 or 6 for 1, 2 or 3, so a reader from
//!   before them refuses it and leaves its node standing where it was placed, its seats there; it would else run it
//!   unturned at one speed, through what the frame waits for.
//! - **A node's place at a time** ([`place_at`], #3603): where its course has it at world time `t`, else where it
//!   was placed. The world and the page (the replica's WASM `courseAt`) read it with the same code.

use crate::effects::Refusal;
use crate::encode::Value;
use crate::ids::Id;
use crate::pose::{Frame, Movable, Owner, Pose, Quat, Support, Track, Vec3};
use crate::sky::{as_int, int};
use crate::time::Micros;
use std::collections::BTreeMap;

type R<T> = Result<T, Refusal>;

fn refuse<T>(name: &'static str, detail: impl Into<String>) -> R<T> {
    Err(Refusal {
        name,
        detail: detail.into(),
    })
}

const MICRO: i128 = 1_000_000;

/// `n / d`, halves away from zero (T4 rule 3); `d` is positive.
fn div_round(n: i128, d: i128) -> i128 {
    if n >= 0 {
        (n + d / 2) / d
    } else {
        -((-n + d / 2) / d)
    }
}

/// A point of a track: where it is in the parent's frame (µm), and how long the frame stands there (µs). A station
/// with a dwell is a stop; one without is a waypoint the frame passes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Station {
    pub at: Vec3,
    pub dwell: Micros,
}

/// How a course that says its headings goes from a station (#4932): the heading the frame has there, the yaw its front
/// (+z) is turned to about +y in its parent's frame (millidegrees, as [`Quat::from_yaw_mdeg`] takes it), and the speed of
/// the leg that leaves it, µm a second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Way {
    pub yaw: i64,
    pub pace: i64,
}

/// How fast a frame turns on the spot, between two stations at one point with two headings, millidegrees a second.
pub const TURN_RATE: i64 = 90_000;

/// A course's own clock (#4932): from world time `since`, when `phase` of its own time had gone, its time runs at `from`
/// parts per million of the world's, changing evenly to `to` parts within `over` and staying there. Before `since` it
/// ran at `from`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clock {
    pub since: Micros,
    pub phase: Micros,
    pub from: i64,
    pub to: i64,
    pub over: Micros,
}

/// A clock that runs as the world's does, parts per million.
pub const FULL_RATE: i64 = 1_000_000;

impl Clock {
    /// The course's own time gone and its rate, `d` µs of world time after `since`.
    fn read(&self, d: i128) -> (i128, i64) {
        let [from, to, over] = [self.from, self.to, self.over].map(i128::from);
        let (gone, rate) = if d < 0 {
            (div_round(from * d, MICRO), from)
        } else if d < over {
            let gone = (2 * from * over + (to - from) * d) * d;
            (
                div_round(gone, 2 * over * MICRO),
                from + div_round((to - from) * d, over),
            )
        } else {
            let slowed = div_round((from + to) * over, 2 * MICRO);
            (slowed + div_round(to * (d - over), MICRO), to)
        };
        // Between two rates of at most a million: the cast cannot fail.
        (i128::from(self.phase) + gone, rate as i64)
    }
}

/// What a course says of its going beyond its stations and its one speed (#4932); nothing, on a course that runs as
/// every one did before.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Going {
    /// One a station where the course says its headings and paces; empty where it keeps its node's heading and its speed.
    pub ways: Vec<Way>,
    /// Its own clock; without one its time is the world's from `t0`.
    pub clock: Option<Clock>,
}

/// What the stored number of a shape has added on a course that says its going ([`Course::to_value`]).
const SAYS_GOING: u64 = 3;

/// A full turn, millidegrees.
const FULL: i64 = 360_000;

/// The turn from yaw `a` to yaw `b` the shorter way round, millidegrees, over -180,000 to 180,000 (a half turn: +).
pub fn turn(a: i64, b: i64) -> i64 {
    let d = (b.rem_euclid(FULL) - a.rem_euclid(FULL)).rem_euclid(FULL);
    if d > FULL / 2 { d - FULL } else { d }
}

/// How the stations are run: in a loop (the last back to the first), along a line and back again (the end
/// stations dwell once a turn, the others once each way), or once through, standing at the last for good.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Loop,
    ThereAndBack,
    Once,
}

/// How long a [`Shape::Once`] track's last stop lasts, µs: for good, as far as any world time reaches.
const FOR_GOOD: Micros = Micros::MAX / 4;

/// A track as the moving node stores it: data, read by its formula, never stepped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Course {
    pub stations: Vec<Station>,
    pub shape: Shape,
    /// Speed between stations, µm a second.
    pub speed: i64,
    /// World time the first station's dwell begins, µs.
    pub t0: Micros,
    /// The time within which a stop is always reached, µs: what the track states and its load checks.
    pub within: Micros,
    pub going: Going,
}

/// One leg of a loaded track: from `from` to `to` (equal for a dwell), starting `start` µs into the lap and lasting
/// `dur` µs; a dwell names its station.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Leg {
    pub from: Vec3,
    pub to: Vec3,
    pub start: Micros,
    pub dur: Micros,
    pub stop: Option<usize>,
    /// The headings it starts and ends with, millidegrees, on a course that says them.
    pub yaw: Option<(i64, i64)>,
}

/// A loaded track: the fixed table of legs one lap runs, its period and its start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    pub legs: Vec<Leg>,
    pub period: Micros,
    pub t0: Micros,
    pub clock: Option<Clock>,
}

/// Where the frame stands while it dwells: the station, and the time left of the dwell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stopped {
    pub station: usize,
    pub left: Micros,
}

impl Table {
    /// The station, and its place, where a track run once comes to stand for good; none for one that goes on and on.
    pub fn ends(&self) -> Option<(usize, Vec3)> {
        let last = self.legs.last().filter(|l| l.dur == FOR_GOOD)?;
        last.stop.map(|station| (station, last.from))
    }
}

impl Course {
    /// The fixed table, checked: at least two stations and a positive speed (`track-malformed`), and a stop
    /// reached from any time within `within` (`track-no-stop-within`). A course that says its headings says one for each
    /// station, each with a positive speed; its clock never runs backward or faster than the world's.
    pub fn load(&self) -> R<Table> {
        let n = self.stations.len();
        if n < 2 || self.speed <= 0 || self.stations.iter().any(|s| s.dwell < 0) {
            return refuse(
                "track-malformed",
                format!(
                    "{n} stations at {} um/s: a track needs two and a speed",
                    self.speed
                ),
            );
        }
        let Going { ways, clock } = &self.going;
        if !ways.is_empty() && (ways.len() != n || ways.iter().any(|w| w.pace <= 0)) {
            return refuse(
                "track-malformed",
                format!(
                    "{} headings for {n} stations: one a station, each with a speed",
                    ways.len()
                ),
            );
        }
        if let Some(c) = clock
            && (c.phase < 0
                || c.over < 0
                || [c.from, c.to].iter().any(|r| !(0..=FULL_RATE).contains(r)))
        {
            return refuse("track-malformed", format!("a clock that cannot be: {c:?}"));
        }
        let order: Vec<usize> = match self.shape {
            Shape::Loop => (0..n).collect(),
            Shape::ThereAndBack => (0..n).chain((1..n - 1).rev()).collect(),
            Shape::Once => (0..n).collect(),
        };
        let mut legs = Vec::new();
        let mut at: Micros = 0;
        for (k, &i) in order.iter().enumerate() {
            let s = self.stations[i];
            let way = ways.get(i).copied();
            let still = way.map(|w| (w.yaw, w.yaw));
            if self.shape == Shape::Once && k + 1 == order.len() {
                // The last station of a track run once: a stop that never ends.
                legs.push(Leg {
                    from: s.at,
                    to: s.at,
                    start: at,
                    dur: FOR_GOOD,
                    stop: Some(i),
                    yaw: still,
                });
                at += FOR_GOOD;
                break;
            }
            if s.dwell > 0 {
                legs.push(Leg {
                    from: s.at,
                    to: s.at,
                    start: at,
                    dur: s.dwell,
                    stop: Some(i),
                    yaw: still,
                });
                at += s.dwell;
            }
            let j = order[(k + 1) % order.len()];
            let next = self.stations[j].at;
            let yaw = way.zip(ways.get(j)).map(|(a, b)| (a.yaw, b.yaw));
            let d = [next.x - s.at.x, next.y - s.at.y, next.z - s.at.z].map(i128::from);
            let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).isqrt();
            // A turn on the spot takes the time of its angle; two stations alike are one.
            let (far, speed) = if len == 0 {
                let angle = yaw.map_or(0, |(a, b)| turn(a, b).abs());
                (i128::from(angle), i128::from(TURN_RATE))
            } else {
                (len, i128::from(way.map_or(self.speed, |w| w.pace)))
            };
            if far == 0 {
                continue;
            }
            // Whole microseconds, rounded up: the frame never goes faster than its speed.
            let dur = Micros::try_from((far * MICRO + speed - 1) / speed).map_err(|_| Refusal {
                name: "track-malformed",
                detail: "a leg too long".into(),
            })?;
            legs.push(Leg {
                from: s.at,
                to: next,
                start: at,
                dur,
                stop: None,
                yaw,
            });
            at += dur;
        }
        let table = Table {
            legs,
            period: at,
            t0: self.t0,
            clock: *clock,
        };
        let longest = table.longest_without_stop();
        match longest {
            Some(gap) if gap <= self.within => Ok(table),
            _ => refuse(
                "track-no-stop-within",
                match longest {
                    Some(gap) => format!("{gap} us between stops, {} us stated", self.within),
                    None => "no station dwells".into(),
                },
            ),
        }
    }
}

impl Table {
    /// The longest time from the end of one dwell to the start of the next, round the lap (`None`: no dwell).
    fn longest_without_stop(&self) -> Option<Micros> {
        let dwells: Vec<&Leg> = self.legs.iter().filter(|l| l.stop.is_some()).collect();
        let first = dwells.first()?;
        let mut longest = 0;
        for (k, d) in dwells.iter().enumerate() {
            let end = d.start + d.dur;
            let next = dwells
                .get(k + 1)
                .map_or(first.start + self.period, |n| n.start);
            longest = longest.max(next - end);
        }
        Some(longest)
    }

    /// How much of the course's own time has gone at world time `t`, µs, and how fast it runs, parts per million of the
    /// world's. `before-track-start` before `t0`.
    pub fn phase(&self, t: Micros) -> R<(Micros, i64)> {
        let (phase, rate) = match self.clock {
            _ if t < self.t0 => (-1, 0),
            None => (i128::from(t - self.t0), FULL_RATE),
            Some(c) => c.read(i128::from(t) - i128::from(c.since)),
        };
        match Micros::try_from(phase) {
            Ok(phase) if phase >= 0 => Ok((phase, rate)),
            _ => refuse(
                "before-track-start",
                format!("{t} us, the track starts at {}", self.t0),
            ),
        }
    }

    /// The world time from `t` until `by` µs more of the course's own time have gone, µs: `by` itself without a clock. A
    /// clock at a stand, or on its way to one, is taken to run up again at `t`, the soonest it can.
    fn until(&self, t: Micros, by: Micros) -> Micros {
        let Some(c) = self.clock else { return by };
        // How far `t` lies after the clock's `since`.
        let d0 = i128::from(t) - i128::from(c.since);
        let (c, d0) = if c.to > 0 {
            (c, d0)
        } else {
            let up = Clock {
                since: t,
                from: c.read(d0).1,
                to: FULL_RATE,
                ..c
            };
            (up, 0)
        };
        let want = c.read(d0).0 + i128::from(by);
        // Its time never runs backward: the first moment that has it, halved down to.
        let mut lo = 0;
        let mut hi = i128::max(0, -d0) + i128::from(c.over);
        hi += (i128::from(by.max(0)) * MICRO) / i128::from(c.to) + 2;
        while lo < hi {
            let mid = (lo + hi) / 2;
            if c.read(d0 + mid).0 >= want {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        Micros::try_from(lo).unwrap_or(Micros::MAX)
    }

    /// The leg the frame is on when `phase` µs of the course's own time have gone, and how far into it (µs).
    fn leg_at(&self, phase: Micros) -> (&Leg, Micros) {
        let phase = phase % self.period;
        let k = self.legs.partition_point(|l| l.start <= phase) - 1;
        let leg = &self.legs[k];
        (leg, phase - leg.start)
    }

    /// The leg the frame is on at world time `t`, and how far into it (µs). `before-track-start` before `t0`.
    fn leg(&self, t: Micros) -> R<(&Leg, Micros)> {
        Ok(self.leg_at(self.phase(t)?.0))
    }

    /// The frame's position (µm, in the parent's frame) and velocity (µm a second) at world time `t`: a formula of
    /// the time, one rounding per number.
    pub fn at(&self, t: Micros) -> R<(Vec3, Vec3)> {
        let (phase, rate) = self.phase(t)?;
        Ok(self.passes(phase, rate))
    }

    /// Where the frame is and how it is turned when `phase` µs of the course's own time have gone: the way it will go,
    /// read ahead of the time it goes there.
    pub fn pose(&self, phase: Micros) -> (Vec3, Option<i64>) {
        (self.passes(phase, FULL_RATE).0, self.heading(phase))
    }

    /// The position and the velocity at a `phase` µs of the course's own time, run at `rate` parts per million.
    fn passes(&self, phase: Micros, rate: i64) -> (Vec3, Vec3) {
        let (leg, into) = self.leg_at(phase);
        if leg.stop.is_some() {
            return (leg.from, Vec3::ZERO);
        }
        let (a, b) = (leg.from, leg.to);
        let dur = i128::from(leg.dur);
        let step = |a: i64, b: i64| -> (i64, i64) {
            let d = i128::from(b - a);
            let p = i128::from(a) + div_round(d * i128::from(into), dur);
            let v = div_round(d * i128::from(rate), dur);
            // Both lie between the leg's ends, and a speed in µm a second fits: the casts cannot fail.
            (p as i64, v as i64)
        };
        let [x, y, z] = [step(a.x, b.x), step(a.y, b.y), step(a.z, b.z)];
        (Vec3::new(x.0, y.0, z.0), Vec3::new(x.1, y.1, z.1))
    }

    /// The heading the frame has at world time `t`, a yaw in millidegrees from 0 to under a full turn, on a course that
    /// says its headings: turned evenly along each leg, the shorter way round, one rounding. `None` on any other: it
    /// keeps the heading its node was placed with.
    pub fn yaw(&self, t: Micros) -> R<Option<i64>> {
        Ok(self.heading(self.phase(t)?.0))
    }

    /// The heading when `phase` µs of the course's own time have gone ([`Table::yaw`]).
    fn heading(&self, phase: Micros) -> Option<i64> {
        let (leg, into) = self.leg_at(phase);
        leg.yaw.map(|(a, b)| {
            let by = i128::from(turn(a, b)) * i128::from(into);
            // At most half a turn: the cast cannot fail.
            (a + div_round(by, i128::from(leg.dur)) as i64).rem_euclid(FULL)
        })
    }

    /// The station the frame dwells at at world time `t`, and the time left of that dwell, if it is stopped. A frame whose
    /// clock stands between its stations is at none; one whose clock stands at a station stays until its clock runs.
    pub fn stopped(&self, t: Micros) -> R<Option<Stopped>> {
        let (leg, into) = self.leg(t)?;
        Ok(leg.stop.map(|station| Stopped {
            station,
            left: match self.clock {
                Some(c) if c.to == 0 => FOR_GOOD,
                _ => self.until(t, leg.dur - into),
            },
        }))
    }

    /// The moving node as T4's scene holds it at world time `t`: its pose at the formula's position, owned at rest
    /// while it dwells and by a straight track from there while it moves, so a rider's motion at `t` comes from its
    /// frame (`Scene::motion`). A view read from the table, never stored.
    pub fn movable(
        &self,
        id: Id,
        frame: Frame,
        support: Support,
        orientation: Quat,
        slots: BTreeMap<u64, Vec3>,
        t: Micros,
    ) -> R<Movable> {
        let (position, linear) = self.at(t)?;
        let owner = if linear == Vec3::ZERO {
            Owner::Track(Track::Rest)
        } else {
            Owner::Track(Track::Straight {
                t0: t,
                velocity: linear,
            })
        };
        Ok(Movable {
            id,
            pose: Pose {
                frame,
                position,
                orientation,
                support,
            },
            owner,
            linear,
            angular: Vec3::ZERO,
            slots,
        })
    }
}

/// One stop of the timetable: the station, when the frame arrives there and when it leaves, world µs. A stop in
/// progress at the time asked about has arrived already.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stop {
    pub station: usize,
    pub arrives: Micros,
    pub leaves: Micros,
}

impl Table {
    /// The next `n` stops from world time `t` (at `station` only, when given), read from the formula: a stop the
    /// frame stands at, at `t`, comes first. Empty when the station never dwells. Of a course whose clock stands, the
    /// soonest they can be: as if it ran on at `t`.
    pub fn next(&self, t: Micros, station: Option<usize>, n: usize) -> Vec<Stop> {
        let dwells: Vec<(usize, &Leg)> = self
            .legs
            .iter()
            .filter_map(|l| l.stop.map(|s| (s, l)))
            .filter(|(s, _)| station.is_none_or(|w| w == *s))
            .collect();
        let mut out = Vec::new();
        // `own`: when a course with no clock of its own would be where this one is at `t`; `world`: a time read so, back.
        let own = match self.clock {
            None => t,
            Some(_) => self.phase(t).map_or(t, |(p, _)| self.t0.saturating_add(p)),
        };
        let world = |a: Micros| match self.clock {
            None => a,
            Some(_) if a < own => a.saturating_add(t.saturating_sub(own)),
            Some(_) => t.saturating_add(self.until(t, a.saturating_sub(own))),
        };
        // The start of the lap `own` falls in (the first lap, before the track starts).
        let mut lap = if own < self.t0 {
            self.t0
        } else {
            own - (own - self.t0) % self.period
        };
        while !dwells.is_empty() && out.len() < n {
            for &(s, leg) in &dwells {
                let arrives = lap.saturating_add(leg.start);
                let leaves = arrives.saturating_add(leg.dur);
                if leaves > own && out.len() < n {
                    out.push(Stop {
                        station: s,
                        arrives: world(arrives),
                        leaves: world(leaves),
                    });
                }
            }
            let Some(next) = lap.checked_add(self.period) else {
                break;
            };
            lap = next;
        }
        out
    }
}

impl Course {
    /// The track as the node's field stores it (the module's notes).
    pub fn to_value(&self) -> Value {
        let xyz = |p: Vec3| Value::Array(vec![int(p.x), int(p.y), int(p.z)]);
        let stations = self
            .stations
            .iter()
            .map(|s| Value::Array(vec![xyz(s.at), int(s.dwell)]))
            .collect();
        let shape = match self.shape {
            Shape::Loop => 1,
            Shape::ThereAndBack => 2,
            Shape::Once => 3,
        };
        let shape = if self.going == Going::default() {
            shape
        } else {
            shape + SAYS_GOING
        };
        let Going { ways, clock } = &self.going;
        let mut m = BTreeMap::from([
            (1, Value::Array(stations)),
            (2, Value::Uint(shape)),
            (3, int(self.speed)),
            (4, int(self.t0)),
            (5, int(self.within)),
        ]);
        if !ways.is_empty() {
            let ways = ways
                .iter()
                .map(|w| Value::Array(vec![int(w.yaw), int(w.pace)]));
            m.insert(6, Value::Array(ways.collect()));
        }
        if let Some(c) = clock {
            let c = [c.since, c.phase, c.from, c.to, c.over].map(int);
            m.insert(7, Value::Array(c.to_vec()));
        }
        Value::Map(m)
    }

    /// The track a node's field holds, or `None` when it is not one. [`Course::load`] checks it.
    pub fn read(v: &Value) -> Option<Course> {
        let Value::Map(m) = v else { return None };
        let n = |k| m.get(&k).and_then(as_int);
        let Value::Array(rows) = m.get(&1)? else {
            return None;
        };
        let station = |r: &Value| -> Option<Station> {
            let Value::Array(r) = r else { return None };
            let [Value::Array(p), dwell] = r.as_slice() else {
                return None;
            };
            let [x, y, z] = p.as_slice() else { return None };
            Some(Station {
                at: Vec3::new(as_int(x)?, as_int(y)?, as_int(z)?),
                dwell: as_int(dwell)?,
            })
        };
        let way = |r: &Value| -> Option<Way> {
            let Value::Array(r) = r else { return None };
            let [yaw, pace] = r.as_slice() else {
                return None;
            };
            Some(Way {
                yaw: as_int(yaw)?,
                pace: as_int(pace)?,
            })
        };
        let ways = match m.get(&6) {
            None => Vec::new(),
            Some(Value::Array(w)) => w.iter().map(way).collect::<Option<Vec<_>>>()?,
            Some(_) => return None,
        };
        let clock = match m.get(&7) {
            None => None,
            Some(Value::Array(c)) => {
                let c = c.iter().map(as_int).collect::<Option<Vec<_>>>()?;
                let [since, phase, from, to, over] = c[..] else {
                    return None;
                };
                Some(Clock {
                    since,
                    phase,
                    from,
                    to,
                    over,
                })
            }
            Some(_) => return None,
        };
        let going = Going { ways, clock };
        // What a later engine adds is no course to this one, as this one's is none to an earlier.
        if m.keys().any(|k| !(1..=7).contains(k)) {
            return None;
        }
        let shape = match (n(2)?, going == Going::default()) {
            (s @ 1..=3, true) => s,
            (s @ 4..=6, false) => s - SAYS_GOING as i64,
            _ => return None,
        };
        Some(Course {
            stations: rows.iter().map(station).collect::<Option<Vec<_>>>()?,
            shape: match shape {
                1 => Shape::Loop,
                2 => Shape::ThereAndBack,
                3 => Shape::Once,
                _ => return None,
            },
            speed: n(3)?,
            t0: n(4)?,
            within: n(5)?,
            going,
        })
    }

    /// The course with its own time running at `to` parts per million of the world's from `now` on, changed evenly within
    /// `over` µs from what it is at `now`: 0 brakes it to a stand on its way, [`FULL_RATE`] sends it on. The frame's place
    /// and speed at `now` stay what they are. Refused where it does not load, or has not started.
    pub fn clocked(&self, now: Micros, to: i64, over: Micros) -> R<Course> {
        let (phase, from) = self.load()?.phase(now)?;
        let clock = Clock {
            since: now,
            phase,
            from,
            to,
            over,
        };
        let going = Going {
            ways: self.going.ways.clone(),
            clock: Some(clock),
        };
        Ok(Course {
            going,
            ..self.clone()
        })
    }
}

/// Where a node is at world time `t` (#3603), µm in its parent's frame, and its velocity, µm a second: where its
/// course ([`super::F_COURSE`] in `fields`) has it, else `placed` (where the tree placed it) and still. A course that
/// does not load, or a time before it starts, leaves the node where it was placed. The world's reads and the page's
/// (`courseAt`) are this function.
pub fn place_at(fields: &BTreeMap<u64, Value>, placed: Vec3, t: Micros) -> (Vec3, Vec3) {
    table(fields)
        .and_then(|table| table.at(t).ok())
        .unwrap_or((placed, Vec3::ZERO))
}

/// [`place_at`] with the heading (#4932): where a node is at world time `t` and how it is turned there, from where it was
/// placed and the way it was turned. A course that says no headings leaves it turned as it was placed.
pub fn pose_at(
    fields: &BTreeMap<u64, Value>,
    (placed, turned): (Vec3, Quat),
    t: Micros,
) -> (Vec3, Quat) {
    let on = table(fields).and_then(|table| {
        let (at, _) = table.at(t).ok()?;
        let yaw = table.yaw(t).ok()?;
        let turned = yaw
            .and_then(|y| Quat::from_yaw_mdeg(y).ok())
            .unwrap_or(turned);
        Some((at, turned))
    });
    on.unwrap_or((placed, turned))
}

/// The table of the course in `fields`, if they hold one that loads.
fn table(fields: &BTreeMap<u64, Value>) -> Option<Table> {
    Course::read(fields.get(&super::F_COURSE)?)?.load().ok()
}
