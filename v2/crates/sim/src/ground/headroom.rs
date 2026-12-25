//! Overhead solids on open ground. Keep the usual standing band in the shared mesh.
//! Higher heads (including a hover offset) also check the prepared limits along
//! each movement, without changing the map for other bodies of the same width.
//! What the limits take from a square is read from that square's limits and the
//! terrain under it, never from the ground elsewhere (#8713): squares cut again
//! alone are cut as a whole build cuts them.
//! What hangs over a top farther up than any released body reaches ([`HIGH`]) is worked out when a higher head asks,
//! never with the ground (#10130).
//!
//! And underfoot (#8555): what lies loose no higher than a stride clears, by square. It cuts nothing from the ground;
//! a walker's line reads it to go round it, not along it (`crate::walk`'s `lying`).
use super::scene::Xz;
use super::*;
use std::sync::Arc;

type Square = (i32, i32);
const BAND: i64 = BODY_HIGH * 1000;

/// How far over a top (µm) a solid's underside is no limit worked out with the ground (#10130): 4 m, over the head of
/// every body released (the tallest, with what it floats at, about 3 m). What hangs there takes nothing from the
/// square, and only a head higher than this asks for it ([`Headroom::roofs`]). Before, each roof's outline was laid over
/// every top under it for each body size, most of what an edit's cut took.
const HIGH: i64 = 4_000_000;

#[derive(Debug)]
struct Limit {
    ring: Vec<P>,
    bounds: [i32; 4],
    // A flat support gives a constant gap. On the terrain this is the absolute underside.
    gap: i64,
    terrain: bool,
}

impl Limit {
    /// Whether the terrain lies within the standing band of this solid's underside all over `bb` (µm), its
    /// outline's bounds within one square's window: no body stands under it anywhere on that square.
    fn whole(&self, t: &Terrain, bb: [i64; 4]) -> bool {
        t.lowest(bb) > self.gap - BAND
    }
}

/// A top a body stands on under what hangs over it: its height (µm), its outline and the bounds a solid's outline
/// over it may reach ([`over`]).
#[derive(Debug)]
struct Top {
    y: i64,
    ring: Vec<P>,
    bounds: [i32; 4],
}

/// One square's limits. With each, whether the square's ground is cut round the solid's whole outline
/// ([`Limit::whole`]), as round a box on a ground with no terrain: it is then no limit to a higher head on that
/// square, where no body is under it. Read from the ground under that square alone (#8713).
type Here = Vec<(Arc<Limit>, bool)>;

#[derive(Clone, Debug, Default)]
pub(crate) struct Headroom(
    BTreeMap<Square, Arc<Here>>,
    BTreeMap<Square, Arc<Lying>>,
    BTreeMap<Square, Arc<Standing>>,
    /// The tops of each square that holds a limit read against its terrain in part, for [`Headroom::roofs`].
    BTreeMap<Square, Arc<Vec<Arc<Top>>>>,
);

/// The outlines (µm) of the things lying loose on one square, within a stride's height.
type Lying = Vec<[Xz; 4]>;

/// The grown bounds (mm) of what stands on one square, higher than a stride and lower than a roof: all but the things
/// lying loose.
type Standing = Vec<[i32; 4]>;

fn squares([x, z, u, v]: [i32; 4]) -> impl Iterator<Item = Square> {
    let s = SQUARE as i32;
    (x.div_euclid(s)..=u.div_euclid(s))
        .flat_map(move |i| (z.div_euclid(s)..=v.div_euclid(s)).map(move |j| (i, j)))
}

fn overlap(a: [i64; 4], b: [i64; 4]) -> Option<[i64; 4]> {
    let c = [
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ];
    (c[0] <= c[2] && c[1] <= c[3]).then_some(c)
}

// The square plus the rounding allowance at a cut edge, µm.
fn window((i, j): Square) -> [i64; 4] {
    let side = SQUARE * 1000;
    let (x, z) = (i64::from(i) * side, i64::from(j) * side);
    [x - 4000, z - 4000, x + side + 4000, z + side + 4000]
}

/// The parts of a solid's outline over a top. At a half-open top edge even a
/// path on the grid boundary must miss the support: each edge is grown to
/// allow for both projections' mm rounding.
fn over(ring: &[P], face: &[P]) -> Vec<Vec<P>> {
    let mut on = vec![face.to_vec()];
    for i in 0..face.len() {
        on.push(grow(&[face[i], face[(i + 1) % face.len()]], 4));
    }
    op(&[ring.to_vec()], &on, OverlayRule::Intersect)
        .into_iter()
        .flatten()
        .collect()
}

