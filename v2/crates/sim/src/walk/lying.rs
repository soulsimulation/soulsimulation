//! Ways round what lies on the ground (#8555). A thing that can be carried and lies no higher than a stride clears
//! (`crate::ground::scene::STRIDE`) cuts nothing from the walkers' ground, so a line runs over it as over grass. A
//! body steps across a narrow one in its stride; it does not walk along it, nor over a broad one.
//!
//! - **Along or across.** A stretch that runs over a piece for more than [`CROSSING`] has a foot come down on it.
//! - **A cost, never a bar.** Such a run costs [`DEARER`] times its length, and the cheapest line round the pieces'
//!   corners is taken. The straight stretch is always among the lines weighed, so where only the way over leads on
//!   (a body that starts or ends on a piece, a gap filled with stock) the body goes over.
//! - **In the open.** A piece near a thing that stands ([`WORKED`]) counts for nothing: a body is sent there to work, in
//!   narrow room and among others, which a way over the ground alone knows nothing of. There it walks as if none lay.
//! - **Only where needed.** Nothing is searched for a stretch that runs along no piece, and only pieces a line runs
//!   along are gone round, [`MOST`] at the most.
//!
//! Integers, µm, in the ground's frame. The pieces come in an order that says nothing of how the ground was cut.

use crate::ground::scene::Xz;

/// The longest a body's way may run over one lying piece as a crossing, µm: what a step's length leaves clear between
/// the two feet.
pub(super) const CROSSING: i64 = 350_000;
/// How far beside a piece a way round it goes, µm: a body's feet, and the room a walker turns in
/// ([`super::town::AT_CORNER`]).
pub(super) const ASIDE: i64 = 300_000;
/// How near what stands a piece lies when no way is led round it, µm: one who works at the standing thing has its feet
/// up to a grip's reach from it, a walker keeps its room from that one, and the way goes [`ASIDE`] beside the piece.
/// It is counted from the bounds of what stands as already grown by the walker's radius, so it is more from the thing
/// itself: about 1.6 m for a standard body, by its size, and more yet at the corners of a thing that is turned.
pub(super) const WORKED: i64 = crate::activity::carry::GRIP_REACH + crate::unstick::APART + ASIDE;
/// What a metre along a piece costs, in metres beside it.
const DEARER: i128 = 10;
/// The most pieces one stretch is led round.
const MOST: usize = 12;

fn length(a: Xz, b: Xz) -> i64 {
    let d = |k: usize| i128::from(b[k] - a[k]).pow(2);
    (d(0) + d(1)).isqrt() as i64
}

/// How much of the stretch `a`-`b` lies over the box `ring`, µm.
fn over(ring: &[Xz; 4], a: Xz, b: Xz) -> i64 {
    const ONE: i128 = 1_000_000_000;
    let side = |p: Xz, q: Xz, r: Xz| {
        i128::from(q[0] - p[0]) * i128::from(r[1] - p[1])
            - i128::from(q[1] - p[1]) * i128::from(r[0] - p[0])
    };
    let turn = side(ring[0], ring[1], ring[2]).signum();
    let (mut from, mut to) = (0, ONE);
    for k in 0..4 {
        let (p, q) = (ring[k], ring[(k + 1) % 4]);
        let (s, e) = (turn * side(p, q, a), turn * side(p, q, b));
        match (s < 0, e < 0) {
            (true, true) => return 0,
            (true, false) => from = from.max(s * ONE / (s - e)),
            (false, true) => to = to.min(s * ONE / (s - e)),
            (false, false) => {}
        }
    }
    (i128::from(length(a, b)) * (to - from).max(0) / ONE) as i64
}

/// Whether the stretch `a`-`b` runs along the piece `ring`, not only across it.
fn along(ring: &[Xz; 4], a: Xz, b: Xz) -> bool {
    over(ring, a, b) > CROSSING
}

/// Whether the stretch `a`-`b` runs along any of `pieces`.
pub(super) fn runs_along(pieces: &[[Xz; 4]], a: Xz, b: Xz) -> bool {
    pieces.iter().any(|r| along(r, a, b))
}

