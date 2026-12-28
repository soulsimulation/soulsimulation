//! Where a world's rowing punts are moored (#3603): today's punt/1 search (`packages/engine-mars/src/punt.ts`), ported
//! to the open ground's waters and terrain. One punt per standing water (a ring; a river drawn as a line and a width
//! has none, as today). Its shore edges are tried longest first, each edge at least 7 m: the punt's home is 2.2 m
//! out from the edge's middle, on the water's level; the boarding plank's dry end 0.9 m in from it, and each rider's
//! exit 1.45 m in and 0.85 m to either side. Its own route is today's loop, 2.2 m to 10 m out and back, sized 5, 4, 3
//! or 2 m until the whole hull stays on water deep enough to float it at every second of the loop, as a course: the
//! home a stop where riders board for 30 s, the loop rowed at today's pace (at most 0.6 m/s). The plank and both exits
//! need dry ground, a standing disc of it round each.
//!
//! Integer arithmetic only (T4): the loop's 16 directions are a fixed table, no platform `sin` or `cos`.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use super::{Course, Shape, Station};
use crate::ground::scene::{Solid, wet};
use crate::ground::{Terrain, Water};
use replica::effects::{Refusal, read_id};
use replica::encode::Value;
use replica::ids::Id;
use replica::pose::Vec3;
use replica::sky::{as_int, int};
use replica::time::Micros;

type Xz = [i64; 2];

/// Water at least this deep floats a punt, µm (today's 0.12 m).
pub const FLOAT_DEPTH: i64 = 120_000;
/// The hull's reach from its centre, µm: 16 points at 1.75 m round it stay on floating water.
pub const HULL: i64 = 1_750_000;
/// How long the punt waits at its home for riders, µs (today's 30 s).
pub const BOARDING: i64 = 30_000_000;
/// The loop's time, today's 150 s, and the fastest it is rowed, µm a second (today's 0.6 m/s).
pub const LAP: i64 = 150_000_000;
pub const ROWING: i64 = 600_000;

/// cos and sin of k/16 of a turn, parts per million.
pub(super) const TURN16: [(i64, i64); 16] = [
    (1_000_000, 0),
    (923_880, 382_683),
    (707_107, 707_107),
    (382_683, 923_880),
    (0, 1_000_000),
    (-382_683, 923_880),
    (-707_107, 707_107),
    (-923_880, 382_683),
    (-1_000_000, 0),
    (-923_880, -382_683),
    (-707_107, -707_107),
    (-382_683, -923_880),
    (0, -1_000_000),
    (382_683, -923_880),
    (707_107, -707_107),
    (923_880, -382_683),
];

/// A punt's mooring: its water, its home on the water (µm, at the water's level), the direction from the bank out
/// over the water (parts per million), the boarding plank's dry end, each rider's exit, and its own course.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mooring {
    pub water: Id,
    pub home: Vec3,
    pub out: Xz,
    pub door: Vec3,
    pub exits: [Vec3; 2],
    pub course: Course,
}

fn inside(r: &[Xz], p: Xz) -> bool {
    let mut c = false;
    for k in 0..r.len() {
        let (a, b) = (r[k], r[(k + 1) % r.len()]);
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let lhs = i128::from(p[0] - a[0]) * i128::from(b[1] - a[1]);
            let rhs = i128::from(b[0] - a[0]) * i128::from(p[1] - a[1]);
            if (b[1] > a[1] && lhs < rhs) || (b[1] < a[1] && lhs > rhs) {
                c = !c;
            }
        }
    }
    c
}

/// `v` scaled by `ppm` parts per million, rounded.
pub(super) fn ppm(v: i64, ppm: i64) -> i64 {
    let n = i128::from(v) * i128::from(ppm);
    i64::try_from(if n >= 0 {
        (n + 500_000) / 1_000_000
    } else {
        -((-n + 500_000) / 1_000_000)
    })
    .unwrap_or(0)
}

/// The moorings of `waters` over `terrain` (none: the open ground is flat at 0), one per water that has one, in the
/// waters' order. `clear(p)`: whether a body may stand at dry point `p` (no solid there).
pub fn moorings(
    waters: &[Water],
    terrain: Option<&Terrain>,
    clear: impl Fn(Vec3) -> bool,
) -> Vec<Mooring> {
    waters
        .iter()
        .filter(|w| w.ring.len() >= 3)
        .filter_map(|w| mooring(w, terrain, &clear))
        .collect()
}

/// The moorings of the open ground `ground` of `tree` (#3603): its terrain and the standing waters among its places.
/// No thing is read: a plank among furniture is not refused yet (today's obstacle check).
pub fn moorings_of(tree: &replica::tree::Tree, ground: Id) -> Result<Vec<Mooring>, String> {
    let (waters, terrain) = waters_of(tree, ground)?;
    Ok(moorings(&waters, terrain.as_ref(), |_| true))
}

/// Whether a place with these `fields` is a water that boats lie on ([`waters_of`]).
pub fn is_water(fields: &BTreeMap<u64, replica::encode::Value>) -> bool {
    matches!(fields.get(&crate::ground::scene::F_PLACE_OF),
        Some(replica::encode::Value::Text(t)) if t.as_str() == "eden:water")
}

/// The standing and running waters among the places of the open ground `ground` of `tree`, and its terrain.
pub fn waters_of(
    tree: &replica::tree::Tree,
    ground: Id,
) -> Result<(Vec<Water>, Option<Terrain>), String> {
    let terrain = Terrain::of(tree, ground)?;
    let gh = tree.handle(ground).ok_or("no ground")?;
    let mut waters = Vec::new();
    for &c in tree.children(gh).unwrap_or(&[]) {
        if !tree.node(c).is_some_and(|n| is_water(n.fields())) {
            continue;
        }
        let s = crate::ground::Scene::of_child(tree, gh, c, terrain.as_ref())?;
        waters.extend(s.waters);
    }
    Ok((waters, terrain))
}

/// cos and sin of k/32 of a turn, parts per million (today's 32 plank directions).
fn turn32(k: usize) -> (i64, i64) {
    const Q: [i64; 9] = [
        1_000_000, 980_785, 923_880, 831_470, 707_107, 555_570, 382_683, 195_090, 0,
    ];
    let k = k % 32;
    let (c, s) = match k / 8 {
        0 => (Q[k % 8], Q[8 - k % 8]),
        1 => (-Q[8 - k % 8], Q[k % 8]),
        2 => (-Q[k % 8], -Q[8 - k % 8]),
        _ => (Q[8 - k % 8], -Q[k % 8]),
    };
    (c, s)
}

fn mooring(w: &Water, terrain: Option<&Terrain>, clear: &impl Fn(Vec3) -> bool) -> Option<Mooring> {
    let ground = |x: i64, z: i64| terrain.and_then(|t| t.height_at(x, z)).unwrap_or(0);
    let wet = |x: i64, z: i64| inside(&w.ring, [x, z]) && w.level - ground(x, z) >= FLOAT_DEPTH;
    // Dry bank: off the water, or ground inside its outline that the water does not cover.
    let bank = |x: i64, z: i64| {
        (!inside(&w.ring, [x, z]) || ground(x, z) >= w.level).then(|| Vec3::new(x, ground(x, z), z))
    };
    let dry = |p: Xz| -> Option<Vec3> {
        let v = bank(p[0], p[1])?;
        let disc = TURN16
            .iter()
            .step_by(2)
            .all(|&(c, s)| bank(p[0] + ppm(300_000, c), p[1] + ppm(300_000, s)).is_some());
        (disc && clear(v)).then_some(v)
    };
    let floats = |p: Vec3| {
        TURN16
            .iter()
            .all(|&(c, s)| wet(p.x + ppm(HULL, c), p.z + ppm(HULL, s)))
    };
    // Today's loop from `home`, `n` out over the water and `t` along the bank, at radius 5, 4, 3 or 2 m: the first
    // whose hull floats at every second of it.
    let looped = |home: Vec3, n: Xz, t: Xz| -> Option<Course> {
        for radius in [5_000_000i64, 4_000_000, 3_000_000, 2_000_000] {
            let key = |k: usize| {
                let (c, s) = TURN16[k % 16];
                let out = radius - ppm(radius, c);
                let along = ppm(ppm(radius, 650_000), s);
                Vec3::new(
                    home.x + ppm(out, n[0]) + ppm(along, t[0]),
                    w.level,
                    home.z + ppm(out, n[1]) + ppm(along, t[1]),
                )
            };
            let stations: Vec<Station> = (0..16)
                .map(|k| Station {
                    at: key(k),
                    dwell: if k == 0 { BOARDING } else { 0 },
                })
                .collect();
            let length: i64 = (0..16)
                .map(|k| {
                    let (p, q) = (key(k), key(k + 1));
                    let d = [i128::from(q.x - p.x), i128::from(q.z - p.z)];
                    (d[0] * d[0] + d[1] * d[1]).isqrt() as i64
                })
                .sum();
            let course = Course {
                stations,
                shape: Shape::Loop,
                speed: (length * 1_000_000 / LAP).clamp(1, ROWING),
                t0: 0,
                within: LAP * 4,
                going: Default::default(),
            };
            let Ok(table) = course.load() else { continue };
            let mut at = 0;
            let mut ok = true;
            while at < table.period {
                if !table.at(at).is_ok_and(|(p, _)| floats(p)) {
                    ok = false;
                    break;
                }
                at += 1_000_000;
            }
            if ok {
                return Some(course);
            }
        }
        None
    };
    let r = &w.ring;
    let area: i128 = (0..r.len())
        .map(|i| {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            i128::from(a[0]) * i128::from(b[1]) - i128::from(b[0]) * i128::from(a[1])
        })
        .sum();
    let sign: i64 = if area > 0 { 1 } else { -1 };
    let mut edges: Vec<(i64, usize)> = (0..r.len())
        .map(|i| {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            let d = [i128::from(b[0] - a[0]), i128::from(b[1] - a[1])];
            ((d[0] * d[0] + d[1] * d[1]).isqrt() as i64, i)
        })
        .collect();
    edges.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for (len, i) in edges {
        if len < 7_000_000 {
            break;
        }
        let (a, b) = (r[i], r[(i + 1) % r.len()]);
        // Unit directions in parts per million: along the edge, and out over the water.
        let t = [
            (b[0] - a[0]) * 1_000_000 / len,
            (b[1] - a[1]) * 1_000_000 / len,
        ];
        let n = [-t[1] * sign, t[0] * sign];
        let mid = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
        let at = |inward: i64, along: i64| {
            [
                mid[0] + ppm(inward, n[0]) + ppm(along, t[0]),
                mid[1] + ppm(inward, n[1]) + ppm(along, t[1]),
            ]
        };
        let (Some(door), Some(ea), Some(eb)) = (
            dry(at(-900_000, 0)),
            dry(at(-1_450_000, -850_000)),
            dry(at(-1_450_000, 850_000)),
        ) else {
            continue;
        };
        let h = at(2_200_000, 0);
        let home = Vec3::new(h[0], w.level, h[1]);
        if let Some(course) = looped(home, n, t) {
            return Some(Mooring {
                water: w.place,
                home,
                out: n,
                door,
                exits: [ea, eb],
                course,
            });
        }
    }
    shelf(w, &floats, &dry, &looped)
}

