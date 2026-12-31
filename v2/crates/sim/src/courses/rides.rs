//! The courses of the rides a world's entries declare (#3691): a kind's `ride` section (`content/kinds`, `souls-entry/1`:
//! `{stops, returns, speed_mm_s, ground, …}`) read as data, never by the kind's name. A ride whose stops are all one
//! point, that does not return along a line and whose ground is the air is a vehicle that lifts off its stop and comes
//! back to it: it flies today's loop round its own home (`apps/server/src/god/rides.ts` `balloonRoute`, the ring a
//! god's balloon flies): straight up above its home, a 150 m ring that rises and falls between 40 m and 80 m over the
//! ground beneath it, and straight down again, at the ride's own speed, waiting at its home for riders for a minute each
//! lap (a god balloon's wait on today's engine), so a few Souls told when it is back board it together. At its home is
//! the only stop, so riders board and leave there only (`crate::slots` `boardable`), as a punt's; a Soul refused there
//! while it is away is told when it is back. Its trip ends when it is home again: what its `start` form set goes back
//! ([`trip_ends`], `crate::slots::Slots::trip_ended`).
//!
//! A ride with two different stops (riders board at one point of the thing and leave at another) moves its riders inside
//! a thing that stays where it is: its seats move (N14, [`seat_runs`]). The thing gets no course; each seat gets its own,
//! in the thing's frame, on the ride's own clock, and a seated body rides it because its frame is the seat's slot:
//!
//! - **Across and back** (`returns` true: a cable car). A seat waits at the stop its stand point names, then runs to each
//!   other stop in the trip's order and back, waiting [`SEAT_STOP`] at each. At every stop it keeps the offset from the
//!   stop's stand point it has at its own, across the ground and in height over the floor under the stand point, so a
//!   cabin that waits at standing height beside the valley station waits at standing height beside the mountain
//!   station, on its own cable (two cabins never cross). One whose way is not straight says where it goes between its two
//!   stops (`way_mm`, a cable car's rope): points of the thing that it passes with no stop, each seat as far from
//!   them as from its stop's stand point, and no lower than over the ground there (#11661).
//! - **Round its ring** (`returns` false, three or more seats: a big wheel, a carousel). The seats' declared points are
//!   a ring in the order `seats` lists them. An upright ring turns one seat's step at a time and stands [`SEAT_STOP`]
//!   after each (or as long as its entry's `stands_ms` says, which any ride may), with every seat halfway between two declared points (its own and the one before), so at the bottom of a
//!   wheel two gondolas stand at the platform together. A level one's riders all get on and off wherever it stands, so it
//!   stands once, [`RING_STOP`], with every seat at its own declared point, where its thing is made with them (#11118),
//!   and then goes [`RING_ROUNDS`] times round without a stop (#11280). Points evenly round a circle are gone round on
//!   that circle ([`Circle`]), in short straight pieces, a level ring's seats turning with it as their courses' headings say:
//!   each how far it has turned from where it is declared. Points on no circle are gone between by straight ways.
//! - **Where riders get on and off.** A station is a stop of the seat's run where its height over the floor under its
//!   stand point (the ride's stop there across and back; the seat's own round a ring, the platform) is within the
//!   standard body's reach ([`crate::slots::STANDARD_REACH`]); a rider stands up there at that stand point. A seat is
//!   boarded and left at each of them (#12107): whoever asks for it is walked to the one nearest to them
//!   ([`crate::slots::Slots::place_by`]). Everywhere else the seat is aloft: nobody boards and nobody leaves
//!   (`boarding-frame-away`, `crate::slots`), and a rider is carried on to the next such stop.
//!
//! Integer arithmetic only (T4): the ring's 16 directions are the punts' fixed table, no platform `sin` or `cos`.

use std::collections::BTreeMap;

use super::punts::{TURN16, ppm};
use super::{Course, Going, Shape, Station, Way};
use crate::slots::{PlaceAt, STANDARD_REACH};
use replica::moves::Place;
use replica::pose::Vec3;
use replica::rules::json::Value as Json;
use replica::time::Micros;

/// How long a ride waits at its stop for riders each lap, µs: a minute, twice a punt's 30 s.
pub const BOARDING: Micros = 60_000_000;
/// The ring's radius, µm (today's 150 m).
pub const RING: i64 = 150_000_000;
/// The ring's middle height over the ground beneath it, µm, and how far it rises and falls about it (today's 60 m and
/// 20 m: twice a lap between 40 m and 80 m).
pub const ALOFT: i64 = 60_000_000;
pub const SWELL: i64 = 20_000_000;

/// What a kind's `ride` section says that a course needs: whether its stops are one point, whether it returns along a
/// line, its speed (µm a second) and whether its ground is the air.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ride {
    pub one_stop: bool,
    pub returns: bool,
    pub speed: i64,
    pub air: bool,
    /// How long it stands at each stop, µs, where its entry says so (`stands_ms`); else as long as its shape does
    /// ([`BOARDING`], [`SEAT_STOP`], [`RING_STOP`]).
    pub stands: Option<Micros>,
}

impl Ride {
    /// The `ride` section of the entry `entry`, `None` when it has none or it is not well formed.
    pub fn of(entry: &Json) -> Option<Ride> {
        let r = entry.get("ride")?;
        let stops: Vec<&str> = r
            .get("stops")?
            .arr()?
            .iter()
            .filter_map(Json::str)
            .collect();
        let speed = match r.get("speed_mm_s")? {
            Json::Int(n) => i64::try_from(*n).ok()?.checked_mul(1000)?,
            _ => return None,
        };
        Some(Ride {
            one_stop: !stops.is_empty() && stops.iter().all(|s| *s == stops[0]),
            returns: matches!(r.get("returns"), Some(Json::Bool(true))),
            speed,
            air: r.get("ground").and_then(Json::str) == Some("air"),
            stands: match r.get("stands_ms") {
                Some(Json::Int(n)) if *n > 0 => i64::try_from(*n).ok()?.checked_mul(1000),
                _ => None,
            },
        })
    }

    /// Whether the ride is a vehicle that flies a loop from its stop and back (see the module doc).
    pub fn loops_aloft(&self) -> bool {
        self.one_stop && !self.returns && self.air && self.speed > 0
    }
}

