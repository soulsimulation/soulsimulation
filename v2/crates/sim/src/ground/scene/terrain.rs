//! The open ground under a scene: its tiles, their heights and what they rise to.

use super::*;

/// The open ground's terrain (N1b, #3197), read from its node's `F_TILE_SIZE` and `F_TILES` (N1's import, byte for
/// byte as exported): square tiles of `side` µm, each with (n + 1)² heights at side / n spacing, sampled bilinearly,
/// and n² cells, each with a class byte (today's media codes, which the engine does not name). Read on demand, so a
/// [`Scene`] that has no use for the heights does not copy them. A point off every tile has no terrain (`None`).
///
/// Cheap to clone (M15, #5514): its tiles are shared, never copied, so the towns of a world and their surfaces hold one
/// terrain.
///
/// **Tops** (#5906): the open ground a body walks may carry the tops of its ground cover ([`Terrain::with_tops`]): a
/// floor within [`STEP`] of the ground (a deck, a path, a dance floor) is walked as the open ground, and a body on it
/// stands on its top, not on the terrain under it. Only the height read ([`Terrain::height_at`]) sees them; the cut
/// reads a terrain with none, so what is ground cover is judged against the terrain alone.
#[derive(Clone, Default)]
pub struct Terrain {
    pub side: i64,
    pub(super) tiles: std::collections::HashMap<(i64, i64), std::sync::Arc<Tile>>,
    pub(super) tops: std::sync::Arc<Tops>,
}

/// The side of a terrain's tiles, µm, and each one's (tx, tz).
pub type Keys = (i64, Vec<(i64, i64)>);

/// The (tx, tz) of a terrain's tile as a row of its ground's tiles holds it.
pub fn tile_key(tile: &Value) -> Option<(i64, i64)> {
    let r = row(tile);
    Some((r.first().and_then(int)?, r.get(1).and_then(int)?))
}

/// The box of the tile (tx, tz) of a terrain of tiles `side` µm a side, `[x0, z0, x1, z1]` µm.
pub fn tile_box(side: i64, (tx, tz): (i64, i64)) -> [i64; 4] {
    let (x0, z0) = (tx.saturating_mul(side), tz.saturating_mul(side));
    [x0, z0, x0.saturating_add(side), z0.saturating_add(side)]
}

/// The box round the tiles `keys`, as [`tile_box`] gives each: `None` for no tile.
pub fn tiles_box(side: i64, keys: &[(i64, i64)]) -> Option<[i64; 4]> {
    keys.iter().map(|k| tile_box(side, *k)).reduce(|b, t| {
        [
            b[0].min(t[0]),
            b[1].min(t[1]),
            b[2].max(t[2]),
            b[3].max(t[3]),
        ]
    })
}

/// The tops of ground cover over the terrain, found through a grid ([`super::super::grid`]).
#[derive(Default, PartialEq, Eq)]
pub(super) struct Tops {
    pub(super) list: Vec<(Vec<Xz>, i64, [i64; 4])>,
    /// Each one's outline as it is drawn, in the list's order: what hangs over it is cut to that ([`Terrain::tops_by`]).
    drawn: Vec<Vec<Xz>>,
    pub(super) grid: super::super::grid::BoxGrid,
}

#[derive(Clone)]
pub(super) struct Tile {
    /// Samples a side, n + 1.
    pub(super) n: usize,
    /// (n + 1)² heights, mm as the world's record holds them (a large ground has millions): a row of x for each z.
    /// Read through [`Tile::height`], in µm as everything here.
    pub(super) heights: Vec<i32>,
    /// n² class bytes, the same order.
    pub(super) classes: Vec<u8>,
}

impl Tile {
    /// The height of sample (i, j), µm.
    pub(super) fn height(&self, i: usize, j: usize) -> i64 {
        i64::from(self.heights[j * (self.n + 1) + i]) * 1000
    }

    /// Whether it is the tile a row holds as the bytes `heights` and `classes`.
    pub(super) fn holds(&self, heights: &[u8], classes: &[u8]) -> bool {
        self.classes == classes
            && heights.len() == self.heights.len() * 4
            && heights
                .chunks_exact(4)
                .zip(&self.heights)
                .all(|(b, h)| b == h.to_le_bytes())
    }
}

/// A terrain read whole ([`Terrain::of`]) and the fields it was read from. They are held weakly: while this stands no
/// other fields can have their address, and they are never written in place, only copied.
type Read = (Weak<BTreeMap<u64, Value>>, Terrain);

/// The terrains kept: a ground's, and the one before it, which a reader of an older copy of the world still asks for.
const READ_KEPT: usize = 2;

static READ: Mutex<VecDeque<Read>> = Mutex::new(VecDeque::new());

impl std::fmt::Debug for Terrain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Terrain({} tiles of {} µm)", self.tiles.len(), self.side)
    }
}

/// The cell of a tile holding a point: the tile, the cell's column and row, and the point's offset into the cell (µm).
pub(super) struct At<'a> {
    pub(super) tile: &'a Tile,
    pub(super) i: usize,
    pub(super) j: usize,
    pub(super) u: i64,
    pub(super) v: i64,
}

// Exact parameters along a chord. Arithmetic that cannot be represented refuses the
// certificate; it never rounds a crossing across a cell or a cover boundary.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct ChordAt(pub(super) i128, pub(super) i128);