/// Today's shelf search (L1): a water whose long sides all have shallows wider than a plank, at most 200 m by 200 m:
/// every home on a 0.5 m lattice where the hull floats, nearest the water's middle first, its plank's dry end in any
/// of 32 directions 3.1 m out (today also tries 2.8, 2.5 and 2.2 m; the punt's kind has its plank at 3.1 m, as the
/// shore search's punts have it); at most 400 loops tried.
fn shelf(
    w: &Water,
    floats: &impl Fn(Vec3) -> bool,
    dry: &impl Fn(Xz) -> Option<Vec3>,
    looped: &impl Fn(Vec3, Xz, Xz) -> Option<Course>,
) -> Option<Mooring> {
    let r = &w.ring;
    let (x0, x1) = (r.iter().map(|p| p[0]).min()?, r.iter().map(|p| p[0]).max()?);
    let (z0, z1) = (r.iter().map(|p| p[1]).min()?, r.iter().map(|p| p[1]).max()?);
    if i128::from(x1 - x0) * i128::from(z1 - z0) > 40_000 * 1_000_000_000_000 {
        return None;
    }
    let k = r.len() as i64;
    let (cx, cz) = (
        r.iter().map(|p| p[0]).sum::<i64>() / k,
        r.iter().map(|p| p[1]).sum::<i64>() / k,
    );
    const S: i64 = 500_000;
    let mut homes = Vec::new();
    let mut z = z0;
    while z <= z1 + S {
        let mut x = x0;
        while x <= x1 + S {
            let h = Vec3::new(x, w.level, z);
            if inside(r, [x, z]) && floats(h) {
                homes.push(h);
            }
            x += S;
        }
        z += S;
    }
    let d2 = |h: &Vec3| {
        let (dx, dz) = (i128::from(h.x - cx), i128::from(h.z - cz));
        dx * dx + dz * dz
    };
    homes.sort_by(|a, b| d2(a).cmp(&d2(b)).then(a.x.cmp(&b.x)).then(a.z.cmp(&b.z)));
    let mut tried = 0;
    for home in homes {
        for k in 0..32 {
            let (c, s) = turn32(k);
            let (d, t) = ([c, s], [-s, c]);
            let n = [-c, -s];
            for out in [3_100_000i64] {
                let at = |o: i64, along: i64| {
                    [
                        home.x + ppm(o, d[0]) + ppm(along, t[0]),
                        home.z + ppm(o, d[1]) + ppm(along, t[1]),
                    ]
                };
                let Some(door) = dry(at(out, 0)) else {
                    continue;
                };
                let (Some(ea), Some(eb)) = (
                    dry(at(out + 550_000, -850_000)),
                    dry(at(out + 550_000, 850_000)),
                ) else {
                    continue;
                };
                if let Some(course) = looped(home, n, t) {
                    return Some(Mooring {
                        water: w.place,
                        home,
                        out: n,
                        door,
                        exits: [ea, eb],
                        course,
                    });
                }
                tried += 1;
                if tried > 400 {
                    return None;
                }
                break;
            }
        }
    }
    None
}

// Steering (#3603): today's `carrier_steer` on a punt (`mars/viewer/engine/vehicles/carrier.ts`). A seated rider
// steers toward a point: one straight leg over water deep enough to float it, ending 3 m short of the first shore on
// the way. Landing rows it back along its wake, then on round the rest of the lap it left, to its home. Every steer is
// a new course run once ([`Shape::Once`]) from where the punt is, so every copy reads the same positions.

/// The farthest from its home a punt is steered toward, µm (today's 1200 m).
pub const STEER_RANGE: i64 = 1_200_000_000;
/// A steered leg ends this far short of the first shore on its way, µm (today's 3 m).
pub const SHORT_OF_SHORE: i64 = 3_000_000;

/// A punt steered off its own loop: who steers it, the loop it left (its home is the loop's first station), the world
/// time it left it, and where each steer started (its wake), oldest first. Kept as the punt's
/// [`replica::schedule::F_STEER`] field, `{1: by, 2: own course, 3: left µs, 4: [[x, y, z] …]}`; an empty map while it
/// is on its own loop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Steer {
    pub by: Id,
    pub own: Course,
    pub left: Micros,
    pub wake: Vec<Vec3>,
}

impl Steer {
    /// The punt's home: its own loop's first station.
    pub fn home(&self) -> Vec3 {
        self.own.stations.first().map_or(Vec3::ZERO, |s| s.at)
    }

    pub fn to_value(&self) -> Value {
        let xyz = |p: &Vec3| Value::Array(vec![int(p.x), int(p.y), int(p.z)]);
        Value::Map(BTreeMap::from([
            (1, self.by.to_value()),
            (2, self.own.to_value()),
            (3, int(self.left)),
            (4, Value::Array(self.wake.iter().map(xyz).collect())),
        ]))
    }

    /// The steer a punt's field holds; `None` for an empty map (on its own loop) or anything else.
    pub fn read(v: &Value) -> Option<Steer> {
        let Value::Map(m) = v else { return None };
        let Value::Array(wake) = m.get(&4)? else {
            return None;
        };
        let wake = wake
            .iter()
            .map(|p| match p {
                Value::Array(p) => match p.as_slice() {
                    [x, y, z] => Some(Vec3::new(as_int(x)?, as_int(y)?, as_int(z)?)),
                    _ => None,
                },
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Steer {
            by: read_id(m.get(&1)?).ok()?,
            own: Course::read(m.get(&2)?)?,
            left: as_int(m.get(&3)?)?,
            wake,
        })
    }
}

/// Whether the hull's middle at (x, z) is on water deep enough to float it, of any of `waters`.
pub fn floating(waters: &[Water], terrain: Option<&Terrain>, x: i64, z: i64) -> bool {
    floats_at(waters, terrain, x, z).is_some()
}

/// The level of the water that floats a hull with its middle at (x, z) ([`floating`]), the highest of them: standing
/// water, or running water within its width.
pub fn floats_at(waters: &[Water], terrain: Option<&Terrain>, x: i64, z: i64) -> Option<i64> {
    let ground = terrain.and_then(|t| t.height_at(x, z)).unwrap_or(0);
    waters
        .iter()
        .filter(|w| w.level - ground >= FLOAT_DEPTH && wet([*w], [x, z]))
        .map(|w| w.level)
        .max()
}

/// The level, µm, of the water that floats a thing with its middle at (x, z) (#11249): [`floats_at`].
pub fn level_at(waters: &[Water], terrain: Option<&Terrain>, x: i64, z: i64) -> Option<i64> {
    floats_at(waters, terrain, x, z)
}

/// Where a punt at `from` can row toward `to` in a straight line over water (today's `waterReach`): `to` itself, or the
/// last whole metre of floating water [`SHORT_OF_SHORE`] short of the first shore on the way; `None` when that leaves
/// it less than 2 m to go. Within half a metre it stays where it is.
pub fn reach(waters: &[Water], terrain: Option<&Terrain>, from: Vec3, to: Xz) -> Option<Vec3> {
    let (dx, dz) = (i128::from(to[0] - from.x), i128::from(to[1] - from.z));
    let len = (dx * dx + dz * dz).isqrt() as i64;
    if len < 500_000 {
        return Some(from);
    }
    let along = |s: i64| {
        let k = |d: i128| (d * i128::from(s) / i128::from(len)) as i64;
        Vec3::new(from.x + k(dx), from.y, from.z + k(dz))
    };
    let mut ok = 0;
    let mut s = 1_000_000;
    while s <= len {
        let p = along(s);
        if !floating(waters, terrain, p.x, p.z) {
            break;
        }
        ok = s;
        s += 1_000_000;
    }
    if ok >= len - 1_000_000 {
        return Some(Vec3::new(to[0], from.y, to[1]));
    }
    let keep = ok - SHORT_OF_SHORE;
    (keep >= 2_000_000).then(|| along(keep))
}

/// A hull on the water, for the way it takes ([`reach_whole`]): half its width and half its length, µm; and half the width of
/// all of it, its oars out: it goes by another as far off as that where it has the room ([`round`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hull {
    pub half: Xz,
    pub wide: i64,
}

impl Hull {
    /// As large as a round is laid out for ([`HULL`]).
    pub const ROUND: Hull = Hull {
        half: [HULL; 2],
        wide: HULL,
    };

    /// All of it, its oars out.
    pub fn out(self) -> Hull {
        Hull {
            half: [self.wide, self.half[1]],
            ..self
        }
    }
}

/// What keeps a hull from the way it is to take: the land, or the box of that number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shut {
    Land,
    Box(usize),
}

/// How far a hull stays from what lies ahead of it, and beside a box it passes, µm.
const CLEAR_AHEAD: i64 = 500_000;
const CLEAR_BESIDE: i64 = 100_000;
/// What one that lies beside the way of another leaves it to spare, µm: more than a hull keeps beside it.
pub const SPARE: i64 = 3 * CLEAR_BESIDE;
/// What begins this high over the water or higher (a bridge) shuts no way, µm: how much room those under it need is not
/// looked at, as before.
const OVERHEAD: i64 = 1_000_000;
/// Its lanes, and the points of each, lie this far apart at most, µm.
const LANE: i64 = 1_000_000;

/// A straight way over the water: where it begins and where it goes, by how far a point lies ahead on it and to its side.
struct Ahead {
    from: Xz,
    d: Xz,
    len: i128,
}

impl Ahead {
    /// `None` where both are one point.
    fn of(from: Vec3, to: Xz) -> Option<Ahead> {
        let d = [to[0] - from.x, to[1] - from.z];
        let len = (i128::from(d[0]).pow(2) + i128::from(d[1]).pow(2)).isqrt();
        (len > 0).then_some(Ahead {
            from: [from.x, from.z],
            d,
            len,
        })
    }

    /// `p`, so far ahead of its beginning and so far to its side.
    fn lies(&self, p: Xz) -> Xz {
        let part = |a: i64, b: i64| (i128::from(a) * i128::from(b)) / self.len;
        let q = [p[0] - self.from[0], p[1] - self.from[1]];
        [
            part(q[0], self.d[0]) + part(q[1], self.d[1]),
            part(q[1], self.d[0]) - part(q[0], self.d[1]),
        ]
        .map(|v| v as i64)
    }

    /// The point that lies `ahead` of its beginning and `side` to its side ([`Ahead::lies`], the other way round).
    fn point(&self, [ahead, side]: Xz) -> Xz {
        let part = |a: i64, b: i64| (i128::from(a) * i128::from(b)) / self.len;
        [
            self.from[0] + (part(self.d[0], ahead) - part(self.d[1], side)) as i64,
            self.from[1] + (part(self.d[1], ahead) + part(self.d[0], side)) as i64,
        ]
    }
}