impl Headroom {
    /// The limits of each square the scene's solids meet; with `only`, of those squares alone (#8366): the same
    /// limits in the same order as without it, for a cut that reads no other square.
    pub(super) fn prepare(
        s: &Scene,
        boxes: &[GrownBox],
        only: Option<&BTreeSet<Square>>,
    ) -> Result<Self, String> {
        Self::prepare_to(s, boxes, only, HIGH)
    }

    /// [`Headroom::prepare`], with what hangs `high` (µm) or more over a top left to who asks.
    fn prepare_to(
        s: &Scene,
        boxes: &[GrownBox],
        only: Option<&BTreeSet<Square>>,
        high: i64,
    ) -> Result<Self, String> {
        let mut out = Self::default();
        if !s.open {
            return Ok(out);
        }
        let squares =
            |bb: [i32; 4]| squares(bb).filter(move |sq| only.is_none_or(|only| only.contains(sq)));
        for ((_, under, top, bb, ..), solid) in boxes.iter().zip(&s.solids) {
            if !solid.lying && *top > scene::STRIDE && *under < BAND {
                for sq in squares(*bb) {
                    Arc::make_mut(out.2.entry(sq).or_default()).push(*bb);
                }
            }
            if !solid.lying || *top <= 0 || *top > scene::STRIDE {
                continue;
            }
            let (xs, zs) = (solid.ring.map(|p| p[0]), solid.ring.map(|p| p[1]));
            let bb = [
                xs.iter().min(),
                zs.iter().min(),
                xs.iter().max(),
                zs.iter().max(),
            ]
            .map(|v| v.map_or(0, |v| v.div_euclid(1000) as i32));
            for sq in squares(bb) {
                Arc::make_mut(out.1.entry(sq).or_default()).push(solid.ring);
            }
        }
        let mut faces: Vec<Arc<Top>> = Vec::new();
        let mut nearby: BTreeMap<Square, Vec<usize>> = BTreeMap::new();
        if s.terrain.is_some() {
            for top in s.tops.iter().chain(&s.covers) {
                let ring = ccw(top
                    .ring
                    .iter()
                    .map(|p| on_grid(&Quat::IDENTITY, &Turn::NONE, *p))
                    .collect::<Result<Vec<_>, _>>()?);
                if ring.len() < 3 {
                    continue;
                }
                let [x, z, u, v] = bounds(&ring);
                let bb = [x - 4, z - 4, u + 4, v + 4];
                // Past the bounds by more than the rounding of an outline over the top ([`over`]), so that every
                // top whose overlay reaches a square is found from that square.
                for sq in squares([x - 12, z - 12, u + 12, v + 12]) {
                    nearby.entry(sq).or_default().push(faces.len());
                }
                faces.push(Arc::new(Top {
                    y: top.y,
                    ring,
                    bounds: bb,
                }));
            }
        }
        // The lowest ground under each square, read once.
        let mut floors: HashMap<Square, i64> = HashMap::new();
        // Many solids share one outline, and a prepare meets the same outline over
        // the same top again and again: each such overlay is worked out once
        // (#8619). It is the same call on the same input, so the limits are the
        // same, in the same order.
        let mut done: HashMap<(usize, usize), Vec<Vec<P>>> = HashMap::new();
        let mut outlines: HashMap<&[P], usize> = HashMap::new();
        for ((ring, _, _, bb, _, contour), solid) in boxes.iter().zip(&s.solids) {
            if !*contour {
                continue;
            }
            let limit = Arc::new(Limit {
                ring: ring.clone(),
                bounds: *bb,
                gap: solid.y0,
                terrain: true,
            });
            // The squares where some ground under its outline may clear its underside: only there can a top
            // under it matter. On the others the square is cut round its whole outline.
            let mut clear = BTreeSet::new();
            for sq in squares(*bb) {
                let window = window(sq);
                let whole = s.terrain.as_ref().is_some_and(|t| {
                    overlap(window, bb.map(|x| i64::from(x) * 1000)).is_some_and(|bb| {
                        // The square's lowest ground is no higher than the lowest under the outline in it: the
                        // same answer, from one read a square.
                        *floors.entry(sq).or_insert_with(|| t.lowest(window)) > limit.gap - BAND
                            || limit.whole(t, bb)
                    })
                });
                if !whole {
                    clear.insert(sq);
                }
                Arc::make_mut(out.0.entry(sq).or_default()).push((Arc::clone(&limit), whole));
            }
            // A top's limits are entered on those squares alone, so only the tops near them are read.
            let near: BTreeSet<usize> = clear
                .iter()
                .filter_map(|sq| nearby.get(sq))
                .flatten()
                .copied()
                .filter(|&k| {
                    let top = &faces[k];
                    meets_box(bb, &top.bounds) && solid.y1 > top.y && solid.y0 - top.y < high
                })
                .collect();
            if near.is_empty() {
                continue;
            }
            let n = outlines.len();
            let outline = *outlines.entry(ring.as_slice()).or_insert(n);
            for k in near {
                let top = &faces[k];
                let overlaps = done
                    .entry((outline, k))
                    .or_insert_with(|| {
                        let t = std::time::Instant::now();
                        let o = over(ring, &top.ring);
                        let us = t.elapsed().as_micros() as usize;
                        let (a, b, c) = if o.is_empty() {
                            ("over empty n", "over empty us", "over empty verts")
                        } else if o.len() == 1 && o[0].len() == ring.len() && o[0].iter().all(|p| ring.contains(p)) {
                            ("over all n", "over all us", "over all verts")
                        } else {
                            ("over part n", "over part us", "over part verts")
                        };
                        crate::laps::n(a, 1);
                        crate::laps::n(b, us);
                        crate::laps::n(c, top.ring.len());
                        if solid.y0 - top.y < BAND { crate::laps::n("over low us", us); }
                        o
                    });
                for overlap in overlaps.iter() {
                    let around = bounds(overlap);
                    let limit = Arc::new(Limit {
                        ring: overlap.clone(),
                        bounds: around,
                        gap: solid.y0 - top.y,
                        terrain: false,
                    });
                    for sq in squares(around).filter(|sq| clear.contains(sq)) {
                        Arc::make_mut(out.0.entry(sq).or_default())
                            .push((Arc::clone(&limit), false));
                    }
                }
            }
        }
        crate::laps::n("# overlays", done.len());
        crate::laps::n("# overlays empty", done.values().filter(|v| v.is_empty()).count());
        crate::laps::n("# solids", boxes.len());
        crate::laps::n("# tops", faces.len());
        for (sq, limits) in &out.0 {
            let in_part = |(limit, whole): &(Arc<Limit>, bool)| limit.terrain && !whole;
            if limits.iter().any(in_part)
                && let Some(near) = nearby.get(sq)
            {
                let tops = near.iter().map(|&k| Arc::clone(&faces[k])).collect();
                out.3.insert(*sq, Arc::new(tops));
            }
        }
        Ok(out)
    }