impl ChordAt {
    pub(super) fn new(mut n: i128, mut d: i128) -> Result<Self, ()> {
        if d == 0 {
            return Err(());
        }
        if d < 0 {
            n = n.checked_neg().ok_or(())?;
            d = d.checked_neg().ok_or(())?;
        }
        let (mut a, mut b) = (n.checked_abs().ok_or(())?, d);
        while b != 0 {
            (a, b) = (b, a % b);
        }
        Ok(Self(n / a, d / a))
    }
    pub(super) fn cmp(self, b: Self) -> Result<std::cmp::Ordering, ()> {
        Ok(self
            .0
            .checked_mul(b.1)
            .ok_or(())?
            .cmp(&b.0.checked_mul(self.1).ok_or(())?))
    }
    /// A point strictly between two crossings, its fraction about as short as theirs: the exact middle's is as long as
    /// both together, too long to reckon a cover's side with. What covers the stretch between two crossings is the same
    /// all along it, so any point of it stands for it; one on a crossing would not.
    fn strictly_between(self, b: Self) -> Result<Self, ()> {
        use std::cmp::Ordering::Less;
        let sum = |a: i128, b: i128| a.checked_add(b).ok_or(());
        let at = Self::new(sum(self.0, b.0)?, sum(self.1, b.1)?)?;
        match (self.cmp(at)?, at.cmp(b)?) {
            (Less, Less) => Ok(at),
            _ => Err(()),
        }
    }
}

pub(super) fn chord_sort<T>(values: &mut [T], key: impl Fn(&T) -> ChordAt) -> Result<(), ()> {
    let mut numerator = 0i128;
    let mut denominator = 1i128;
    for value in values.iter() {
        let at = key(value);
        numerator = numerator.max(at.0.checked_abs().ok_or(())?);
        denominator = denominator.max(at.1);
    }
    // Prove every comparison representable before sorting: an overflow must not
    // turn the comparator into a partial ordering or panic inside the sort.
    numerator.checked_mul(denominator).ok_or(())?;
    values.sort_by(|a, b| {
        let (a, b) = (key(a), key(b));
        (a.0 * b.1).cmp(&(b.0 * a.1))
    });
    Ok(())
}

pub(super) fn chord_side(a: [i128; 2], b: [i128; 2], p: [i128; 2]) -> Result<i128, ()> {
    b[0].checked_sub(a[0])
        .and_then(|x| p[1].checked_sub(a[1]).and_then(|z| x.checked_mul(z)))
        .and_then(|lhs| {
            b[1].checked_sub(a[1])
                .and_then(|z| p[0].checked_sub(a[0]).and_then(|x| z.checked_mul(x)))
                .and_then(|rhs| lhs.checked_sub(rhs))
        })
        .ok_or(())
}

// Clip a parameter interval to an affine half-plane, including its boundary.
pub(super) fn chord_clip(range: &mut [ChordAt; 2], a: i128, b: i128) -> Result<bool, ()> {
    use std::cmp::Ordering::{Greater, Less};
    if a < 0 && b < 0 {
        return Ok(false);
    }
    if a >= 0 && b >= 0 {
        return Ok(true);
    }
    let at = ChordAt::new(a, a.checked_sub(b).ok_or(())?)?;
    if a < 0 {
        if at.cmp(range[0])? == Greater {
            range[0] = at;
        }
    } else if at.cmp(range[1])? == Less {
        range[1] = at;
    }
    Ok(range[0].cmp(range[1])? != Greater)
}

pub(super) fn chord_point(from: [i128; 2], to: [i128; 2], at: ChordAt) -> Result<[i128; 2], ()> {
    let coordinate = |k: usize| {
        from[k]
            .checked_mul(at.1)
            .and_then(|a| {
                to[k]
                    .checked_sub(from[k])
                    .and_then(|d| d.checked_mul(at.0))
                    .and_then(|b| a.checked_add(b))
            })
            .ok_or(())
    };
    Ok([coordinate(0)?, coordinate(1)?])
}

// The same bounds test as top_over(), evaluated at an exact rational point: a ring holds
// no point outside its bounds, so only a cover the point can be in is tested by its ring.
pub(super) fn chord_within(bounds: &[i64; 4], p: [i128; 2], denominator: i128) -> Result<bool, ()> {
    let scale = |v: i64| i128::from(v).checked_mul(denominator).ok_or(());
    Ok(scale(bounds[0])? <= p[0]
        && p[0] <= scale(bounds[2])?
        && scale(bounds[1])? <= p[1]
        && p[1] <= scale(bounds[3])?)
}

// The same rule as holds(), every edge in, evaluated at the exact rational point `p` of the chord, `at` along it.
// Its side of an edge comes from those of the chord's two ends, whose numbers are whole and short.
fn chord_inside(
    ring: &[Xz],
    [from, to]: [[i128; 2]; 2],
    p: [i128; 2],
    at: ChordAt,
) -> Result<bool, ()> {
    use std::cmp::Ordering::Greater;
    let past = |v: Xz, k: usize| {
        let v = i128::from(v[k]).checked_mul(at.1).ok_or(())?;
        Ok::<_, ()>(v.cmp(&p[k]))
    };
    let mut inside = false;
    for k in 0..ring.len() {
        let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
        let (from_z, to_z) = (past(a, 1)?, past(b, 1)?);
        if from_z == to_z && from_z.is_ne() {
            continue;
        }
        let side = |end| chord_side(a.map(i128::from), b.map(i128::from), end);
        let (first, last) = (side(from)?, side(to)?);
        let side = (at.1.checked_sub(at.0))
            .and_then(|left| first.checked_mul(left))
            .and_then(|first| last.checked_mul(at.0)?.checked_add(first))
            .ok_or(())?;
        let (from_x, to_x) = (past(a, 0)?, past(b, 0)?);
        if side == 0 && (from_x != to_x || from_x.is_eq()) {
            return Ok(true);
        }
        let up = to_z == Greater;
        if (from_z == Greater) != up && ((up && side > 0) || (!up && side < 0)) {
            inside = !inside;
        }
    }
    Ok(inside)
}

