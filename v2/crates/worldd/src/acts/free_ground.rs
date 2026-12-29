//! Where a body may go down on the ground (#11864, [`sim::forms::free_ground`]): the stretch it takes there, on the walkers'
//! map of its own size, which leaves out what stands on the ground, and clear of every other body.
use replica::encode::Value;
use replica::ids::Id;
use replica::pose::{Support, Vec3};
use replica::rules::json::Value as Json;
use sim::forms::free_ground::{Down, Free, Lain};
use sim::spots::{flat, to_segment};
use sim::walk::town::View;

use super::{Sight, entry_as_written};

/// How far apart the points of a stretch are that are looked up on the map, µm: under a body's radius.
const SAMPLE: i64 = 200_000;
/// What two bodies' stretches keep between them beyond both radii where a place is looked for, µm: arms lie beside.
const SPARE: i64 = 150_000;
/// How far off a place is looked for at most, and how far one ring is from the next, µm.
const FAR: i64 = 3_000_000;
const RING: i64 = 500_000;
/// How far off its own place a body that stands beyond the map's edge is judged from, and in what steps it is looked for,
/// µm: the map ends 60 mm short of where a body would touch what stands there.
const EDGE: i64 = 120_000;
const EDGE_STEP: i64 = 40_000;
/// How far off another body may stand and still reach into a stretch looked at, µm: the farthest place, and two bodies'
/// lengths.
const NEAR: i64 = FAR + 4_500_000;
/// How much higher or lower another surface lies at most for a body on it to lie beside one on this, µm.
const LEVEL: i64 = 300_000;
/// The turns looked at, in sixteenths, nearest first: all of them where the body stands, a few at each place farther off.
const TURNS: [usize; 16] = [0, 1, 15, 2, 14, 3, 13, 4, 12, 5, 11, 6, 10, 7, 9, 8];
const FEW: [usize; 5] = [0, 4, 12, 2, 14];
/// The sixteenths of a turn, in thousandths: how much of the way ahead and of the way to its side.
const PARTS: [(i64, i64); 16] = [
    (1_000, 0),
    (924, 383),
    (707, 707),
    (383, 924),
    (0, 1_000),
    (-383, 924),
    (-707, 707),
    (-924, 383),
    (-1_000, 0),
    (-924, -383),
    (-707, -707),
    (-383, -924),
    (0, -1_000),
    (383, -924),
    (707, -707),
    (924, -383),
];

/// The way `ahead` (1 m long) turned by `k` sixteenths.
fn turned(ahead: Vec3, k: usize) -> Vec3 {
    let (c, s) = PARTS[k % 16];
    Vec3::new(
        (ahead.x * c - ahead.z * s) / 1000,
        0,
        (ahead.x * s + ahead.z * c) / 1000,
    )
}

/// The point `by` µm along the way `ahead` (1 m long) from `p`.
fn along(p: Vec3, ahead: Vec3, by: i64) -> Vec3 {
    let part = |v: i64| v * (by / 1000) / 1000;
    Vec3::new(p.x + part(ahead.x), p.y, p.z + part(ahead.z))
}

/// The line a body lies along from `p`: its ends.
type Line = [Vec3; 2];

/// How far two lines are from each other across the plan, µm: 0 where they cross.
fn apart([a, b]: Line, [c, d]: Line) -> i64 {
    let side = |p: Vec3, q: Vec3, r: Vec3| {
        (i128::from(q.x - p.x) * i128::from(r.z - p.z)
            - i128::from(q.z - p.z) * i128::from(r.x - p.x))
        .signum()
    };
    if side(a, b, c) * side(a, b, d) < 0 && side(c, d, a) * side(c, d, b) < 0 {
        return 0;
    }
    to_segment(a, c, d)
        .min(to_segment(b, c, d))
        .min(to_segment(c, a, b))
        .min(to_segment(d, a, b))
}

/// Another body near: who, the line it takes and its radius, µm.
type Other = (Id, Line, i64);

/// A round of ground that is no place to go down on: its middle and how far out it goes, µm (`geometry.clear_mm`).
type Round = (Vec3, i64);

