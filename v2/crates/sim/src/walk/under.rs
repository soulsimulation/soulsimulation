//! Ways round what hangs too low for a body's head (#8145). The walkers' ground is cut for a body of
//! [`crate::ground::BODY_HIGH`], so a line found on it may lead a taller one under a thing that its own steps are refused
//! at ([`crate::mover::Surface::check_headroom`]): it stood before it until its order ended.
//!
//! - **Only where needed.** Nothing is asked for a body the ground is cut for, or for a line with nothing over it.
//! - **By the corners** of what hangs near the line, and the line's own: the shortest way whose every stretch the body
//!   walks, by the controller's dry run. A wall beside it is on that run as well, so no other check is made.
//! - **Bounded.** [`MOST`] outlines and [`TRIED`] stretches; past them there is no such way, and the body goes as it did.
//!
//! Integers, µm, in the ground's frame. The outlines come in an order that says nothing of how the ground was cut.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::ground::scene::Xz;

/// The most outlines whose corners one way goes by: those nearest the line.
const MOST: usize = 16;
/// The most straight walks tried for one way: two bays with their ends shut, across the middle, ask 263 and three 367.
const TRIED: usize = 512;

fn length(a: Xz, b: Xz) -> i64 {
    let d = |k: usize| i128::from(b[k] - a[k]).pow(2);
    (d(0) + d(1)).isqrt() as i64
}

/// Which side of the line `p`-`q` the point `r` is on.
fn side(p: Xz, q: Xz, r: Xz) -> i128 {
    let d = |a: i64, b: i64| i128::from(b) - i128::from(a);
    (d(p[0], q[0]) * d(p[1], r[1]) - d(p[1], q[1]) * d(p[0], r[0])).signum()
}

/// Whether the stretch `a`-`b` meets the convex outline `ring`.
pub(super) fn meets(ring: &[Xz], a: Xz, b: Xz) -> bool {
    let n = ring.len();
    let turn = (0..n)
        .map(|k| side(ring[0], ring[k], ring[(k + 1) % n]))
        .find(|s| *s != 0)
        .unwrap_or(0);
    let beyond = |s: i128| ring.iter().all(|r| side(a, b, *r) == s);
    let outside = |k: usize| {
        let (p, q) = (ring[k], ring[(k + 1) % n]);
        side(p, q, a) * turn < 0 && side(p, q, b) * turn < 0
    };
    !beyond(1) && !beyond(-1) && !(0..n).any(outside)
}

/// Those of `rings` nearest the line `points`: the ones it meets first.
pub(super) fn nearest(mut rings: Vec<Vec<Xz>>, points: &[Xz]) -> Vec<Vec<Xz>> {
    let far = |ring: &Vec<Xz>| {
        if points.windows(2).any(|w| meets(ring, w[0], w[1])) {
            return 0;
        }
        let each = ring
            .iter()
            .flat_map(|r| points.iter().map(|p| length(*r, *p)));
        each.min().unwrap_or(i64::MAX)
    };
    rings.sort_by_cached_key(|r| (far(r), r.clone()));
    rings.truncate(MOST);
    rings
}

/// The nearest place to `p`, which one of `rings` or more lie over, that is over the edge of one of them, within
/// `within` of `p`, and that `stands` allows.
pub(super) fn out_from(
    rings: &[Vec<Xz>],
    p: Xz,
    within: i64,
    stands: impl Fn(&Xz) -> bool,
) -> Option<Xz> {
    // Past the edge itself, which is under it still.
    const PAST: i64 = 2_000;
    let edges = rings.iter().flat_map(|r| {
        let n = r.len();
        (0..n).map(move |k| (r[k], r[(k + 1) % n]))
    });
    let mut out: Vec<(i64, Xz)> = edges
        .flat_map(|(a, b)| {
            let on = super::town::nearest_on(p, a, b);
            let l = length(p, on);
            // On the edge itself, whichever side of it is open.
            let square = [b[1] - a[1], a[0] - b[0]];
            let ways = match l {
                0 => [square, square.map(|v| -v)],
                _ => [[on[0] - p[0], on[1] - p[1]]; 2],
            };
            ways.into_iter().filter_map(move |w| {
                let far = length([0, 0], w);
                let past = |k: usize| {
                    on[k] + (i128::from(w[k]) * i128::from(PAST) / i128::from(far)) as i64
                };
                (far > 0).then(|| (l + PAST, [past(0), past(1)]))
            })
        })
        .filter(|(l, _)| *l <= within)
        .collect();
    out.sort_unstable();
    out.into_iter().map(|(_, q)| q).find(stands)
}

