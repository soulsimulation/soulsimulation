//! A local way round an outsider's stationary carried material and its holders, and, for a body beside something that
//! hangs too low for its head, round those who stand still there (#8145).
use super::{Carried, Controller, Moved, View, near_bodies, node_of};
use crate::ground::grow_box;
use replica::kinds::sizes::Size;
use replica::pose::{Support, Vec3};
use skills::route::RANGE;
use std::collections::BTreeSet;

type Point = [i64; 2];
type Quad = [Point; 4];

/// Extra clearance around a waypoint allows for rounding and for small diversions by the walk's passing guard.
const WAYPOINT_ROOM: i64 = 60;
const ROUTE_ROOM: i64 = 15;
/// The most bodies that stand still, the nearest, one way goes round beside something low.
const STANDING: usize = 4;

/// Of the bodies `me` keeps off as it walks ([`RANGE`]), the nearest that stand still, where something hangs too low for
/// its head near it (#8145): a usual body gives way to them under it, this one has no room there. None for any other.
fn standing(controller: &Controller, town: &View<'_>, me: &Moved) -> Vec<replica::ids::Id> {
    if me.extent() <= crate::ground::BODY_HIGH * 1000 {
        return Vec::new();
    }
    let at = [me.pose.position.x, me.pose.position.z];
    let mut near: Vec<_> = near_bodies(controller, me.id, node_of(me), at, RANGE)
        .into_iter()
        .filter(|n| n.velocity == Vec3::ZERO)
        .filter(|n| {
            // One held in a place is not kept off ([`skills::Geometry::apart`]).
            let other = controller.body(n.id);
            other.is_some_and(|b| !matches!(b.pose.support, Support::Slot))
        })
        .map(|n| {
            let d = delta([n.position.x, n.position.z], at);
            (dot(d, d), n.id)
        })
        .collect();
    if near.is_empty() || !town.low_near(me, RANGE) {
        return Vec::new();
    }
    near.sort_unstable();
    near.into_iter().take(STANDING).map(|(_, id)| id).collect()
}

pub(super) fn corner(
    controller: &Controller,
    town: &View<'_>,
    me: &Moved,
    carried: &[Carried],
    aim: Point,
) -> Option<Point> {
    let at = me.pose.position;
    let from = [at.x, at.z];
    if from == aim {
        return None;
    }
    let size = controller.build(me.id)?.size;
    let node = node_of(me);
    let body_band = |body: &Moved| {
        let y = body.pose.position.y;
        [y, y + body.height_mm * 1000]
    };
    let [low, high] = body_band(me);
    let overlaps = |[a, b]: [i64; 2]| a < high && b > low;
    let mut obstacles = Vec::new();
    let mut holders = BTreeSet::new();
    for load in carried {
        if load.node != node || load.velocity != Vec3::ZERO || load.carriers.contains(&me.id) {
            continue;
        }
        let Some((ring, band)) = load.outline else {
            continue;
        };
        if !load.carriers.iter().all(|&id| {
            controller
                .body(id)
                .is_some_and(|b| node_of(b) == node && b.linear == Vec3::ZERO)
        }) {
            continue;
        }
        if overlaps(band) {
            obstacles.push(Obstacle::material(ring, size));
        }
        holders.extend(load.carriers.iter().copied());
    }
    let still = standing(controller, town, me);
    let low = !still.is_empty();
    holders.extend(still);
    for id in holders {
        let (Some(other), Some(build)) = (controller.body(id), controller.build(id)) else {
            continue;
        };
        let Vec3 { x, z, .. } = other.pose.position;
        if overlaps(body_band(other)) {
            obstacles.push(Obstacle::holder([x, z], size, build.size));
        }
    }
    let ahead = town.corners_ahead(me.id);
    let asked = std::cell::RefCell::new(Vec::new());
    let found = past(from, aim, &ahead, &obstacles, |a, b| {
        asked.borrow_mut().push((a, b));
        match low {
            true => town.walks(me, a, b),
            false => town.clear_level_from(me, a, b),
        }
    });
    let mut asked = asked.into_inner();
    let clear = obstacles.iter().all(|o| o.clear(from, aim));
    if !clear {
        // every question: who, where, to where, a sum over what stands about, legs asked, what came of it
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        for o in &obstacles {
            match o {
                Obstacle::Material { ring, .. } => ring.hash(&mut h),
                Obstacle::Holder { at, room, .. } => (at, room).hash(&mut h),
            }
        }
        eprintln!(
            "way-ask {:?} {} {} {} {} {} {} {:x} {} {}",
            me.id, from[0], from[1], at.y, aim[0], aim[1], obstacles.len(), h.finish(), asked.len(),
            match found { Some([x, z]) => format!("{x},{z}"), None => "none".into() }
        );
    }
    if !clear && found.is_none() && crate::spent::eighth() {
        asked.sort_unstable();
        asked.dedup();
        let t = std::time::Instant::now();
        let refused: Vec<_> = asked
            .iter()
            .filter(|&&(a, b)| !town.clear_level_from(me, a, b))
            .copied()
            .collect();
        let level = t.elapsed().as_micros();
        // the same search with the walk's own dry run for a leg
        let count = std::cell::Cell::new(0);
        let t = std::time::Instant::now();
        let other = past(from, aim, &ahead, &obstacles, |a, b| {
            count.set(count.get() + 1);
            town.walks(me, a, b)
        });
        let took = t.elapsed().as_micros();
        eprintln!(
            "way-walk {:?} at {from:?} aim {aim:?} low {low} obstacles {} legs {} us {level} | by the walk: {} legs {} us {took}",
            me.id, obstacles.len(), asked.len(),
            match other { Some([x, z]) => format!("{x},{z}"), None => "none".into() }, count.get()
        );
        let count = std::cell::Cell::new(0);
        let t = std::time::Instant::now();
        let other = past(from, aim, &ahead, &obstacles, |a, b| {
            count.set(count.get() + 1);
            town.leads(me, a, b)
        });
        let took = t.elapsed().as_micros();
        eprintln!("way-lead {} {} {took}", u8::from(other.is_some()), count.get());
        for &(a, b) in &refused {
            eprintln!(
                "way-leg {} {} {:?} {}",
                u8::from(a == from), u8::from(b == aim), town.leg_ground(me, a, b), u8::from(town.walks(me, a, b)) + 2 * u8::from(town.leads(me, a, b))
            );
        }
    }
    if !clear && found.is_none() && me.linear == Vec3::ZERO {
        // who stands: what it is in the room of, and what stands within 3 m
        let inside = obstacles.iter().filter(|o| !o.clear(from, from)).count();
        let far = |p: Point| {
            let d = delta(from, p);
            (dot(d, d) / 1_000_000).isqrt()
        };
        let loads: Vec<_> = carried
            .iter()
            .filter(|l| l.node == node && !l.carriers.contains(&me.id))
            .filter_map(|l| l.outline.map(|(r, _)| (r.iter().map(|&p| far(p)).min().unwrap_or(0), l)))
            .filter(|&(d, _)| d < 3000)
            .map(|(d, l)| (l.load.counter(), d, l.velocity == Vec3::ZERO, l.carriers.iter().map(|c| c.counter()).collect::<Vec<_>>(), l.outline.map(|o| o.0)))
            .collect();
        eprintln!(
            "way-stand {:?} at {from:?} aim {aim:?} obstacles {} in-room-of {inside} legs {} loads {loads:?}",
            me.id, obstacles.len(), asked.len()
        );
    }
    found
}

