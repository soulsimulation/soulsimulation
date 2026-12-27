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
const LOW: i64 = BODY_LOW * 1000;

/// How far over a top (µm) a solid's underside is no limit worked out with the ground (#10130): 4 m, over the head of
/// every body released (the tallest, with what it floats at, about 3 m). What hangs there takes nothing from the
/// square, and only a head higher than this asks for it ([`Headroom::roofs`]). Before, each roof's outline was laid over
/// every top under it for each body size, most of what an edit's cut took.
pub(super) const HIGH: i64 = 4_000_000;

#[derive(Debug)]
struct Limit {
    ring: Vec<P>,
    bounds: [i32; 4],
    // A flat support gives a constant gap. On the terrain this is the absolute underside.
    gap: i64,
    terrain: bool,
    /// Ground as high as this is over the solid, or no more than a stride under its top: it takes nothing there.
    until: i64,
}

impl Limit {
    /// The parts of `bb` (µm) where the terrain leaves less than `height` under this solid.
    fn tight(&self, t: &Terrain, bb: [i64; 4], height: i64, each: impl FnMut([i64; 4])) {
        t.between(bb, (self.gap.saturating_sub(height), self.until), each);
    }

    /// Whether the terrain lies within the standing band of this solid's underside all over `bb` (µm), its
    /// outline's bounds within one square's window: no body stands under it anywhere on that square.
    fn whole(&self, t: &Terrain, bb: [i64; 4]) -> bool {
        t.lowest(bb) > self.gap - BAND
    }
}

/// A top a body stands on under what hangs over it: its height (µm), its outline and the bounds a solid's outline
/// over it may reach ([`over`]).
struct Top {
    y: i64,
    ring: Vec<P>,
    bounds: [i32; 4],
}