/// The room `hull` takes up at `at`, its front toward `to`, until it has come `far` that way: a box at the water there.
/// `None` where `to` is `at` itself, so that it has no front.
pub fn takes_up(at: Vec3, to: Xz, far: i64, hull: Hull) -> Option<Solid> {
    let way = Ahead::of(at, to)?;
    let [half, front] = hull.half;
    let corners = [
        [-front, -half],
        [far + front, -half],
        [far + front, half],
        [-front, half],
    ];
    Some(Solid {
        ring: corners.map(|c| way.point(c)),
        y0: at.y,
        y1: at.y + FLOAT_DEPTH,
        loose: false,
        lying: false,
    })
}

/// Whether nothing of `boxes` is in the water `hull` takes up at `at` with its front toward `to`: whether it can turn there.
pub fn clear_at(at: Vec3, to: Xz, hull: Hull, boxes: &[&Solid]) -> bool {
    let Some(way) = Ahead::of(at, to) else {
        return true;
    };
    let [half, front] = hull.half;
    let more = half + front + LEAST;
    let bb = [at.x - more, at.z - more, at.x + more, at.z + more];
    let near = |b: &&&Solid| in_reach(b, at) && reaches(b, bb);
    let lies = |b: &&Solid| within(&b.ring.map(|p| way.lies(p)), half);
    let mut all = boxes.iter().filter(near).filter_map(lies);
    !all.any(|(a, b)| a < front && b > -front)
}

/// More than a point's place on a way is off by, some tens of metres from where that begins, µm.
const LEAST: i64 = 1_000;

/// Whether `b` may reach into `bb` (x and z, µm: least, then most), by its own least and most: asked first of a town's many
/// boxes, for where one lies on a way takes ten times as long to say.
fn reaches(b: &Solid, bb: [i64; 4]) -> bool {
    let over =
        |k: usize| b.ring.iter().any(|p| p[k] >= bb[k]) && b.ring.iter().any(|p| p[k] <= bb[k + 2]);
    over(0) && over(1)
}

/// Whether a boat that lies at `at` would touch `b`, were it there: neither under the water nor over all of the boat.
fn in_reach(b: &Solid, at: Vec3) -> bool {
    b.y1 > at.y - FLOAT_DEPTH && b.y0 < at.y + OVERHEAD
}

/// How far beside its middle it already has what it lies against, µm: that much nearer is no nearer.
const TOUCHES: i64 = 50_000;

/// The first of `boxes` that `hull` comes to on the straight way from `from` toward `to`, however far that is, with how far
/// ahead of `from` it begins (#11552). What is beside it where it lies, its own bank and jetty, is met only where its way
/// brings that nearer to its middle: it goes along it and away from it, never into it.
pub fn first_box(from: Vec3, to: Xz, hull: Hull, boxes: &[&Solid]) -> Option<(usize, i64)> {
    first_before(from, to, hull, boxes, None)
}

/// [`first_box`]; with `room`, of those alone that begin nearer than that.
fn first_before(
    from: Vec3,
    to: Xz,
    hull: Hull,
    boxes: &[&Solid],
    room: Option<i64>,
) -> Option<(usize, i64)> {
    let way = Ahead::of(from, to)?;
    let [half, front] = hull.half;
    let bb = room.map(|room| {
        let [x, z] = way.point([room.max(0), 0]);
        let more = half + CLEAR_BESIDE + LEAST;
        [
            from.x.min(x) - more,
            from.z.min(z) - more,
            from.x.max(x) + more,
            from.z.max(z) + more,
        ]
    });
    let mut first: Option<(usize, i64)> = None;
    for (n, b) in boxes.iter().enumerate() {
        if !in_reach(b, from) || bb.is_some_and(|bb| !reaches(b, bb)) {
            continue;
        }
        let ring = b.ring.map(|p| way.lies(p));
        let over = |side: i64| within(&ring, side);
        let Some((near, _)) = over(half + CLEAR_BESIDE) else {
            continue;
        };
        let near = match near > front {
            true => near,
            false => {
                let Some((l, r)) = within(&ring.map(|[ahead, side]| [side, ahead]), front) else {
                    continue;
                };
                // How far beside its middle that is now, from its bow to its stern.
                let beside = l.max(-r).max(0);
                let nearer = match beside >= half {
                    true => half,
                    false => (beside - TOUCHES).max(0),
                };
                match over(nearer) {
                    Some((a, _)) if a > 0 => a,
                    _ => continue,
                }
            }
        };
        if first.is_none_or(|(_, least)| near < least) {
            first = Some((n, near));
        }
    }
    first
}

/// No leg of its own is shorter ([`reach`] goes no shorter one), µm.
const SHORT: i64 = 500_000;
/// How far to the side of its straight way a hull goes at most to come round something, µm: whoever asks for a way round
/// knows what lies as near as that.
pub const ASIDE: i64 = 20_000_000;
/// How many things on one straight way it goes round.
const ROUNDS: usize = 8;

/// What lies about the way of a hull.
#[derive(Clone, Copy)]
pub struct There<'a> {
    /// All of it, and the same with the oars of each out.
    pub boxes: &'a [&'a Solid],
    pub out: &'a [&'a Solid],
    /// Those of `boxes` that are boats: somebody may sit in one.
    pub boats: &'a [&'a Solid],
    /// Where the hull has its own berth, against a jetty or a bank.
    pub berth: Option<Vec3>,
}

impl There<'_> {
    /// Whether the straight leg of `hull` from `here` to `p` is open to all of it ([`reach_whole`]), with the room to turn at
    /// `here`; where it `lies` against something there, only clear of the boats, as it is pushed off a jetty. Into its berth
    /// it comes as it goes out of it: along what it lies against there, a bank or a jetty, and through no boat.
    pub fn open(
        &self,
        ground: (&[Water], Option<&Terrain>, Option<&Terrain>),
        (here, p): (Vec3, Vec3),
        hull: Hull,
        lies: bool,
    ) -> bool {
        let on = [p.x, p.z];
        clear_at(here, on, hull, if lies { self.boats } else { self.boxes })
            && (reach_whole(ground, here, on, hull, self.boxes) == Ok(p)
                || self.berth == Some(p)
                    && !meets(here, p, hull, (self.boats, 0))
                    && reach_whole(ground, p, [here.x, here.z], hull, self.boxes) == Ok(here))
    }
}

/// How far `b` is from `a`, µm.
fn apart(a: Vec3, b: Vec3) -> i64 {
    let d = [b.x - a.x, b.z - a.z].map(i128::from);
    (d[0] * d[0] + d[1] * d[1]).isqrt() as i64
}

/// Whether `hull` comes to one of `boxes` before it stops at `p`, or nearer to it than `clear`.
fn meets(here: Vec3, p: Vec3, hull: Hull, (boxes, clear): (&[&Solid], i64)) -> bool {
    let room = apart(here, p) + hull.half[1] + clear;
    first_before(here, [p.x, p.z], hull, boxes, Some(room)).is_some_and(|(_, near)| near < room)
}

/// The way of `hull` from `from` toward `to`, round what lies there (#11552): the points it goes through, the last as far as
/// it would come with none of `boxes` there ([`reach_whole`]), each leg open to all of it. Where one of them leaves it no
/// room to go by, the last is before that one, whose number comes with it; not where it was to come to that one itself, as
/// one is that lies at the end of its way.
pub fn through(
    ground: (&[Water], Option<&Terrain>, Option<&Terrain>),
    from: Vec3,
    to: Xz,
    hull: Hull,
    there: &There<'_>,
) -> Result<(Vec<Vec3>, Option<usize>), Shut> {
    let boxes = there.boxes;
    let open = reach_whole(ground, from, to, hull, &[]).ok();
    let (mut points, mut here, end) = match (off_shore(ground, from, to, hull, boxes, open), open) {
        (Some((off, end)), _) => (vec![off], off, end),
        (None, Some(end)) => (Vec::new(), from, end),
        (None, None) => {
            let far = reach(ground.0, ground.1, from, to);
            return match far.and_then(|p| among(ground, from, [p.x, p.z], hull, there)) {
                Some(way) => Ok((way, None)),
                None => reach_whole(ground, from, to, hull, boxes).map(|end| (vec![end], None)),
            };
        }
    };
    if reach_whole(ground, here, to, hull, boxes) == Ok(end) {
        points.push(end);
        return Ok((points, None));
    }
    let on = [end.x, end.z];
    let (off, begins) = (points.clone(), here);
    for _ in 0..ROUNDS {
        let Some(turns) = by(ground, here, on, hull, there, false) else {
            break;
        };
        points.extend(turns);
        here = points.last().copied().unwrap_or(from);
        if reach_whole(ground, here, on, hull, boxes) == Ok(end) {
            points.push(end);
            return Ok((points, None));
        }
    }
    let shut = first_box(here, on, hull, boxes).filter(|&(n, _)| {
        let way = Ahead::of(here, on);
        way.is_some_and(|way| {
            let past = boxes[n].ring.map(|p| way.lies(p)[0]).into_iter().max();
            past.is_some_and(|past| i128::from(past + hull.half[1] + CLEAR_AHEAD) < way.len)
        })
    });
    // Not one after the other: among all that lie there, then; to where its middle would come straight ahead, where its side
    // would not, as by the head of a jetty that lies across its bow.
    let farther = || {
        let far = reach(ground.0, ground.1, begins, to).filter(|p| *p != end)?;
        among(ground, begins, [far.x, far.z], hull, there)
    };
    if let Some(way) = among(ground, begins, on, hull, there).or_else(farther) {
        return Ok((off.into_iter().chain(way).collect(), None));
    }
    match reach_whole(ground, here, on, hull, boxes) {
        Ok(p) if p != here => points.push(p),
        Err(shut) if points.is_empty() => return Err(shut),
        _ => {}
    }
    Ok((points, shut.map(|(n, _)| n)))
}

/// How many legs [`among`] tries at most, and how many corners it goes by.
const TRIES: usize = 240;
const CORNERS: usize = 240;
/// How far the legs go that [`among`] looks along at most, all together, for a way of `len`, µm.
fn most(len: i64) -> i64 {
    (400_000_000 + 3 * len).min(2_000_000_000)
}
/// How much longer a way may be that comes out of its berth without turning over the jetty, µm.
const SWING: i64 = ASIDE;

/// The shortest way of `hull` from `from` to `to` among what lies `there` so close to each other that it can't go round them
/// one after the other ([`through`]), as boats do in a harbour: from corner to corner of theirs, and `to` the last point.
/// Each leg is open to all of it, with the room to turn ([`There::open`]). Out of its berth it swings over what is no boat
/// where that spares it [`SWING`]. `None` where there is no such way, or none that is found within [`TRIES`].
pub fn among(
    ground: (&[Water], Option<&Terrain>, Option<&Terrain>),
    from: Vec3,
    to: Xz,
    hull: Hull,
    there: &There<'_>,
) -> Option<Vec<Vec3>> {
    search(ground, from, to, hull, there, &mut (0, 0))
}