/// The way round `obstacles` to `aim`, the walk's next corner. A corner of the ground that lies in the room of a load
/// or its holder is one nobody can stand on while they stand (#8776: the corner of a frame a carrier stands beside):
/// the way then goes to the next of the corners `ahead` that somebody can stand on.
fn past(
    from: Point,
    aim: Point,
    ahead: &[Point],
    obstacles: &[Obstacle],
    supported: impl Fn(Point, Point) -> bool,
) -> Option<Point> {
    let clear = |a, b| obstacles.iter().all(|o| o.clear(a, b));
    if clear(from, aim) {
        return None;
    }
    let aim = std::iter::once(aim)
        .chain(ahead.iter().copied())
        .find(|&p| clear(p, p))?;
    detour(from, aim, obstacles, supported)
}

enum Obstacle {
    Material {
        ring: Quad,
        room: Quad,
        corners: Quad,
    },
    Holder {
        at: Point,
        room: [Point; 8],
        corners: [Point; 8],
    },
}

impl Obstacle {
    fn material(ring: Quad, size: Size) -> Self {
        // The sweep needs one separating face for the entire step. Even a
        // diagonal outside the rounded footprint can switch faces mid-step.
        let grow = |extra| {
            let d = i128::from((size.radius_mm() + extra) * 1000);
            std::array::from_fn(|i| {
                let offset = |j: usize| {
                    let v = delta(ring[i], ring[j]);
                    let length = dot(v, v).isqrt().max(1);
                    v.map(|x| (i128::from(x) * d / length) as i64)
                };
                let u = offset((i + 1) % 4);
                let v = offset((i + 3) % 4);
                std::array::from_fn(|k| ring[i][k] + u[k] + v[k])
            })
        };
        Self::Material {
            ring,
            room: grow(ROUTE_ROOM),
            corners: grow(WAYPOINT_ROOM),
        }
    }

    fn holder([x, z]: Point, me: Size, other: Size) -> Self {
        // A tiny square grown by the pair's required spacing circumscribes the round body.
        let ring = [
            [x - 1, z - 1],
            [x + 1, z - 1],
            [x + 1, z + 1],
            [x - 1, z + 1],
        ];
        let grow = |extra| grow_box(&ring, me.apart_mm(other) + extra).expect("nonzero square");
        Self::Holder {
            at: [x, z],
            room: grow(ROUTE_ROOM),
            corners: grow(WAYPOINT_ROOM),
        }
    }

    /// Whether it stands in no leg between places in the box with these corners: one face has them all outside.
    fn beside(&self, corners: &Quad) -> bool {
        match self {
            Self::Material { room, .. } => outside_face(corners, room),
            Self::Holder { room, .. } => outside_face(corners, room),
        }
    }

