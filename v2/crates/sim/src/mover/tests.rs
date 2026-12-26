//! #10197: the nearest point of a surface, found from the pieces about it, is the one all the pieces give.

use super::{PIECES_READ, PieceCut, Surface};
use crate::gaits::Ground;
use crate::ground::{Piece, SQUARE, exits};
use replica::ids::{Id, Scope};
use replica::pose::Vec3;
use std::sync::Arc;

/// Whole numbers from -m to m, the same in every run.
fn drawn(seed: &mut u64, m: i64) -> i64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed % (2 * m as u64 + 1)) as i64 - m
}

/// A piece of ground from its corners in order (mm, x and z), cut as a fan from the first.
fn piece(corners: &[[i64; 2]], y: i64) -> Piece {
    let vertices: Vec<[i32; 3]> = corners
        .iter()
        .map(|c| [c[0] as i32, y as i32, c[1] as i32])
        .collect();
    Piece {
        outline: vec![vertices.clone()],
        triangles: (1..corners.len() as u32 - 1)
            .map(|k| [0, k, k + 1])
            .collect(),
        vertices,
        ground: Ground::Dry,
    }
}

fn square(x: i64, z: i64, side: i64) -> Vec<[i64; 2]> {
    vec![[x, z], [x + side, z], [x + side, z + side], [x, z + side]]
}

/// Ground `n` squares a side about the origin, but for those `without` names.
fn ground(n: i64, without: impl Fn(i64, i64) -> bool) -> Vec<Piece> {
    let half = n / 2;
    (0..n * n)
        .map(|k| (k / n - half, k % n - half))
        .filter(|&(i, j)| !without(i, j))
        .map(|(i, j)| piece(&square(i * SQUARE, j * SQUARE, SQUARE), 0))
        .collect()
}

fn surface(pieces: Vec<Piece>) -> Surface {
    Surface::new(Id::new(Scope([7; 16]), 2).unwrap(), pieces)
}

/// A triangle of no area along the ground's end is no ground: the end beside it is told as without it.
#[test]
fn a_triangle_of_no_area_hides_no_end_of_the_ground() {
    let plain = piece(&square(1_000, 1_000, 2_000), 0);
    let slant = piece(&[[1_000, 1_000], [3_000, 1_500], [2_000, 3_000]], 0);
    for (whole, middle) in [(plain, [3_000, 0, 2_000]), (slant, [2_000, 0, 1_250])] {
        // On its first or second side, seen from the other way.
        let k = u32::from(middle[0] == 3_000);
        let mut flat = whole.clone();
        flat.vertices.push(middle);
        let last = flat.vertices.len() as u32 - 1;
        flat.triangles.push([k + 1, k, last]);
        let ends = surface(vec![whole]).edges((0, 0));
        assert!(ends.len() >= 3);
        assert_eq!(surface(vec![flat]).edges((0, 0)), ends);
    }
}