/// The ride's own course from `home` (µm, where the thing stands), starting at world time `t0`: today's loop aloft for a
/// ride that [`Ride::loops_aloft`], else `None`. `ground(x, z)`: the ground's height there (µm), `None` off the terrain.
pub fn course(
    ride: &Ride,
    home: Vec3,
    ground: impl Fn(i64, i64) -> Option<i64>,
    t0: Micros,
) -> Option<Course> {
    if !ride.loops_aloft() {
        return None;
    }
    // The ring starts and ends straight above home: its middle is RING toward -z, as today's.
    let ring = |k: usize| {
        let (c, s) = TURN16[k % 16];
        let (x, z) = (home.x + ppm(RING, s), home.z - RING + ppm(RING, c));
        let under = ground(x, z).unwrap_or(home.y).max(home.y);
        Vec3::new(x, under + ALOFT + ppm(SWELL, TURN16[(2 * k) % 16].1), z)
    };
    let stands = ride.stands.unwrap_or(BOARDING);
    let mut stations = vec![Station {
        at: home,
        dwell: stands,
    }];
    stations.extend((0..=16).map(|k| Station {
        at: ring(k),
        dwell: 0,
    }));
    let mut c = Course {
        stations,
        shape: Shape::Loop,
        speed: ride.speed,
        t0,
        within: Micros::MAX / 4,
        going: Default::default(),
    };
    // It states exactly the time from leaving its stop to coming back to it.
    let table = c.load().ok()?;
    c.within = table.period - stands;
    c.load().ok()?;
    Some(c)
}

/// How long a ride's seats stand at each stop of their run (N14; a level ring's: [`RING_STOP`]), µs: long enough for a
/// rider to walk to a cable car's valley station from beside it and sit, short enough that a big wheel's sixteen steps
/// take under an hour.
pub const SEAT_STOP: Micros = 180_000_000;
/// How long a level ring stands before it goes round again (#11280), µs: long enough to walk up to it from beside it and
/// sit, short enough that whoever sits is soon going round.
pub const RING_STOP: Micros = 30_000_000;
/// How many times it goes round between two stands.
pub const RING_ROUNDS: usize = 2;

/// One seat's run (N14): its slot, its course in the thing's frame (µm; what the thing stores and the page reads), and
/// the seat as it stands at each station where riders get on and off, in the floor's frame.
#[derive(Clone, Debug)]
pub struct SeatRun {
    pub slot: u64,
    pub course: Course,
    pub stops: Vec<(usize, PlaceAt)>,
    /// Those of its stops at its own stand point: across and back the one its place names, round a ring every one. Their
    /// places stand the rider at the registered place's stand point.
    pub own: std::collections::BTreeSet<usize>,
    /// What a trip's end sets back ([`trip_ends`]): the same for every seat of a ride.
    pub ends: Vec<(u64, replica::encode::Value)>,
}

/// The stand point of `base`, as registered, from the point `at` of its floor, in the place's own frame.
fn own_stand(base: &PlaceAt, at: Vec3) -> Option<[i64; 2]> {
    use replica::pose::Quat;
    let s = base.stand().ok()?;
    let [w, x, y, z] = base.facing.parts();
    // Its turn back; a half turn (w 0) is its own, with every sign changed (#5629).
    let back = Quat::new(w, -x, -y, -z).or_else(|_| Quat::new(-w, x, y, z));
    let d = back
        .ok()?
        .rotate(Vec3::new(s.x - at.x, 0, s.z - at.z))
        .ok()?;
    Some([d.x, d.z])
}

impl SeatRun {
    /// Its own stops stand the rider at the stand point of `base`, its place as registered: for one whose stand point
    /// was moved clear after its run was worked out (#10384).
    pub fn stands_at(&mut self, base: &PlaceAt) {
        for (i, stop) in &mut self.stops {
            if self.own.contains(i)
                && let Some(stand) = own_stand(base, stop.point)
            {
                stop.place.stand = stand;
            }
        }
    }
}

/// What a ride's trip set going and its end sets back (N14): each field its `start` form's effects `set` (a cable car's
/// `under_way`), with that field's default, by field number. A trip ends when its seats next come to a stop
/// (`crate::slots::Slots::trip_ended`), so a ride once set off is boardable again and never stays under way for good.
/// A bool or whole-number field only; another kind of field is left as its form set it.
pub fn trip_ends(entry: &Json) -> Vec<(u64, replica::encode::Value)> {
    use replica::encode::Value;
    let Some(start) = entry
        .get("ride")
        .and_then(|r| r.get("start"))
        .and_then(Json::str)
    else {
        return Vec::new();
    };
    let effects = entry
        .get("forms")
        .and_then(|f| f.get(start))
        .and_then(|f| f.get("effects"))
        .and_then(Json::arr)
        .unwrap_or(&[]);
    effects
        .iter()
        .filter(|e| e.get("change").and_then(Json::str) == Some("set"))
        .filter_map(|e| {
            let def = entry.get("state")?.get(e.get("field")?.str()?)?;
            let n = match def.get("n")? {
                Json::Int(n) => u64::try_from(*n).ok()?,
                _ => return None,
            };
            let to = match def.get("default")? {
                Json::Bool(b) => Value::Uint(u64::from(*b)),
                Json::Int(v) => match (u64::try_from(*v), i64::try_from(*v)) {
                    (Ok(u), _) => Value::Uint(u),
                    (_, Ok(i)) => Value::Nint(i.unsigned_abs() - 1),
                    _ => return None,
                },
                _ => return None,
            };
            Some((n, to))
        })
        .collect()
}

/// A point of the entry, `[x, y, z]` mm, in µm.
fn at_mm(v: Option<&Json>) -> Option<Vec3> {
    let a = v?.arr()?;
    let n = |k: usize| match a.get(k)? {
        Json::Int(n) => i64::try_from(*n).ok()?.checked_mul(1000),
        _ => None,
    };
    Some(Vec3::new(n(0)?, n(1)?, n(2)?))
}

/// The midpoint of `a` and `b`, halves toward zero.
fn mid(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new((a.x + b.x) / 2, (a.y + b.y) / 2, (a.z + b.z) / 2)
}

/// How far a declared point (whole mm) may be off the circle its ring goes round, µm (#11118).
const OFF_CIRCLE: i64 = 5_000;

/// The most a ring turns along one straight piece of its circle, millidegrees (#11118): a seat 3 m out is then at most
/// 16 mm inside the circle.
const PIECE_MOST: i64 = 12_000;