    fn clear(&self, a: Point, b: Point) -> bool {
        #[cfg(test)]
        tests::LOOKS.set(tests::LOOKS.get() + 1);
        let d = delta(b, a);
        match self {
            Self::Material { ring, room, .. } => {
                // As in the stationary sweep, a walker already close to a
                // corner can leave when the entire load lies behind the step.
                outside_face(&[a, b], room)
                    || (a != b && ring.iter().all(|&p| dot(delta(a, p), d) >= 0))
            }
            Self::Holder { at, room, .. } => {
                outside_face(&[a, b], room)
                    || (a != b
                        && (dot(delta(a, *at), d) >= 0
                            || room.iter().all(|&p| side(a, b, p) >= 0)
                            || room.iter().all(|&p| side(a, b, p) <= 0)))
            }
        }
    }
}

fn delta(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

fn dot(a: Point, b: Point) -> i128 {
    i128::from(a[0]) * i128::from(b[0]) + i128::from(a[1]) * i128::from(b[1])
}

fn side(a: Point, b: Point, p: Point) -> i128 {
    let [x, z] = delta(b, a);
    dot([-z, x], delta(p, a))
}

/// Whether one face of `ring` has all of `points` outside, and so every step between two places among them.
fn outside_face(points: &[Point], ring: &[Point]) -> bool {
    (0..ring.len()).any(|i| {
        let p = ring[i];
        let q = ring[(i + 1) % ring.len()];
        let inside = side(p, q, ring[(i + 2) % ring.len()]).signum();
        let outside = |r| side(p, q, r) * inside <= 0;
        inside != 0 && points.iter().all(|&p| outside(p))
    })
}

/// A long straight walk can pass far from a corner yet change separating
/// faces. Offer the crossing of its diagonal as a waypoint on that walk,
/// subject to the same clearance and support tests as every other vertex.
fn crossing(a: Point, b: Point, p: Point, q: Point) -> Option<Point> {
    let (u, v) = (side(p, q, a), side(p, q, b));
    if u.signum() == v.signum() || u == 0 || v == 0 {
        return None;
    }
    let along = |i: usize| {
        let n = i128::from(b[i] - a[i]).checked_mul(u)?;
        Some(a[i] + i64::try_from(n / (u - v)).ok()?)
    };
    Some([along(0)?, along(1)?])
}

/// How much longer than the straight line a way is looked for among the places near it first ([`Legs::first_corner`]).
const DETOUR: u128 = 4_000_000;
/// How many of those ways are struck for a leg without ground before every place is looked at.
const STRUCK: usize = 4;

fn detour(
    from: Point,
    aim: Point,
    obstacles: &[Obstacle],
    supported: impl Fn(Point, Point) -> bool,
) -> Option<Point> {
    use crate::spent as sp;
    sp::turn();
    sp::add(sp::LOADS, obstacles.len() as u64);
    let corner = sp::time(sp::LEG_NEW, || {
        way(from, aim, obstacles, |a, b| {
            sp::add(sp::LEGS, 1);
            supported(a, b)
        })
    });
    if corner.is_none() {
        sp::add(sp::NONE, 1);
    }
    corner
}

/// The first corner of the shortest way round `obstacles`.
fn way(
    from: Point,
    aim: Point,
    obstacles: &[Obstacle],
    supported: impl Fn(Point, Point) -> bool,
) -> Option<Point> {
    let places = places(from, aim, obstacles);
    let most = length(from, aim) + DETOUR;
    let near = near(&places, most);
    let bounds = bounds(near.iter().map(|&k| places[k]));
    // What stands beside all of these places stands in no leg between them.
    let among: Vec<_> = obstacles.iter().filter(|o| !o.beside(&bounds)).collect();
    Legs::new(&places, supported).first_corner(
        (&near, most),
        &|a, b| among.iter().all(|o| o.clear(a, b)),
        &|a, b| obstacles.iter().all(|o| o.clear(a, b)),
    )
}

/// The places a way from `from` to `aim` may turn at, after those two: the corners round each obstacle, and where the
/// straight line passes from one face of a load to the next.
fn places(from: Point, aim: Point, obstacles: &[Obstacle]) -> Vec<Point> {
    let mut places = vec![from, aim];
    let mut offer = |p| {
        if p != from && p != aim {
            places.push(p);
        }
    };
    for obstacle in obstacles {
        match obstacle {
            Obstacle::Material { ring, corners, .. } => {
                for (&p, &q) in ring.iter().zip(corners) {
                    offer(q);
                    if let Some(r) = crossing(from, aim, p, q) {
                        offer(r);
                    }
                }
            }
            Obstacle::Holder { corners, .. } => corners.iter().copied().for_each(&mut offer),
        }
    }
    places
}

/// Which of `places` a way of at most `most` from the first to the second may touch. A leg's length is rounded down, by
/// less than one, and a way has fewer legs than there are places.
fn near(places: &[Point], most: u128) -> Vec<usize> {
    let (from, aim) = (places[0], places[1]);
    let reach = most + places.len() as u128;
    let half = i128::try_from(reach).unwrap_or(i128::MAX) / 2 + 1;
    // Further from the middle of the line than half the way, along one axis.
    let aside = |p: Point, k: usize| {
        let twice = 2 * i128::from(p[k]) - i128::from(from[k]) - i128::from(aim[k]);
        twice.abs() / 2 > half
    };
    (0..places.len())
        .filter(|&k| {
            let p = places[k];
            !aside(p, 0) && !aside(p, 1) && length(from, p) + length(p, aim) <= reach
        })
        .collect()
}

/// The corners of the box round `points`.
fn bounds(points: impl Iterator<Item = Point>) -> Quad {
    let start = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
    let [x0, z0, x1, z1] = points.fold(start, |b, [x, z]| {
        [b[0].min(x), b[1].min(z), b[2].max(x), b[3].max(z)]
    });
    [[x0, z0], [x1, z0], [x1, z1], [x0, z1]]
}

/// What is known of the leg from one place of a way to another.
#[derive(Clone, Copy, PartialEq)]
enum Leg {
    Unseen,
    /// Nothing stands in it; its ground has not been asked for.
    Open,
    Firm,
    Barred,
}

/// Whether nothing stands in the leg between two points.
type Clear<'c> = &'c dyn Fn(Point, Point) -> bool;

/// The legs between the places a way may take ([`places`]), and what is known of them.
struct Legs<'a, S> {
    places: &'a [Point],
    supported: S,
    /// By place, whether one can be there with nothing in the way; the first two are where the way begins and ends.
    fit: Vec<Option<bool>>,
    /// By place, once a leg from there was looked at, and by the place the leg goes to.
    known: Vec<Vec<Leg>>,
}