/// Exact union coverage of the triangles visited by the mover. Seam traversal rounds
/// its working point to micrometres; this check prevents that rounding bridging a gap.
pub(crate) fn chord_covered(from: [i128; 2], to: [i128; 2], triangles: &[[[i128; 2]; 3]]) -> bool {
    let check = || -> Result<bool, ()> {
        use std::cmp::Ordering::{Greater, Less};
        let mut spans = Vec::new();
        for tri in triangles {
            let mut span = [ChordAt(0, 1), ChordAt(1, 1)];
            let mut meets = true;
            for k in 0..3 {
                meets &= chord_clip(
                    &mut span,
                    chord_side(tri[k], tri[(k + 1) % 3], from)?,
                    chord_side(tri[k], tri[(k + 1) % 3], to)?,
                )?;
            }
            if meets {
                spans.push(span);
            }
        }
        chord_sort(&mut spans, |span| span[0])?;
        let mut end = ChordAt(0, 1);
        for span in spans {
            if span[0].cmp(end)? == Greater {
                return Ok(false);
            }
            if span[1].cmp(end)? == Greater {
                end = span[1];
            }
        }
        Ok(end.cmp(ChordAt(1, 1))? != Less)
    };
    check().unwrap_or(false)
}

impl Terrain {
    /// Certify the portion of a level chord inside one terrain-backed triangle.
    /// Every intersected cell must have four equal corner heights, even beneath a cover
    /// top: nonflat base cells remain conservatively uncertified. Cover edges partition
    /// each such interval into regions of constant membership: checking each region and
    /// its boundaries is an exhaustive geometric proof, not spatial sampling.
    pub(crate) fn check_level_chord(
        &self,
        from: [i128; 2],
        to: [i128; 2],
        tri: &[[i128; 2]; 3],
        y: i64,
    ) -> bool {
        self.level_chord(from, to, tri, y).unwrap_or(false)
    }

    /// Where a tile between two tiles along x and two along z may be, row by row: each place there, or, where the ground
    /// has fewer tiles than that, its own tiles there.
    pub(super) fn tiles_within(
        &self,
        (x0, x1): (i64, i64),
        (z0, z1): (i64, i64),
    ) -> Vec<(i64, i64)> {
        let long = |a: i64, b: i64| (i128::from(b) - i128::from(a) + 1).max(0);
        let few = long(x0, x1)
            .checked_mul(long(z0, z1))
            .is_some_and(|n| n <= self.tiles.len() as i128);
        if few {
            return (z0..=z1)
                .flat_map(|z| (x0..=x1).map(move |x| (x, z)))
                .collect();
        }
        let within = |t: &&(i64, i64)| (x0..=x1).contains(&t.0) && (z0..=z1).contains(&t.1);
        let mut own: Vec<_> = self.tiles.keys().filter(within).copied().collect();
        own.sort_unstable_by_key(|&(x, z)| (z, x));
        own
    }