/// [`among`], with how many legs it has `spent` and how far those went that it looked along.
fn search(
    ground: (&[Water], Option<&Terrain>, Option<&Terrain>),
    from: Vec3,
    to: Xz,
    hull: Hull,
    there: &There<'_>,
    spent: &mut (usize, i64),
) -> Option<Vec<Vec3>> {
    let way = Ahead::of(from, to)?;
    let len = i64::try_from(way.len).ok()?;
    let [half, front] = hull.half;
    let at = |ahead: i64, side: i64| {
        let [x, z] = way.point([ahead, side]);
        Vec3::new(x, from.y, z)
    };
    let wet = |p: Vec3| floating(ground.0, ground.1, p.x, p.z);
    let (mut near_it, mut corners) = (Vec::new(), Vec::new());
    for &b in there.boxes.iter().filter(|b| in_reach(b, from)) {
        let ring = b.ring.map(|p| way.lies(p));
        if within(&ring, 0).is_some_and(|(near, far)| near < len && far > len) {
            return None; // It lies at `to` itself.
        }
        let least = |k: usize| ring.iter().map(|p| p[k]).min().unwrap_or(0);
        let most = |k: usize| ring.iter().map(|p| p[k]).max().unwrap_or(0);
        let (near, far, left, right) = (least(0), most(0), least(1), most(1));
        let past = 8 * front;
        let aside = ASIDE + 2 * front;
        if far < -past || near > len + past || right < -aside || left > aside {
            continue;
        }
        let off = half + 2 * CLEAR_BESIDE;
        let middle = (near + far) / 2;
        let ends = [
            near - front - CLEAR_AHEAD,
            middle,
            far + front + CLEAR_AHEAD,
        ];
        let by = [left - off, right + off].map(|side| ends.map(|ahead| (side.abs(), ahead, side)));
        let by = by.concat();
        // What stands on the land, with no water at it, no hull comes to.
        let on_land = !wet(at(middle, (left + right) / 2))
            && !b.ring.iter().any(|&[x, z]| wet(Vec3::new(x, from.y, z)))
            && !by.iter().any(|&(_, ahead, side)| wet(at(ahead, side)));
        if on_land {
            continue;
        }
        near_it.push(b);
        if far >= -3 * front && near <= len + 3 * front {
            corners.extend(by);
        }
    }
    corners.retain(|(aside, ..)| *aside <= ASIDE);
    corners.sort_unstable();
    corners.dedup();
    let all = there;
    let there = &There {
        boxes: &near_it,
        ..*all
    };
    // Its middle never lies nearer to a box than its side: a corner that does is none.
    let middle = Hull {
        half: [half * 7 / 10; 2],
        wide: half,
    };
    let corners = corners.into_iter().map(|(_, ahead, side)| at(ahead, side));
    let corners = corners.filter(|p| wet(*p) && clear_at(*p, to, middle, there.boxes));
    let mut points = vec![from, Vec3::new(to[0], from.y, to[1])];
    points.extend(corners.take(CORNERS));
    // By how far it is at least that way, then how far to there; a leg is tried when its turn comes, not before, and once
    // more, that much later, where it would swing.
    let mut next = BinaryHeap::from([Reverse((len, 0, 0, 0, false))]);
    let mut came: Vec<Option<usize>> = vec![None; points.len()];
    while let Some(Reverse((least, gone, k, before, swings))) = next.pop() {
        if came[k].is_some() {
            continue;
        }
        let (here, p) = (points[before], points[k]);
        if k != 0 {
            if spent.0 >= TRIES || spent.1 >= most(len) {
                return None;
            }
            spent.0 += 1;
            if !swings && !clear_at(here, [p.x, p.z], hull, there.boxes) {
                if before == 0 && there.berth == Some(here) {
                    next.push(Reverse((least + SWING, gone + SWING, k, before, true)));
                }
                continue;
            }
            // Before its berth another may lie nearer than it would stop before one elsewhere.
            let boxes = match there.berth == Some(p) {
                true => (there.boats, 0),
                false => (there.boxes, CLEAR_AHEAD),
            };
            if meets(here, p, hull, boxes) {
                continue;
            }
            spent.1 += apart(here, p);
            if !there.open(ground, (here, p), hull, swings) {
                continue;
            }
        }
        came[k] = Some(before);
        if k == 1 {
            let mut legs = vec![p];
            let mut at = before;
            while at != 0 {
                legs.push(points[at]);
                at = came[at]?;
            }
            legs.reverse();
            // By all that lies there, what stands on the land too.
            let mut here = from;
            let whole = legs.iter().all(|&p| {
                let lies = there.berth == Some(here);
                all.open(ground, (std::mem::replace(&mut here, p), p), hull, lies)
            });
            return whole.then_some(legs);
        }
        for (n, &q) in points.iter().enumerate() {
            let far = apart(p, q);
            if came[n].is_none() && far >= SHORT {
                // Of two as long the one with fewer turns.
                let gone = gone + far + LANE;
                next.push(Reverse((gone + apart(q, points[1]), gone, n, k, false)));
            }
        }
    }
    None
}

/// Off a bank it lies along, where that has the side of `hull` stop sooner on its `straight` way toward `to` than its middle
/// would, as one moored at the edge of a canal: the point a little ahead and aside it goes to first, and where it comes
/// from there with none of `boxes` in its way, some metres farther at least.
fn off_shore(
    ground: (&[Water], Option<&Terrain>, Option<&Terrain>),
    from: Vec3,
    to: Xz,
    hull: Hull,
    boxes: &[&Solid],
    straight: Option<Vec3>,
) -> Option<(Vec3, Vec3)> {
    let way = Ahead::of(from, to)?;
    let far = |p: Vec3| way.lies([p.x, p.z])[0];
    let least = straight.map_or(0, far) + SHORT_OF_SHORE;
    if far(reach(ground.0, ground.1, from, to)?) < least {
        return None;
    }
    // Of two that take it as far the one less to the side, which is the last.
    let sides = (1..=4).rev().flat_map(|k| [k * LANE / 2, -k * LANE / 2]);
    let ways = sides.filter_map(|side| {
        let [x, z] = way.point([4 * hull.half[1], side]);
        let off = Vec3::new(x, from.y, z);
        let open = reach_whole(ground, from, [x, z], hull, boxes) == Ok(off);
        let end = open.then(|| reach_whole(ground, off, to, hull, &[]).ok());
        Some((off, end??))
    });
    ways.max_by_key(|(_, end)| far(*end))
        .filter(|(_, end)| far(*end) >= least)
}

/// How `hull` comes from `from` to `to` round the first of `boxes` it would come to on the straight way there (#11552): the
/// points it goes through, `to` the last, each leg of it open to all of it ([`reach_whole`]). It turns out early and little
/// where it has the room, sharply where it lies close before it, to the nearer side first, and farther out where something
/// else lies there. Beside it are its own oars clear of the other's; where that is no room, one hull is clear of the other.
/// `None` where nothing is in its way, and where it has no room to go round.
pub fn round(
    ground: (&[Water], Option<&Terrain>, Option<&Terrain>),
    from: Vec3,
    to: Xz,
    hull: Hull,
    there: &There<'_>,
) -> Option<Vec<Vec3>> {
    by(ground, from, to, hull, there, true)
}

/// [`round`], or, not the `whole` way, only as far as past that box, where nothing keeps it from turning toward `to` again:
/// back in its line, or beside it where something else lies there.
fn by(
    ground: (&[Water], Option<&Terrain>, Option<&Terrain>),
    from: Vec3,
    to: Xz,
    hull: Hull,
    there: &There<'_>,
    whole: bool,
) -> Option<Vec<Vec3>> {
    let There { boxes, out, .. } = *there;
    let way = Ahead::of(from, to)?;
    let (n, _) = first_box(from, to, hull, boxes)?;
    let [half, front] = hull.half;
    let len = i64::try_from(way.len).ok()?;
    // Beside `b`, `half` of itself and so many lanes from it: from before its near end until its own end has passed the far
    // one, and how far to the side it is there and there: in line with its own way, or along `b`, where that lies aslant in a
    // canal; the nearer side first.
    let beside = |b: &Solid, half: i64, lanes: i64| {
        let mut ring = b.ring.map(|p| way.lies(p));
        ring.sort_by_key(|p| p[0]);
        let before = (ring[0][0] - front - CLEAR_AHEAD).max(0);
        let past = ring[3][0] + front + CLEAR_AHEAD;
        let off = half + 2 * CLEAR_BESIDE + lanes * LANE;
        let side = |e: i64| {
            let out = |k: usize| (e * ring[k][1]).max(e * ring[k + 1][1]) + off;
            let (near, far) = (out(0), out(2));
            let most = near.max(far);
            [[most, most], [near, far]].map(|s| s.map(|s| e * s))
        };
        let [[right, along_right], [left, along_left]] = [1, -1].map(side);
        let mut sides = [right, along_right, left, along_left];
        sides.sort_by_key(|[near, far]| near.abs().max(far.abs()));
        (past + SHORT <= len).then_some(sides.map(|sides| (before, past, sides)))
    };
    // With the oars of both clear, else their hulls alone, else farther out.
    let clear = [beside(out[n], hull.wide, 0), beside(boxes[n], half, 0)];
    let farther = (1..=ASIDE / LANE).map(|lanes| beside(out[n], hull.wide, lanes));
    let sides = clear.into_iter().chain(farther).flatten().flatten();
    let at = |p: Xz| {
        let [x, z] = way.point(p);
        Vec3::new(x, from.y, z)
    };
    // Where it turns, its ends swing: it has the room for that too, but for the jetty or the bank it lies against already.
    let lies = !clear_at(from, to, hull, boxes);
    let leg = |here: Vec3, p: Vec3| there.open(ground, (here, p), hull, lies && here == from);
    let open = |legs: &[Vec3]| {
        let mut here = from;
        legs.iter()
            .all(|&p| leg(std::mem::replace(&mut here, p), p))
    };
    let mut tried = None;
    for (before, past, [side, last]) in sides {
        let beside = (before, past, [side, last]);
        // Beside that box first: most ways are shut there.
        if tried.replace(beside) == Some(beside)
            || side.abs().max(last.abs()) > ASIDE
            || !leg(at([before, side]), at([past, last]))
        {
            continue;
        }
        // Little by little: a long hull that turns sharply out has its ends on the bank of a canal.
        for run in [(3 * side.abs()).max(4 * front), side.abs()] {
            let turns = (before - run).max(0);
            let mut legs = vec![
                at([turns, 0]),
                at([(turns + run).min(before), side]),
                at([past, last]),
                at([past + run, 0]),
            ];
            if past + run >= len - SHORT {
                legs.pop();
            }
            if turns < SHORT {
                legs.remove(0);
            }
            if whole {
                legs.push(Vec3::new(to[0], from.y, to[1]));
                if open(&legs) {
                    return Some(legs);
                }
                continue;
            }
            let turns = |p: &Vec3| clear_at(*p, to, hull, boxes);
            for _ in 0..2 {
                if legs.last().is_some_and(turns) && open(&legs) {
                    return Some(legs);
                }
                if legs.last() != Some(&at([past, last])) {
                    legs.pop();
                }
            }
        }
    }
    None
}