/// How much of the way by `points` lies over `pieces`, µm.
pub(super) fn underfoot(pieces: &[[Xz; 4]], points: &[Xz]) -> i64 {
    let of = |w: &[Xz]| pieces.iter().map(|r| over(r, w[0], w[1])).sum::<i64>();
    points.windows(2).map(of).sum()
}

fn cost(pieces: &[[Xz; 4]], a: Xz, b: Xz) -> i128 {
    let along: i64 = pieces
        .iter()
        .map(|r| over(r, a, b))
        .filter(|&o| o > CROSSING)
        .sum();
    i128::from(length(a, b)) + (DEARER - 1) * i128::from(along)
}

/// The four points [`ASIDE`] beside the corners of the piece `ring`, both ways.
fn beside(ring: &[Xz; 4]) -> [Xz; 4] {
    std::array::from_fn(|k| {
        let c = ring[k];
        let out = |from: Xz| {
            let l = length(from, c).max(1);
            [0, 1].map(|i| (i128::from(c[i] - from[i]) * i128::from(ASIDE) / i128::from(l)) as i64)
        };
        let (u, v) = (out(ring[(k + 3) % 4]), out(ring[(k + 1) % 4]));
        [c[0] + u[0] + v[0], c[1] + u[1] + v[1]]
    })
}

/// The points to go by from `a` to `b` so that the way runs along as little of `pieces` as the ground allows, none
/// when the straight stretch is as good as any. `walks` says whether the ground lets a body walk straight between two
/// points; the stretch itself is the walker's own line, and is not asked about.
pub(super) fn round(pieces: &[[Xz; 4]], a: Xz, b: Xz, walks: impl Fn(Xz, Xz) -> bool) -> Vec<Xz> {
    let mut met: Vec<usize> = Vec::new();
    let mut way = vec![a, b];
    loop {
        let more: Vec<usize> = (0..pieces.len())
            .filter(|k| !met.contains(k))
            .filter(|&k| way.windows(2).any(|w| along(&pieces[k], w[0], w[1])))
            .take(MOST - met.len())
            .collect();
        if more.is_empty() {
            break;
        }
        met.extend(more);
        way = cheapest(pieces, &met, a, b, &walks);
    }
    way[1..way.len() - 1].to_vec()
}