impl<'a, S: Fn(Point, Point) -> bool> Legs<'a, S> {
    fn new(places: &'a [Point], supported: S) -> Self {
        let mut fit = vec![None; places.len()];
        fit[..2].fill(Some(true));
        Self {
            places,
            supported,
            fit,
            known: vec![Vec::new(); places.len()],
        }
    }

    /// First place of the shortest way to the goal whose legs all are clear and have ground.
    ///
    /// First among the places `near`, all that a way of at most `most` may touch, with `among`, which says as `clear`
    /// does for those: where that finds a way so short, no other is shorter. It is found as if every clear leg had
    /// ground, and only its own legs are asked, from its beginning; one that has none is struck and the way is found
    /// again. The search left out no leg that may be taken, so a way whose legs all have ground is the shortest.
    /// Otherwise every place is looked at, and a leg is asked as it takes the place it goes to.
    ///
    /// Of equal ways each gives the one a search gives that asks every leg it comes to: the places keep their order,
    /// and a leg too many never goes before an equal one that comes earlier. None asks for ground such a search would
    /// not ask, and none asks twice.
    fn first_corner(
        &mut self,
        (near, most): (&[usize], u128),
        among: Clear<'_>,
        clear: Clear<'_>,
    ) -> Option<Point> {
        // Where no leg here has ground at the beginning, a way among these is not looked for.
        if near.iter().any(|&j| j != 0 && self.firm(0, j, among)) {
            for _ in 0..STRUCK {
                let found = self.shortest(near, among, false);
                let Some((way, _)) = found.filter(|(_, long)| *long <= most) else {
                    break;
                };
                if way.windows(2).all(|leg| self.firm(leg[0], leg[1], among)) {
                    return Some(self.places[way[1]]);
                }
            }
        }
        crate::spent::add(crate::spent::FAR, 1);
        let all: Vec<_> = (0..self.places.len()).collect();
        let (way, _) = self.shortest(&all, clear, true)?;
        Some(self.places[way[1]])
    }

    fn fits(&mut self, k: usize, clear: Clear<'_>) -> bool {
        let p = self.places[k];
        *self.fit[k].get_or_insert_with(|| clear(p, p))
    }

    /// Whether the leg may be one, as far as is known without asking for its ground.
    fn open(&mut self, i: usize, j: usize, clear: Clear<'_>) -> bool {
        if self.known[i].is_empty() {
            self.known[i] = vec![Leg::Unseen; self.places.len()];
        }
        if self.known[i][j] == Leg::Unseen {
            let open = self.fits(j, clear) && clear(self.places[i], self.places[j]);
            self.known[i][j] = if open { Leg::Open } else { Leg::Barred };
        }
        self.known[i][j] != Leg::Barred
    }

    /// Whether the leg is one. Its ground is asked for once.
    fn firm(&mut self, i: usize, j: usize, clear: Clear<'_>) -> bool {
        if self.open(i, j, clear) && self.known[i][j] == Leg::Open {
            let firm = (self.supported)(self.places[i], self.places[j]);
            self.known[i][j] = if firm { Leg::Firm } else { Leg::Barred };
        }
        self.known[i][j] == Leg::Firm
    }