/// Whether what stands on the ground of `node` leaves all of `line` free, for a body of radius `radius` that keeps out of
/// `rounds`.
fn clear(view: &View<'_>, node: Id, [a, b]: Line, (rounds, radius): (&[Round], i64)) -> bool {
    if rounds
        .iter()
        .any(|(p, far)| to_segment(*p, a, b) < far + radius)
    {
        return false;
    }
    let n = flat(a, b) / SAMPLE + 1;
    (0..=n).all(|k| {
        let part = |a: i64, b: i64| a + (b - a) * k / n;
        let q = Vec3::new(part(a.x, b.x), a.y, part(a.z, b.z));
        view.on_map(node, q) && !view.in_passage(node, q)
    })
}

impl Sight<'_> {
    /// How tall `body` is, µm.
    fn tall_of(&self, body: Id) -> i64 {
        (self.builds.get(&body))
            .map_or(sim::slots::STANDARD_BUILD.height_mm, |b| b.height_mm)
            .saturating_mul(1000)
    }

    /// The line the body `body` takes where it is down as `down` at `p`, facing `ahead`.
    fn line_of(&self, body: Id, down: Down, p: Vec3, ahead: Vec3) -> Line {
        let tall = self.tall_of(body);
        let ends = down.along(tall, self.radius_of(body));
        ends.map(|by| along(p, ahead, by))
    }

    /// The rounds about the things on `node` near `at` that are no place to go down on, as their entries say.
    fn kept_clear(&self, node: Id, at: Vec3) -> Vec<Round> {
        let on = (self.tree.handle(node)).and_then(|h| self.tree.children(h));
        let things = on.unwrap_or_default().iter();
        let near = things.filter_map(|h| {
            let n = self.tree.node(*h)?;
            let p = n.place().filter(|_| n.slot().is_none())?.position;
            if flat(p, at) > NEAR {
                return None;
            }
            let entry = entry_as_written(self.kinds, self.tree, &n)?;
            let far = match entry.get("geometry")?.get("clear_mm")? {
                Json::Int(far) => i64::try_from(*far).ok()?,
                _ => return None,
            };
            let size = match n.fields().get(&import_eden::F_SCALE) {
                Some(Value::Uint(u)) => i64::try_from(*u).ok()?,
                _ => 1_000_000,
            };
            Some((p, far.checked_mul(size)? / 1000))
        });
        near.collect()
    }

    /// [`sim::moves::Reach::free_ground`].
    pub(super) fn ground_to_lie(&self, mine: &Lain, others: &[Lain], again: bool) -> Option<Free> {
        let me = self.bodies.get(&mine.body)?;
        if !matches!(me.pose.support, Support::Surface { .. }) {
            return None;
        }
        let (node, at) = (sim::walk::node_of(me), me.pose.position);
        let stands = at;
        // Where the ground of a surface is shorter than the body every way (one sheet of a deck of several) its map says
        // nothing of what the body lies across: there only the bodies count, those on the surfaces beside it too.
        let long = self.tall_of(mine.body) / 1000;
        let small = self
            .with_view(mine.body, |view| {
                let pieces = view.surfaces().get(&node)?.pieces();
                let mut reach = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
                for [x, _, z] in pieces.iter().flat_map(|p| p.vertices.iter().copied()) {
                    let [a, b, c, d] = reach;
                    reach = [a.min(x), b.min(z), c.max(x), d.max(z)];
                    if i64::from(reach[2] - reach[0]).max(i64::from(reach[3] - reach[1])) >= long {
                        return Some(false);
                    }
                }
                Some(true)
            })
            .flatten()
            .unwrap_or(false);
        let metre = |q: replica::pose::Quat| q.rotate(Vec3::new(1_000_000, 0, 0)).ok();
        let ahead = metre(mine.faces)?;
        let mut near: Vec<Other> = Vec::new();
        for (id, b) in self.bodies.iter().filter(|(id, _)| **id != mine.body) {
            let lain = others.iter().find(|l| l.body == *id);
            let (on, p) = match lain.and_then(|l| l.at) {
                Some(there) => there,
                // Only one in a place of a thing has to be carried onto its floor.
                None if sim::walk::node_of(b) == node && b.pose.frame.slot.is_none() => {
                    (node, b.pose.position)
                }
                None => self.body_on_floor(*id, b),
            };
            if on != node && !small {
                continue;
            }
            let mut line = lain
                .and_then(|l| Some(self.line_of(*id, l.down, p, metre(l.faces)?)))
                .unwrap_or([p, p]);
            if on != node {
                let here = line.map(|q| crate::swing::into_frame(self.tree, on, q, node));
                let [Some(a), Some(b)] = here else { continue };
                if (a.y - at.y).abs() > LEVEL {
                    continue;
                }
                line = [a, b];
            }
            if flat(line[0], at) > NEAR {
                continue;
            }
            near.push((*id, line, self.radius_of(*id)));
        }
        let radius = self.radius_of(mine.body);
        let line = |p: Vec3, ahead: Vec3| self.line_of(mine.body, mine.down, p, ahead);
        let gap = |l: Line, (_, other, r): &Other| apart(l, *other) - radius - r;
        let free = |l: Line, spare: i64| near.iter().all(|o| gap(l, o) >= spare);
        let overlapped = |here: Line| {
            let mut by: Vec<(i64, Id)> = (near.iter())
                .filter(|o| gap(here, o) < 0)
                .map(|o| (gap(here, o), o.0))
                .collect();
            by.sort_unstable();
            Free::Nowhere(by.into_iter().map(|(_, id)| id).collect())
        };
        if small {
            let here = line(at, ahead);
            if free(here, 0) {
                return Some(Free::Here);
            }
            let mut ways = TURNS.iter().map(|&k| turned(ahead, k));
            let way = ways.find(|f| free(line(at, *f), SPARE));
            let turned = |faces| Free::There {
                by: Vec3::ZERO,
                faces,
            };
            return Some(way.map_or_else(|| overlapped(here), turned));
        }
        let rounds = self.kept_clear(node, at);
        let keeps = (rounds.as_slice(), radius);
        self.with_view(mine.body, |view| {
            // The map ends a hand's width from what stands on the ground: one who stands nearer to it than that is judged
            // from the ground beside it. With none so near, the world does not know the ground there.
            let near_by = || {
                let ways = (1..=EDGE / EDGE_STEP).flat_map(|k| TURNS.map(|t| (k, t)));
                ways.map(|(k, t)| along(at, turned(ahead, t), k * EDGE_STEP))
                    .find(|p| view.on_map(node, *p))
            };
            let at = Some(at)
                .filter(|p| view.on_map(node, *p))
                .or_else(near_by)?;
            let here = line(at, ahead);
            let fits = |p: Vec3, faces: Vec3| {
                let l = line(p, faces);
                free(l, SPARE) && clear(view, node, l, keeps)
            };
            let there = |p: Vec3, faces: Vec3| Free::There {
                by: Vec3::new(p.x - stands.x, 0, p.z - stands.z),
                faces,
            };
            if free(here, 0) && (again || clear(view, node, here, keeps)) {
                // One who stands off the map steps onto it: that is the place that was judged.
                let moves = !again && at != stands;
                return Some(if moves { there(at, ahead) } else { Free::Here });
            }
            let ways = |turns: &'static [usize]| turns.iter().map(move |&k| turned(ahead, k));
            if let Some(faces) = ways(&TURNS).find(|f| fits(at, *f)) {
                return Some(there(at, faces));
            }
            for ring in 1..=FAR / RING {
                for way in ways(&TURNS) {
                    let p = along(at, way, ring * RING);
                    // A few steps over free ground, never round a wall.
                    if !clear(view, node, [at, p], (&[], 0))
                        || view.stand_reached(node, p, (node, at)).is_none()
                    {
                        continue;
                    }
                    if let Some(faces) = ways(&FEW).find(|f| fits(p, *f)) {
                        return Some(there(p, faces));
                    }
                }
            }
            Some(overlapped(here))
        })
        .flatten()
    }
}