    /// As [`Terrain::check_level_chord`]; an error where its exact arithmetic does not fit.
    pub(super) fn level_chord(
        &self,
        from: [i128; 2],
        to: [i128; 2],
        tri: &[[i128; 2]; 3],
        y: i64,
    ) -> Result<bool, ()> {
        use std::cmp::Ordering::{Greater, Less};
        let mut span = [ChordAt(0, 1), ChordAt(1, 1)];
        for k in 0..3 {
            if !chord_clip(
                &mut span,
                chord_side(tri[k], tri[(k + 1) % 3], from)?,
                chord_side(tri[k], tri[(k + 1) % 3], to)?,
            )? {
                return Ok(false);
            }
        }
        // Only what this part of the chord can meet is asked: the tiles its box meets, in each of their rows the cells
        // between where it enters the row and where it leaves, and the tops near it. Whole µm outwards, so a cell or a
        // tile it only touches is among them.
        let reach = |span: &[ChordAt; 2], k: usize| -> Result<[i128; 2], ()> {
            let mut out = [i128::MAX, i128::MIN];
            for at in span {
                let p = chord_point(from, to, *at)?[k];
                out[0] = out[0].min(p.div_euclid(at.1));
                out[1] = out[1].max(p.div_euclid(at.1) + i128::from(p.rem_euclid(at.1) != 0));
            }
            Ok(out)
        };
        let side = Some(i128::from(self.side)).filter(|s| *s > 0).ok_or(())?;
        let (across, along) = (reach(&span, 0)?, reach(&span, 1)?);
        let met = |[lo, hi]: [i128; 2], side: i128| -> Result<(i64, i64), ()> {
            // The one before an exact boundary too: what the chord touches is certified as well.
            let first = (lo - 1).div_euclid(side);
            let last = hi.div_euclid(side);
            Ok((
                first.try_into().map_err(|_| ())?,
                last.try_into().map_err(|_| ())?,
            ))
        };
        let places = self.tiles_within(met(across, side)?, met(along, side)?);
        // However high over the terrain a top is, a body stands on it, as [`Terrain::top_over`] reads it.
        let meets = |k: usize, [lo, hi]: [i128; 2], b: &[i64; 4]| {
            i128::from(b[k]) <= hi && i128::from(b[k + 2]) >= lo
        };
        let near: Vec<_> = (self.tops.list.iter())
            .filter(|(_, _, b)| meets(0, across, b) && meets(1, along, b))
            .collect();
        let mut covered = Vec::new();
        for (tx, tz) in places {
            let Some(tile) = self.tiles.get(&(tx, tz)) else {
                continue;
            };
            let size = self
                .side
                .checked_div(tile.n as i64)
                .filter(|s| *s > 0)
                .ok_or(())?;
            let origin = [
                i128::from(tx).checked_mul(side).ok_or(())?,
                i128::from(tz).checked_mul(side).ok_or(())?,
            ];
            // The tile's cells between two places along an axis; the last one reaches the tile's edge.
            let cells = |k: usize, [lo, hi]: [i128; 2]| -> std::ops::RangeInclusive<usize> {
                let most = tile.n as i128 - 1;
                let of = |v: i128| (v - origin[k]).div_euclid(i128::from(size)).clamp(0, most);
                of(lo - 1) as usize..=of(hi) as usize
            };
            // Like at(), retain integer spacing and let the last cell reach the tile edge. Equal corners certify its
            // extrapolated strip too.
            let edges = |k: usize, i: usize| -> [i128; 2] {
                let lo = origin[k] + i as i128 * i128::from(size);
                let hi = match i + 1 == tile.n {
                    true => origin[k] + side,
                    false => lo + i128::from(size),
                };
                [lo, hi]
            };
            // The part of `span` between two lines across axis `k`, or none.
            let between = |mut span: [ChordAt; 2], k: usize, [lo, hi]: [i128; 2]| {
                let past = |a: i128, b: i128| a.checked_sub(b).ok_or(());
                let met = chord_clip(&mut span, past(from[k], lo)?, past(to[k], lo)?)?
                    && chord_clip(&mut span, past(hi, from[k])?, past(hi, to[k])?)?;
                Ok::<_, ()>(met.then_some(span))
            };
            for j in cells(1, along) {
                let Some(row) = between(span, 1, edges(1, j))? else {
                    continue;
                };
                for i in cells(0, reach(&row, 0)?) {
                    let Some(cell) = between(row, 0, edges(0, i))? else {
                        continue;
                    };
                    let base = tile.height(i, j);
                    if [
                        tile.height(i + 1, j),
                        tile.height(i, j + 1),
                        tile.height(i + 1, j + 1),
                    ]
                    .iter()
                    .any(|h| *h != base)
                    {
                        return Ok(false);
                    }
                    let mut cuts = vec![cell[0], cell[1]];
                    for (ring, _, _) in near.iter().filter(|(_, top, _)| *top > base) {
                        for k in 0..ring.len() {
                            let a = ring[k].map(i128::from);
                            let b = ring[(k + 1) % ring.len()].map(i128::from);
                            let f = chord_side(a, b, from)?;
                            let t = chord_side(a, b, to)?;
                            // Along the chord's line, or with the whole chord on one side of it: no crossing.
                            if f == t || f.signum() * t.signum() > 0 {
                                continue;
                            }
                            // The chord meets the edge's line beyond the edge: what covers it stays the same there. An
                            // edge's own ends are part of it.
                            let (p, q) = (chord_side(from, to, a)?, chord_side(from, to, b)?);
                            if p.signum() * q.signum() > 0 {
                                continue;
                            }
                            let at = ChordAt::new(f, f.checked_sub(t).ok_or(())?)?;
                            if at.cmp(cell[0])? != Less && at.cmp(cell[1])? != Greater {
                                cuts.push(at);
                            }
                        }
                    }
                    chord_sort(&mut cuts, |at| *at)?;
                    cuts.dedup();
                    let height = |at: ChordAt| -> Result<i64, ()> {
                        let point = chord_point(from, to, at)?;
                        let mut height = base;
                        for (ring, top, bounds) in &near {
                            if *top > height
                                && chord_within(bounds, point, at.1)?
                                && chord_inside(ring, [from, to], point, at)?
                            {
                                height = *top;
                            }
                        }
                        Ok(height)
                    };
                    for &at in &cuts {
                        if height(at)? != y {
                            return Ok(false);
                        }
                    }
                    for pair in cuts.windows(2) {
                        if height(pair[0].strictly_between(pair[1])?)? != y {
                            return Ok(false);
                        }
                    }
                    covered.push(cell);
                }
            }
        }
        chord_sort(&mut covered, |span| span[0])?;
        let mut end = span[0];
        if covered.is_empty() {
            return Ok(false);
        }
        for interval in covered {
            if interval[0].cmp(end)? == Greater {
                return Ok(false);
            }
            if interval[1].cmp(end)? == Greater {
                end = interval[1];
            }
        }
        Ok(end.cmp(span[1])? != Less)
    }

    /// The terrain of node `id` (the open ground), or `None` when it holds none.
    ///
    /// Several parts of a world read its ground, each for itself and each again after a change, some on the clock, and at
    /// 4 km a side it is 4,489 tiles (#10197). What was read last is kept, by the fields it was read from: the same fields
    /// give the same terrain, and another ground's tiles that are as they were are shared.
    pub fn of(tree: &Tree, id: Id) -> Result<Option<Terrain>, String> {
        let fields = tree
            .node(tree.handle(id).ok_or("no such node")?)
            .ok_or("no such node")?
            .shared_fields();
        let last = {
            let kept = READ.lock().unwrap_or_else(|e| e.into_inner());
            let same = |(of, _): &&Read| std::ptr::eq(of.as_ptr(), Arc::as_ptr(fields));
            if let Some((_, t)) = kept.iter().find(same) {
                return Ok(Some(t.clone()));
            }
            kept.back().map(|(_, t)| t.clone())
        };
        let read = Terrain::read(fields, None, last.as_ref())?;
        if let Some(t) = &read {
            let mut kept = READ.lock().unwrap_or_else(|e| e.into_inner());
            if kept.len() == READ_KEPT {
                kept.pop_front();
            }
            kept.push_back((Arc::downgrade(fields), t.clone()));
        }
        Ok(read)
    }

    /// As [`Terrain::of`], only the tiles that meet the box `[x0, z0, x1, z1]` (µm): the ground under one thing.
    pub fn within(tree: &Tree, id: Id, bb: [i64; 4]) -> Result<Option<Terrain>, String> {
        let n = tree
            .node(tree.handle(id).ok_or("no such node")?)
            .ok_or("no such node")?;
        Terrain::read(n.fields(), Some(bb), None)
    }