/// Inside, off its rim, in a wide and in a small hole, exactly on the lines of the cells and beside them, where two
/// pieces lie above one another, and after pieces of it were cut again: the point and its piece are the ones that every
/// triangle read gives, and so are they among the points a rule keeps.
#[test]
fn the_nearest_point_from_the_cells_about_is_the_nearest_of_all() {
    let seed = &mut 0x9e37_79b9_7f4a_7c15_u64;
    // A hole 6 squares wide, and one square missing on its own.
    let hole = |i: i64, j: i64| ((1..7).contains(&i) && (-6..0).contains(&j)) || (i, j) == (-5, 4);
    let mut pieces = ground(24, hole);
    // A deck above the ground and over the hole's edge, one more over that, and a part of the ground twice.
    pieces.push(piece(&square(10_000, -40_000, 12_000), 3_000));
    pieces.push(piece(&square(14_000, -36_000, 20_000), 6_000));
    pieces.push(piece(&square(-32_000, -32_000, SQUARE), 0));
    // Slivers, in the hole, on the ground and off its rim.
    for _ in 0..60 {
        let a = [drawn(seed, 220_000), drawn(seed, 220_000)];
        let e = [drawn(seed, 4_000), drawn(seed, 4_000)];
        let off = [drawn(seed, 1), drawn(seed, 1)];
        let far = [a[0] + 2 * e[0] + off[0], a[1] + 2 * e[1] + off[1]];
        pieces.push(piece(&[a, [a[0] + e[0], a[1] + e[1]], far], 0));
    }
    let mut surface = surface(pieces);
    let (mut held, mut near, mut far, mut kept, mut none, mut within) = (0, 0, 0, 0, 0, 0);
    for case in 0..6_000 {
        if case == 3_000 {
            // Eight squares cut again, each as two pieces, the last with a part missing.
            let again: Vec<u32> = (100..108).collect();
            let mut add = Vec::new();
            for &q in &again {
                let v = surface.pieces()[q as usize].vertices.clone();
                let c = |k: usize| [i64::from(v[k][0]), i64::from(v[k][2])];
                let least = [c(0)[0] + 5_000, c(0)[1] + if q == 107 { 9_000 } else { 0 }];
                add.push(piece(&[c(0), c(1), c(2)], 0));
                add.push(piece(&[least, c(2), c(3)], 0));
            }
            surface.replace(&again, made(add));
        }
        // A point anywhere; within a few µm of a line of cells; and on or beside a piece's corner or edge.
        let line = |s: &mut u64| drawn(s, 14) * SQUARE * 1000 + drawn(s, 1) * drawn(s, 3);
        let (x, z) = match case % 4 {
            0 => (drawn(seed, 260_000_000), drawn(seed, 260_000_000)),
            1 => (line(seed), drawn(seed, 210_000_000)),
            2 => (line(seed), line(seed)),
            _ => {
                let of = drawn(seed, 1 << 40).unsigned_abs() as usize % surface.pieces().len();
                let v = &surface.pieces()[of].vertices;
                let Some(&[ax, _, az]) = v.first() else {
                    continue;
                };
                let [bx, _, bz] = v[drawn(seed, 100).unsigned_abs() as usize % v.len()];
                let (t, by) = (drawn(seed, 10).abs(), drawn(seed, 1) * drawn(seed, 400_000));
                let along = |a: i32, b: i32| i64::from(a) * 1000 + i64::from(b - a) * t * 100;
                (along(ax, bx) + by, along(az, bz) + drawn(seed, 1) * by)
            }
        };
        let at = Vec3::new(x, 0, z);
        let whole = exits::nearest(surface.pieces(), at);
        assert_eq!(surface.nearest(at), whole, "case {case}, {at:?}");
        let (_, p) = whole.expect("there is ground");
        match i128::from(p.x - x).pow(2) + i128::from(p.z - z).pow(2) {
            0 => held += 1,
            d if d <= 300_000_i128.pow(2) => near += 1,
            _ => far += 1,
        }
        // Ground closed off: about the hole, and some of it here and there.
        if case % 8 == 0 {
            let open = |p: Vec3| {
                (p.x - 64_000_000).abs().max((p.z + 48_000_000).abs()) > 72_000_000
                    && (p.x.div_euclid(5_000_000) + p.z.div_euclid(7_000_000)) % 3 != 0
            };
            let whole = exits::nearest_where(surface.pieces(), at, &open);
            assert_eq!(
                surface.nearest_where(at, &open),
                whole,
                "case {case}, {at:?}"
            );
            kept += usize::from(whole.is_some_and(|(_, q)| q != p));
        }
        if case % 1_000 == 0 {
            assert_eq!(surface.nearest_where(at, &|_| false), None);
            none += 1;
        }
        // A caller that takes nothing farther than `most` gets what it got when the search went on past it.
        let most = [0, 300_000, 3_000_000, 20_000_000][case / 4 % 4];
        let takes = |p: Vec3| {
            let [x, z] = [p.x - at.x, p.z - at.z].map(|v| i128::from(v).pow(2));
            x + z <= i128::from(most).pow(2)
        };
        let whole = exits::nearest(surface.pieces(), at).filter(|(_, p)| takes(*p));
        let found = surface.nearest_within(at, most, &|_| true);
        let found = found.filter(|(_, p)| takes(*p));
        assert_eq!(found, whole, "case {case}, {at:?}, {most}");
        if case % 8 == 3 {
            let ok = |p: Vec3| takes(p) && p.x.div_euclid(700_000) % 2 != 0;
            let whole = exits::nearest_where(surface.pieces(), at, &ok);
            let found = surface.nearest_within(at, most, &ok);
            assert_eq!(found, whole, "case {case}, {at:?}, {most}");
            within += usize::from(whole.is_some());
        }
    }
    println!(
        "{held} held, {near} within 0.3 m, {far} farther; {kept} moved on by the rule; {none} with none; {within} within a bound"
    );
    assert!(held > 1_000 && near > 100 && far > 1_000 && kept > 100 && within > 100);
    assert_eq!(self::surface(Vec::new()).nearest(Vec3::ZERO), None);
}

