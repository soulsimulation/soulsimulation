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
    past(from, aim, &ahead, &obstacles, |a, b| match low {
        true => town.walks(me, a, b),
        false => town.clear_level_from(me, a, b),
    })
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

    fn clear(&self, a: Point, b: Point) -> bool {
        let d = delta(b, a);
        match self {
            Self::Material { ring, room, .. } => {
                // As in the stationary sweep, a walker already close to a
                // corner can leave when the entire load lies behind the step.
                outside_face(a, b, room)
                    || (a != b && ring.iter().all(|&p| dot(delta(a, p), d) >= 0))
            }
            Self::Holder { at, room, .. } => {
                outside_face(a, b, room)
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

fn outside_face(a: Point, b: Point, ring: &[Point]) -> bool {
    (0..ring.len()).any(|i| {
        let p = ring[i];
        let q = ring[(i + 1) % ring.len()];
        let inside = side(p, q, ring[(i + 2) % ring.len()]).signum();
        let outside = |r| side(p, q, r) * inside <= 0;
        inside != 0 && outside(a) && outside(b)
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

fn detour(
    from: Point,
    aim: Point,
    obstacles: &[Obstacle],
    supported: impl Fn(Point, Point) -> bool,
) -> Option<Point> {
    let clear = |a, b| obstacles.iter().all(|o| o.clear(a, b));
    let mut nodes = vec![from, aim];
    let mut offer = |p| {
        // Each place once: a second one at the same spot has the same legs, and is never the earlier.
        if !nodes.contains(&p) && clear(p, p) {
            nodes.push(p);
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
    use crate::spent as sp;
    let new = || {
        sp::time(sp::LEG_NEW, || {
            let mut legs = Legs::new(&nodes, clear, |a, b| {
                sp::add(sp::LEGS, 1);
                supported(a, b)
            });
            let corner = legs.first_corner();
            sp::add(sp::SEARCHES, legs.searches as u64);
            corner
        })
    };
    let old = || {
        sp::time(sp::LEG_OLD, || {
            nearest_first(&nodes, |a, b| {
                clear(a, b) && {
                    sp::add(sp::LEGS_OLD, 1);
                    supported(a, b)
                }
            })
        })
    };
    let (now, was) = if sp::turn() {
        let now = new();
        (now, old())
    } else {
        let was = old();
        (new(), was)
    };
    if now != was {
        eprintln!("long-step: LEG DIFFERS");
    }
    now
}

/// After so many legs without ground a way asks for the ground of each leg as it comes to it ([`Legs::first_corner`]).
const STRUCK: usize = 8;

/// What is known of the leg from one place of a way to another.
#[derive(Clone, Copy, PartialEq)]
enum Leg {
    Unseen,
    /// Nothing stands in it; its ground has not been asked for.
    Open,
    Firm,
    Barred,
}

/// The legs between the places a way may take: where it begins, the goal at index 1, then the corners, each place once.
/// Whether something stands in a leg is cheap to say, whether it has ground is not.
struct Legs<'a, C, S> {
    places: &'a [Point],
    clear: C,
    supported: S,
    /// By place, once a leg from there was looked at, and by the place the leg goes to.
    known: Vec<Vec<Leg>>,
    searches: usize,
}

impl<'a, C: Fn(Point, Point) -> bool, S: Fn(Point, Point) -> bool> Legs<'a, C, S> {
    fn new(places: &'a [Point], clear: C, supported: S) -> Self {
        Self {
            places,
            clear,
            supported,
            known: vec![Vec::new(); places.len()],
            searches: 0,
        }
    }

    /// First place of the shortest way whose legs all are clear and have ground, to the goal.
    ///
    /// The shortest way is found as if every clear leg had ground, and only its own legs are asked, from its beginning;
    /// one that has none is struck and the way is found again. What is found so is the shortest there is: the search
    /// left out no leg that may be taken. Of equal ways it is the same one, since a leg too many never goes before an
    /// equal one that comes earlier. No leg is asked that a search asking each leg it comes to would not ask: the way
    /// to where it begins is firm by then, and shorter than any to the goal. Where many legs have no ground such a
    /// search ends it, so there are [`STRUCK`] + 1 at the most.
    fn first_corner(&mut self) -> Option<Point> {
        while self.searches < STRUCK {
            let way = self.shortest(Self::open)?;
            if way.windows(2).all(|leg| self.firm(leg[0], leg[1])) {
                return Some(self.places[way[1]]);
            }
        }
        self.shortest(Self::firm).map(|way| self.places[way[1]])
    }

    /// Whether the leg may be one, as far as is known without asking for its ground.
    fn open(&mut self, i: usize, j: usize) -> bool {
        if self.known[i].is_empty() {
            self.known[i] = vec![Leg::Unseen; self.places.len()];
        }
        if self.known[i][j] == Leg::Unseen {
            self.known[i][j] = match (self.clear)(self.places[i], self.places[j]) {
                true => Leg::Open,
                false => Leg::Barred,
            };
        }
        self.known[i][j] != Leg::Barred
    }

    /// Whether the leg is one. Its ground is asked for once.
    fn firm(&mut self, i: usize, j: usize) -> bool {
        if self.open(i, j) && self.known[i][j] == Leg::Open {
            self.known[i][j] = match (self.supported)(self.places[i], self.places[j]) {
                true => Leg::Firm,
                false => Leg::Barred,
            };
        }
        self.known[i][j] == Leg::Firm
    }

    /// The places of the shortest way to the goal over the legs that `may` be taken.
    fn shortest(&mut self, may: fn(&mut Self, usize, usize) -> bool) -> Option<Vec<usize>> {
        self.searches += 1;
        let n = self.places.len();
        let mut distance = vec![u128::MAX; n];
        let mut visited = vec![false; n];
        let mut before = vec![0; n];
        distance[0] = 0;
        loop {
            let i = (0..n)
                .filter(|&k| !visited[k] && distance[k] != u128::MAX)
                .min_by_key(|&k| distance[k])?;
            if i == 1 {
                break;
            }
            visited[i] = true;
            for j in 0..n {
                if visited[j] {
                    continue;
                }
                let d = distance[i] + length(self.places[i], self.places[j]);
                if d < distance[j] && may(self, i, j) {
                    distance[j] = d;
                    before[j] = i;
                }
            }
        }
        let mut way = vec![1];
        while let Some(&k) = way.last().filter(|&&k| k != 0) {
            way.push(before[k]);
        }
        way.reverse();
        Some(way)
    }
}

fn length(a: Point, b: Point) -> u128 {
    let d = delta(a, b);
    dot(d, d).isqrt() as u128
}

/// The same first place, by a search that asks every leg it comes to: what [`Legs::first_corner`] is held to.
fn nearest_first(nodes: &[Point], visible: impl Fn(Point, Point) -> bool) -> Option<Point> {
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
            if d < distance[j] && visible(a, b) {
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

    /// Asks, in the order they were asked, of a search over a made-up ground.
    type Asked = std::cell::RefCell<Vec<(Point, Point)>>;

    /// #8109: ways among a few places on a small grid, so that many are of equal length, with legs barred and legs
    /// without ground at random. The first corner is that of the search that asks every leg it comes to, no leg is
    /// asked that it does not ask, none twice, and the searches have an end.
    #[test]
    fn i8109_a_way_asks_only_its_own_legs_for_ground_and_is_the_same() {
        let mut x = 8109_u64;
        let mut next = |n: u64| {
            x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            (z ^ (z >> 31)) % n
        };
        let (mut ways, mut none, mut ties, mut ended) = (0, 0, 0, 0);
        let (mut few, mut all) = (0, 0);
        for _ in 0..40_000 {
            let (side, count) = (2 + next(5), 2 + next(14) as usize);
            let mut places: Vec<Point> = Vec::new();
            for _ in 0..count {
                let p = [next(side) as i64, next(side) as i64];
                if !places.contains(&p) {
                    places.push(p);
                }
            }
            if places.len() < 2 {
                continue;
            }
            // Of ten legs, how many are barred and how many have no ground: from none to all.
            let (barred, bare, seed) = (next(8), next(11), next(u64::MAX));
            let of = |a: Point, b: Point, salt: u64| {
                let key = [a[0], a[1], b[0], b[1]].iter().fold(seed ^ salt, |h, &v| {
                    (h ^ v as u64).wrapping_mul(0x100_0000_01b3).rotate_left(23)
                });
                (key ^ (key >> 31)).wrapping_mul(0x94d0_49bb_1331_11eb) >> 40
            };
            let clear = |a: Point, b: Point| of(a, b, 1) % 10 >= barred;
            let ground = |a: Point, b: Point| of(a, b, 2) % 10 >= bare;
            let every = Asked::default();
            let was = nearest_first(&places, |a, b| {
                clear(a, b) && {
                    every.borrow_mut().push((a, b));
                    ground(a, b)
                }
            });
            let own = Asked::default();
            let mut legs = Legs::new(&places, clear, |a, b| {
                own.borrow_mut().push((a, b));
                ground(a, b)
            });
            let now = legs.first_corner();
            assert_eq!(now, was, "{places:?}");
            let (every, own) = (every.into_inner(), own.into_inner());
            assert!(own.iter().all(|leg| every.contains(leg)), "{places:?}");
            assert!((1..own.len()).all(|i| !own[..i].contains(&own[i])));
            assert!(legs.searches <= STRUCK + 1);
            // Of equal ways the other one, where there is one: the goal and the corners the other way about.
            let mut turned = places.clone();
            turned[2..].reverse();
            let other = nearest_first(&turned, |a, b| clear(a, b) && ground(a, b));
            ways += usize::from(was.is_some());
            none += usize::from(was.is_none());
            ties += usize::from(other != was);
            ended += usize::from(legs.searches == STRUCK + 1);
            few += own.len();
            all += every.len();
        }
        assert!(ways > 5_000 && none > 5_000 && ties > 500 && ended > 100, "{ways} {none} {ties} {ended}");
        assert!(few * 2 < all, "{few} of {all}");
    }

    /// #8109: a long load and its four holders on level ground, passed by one walker: the ground is asked for the legs
    /// of the way taken. Where no leg has any, as often as before and no more.
    #[test]
    fn i8109_a_way_round_a_load_asks_the_ground_a_few_times() {
        let size = Size::Standard;
        let ring = [
            [-2_000_000, -200_000],
            [2_000_000, -200_000],
            [2_000_000, 200_000],
            [-2_000_000, 200_000],
        ];
        let holders = [[-1_500_000, 500_000], [1_500_000, 500_000], [-1_500_000, -500_000], [1_500_000, -500_000]];
        let mut obstacles = vec![Obstacle::material(ring, size)];
        obstacles.extend(holders.map(|at| Obstacle::holder(at, size, size)));
        let clear = |a, b| obstacles.iter().all(|o| o.clear(a, b));
        let (from, aim) = ([0, -3_000_000], [100_000, 3_000_000]);
        let mut places = vec![from, aim];
        for o in &obstacles {
            let corners = match o {
                Obstacle::Material { corners, .. } => &corners[..],
                Obstacle::Holder { corners, .. } => &corners[..],
            };
            places.extend(corners.iter().filter(|&&p| clear(p, p)));
        }
        for level in [true, false] {
            let (every, own) = (Asked::default(), Asked::default());
            let was = nearest_first(&places, |a, b| {
                clear(a, b) && {
                    every.borrow_mut().push((a, b));
                    level
                }
            });
            let mut legs = Legs::new(&places, clear, |a, b| {
                own.borrow_mut().push((a, b));
                level
            });
            assert_eq!(legs.first_corner(), was);
            assert_eq!(was.is_some(), level);
            let (every, own) = (every.into_inner().len(), own.into_inner().len());
            assert!(own <= every, "{own} of {every}");
            assert!(!level || own <= 5 && every >= 3 * own, "{own} of {every}");
        }
    }
}