/// [`reach`] for the whole of `hull`, its front ahead (#11169): as far as [`reach`] says, or less where its sides or its
/// ends would come onto the land first, `tops` with what stands on it (a pier), or against one of `boxes`. What its
/// side touches where it lies, its own bank and jetty, does not hold it there: a lane that is no water from its middle
/// on may be so for the hull's length more. Else what shuts the way off.
pub fn reach_whole(
    (waters, terrain, tops): (&[Water], Option<&Terrain>, Option<&Terrain>),
    from: Vec3,
    to: Xz,
    hull: Hull,
    boxes: &[&Solid],
) -> Result<Vec3, Shut> {
    let end = reach(waters, terrain, from, to).ok_or(Shut::Land)?;
    if end == from {
        return Ok(from);
    }
    let [half, front] = hull.half;
    let way = Ahead::of(from, to).ok_or(Shut::Land)?;
    let point = |ahead: i64, side: i64| way.point([ahead, side]);
    let wanted = way.lies([end.x, end.z])[0];
    let mut far = (wanted, Shut::Land);
    let lanes = 2 * half / LANE + 1;
    for k in 0..=lanes {
        let side = -half + 2 * half * k / lanes;
        let water = |ahead: i64| {
            let [x, z] = point(ahead, side);
            floating(waters, tops, x, z)
        };
        let mut at = 0;
        while at < 3 * front && !water(at) {
            at += LANE;
        }
        while at < far.0 + front {
            let next = (at + LANE).min(far.0 + front);
            if !water(next) {
                far.0 = at - front - CLEAR_AHEAD;
                break;
            }
            at = next;
        }
    }
    let room = far.0 + front + CLEAR_AHEAD;
    if let Some((n, near)) = first_before(from, to, hull, boxes, Some(room))
        && near - front - CLEAR_AHEAD < far.0
    {
        far = (near - front - CLEAR_AHEAD, Shut::Box(n));
    }
    let (far, shut) = far;
    if far >= wanted {
        return Ok(end);
    }
    let [x, z] = point(far, 0);
    match far >= 2_000_000 {
        true => Ok(Vec3::new(x, from.y, z)),
        false => Err(shut),
    }
}

/// From where to where along its first axis the four-sided outline `ring` lies within `side` of that axis.
fn within(ring: &[Xz; 4], side: i64) -> Option<(i64, i64)> {
    let mut at = Vec::new();
    for k in 0..4 {
        let (a, b) = (ring[k], ring[(k + 1) % 4]);
        if a[1].abs() <= side {
            at.push(a[0]);
        }
        for edge in [-side, side] {
            if (a[1] < edge) != (b[1] < edge) {
                let part = i128::from(b[0] - a[0]) * i128::from(edge - a[1]);
                at.push(a[0] + (part / i128::from(b[1] - a[1])) as i64);
            }
        }
    }
    Some((*at.iter().min()?, *at.iter().max()?))
}

/// A course rowed once at [`ROWING`] from `here` through `points` from world time `now`, standing at the last for good.
/// It states the time to that last stop as its `within`.
pub fn once(here: Vec3, points: &[Vec3], now: Micros) -> Result<Course, Refusal> {
    let points: Vec<(Vec3, Micros)> = points.iter().map(|&p| (p, 0)).collect();
    once_through(here, &points, now, ROWING)
}

/// A course run once from `here` through `points` (each a point and how long it stands there, µs) from world time
/// `now` at `speed` (µm a second), standing at the last for good: [`once`] with holds on the way, at the thing's own
/// pace. It states the time to that last stop as its `within`.
pub fn once_through(
    here: Vec3,
    points: &[(Vec3, Micros)],
    now: Micros,
    speed: i64,
) -> Result<Course, Refusal> {
    let mut stations = vec![Station { at: here, dwell: 0 }];
    for &(p, dwell) in points {
        match stations.last_mut() {
            Some(s) if s.at == p => s.dwell = s.dwell.max(dwell),
            _ => stations.push(Station { at: p, dwell }),
        }
    }
    if stations.len() < 2 {
        stations.push(Station { at: here, dwell: 0 });
    }
    let mut c = Course {
        stations,
        shape: Shape::Once,
        speed,
        t0: now,
        within: Micros::MAX / 8,
        going: Default::default(),
    };
    let t = c.load()?;
    c.within = t.legs.last().map_or(0, |l| l.start).max(1);
    c.load()?;
    Ok(c)
}

/// The points a course run once still goes through after world time `now`, the hold it stands in left out, ending at
/// its last station: the way on from where it is. `None` for a course that is not run once, before it starts, or
/// while a stand of `hold` µs or more, not yet begun, lies ahead (on its way out to where a steer holds it, the way on is
/// not the way home). A shorter one is on its way home: it lets another by there (#11552).
pub fn rest_of(c: &Course, now: Micros, hold: Micros) -> Option<Vec<Vec3>> {
    if c.shape != Shape::Once {
        return None;
    }
    let t = c.load().ok()?;
    let (phase, _) = t.phase(now).ok()?;
    let last = t.legs.len().checked_sub(1)?;
    if t.legs[..last]
        .iter()
        .any(|l| l.stop.is_some() && l.start > phase && l.dur >= hold)
    {
        return None;
    }
    let mut pts: Vec<Vec3> = t
        .legs
        .iter()
        .filter(|l| l.stop.is_none() && l.start + l.dur > phase)
        .map(|l| l.to)
        .collect();
    let last = c.stations.last()?.at;
    if pts.last() != Some(&last) {
        pts.push(last);
    }
    Some(pts)
}

/// The round a thing leaves at `now`, as its steer keeps it to be taken up again ([`Steer::own`]): as far gone as it is,
/// and its time the world's, whatever its own clock did till then (#11552: it may have stood and waited).
pub fn left_at(course: &Course, now: Micros) -> Course {
    let gone = course.load().and_then(|t| t.phase(now));
    let gone = gone.map_or(now - course.t0, |(gone, _)| gone);
    let mut own = course.clone();
    own.t0 = now - gone;
    own.going.clock = None;
    own
}

/// `s` as it is at `now` on `course`, its wake only what it has come through: a steer keeps in it every point of its way
/// round what lay there (#11552), those it has not come to yet as well. On its way home, only what still lies before it; at
/// home again there is none, and nothing left to do of the round it left.
pub fn come(s: &Steer, course: &Course, now: Micros, hold: Micros) -> Steer {
    let mut s = s.clone();
    let Some((table, phase)) = (course.load().ok())
        .filter(|_| course.shape == Shape::Once)
        .and_then(|t| t.phase(now).ok().map(|(phase, _)| (t, phase)))
    else {
        return s;
    };
    let last = table.legs.len().saturating_sub(1);
    let over = table.legs.last().is_some_and(|l| l.start <= phase);
    if over && course.stations.last().is_some_and(|p| p.at == s.home()) {
        s.wake.clear();
        (s.own.t0, s.left) = (now, now);
        return s;
    }
    let mut stands = table.legs[..last].iter().filter(|l| l.stop.is_some());
    let out = stands.find(|l| l.dur >= hold).map(|l| l.start);
    let end = out.filter(|start| *start > phase);
    let ahead: Vec<Vec3> = (table.legs.iter())
        .filter(|l| l.stop.is_none() && l.start + l.dur > phase)
        .filter(|l| end.is_none_or(|end| l.start < end))
        .map(|l| l.to)
        .collect();
    let there = |p: &Vec3| ahead.contains(p);
    if end.is_some() {
        while s.wake.last().is_some_and(there) {
            s.wake.pop();
        }
    } else if s.wake.iter().any(there) {
        while !s.wake.last().is_some_and(there) {
            s.wake.pop();
        }
    }
    s
}