/// The cheapest way from `a` to `b` by the points beside the pieces `met`; the straight stretch is one of them.
fn cheapest(
    pieces: &[[Xz; 4]],
    met: &[usize],
    a: Xz,
    b: Xz,
    walks: &impl Fn(Xz, Xz) -> bool,
) -> Vec<Xz> {
    let mut at = vec![a, b];
    at.extend(met.iter().flat_map(|&k| beside(&pieces[k])));
    let n = at.len();
    let (mut least, mut from, mut done) = (vec![i128::MAX; n], vec![0; n], vec![false; n]);
    (least[0], least[1]) = (0, cost(pieces, a, b));
    while let Some(u) = (0..n)
        .filter(|&k| !done[k] && least[k] < i128::MAX)
        .min_by_key(|&k| (least[k], k))
    {
        done[u] = true;
        if u == 1 {
            break;
        }
        for w in 1..n {
            // The straight stretch is weighed already.
            if done[w] || (u, w) == (0, 1) {
                continue;
            }
            let c = least[u] + cost(pieces, at[u], at[w]);
            if c < least[w]
                && c + i128::from(length(at[w], b)) < least[1].saturating_add(i128::from(w == 1))
                && walks(at[u], at[w])
            {
                (least[w], from[w]) = (c, u);
            }
        }
    }
    let (mut way, mut k) = (vec![b], 1);
    while k != 0 {
        k = from[k];
        way.push(at[k]);
    }
    way.reverse();
    way
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: i64 = 1_000_000;

    /// A box `w` by `d` mm about (`x`, `z`) mm.
    fn piece(x: i64, z: i64, w: i64, d: i64) -> [Xz; 4] {
        [
            [x - w / 2, z - d / 2],
            [x + w / 2, z - d / 2],
            [x + w / 2, z + d / 2],
            [x - w / 2, z + d / 2],
        ]
        .map(|p| p.map(|v| v * 1000))
    }

    fn whole(a: Xz, by: &[Xz], b: Xz) -> Vec<Xz> {
        [&[a][..], by, &[b][..]].concat()
    }

    fn longest(way: &[Xz]) -> i64 {
        way.windows(2).map(|w| length(w[0], w[1])).sum()
    }

    fn stepped_on(pieces: &[[Xz; 4]], way: &[Xz]) -> i64 {
        way.windows(2)
            .flat_map(|w| pieces.iter().map(|r| over(r, w[0], w[1])))
            .filter(|&o| o > CROSSING)
            .sum()
    }

    #[test]
    fn what_lies_over_a_piece_is_measured_either_way_and_at_a_slant() {
        let p = piece(0, 0, 100, 2_000);
        let turned = [p[3], p[2], p[1], p[0]];
        for r in [p, turned] {
            for (a, b, want) in [
                ([-M, 0], [M, 0], 100_000),
                ([M, 0], [-M, 0], 100_000),
                ([0, -3 * M], [0, 3 * M], 2 * M),
                ([0, 0], [0, 3 * M], M),
                ([M, -M], [M, M], 0),
                ([-M, 3 * M], [M, 3 * M], 0),
                ([-M, -M], [M, M], 141_421),
            ] {
                assert!((over(&r, a, b) - want).abs() <= 2, "{a:?} {b:?}");
            }
            assert_eq!(over(&r, [0, 0], [0, 0]), 0);
        }
    }

    #[test]
    fn a_piece_is_crossed_straight_and_never_walked_along() {
        let p = [piece(0, 0, 89, 1_830)];
        // Across, and at a slant within a stride: the line stays as it is.
        for (a, b) in [([-2 * M, 0], [2 * M, 0]), ([-2 * M, -M], [2 * M, M])] {
            assert_eq!(round(&p, a, b, |_, _| true), Vec::<Xz>::new());
        }
        // Along it, both ways: beside it, a little further.
        for (a, b) in [([0, -3 * M], [0, 3 * M]), ([0, 3 * M], [20_000, -3 * M])] {
            let way = whole(a, &round(&p, a, b, |_, _| true), b);
            assert_eq!(stepped_on(&p, &way), 0, "{way:?}");
            assert!(longest(&way) < length(a, b) * 11 / 10, "{way:?}");
        }
    }

    #[test]
    fn a_sheet_is_gone_round_and_stock_laid_out_is_threaded() {
        let sheet = [piece(0, 0, 1_220, 2_440)];
        let (a, b) = ([-3 * M, 100_000], [3 * M, 100_000]);
        let way = whole(a, &round(&sheet, a, b, |_, _| true), b);
        assert_eq!(stepped_on(&sheet, &way), 0, "{way:?}");
        // Five pieces side by side, 560 mm apart: along the row's length a body crosses each, and changes nothing;
        // along one of them it goes in the lane beside it.
        let row: Vec<_> = (0..5).map(|k| piece(0, 560 * k, 1_830, 89)).collect();
        let (a, b) = ([0, -2 * M], [0, 5 * M]);
        assert!(round(&row, a, b, |_, _| true).is_empty());
        let (a, b) = ([-3 * M, 1_120_000], [3 * M, 1_120_000]);
        let way = whole(a, &round(&row, a, b, |_, _| true), b);
        assert_eq!(stepped_on(&row, &way), 0, "{way:?}");
        assert!(longest(&way) < length(a, b) * 11 / 10, "{way:?}");
    }

    #[test]
    fn where_only_the_way_over_leads_on_it_is_taken() {
        let p = [piece(0, 0, 1_220, 2_440)];
        // No ground beside it.
        let (a, b) = ([-3 * M, 0], [3 * M, 0]);
        assert!(round(&p, a, b, |_, _| false).is_empty());
        // Ground on one side only: that side.
        let way = round(&p, a, b, |s, t| s[1] <= 0 && t[1] <= 0);
        assert!(!way.is_empty() && way.iter().all(|q| q[1] < 0), "{way:?}");
        // A body that stands on it, or is sent onto it, still gets there: it leaves it, or comes to it, the short way.
        let on = [400_000, 0];
        let way = whole(on, &round(&p, on, a, |_, _| true), a);
        assert!(stepped_on(&p, &way) <= over(&p[0], on, a), "{way:?}");
        assert_eq!((way[0], way[way.len() - 1]), (on, a));
    }
}