    /// The limits of `sq` over its tops, from `from` (µm) over one up to `height`, that meet `bb` (µm): what
    /// [`Headroom::prepare`] left out, worked out for a head that reaches so high, as it would have been there.
    fn roofs(&self, sq: Square, bb: [i64; 4], from: i64, height: i64) -> Vec<Limit> {
        let mut out = Vec::new();
        if height <= from {
            return out;
        }
        let (Some(limits), Some(tops)) = (self.0.get(&sq), self.3.get(&sq)) else {
            return out;
        };
        let um = |b: [i32; 4]| b.map(|x| i64::from(x) * 1000);
        for (limit, whole) in limits.iter() {
            if *whole || !limit.terrain || overlap(bb, um(limit.bounds)).is_none() {
                continue;
            }
            for top in tops.iter() {
                let gap = limit.gap - top.y;
                if !(from..height).contains(&gap)
                    || !meets_box(&limit.bounds, &top.bounds)
                    || overlap(bb, um(top.bounds)).is_none()
                {
                    continue;
                }
                for ring in over(&limit.ring, &top.ring) {
                    let bounds = bounds(&ring);
                    if squares(bounds).any(|on| on == sq) {
                        out.push(Limit {
                            ring,
                            bounds,
                            gap,
                            terrain: false,
                        });
                    }
                }
            }
        }
        out
    }