/// The way a steered punt rows back to its home (today's return): back along its wake, then round the rest of the lap
/// it left (none when it left from its home), ending at its home.
pub fn back(s: &Steer) -> Vec<Vec3> {
    let mut pts: Vec<Vec3> = s.wake.iter().rev().copied().collect();
    if let Ok(t) = s.own.load()
        && s.left >= t.t0
        && !matches!(t.stopped(s.left), Ok(Some(st)) if st.station == 0)
    {
        let phase = (s.left - t.t0) % t.period;
        pts.extend(
            t.legs
                .iter()
                .filter(|l| l.stop.is_none() && l.start + l.dur > phase)
                .map(|l| l.to),
        );
    }
    if pts.last() != Some(&s.home()) {
        pts.push(s.home());
    }
    pts
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pond 20 m by 12 m, 1 m deep on flat ground: its punt is moored on a long side, its home 2.2 m out from the
    /// side's middle at the water's level, the plank and the exits on dry ground, and the loop on water all the way.
    /// A pond too small for any loop, and a river drawn as a line, have none.
    #[test]
    fn a_pond_has_a_mooring_on_a_long_side_and_a_puddle_none() {
        let m = 1_000_000;
        let pond = |w: i64, d: i64| Water {
            place: Id::new(replica::ids::Scope([0x36; 16]), 1).unwrap(),
            ring: vec![[0, 0], [w * m, 0], [w * m, d * m], [0, d * m]],
            line: Vec::new(),
            width: 0,
            level: m,
        };
        let found = moorings(&[pond(20, 12)], None, |_| true);
        assert_eq!(found.len(), 1, "{found:?}");
        let p = &found[0];
        println!(
            "mooring: home {:?} out {:?} door {:?} exits {:?}",
            p.home, p.out, p.door, p.exits
        );
        assert_eq!(p.home.y, m, "at the water's level");
        assert!(
            p.home.z == 2_200_000 || p.home.z == 12 * m - 2_200_000,
            "2.2 m out from a long side"
        );
        assert!(
            !inside(&pond(20, 12).ring, [p.door.x, p.door.z]),
            "the plank's end is dry"
        );
        let t = p.course.load().expect("a course");
        assert_eq!(
            t.stopped(0).unwrap().map(|s| s.station),
            Some(0),
            "boarding at home first"
        );
        assert!(p.course.speed <= ROWING);
        assert!(
            moorings(&[pond(6, 6)], None, |_| true).is_empty(),
            "no side 7 m long"
        );
        let mut river = pond(20, 12);
        river.ring.clear();
        assert!(
            moorings(&[river], None, |_| true).is_empty(),
            "a river has none"
        );
        assert!(
            moorings(&[pond(20, 12)], None, |_| false).is_empty(),
            "a bank with no room to stand"
        );
    }

    /// #3603: a steer over the pond. Toward a point on the water it goes there; toward the far bank it stops 3 m short of
    /// it, on whole metres; toward the bank beside it, with less than 2 m to go, it is refused. The course it rows is
    /// run once at 0.6 m/s and stands at its end for good; the way back retraces the wake, then the rest of the lap.
    #[test]
    fn a_steer_rows_over_water_and_stops_short_of_the_shore() {
        let m = 1_000_000;
        let pond = Water {
            place: Id::new(replica::ids::Scope([0x36; 16]), 1).unwrap(),
            ring: vec![[0, 0], [40 * m, 0], [40 * m, 12 * m], [0, 12 * m]],
            line: Vec::new(),
            width: 0,
            level: m,
        };
        let w = [pond];
        let from = Vec3::new(5 * m, m, 6 * m);
        assert_eq!(
            reach(&w, None, from, [20 * m, 6 * m]),
            Some(Vec3::new(20 * m, m, 6 * m))
        );
        let short = reach(&w, None, from, [60 * m, 6 * m]).expect("short of the far bank");
        assert_eq!(
            (short.x, short.z),
            (36 * m, 6 * m),
            "3 m short of x 40 m: {short:?}"
        );
        assert_eq!(
            reach(&w, None, Vec3::new(5 * m, m, 2 * m), [5 * m, -20 * m]),
            None,
            "the near bank 2 m off"
        );
        let c = once(from, &[short], 1_000 * m).expect("a course");
        let t = c.load().unwrap();
        assert_eq!(c.shape, Shape::Once);
        assert_eq!(t.at(1_000 * m).unwrap().0, from, "it starts where it is");
        let gone = 1_000 * m + 52 * m; // 31 m at 0.6 m/s, and a little more
        assert_eq!(t.at(gone).unwrap().0, short, "and stands at its end");
        assert_eq!(t.stopped(gone * 2).unwrap().map(|s| s.station), Some(1));
        let own = moorings(&w, None, |_| true).remove(0).course;
        let home = own.stations[0].at;
        let left_at = own.load().unwrap().legs[1].start + 1; // just after it set off round its loop
        let s = Steer {
            by: Id::new(replica::ids::Scope([0x36; 16]), 9).unwrap(),
            own: own.clone(),
            left: left_at,
            wake: vec![from, short],
        };
        assert_eq!(Steer::read(&s.to_value()), Some(s.clone()));
        let way = back(&s);
        assert_eq!(&way[..2], &[short, from], "back along the wake");
        assert_eq!(way.last(), Some(&home), "home last");
        assert_eq!(way.len(), 2 + 16, "and the whole lap it had just begun");
        let from_home = Steer {
            left: 0,
            ..s.clone()
        };
        assert_eq!(
            back(&from_home),
            vec![short, from, home],
            "no lap from its home stop"
        );
    }

    /// #11169: a way over water is a hull's whole width and length, not a line. On a pond 40 m by 12 m a rowing boat goes
    /// wherever the line went; a boat of 12 m ends with its bow short of the far bank, one wider than a neck stops before
    /// it, and none goes through what stands in the water or on it; what is under the water or high over it, or lies
    /// beside its berth, is in nobody's way.
    #[test]
    fn a_hull_keeps_clear_with_its_whole_width_and_length() {
        let m = 1_000_000;
        let place = Id::new(replica::ids::Scope([0x36; 16]), 1).unwrap();
        let water = |ring: Vec<Xz>, line: Vec<Xz>, width: i64| Water {
            place,
            ring,
            line,
            width,
            level: m,
        };
        let pond = water(
            vec![[0, 0], [40 * m, 0], [40 * m, 12 * m], [0, 12 * m]],
            Vec::new(),
            0,
        );
        let hull = |wide: i64, long: i64| Hull {
            half: [wide * 1_000 / 2, long * 1_000 / 2],
            wide: wide * 1_000 / 2,
        };
        let (small, long) = (hull(1_300, 3_200), hull(2_100, 12_000));
        let go = |w: &Water, from: Vec3, to: Xz, h: Hull, boxes: &[&Solid]| {
            reach_whole((std::slice::from_ref(w), None, None), from, to, h, boxes)
        };
        let from = Vec3::new(8 * m, m, 6 * m);
        // The small one, everywhere the line went: to the same place, or short of a bank its bow or its side would touch.
        for x in 0..=20 {
            for z in 0..=6 {
                let to = [2 * m * x, 2 * m * z];
                let line = reach(std::slice::from_ref(&pond), None, from, to);
                let whole = go(&pond, from, to, small, &[]);
                assert_eq!(line.is_some(), whole.is_ok(), "{to:?}: {line:?} {whole:?}");
                if (2..=18).contains(&x) && (2..=4).contains(&z) {
                    assert_eq!(whole.ok(), line, "{to:?}");
                }
            }
        }
        // The long one ends short of the bank by half its length and more, where the line ends 3 m short.
        let end = go(&pond, from, [60 * m, 6 * m], long, &[]).unwrap();
        assert!(end.x + 6 * m < 40 * m && end.x > 30 * m, "{end:?}");
        assert_eq!(go(&pond, from, [8 * m, 60 * m], long, &[]), Err(Shut::Land));
        // A neck 1.8 m wide between two ponds: a hull narrower goes through, one wider stops before it.
        let neck = water(
            vec![
                [0, 0],
                [18 * m, 0],
                [18 * m, 5_100_000],
                [22 * m, 5_100_000],
                [22 * m, 0],
                [40 * m, 0],
                [40 * m, 12 * m],
                [22 * m, 12 * m],
                [22 * m, 6_900_000],
                [18 * m, 6_900_000],
                [18 * m, 12 * m],
                [0, 12 * m],
            ],
            Vec::new(),
            0,
        );
        let over = [35 * m, 6 * m];
        assert_eq!(go(&neck, from, over, small, &[]).map(|p| p.x), Ok(35 * m));
        let held = go(&neck, from, over, hull(2_100, 3_200), &[]).unwrap();
        assert!(held.x + 1_600_000 < 18 * m, "{held:?}");
        // A box across the way at 20 m: in the water it holds it, under it or high over it does not; one beside does not.
        let solid = |x: [i64; 2], z: [i64; 2], y: [i64; 2]| Solid {
            ring: [[x[0], z[0]], [x[1], z[0]], [x[1], z[1]], [x[0], z[1]]],
            y0: y[0],
            y1: y[1],
            loose: false,
            lying: false,
        };
        let jetty = |y| solid([20 * m, 21 * m], [0, 7 * m], y);
        let stands = jetty([0, 2 * m]);
        let end = go(&pond, from, over, small, &[&stands]).unwrap();
        assert_eq!(end.x, 20 * m - 1_600_000 - CLEAR_AHEAD);
        let low = jetty([1_700_000, 3 * m]);
        assert_eq!(go(&pond, from, over, small, &[&low]), Ok(end));
        for free in [
            jetty([0, 500_000]),
            jetty([2 * m, 4 * m]),
            solid([20 * m, 21 * m], [0, 5 * m], [0, 2 * m]),
        ] {
            assert_eq!(
                go(&pond, from, over, small, &[&free]).map(|p| p.x),
                Ok(35 * m)
            );
        }
        // #11552: what is asked of one leg of a way: the first of two in it, and how far ahead it begins.
        let buoy = solid([15 * m, 16 * m], [6 * m, 7 * m], [0, 2 * m]);
        assert_eq!(
            first_box(from, over, small, &[&stands, &buoy]),
            Some((1, 7 * m))
        );
        assert_eq!(first_box(from, [8 * m, 60 * m], small, &[&stands]), None);
        // At its berth: the jetty its side lies against is left along it and away from it, never through it.
        let berth = solid([m, 15 * m], [6_600_000, 8 * m], [0, 2 * m]);
        for (to, free) in [
            (over, true),
            ([10 * m, 2 * m], true),
            ([9 * m, 11 * m], false),
        ] {
            let r = go(&pond, from, to, small, &[&berth]);
            assert_eq!(r.is_ok(), free, "{to:?}: {r:?}");
        }
        assert_eq!(
            go(&pond, from, [8 * m, 11 * m], small, &[&berth]),
            Err(Shut::Box(0))
        );
        // One beside its bow with a side that slants into its way is met where it does, before the boat's side is in it;
        // one that comes no nearer than it lies is not. Where it lies beside that one it has no room to turn across.
        let beside = |z: i64| Solid {
            ring: [
                [9 * m, 6_720_000],
                [20 * m, z],
                [20 * m, 8 * m],
                [9 * m, 8 * m],
            ],
            ..berth.clone()
        };
        let (slants, along) = (beside(5_900_000), beside(6_720_000));
        let met = first_box(from, over, small, &[&slants]).expect("in its way");
        assert!((1_900_000..2_000_000).contains(&met.1), "{met:?}");
        let r = go(&pond, from, over, small, &[&slants]);
        assert_eq!(r, Err(Shut::Box(0)));
        assert_eq!(first_box(from, over, small, &[&along]), None);
        assert!(clear_at(from, over, small, &[&along]));
        assert!(!clear_at(from, [12 * m, 12 * m], small, &[&along]));
        // Running water, drawn as a line and a width: along it, and not out over its bank.
        let river = water(Vec::new(), vec![[0, 6 * m], [40 * m, 6 * m]], 6 * m);
        assert_eq!(go(&river, from, over, small, &[]).map(|p| p.x), Ok(35 * m));
        assert_eq!(
            go(&river, from, [8 * m, 20 * m], small, &[]),
            Err(Shut::Land)
        );
    }

    /// #11552: a boat 1.3 m by 3.2 m comes round one that lies across its way on a lake, to the nearer side, before it and
    /// close behind it alike; past two side by side it goes farther out; every leg of its way is open to all of it, and it
    /// ends where it was going. In a canal that has no room beside the other it has no way round, nor has it any to the
    /// place the other lies at; and with nothing in its way there is nothing to go round.
    #[test]
    fn a_hull_goes_round_what_lies_in_its_way() {
        let m = 1_000_000;
        let water = |wide: i64| Water {
            place: Id::new(replica::ids::Scope([0x36; 16]), 1).unwrap(),
            ring: vec![[0, 0], [60 * m, 0], [60 * m, wide], [0, wide]],
            line: Vec::new(),
            width: 0,
            level: m,
        };
        let hull = Hull {
            half: [650_000, 1_600_000],
            wide: 650_000,
        };
        let lies = |x: i64, z: i64| takes_up(Vec3::new(x, m, z), [x, z + m], 0, hull).unwrap();
        let (lake, to) = (water(40 * m), [50 * m, 20 * m]);
        let goes = |w: &Water, from: Vec3, to: Xz, boxes: &[&Solid]| {
            let ground = (std::slice::from_ref(w), None, None);
            let legs = round(ground, from, to, hull, &all_boats(boxes, boxes))?;
            let mut here = from;
            for &p in &legs {
                assert_eq!(first_met(here, p, hull, boxes), None, "{here:?} {legs:?}");
                // Wherever on that leg it is, from where it turned into it on.
                for k in 0..100 {
                    let part = |a: i64, b: i64| a + (b - a) * k / 100;
                    let at = Vec3::new(part(here.x, p.x), here.y, part(here.z, p.z));
                    assert!(clear_at(at, [p.x, p.z], hull, boxes), "{at:?} {legs:?}");
                }
                here = p;
            }
            assert_eq!([here.x, here.z], to, "{legs:?}");
            Some(legs)
        };
        let one = lies(25 * m, 20 * m + 400_000);
        for x in [5 * m, 15 * m, 20 * m, 22 * m] {
            let legs = goes(&lake, Vec3::new(x, m, 20 * m), to, &[&one]).expect("a way round");
            let least = legs.iter().map(|p| p.z).min().unwrap();
            assert!(
                least < 18 * m,
                "from {x}: to the side it lies less: {legs:?}"
            );
            assert!(legs.iter().all(|p| p.z <= 20 * m), "{legs:?}");
        }
        // One that lies aslant, its corner nearest.
        for turn in [[m, m], [3 * m, -m], [m, -4 * m]] {
            let at = Vec3::new(25 * m, m, 21 * m);
            let one = takes_up(at, [at.x + turn[0], at.z + turn[1]], 0, hull).unwrap();
            for x in [5 * m, 12 * m, 18 * m, 20 * m, 21 * m] {
                goes(&lake, Vec3::new(x, m, 20 * m), to, &[&one]).expect("round it too");
            }
        }
        let more = [
            lies(25 * m, 20 * m),
            lies(25 * m, 16 * m),
            lies(25 * m, 24 * m),
        ];
        let all: Vec<&Solid> = more.iter().collect();
        let legs = goes(&lake, Vec3::new(5 * m, m, 20 * m), to, &all).expect("round all three");
        assert!(
            legs.iter().any(|p| (p.z - 20 * m).abs() > 6 * m),
            "{legs:?}"
        );
        let canal = water(5 * m);
        let across = lies(25 * m, 2_500_000);
        let (from, on) = (Vec3::new(5 * m, m, 2_500_000), [50 * m, 2_500_000]);
        assert_eq!(
            goes(&canal, from, on, &[&across]),
            None,
            "no room beside it"
        );
        assert_eq!(goes(&canal, from, [25 * m, 2_500_000], &[&across]), None);
        assert_eq!(
            goes(&lake, Vec3::new(5 * m, m, 5 * m), [50 * m, 5 * m], &[&one]),
            None
        );

        // The oars of both clear of each other where it has the room; one hull of the other where it has only that.
        let oars = Hull {
            wide: 1_170_000,
            ..hull
        };
        let moored = |hull| takes_up(Vec3::new(25 * m, m, 650_000), [26 * m, 650_000], 0, hull);
        let (moored, out) = (moored(oars).unwrap(), moored(oars.out()).unwrap());
        for (wide, middle) in [(40 * m, 650_000 + 2 * oars.wide), (3 * m, 1_950_000)] {
            let w = water(wide);
            let ground = (std::slice::from_ref(&w), None, None);
            let (from, to) = (Vec3::new(5 * m, m, 1_500_000), [50 * m, 1_500_000]);
            let legs =
                round(ground, from, to, oars, &all_boats(&[&moored], &[&out])).expect("by it");
            let off = legs.iter().map(|p| p.z).max();
            assert_eq!(off, Some(middle + 200_000), "{wide}: {legs:?}");
        }

        // All of its way: round one after the other, those that lie close behind each other too.
        let go = |w: &Water, from: Vec3, to: Xz, boxes: &[&Solid]| {
            let ground = (std::slice::from_ref(w), None, None);
            through(ground, from, to, hull, &all_boats(boxes, boxes))
        };
        let start = Vec3::new(5 * m, m, 20 * m);
        for apart in [m, 5 * m, 8 * m, 12 * m] {
            let row = [0, 1, 2].map(|n| lies(15 * m + n * apart, 20 * m + (n - 1) * 400_000));
            let all: Vec<&Solid> = row.iter().collect();
            let (legs, shut) = go(&lake, start, to, &all).expect("off it goes");
            assert_eq!(shut, None, "{apart}: {legs:?}");
            let mut here = start;
            for &p in &legs {
                assert_eq!(first_met(here, p, hull, &all), None, "{apart}: {legs:?}");
                assert!(clear_at(here, [p.x, p.z], hull, &all), "{apart}: {legs:?}");
                here = p;
            }
            assert_eq!([here.x, here.z], to, "{apart}: {legs:?}");
        }
        let end = |x: i64, z: i64| Vec3::new(x, m, z);
        let straight = (vec![end(to[0], to[1])], None);
        assert_eq!(go(&lake, start, to, &[]), Ok(straight), "nothing there");
        // No room beside it: up to there, and which it is; up to there too when that is where it was to come.
        let before = vec![end(22_250_000, 2_500_000)];
        assert_eq!(
            go(&canal, from, on, &[&across]),
            Ok((before.clone(), Some(0)))
        );
        assert_eq!(
            go(&canal, from, [25 * m, 2_500_000], &[&across]),
            Ok((before, None))
        );
        let near = Vec3::new(21 * m, m, 2_500_000);
        assert_eq!(go(&canal, near, on, &[&across]), Err(Shut::Box(0)));

        // By a long one moored along the bank, on a way that is aslant to it, in a canal that has the room only along it.
        let canal = water(4_300_000);
        let from = Vec3::new(5 * m, m, 1_100_000);
        let to = [47 * m, 3_200_000];
        let long = Hull {
            half: [1_050_000, 7 * m],
            wide: 1_050_000,
        };
        let moored = Vec3::new(33 * m, m, 1_100_000);
        let moored = takes_up(moored, [34 * m, 1_100_000], 0, long).unwrap();
        let (legs, shut) = go(&canal, from, to, &[&moored]).expect("along it");
        assert_eq!(shut, None, "{legs:?}");
        assert_eq!(legs.last(), Some(&end(to[0], to[1])), "{legs:?}");

        // One moored with its side on the bank of a canal comes off it and goes all the way, by one that is moored ahead of
        // it too.
        let canal = water(5 * m);
        let from = Vec3::new(5 * m, m, 450_000);
        let to = [50 * m, 1_500_000];
        let ahead = Vec3::new(30 * m, m, 600_000);
        let ahead = takes_up(ahead, [31 * m, 600_000], 0, hull).unwrap();
        for boxes in [vec![], vec![&ahead]] {
            let (legs, shut) = go(&canal, from, to, &boxes).expect("off the bank");
            assert_eq!(shut, None, "{legs:?}");
            assert_eq!(legs.last(), Some(&end(to[0], to[1])), "{legs:?}");
            assert!(legs[0].z > 650_000, "{legs:?}");
        }
    }

    /// #11552: in a marina, its boats moored close behind each other on both sides of its pontoons and one across the way out,
    /// each comes out, among all that lie there, and never through one; and in a canal one comes by a boat that is moored in
    /// the middle and by a long one that lies behind it, on the other side of it.
    #[test]
    fn a_hull_comes_out_among_many() {
        let m = 1_000_000;
        let water = |ring: Vec<Xz>| Water {
            place: Id::new(replica::ids::Scope([0x36; 16]), 1).unwrap(),
            ring,
            line: Vec::new(),
            width: 0,
            level: m,
        };
        let lies = |[x, z]: Xz, hull| takes_up(Vec3::new(x, m, z), [x, z + m], 0, hull).unwrap();
        // Where it turns it is clear of every boat, and of the jetties too but for its own as it leaves its berth; and it goes
        // through nothing.
        let clear = |from: Vec3, legs: &[Vec3], hull: Hull, there: &There<'_>| {
            let mut here = from;
            for &p in legs {
                let of = |at: Vec3| match there.berth == Some(at) {
                    true => there.boats,
                    false => there.boxes,
                };
                assert_eq!(first_met(here, p, hull, of(p)), None, "{here:?} {legs:?}");
                assert!(
                    clear_at(here, [p.x, p.z], hull, of(here)),
                    "{here:?} {legs:?}"
                );
                here = p;
            }
        };
        let at = |[x, z]: Xz| Vec3::new(x, m, z);
        let come = |w: &Water, from: Xz, to: Xz, hull: Hull, there: &There<'_>| {
            let ground = (std::slice::from_ref(w), None, None);
            let (legs, shut) = through(ground, at(from), to, hull, there).ok()?;
            let legs = (shut.is_none() && legs.last() == Some(&at(to))).then_some(legs)?;
            clear(at(from), &legs, hull, there);
            Some(legs)
        };
        // Into its berth, which lies at `to`.
        let home = |w: &Water, from: Xz, to: Xz, hull: Hull, there: &There<'_>| {
            let ground = (std::slice::from_ref(w), None, None);
            let there = There {
                berth: Some(at(to)),
                ..*there
            };
            let legs = among(ground, at(from), to, hull, &there)?;
            clear(at(from), &legs, hull, &there);
            Some(legs)
        };
        // Eden's marina: two pontoons 2 m wide that end at z 27 m, three boats behind each other at one side of the first.
        let k = 1_000;
        let marina = water(vec![
            [0, 0],
            [13_000 * k, 0],
            [13_000 * k, 27 * m],
            [15_000 * k, 27 * m],
            [15_000 * k, 0],
            [25_000 * k, 0],
            [25_000 * k, 27 * m],
            [27_000 * k, 27 * m],
            [27_000 * k, 0],
            [40 * m, 0],
            [40 * m, 90 * m],
            [0, 90 * m],
        ]);
        let sail = Hull {
            half: [900 * k, 2_500 * k],
            wide: 1_500 * k,
        };
        let berths = [
            [11_400 * k, 17 * m],
            [11_400 * k, 23 * m],
            [16_600 * k, 17 * m],
            [16_600 * k, 23 * m],
            [23_400 * k, 17 * m],
            [23_400 * k, 23 * m],
            [9_600 * k, 29_500 * k],
            [18_400 * k, 29_500 * k],
        ];
        let jetty = Hull {
            half: [m, 13_500 * k],
            wide: m,
        };
        let jetties = [14, 26].map(|x| lies([x * m, 13_500 * k], jetty));
        let jetties: Vec<&Solid> = jetties.iter().collect();
        for (n, &from) in berths.iter().enumerate() {
            let others: Vec<Solid> = (berths.iter().enumerate())
                .filter(|(o, _)| *o != n)
                .map(|(_, at)| lies(*at, sail))
                .collect();
            let boxes: Vec<&Solid> = others.iter().collect();
            let with: Vec<&Solid> = boxes.iter().chain(&jetties).copied().collect();
            for (far, all) in [(35, &with), (60, &with), (35, &boxes), (60, &boxes)] {
                let there = There {
                    berth: Some(at(from)),
                    boats: &boxes,
                    ..all_boats(all, all)
                };
                let off = [from[0], far * m];
                let way = come(&marina, from, off, sail, &there);
                println!("berth {n} to {far}: {way:?}");
                assert!(way.is_some(), "berth {n} to {far}");
                let way = home(&marina, off, from, sail, &there);
                println!("berth {n} from {far}: {way:?}");
                assert!(way.is_some(), "berth {n} from {far}");
            }
            // Out on the water it swings over nothing: the first there has no room between its jetty and the boat before it.
            if n == 0 {
                let there = all_boats(&with, &with);
                let way = come(&marina, from, [from[0], 60 * m], sail, &there);
                assert_eq!(way, None, "it is not at its berth");
            }
        }
        // Side by side with another boat, one across before both: its stern never swings into the one beside it.
        let lake = water(vec![[0, 0], [40 * m, 0], [40 * m, 90 * m], [0, 90 * m]]);
        for (gap, some) in [(50, Some(false)), (300, None), (1_000, Some(true))] {
            let from = [8_200 * k - gap * k, 20 * m];
            let across = takes_up(at([10 * m, 28 * m]), [12 * m, 28 * m], 0, sail).unwrap();
            let beside = lies([10 * m, 20 * m], sail);
            let boats = [&beside, &across];
            let there = There {
                berth: Some(at(from)),
                ..all_boats(&boats, &boats)
            };
            let way = come(&lake, from, [12 * m, 50 * m], sail, &there);
            println!("{gap} mm beside another: {way:?}");
            assert!(some.is_none_or(|some| some == way.is_some()), "{gap} mm");
        }
        // A long way with many boats about it, to a place that is shut in: it gives up when it has spent what it may.
        let sea = water(vec![
            [0, 0],
            [80 * m, 0],
            [80 * m, 1_300 * m],
            [0, 1_300 * m],
        ]);
        let (from, to) = ([40 * m, 10 * m], [40 * m, 1_190 * m]);
        let round_it = Hull {
            half: [m, 7 * m],
            wide: m,
        };
        let rows = (2..58).flat_map(|z| [28, 36, 44, 52].map(|x| [x * m, z * 20 * m]));
        let mut all: Vec<Solid> = rows.map(|p| lies(p, sail)).collect();
        for e in [-6 * m, 6 * m] {
            all.push(lies([to[0] + e, to[1]], round_it));
            let across = at([to[0], to[1] + e]);
            all.push(takes_up(across, [to[0] + m, to[1] + e], 0, round_it).unwrap());
        }
        let all: Vec<&Solid> = all.iter().collect();
        let (mut spent, len) = ((0, 0), to[1] - from[1]);
        let ground = (std::slice::from_ref(&sea), None, None);
        let there = all_boats(&all, &all);
        assert_eq!(search(ground, at(from), to, sail, &there, &mut spent), None);
        println!("shut in, {} boats: {spent:?} spent", all.len());
        assert!(spent.0 == TRIES || spent.1 >= most(len), "{spent:?}");
        assert!(
            spent.0 <= TRIES && spent.1 < most(len) + 2 * len,
            "{spent:?}"
        );
        // Eden's canal, 4.78 m of it afloat.
        let canal = water(vec![
            [0, -40 * m],
            [4_780 * k, -40 * m],
            [4_780 * k, 50 * m],
            [0, 50 * m],
        ]);
        let of = |wide: i64, long: i64| Hull {
            half: [wide * k / 2, long * k / 2],
            wide: wide * k / 2,
        };
        let (canoe, small, long) = (of(680, 4_200), of(1_300, 3_200), of(2_100, 14_000));
        let there = [
            lies([2_390 * k, 12 * m], small),
            lies([1_090 * k, 24 * m], long),
            lies([3_690 * k, 42 * m], small),
        ];
        let boxes: Vec<&Solid> = there.iter().collect();
        let there = all_boats(&boxes, &boxes);
        for z in [-7, 1, 4] {
            let way = come(
                &canal,
                [2_390 * k, z * m],
                [2_390 * k, 42 * m],
                canoe,
                &there,
            );
            println!("the canoe from {z}: {way:?}");
            assert!(way.is_some(), "the canoe from {z}");
        }
        // The long one has no room by the one in the middle, on neither side.
        let by = [boxes[0]];
        let there = all_boats(&by, &by);
        let way = come(
            &canal,
            [1_090 * k, 32 * m],
            [1_090 * k, -16 * m],
            long,
            &there,
        );
        assert_eq!(way, None);
        // Home to a berth along the bank, with less water beside it than any other leg needs: as it goes out of it.
        let berths = [
            lies([640 * k, 12 * m], small),
            lies([1_090 * k, 23 * m], long),
            lies([4_140 * k, 42 * m], small),
        ];
        let boxes: Vec<&Solid> = berths.iter().collect();
        let there = all_boats(&boxes, &boxes);
        for z in [-7, 4, 7] {
            let way = home(&canal, [390 * k, z * m], [390 * k, 42 * m], canoe, &there);
            println!("the canoe home from {z}: {way:?}");
            assert!(way.is_some(), "the canoe home from {z}");
        }
    }

    /// #11552: a steer's wake holds the points of its way round what lay there. What it has come through of them is what it goes
    /// back by: none it has not come to yet, all of them where it holds, and on its way home those still before it.
    #[test]
    fn a_steer_goes_back_by_what_it_has_come_through() {
        let (m, s) = (1_000_000, 1_000_000);
        let at = |x: i64, z: i64| Vec3::new(x * m, m, z * m);
        let [home, a, b, end] = [at(0, 0), at(6, 0), at(6, 6), at(12, 6)];
        let hold = 120 * s;
        let way = [(a, 0), (b, 0), (end, hold), (b, 0), (a, 0), (home, 0)];
        let course = once_through(home, &way, 0, ROWING).unwrap();
        let mut own = once(home, &[home], 0).unwrap();
        own.shape = Shape::Loop;
        let steer = Steer {
            by: Id::new(replica::ids::Scope([0x36; 16]), 1).unwrap(),
            own,
            left: 0,
            wake: vec![home, a, b],
        };
        // Each side takes it 10 s.
        for (now, wake) in [
            (5, vec![home]),
            (15, vec![home, a]),
            (25, vec![home, a, b]),
            (60, vec![home, a, b]),
            (155, vec![home, a, b]),
            (165, vec![home, a]),
            (175, vec![home]),
            (185, vec![]),
        ] {
            assert_eq!(come(&steer, &course, now * s, hold).wake, wake, "{now} s");
        }
        // Steered again from home it comes back there, and goes no other way first.
        let mut again = come(&steer, &course, 185 * s, hold);
        again.wake.extend([home, a]);
        assert_eq!(back(&again), [a, home]);
        // On a course of its own nothing is taken from it.
        let lap = Course {
            shape: Shape::Loop,
            ..course
        };
        assert_eq!(come(&steer, &lap, 5 * s, hold).wake, steer.wake);
    }

    /// #11552: a round left while it stands and waits is kept as far gone as it is, with no clock of its own: the way home is
    /// the rest of that lap, and taken up again it goes. One that never waited is kept as it is, to the byte.
    #[test]
    fn a_round_left_while_it_waits_goes_again() {
        let (m, s) = (1_000_000, 1_000_000);
        let at = |x: i64, z: i64| Vec3::new(x * m, m, z * m);
        let ring = [at(0, 0), at(12, 0), at(12, 12), at(0, 12)];
        let stop = |(n, &at): (usize, &Vec3)| Station {
            at,
            dwell: if n == 0 { 30 * s } else { 0 },
        };
        let own = Course {
            stations: ring.iter().enumerate().map(stop).collect(),
            shape: Shape::Loop,
            speed: 600_000,
            t0: 5 * s,
            within: 200 * s,
            going: Default::default(),
        };
        assert_eq!(left_at(&own, 40 * s), own);
        // On its second side it brakes to a stand; it waits a minute.
        let waits = own.clocked(60 * s, 0, 2 * s).unwrap();
        let now = 122 * s;
        let kept = left_at(&waits, now);
        assert_eq!(kept.going.clock, None);
        let here = waits.load().unwrap().at(now).unwrap().0;
        assert_eq!(kept.load().unwrap().at(now).unwrap().0, here);
        let steer = Steer {
            by: Id::new(replica::ids::Scope([0x36; 16]), 1).unwrap(),
            own: kept.clone(),
            left: now,
            wake: vec![here],
        };
        assert_eq!(back(&steer), [here, at(12, 12), at(0, 12), at(0, 0)]);
        let again = Course { t0: now, ..kept };
        let later = again.load().unwrap().at(now + 40 * s).unwrap().0;
        assert_eq!(later, at(6, 0), "10 s after its stop's half minute");
    }

    /// `boxes` are boats that lie about one that is not at its berth.
    fn all_boats<'a>(boxes: &'a [&'a Solid], out: &'a [&'a Solid]) -> There<'a> {
        There {
            boxes,
            out,
            boats: boxes,
            berth: None,
        }
    }

    /// Whether `hull` meets one of `boxes` before its front has come to `to`.
    fn first_met(from: Vec3, to: Vec3, hull: Hull, boxes: &[&Solid]) -> Option<usize> {
        let (n, near) = first_box(from, [to.x, to.z], hull, boxes)?;
        let d = [to.x - from.x, to.z - from.z].map(i128::from);
        let len = (d[0] * d[0] + d[1] * d[1]).isqrt() as i64;
        (near < len + hull.half[1]).then_some(n)
    }

    /// #11552: of a town's many boxes only those by the way are looked at, and what is said is what a look at all of them says.
    #[test]
    fn the_boxes_by_a_way_say_what_all_of_a_town_say() {
        let m = 1_000_000;
        let mut seed = 7_i64;
        let mut any = |least: i64, most: i64| {
            seed = (seed * 48_271) % 2_147_483_647;
            least + seed % (most - least)
        };
        let boxes: Vec<Solid> = (0..250)
            .map(|_| {
                let at = Vec3::new(any(-60 * m, 60 * m), 0, any(-60 * m, 60 * m));
                let to = [at.x + any(-m, m), at.z + any(1, m)];
                let (wide, front) = (any(m / 5, 3 * m), any(m / 5, 8 * m));
                let half = [wide, front];
                takes_up(at, to, 0, Hull { half, wide }).unwrap()
            })
            .collect();
        let boxes: Vec<&Solid> = boxes.iter().collect();
        let hull = Hull {
            half: [700_000, 2_100_000],
            wide: 1_200_000,
        };
        let (mut met, mut clear) = (0, 0);
        for _ in 0..2_000 {
            let from = Vec3::new(any(-50 * m, 50 * m), 0, any(-50 * m, 50 * m));
            let to = [any(-50 * m, 50 * m), any(-50 * m, 50 * m)];
            let room = any(0, 80 * m);
            let all = first_box(from, to, hull, &boxes).filter(|(_, near)| *near < room);
            let near = first_before(from, to, hull, &boxes, Some(room));
            assert_eq!(near.filter(|(_, near)| *near < room), all);
            met += usize::from(all.is_some());
            let way = Ahead::of(from, to).unwrap();
            let lies = |b: &&Solid| within(&b.ring.map(|p| way.lies(p)), hull.half[0]);
            let free = !(boxes.iter().filter_map(lies))
                .any(|(a, b)| a < hull.half[1] && b > -hull.half[1]);
            assert_eq!(clear_at(from, to, hull, &boxes), free);
            clear += usize::from(free);
        }
        assert!(met > 200 && clear > 200, "both are met: {met} {clear}");
    }
}