/// What it reads does not grow with the ground: the same pieces for the same place in a ground 640 m a side and in one
/// 4 km a side.
#[test]
fn the_nearest_point_reads_the_pieces_about_it_however_large_the_ground_is() {
    // 200 mm, 2 m and 7 m off the ground, in a hole of one square.
    let spots = [200, 2_000, 7_000].map(|mm| Vec3::new(mm * 1000, 0, 8_000_000));
    let [small, large] = [40, 250].map(|n| {
        let ground = surface(ground(n, |i, j| (i, j) == (0, 0)));
        spots.map(|at| {
            PIECES_READ.set(0);
            let found = ground.nearest(at).expect("a point");
            assert!((-1_000..0).contains(&found.1.x), "{found:?}");
            PIECES_READ.get()
        })
    });
    println!("pieces read: {small:?} of 1,599, {large:?} of 62,499");
    assert_eq!(small, large);
    // The nine cells about it, and the squares that touch them.
    assert!(small.iter().all(|&n| n <= 16), "{small:?}");
}

/// A search that a rule sends on and on ends at the distance its caller can use, on a ground of any size: with none of
/// the points near it kept, it reads the pieces about it once for each of them and no more.
#[test]
fn a_bounded_search_reads_the_pieces_within_its_bound_alone() {
    let [small, large] = [40, 250].map(|n| {
        let ground = surface(ground(n, |_, _| false));
        // In the middle of a piece, and 2 m from its edge: that piece, and the one past the edge.
        [8_000_000, 2_000_000].map(|x| {
            PIECES_READ.set(0);
            let at = Vec3::new(x, 0, 8_000_000);
            assert_eq!(ground.nearest_within(at, 3_000_000, &|_| false), None);
            PIECES_READ.get()
        })
    });
    println!("pieces read: {small:?} of 1,600, {large:?} of 62,500");
    assert_eq!(small, large);
    assert!(large[0] <= 16 && large[1] <= 32, "{large:?}");
}

/// `pieces` ready for [`Surface::replace`].
fn made(pieces: Vec<Piece>) -> Vec<Arc<PieceCut>> {
    let ready = |p| Arc::new(PieceCut::of(p, Vec::new()));
    pieces.into_iter().map(ready).collect()
}

/// #10541: pieces cut again leave exactly the cells that looking through every cell of the ground for them finds, and
/// every other cell keeps its list, in its order: over single squares, wide pieces, slivers and pieces of no triangle,
/// some dropped twice or never there.
#[test]
fn pieces_cut_again_leave_the_cells_that_a_look_through_all_of_them_finds() {
    let seed = &mut 0x2545_f491_4f6c_dd1d_u64;
    let mut pieces = ground(16, |i, j| (i, j) == (3, -2));
    pieces.push(piece(&square(-90_000, -20_000, 150_000), 3_000));
    pieces.push(piece(&square(7, 9, SQUARE - 20), 0));
    pieces.push(piece(&[[0, 0], [10, 0]], 0));
    let some = |seed: &mut u64| {
        let a = [drawn(seed, 150_000), drawn(seed, 150_000)];
        let e = [drawn(seed, 90_000), drawn(seed, 90_000)];
        let far = [a[0] - e[1] + 1, a[1] + e[0] + 1];
        piece(&[a, [a[0] + e[0], a[1] + e[1]], far], 0)
    };
    pieces.extend((0..40).map(|_| some(seed)));
    let mut surface = surface(pieces);
    let mut left = 0;
    for round in 0..200 {
        let many = surface.pieces().len() as i64;
        let drop: Vec<u32> = (0..1 + drawn(seed, 6).abs())
            .map(|_| drawn(seed, many + 3).unsigned_abs() as u32)
            .collect();
        let mut wanted = surface.cut.cells.clone();
        for list in wanted.values_mut() {
            let was = list.len();
            Arc::make_mut(list).retain(|q| !drop.contains(q));
            left += was - list.len();
        }
        let add: Vec<Piece> = (0..drawn(seed, 3).abs()).map(|_| some(seed)).collect();
        for (k, pc) in add.iter().enumerate() {
            super::list_in(&mut wanted, many as u32 + k as u32, &super::tris_of(pc));
        }
        assert_eq!(surface.replace(&drop, made(add)), many as u32);
        assert!(
            surface.cut.cells == wanted,
            "round {round}, {drop:?} dropped"
        );
    }
    assert!(left > 500, "{left} places in cells left");
}