/// The shortest way from `a` to `b` by any of `by`, each stretch one that `walks` allows: `a`, the points gone by, `b`.
/// The stretches are tried in the order of the shortest way they could be part of, so few are.
pub(super) fn round(a: Xz, b: Xz, by: &[Xz], walks: impl Fn(Xz, Xz) -> bool) -> Option<Vec<Xz>> {
    let at: Vec<Xz> = [a, b].iter().chain(by).copied().collect();
    let mut from: Vec<Option<usize>> = vec![None; at.len()];
    from[0] = Some(0);
    let mut open = BinaryHeap::new();
    let go_on = |open: &mut BinaryHeap<_>, from: &[Option<usize>], u: usize, gone: i64| {
        for w in (1..at.len()).filter(|w| from[*w].is_none()) {
            let there = gone + length(at[u], at[w]);
            open.push(Reverse((there + length(at[w], b), there, w, u)));
        }
    };
    go_on(&mut open, &from, 0, 0);
    let mut tried = 0;
    while let Some(Reverse((_, gone, w, u))) = open.pop() {
        if from[w].is_some() {
            continue;
        }
        if tried == TRIED {
            return None;
        }
        tried += 1;
        if !walks(at[u], at[w]) {
            continue;
        }
        from[w] = Some(u);
        if w == 1 {
            break;
        }
        go_on(&mut open, &from, w, gone);
    }
    let (mut way, mut k) = (vec![b], 1);
    while k != 0 {
        k = from[k]?;
        way.push(at[k]);
    }
    way.reverse();
    Some(way)
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: i64 = 1_000_000;

    fn bar(x0: i64, z0: i64, x1: i64, z1: i64) -> Vec<Xz> {
        [[x0, z0], [x1, z0], [x1, z1], [x0, z1]]
            .map(|p| p.map(|v| v * 1000))
            .to_vec()
    }

    #[test]
    fn a_stretch_meets_an_outline_it_goes_over_or_ends_in() {
        let r = bar(-100, -2_000, 100, 2_000);
        let turned: Vec<Xz> = r.iter().rev().copied().collect();
        for r in [r, turned] {
            for (a, b, want) in [
                ([-M, 0], [M, 0], true),
                ([-M, 0], [0, 0], true),
                ([0, 0], [0, 0], true),
                ([-M, 3 * M], [M, 3 * M], false),
                ([-M, 0], [-M, M], false),
                ([-M, 2 * M], [M, 3 * M], false),
            ] {
                assert_eq!(meets(&r, a, b), want, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn the_shortest_way_by_corners_is_taken_and_few_are_tried() {
        let r = bar(-100, -2_000, 100, 1_000);
        let by: Vec<Xz> = bar(-150, -2_050, 150, 1_020);
        let tries = std::cell::Cell::new(0);
        let walks = |a: Xz, b: Xz| {
            tries.set(tries.get() + 1);
            !meets(&r, a, b)
        };
        let (a, b) = ([-3 * M, 0], [3 * M, 0]);
        let near = [[-150_000, 1_020_000], [150_000, 1_020_000]];
        assert_eq!(
            round(a, b, &by, walks),
            Some(vec![a, near[0], near[1], b]),
            "round the nearer end"
        );
        assert!(tries.get() <= 12, "{} tries", tries.get());
        // Its goal under the edge: as near beside it, if that is near enough.
        let clear = |p: &Xz| !meets(&r, *p, *p);
        let rings = std::slice::from_ref(&r);
        let under = [-80_000, 0];
        assert_eq!(out_from(rings, under, 50_000, clear), Some([-102_000, 0]));
        assert_eq!(out_from(rings, under, 20_000, clear), None);
        let on_it = [-100_000, 0];
        assert_eq!(out_from(rings, on_it, 50_000, clear), Some([-102_000, 0]));
        // Shut in: every way there is over it.
        assert_eq!(round(a, [0, 0], &by, |a, b| !meets(&r, a, b)), None);
        assert_eq!(
            nearest(vec![bar(5_000, 5_000, 6_000, 6_000), r.clone()], &[a, b])[0],
            r
        );
    }
}