/// A ring's declared points as a circle (#11118).
struct Circle {
    /// Its points in order, `pieces` from one declared point to the next.
    points: Vec<Vec3>,
    pieces: usize,
    /// Which way a level ring turns about +y, 1 or -1, going from a declared point to the next; none for an upright one.
    level: Option<i64>,
}

impl Circle {
    /// The circle `declared` lies on, evenly round it in that order; none when it lies on none.
    fn of(declared: &[Vec3]) -> Option<Circle> {
        let n = declared.len();
        let count = i64::try_from(n).ok().filter(|n| *n >= 3)?;
        let sum = |of: fn(&Vec3) -> i64| declared.iter().map(of).sum::<i64>() / count;
        let mid = Vec3::new(sum(|p| p.x), sum(|p| p.y), sum(|p| p.z));
        let long = |a: Vec3, b: Vec3| -> Option<i64> {
            let d = [a.x - b.x, a.y - b.y, a.z - b.z].map(i128::from);
            i64::try_from((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).isqrt()).ok()
        };
        let round = long(declared[0], mid)?;
        let step = long(declared[1], declared[0])?;
        let on = |k: usize| {
            let far = long(declared[k], mid)? - round;
            let next = long(declared[(k + 1) % n], declared[k])? - step;
            (far.abs() <= OFF_CIRCLE && next.abs() <= 2 * OFF_CIRCLE).then_some(())
        };
        // Once round: a chord of a ring gone round twice, or of two points only, is longer than its radius allows.
        let once = i128::from(step) * i128::from(count) < 7 * i128::from(round);
        if round <= OFF_CIRCLE || step <= 2 * OFF_CIRCLE || !once {
            return None;
        }
        (0..n).try_for_each(on)?;
        // Halved until each piece is short: the point halfway round between two of the circle is on the line from its
        // middle through the middle of the straight between them.
        let mut points = declared.to_vec();
        let mut pieces = 1;
        while pieces < 2 || 360_000 > PIECE_MOST * count * i64::try_from(pieces).ok()? {
            let mut finer = Vec::with_capacity(points.len() * 2);
            for (k, a) in points.iter().enumerate() {
                let b = points[(k + 1) % points.len()];
                let to = [
                    a.x + b.x - 2 * mid.x,
                    a.y + b.y - 2 * mid.y,
                    a.z + b.z - 2 * mid.z,
                ];
                let len = long(Vec3::new(to[0], to[1], to[2]), Vec3::ZERO).filter(|l| *l > 0)?;
                let out = |v: i64| (i128::from(v) * i128::from(round) / i128::from(len)) as i64;
                finer.push(*a);
                finer.push(Vec3::new(
                    mid.x + out(to[0]),
                    mid.y + out(to[1]),
                    mid.z + out(to[2]),
                ));
            }
            points = finer;
            pieces *= 2;
        }
        let level = declared
            .iter()
            .all(|p| (p.y - mid.y).abs() <= OFF_CIRCLE)
            .then(|| {
                let [a, b] = [declared[0], declared[1]].map(|p| (p.x - mid.x, p.z - mid.z));
                let turn = i128::from(b.0) * i128::from(a.1) - i128::from(b.1) * i128::from(a.0);
                if turn < 0 { -1 } else { 1 }
            });
        Some(Circle {
            points,
            pieces,
            level,
        })
    }

    /// Seat `k`'s way from its first stop until it is to stand there again: each point, whether it stops there, and how
    /// far a level ring has turned it there from where it is declared, millidegrees from 0 to under a full turn. An
    /// upright ring goes once round and stops at every step, a level one [`RING_ROUNDS`] times and stops where it began.
    fn way(&self, k: usize) -> impl Iterator<Item = (Vec3, bool, Option<i64>)> + '_ {
        let all = self.points.len();
        let (half, rounds, steps) = match self.level {
            Some(_) => (0, RING_ROUNDS, all * RING_ROUNDS),
            None => (self.pieces / 2, 1, self.pieces),
        };
        (0..all * rounds).map(move |i| {
            // At most a ring's few hundred points: the casts cannot fail.
            let yaw =
                (self.level).map(|s| (s * 360_000 * i as i64 / all as i64).rem_euclid(360_000));
            (
                self.points[(k * self.pieces + all - half + i) % all],
                i % steps == 0,
                yaw,
            )
        })
    }
}

/// Whether a seat `height` over the floor at its stand point, µm, is one riders get on and off: the rule that makes a
/// station one of a [`SeatRun`]'s `stops`.
pub fn in_reach(height: i64) -> bool {
    (0..=STANDARD_REACH).contains(&height)
}