    /// The shortest way to the goal over the places `of`, and its length: over the clear legs, or, `asked`, over those
    /// that have ground too, each asked when the place it goes to is taken. A place whose leg has none waits for its
    /// next best one.
    fn shortest(
        &mut self,
        of: &[usize],
        clear: Clear<'_>,
        asked: bool,
    ) -> Option<(Vec<usize>, u128)> {
        let n = self.places.len();
        let mut distance = vec![u128::MAX; n];
        let mut before = vec![0; n];
        let mut visited = vec![false; n];
        let mut taken = Vec::new();
        distance[0] = 0;
        loop {
            let i = (of.iter().copied())
                .filter(|&k| !visited[k] && distance[k] != u128::MAX)
                .min_by_key(|&k| distance[k])?;
            if asked && i != 0 && !self.firm(before[i], i, clear) {
                distance[i] = u128::MAX;
                for &k in &taken {
                    let d = distance[k] + length(self.places[k], self.places[i]);
                    if d < distance[i] && self.open(k, i, clear) {
                        (distance[i], before[i]) = (d, k);
                    }
                }
                continue;
            }
            if i == 1 {
                break;
            }
            visited[i] = true;
            taken.push(i);
            for &j in of {
                if visited[j] {
                    continue;
                }
                let d = distance[i] + length(self.places[i], self.places[j]);
                if d < distance[j] && self.open(i, j, clear) {
                    (distance[j], before[j]) = (d, i);
                }
            }
        }
        let mut way = vec![1];
        while let Some(&k) = way.last().filter(|&&k| k != 0) {
            way.push(before[k]);
        }
        way.reverse();
        Some((way, distance[1]))
    }
}

fn length(a: Point, b: Point) -> u128 {
    let d = delta(a, b);
    dot(d, d).isqrt() as u128
}

