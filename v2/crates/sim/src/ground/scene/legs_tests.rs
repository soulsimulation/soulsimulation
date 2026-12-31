//! A leg over the open ground is judged by the cells, tiles and tops it meets ([`Terrain::level_chord`]): the same
//! answer for every leg as when each cell of the box round the whole leg, each tile and each top was asked.
use super::*;

/// Whether a top with this ring and these bounds covers the point `at` of the leg between two ends.
type Covers = fn(&[Xz], &[i64; 4], [[i128; 2]; 2], ChordAt) -> Result<bool, ()>;

/// As it was asked before: by the point itself, an error where a product of its numbers does not fit.
fn covers_if_it_fits(
    ring: &[Xz],
    bounds: &[i64; 4],
    [from, to]: [[i128; 2]; 2],
    at: ChordAt,
) -> Result<bool, ()> {
    let p = chord_point(from, to, at)?;
    if !chord_within(bounds, p, at.1)? {
        return Ok(false);
    }
    let mut inside = false;
    for k in 0..ring.len() {
        let scale = |v: i64| i128::from(v).checked_mul(at.1).ok_or(());
        let a = [scale(ring[k][0])?, scale(ring[k][1])?];
        let b = [
            scale(ring[(k + 1) % ring.len()][0])?,
            scale(ring[(k + 1) % ring.len()][1])?,
        ];
        let within = |k: usize| a[k].min(b[k]) <= p[k] && p[k] <= a[k].max(b[k]);
        if within(0) && within(1) && chord_side(a, b, p)? == 0 {
            return Ok(true);
        }
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let side = chord_side(a, b, p)?;
            if (b[1] > a[1] && side > 0) || (b[1] < a[1] && side < 0) {
                inside = !inside;
            }
        }
    }
    Ok(inside)
}

/// `a` times `b` against `c` times `d`, each multiplied out to 256 bits.
fn compare([a, b]: [i128; 2], [c, d]: [i128; 2]) -> std::cmp::Ordering {
    let product = |a: i128, b: i128| {
        let half = |v: i128| {
            let v = v.unsigned_abs();
            (v >> 64, v & u128::from(u64::MAX))
        };
        let ((a1, a0), (b1, b0)) = (half(a), half(b));
        let (mid, carry) = (a1 * b0).overflowing_add(a0 * b1);
        let (low, more) = (a0 * b0).overflowing_add(mid << 64);
        let high = a1 * b1 + (mid >> 64) + (u128::from(carry) << 64) + u128::from(more);
        (a.signum() * b.signum(), (high, low))
    };
    let ((s, x), (t, y)) = (product(a, b), product(c, d));
    s.cmp(&t).then(if s < 0 { y.cmp(&x) } else { x.cmp(&y) })
}

/// The same with room for every number: never an error.
fn covers_exactly(
    ring: &[Xz],
    bounds: &[i64; 4],
    [from, to]: [[i128; 2]; 2],
    at: ChordAt,
) -> Result<bool, ()> {
    use std::cmp::Ordering::{Equal, Greater, Less};
    let way = [to[0] - from[0], to[1] - from[1]];
    // The point against `v` along an axis.
    let to_line = |k: usize, v: i64| compare([way[k], at.0], [i128::from(v) - from[k], at.1]);
    if (0..2).any(|k| to_line(k, bounds[k]) == Less || to_line(k, bounds[k + 2]) == Greater) {
        return Ok(false);
    }
    let mut inside = false;
    for k in 0..ring.len() {
        let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
        let away = |k: usize| {
            let (a, b) = (to_line(k, a[k]), to_line(k, b[k]));
            a == b && a != Equal
        };
        if away(1) {
            continue;
        }
        let e = [0, 1].map(|k| i128::from(b[k]) - i128::from(a[k]));
        let begin = e[0] * (from[1] - i128::from(a[1])) - e[1] * (from[0] - i128::from(a[0]));
        let turn = e[0] * way[1] - e[1] * way[0];
        let side = compare([begin, at.1], [-turn, at.0]);
        if side == Equal && !away(0) {
            return Ok(true);
        }
        let up = to_line(1, b[1]) == Less;
        if (to_line(1, a[1]) == Less) != up {
            inside ^= side == if up { Greater } else { Less };
        }
    }
    Ok(inside)
}