impl Top {
    /// The top of outline `ring` (µm) at `y`; none for an outline of no area.
    fn of(y: i64, ring: &[Xz]) -> Result<Option<Top>, String> {
        let on = |p: &Xz| on_grid(&Quat::IDENTITY, &Turn::NONE, *p);
        let ring = ccw(ring.iter().map(on).collect::<Result<Vec<_>, _>>()?);
        if ring.len() < 3 {
            return Ok(None);
        }
        let [x, z, u, v] = bounds(&ring);
        let bounds = [x - 4, z - 4, u + 4, v + 4];
        Ok(Some(Top { y, ring, bounds }))
    }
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

/// Whether `ring` lies off `face` farther than [`over`] grows it and rounds, so that their overlay is empty, told
/// without it (#10130): three in four of the tops whose bounds meet a solid's outline are roads and lawns that pass it
/// by, and the overlay of a long one costs half a millisecond.
fn apart(ring: &[P], face: &[P]) -> bool {
    // 4 mm grown, the corners' rounding, and more than the overlay moves a point by.
    const OFF: i64 = 16;
    let v = |p: P| [i64::from(p.x), i64::from(p.y)];
    let edge = |r: &[P], k: usize| (v(r[k]), v(r[(k + 1) % r.len()]));
    // The extent of `of` along `n`.
    let along = |n: [i64; 2], of: &[P]| {
        of.iter().fold((i64::MAX, i64::MIN), |(lo, hi), p| {
            let p = v(*p);
            let d = n[0] * p[0] + n[1] * p[1];
            (lo.min(d), hi.max(d))
        })
    };
    // Along an edge's normal no point is farther than its length times the way between, so a gap wider than OFF of
    // the normal's own length, taken as its two sides' sum, is a way between of more than OFF.
    let normal = |(a, b): ([i64; 2], [i64; 2])| [b[1] - a[1], a[0] - b[0]];
    let gap = |n: [i64; 2]| (n[0].abs() + n[1].abs()) * OFF;
    let sides: Vec<_> = (0..ring.len())
        .map(|k| {
            let n = normal(edge(ring, k));
            (n, along(n, ring), gap(n))
        })
        .filter(|(n, ..)| *n != [0, 0])
        .collect();
    let mut turns = 0;
    let at = v(ring[0]);
    for k in 0..face.len() {
        let (a, b) = edge(face, k);
        let line = [face[k], face[(k + 1) % face.len()]];
        let past = |&(n, (lo, hi), gap): &([i64; 2], (i64, i64), i64)| {
            let (p, q) = along(n, &line);
            p > hi + gap || q < lo - gap
        };
        let n = normal((a, b));
        let beside = || {
            let ((lo, hi), (p, q)) = (along(n, ring), along(n, &line));
            n != [0, 0] && (lo > q + gap(n) || hi < p - gap(n))
        };
        if !sides.iter().any(past) && !beside() {
            return false;
        }
        // How often the face's outline goes round the ring's first point.
        let left = (b[0] - a[0]) * (at[1] - a[1]) - (at[0] - a[0]) * (b[1] - a[1]);
        if a[1] <= at[1] && b[1] > at[1] && left > 0 {
            turns += 1;
        } else if a[1] > at[1] && b[1] <= at[1] && left < 0 {
            turns -= 1;
        }
    }
    turns == 0
}

/// The parts of a solid's outline over a top. At a top's edge even a
/// path on the grid boundary must miss the support: each edge is grown to
/// allow for both projections' mm rounding.
fn over(ring: &[P], face: &[P]) -> Vec<Vec<P>> {
    match apart(ring, face) {
        true => Vec::new(),
        false => laid(ring, face),
    }
}

/// [`over`], by the overlay itself.
fn laid(ring: &[P], face: &[P]) -> Vec<Vec<P>> {
    let mut on = vec![face.to_vec()];
    for i in 0..face.len() {
        on.push(grow(&[face[i], face[(i + 1) % face.len()]], 4));
    }
    op(&[ring.to_vec()], &on, OverlayRule::Intersect)
        .into_iter()
        .flatten()
        .collect()
}

/// Whether the box `b` (µm) meets the solid's outline `ring`, whose bounds it lies within: no edge of the outline has
/// it all on its far side.
fn under_it(ring: &[Xz; 4], [x, z, u, v]: [i64; 4]) -> bool {
    (0..4).all(|k| {
        let (a, b) = (ring[k], ring[(k + 1) % 4]);
        let n = [i128::from(b[1] - a[1]), i128::from(a[0] - b[0])];
        let along = |p: &Xz| n[0] * i128::from(p[0]) + n[1] * i128::from(p[1]);
        let span = |of: [Xz; 4]| {
            let on = of.map(|p| along(&p));
            on.into_iter()
                .fold((i128::MAX, i128::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
        };
        let (own, its) = (span(*ring), span([[x, z], [u, z], [u, v], [x, v]]));
        own.0 <= its.1 && its.0 <= own.1
    })
}

/// Whether the ground under a solid's own outline lies more than a stride below its top somewhere about the square
/// `sq`: over it a body does not step (#11437). A post that lies on a slope is stepped over, and then the lower
/// ground beside it is no reason to keep off, whatever its height from 0. The outline `bb` a body keeps off (mm)
/// reaches past the solid's own, so the solid is read that far past the square too: what it takes beside a seam
/// between two squares is the same on both.
fn stands_over(t: &Terrain, solid: &Solid, bb: [i32; 4], sq: Square) -> bool {
    let (xs, zs) = (solid.ring.map(|p| p[0]), solid.ring.map(|p| p[1]));
    let least = |v: [i64; 4]| v.into_iter().fold(i64::MAX, i64::min);
    let most = |v: [i64; 4]| v.into_iter().fold(i64::MIN, i64::max);
    let own = [least(xs), least(zs), most(xs), most(zs)];
    let bb = bb.map(|x| i64::from(x) * 1000);
    let past = (own[0] - bb[0])
        .max(own[1] - bb[1])
        .max(bb[2] - own[2])
        .max(bb[3] - own[3]);
    let [x, z, u, v] = window(sq);
    let mut found = false;
    if let Some(about) = overlap([x - past, z - past, u + past, v + past], own) {
        t.between(about, (i64::MIN, solid.y1 - scene::STRIDE), |b| {
            found = found || under_it(&solid.ring, b);
        });
    }
    found
}

/// What a solid over ground below 0 takes from the square `sq` though its top lies no higher than a step over 0
/// (#11437): the cut measures it from 0, and there it is a thing at the feet of who stands at 0, a rail 1 m over a dry
/// hollow 2 m deep too. The ground under it says what it is: its outline `ring` (grown, with its bounds) is a limit
/// where that ground is dry, neither water (`waters`) nor a top (`tops`), and over each top it stands higher than a
/// stride over. Read from this square alone, for the ground elsewhere under a long one says nothing here.
fn sunk(
    (ring, bb): (&[P], [i32; 4]),
    solid: &Solid,
    tops: Vec<&Top>,
    waters: &[(Vec<P>, [i32; 4])],
    sq: Square,
) -> Here {
    let here = window(sq).map(|x| x.div_euclid(1000) as i32);
    let mut out = Here::new();
    let mut add = |ring: Vec<P>, gap: i64, terrain: bool| {
        let limit = Limit {
            bounds: bounds(&ring),
            ring,
            gap,
            terrain,
            until: solid.y1 - scene::STRIDE,
        };
        out.push((Arc::new(limit), false));
    };
    let tops = tops.into_iter().filter(|top| meets_box(&bb, &top.bounds));
    let wet = waters.iter().filter(|(_, w)| meets_box(&bb, w));
    let mut off: Vec<Vec<P>> = wet.map(|(w, _)| w.clone()).collect();
    for top in tops {
        if solid.y1 - top.y > scene::STRIDE && solid.y0 - top.y < HIGH {
            for ring in over(ring, &top.ring) {
                if meets_box(&bounds(&ring), &here) {
                    add(ring, solid.y0 - top.y, false);
                }
            }
        }
        off.push(top.ring.clone());
    }
    let mine = op(
        &[ring.to_vec()],
        &[square_ring(here)],
        OverlayRule::Intersect,
    );
    // A hole, a top or a pool within the outline, less than a body's width and the solid's across, is left out.
    for shape in shapes_op(&mine, &off, OverlayRule::Difference) {
        add(ccw(shape[0].clone()), solid.y0, true);
    }
    out
}

impl Headroom {
    /// The limits of each square the scene's solids meet; with `only`, of those squares alone (#8366): the same
    /// limits in the same order as without it, for a cut that reads no other square.
    pub(super) fn prepare(
        s: &Scene,
        boxes: &[GrownBox],
        waters: &[(Vec<P>, [i32; 4])],
        only: Option<&BTreeSet<Square>>,
    ) -> Result<Self, String> {
        Self::prepare_to(s, boxes, waters, only, HIGH)
    }

    /// [`Headroom::prepare`], with what hangs `high` (µm) or more over a top left to who asks.
    fn prepare_to(
        s: &Scene,
        boxes: &[GrownBox],
        waters: &[(Vec<P>, [i32; 4])],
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
        let mut faces: Vec<Top> = Vec::new();
        let mut nearby: BTreeMap<Square, Vec<usize>> = BTreeMap::new();
        if s.terrain.is_some() {
            for top in s.tops.iter().chain(&s.covers) {
                let Some(top) = Top::of(top.y, &top.ring)? else {
                    continue;
                };
                // Past the bounds by more than the rounding of an outline over the top ([`over`]), so that every
                // top whose overlay reaches a square is found from that square.
                let [x, z, u, v] = top.bounds;
                for sq in squares([x - 8, z - 8, u + 8, v + 8]) {
                    nearby.entry(sq).or_default().push(faces.len());
                }
                faces.push(top);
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
        for ((ring, under, top, bb, round, contour, _), solid) in boxes.iter().zip(&s.solids) {
            if !*contour {
                // One no top carries, unless every square is cut round its whole outline already.
                let asked = *round && solid.y1 <= LOW && !blocks(*under, *top, *round, 0);
                if let Some(t) = s.terrain.as_ref().filter(|_| asked) {
                    for sq in squares(*bb) {
                        let near = nearby.get(&sq).into_iter().flatten().map(|&k| &faces[k]);
                        let lowest = *floors.entry(sq).or_insert_with(|| t.lowest(window(sq)));
                        if lowest < solid.y1 - scene::STRIDE && stands_over(t, solid, *bb, sq) {
                            let sunk = sunk((ring, *bb), solid, near.collect(), waters, sq);
                            if !sunk.is_empty() {
                                Arc::make_mut(out.0.entry(sq).or_default()).extend(sunk);
                            }
                        }
                    }
                }
                continue;
            }
            let limit = Arc::new(Limit {
                ring: ring.clone(),
                bounds: *bb,
                gap: solid.y0,
                terrain: true,
                until: i64::MAX,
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
                    .or_insert_with(|| over(ring, &top.ring));
                for overlap in overlaps.iter() {
                    let around = bounds(overlap);
                    let limit = Arc::new(Limit {
                        ring: overlap.clone(),
                        bounds: around,
                        gap: solid.y0 - top.y,
                        terrain: false,
                        until: i64::MAX,
                    });
                    for sq in squares(around).filter(|sq| clear.contains(sq)) {
                        Arc::make_mut(out.0.entry(sq).or_default())
                            .push((Arc::clone(&limit), false));
                    }
                }
            }
        }
        Ok(out)
    }

    /// The limits of `sq` over the tops `t` carries ([`Terrain::with_tops`]), from `from` (µm) over one up to
    /// `height`, that meet `bb` (µm): what [`Headroom::prepare`] left out, worked out for a head that reaches so high,
    /// as it would have been there.
    fn roofs(
        &self,
        t: Option<&Terrain>,
        sq: Square,
        bb: [i64; 4],
        (from, height): (i64, i64),
    ) -> Vec<Limit> {
        let mut out = Vec::new();
        if height <= from {
            return out;
        }
        let (Some(limits), Some(t)) = (self.0.get(&sq), t) else {
            return out;
        };
        let about = [
            bb[0] - 12_000,
            bb[1] - 12_000,
            bb[2] + 12_000,
            bb[3] + 12_000,
        ];
        let hangs = |y: i64| {
            let over = |(l, whole): &(Arc<Limit>, bool)| {
                !whole && l.terrain && (from..height).contains(&(l.gap - y))
            };
            limits.iter().any(over)
        };
        let near = t.tops_by(about).filter(|(y, _)| hangs(*y));
        let tops: Vec<Top> = near
            .filter_map(|(y, ring)| Top::of(y, ring).ok().flatten())
            .collect();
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
                            until: i64::MAX,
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
            limit.tight(t, bb, BAND, |b| {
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
                        limit.tight(t, over, height, |_| low = true);
                        low
                    }
                    None => (BAND..height).contains(&limit.gap),
                };
                if low {
                    out.push(limit.ring.iter().map(um).collect());
                }
            }
            for limit in self.roofs(t, sq, here, (HIGH, height)) {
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
                limit.tight(t, bb, height, |r| {
                    // Ignore high ground beside a diagonal crossing.
                    let [x, z, u, v] = r.map(|n| n.div_euclid(1000) as i32);
                    blocked |= crosses(&square_ring([x - 1, z - 1, u + 1, v + 1]), a, b);
                });
                if blocked {
                    return false;
                }
            }
            for limit in self.roofs(t, sq, line, (HIGH, height)) {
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

#[cfg(test)]
mod tests {
    use super::*;

    struct Dice(u64);
    impl Dice {
        /// One of `lo..=hi`.
        fn of(&mut self, lo: i64, hi: i64) -> i64 {
            self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005);
            self.0 = self.0.wrapping_add(1_442_695_040_888_963_407);
            lo + ((self.0 >> 33) as i64) % (hi - lo + 1)
        }

        /// A box turned any way about `at`, its half sides up to `most`; all in one unit.
        fn quad(&mut self, at: [i64; 2], most: i64) -> [Xz; 4] {
            let (u, v) = (self.of(-most, most), self.of(-most, most));
            let (n, d) = (self.of(1, 40), 20);
            let (p, q) = ([u, v], [-v * n / d, u * n / d]);
            [(-1, -1), (1, -1), (1, 1), (-1, 1)]
                .map(|(a, b)| [0, 1].map(|k| at[k] + a * p[k] + b * q[k]))
        }

        /// A plain outline of `n` points about `at`, its spokes up to `most` long.
        fn star(&mut self, at: [i64; 2], n: usize, most: i64) -> Vec<Xz> {
            let mut spokes: Vec<[i64; 2]> = Vec::new();
            for (a, b) in [(1, 1), (-1, 1), (-1, -1), (1, -1)] {
                for _ in 0..n.div_ceil(4) {
                    let along = [self.of(most / 9, most) * a, self.of(most / 9, most) * b];
                    spokes.push(along);
                }
            }
            let turn = |p: &[i64; 2]| (p[1] as f64).atan2(p[0] as f64);
            spokes.sort_by(|p, q| turn(p).total_cmp(&turn(q)));
            spokes
                .into_iter()
                .map(|p| [at[0] + p[0], at[1] + p[1]])
                .collect()
        }
    }

    fn grid(ring: &[Xz]) -> Vec<P> {
        ccw(ring
            .iter()
            .map(|p| P::new(p[0] as i32, p[1] as i32))
            .collect())
    }

    /// #10130: what is told apart from a top without an overlay has an empty one, however near it passes, and most
    /// empty ones are told so.
    #[test]
    fn what_lies_apart_from_a_top_has_no_overlay_with_it() {
        let mut dice = Dice(10_130);
        let (mut told, mut empty) = (0, 0);
        for round in 0..6_000 {
            let points = dice.of(3, 40) as usize;
            let face = dice.star([0, 0], points, 9_000);
            let at = [dice.of(-12_000, 12_000), dice.of(-12_000, 12_000)];
            let mut ring = grow(&grid(&dice.quad(at, 2_500)), dice.of(0, 900));
            if round % 3 == 0 {
                // Beside a corner or an edge of it, to within a few millimetres.
                let k = dice.of(0, face.len() as i64 - 1) as usize;
                let (p, q) = (face[k], face[(k + 1) % face.len()]);
                let near = [0, 1].map(|i| (p[i] + q[i]) / 2 * (round % 2) + p[i] * (1 - round % 2));
                let r = ring[0];
                let by = [0, 1].map(|i| near[i] + dice.of(-30, 30) - [r.x, r.y].map(i64::from)[i]);
                ring = ring
                    .iter()
                    .map(|p| P::new(p.x + by[0] as i32, p.y + by[1] as i32))
                    .collect();
            }
            let face = grid(&face);
            let none = laid(&ring, &face).is_empty();
            let apart = apart(&ring, &face);
            assert!(none || !apart, "{round}: {ring:?} over {face:?}");
            empty += usize::from(none);
            told += usize::from(apart);
        }
        assert!(told * 20 > empty * 19, "{told} of {empty} told");
    }

    /// Every limit of each square, by its text, with what hangs `high` or more over a top worked out.
    fn all(h: &Headroom, t: Option<&Terrain>, high: i64) -> BTreeMap<Square, BTreeSet<String>> {
        let everywhere = [-(1 << 50), -(1 << 50), 1 << 50, 1 << 50];
        h.0.iter()
            .map(|(&sq, limits)| {
                let kept = limits.iter().map(|(l, whole)| format!("{l:?} {whole}"));
                let asked = h.roofs(t, sq, everywhere, (high, i64::MAX));
                let asked = asked.iter().map(|l| format!("{l:?} false"));
                (sq, kept.chain(asked).collect())
            })
            .collect()
    }

    fn same(s: &Scene, radius: i64, what: &str) -> (Headroom, Headroom, Option<Terrain>) {
        let g = super::super::prepare(s, radius, Turn::NONE).expect("the ground is prepared");
        let full = Headroom::prepare_to(s, &g.boxes, &g.waters, None, i64::MAX).expect("in full");
        // As an asker holds it: the terrain with the tops over it.
        let tops: Vec<_> = s.covers.iter().chain(&s.tops).cloned().collect();
        let t = s.terrain.as_ref().map(|t| t.with_tops(&tops));
        let kept = all(&full, t.as_ref(), i64::MAX);
        let asked = all(&g.headroom, t.as_ref(), HIGH);
        assert!(kept.keys().eq(asked.keys()), "{what}: the same squares");
        for (sq, limits) in &kept {
            assert_eq!(limits, &asked[sq], "{what}: square {sq:?}");
        }
        (g.headroom, full, t)
    }

    /// #10130: with what hangs far over a top left to who asks, a square has the limits it had with all of them worked
    /// out, and a head of any height is let by, or not, as with those.
    #[test]
    fn roofs_worked_out_when_asked_are_those_worked_out_with_the_ground() {
        let mut dice = Dice(4);
        let (mut shut, mut high) = (0, 0);
        for round in 0..12 {
            let hill = dice.of(0, 3) * 700_000;
            let mut s = Scene {
                open: true,
                terrain: Some(Terrain::shaped(|x, z| {
                    let far = (x.abs().max(z.abs())).min(20_000_000);
                    hill - hill * (far / 1_000_000) / 20
                })),
                ..Scene::default()
            };
            for k in 0..24 {
                let at = [0; 2].map(|_: i64| dice.of(-24_000_000, 24_000_000));
                let y0 = dice.of(0, 90) * 100_000;
                s.solids.push(scene::Solid {
                    ring: dice.quad(at, 5_000_000),
                    y0,
                    y1: y0 + dice.of(1, 12) * 100_000,
                    loose: false,
                    lying: false,
                });
                let top = scene::Surface {
                    y: dice.of(0, 12) * 50_000,
                    ring: dice.star(at, 3 + k, 9_000_000),
                };
                match k % 2 {
                    0 => s.tops.push(top),
                    _ => s.covers.push(top),
                }
            }
            let (asked, full, t) = same(&s, 250 + 100 * (round % 3), &format!("round {round}"));
            for _ in 0..400 {
                let a = [0; 2].map(|_: i64| dice.of(-26_000_000, 26_000_000));
                let b = a.map(|x| x + dice.of(-3_000_000, 3_000_000));
                let height = dice.of(17, 110) * 100_000;
                let let_by = full.permits(t.as_ref(), height, a, b);
                assert_eq!(let_by, asked.permits(t.as_ref(), height, a, b), "{round}");
                let bb = [a[0], a[1], a[0] + 4_000_000, a[1] + 4_000_000];
                let low = full.low(t.as_ref(), height, bb);
                assert_eq!(low, asked.low(t.as_ref(), height, bb), "{round}");
                shut += usize::from(!let_by);
                high += usize::from(height > HIGH && low.len() > 1);
            }
        }
        assert!(shut > 100 && high > 100, "{shut} shut, {high} under roofs");
    }

    /// #11437: a post that lies on a slope is stepped over 3 m below 0 as 3 m above it, along the slope or down it,
    /// whichever way both are turned: the same pieces are left of the ground. Along the slope it takes nothing.
    #[test]
    fn i11437_a_post_lying_on_a_slope_takes_the_same_below_0_as_above_it() {
        let turned = |deg: i64, [x, z]: [i64; 2]| match deg {
            0 => [x, z],
            _ => [(x - z) * 7_071 / 10_000, (x + z) * 7_071 / 10_000],
        };
        for (percent, deg) in [5, 10, 15].into_iter().flat_map(|p| [(p, 0), (p, 45)]) {
            // The land rises along z, turned.
            let up = turned(deg, [0, 10_000]);
            let rise = |x: i64, z: i64| (x * up[0] + z * up[1]) / 10_000 * percent / 100;
            let left = |foot: i64, post: Option<bool>| {
                let mut s = Scene {
                    open: true,
                    terrain: Some(Terrain::shaped(|x, z| foot + rise(x, z))),
                    ..Scene::default()
                };
                // 89 mm square and 2.4 m long, its middle on the land and on a seam between two squares.
                for loose in [true, false].into_iter().filter(|_| post.is_some()) {
                    let (l, w) = (1_200_000, 44_500);
                    let (a, b) = if post == Some(true) { (l, w) } else { (w, l) };
                    let x = if loose { 0 } else { 6_000_000 };
                    let ring = [[-a, -b], [a, -b], [a, b], [-a, b]].map(|p| {
                        let p = turned(deg, p);
                        [p[0] + x, p[1]]
                    });
                    let y0 = foot + rise(x, 0);
                    s.solids.push(scene::Solid {
                        ring,
                        y0,
                        y1: y0 + 89_000,
                        loose,
                        lying: loose,
                    });
                }
                let open = OpenGround::of_scene(&s, 280).expect("the ground is prepared");
                let squares = [(-1, -1), (0, -1), (-1, 0), (0, 0)];
                squares.map(|(i, j)| {
                    let pieces = open.cut_square(i, j).pieces;
                    pieces.into_iter().map(|p| p.outline).collect::<Vec<_>>()
                })
            };
            let what = format!("a slope of {percent} %, turned {deg} degrees");
            let (low, high) = (-3_000_000, 3_000_000);
            assert_eq!(left(low, Some(true)), left(low, None), "along {what}");
            for along in [true, false] {
                let (below, above) = (left(low, Some(along)), left(high, Some(along)));
                assert_eq!(below, above, "{what}, along it {along}");
            }
        }
    }

    /// The same over whole worlds, in every body size, with what a higher head's question costs. `WORLD_FACTS` names
    /// the exported worlds, comma-separated; without it, those the full checks export (`COVER_FACTS`, v2/tools/ci.sh).
    #[test]
    #[ignore = "needs exported facts files (WORLD_FACTS); release build"]
    #[allow(clippy::disallowed_methods)] // times the questions: the wall-clock rule binds the engine, not this test
    fn a_whole_worlds_roofs_worked_out_when_asked_are_those_worked_out_with_the_ground() {
        let files = std::env::var("WORLD_FACTS").or_else(|_| std::env::var("COVER_FACTS"));
        let files = files.expect("WORLD_FACTS names the facts files");
        for path in files.split(',') {
            let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
            let world = import_eden::load(&text).expect("the world loads");
            let s = Scene::of(&world.tree, world.nodes["ground"]).expect("its scene");
            for size in [Size::Small, Size::Standard, Size::Giant] {
                let what = format!("{path} {size:?}");
                let (asked, _, t) = same(&s, size.radius_mm(), &what);
                let mut most = (0, [0; 2]);
                for (i, j) in asked.0.keys() {
                    let side = SQUARE * 1000;
                    for k in 0..4 {
                        let a = [
                            i64::from(*i) * side + side / 8 * (2 * k + 1),
                            i64::from(*j) * side + side / 3,
                        ];
                        let b = [a[0] + 1_500_000, a[1] + 1_500_000];
                        let t0 = std::time::Instant::now();
                        asked.permits(t.as_ref(), 9_000_000, a, b);
                        most = most.max((t0.elapsed().as_micros(), a));
                    }
                }
                println!(
                    "{what}: the same; the longest question {} us at {:?}",
                    most.0, most.1
                );
            }
        }
    }
}