/// Where a thing's riders' slots run (see the module doc), from its entry `entry`, starting at world time `t0`.
/// `registered`: each of its body slots as registered where the thing stands, by slot number (the entry's order, from
/// 1), `to_floor`
/// carries a point of the thing's frame into the floor's (µm), and `ground(x, z)` is the floor's height there (floor
/// frame, µm; `None`: the point's own height). A seat the ride does not list, or whose run does not load, has none; a
/// thing whose entry has no ride of two stops has none.
pub fn seat_runs(
    entry: &Json,
    registered: &BTreeMap<u64, PlaceAt>,
    to_floor: &dyn Fn(Vec3) -> Option<Vec3>,
    ground: &dyn Fn(i64, i64) -> Option<i64>,
    t0: Micros,
) -> Vec<SeatRun> {
    let Some(ride) = Ride::of(entry) else {
        return Vec::new();
    };
    if ride.one_stop || ride.speed <= 0 {
        return Vec::new();
    }
    let Some(r) = entry.get("ride") else {
        return Vec::new();
    };
    let names = |v: &Json| -> Vec<String> {
        v.arr()
            .unwrap_or(&[])
            .iter()
            .filter_map(Json::str)
            .map(str::to_owned)
            .collect()
    };
    let points = entry.get("points");
    let slots = entry.get("slots");
    let stop_names = r.get("stops").map(names).unwrap_or_default();
    // The slots it carries riders in: the section's list, beside `stops`, that names the entry's own slots.
    let listed: Vec<String> = r
        .obj()
        .unwrap_or(&[])
        .iter()
        .filter(|(k, _)| k != "stops")
        .map(|(_, v)| names(v))
        .find(|l| !l.is_empty() && l.iter().all(|n| slots.and_then(|s| s.get(n)).is_some()))
        .unwrap_or_default();
    let number = |name: &str| {
        (1u64..)
            .zip(slots?.obj()?)
            .find_map(|(n, (k, _))| (k == name).then_some(n))
    };
    // The ride's stops: each one's name and point (thing frame).
    let stops: Vec<(String, Vec3)> = stop_names
        .iter()
        .filter_map(|n| Some((n.clone(), at_mm(points?.get(n)?.get("at_mm"))?)))
        .collect();
    if stops.len() < 2 || stops.len() != stop_names.len() {
        return Vec::new();
    }
    // The points it passes from its first stop to its last (`way_mm`, thing frame).
    let way: Vec<Vec3> = (r.get("way_mm").and_then(Json::arr))
        .filter(|_| ride.returns && stops.len() == 2)
        .and_then(|rows| rows.iter().map(|p| at_mm(Some(p))).collect())
        .unwrap_or_default();
    // Each listed seat: its name, declared point and its own stand point's name.
    let declared: Vec<(String, Vec3, String)> = listed
        .iter()
        .filter_map(|n| {
            let s = slots?.get(n)?;
            Some((
                n.clone(),
                at_mm(s.get("at_mm"))?,
                s.get("stand")?.str()?.to_owned(),
            ))
        })
        .collect();
    let floor_y = |p: Vec3| -> Option<i64> {
        let f = to_floor(Vec3::new(p.x, 0, p.z))?;
        Some(ground(f.x, f.z).unwrap_or(f.y))
    };
    let ends = trip_ends(entry);
    let circle = Circle::of(&declared.iter().map(|(_, p, _)| *p).collect::<Vec<_>>());
    let mut out = Vec::new();
    for (k, (name, point, own)) in declared.iter().enumerate() {
        let Some(base) = number(name).and_then(|n| registered.get(&n)) else {
            continue;
        };
        // The way it faces, as its entry has it now and the page draws it (#11118): its thing's own rows are as old as the
        // thing, so one placed before the entry said a turn has none.
        let faces = match slots.and_then(|s| s.get(name)?.get("yaw_mdeg")) {
            Some(Json::Int(m)) => i64::try_from(*m).unwrap_or(0),
            _ => 0,
        };
        // The stations (thing frame) and, for each, the stand point it is left at: none for a point it only passes. A
        // level ring's say how far it is turned there (#11118).
        type Stop = (Vec3, Option<Vec3>, Option<i64>);
        let mut stands = ride.stands.unwrap_or(SEAT_STOP);
        let (stations, shape): (Vec<Stop>, Shape) = if ride.returns {
            let Some(o) = stops.iter().position(|(n, _)| n == own) else {
                continue;
            };
            let (_, op) = &stops[o];
            let Some(g0) = floor_y(*op) else {
                continue;
            };
            let mut st = Vec::new();
            for j in 0..stops.len() {
                let (_, sp) = &stops[(o + j) % stops.len()];
                let Some(g) = floor_y(*sp) else {
                    break;
                };
                let at = Vec3::new(
                    sp.x + point.x - op.x,
                    point.y + (g - g0),
                    sp.z + point.z - op.z,
                );
                st.push((at, Some(*sp), None));
                if j == 0 {
                    let pass = |p: &Vec3| {
                        let low = floor_y(*p).map_or(p.y, |g| p.y.max(op.y + g - g0));
                        let up = point.y - op.y;
                        let at = Vec3::new(p.x + point.x - op.x, low + up, p.z + point.z - op.z);
                        (at, None, None)
                    };
                    if o == 0 {
                        st.extend(way.iter().map(pass));
                    } else {
                        st.extend(way.iter().rev().map(pass));
                    }
                }
            }
            (st, Shape::ThereAndBack)
        } else {
            let n = declared.len();
            if n < 3 {
                continue;
            }
            // Its riders get on and off at its own stand point, the platform's.
            let Some(stand) = points.and_then(|p| at_mm(p.get(own)?.get("at_mm"))) else {
                continue;
            };
            let st = match &circle {
                Some(c) => {
                    if c.level.is_some() {
                        stands = ride.stands.unwrap_or(RING_STOP);
                    }
                    (c.way(k))
                        .map(|(p, stops, yaw)| (p, stops.then_some(stand), yaw))
                        .collect()
                }
                None => (0..n)
                    .map(|j| mid(declared[(k + j + n - 1) % n].1, declared[(k + j) % n].1))
                    .map(|p| (p, Some(stand), None))
                    .collect(),
            };
            (st, Shape::Loop)
        };
        if stations.len() < 2 {
            continue;
        }
        let mut course = Course {
            stations: stations
                .iter()
                .map(|(at, stand, _)| Station {
                    at: *at,
                    dwell: if stand.is_some() { stands } else { 0 },
                })
                .collect(),
            shape,
            speed: ride.speed,
            t0,
            within: Micros::MAX / 4,
            going: Going {
                ways: (stations.iter())
                    .filter_map(|(_, _, yaw)| {
                        yaw.map(|yaw| Way {
                            yaw,
                            pace: ride.speed,
                        })
                    })
                    .collect(),
                clock: None,
            },
        };
        // It states the time from leaving a stop to reaching the next: a stop is always reached within a lap.
        let Ok(table) = course.load() else {
            continue;
        };
        course.within = table.period;
        // Its own stations: across and back the first (its own stop, the trip starts there); round a ring every one.
        let own_station = |i: usize| !ride.returns || i == 0;
        // The registered place's stand point (moved clear of a wall or a doorway at registration, as the case may be),
        // in the floor's frame, where a form walks the rider and where it is set down at its own stop.
        let at_stops = stations
            .iter()
            .enumerate()
            .filter_map(|(i, (at, stand, yaw))| {
                let stand = stand.as_ref()?;
                let p = to_floor(*at)?;
                let height = p.y - floor_y(*stand)?;
                if !in_reach(height) {
                    return None;
                }
                let own = own_station(i).then(|| own_stand(base, p)).flatten();
                let offset = own.unwrap_or([stand.x - at.x, stand.z - at.z]);
                Some((
                    i,
                    PlaceAt {
                        turns: base.turns.clone(),
                        yaw: faces + yaw.unwrap_or(0),
                        thing: base.thing,
                        place: Place {
                            slot: base.place.slot,
                            height,
                            stand: offset,
                        },
                        point: p,
                        facing: base.facing,
                        floor: base.floor,
                        more: base.more.clone(),
                    },
                ))
            })
            .collect::<Vec<_>>();
        let own = at_stops
            .iter()
            .map(|(i, _)| *i)
            .filter(|i| own_station(*i))
            .collect();
        out.push(SeatRun {
            slot: base.place.slot,
            course,
            stops: at_stops,
            own,
            ends: ends.clone(),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::courses::Table;
    use replica::rules::json::parse;
    use replica::time::Micros;

    fn ride(text: &str) -> Ride {
        Ride::of(&parse(text).unwrap()).unwrap()
    }

    #[test]
    fn a_ride_that_comes_back_to_its_one_stop_flies_a_loop_aloft_and_others_get_none() {
        let air = ride(
            r#"{"ride":{"stops":["door","door"],"returns":false,"speed_mm_s":3000,"ground":"air"}}"#,
        );
        assert!(air.loops_aloft());
        let home = Vec3::new(290_000_000, 0, 65_000_000);
        let c = course(&air, home, |_, _| Some(0), 0).expect("a loop");
        let t = c.load().unwrap();
        // The ring round its home and the wait take about six and a half minutes, here at the ride's 3 m/s.
        assert!(
            (360_000_000..420_000_000).contains(&t.period),
            "{}",
            t.period
        );
        // At its home only it stops, for a minute; after that it is aloft, 40 m to 80 m up on the ring.
        let stopped = t.stopped(0).unwrap().expect("at its stop");
        assert_eq!(stopped.station, 0);
        assert_eq!(t.at(0).unwrap().0, home);
        let mut highest = 0;
        let mut lowest = i64::MAX;
        for s in (70..t.period / 1_000_000 - 40).map(|s| s * 1_000_000) {
            assert!(t.stopped(s).unwrap().is_none(), "no stop aloft at {s}");
            let p = t.at(s).unwrap().0;
            if (p.x - home.x).abs() > 1_000_000 || (p.z - home.z).abs() > 1_000_000 {
                highest = highest.max(p.y);
                lowest = lowest.min(p.y);
            }
        }
        assert!(
            lowest >= 39_000_000 && highest <= 80_000_000,
            "{lowest}..{highest}"
        );
        assert_eq!(c.within, t.period - BOARDING);
        // The ring rides over the ground beneath it: a hill under it lifts it.
        let hill = course(&air, home, |_, _| Some(30_000_000), 0).unwrap();
        assert!(hill.stations[5].at.y >= 30_000_000 + 40_000_000);
        // One that says how long it stands does, and flies the same ring.
        let brief = ride(
            r#"{"ride":{"stops":["door","door"],"returns":false,"speed_mm_s":3000,"stands_ms":15000,"ground":"air"}}"#,
        );
        let b = course(&brief, home, |_, _| Some(0), 0)
            .expect("a loop")
            .load()
            .unwrap();
        assert_eq!(b.stopped(0).unwrap().map(|s| s.left), Some(15_000_000));
        assert_eq!(b.period, t.period - BOARDING + 15_000_000);
        // Two stops, a line back, the ground: each makes a ride that is not a loop aloft.
        for text in [
            r#"{"ride":{"stops":["boarding","alighting"],"returns":false,"speed_mm_s":1089,"ground":"level"}}"#,
            r#"{"ride":{"stops":["gate","exit_gate"],"returns":false,"speed_mm_s":1257,"ground":"level"}}"#,
            r#"{"ride":{"stops":["valley","mountain"],"returns":true,"speed_mm_s":5000,"ground":"air"}}"#,
            r#"{"ride":{"stops":["door","door"],"returns":false,"speed_mm_s":3000,"ground":"level"}}"#,
        ] {
            assert_eq!(course(&ride(text), home, |_, _| Some(0), 0), None, "{text}");
        }
        assert_eq!(Ride::of(&parse(r#"{"looks":{}}"#).unwrap()), None);
    }

    #[test]
    fn the_same_ride_and_home_give_the_same_course() {
        let air = ride(
            r#"{"ride":{"stops":["door","door"],"returns":false,"speed_mm_s":3000,"ground":"air"}}"#,
        );
        let home = Vec3::new(-20_000_000, 1_000_000, -9_000_000);
        let a = course(&air, home, |x, z| Some((x + z).rem_euclid(5_000_000)), 7).unwrap();
        let b = course(&air, home, |x, z| Some((x + z).rem_euclid(5_000_000)), 7).unwrap();
        assert_eq!(a, b);
        assert_eq!(Course::read(&a.to_value()), Some(a));
    }

    /// The seats of `entry` as a thing placed at the floor's origin, unturned, registers them: by slot number, each at
    /// its declared point, its stand point's offset from it.
    fn places_of(entry: &Json) -> BTreeMap<u64, PlaceAt> {
        let mm = |v: &Json| {
            let a = v.arr().unwrap();
            let n = |k: usize| match a[k] {
                Json::Int(n) => i64::try_from(n).unwrap() * 1000,
                _ => panic!("a whole mm"),
            };
            Vec3::new(n(0), n(1), n(2))
        };
        let thing = replica::ids::Id::new(replica::ids::Scope([0x14; 16]), 1).unwrap();
        (1u64..)
            .zip(entry.get("slots").unwrap().obj().unwrap())
            .map(|(n, (_, s))| {
                let at = mm(s.get("at_mm").unwrap());
                let stand = entry
                    .get("points")
                    .unwrap()
                    .get(s.get("stand").unwrap().str().unwrap());
                let st = mm(stand.unwrap().get("at_mm").unwrap());
                (
                    n,
                    PlaceAt {
                        thing,
                        place: Place {
                            slot: n,
                            height: at.y,
                            stand: [st.x - at.x, st.z - at.z],
                        },
                        point: at,
                        facing: replica::pose::Quat::IDENTITY,
                        floor: thing,
                        more: Vec::new(),
                        turns: Vec::new(),
                        yaw: 0,
                    },
                )
            })
            .collect()
    }

    fn entry(name: &str) -> Json {
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds/rides");
        parse(&std::fs::read_to_string(dir.join(name)).unwrap()).unwrap()
    }

    #[test]
    fn n14_a_cable_cars_cabins_run_across_and_back_at_standing_height_at_each_station() {
        let e = entry("cable_car.json");
        let registered = places_of(&e);
        let flat = seat_runs(&e, &registered, &|p| Some(p), &|_, _| Some(0), 0);
        assert_eq!(flat.len(), 2, "both cabins");
        for r in &flat {
            assert_eq!(r.course.shape, Shape::ThereAndBack);
            let own = &registered[&r.slot];
            // It waits first where it is declared, at the valley station.
            assert_eq!(r.course.stations[0].at, own.point);
            let t = r.course.load().unwrap();
            assert!(matches!(t.stopped(0), Ok(Some(s)) if s.station == 0 && s.left == SEAT_STOP));
            // Both stations are stops where riders get on and off, at the cabin's height over the floor there.
            let stops: Vec<usize> = r.stops.iter().map(|(i, _)| *i).collect();
            // The nine points of its rope between them it passes (#11661).
            assert_eq!(stops, vec![0, 10]);
            for (_, p) in &r.stops {
                assert_eq!(p.place.height, 450_000);
                let stand = p.stand().unwrap();
                let (dx, dz) = (stand.x - p.point.x, stand.z - p.point.z);
                assert!(
                    dx * dx / 1_000_000 + dz * dz / 1_000_000 < 9_000_000,
                    "beside its stand point"
                );
            }
            // The mountain station's stand point is where the far stop leaves its rider.
            let far = r.stops[1].1.stand().unwrap();
            assert_eq!((far.x, far.z), (8_100_000, -93_100_000));
        }
        // On a mountain the far stop rises with the ground under the mountain station, and stays at standing height.
        let hill = |_: i64, z: i64| Some(if z < -50_000_000 { 43_900_000 } else { 0 });
        let up = seat_runs(&e, &registered, &|p| Some(p), &hill, 0);
        assert_eq!(up[0].course.stations[10].at.y, 450_000 + 43_900_000);
        assert_eq!(up[0].stops[1].1.place.height, 450_000);
        // The same entry and ground give the same runs.
        let again = seat_runs(&e, &registered, &|p| Some(p), &hill, 0);
        assert_eq!(
            up.iter().map(|r| &r.course).collect::<Vec<_>>(),
            again.iter().map(|r| &r.course).collect::<Vec<_>>()
        );
    }

    /// #11661: a cable car made half as large goes along a rope half as long and half as high.
    #[test]
    fn i11661_a_rides_way_goes_by_its_things_size() {
        let e = entry("cable_car.json");
        let half = replica::kinds::at_size::at_size(&e, 500_000).expect("another size");
        let way = |e: &Json| {
            let runs = seat_runs(e, &places_of(e), &|p| Some(p), &|_, _| Some(0), 0);
            runs[0].course.stations[6].at
        };
        let (whole, half) = (way(&e), way(&half));
        for (w, h) in [(whole.x, half.x), (whole.y, half.y), (whole.z, half.z)] {
            // Its stand point keeps its distance from the thing's edge, so a seat may lie a little to the side.
            assert!((w / 2 - h).abs() <= 1_500_000, "{whole:?} {half:?}");
        }
    }

    /// #11661: between its stations a cabin hangs under its own rope, as the entry draws it, from valley to mountain and
    /// back, and never lower than over the ground. Before, it went in one straight line from floor to floor.
    #[test]
    fn i11661_a_cable_cars_riders_go_along_its_rope() {
        let e = entry("cable_car.json");
        let shapes = (e.get("looks").and_then(|l| l.get("shape")))
            .and_then(|s| s.get("shapes")?.arr())
            .expect("what it draws");
        let ropes: Vec<Vec<Vec3>> = shapes
            .iter()
            .filter_map(|s| s.get("path")?.arr())
            .map(|p| p.iter().map(|q| at_mm(Some(q)).unwrap()).collect())
            .collect();
        assert_eq!(ropes.len(), 2, "a rope for each cabin");
        // Where a rope is at `z`: how far across, and how high.
        let on = |rope: &[Vec3], z: i64| {
            let leg = rope.windows(2).find(|l| (l[1].z..=l[0].z).contains(&z))?;
            let part = |a: i64, b: i64| a + (b - a) * (leg[0].z - z) / (leg[0].z - leg[1].z);
            Some((part(leg[0].x, leg[1].x), part(leg[0].y, leg[1].y)))
        };
        // Level ground, then a mountain that reaches nearly up to the cabins at two thirds of the way.
        let level = |_: i64, _: i64| Some(0);
        let steep = |_: i64, z: i64| Some(if z < -70_000_000 { 33_000_000 } else { 0 });
        let grounds: [&dyn Fn(i64, i64) -> Option<i64>; 2] = [&level, &steep];
        for (ground, hill) in grounds.into_iter().zip([false, true]) {
            for r in seat_runs(&e, &places_of(&e), &|p| Some(p), ground, 0) {
                let rope = &ropes[usize::try_from(r.slot).unwrap() - 1];
                let t = r.course.load().unwrap();
                // A lap: up, and down again the same way.
                for s in 0..t.period / 100_000 {
                    let (p, _) = t.at(s * 100_000).unwrap();
                    let floor = ground(p.x, p.z).unwrap();
                    // From the station to the first point it passes, and from the last, it comes down to the platform.
                    let aloft = (-87_000_000..=-10_000_000).contains(&p.z);
                    let near_a_cliff = hill && (-81_000_000..=-60_000_000).contains(&p.z);
                    assert!(
                        near_a_cliff || p.y >= floor + 449_000,
                        "slot {}: {p:?} over a floor at {floor}",
                        r.slot
                    );
                    if aloft && !hill {
                        let (x, y) = on(rope, p.z).expect("along its rope");
                        assert!((p.x - x).abs() <= 100_000, "slot {}: {p:?}, {x}", r.slot);
                        assert!(
                            (2_800_000..=3_500_000).contains(&(y - p.y)),
                            "slot {}: {p:?} under its rope at {y}",
                            r.slot
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn n14_a_big_wheels_gondolas_turn_round_and_two_wait_at_the_platform_together() {
        let e = entry("big_wheel.json");
        let registered = places_of(&e);
        let runs = seat_runs(&e, &registered, &|p| Some(p), &|_, _| Some(0), 0);
        assert_eq!(runs.len(), 16);
        let at_platform = |r: &SeatRun, t: Micros| {
            let s = r.course.load().unwrap().stopped(t).unwrap();
            s.is_some_and(|s| r.stops.iter().any(|(i, _)| *i == s.station))
        };
        // At the start the two bottom gondolas (1 and 2) stand at the platform within reach; the rest are aloft.
        let low: Vec<u64> = runs
            .iter()
            .filter(|r| at_platform(r, 0))
            .map(|r| r.slot)
            .collect();
        assert_eq!(low, vec![1, 2]);
        for r in &runs {
            assert_eq!(r.course.shape, Shape::Loop);
            assert_eq!(
                r.stops.len(),
                2,
                "two stations of the ring are at the platform"
            );
            assert!(
                r.stops
                    .iter()
                    .all(|(_, p)| p.place.height <= STANDARD_REACH)
            );
        }
        // #11813: whoever gets in is at the platform again within a few minutes (it took 45).
        for r in &runs {
            let t = r.course.load().unwrap();
            assert!(
                t.period < 5 * 60_000_000,
                "once round in {} s",
                t.period / 1_000_000
            );
        }
        // Each gondola comes round to the platform in its turn: gondola 9, at the top, after the wheel has turned half
        // way.
        let nine = &runs[8];
        let t = nine.course.load().unwrap();
        assert!(!at_platform(nine, 0));
        let stops: Vec<Micros> = t
            .legs
            .iter()
            .filter(|l| l.stop.is_some())
            .map(|l| l.start + 1)
            .collect();
        assert_eq!(stops.len(), 16, "it stops at every step");
        let first = stops.iter().position(|&s| at_platform(nine, s));
        assert_eq!(
            first,
            Some(8),
            "half the wheel round, eight steps, then the platform"
        );
        // The carousel's horses go round too, and get on and off where they stand.
        let c = entry("carousel.json");
        let horses = seat_runs(&c, &places_of(&c), &|p| Some(p), &|_, _| Some(0), 0);
        assert_eq!(horses.len(), 6);
        assert!(horses.iter().all(|r| r.stops.len() == 1));
    }

    /// How far `p` is from the line's middle `mid`, µm.
    fn from_mid(p: Vec3, mid: Vec3) -> i64 {
        let d = [p.x - mid.x, p.y - mid.y, p.z - mid.z].map(i128::from);
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).isqrt() as i64
    }

    /// #11118: a level ring's seats go round the circle their thing is made on, stand where it has them, and turn with
    /// it: over a whole turn each is where turning its declared point by the heading its course says has it.
    #[test]
    fn i11118_a_level_rings_seats_go_round_on_its_circle_and_turn_with_it() {
        let c = entry("carousel.json");
        let places = places_of(&c);
        let horses = seat_runs(&c, &places, &|p| Some(p), &|_, _| Some(0), 0);
        let mid = Vec3::new(0, 1_500_000, 0);
        let (mut inside, mut aside) = (0, 0);
        for r in &horses {
            let own = places[&r.slot].point;
            let t = r.course.load().unwrap();
            assert_eq!((t.at(0).unwrap().0, t.yaw(0).unwrap()), (own, Some(0)));
            let mut stood = Vec::new();
            for at in (0..t.period).step_by(50_000) {
                let p = t.at(at).unwrap().0;
                let yaw = t.yaw(at).unwrap().expect("a level ring says its heading");
                let turned = replica::pose::Quat::from_yaw_mdeg(yaw).unwrap();
                let there = turned.rotate(own).unwrap();
                inside = inside.max((3_000_000 - from_mid(p, mid)).abs());
                aside = aside.max(from_mid(p, there));
                if t.stopped(at).unwrap().is_some() && stood.last() != Some(&p) {
                    stood.push(p);
                }
            }
            // It stands where the horse is declared, and nowhere else (#11280).
            assert_eq!(stood, [own], "slot {}", r.slot);
            // Whoever sits down or gets up there faces as the horse declared there does, on a ring whose own rows say no
            // turn too (`places_of` gives none).
            let from = i64::try_from(r.slot).unwrap() - 1;
            for (_, p) in &r.stops {
                assert_eq!(p.yaw.rem_euclid(360_000), (6 - from) % 6 * 60_000);
                // The way it goes round: a quarter turn on from where it is seen from the middle.
                let (front, q) = (p.front().unwrap(), p.point);
                let along = (front.z / 1_000) * (q.x / 1_000) - (front.x / 1_000) * (q.z / 1_000);
                assert!(along > 2_990_000, "slot {}: {along}", r.slot);
            }
        }
        println!("#11118: at most {inside} µm off the circle, {aside} µm off the turned ring");
        assert!(inside <= 7_000, "{inside} µm off the circle");
        assert!(aside <= 8_000, "{aside} µm off the turned ring");
    }

    /// #11280: whoever sits on a level ring goes round. From any moment at which a seat may be boarded, it is turning
    /// within half a minute, all seats together; it then goes all the way round without a stop, and it turns for a third
    /// of the time at least. The shipped ring stood 3 minutes at each of six places, 2.5 s of turning between.
    #[test]
    fn i11280_whoever_sits_on_a_level_ring_goes_all_the_way_round() {
        let c = entry("carousel.json");
        let horses = seat_runs(&c, &places_of(&c), &|p| Some(p), &|_, _| Some(0), 0);
        let tables: Vec<Table> = horses.iter().map(|r| r.course.load().unwrap()).collect();
        assert_eq!(tables.len(), 6);
        let period = tables[0].period;
        let (mut stood, mut longest, mut turned, mut most) = (0, 0, 0_i64, 0);
        let mut was = tables[0].yaw(0).unwrap().unwrap();
        for at in (0..2 * period).step_by(50_000) {
            let still = tables.iter().map(|t| t.stopped(at).unwrap().is_some());
            let still: Vec<bool> = still.collect();
            assert!(still.iter().all(|s| *s == still[0]), "all together at {at}");
            let yaw = tables[0].yaw(at).unwrap().unwrap();
            if still[0] {
                stood += 50_000;
                longest = longest.max(stood);
                most = most.max(turned.abs());
                turned = 0;
            } else {
                stood = 0;
                turned += (yaw - was + 540_000).rem_euclid(360_000) - 180_000;
            }
            was = yaw;
        }
        println!(
            "#11280: a lap of {period} µs, {longest} µs of it standing, {most} millidegrees between"
        );
        assert!(longest <= 30_000_000, "it stands {longest} µs");
        assert!(most >= 700_000, "it goes {most} millidegrees round");
        assert!(
            3 * (period - longest) >= period,
            "{longest} of {period} µs standing"
        );
    }

    /// #11118: an upright ring keeps its stops between two seats' points and says no headings; its ways are round.
    /// Points on no circle are gone between straight, as before.
    #[test]
    fn i11118_an_upright_ring_is_round_and_a_ring_on_no_circle_stays_straight() {
        let w = entry("big_wheel.json");
        let places = places_of(&w);
        let runs = seat_runs(&w, &places, &|p| Some(p), &|_, _| Some(0), 0);
        // The middle of the seats' circle, 13 m over the lowest one: beside the hub, as each seat is beside its gondola's
        // middle (#12096).
        let low = places[&1].point;
        let mid = Vec3::new(low.x, low.y + 13_000_000, 0);
        let mut inside = 0;
        for r in &runs {
            assert!(r.course.going.ways.is_empty());
            let t = r.course.load().unwrap();
            for at in (0..t.period).step_by(50_000) {
                inside = inside.max((13_000_000 - from_mid(t.at(at).unwrap().0, mid)).abs());
            }
        }
        println!("#11118: a gondola at most {inside} µm off the wheel's circle");
        assert!(inside <= 65_000, "{inside} µm off the wheel's circle");
        // One horse of six moved out by 200 mm: a ring on no circle.
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds/rides");
        let text = std::fs::read_to_string(dir.join("carousel.json")).unwrap();
        let mut c = parse(&text).unwrap();
        let moved = |v: &mut Json| {
            let Json::Obj(top) = v else {
                panic!("an entry")
            };
            let slots = top.iter_mut().find(|(k, _)| k == "slots").unwrap();
            let Json::Obj(slots) = &mut slots.1 else {
                panic!("its slots")
            };
            let Json::Obj(one) = &mut slots[0].1 else {
                panic!("a slot")
            };
            let at = one.iter_mut().find(|(k, _)| k == "at_mm").unwrap();
            at.1 = parse("[3200, 1500, 0]").unwrap();
        };
        moved(&mut c);
        let places = places_of(&c);
        let runs = seat_runs(&c, &places, &|p| Some(p), &|_, _| Some(0), 0);
        assert_eq!(runs.len(), 6);
        for r in &runs {
            assert!(r.course.going.ways.is_empty());
            assert_eq!(r.course.stations.len(), 6, "each a stop, straight between");
        }
        let between = mid_of(places[&6].point, places[&1].point);
        assert_eq!(runs[0].course.stations[0].at, between);
    }

    fn mid_of(a: Vec3, b: Vec3) -> Vec3 {
        super::mid(a, b)
    }

    /// #10108: no published kind's seat runs out of the thing it belongs to. A ride's `stops` are where its seats go,
    /// so a kind that names the two steps of a cab as its stops has its seats carried out through the cab's side.
    #[test]
    fn i10108_no_published_rides_seat_leaves_its_thing() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
        let mut files = Vec::new();
        for family in std::fs::read_dir(root).unwrap() {
            let family = family.unwrap().path();
            if family.is_dir() {
                files.extend(
                    std::fs::read_dir(family)
                        .unwrap()
                        .map(|f| f.unwrap().path()),
                );
            }
        }
        files.retain(|f| f.extension().is_some_and(|e| e == "json"));
        files.sort();
        let mut ran = 0;
        let mut out = Vec::new();
        for f in &files {
            let e = parse(&std::fs::read_to_string(f).unwrap()).unwrap();
            if e.get("ride").is_none() {
                continue;
            }
            let size = at_mm(e.get("geometry").unwrap().get("bounds_mm")).unwrap();
            // A cabin's seat at a station may stand up to a metre past the edge of the thing's box.
            let past = |at: i64, wide: i64| at.abs() > wide / 2 + 1_000_000;
            for r in seat_runs(&e, &places_of(&e), &|p| Some(p), &|_, _| Some(0), 0) {
                ran += 1;
                for s in &r.course.stations {
                    if past(s.at.x, size.x) || past(s.at.z, size.z) {
                        out.push(format!("{} slot {}: {:?}", f.display(), r.slot, s.at));
                    }
                }
            }
        }
        // The cable car's 2 cabins, the big wheel's 16 gondolas and the carousel's 6 horses at least.
        assert!(ran >= 24, "{ran} places run");
        assert!(out.is_empty(), "{out:#?}");
    }

    /// N14 review: a slot is boarded at its own stations, marked by index, and stands its rider at the registered
    /// place's stand point there, as registration placed it (moved clear of a wall, or on a turned ride), never by
    /// matching recomputed points.
    #[test]
    fn n14_own_stations_are_marked_and_stand_the_rider_where_the_place_was_registered() {
        let near = |a: Vec3, b: Vec3| (a.x - b.x).abs() <= 1 && (a.z - b.z).abs() <= 1;
        // The cable car, its red cabin's stand point moved 500 mm at registration: its own stop is station 0, and the
        // rider is set down at the moved point there; at the mountain at the mountain station's.
        let e = entry("cable_car.json");
        let mut registered = places_of(&e);
        registered.get_mut(&1).unwrap().place.stand[0] += 500_000;
        let moved = registered[&1].stand().unwrap();
        let runs = seat_runs(&e, &registered, &|p| Some(p), &|_, _| Some(0), 0);
        let red = runs.iter().find(|r| r.slot == 1).unwrap();
        assert_eq!(red.own, std::collections::BTreeSet::from([0]));
        assert!(near(red.stops[0].1.stand().unwrap(), moved));
        assert!(near(
            red.stops[1].1.stand().unwrap(),
            Vec3::new(8_100_000, 0, -93_100_000)
        ));
        // The big wheel turned 37° where it stands: every station within reach is its own, and each stands the rider at
        // the registered stand point to the micrometre's rounding.
        let e = entry("big_wheel.json");
        let q = replica::pose::Quat::from_yaw_mdeg(37_000).unwrap();
        let registered: BTreeMap<u64, PlaceAt> = places_of(&e)
            .into_iter()
            .map(|(n, mut p)| {
                p.point = q.rotate(p.point).unwrap();
                p.facing = q;
                (n, p)
            })
            .collect();
        let runs = seat_runs(&e, &registered, &|p| q.rotate(p).ok(), &|_, _| Some(0), 0);
        for r in &runs {
            assert_eq!(r.own.len(), 2, "slot {}", r.slot);
            let own = registered[&r.slot].stand().unwrap();
            for (i, p) in &r.stops {
                assert!(r.own.contains(i));
                assert!(near(p.stand().unwrap(), own), "slot {} station {i}", r.slot);
            }
        }
    }
}