    pub(crate) fn update(&mut self, sq: Square, source: &Self) {
        if let Some(limits) = source.0.get(&sq) {
            self.0.insert(sq, Arc::clone(limits));
        } else {
            self.0.remove(&sq);
        }
        if let Some(lying) = source.1.get(&sq) {
            self.1.insert(sq, Arc::clone(lying));
        } else {
            self.1.remove(&sq);
        }
        if let Some(standing) = source.2.get(&sq) {
            self.2.insert(sq, Arc::clone(standing));
        } else {
            self.2.remove(&sq);
        }
        if let Some(tops) = source.3.get(&sq) {
            self.3.insert(sq, Arc::clone(tops));
        } else {
            self.3.remove(&sq);
        }
    }

    /// What lies loose within a stride's height on the squares that meet `bb` (µm), each once, by its outline's
    /// coordinates: the same however the squares were cut (#5602). One within `off` (µm) of a [`Standing`] thing is
    /// left out.
    pub(crate) fn lying(&self, bb: [i64; 4], off: i64) -> Vec<[Xz; 4]> {
        if self.1.is_empty() {
            return Vec::new();
        }
        let near = |bb: [i64; 4]| {
            let [x, z, u, v] = bb.map(|x| x.div_euclid(SQUARE * 1000) as i32);
            ((x, z)..=(u, v), z..=v)
        };
        let stands_by = |ring: &[Xz; 4]| {
            let (xs, zs) = (ring.map(|p| p[0]), ring.map(|p| p[1]));
            let least = |v: [i64; 4]| v.into_iter().fold(i64::MAX, i64::min) - off;
            let most = |v: [i64; 4]| v.into_iter().fold(i64::MIN, i64::max) + off;
            let about = [least(xs), least(zs), most(xs), most(zs)];
            let (squares, across) = near(about);
            self.2
                .range(squares)
                .filter(|((_, j), _)| across.contains(j))
                .flat_map(|(_, s)| s.iter())
                .any(|s| overlap(about, s.map(|x| i64::from(x) * 1000)).is_some())
        };
        let (squares, across) = near(bb);
        let mut out: Vec<[Xz; 4]> = self
            .1
            .range(squares)
            .filter(|((_, j), _)| across.contains(j))
            .flat_map(|(_, l)| l.iter().copied())
            .collect();
        out.sort_unstable();
        out.dedup();
        out.retain(|r| !stands_by(r));
        out
    }

    /// The square's open ground less what its limits take from it in part, and the outlines of the solids it is
    /// cut round whole, for the square's one difference with its other boxes ([`cut_level`]).
    pub(super) fn cut(
        &self,
        sq: Square,
        t: Option<&Terrain>,
        open: IntShapes<i32>,
    ) -> (IntShapes<i32>, Vec<Vec<P>>) {
        let mut whole = Vec::new();
        let Some(limits) = self.0.get(&sq) else {
            return (open, whole);
        };
        let window = window(sq);
        let mut clips = Vec::new();
        for (limit, all) in limits.iter() {
            if !limit.terrain {
                if limit.gap < BAND {
                    clips.push(limit.ring.clone());
                }
                continue;
            }
            if *all {
                whole.push(limit.ring.clone());
                continue;
            }
            let Some(t) = t else { continue };
            let mut high = Vec::new();
            let Some(bb) = overlap(window, limit.bounds.map(|x| i64::from(x) * 1000)) else {
                continue;
            };
            t.above(bb, limit.gap - BAND, |b| {
                let [x, z, u, v] = b.map(|a| a.div_euclid(1000) as i32);
                high.push(square_ring([x - 2, z - 2, u + 2, v + 2]));
            });
            if !high.is_empty() {
                clips.extend(
                    op(
                        std::slice::from_ref(&limit.ring),
                        &high,
                        OverlayRule::Intersect,
                    )
                    .into_iter()
                    .flatten(),
                );
            }
        }
        if clips.is_empty() {
            (open, whole)
        } else {
            (shapes_op(&open, &clips, OverlayRule::Difference), whole)
        }
    }