/// The same first place, by a search over every place that asks every leg it comes to: what [`way`] is held to.
#[allow(dead_code)]
fn nearest_first(
    places: &[Point],
    clear: impl Fn(Point, Point) -> bool,
    supported: impl Fn(Point, Point) -> bool,
) -> Option<Point> {
    let (ends, corners) = places.split_at(2);
    let mut nodes = ends.to_vec();
    nodes.extend(corners.iter().copied().filter(|&p| clear(p, p)));
    let mut distance = vec![u128::MAX; nodes.len()];
    let mut visited = vec![false; nodes.len()];
    let mut first = vec![None; nodes.len()];
    distance[0] = 0;
    loop {
        let i = (0..nodes.len())
            .filter(|&k| !visited[k] && distance[k] != u128::MAX)
            .min_by_key(|&k| distance[k])?;
        if i == 1 {
            return first[i];
        }
        visited[i] = true;
        let a = nodes[i];
        for (j, &b) in nodes.iter().enumerate() {
            if visited[j] {
                continue;
            }
            let d = distance[i] + length(a, b);
            if d < distance[j] && clear(a, b) && supported(a, b) {
                distance[j] = d;
                first[j] = first[i].or(Some(b));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The top right corner of a broad panel, away from either holder.
    const PANEL: Quad = [
        [0, 0],
        [0, -2_000_000],
        [-4_000_000, -2_000_000],
        [-4_000_000, 0],
    ];

    #[test]
    fn a_walk_changing_faces_takes_a_supported_square_corner() {
        let panel = Obstacle::material(PANEL, Size::Standard);
        let (a, b) = ([320_000, 140_000], [140_000, 320_000]);
        assert!(!panel.clear(a, b));
        assert!(!panel.clear([290_000, 170_000], [260_000, 200_000]));
        let obstacles = [panel];
        let corner = [340_000, 340_000];
        for (from, aim) in [(a, b), (b, a)] {
            let p = past(from, aim, &[], &obstacles, |_, _| true).unwrap();
            assert_eq!(p, corner);
            assert!(from[0].min(p[0]) >= 295_000 || from[1].min(p[1]) >= 295_000);
            assert!(aim[0].min(p[0]) >= 295_000 || aim[1].min(p[1]) >= 295_000);
            // No support around the far side or under the nearby corner.
            assert_eq!(past(from, aim, &[], &obstacles, |_, to| to == aim), None);
            assert_eq!(past(from, aim, &[], &obstacles, |_, to| to != aim), None);
        }
    }

    #[test]
    fn the_detour_follows_the_panels_own_axes() {
        let rotate = |[x, z]: Point| [(3 * x - 4 * z) / 5, (4 * x + 3 * z) / 5];
        let panel = Obstacle::material(PANEL.map(rotate), Size::Standard);
        let (a, b) = (rotate([320_000, 140_000]), rotate([140_000, 320_000]));
        assert_eq!(
            past(a, b, &[], &[panel], |_, _| true),
            Some(rotate([340_000, 340_000]))
        );
    }

    #[test]
    fn the_walk_can_leave_a_corner_inside_the_margin() {
        let panel = Obstacle::material(PANEL, Size::Standard);
        let start = [220_000, 220_000];
        let end = [220_000, 520_000];
        assert!(!panel.clear(start, start));
        assert!(panel.clear(start, end));
        assert!(!panel.clear(end, start));
        assert!(panel.clear([280_000, -100_000], [340_000, -100_000]));
        assert_eq!(past(start, end, &[], &[panel], |_, _| true), None);
    }

    #[test]
    fn a_distant_change_of_faces_stays_on_the_straight_walk() {
        let panel = Obstacle::material(PANEL, Size::Standard);
        let (a, b) = ([2_000_000, 0], [0, 2_000_000]);
        assert_eq!(
            past(a, b, &[], &[panel], |_, _| true),
            Some([1_000_000, 1_000_000])
        );
    }

    #[test]
    fn a_small_walker_or_holder_keeps_the_full_pair_spacing() {
        for (me, other) in [
            (Size::Small, Size::Small),
            (Size::Standard, Size::Small),
            (Size::Small, Size::Standard),
        ] {
            let holder = Obstacle::holder([0, 0], me, other);
            let (a, b) = ([-1_000_000, 520_000], [1_000_000, 520_000]);
            assert!(!holder.clear(a, b));
            assert!(holder.clear([-1_000_000, 580_000], [1_000_000, 580_000]));
            assert!(holder.clear([0, 560_000], [0, 580_000]));
            let p = past(a, b, &[], &[holder], |_, _| true).unwrap();
            assert!(p[1] > me.apart_mm(other) * 1000);
        }
    }

    /// #7773, the read of cut 2f: a crew's member the world's contacts say holds something keeps a holder's room from
    /// the spot tables' places ([`crate::walk::Mark::holds`]) whether or not a claim of its runs. One restored without
    /// its claims has none.
    #[test]
    fn i7773_a_holder_with_no_claim_is_marked_as_holding() {
        use crate::host::Runner;
        use crate::mover::Body;
        use replica::bodies::{Class, Family, Resource, SkillShape, Want};
        use replica::encode::Name;
        use replica::ids::{Id, Scope};
        use replica::pose::{Frame, Pose, Quat, Support, Vec3};
        let id = |n| Id::new(Scope([0x73; 16]), n).unwrap();
        let name = |n: &str| Name::new(n).unwrap();
        let family = Family {
            name: name("test:one-hand"),
            resources: vec![Resource {
                name: name("test:hand"),
                class: Class::Manipulator,
                slot: None,
            }],
        };
        let marked = |claimed: bool| {
            let mut r = Runner::new(50_000);
            let body = Body {
                height_mm: 1_700,
                id: id(1),
                pose: Pose {
                    frame: Frame {
                        node: id(2),
                        slot: None,
                    },
                    position: Vec3::ZERO,
                    orientation: Quat::IDENTITY,
                    support: Support::Surface {
                        surface: id(2),
                        height: 0,
                    },
                },
                linear: Vec3::ZERO,
                piece: 0,
                tri: 0,
            };
            r.controller.add(family.clone(), body).unwrap();
            r.crews([id(1)].into());
            r.holders([id(1)].into());
            if claimed {
                let shape = SkillShape {
                    name: name("test:hold"),
                    claims: vec![Want::One(Class::Manipulator)],
                    blocks: Vec::new(),
                    cancelled_by: Vec::new(),
                };
                r.controller.claim(id(1), &shape).unwrap();
            }
            r.marks()[0].holds
        };
        assert!(marked(true), "with its claim");
        assert!(marked(false), "held by its contacts, with no claim");
    }

    /// #8776: a body beside a frame whose corner a standing carrier covers. The ground's next corner lies in the
    /// carrier's room, so the way goes round the far end of the load to the corner after it.
    #[test]
    fn a_corner_a_holder_covers_is_passed_over_for_the_next_one() {
        let (near, far) = ([1_337_000, -1_330_000], [3_451_000, -1_167_000]);
        let load = [
            [1_179_000, -1_323_000],
            [1_182_000, -1_361_000],
            [3_006_000, -1_220_000],
            [3_003_000, -1_182_000],
        ];
        let from = [1_020_000, -850_000];
        let ahead = [[751_000, -1_826_000], [-10_000_000, -2_000_000]];
        let covered = [950_000, -1_627_000];
        // The frame and its low beam, with a body's radius: no walk crosses them.
        let frame = |a: Point, b: Point| a[0].min(b[0]) >= 900_000 || a[1].max(b[1]) <= -1_766_000;
        for flip in [false, true] {
            let at = |[x, z]: Point| if flip { [z, x] } else { [x, z] };
            let obstacles = [
                Obstacle::material(load.map(at), Size::Standard),
                Obstacle::holder(at(near), Size::Standard, Size::Standard),
                Obstacle::holder(at(far), Size::Standard, Size::Standard),
            ];
            let supported = |a: Point, b: Point| frame(at(a), at(b));
            assert_eq!(
                past(at(from), at(covered), &[], &obstacles, supported),
                None
            );
            let mut here = at(from);
            let mut way = vec![here];
            while let Some(p) = past(here, at(covered), &ahead.map(at), &obstacles, supported) {
                assert!(obstacles.iter().all(|o| o.clear(here, p)) && supported(here, p));
                way.push(p);
                here = p;
                assert!(way.len() < 12, "no end: {way:?}");
                if here == at(ahead[0]) {
                    break;
                }
            }
            assert_eq!(here, at(ahead[0]), "{way:?}");
            assert!(
                way.iter().any(|&p| at(p)[0] > far[0]),
                "round the far end: {way:?}"
            );
            // Every later corner is covered as well: no way round is made up.
            let covered_too = [[1_000_000, -1_800_000], [3_400_000, -1_500_000]].map(at);
            assert_eq!(
                past(at(from), at(covered), &covered_too, &obstacles, supported),
                None
            );
            // Nothing covers the corner: the walk keeps its own line.
            assert_eq!(
                past(at(from), at(covered), &ahead.map(at), &[], supported),
                None
            );
        }
    }

    thread_local! {
        /// How often an obstacle was asked whether it stands in a leg.
        pub(super) static LOOKS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    }

    /// Numbers that look drawn, the same ones in every run.
    struct Drawn(u64);

    impl Drawn {
        fn next(&mut self, n: u64) -> u64 {
            self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
            mixed(self.0) % n
        }

        fn between(&mut self, low: i64, high: i64) -> i64 {
            low + self.next((high - low) as u64) as i64
        }

        /// A point at most `off` from `p` along each axis.
        fn beside(&mut self, p: Point, off: i64) -> Point {
            p.map(|v| v + self.between(-off, off))
        }
    }

    fn mixed(x: u64) -> u64 {
        let z = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Of ten legs, `of` as if at random, always the same ones.
    fn some(seed: u64, a: Point, b: Point, of: u64) -> bool {
        let key = [a[0], a[1], b[0], b[1]];
        key.iter().fold(seed, |h, &v| mixed(h ^ v as u64)) % 10 < of
    }

    /// The legs asked for ground in one search.
    type Asked = std::cell::RefCell<Vec<(Point, Point)>>;

    /// How many legs are in each: every one of `own` is in `every`, at least as often.
    fn within(own: Asked, every: Asked) -> [usize; 2] {
        let (mut own, mut every) = (own.into_inner(), every.into_inner());
        let asked = [own.len(), every.len()];
        own.sort_unstable();
        every.sort_unstable();
        let mut left = every.into_iter();
        assert!(own.iter().all(|a| left.any(|b| *a == b)));
        asked
    }

    /// #8109: ways among a few places on a small grid, so that many are of equal length and some places the same, with
    /// legs barred and legs without ground at random. The first corner is that of the search that asks every leg it
    /// comes to, however far from the line a way is looked for first, and no leg is asked that it does not ask.
    #[test]
    fn i8109_a_way_asks_few_legs_for_ground_and_is_the_same() {
        let mut x = Drawn(8109);
        let (mut ways, mut none, mut ties) = (0, 0, 0);
        let mut asked = [0, 0];
        for _ in 0..80_000 {
            let (side, count) = (2 + x.next(5), x.next(18));
            let mut at = || [x.next(side) as i64, x.next(side) as i64];
            let (from, aim) = (at(), at());
            if from == aim {
                continue;
            }
            let mut places = vec![from, aim];
            places.extend((0..count).map(|_| at()).filter(|&p| p != from && p != aim));
            // From no leg barred, and none without ground, to most barred and all without.
            let (barred, bare, seed) = (x.next(8), x.next(11), x.next(u64::MAX));
            let clear = |a: Point, b: Point| !some(seed, a, b, barred);
            let ground = |a: Point, b: Point| !some(!seed, a, b, bare);
            let (every, own) = (Asked::default(), Asked::default());
            let asks = |list: &Asked, a: Point, b: Point| {
                list.borrow_mut().push((a, b));
                ground(a, b)
            };
            let was = nearest_first(&places, clear, |a, b| asks(&every, a, b));
            let most = length(from, aim) + u128::from(x.next(4));
            let near = near(&places, most);
            let now = Legs::new(&places, |a, b| asks(&own, a, b)).first_corner(
                (&near, most),
                &clear,
                &clear,
            );
            assert_eq!(now, was, "{places:?}");
            let [few, all] = within(own, every);
            asked = [asked[0] + few, asked[1] + all];
            // Of equal ways the other one, where there is one: the corners the other way about.
            let mut turned = places.clone();
            turned[2..].reverse();
            ways += usize::from(was.is_some());
            none += usize::from(was.is_none());
            ties += usize::from(nearest_first(&turned, clear, ground) != was);
        }
        println!("legs asked {asked:?}; ways {ways}, none {none}, ties {ties}");
        assert!(ways > 5_000 && none > 5_000 && ties > 500);
        assert!(asked[0] < asked[1]);
    }

    /// A load `long` and `thick` to each side of `at`, turned, and somebody holding it at each end.
    fn held(at: Point, [long, thick]: Point, [c, s, r]: [i64; 3]) -> ([Obstacle; 3], Quad) {
        let size = Size::Standard;
        let put = |u: i64, v: i64| [at[0] + (c * u - s * v) / r, at[1] + (s * u + c * v) / r];
        let ring = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(|[u, v]| put(u * long, v * thick));
        let hand = |end: i64| Obstacle::holder(put(end * (long + 300_000), 0), size, size);
        ([Obstacle::material(ring, size), hand(-1), hand(1)], ring)
    }

    /// `loads` standing about, from a box to a plank of 16 m, and a walk between two points, of which one in three is
    /// beside a load or in its room.
    fn yard(x: &mut Drawn, loads: usize) -> (Point, Point, Vec<Obstacle>) {
        let turns = [
            [1, 0, 1],
            [3, 4, 5],
            [5, 12, 13],
            [-7, 24, 25],
            [-20, 21, 29],
        ];
        let wide = 3_000_000 + 1_500 * (loads as i64 * 1_000_000).isqrt();
        let (mut obstacles, mut rings) = (Vec::new(), Vec::new());
        for _ in 0..loads {
            let most = [800_000, 3_000_000, 8_000_000][x.next(3) as usize];
            let half = [x.between(300_000, most), x.between(50_000, 700_000)];
            let (all, ring) = held(x.beside([0, 0], wide), half, turns[x.next(5) as usize]);
            obstacles.extend(all);
            rings.push(ring);
        }
        let ends = [(); 2].map(|()| match x.next(3) {
            0 => {
                let ring = rings[x.next(loads as u64) as usize];
                let corner = ring[x.next(4) as usize];
                x.beside(corner, 700_000)
            }
            _ => x.beside([0, 0], 2 * wide),
        });
        (ends[0], ends[1], obstacles)
    }

    /// #8109: the way round among loads and holders, from one load to fifty, on level ground (0), on ground with none
    /// at all (1), on a level patch about the walker (2), and with some legs without ground (3): the corner is that of
    /// the search over every place. No more legs are asked for ground, and where none has any no obstacle is looked at
    /// more often. An obstacle left out near the line stands in no leg there.
    #[test]
    fn i8109_the_way_round_many_loads_is_the_same_and_asks_less() {
        let mut x = Drawn(10_343);
        for (loads, rounds) in [(1, 120), (2, 120), (4, 80), (8, 24), (20, 6), (50, 2)] {
            for kind in 0..4 {
                let (mut asked, mut looks) = ([0, 0], [0, 0]);
                let (mut ways, mut done, mut left) = (0, 0, 0);
                while done < rounds {
                    let (from, aim, obstacles) = yard(&mut x, loads);
                    let clear = |a, b| obstacles.iter().all(|o| o.clear(a, b));
                    if from == aim || clear(from, aim) || !clear(aim, aim) {
                        continue;
                    }
                    done += 1;
                    let seed = x.next(u64::MAX);
                    let patch = |p: Point| length(p, from) < 2_500_000;
                    let ground = |a: Point, b: Point| match kind {
                        0 => true,
                        1 => false,
                        2 => patch(a) && patch(b),
                        _ => !some(seed, a, b, 4),
                    };
                    let (every, own) = (Asked::default(), Asked::default());
                    let asks = |list: &Asked, a: Point, b: Point| {
                        list.borrow_mut().push((a, b));
                        ground(a, b)
                    };
                    let places = places(from, aim, &obstacles);
                    let start = LOOKS.get();
                    let was = nearest_first(&places, clear, |a, b| asks(&every, a, b));
                    let then = LOOKS.get();
                    let now = way(from, aim, &obstacles, |a, b| asks(&own, a, b));
                    let look = [LOOKS.get() - then, then - start];
                    assert_eq!(now, was);
                    assert!(kind != 1 || look[0] <= look[1], "{look:?}");
                    looks = [looks[0] + look[0], looks[1] + look[1]];
                    let [few, all] = within(own, every);
                    asked = [asked[0] + few, asked[1] + all];
                    ways += usize::from(was.is_some());
                    if loads <= 8 {
                        let near = near(&places, length(from, aim) + DETOUR);
                        let near: Vec<_> = near.iter().map(|&k| places[k]).collect();
                        let bounds = bounds(near.iter().copied());
                        for o in obstacles.iter().filter(|o| o.beside(&bounds)) {
                            left += 1;
                            assert!(near.iter().all(|&a| near.iter().all(|&b| o.clear(a, b))));
                        }
                    }
                }
                println!("{loads} loads, ground {kind}: {ways} ways of {rounds}, legs asked {asked:?}, looks {looks:?}, left out {left}");
                assert!(kind != 0 || asked[0] < asked[1] && looks[0] <= looks[1]);
            }
        }
    }

    /// #8109: a plank whose middle is 11 m from the line and whose end reaches beside it, or only its room: the way
    /// round the box in the middle keeps off it, and no leg goes through it.
    #[test]
    fn i8109_a_plank_that_reaches_in_from_far_off_is_kept_off() {
        let (from, aim) = ([0, -2_000_000], [0, 2_000_000]);
        let (first, _) = held([-200_000, 0], [600_000, 300_000], [1, 0, 1]);
        let alone = way(from, aim, &first, |_, _| true).unwrap();
        assert!(alone[0] > 0, "{alone:?}");
        // From the end that lies in the way to one that ends short of the places the way may take.
        for (end, turn) in [
            (900_000, [1, 0, 1]),
            (1_300_000, [1, 0, 1]),
            (1_300_000, [24, 7, 25]),
        ] {
            let long = 10_000_000;
            let [c, s, r] = turn;
            let middle = [end + c * long / r, s * long / r];
            let (plank, _) = held(middle, [long, 40_000], turn);
            let places = places(from, aim, &first);
            let near = near(&places, length(from, aim) + DETOUR);
            let bounds = bounds(near.iter().map(|&k| places[k]));
            assert!(!plank[0].beside(&bounds), "the plank is left out");
            let (box_, _) = held([-200_000, 0], [600_000, 300_000], [1, 0, 1]);
            let all: Vec<_> = box_.into_iter().chain(plank).collect();
            let now = way(from, aim, &all, |_, _| true).unwrap();
            let clear = |a, b| all.iter().all(|o| o.clear(a, b));
            assert!(clear(from, now));
            assert_eq!(
                Some(now),
                nearest_first(&super::places(from, aim, &all), clear, |_, _| true)
            );
            assert_ne!(now, alone, "the plank changes nothing");
        }
    }
}