    /// As [`Terrain::of`], only the tiles that [`Terrain::height_at`] reads at the points `at` (x and z, µm).
    pub fn under(tree: &Tree, id: Id, at: &[[i64; 2]]) -> Result<Option<Terrain>, String> {
        let Some((side, _)) = Terrain::keys(tree, id)?.filter(|_| !at.is_empty()) else {
            return Ok(None);
        };
        // On a tile's near edge that may be the tile before it ([`Terrain::at`]).
        let near = |p: i64| {
            let k = p.div_euclid(side);
            k - i64::from(p.rem_euclid(side) == 0)..=k
        };
        let of = |[x, z]: &[i64; 2]| {
            let z = near(*z);
            near(*x).flat_map(move |tx| z.clone().map(move |tz| (tx, tz)))
        };
        let tiles: std::collections::BTreeSet<(i64, i64)> = at.iter().flat_map(of).collect();
        let n = tree.handle(id).and_then(|h| tree.node(h));
        let n = n.ok_or("no such node")?;
        let rows = n.fields().get(&F_TILES).map(row).unwrap_or(&[]).iter();
        let rows = rows.filter(|r| tile_key(r).is_some_and(|k| tiles.contains(&k)));
        let size = n.fields().get(&F_TILE_SIZE).cloned();
        let fields = BTreeMap::from([
            (F_TILE_SIZE, size.ok_or("tiles of no size")?),
            (F_TILES, Value::Array(rows.cloned().collect())),
        ]);
        Terrain::read(&fields, None, None)
    }