    /// The grown outlines (µm) that meet `bb` (µm) of what a body up to `height` (µm) has no room under, though the
    /// ground is not cut for it: each once, by its coordinates, the same however the squares were cut (#8145).
    pub(crate) fn low(&self, t: Option<&Terrain>, height: i64, bb: [i64; 4]) -> Vec<Vec<Xz>> {
        let mut out = Vec::new();
        if height <= BAND {
            return out;
        }
        let um = |p: &P| [i64::from(p.x) * 1000, i64::from(p.y) * 1000];
        let [x, z, u, v] = bb.map(|x| x.div_euclid(SQUARE * 1000) as i32);
        for (&sq, limits) in self.0.range((x, z)..=(u, v)) {
            let Some(here) = overlap(bb, window(sq)) else {
                continue;
            };
            for (limit, _) in limits.iter().filter(|(_, whole)| !whole) {
                let Some(over) = overlap(here, limit.bounds.map(|x| i64::from(x) * 1000)) else {
                    continue;
                };
                let low = match t.filter(|_| limit.terrain) {
                    Some(t) => {
                        let mut low = false;
                        t.above(over, limit.gap.saturating_sub(height), |_| low = true);
                        low
                    }
                    None => (BAND..height).contains(&limit.gap),
                };
                if low {
                    out.push(limit.ring.iter().map(um).collect());
                }
            }
            for limit in self.roofs(sq, here, HIGH, height) {
                if overlap(here, limit.bounds.map(|x| i64::from(x) * 1000)).is_some() {
                    out.push(limit.ring.iter().map(um).collect());
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    pub(crate) fn permits(
        &self,
        t: Option<&Terrain>,
        height: i64,
        a: [i64; 2],
        b: [i64; 2],
    ) -> bool {
        if height <= BAND || self.0.is_empty() {
            return true;
        }
        let ([x, z], [u, v]) = (a, b);
        let line = [x.min(u), z.min(v), x.max(u), z.max(v)];
        if line.iter().any(|x| x.unsigned_abs() >= (1 << 29) * 1000) {
            return false;
        }
        let [x, z, u, v] = line.map(|x| x.div_euclid(SQUARE * 1000) as i32);
        for (&sq, limits) in self.0.range((x, z)..=(u, v)) {
            let Some(line) = overlap(line, window(sq)) else {
                continue;
            };
            for (limit, whole) in limits.iter() {
                if *whole || (!limit.terrain && (limit.gap >= height || limit.gap < BAND)) {
                    continue;
                }
                let Some(bb) = overlap(line, limit.bounds.map(|x| i64::from(x) * 1000)) else {
                    continue;
                };
                if !crosses(&limit.ring, a, b) {
                    continue;
                }
                if !limit.terrain {
                    return false;
                }
                let Some(t) = t else {
                    if limit.gap < height {
                        return false;
                    }
                    continue;
                };
                let mut blocked = false;
                t.above(bb, limit.gap.saturating_sub(height), |r| {
                    // Ignore high ground beside a diagonal crossing.
                    let [x, z, u, v] = r.map(|n| n.div_euclid(1000) as i32);
                    blocked |= crosses(&square_ring([x - 1, z - 1, u + 1, v + 1]), a, b);
                });
                if blocked {
                    return false;
                }
            }
            for limit in self.roofs(sq, line, HIGH, height) {
                if overlap(line, limit.bounds.map(|x| i64::from(x) * 1000)).is_some()
                    && crosses(&limit.ring, a, b)
                {
                    return false;
                }
            }
        }
        true
    }
}

// Closed segment and simple polygon, in µm. A touch counts.
fn crosses(ring: &[P], a: [i64; 2], b: [i64; 2]) -> bool {
    let um = |p: P| [i64::from(p.x) * 1000, i64::from(p.y) * 1000];
    let side = |p: [i64; 2], q: [i64; 2], r: [i64; 2]| {
        (i128::from(q[0] - p[0]) * i128::from(r[1] - p[1])
            - i128::from(q[1] - p[1]) * i128::from(r[0] - p[0]))
        .signum()
    };
    let mut inside = false;
    for i in 0..ring.len() {
        let (p, q) = (um(ring[i]), um(ring[(i + 1) % ring.len()]));
        let sa = side(p, q, a);
        if (p[1] > a[1]) != (q[1] > a[1]) && (sa > 0) == (q[1] > p[1]) {
            inside = !inside;
        }
        if (0..2).all(|k| a[k].min(b[k]) <= p[k].max(q[k]) && b[k].max(a[k]) >= p[k].min(q[k]))
            && sa * side(p, q, b) <= 0
            && side(a, b, p) * side(a, b, q) <= 0
        {
            return true;
        }
    }
    inside
}