/// The exact middle of two places along a leg.
fn middle(a: ChordAt, b: ChordAt) -> Result<ChordAt, ()> {
    let product = |a: i128, b: i128| a.checked_mul(b).ok_or(());
    let sum = product(a.0, b.1)?.checked_add(product(b.0, a.1)?);
    ChordAt::new(sum.ok_or(())?, product(product(a.1, b.1)?, 2)?)
}

/// The certificate as it was, kept to compare with: every cell of the box round the whole leg, for each triangle, cut
/// by the whole line of each edge. Of the tops only those at most `most` over the terrain are asked.
fn every_cell(
    land: &Terrain,
    [from, to]: [[i128; 2]; 2],
    tri: &[[i128; 2]; 3],
    y: i64,
    (covers, most): (Covers, i64),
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
    let mut covered = Vec::new();
    for (&(tx, tz), tile) in &land.tiles {
        let size = land
            .side
            .checked_div(tile.n as i64)
            .filter(|s| *s > 0)
            .ok_or(())?;
        let origin = [
            i128::from(tx)
                .checked_mul(i128::from(land.side))
                .ok_or(())?,
            i128::from(tz)
                .checked_mul(i128::from(land.side))
                .ok_or(())?,
        ];
        let bounds = |k: usize| -> Option<(usize, usize)> {
            let lo = from[k].min(to[k]) - origin[k];
            let hi = from[k].max(to[k]) - origin[k];
            if hi < 0 || lo > i128::from(land.side) {
                return None;
            }
            // Include the cell before an exact boundary: touching cells are certified too.
            let first = ((lo - 1).div_euclid(i128::from(size)))
                .max(0)
                .min(tile.n as i128 - 1) as usize;
            let last = hi
                .div_euclid(i128::from(size))
                .max(0)
                .min(tile.n as i128 - 1) as usize;
            Some((first, last))
        };
        let (Some((i0, i1)), Some((j0, j1))) = (bounds(0), bounds(1)) else {
            continue;
        };
        for j in j0..=j1 {
            for i in i0..=i1 {
                let lo = [
                    origin[0] + i as i128 * i128::from(size),
                    origin[1] + j as i128 * i128::from(size),
                ];
                // Like at(), retain integer spacing and let the last cell reach
                // the tile edge. Equal corners certify its extrapolated strip too.
                let hi = [
                    if i + 1 == tile.n {
                        origin[0] + i128::from(land.side)
                    } else {
                        lo[0] + i128::from(size)
                    },
                    if j + 1 == tile.n {
                        origin[1] + i128::from(land.side)
                    } else {
                        lo[1] + i128::from(size)
                    },
                ];
                let mut cell = span;
                let mut meets = true;
                for k in 0..2 {
                    meets &= chord_clip(
                        &mut cell,
                        from[k].checked_sub(lo[k]).ok_or(())?,
                        to[k].checked_sub(lo[k]).ok_or(())?,
                    )?;
                    meets &= chord_clip(
                        &mut cell,
                        hi[k].checked_sub(from[k]).ok_or(())?,
                        hi[k].checked_sub(to[k]).ok_or(())?,
                    )?;
                }
                if !meets {
                    continue;
                }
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
                for (ring, top, _) in &land.tops.list {
                    if *top <= base || *top - base > most {
                        continue;
                    }
                    for k in 0..ring.len() {
                        let a = ring[k].map(i128::from);
                        let b = ring[(k + 1) % ring.len()].map(i128::from);
                        let f = chord_side(a, b, from)?;
                        let t = chord_side(a, b, to)?;
                        if f == t {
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
                    let mut height = base;
                    for (ring, top, bounds) in &land.tops.list {
                        if *top > height
                            && *top - base <= most
                            && covers(ring, bounds, [from, to], at)?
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
                    if height(middle(pair[0], pair[1])?)? != y {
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

/// Numbers that are the same in every run.
struct Dice(u64);
impl Dice {
    /// One of `lo..=hi`.
    fn of(&mut self, lo: i64, hi: i64) -> i64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005);
        self.0 = self.0.wrapping_add(1_442_695_040_888_963_407);
        lo + ((self.0 >> 33) as i64) % (hi - lo + 1)
    }
}

const SIDE: i64 = 10_000_000;
const CELLS: usize = 7;
/// 7 cells of a 10 m side: the last one is stretched to the tile's edge.
const CELL: i64 = SIDE / CELLS as i64;

/// Tiles from -2 to 1 along both axes, one of them missing, each corner's height by `height` (µm, whole mm).
fn land(height: impl Fn(i64, i64) -> i64) -> Terrain {
    let mut tiles = std::collections::HashMap::new();
    for (tx, tz) in (-2..2).flat_map(|x| (-2..2).map(move |z| (x, z))) {
        if (tx, tz) == (1, -2) {
            continue;
        }
        let at = |t: i64, i: usize| t * CELLS as i64 + i as i64;
        let heights = (0..=CELLS)
            .flat_map(|j| (0..=CELLS).map(move |i| (i, j)))
            .map(|(i, j)| {
                let h = height(at(tx, i), at(tz, j));
                assert_eq!(h % 1000, 0);
                i32::try_from(h / 1000).unwrap()
            })
            .collect();
        let tile = Tile {
            n: CELLS,
            heights,
            classes: vec![0; CELLS * CELLS],
        };
        tiles.insert((tx, tz), std::sync::Arc::new(tile));
    }
    Terrain {
        side: SIDE,
        tiles,
        tops: Default::default(),
    }
}

fn cover(y: i64, ring: &[[i64; 2]]) -> Surface {
    Surface {
        y,
        ring: ring.to_vec(),
    }
}

/// `land` with `covers` as its tops, just as wide as they are: the marked places lie on their edges.
fn as_drawn(land: Terrain, covers: &[Surface]) -> Terrain {
    land.topped(covers.iter().map(|c| (c.ring.clone(), c)))
}

/// Flat, hilly and covered ground, each with the heights a leg over it is asked at.
fn grounds() -> Vec<(&'static str, Terrain, Vec<i64>)> {
    let hills = |x: i64, z: i64| i64::from((x * 5 + z * 3).rem_euclid(23) == 0) * 400_000;
    let covers = [
        cover(
            150_000,
            &[
                [-6_000_000, -6_000_000],
                [4_000_000, -6_000_000],
                [4_000_000, 3_000_000],
                [-6_000_000, 3_000_000],
            ],
        ),
        // Turned, and lower: it lies partly under the first.
        cover(
            90_000,
            &[
                [5_000_000, 0],
                [9_000_000, 4_000_000],
                [5_000_000, 8_000_000],
                [1_000_000, 4_000_000],
            ],
        ),
        // As high as the first and edge to edge with it, along a line of cells.
        cover(
            150_000,
            &[
                [4_000_000, -6_000_000],
                [SIDE, -6_000_000],
                [SIDE, 0],
                [4_000_000, 0],
            ],
        ),
        // Touching others and lines of cells with a corner and with an edge only.
        cover(
            150_000,
            &[
                [-9_000_000, -9_000_000],
                [-6_000_000, -9_000_000],
                [-6_000_000, -6_000_000],
                [-9_000_000, -6_000_000],
            ],
        ),
        cover(
            90_000,
            &[
                [0, SIDE],
                [3 * CELL, SIDE],
                [3 * CELL, SIDE + 2 * CELL],
                [0, SIDE + 2 * CELL],
            ],
        ),
        // On the first, more than a step over the terrain and not over the first.
        cover(
            300_000,
            &[
                [-2_000_000, -2_000_000],
                [-1_000_000, -2_000_000],
                [-1_000_000, -1_000_000],
                [-2_000_000, -1_000_000],
            ],
        ),
        // Too high to step on, and one far from every leg.
        cover(
            2_000_000,
            &[
                [-9_000_000, 5_000_000],
                [-7_000_000, 5_000_000],
                [-7_000_000, 7_000_000],
                [-9_000_000, 7_000_000],
            ],
        ),
        cover(
            150_000,
            &[
                [90_000_000, 90_000_000],
                [95_000_000, 90_000_000],
                [95_000_000, 95_000_000],
            ],
        ),
    ];
    vec![
        ("flat", land(|_, _| 0), vec![0, 1]),
        ("hilly", land(hills), vec![0, 400_000]),
        (
            "covered",
            as_drawn(land(|_, _| 0), &covers),
            vec![0, 90_000, 150_000, 300_000, 2_000_000],
        ),
        (
            "covered hills",
            as_drawn(land(hills), &covers),
            vec![0, 150_000, 300_000],
        ),
    ]
}

/// Whether the ground is at `y` `n` 97ths along a leg, looked up there: its cell level, and at `y` itself or by the
/// highest top over it. True where there is no tile.
fn is_at(land: &Terrain, leg: [[i128; 2]; 2], n: i128, y: i64) -> bool {
    let at = ChordAt::new(n, 97).unwrap();
    let p = chord_point(leg[0], leg[1], at).unwrap();
    let tile_of = |k: usize| p[k].div_euclid(i128::from(SIDE) * at.1) as i64;
    let cell_of = |k: usize| {
        let past = p[k] - i128::from(tile_of(k) * SIDE) * at.1;
        ((past / (i128::from(CELL) * at.1)) as usize).min(CELLS - 1)
    };
    let Some(tile) = land.tiles.get(&(tile_of(0), tile_of(1))) else {
        return true;
    };
    let (i, j) = (cell_of(0), cell_of(1));
    let base = tile.height(i, j);
    let corners = [(i + 1, j), (i, j + 1), (i + 1, j + 1)];
    let over = land.tops.list.iter().filter(|(ring, top, bounds)| {
        *top > base && covers_exactly(ring, bounds, leg, at).unwrap()
    });
    corners.iter().all(|&(i, j)| tile.height(i, j) == base)
        && over.map(|(_, top, _)| *top).max().unwrap_or(base) == y
}

/// Places on and just beside what the cells, tiles and tops meet in.
fn marks() -> Vec<i64> {
    let mut out = vec![0, 4_000_000, 3_000_000, -6_000_000, 2_500_000];
    out.extend([-1_900_000, -1_500_000, -1_000_000]);
    for t in [-2, -1, 0, 1] {
        // The tile's edge, a cell line, the last cell's start, inside its stretched strip.
        out.extend([0, 3, CELLS as i64].map(|i| t * SIDE + i * CELL));
        out.extend([-1, 1].map(|d| t * SIDE + d));
    }
    out.push(2 * SIDE);
    out
}

#[test]
fn a_leg_asks_only_the_cells_it_meets_and_is_judged_as_by_all_of_them() {
    let mut dice = Dice(7);
    let marks = marks();
    let huge = [
        [-90_000_000, -90_000_000],
        [90_000_000, -90_000_000],
        [0, 90_000_000],
    ];
    for (name, land, levels) in grounds() {
        let mut seen = [0, 0, 0, 0];
        // Called level before though a top more than a step over the terrain lies there; not called so though the leg
        // is all on one.
        let mut high = [0, 0];
        let mut read = 0;
        let mut ask = |from: [i64; 2], to: [i64; 2], tri: [[i64; 2]; 3]| {
            let leg = [from, to].map(|p| p.map(i128::from));
            let whole = tri == huge;
            let tri = tri.map(|p| p.map(i128::from));
            for &y in &levels {
                let now = land.level_chord(leg[0], leg[1], &tri, y);
                let told = format!("{name}: {from:?} to {to:?} at {y} in {tri:?}");
                let is = every_cell(&land, leg, &tri, y, (covers_exactly, i64::MAX));
                assert_eq!(now, is, "{told}");
                let now = now.unwrap();
                // What was answered before is answered the same; what was only too long to reckon with now is too.
                match every_cell(&land, leg, &tri, y, (covers_if_it_fits, i64::MAX)) {
                    Ok(was) => {
                        assert_eq!(now, was, "{told}");
                        seen[usize::from(now)] += 1;
                    }
                    Err(()) => seen[2 + usize::from(now)] += 1,
                }
                let low = every_cell(&land, leg, &tri, y, (covers_exactly, STEP * 1000));
                if low != is {
                    high[usize::from(now)] += 1;
                }
                if now && whole {
                    assert!(
                        (0..=97).all(|n| is_at(&land, leg, n, y)),
                        "not level: {told}"
                    );
                }
                // Along an axis every whole µm between the ends is on the leg: what a body stands on there is read.
                if now && whole && (from[0] == to[0] || from[1] == to[1]) {
                    for n in 0..=97 {
                        let at = [0, 1].map(|k| from[k] + (to[k] - from[k]) * n / 97);
                        // The one corner of the ground at its least x and its greatest z has no height of its own.
                        if at != [-2 * SIDE, 2 * SIDE] {
                            let stands = land.height_at(at[0], at[1]);
                            assert_eq!(stands, Some(y), "{at:?}, {told}");
                        }
                    }
                    read += 1;
                }
            }
        };
        // Built: every pair of the marked places on a line of cells, on a line of a tile's edge, and corner to
        // corner; a leg of no length at each.
        for &a in &marks {
            for &b in &marks {
                let lines = [0, 3 * CELL, SIDE, -SIDE + 3 * CELL, 5_000_000, -1_500_000];
                // Along the edges of covers, and 1 µm beside them.
                let beside = [-6_000_000, -6_000_001, 4_000_000, 4_000_001, SIDE - 1];
                for at in lines.into_iter().chain(beside) {
                    ask([a, at], [b, at], huge);
                    ask([at, a], [at, b], huge);
                }
                ask([a, a], [b, b], huge);
                ask([a, b], [b, a], huge);
                ask([a, b], [a, b], huge);
            }
        }
        for n in 0..8_000 {
            // The first is a carrier's step on its way round a load.
            let reach = [45_000, 600_000, 5_000_000, 25_000_000][n % 4];
            let mut near = |c: [i64; 2], r: i64| c.map(|v| v + dice.of(-r, r));
            let from = near([0, 0], 21_000_000);
            let to = near(from, reach);
            // The ground's own triangles are small beside a long leg: some hold all of it, most a part, some none.
            let tri = [near(from, reach), near(to, reach), near(from, 2 * reach)];
            let turns = i128::from(tri[1][0] - tri[0][0]) * i128::from(tri[2][1] - tri[0][1])
                - i128::from(tri[1][1] - tri[0][1]) * i128::from(tri[2][0] - tri[0][0]);
            let tri = match turns > 0 {
                true => tri,
                false => [tri[0], tri[2], tri[1]],
            };
            ask(from, to, huge);
            ask(from, to, tri);
        }
        println!("{name}: refused, certified; too long before, now refused, certified: {seen:?}");
        assert!(seen[..2].iter().all(|n| *n > 400), "{name}: {seen:?}");
        assert!(!name.starts_with("covered") || seen[3] > 100, "{seen:?}");
        println!("{name}: over high tops, no longer level, now level: {high:?}; read: {read}");
        assert!(read > 100, "{name}: {read}");
        match name.starts_with("covered") {
            true => assert!(high.iter().all(|n| *n > 10), "{name}: {high:?}"),
            false => assert_eq!(high, [0, 0], "{name}"),
        }
    }
}

/// The numbers of a point grow with its distance from the ground's origin: 2 km out every answer is the same.
#[test]
fn a_leg_far_from_the_origin_is_judged_as_one_near_it() {
    const FAR: i64 = 200;
    let out = |p: [i64; 2]| [p[0] + FAR * SIDE, p[1] - FAR * SIDE];
    let mut dice = Dice(11);
    for (name, land, levels) in grounds() {
        let covers: Vec<_> = (land.tops.list.iter())
            .map(|(ring, y, _)| cover(*y, &ring.iter().map(|p| out(*p)).collect::<Vec<_>>()))
            .collect();
        let far = Terrain {
            side: SIDE,
            tiles: (land.tiles.iter())
                .map(|((x, z), tile)| ((x + FAR, z - FAR), std::sync::Arc::clone(tile)))
                .collect(),
            tops: Default::default(),
        };
        let far = as_drawn(far, &covers);
        let mut seen = [0, 0];
        for n in 0..4_000 {
            let reach = [45_000, 600_000, 5_000_000, 25_000_000][n % 4];
            let mut near = |c: [i64; 2], r: i64| c.map(|v| v + dice.of(-r, r));
            let from = near([0, 0], 15_000_000);
            let to = near(from, reach);
            let tri = [
                [-90_000_000, -90_000_000],
                [90_000_000, -90_000_000],
                [0, 90_000_000],
            ];
            for &y in &levels {
                let ask = |land: &Terrain, by: &dyn Fn([i64; 2]) -> [i64; 2]| {
                    let tri = tri.map(|p| by(p).map(i128::from));
                    land.level_chord(by(from).map(i128::from), by(to).map(i128::from), &tri, y)
                };
                let (here, there) = (ask(&land, &|p| p), ask(&far, &out));
                assert!(here.is_ok(), "{name}: {from:?} to {to:?} at {y}");
                assert_eq!(here, there, "{name}: {from:?} to {to:?} at {y}");
                seen[usize::from(here == Ok(true))] += 1;
            }
        }
        assert!(seen.iter().all(|n| *n > 200), "{name}: {seen:?}");
    }
}

#[test]
fn a_ground_of_few_small_tiles_is_asked_tile_by_tile() {
    let side = 1_000;
    let tile = || {
        let (heights, classes) = (vec![0; 4], vec![0]);
        std::sync::Arc::new(Tile {
            n: 1,
            heights,
            classes,
        })
    };
    let of = |at: &[(i64, i64)]| Terrain {
        side,
        tiles: at.iter().map(|t| (*t, tile())).collect(),
        tops: Default::default(),
    };
    let (one, three) = (of(&[(0, 0)]), of(&[(5, 1), (-1, 0), (0, 0)]));
    assert_eq!(one.tiles_within((-500, 500), (-500, 500)), [(0, 0)]);
    // Row by row, as the places are where they are few.
    let all = [(-1, 0), (0, 0), (5, 1)];
    assert_eq!(three.tiles_within((-500, 500), (-500, 500)), all);
    assert_eq!(three.tiles_within((-500, 4), (-500, 500)), all[..2]);
    assert_eq!(three.tiles_within((-1, 0), (0, 0)), all[..2]);
    let huge = [
        [-9_000_000, -9_000_000],
        [9_000_000, -9_000_000],
        [0, 9_000_000],
    ];
    let mut seen = [0, 0];
    for land in [one, three] {
        for (from, to) in [
            ([-500_000, -500_000], [500_000, 500_000]),
            ([500_000, 300], [-500_000, 700]),
            ([100, 100], [900, 800]),
            ([-900, 500], [900, 500]),
            ([0, 0], [side, side]),
            ([side, 0], [side, side]),
        ] {
            let leg = [from, to].map(|p| p.map(i128::from));
            let now = land.check_level_chord(leg[0], leg[1], &huge, 0);
            let was = every_cell(&land, leg, &huge, 0, (covers_if_it_fits, i64::MAX));
            assert_eq!(Ok(now), was, "{from:?} to {to:?}");
            seen[usize::from(now)] += 1;
        }
    }
    assert!(seen.iter().all(|n| *n > 1), "{seen:?}");
}