    /// The box of each of its tiles, `[x0, z0, x1, z1]` mm, its far edges not on it (as [`Scene::of`] widens the squares
    /// cut by all of them); none of a tile past the grid the ground is cut in.
    pub(in crate::ground) fn tile_boxes(&self) -> impl Iterator<Item = [i32; 4]> + '_ {
        let side = self.side / 1000;
        self.tiles.keys().filter_map(move |&(tx, tz)| {
            let (x, z) = (tx.checked_mul(side)?, tz.checked_mul(side)?);
            let far = |v: i64| v.checked_add(side - 1);
            let mm = |v: i64| i32::try_from(v).ok();
            Some([mm(x)?, mm(z)?, mm(far(x)?)?, mm(far(z)?)?])
        })
    }

    /// The box its tiles cover, `[x0, z0, x1, z1]` µm, read from the tiles' keys alone (#3958): `None` when node `id`
    /// holds no terrain.
    pub fn extent(tree: &Tree, id: Id) -> Result<Option<[i64; 4]>, String> {
        Ok(Terrain::keys(tree, id)?.and_then(|(side, keys)| tiles_box(side, &keys)))
    }

    /// The side of its tiles, µm, and each one's (tx, tz), read from the tiles' keys alone: `None` when node `id` holds
    /// no terrain.
    pub fn keys(tree: &Tree, id: Id) -> Result<Option<Keys>, String> {
        let n = tree
            .node(tree.handle(id).ok_or("no such node")?)
            .ok_or("no such node")?;
        let (Some(side), Some(rows)) = (
            n.fields().get(&F_TILE_SIZE).and_then(int),
            n.fields().get(&F_TILES),
        ) else {
            return Ok(None);
        };
        let side = side
            .checked_mul(1000)
            .filter(|s| *s > 0)
            .ok_or("a terrain tile of no size")?;
        let wrong = || "a terrain tile is [tx, tz, heights, classes]".to_owned();
        let key = |r| tile_key(r).ok_or_else(wrong);
        let keys = row(rows).iter().map(key).collect::<Result<_, _>>()?;
        Ok(Some((side, keys)))
    }

    /// The terrain in a ground's `fields`, its tiles that meet `bb` (all without one), each shared with `last` where it is
    /// the same there.
    pub(super) fn read(
        fields: &BTreeMap<u64, Value>,
        bb: Option<[i64; 4]>,
        last: Option<&Terrain>,
    ) -> Result<Option<Terrain>, String> {
        let (Some(side), Some(rows)) =
            (fields.get(&F_TILE_SIZE).and_then(int), fields.get(&F_TILES))
        else {
            return Ok(None);
        };
        let side = side * 1000;
        if side <= 0 {
            return Err("a terrain tile of no size".into());
        }
        let mut tiles = std::collections::HashMap::new();
        for r in row(rows) {
            let [tx, tz, Value::Bytes(h), Value::Bytes(c)] = row(r) else {
                return Err("a terrain tile is [tx, tz, heights, classes]".into());
            };
            let k = (int(tx).ok_or("a tile's tx")?, int(tz).ok_or("a tile's tz")?);
            let out = |b: [i64; 4]| {
                (k.0 + 1) * side < b[0]
                    || k.0 * side > b[2]
                    || (k.1 + 1) * side < b[1]
                    || k.1 * side > b[3]
            };
            if bb.is_some_and(out) {
                continue;
            }
            let n = c.len().isqrt();
            if n == 0 || n * n != c.len() || h.len() != (n + 1) * (n + 1) * 4 {
                return Err("a terrain tile's heights and classes do not agree".into());
            }
            if let Some(t) = last.and_then(|t| t.tiles.get(&k)).filter(|t| t.holds(h, c)) {
                tiles.insert(k, Arc::clone(t));
                continue;
            }
            let heights = h
                .chunks_exact(4)
                .map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .collect();
            let tile = Tile {
                n,
                heights,
                classes: c.clone(),
            };
            tiles.insert(k, std::sync::Arc::new(tile));
        }
        Ok(Some(Terrain {
            side,
            tiles,
            tops: Default::default(),
        }))
    }

    /// The same terrain with the tiles `rows` in place of its own there, and without those of `gone`; its tops none.
    pub fn with_rows(&self, rows: &[Value], gone: &[Value]) -> Result<Terrain, String> {
        let side = u64::try_from(self.side / 1000).map_err(|e| e.to_string())?;
        let fields = BTreeMap::from([
            (F_TILE_SIZE, Value::Uint(side)),
            (F_TILES, Value::Array(rows.to_vec())),
        ]);
        let written = Terrain::read(&fields, None, Some(self))?.ok_or("tiles of no size")?;
        let mut tiles = self.tiles.clone();
        for tile in gone.iter().filter_map(tile_key) {
            tiles.remove(&tile);
        }
        tiles.extend(written.tiles);
        Ok(Terrain {
            side: self.side,
            tiles,
            tops: Default::default(),
        })
    }

    /// The same terrain with the tops of the ground cover `covers` (the open ground's frame, µm) over it: inside one,
    /// [`Terrain::height_at`] reads the highest top there when it lies above the terrain. Each reaches [`RIM`] past its
    /// outline. Its tiles stay shared.
    pub fn with_tops(&self, covers: &[Surface]) -> Terrain {
        let covers = covers.iter().filter(|s| s.ring.len() >= 3);
        self.topped(covers.map(|s| (widened(&s.ring, RIM), s)))
    }

    /// The same terrain with these covers as its tops, each stood on within the ring beside it.
    pub(super) fn topped<'a>(
        &self,
        covers: impl Iterator<Item = (Vec<Xz>, &'a Surface)>,
    ) -> Terrain {
        let mut tops = Tops::default();
        // In one order whatever order the covers came in, so the same covers make the same tops.
        let mut covers: Vec<_> = covers
            .map(|(ring, s)| {
                let bb = xz_bounds(&ring);
                ((ring, s.y, bb), &s.ring)
            })
            .collect();
        covers.sort_by(|(a, r), (b, q)| (a.2, a.1, &a.0, r).cmp(&(b.2, b.1, &b.0, q)));
        for (k, (top, drawn)) in (0u32..).zip(covers) {
            tops.grid.enter(k, top.2);
            tops.list.push(top);
            tops.drawn.push(drawn.clone());
        }
        Terrain {
            side: self.side,
            tiles: self.tiles.clone(),
            tops: std::sync::Arc::new(tops),
        }
    }

    /// The terrain `after` with this one's tiles where they are the same (shared, never copied), its tops none, and the
    /// boxes (`[x0, z0, x1, z1]` µm, one a tile) round the samples and cells that differ, each grown by one cell: the
    /// ground a terrain edit changes (#8366); of a tile that came or went, the whole tile (#11626). `None` when the two
    /// cannot be compared tile by tile: another tile size, or a tile of other samples a side.
    pub fn changed(&self, after: &Terrain) -> Option<(Terrain, Vec<[i64; 4]>)> {
        if self.side != after.side {
            return None;
        }
        let (mut tiles, mut boxes) = (std::collections::HashMap::new(), Vec::new());
        let keys: std::collections::BTreeSet<&(i64, i64)> =
            self.tiles.keys().chain(after.tiles.keys()).collect();
        for k in keys {
            let (old, new) = match (self.tiles.get(k), after.tiles.get(k)) {
                (Some(old), Some(new)) => (old, new),
                (old, new) => {
                    let n = old.or(new).map_or(1, |t| t.n.max(1)) as i64;
                    let ([x0, z0, x1, z1], step) = (tile_box(self.side, *k), self.side / n);
                    boxes.push([x0 - step, z0 - step, x1 + step, z1 + step]);
                    tiles.extend(new.map(|t| (*k, std::sync::Arc::clone(t))));
                    continue;
                }
            };
            if old.n != new.n {
                return None;
            }
            if Arc::ptr_eq(old, new) || (old.heights == new.heights && old.classes == new.classes) {
                tiles.insert(*k, std::sync::Arc::clone(old));
                continue;
            }
            // The samples (n + 1 a side) and cells (n a side) that differ, as the least and most column and row.
            let (n, w) = (new.n, new.n + 1);
            let mut b = [usize::MAX, usize::MAX, 0, 0];
            let mut mark =
                |i: usize, j: usize| b = [b[0].min(i), b[1].min(j), b[2].max(i), b[3].max(j)];
            for j in 0..w {
                for i in 0..w {
                    if old.heights[j * w + i] != new.heights[j * w + i] {
                        mark(i, j);
                    }
                }
            }
            for j in 0..n {
                for i in 0..n {
                    if old.classes.get(j * n + i) != new.classes.get(j * n + i) {
                        mark(i, j);
                        mark(i + 1, j + 1);
                    }
                }
            }
            let step = self.side / n.max(1) as i64;
            let (ox, oz) = (k.0 * self.side, k.1 * self.side);
            boxes.push([
                ox + (b[0] as i64 - 1) * step,
                oz + (b[1] as i64 - 1) * step,
                ox + (b[2] as i64 + 1) * step,
                oz + (b[3] as i64 + 1) * step,
            ]);
            tiles.insert(*k, std::sync::Arc::clone(new));
        }
        Some((
            Terrain {
                side: self.side,
                tiles,
                tops: Default::default(),
            },
            boxes,
        ))
    }

    /// Whether the two have tiles at the same places.
    pub(in crate::ground) fn tiled_as(&self, other: &Terrain) -> bool {
        self.tiles.len() == other.tiles.len()
            && self.tiles.keys().all(|k| other.tiles.contains_key(k))
    }

    /// The box its tiles cover, µm, its far edges not on it, as [`Scene::of`] widens the squares cut by them.
    pub(in crate::ground) fn reach(&self) -> Option<[i64; 4]> {
        let keys: Vec<(i64, i64)> = self.tiles.keys().copied().collect();
        tiles_box(self.side, &keys).map(|b| [b[0], b[1], b[2] - 1_000, b[3] - 1_000])
    }

    /// The tops it carries whose bounds may come into the box `b` (µm), in their one order: each one's height and its
    /// outline as it is drawn.
    pub(in crate::ground) fn tops_by(&self, b: [i64; 4]) -> impl Iterator<Item = (i64, &[Xz])> {
        let near = self.tops.grid.near(b).into_iter();
        near.map(|k| (self.tops.list[k].1, &self.tops.drawn[k][..]))
    }

    /// Whether `other` carries the same tops (its tiles aside).
    pub fn same_tops(&self, other: &Terrain) -> bool {
        self.tops == other.tops
    }

    /// Where `other`'s tops differ from these (#6815): the box of each top that one carries and the other does not.
    /// A point outside every box has the same tops over it in both, so a body stands at the same height there.
    pub fn tops_moved(&self, other: &Terrain) -> Vec<[i64; 4]> {
        // Both lists are in [`Terrain::with_tops`]' one order: walked side by side.
        let (a, b) = (&self.tops.list, &other.tops.list);
        let (mut i, mut j, mut out) = (0, 0, Vec::new());
        loop {
            match (a.get(i), b.get(j)) {
                (Some(x), Some(y)) if x == y => (i, j) = (i + 1, j + 1),
                (Some(x), y) if y.is_none_or(|y| (x.2, x.1, &x.0) < (y.2, y.1, &y.0)) => {
                    out.push(x.2);
                    i += 1;
                }
                (_, Some(y)) => {
                    out.push(y.2);
                    j += 1;
                }
                _ => break,
            }
        }
        out
    }

    /// The highest top holding (x, z), µm, if any, however high over the terrain there (#5916, #5984): what a body
    /// stands on there ([`Terrain::height_at`]) and its feet are checked against ([`crate::walk::town::Town::sunk`]).
    /// On a slope a flat cover's low end stands higher over the terrain than its middle; a body there stands on its
    /// top, and the ground is cut along its edge where that is more than a step over what lies beyond ([`high_edges`]).
    /// Every edge of a top is on it ([`holds`]), as it is on the triangles a body walks: one on the last µm of a deck
    /// stands on the deck and not on the sea floor under it.
    pub fn top_over(&self, x: i64, z: i64) -> Option<i64> {
        let tops = &self.tops;
        tops.grid
            .over(x, z)
            .filter_map(|k| tops.list.get(k as usize))
            .filter(|(r, _, b)| {
                b[0] <= x && x <= b[2] && b[1] <= z && z <= b[3] && holds(r, [x, z])
            })
            .map(|(_, y, _)| *y)
            .max()
    }

    /// The cell holding (x, z), µm. A point on a tile's far edge, with no tile beyond, is on the tile's last cell.
    pub(super) fn at(&self, x: i64, z: i64) -> Option<At<'_>> {
        let key = |p: i64| p.div_euclid(self.side);
        let (mut tx, mut tz) = (key(x), key(z));
        if !self.tiles.contains_key(&(tx, tz)) && x.rem_euclid(self.side) == 0 {
            tx -= 1;
        }
        if !self.tiles.contains_key(&(tx, tz)) && z.rem_euclid(self.side) == 0 {
            tz -= 1;
        }
        let tile: &Tile = self.tiles.get(&(tx, tz))?;
        let cell = self.side / tile.n as i64;
        let (fx, fz) = (x - tx * self.side, z - tz * self.side);
        let last = tile.n as i64 - 1;
        let (i, j) = ((fx / cell).min(last), (fz / cell).min(last));
        Some(At {
            tile,
            i: i as usize,
            j: j as usize,
            u: fx - i * cell,
            v: fz - j * cell,
        })
    }

    /// Whether the terrain (its tops aside) is lower than `y` µm at a corner of the ring `ring` or at one of its own
    /// samples inside it. A dip narrower than its samples, at the edge alone, is not seen.
    pub(super) fn lower(&self, ring: &[Xz], y: i64) -> bool {
        let low = |p: &Xz| self.terrain_at(p[0], p[1]).is_some_and(|h| h < y);
        let [x0, z0, x1, z1] = xz_bounds(ring);
        ring.iter().any(low)
            || self.tiles.iter().any(|((tx, tz), tile)| {
                let (x, z, step) = (tx * self.side, tz * self.side, self.side / tile.n as i64);
                // The samples of a row or a column that lie within the ring's bounds.
                let within = |from: i64, a: i64, b: i64| {
                    let first = (a - from + step - 1).div_euclid(step).max(0);
                    first..=(b - from).div_euclid(step).min(tile.n as i64)
                };
                within(z, z0, z1).any(|j| {
                    within(x, x0, x1).any(|i| {
                        tile.height(i as usize, j as usize) < y
                            && inside(ring, [x + i * step, z + j * step])
                    })
                })
            })
    }

    /// The heights at a cell's four corners, µm: (i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1).
    pub(super) fn corners(a: &At) -> [i64; 4] {
        let h = |i: usize, j: usize| a.tile.height(i, j);
        [
            h(a.i, a.j),
            h(a.i + 1, a.j),
            h(a.i, a.j + 1),
            h(a.i + 1, a.j + 1),
        ]
    }

    /// The ground's height at (x, z), µm: bilinear between the four samples of the cell holding it, as today's
    /// `Terrain.sample` reads a tile, rounded to the nearest micrometre; inside ground cover whose top lies above
    /// that, the top ([`Terrain::with_tops`], [`Terrain::top_over`]).
    pub fn height_at(&self, x: i64, z: i64) -> Option<i64> {
        let h = self.terrain_at(x, z)?;
        if self.tops.list.is_empty() {
            return Some(h);
        }
        Some(self.top_over(x, z).map_or(h, |t| t.max(h)))
    }

    /// The terrain's own height at (x, z), µm, its tops aside.
    fn terrain_at(&self, x: i64, z: i64) -> Option<i64> {
        let a = self.at(x, z)?;
        let s = i128::from(self.side / a.tile.n as i64);
        let [h00, h10, h01, h11] = Self::corners(&a).map(i128::from);
        let (u, v) = (i128::from(a.u), i128::from(a.v));
        let sum = h00 * (s - u) * (s - v) + h10 * u * (s - v) + h01 * (s - u) * v + h11 * u * v;
        let d = s * s;
        i64::try_from((sum + d / 2).div_euclid(d)).ok()
    }

    /// Where a rectangle (µm) first crosses a tile or sample boundary: the part before it and the rest. `None`
    /// when it lies in one cell, where the terrain is one bilinear patch, bounded by its four corners. Both sides
    /// of a seam retain their own interpolant.
    fn split(&self, b: [i64; 4]) -> Option<([i64; 4], [i64; 4])> {
        let [x, z, ..] = b;
        let tile = self.at(x, z);
        let outer = !self
            .tiles
            .contains_key(&(x.div_euclid(self.side), z.div_euclid(self.side)));
        let edge = |p: i64| {
            let offset = p.rem_euclid(self.side);
            let end = p - offset + self.side;
            // At an outer seam Terrain::at may use the preceding
            // tile right on the edge. Keep that row or column alone.
            if outer && offset == 0 {
                return p + 1;
            }
            let Some(tile) = tile.as_ref().map(|a| a.tile) else {
                return end;
            };
            let s = self.side / tile.n as i64;
            let next = offset / s + 1;
            if next >= tile.n as i64 {
                end
            } else {
                p - offset + next * s
            }
        };
        for k in 0..2 {
            let split = edge(b[k]);
            if split <= b[k + 2] {
                let (mut left, mut right) = (b, b);
                left[k + 2] = split - 1;
                right[k] = split;
                return Some((left, right));
            }
        }
        None
    }

    /// The terrain's own heights at a rectangle's four corners, µm: 0 where no tile lies.
    fn at_corners(&self, [x, z, u, v]: [i64; 4]) -> [i64; 4] {
        [(x, z), (x, v), (u, z), (u, v)].map(|(x, z)| self.terrain_at(x, z).unwrap_or(0))
    }

    /// A height the terrain lies nowhere below in a rectangle (µm), µm: the lowest corner of its parts, each in
    /// one cell, 0 where no tile lies. It reads the samples under the rectangle alone, and exactly what
    /// [`Terrain::above`] reads there: over a limit this is above, `above` finds the whole rectangle high (#8713).
    pub(in crate::ground) fn lowest(&self, b: [i64; 4]) -> i64 {
        let (mut low, mut rest) = (i64::MAX, vec![b]);
        while let Some(b) = rest.pop() {
            match self.split(b) {
                Some((left, right)) => rest.extend([left, right]),
                None => low = self.at_corners(b).into_iter().fold(low, i64::min),
            }
        }
        low
    }

    /// Portions of a rectangle (µm) whose terrain can rise above a limit. A
    /// bilinear patch is bounded by its four corners. Split only the cells
    /// straddling the contour, conservatively enclosing it to 32 mm.
    pub(in crate::ground) fn above(&self, b: [i64; 4], limit: i64, mut high: impl FnMut([i64; 4])) {
        fn visit(t: &Terrain, b: [i64; 4], limit: i64, high: &mut impl FnMut([i64; 4])) {
            // Split at each tile or sample boundary before using the corner bound.
            if let Some((left, right)) = t.split(b) {
                visit(t, left, limit, high);
                visit(t, right, limit, high);
                return;
            }
            let [x, z, u, v] = b;
            let heights = t.at_corners(b);
            if heights.iter().all(|h| *h <= limit) {
                return;
            }
            if heights.iter().all(|h| *h > limit) || (u - x).max(v - z) <= 32_000 {
                high(b);
                return;
            }
            let k = usize::from(v - z > u - x);
            let (mut left, mut right) = (b, b);
            left[k + 2] = b[k] + (b[k + 2] - b[k]) / 2;
            right[k] = left[k + 2] + 1;
            visit(t, left, limit, high);
            visit(t, right, limit, high);
        }
        visit(self, b, limit, &mut high);
    }

    /// The slope of the cell holding (x, z): its mean rise across x and across z, combined, in parts per million
    /// (1,000,000 is a rise of a metre over a metre).
    pub fn slope_at(&self, x: i64, z: i64) -> Option<i64> {
        let a = self.at(x, z)?;
        let s = self.side / a.tile.n as i64;
        let [h00, h10, h01, h11] = Self::corners(&a);
        // Twice the mean rise over the cell's width, scaled to parts per million.
        let gx = i128::from(h10 - h00 + h11 - h01) * 500_000 / i128::from(s);
        let gz = i128::from(h01 - h00 + h11 - h10) * 500_000 / i128::from(s);
        i64::try_from((gx * gx + gz * gz).isqrt()).ok()
    }

    /// The class byte of the cell holding (x, z).
    pub fn class_at(&self, x: i64, z: i64) -> Option<u8> {
        let a = self.at(x, z)?;
        a.tile.classes.get(a.j * a.tile.n + a.i).copied()
    }

    /// The open ground's height at (x, z) under something at height `y`, µm: of the terrain's height (`t`) and 0, the
    /// nearer `y` (#3227). The open ground is the terrain; over water, where `t` carries the covers' tops
    /// ([`Terrain::with_tops`]), ground cover (a pier, a shore) is at its top, as the mover reads it (#5984), and on the
    /// terrain alone the bed lies far below and 0 is the nearer; 0 off the terrain or with none.
    pub fn ground(t: Option<&Terrain>, x: i64, z: i64, y: i64) -> i64 {
        match t.and_then(|t| t.height_at(x, z)) {
            Some(h) if (y - h).abs() < y.abs() => h,
            _ => 0,
        }
    }

    /// [`Terrain::ground`] under a part at `y` of a building that stands at `foot` there (#11408): the terrain also where
    /// the foot is the nearer it. The upper floor of a house in a hollow may lie nearer 0 than the ground the house
    /// stands on, and is as far over that ground as on level land.
    pub fn ground_on(t: Option<&Terrain>, x: i64, z: i64, y: i64, foot: i64) -> i64 {
        match Terrain::ground(t, x, z, y) {
            0 => Terrain::ground(t, x, z, foot),
            h => h,
        }
    }

    /// The tiles held.
    pub fn tiles(&self) -> usize {
        self.tiles.len()
    }
}
