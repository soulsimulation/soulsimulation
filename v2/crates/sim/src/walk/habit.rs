//! The room a walker keeps beside what stands there, where there is room (#11952). A body for which the narrowest ways
//! leave less than [`crate::ground::MARGIN`] has its ground cut nearer to walls ([`crate::ground::clearance`]), so a line
//! found on it may run along one, a hand's breadth from it, down the length of a room.
//!
//! - **The room is a habit, the ground a limit.** The line is moved off an edge of the ground until its walker has the
//!   whole margin, or, in a gap narrower than that, to its middle. Both of its ends stay.
//! - **Which way it goes stays.** A line is moved by less than the margin. No other door is chosen for its width.
//! - **Only where needed.** A body with the whole margin cut into its ground is asked nothing, and so is a line whose
//!   surroundings are ground on both sides.
//! - **Never worse.** A stretch that the body does not walk as moved is left as it was found.
//!
//! Integers, µm, in the ground's frame.

use crate::ground::scene::Xz;

/// How far apart a line's sides are looked at, µm: a wall's end, grown by a walker's radius, is wider.
const EVERY: i64 = 200_000;
/// How exactly the ground's edge beside a line is found, µm.
const EDGE: i64 = 2_000;
/// How far a moved line may run from the points it was moved to, µm: fewer corners, and none that shows.
const PLAIN: i64 = 5_000;
/// A length of one, for directions.
const ONE: i128 = 1_000_000;

fn length(a: Xz, b: Xz) -> i64 {
    let d = |k: usize| (i128::from(b[k]) - i128::from(a[k])).pow(2);
    (d(0) + d(1)).isqrt() as i64
}

/// `p`, `by` µm to the left of the way from `a` to `b`, `l` µm long (to the right, where it is negative).
fn beside(p: Xz, a: Xz, b: Xz, l: i64, by: i64) -> Xz {
    let part = |v: i64| {
        let unit = i128::from(v) * ONE / i128::from(l);
        (unit * i128::from(by) / ONE) as i64
    };
    [p[0] - part(b[1] - a[1]), p[1] + part(b[0] - a[0])]
}

/// How far to the left of the way `a`-`b` its point `p` is moved, µm, so it has `short` µm of ground on both sides, or
/// as much on one as on the other.
fn aside(p: Xz, a: Xz, b: Xz, short: i64, stands: &impl Fn(Xz) -> bool) -> i64 {
    let l = length(a, b);
    if l == 0 || !stands(p) {
        return 0;
    }
    let on = |by: i64| stands(beside(p, a, b, l, by));
    if on(short) && on(-short) {
        return 0;
    }
    // How far the ground goes to this side, twice the room at most.
    let room = |side: i64| {
        if on(side * 2 * short) {
            return 2 * short;
        }
        let (mut in_, mut out) = (0, 2 * short);
        while out - in_ > EDGE {
            let half = (in_ + out) / 2;
            if on(side * half) {
                in_ = half;
            } else {
                out = half;
            }
        }
        in_
    };
    let (left, right) = (room(1), room(-1));
    if left + right < 2 * short {
        (left - right) / 2
    } else if left < short {
        left - short
    } else {
        (short - right).max(0)
    }
}

/// The points of `way` a line needs to keep within [`PLAIN`] of all of them, its ends among them.
fn plain(way: &[Xz], out: &mut Vec<Xz>) {
    let (a, b) = (way[0], way[way.len() - 1]);
    let off = |p: Xz| length(p, super::town::nearest_on(p, a, b));
    let far = (1..way.len() - 1).max_by_key(|&k| off(way[k]));
    match far.filter(|&k| off(way[k]) > PLAIN) {
        Some(k) => {
            plain(&way[..=k], out);
            plain(&way[k..], out);
        }
        None => out.push(b),
    }
}

/// The line `points` with `short` µm more room beside it, where there is that room, and where the point `keep` of it is
/// then: the stretch to that point, and the point itself, stay as they are. `stands` says whether a point is ground,
/// `walks` whether the body walks straight from one to another. None where nothing is moved.
pub(super) fn roomy(
    points: &[Xz],
    keep: Option<usize>,
    short: i64,
    stands: impl Fn(Xz) -> bool,
    walks: impl Fn(Xz, Xz) -> bool,
) -> Option<(Vec<Xz>, Option<usize>)> {
    if short <= 0 || points.len() < 2 {
        return None;
    }
    let stays = |k: usize| keep.is_some_and(|at| k == at || k + 1 == at);
    // The corners first: each by the way to it, then by the way on.
    let mut corners = points.to_vec();
    for k in 1..points.len() - 1 {
        if stays(k) {
            continue;
        }
        let mut p = points[k];
        for (a, b) in [(points[k - 1], points[k]), (points[k], points[k + 1])] {
            let l = length(a, b);
            if l > 0 {
                p = beside(p, a, b, l, aside(p, a, b, short, &stands));
            }
        }
        if stands(p) {
            corners[k] = p;
        }
    }
    let (mut out, mut at) = (vec![corners[0]], None);
    for k in 1..corners.len() {
        let (a, b) = (corners[k - 1], corners[k]);
        if keep == Some(k) {
            out.push(b);
            at = Some(out.len() - 1);
            continue;
        }
        let l = length(a, b);
        let mut way = vec![a];
        for n in 1..=(l - 1).max(0) / EVERY {
            let part = |v: i64| (i128::from(v) * i128::from(n * EVERY) / i128::from(l)) as i64;
            let p = [a[0] + part(b[0] - a[0]), a[1] + part(b[1] - a[1])];
            way.push(beside(p, a, b, l, aside(p, a, b, short, &stands)));
        }
        way.push(b);
        let mut moved = vec![a];
        plain(&way, &mut moved);
        let goes = |w: &[Xz]| w.windows(2).all(|w| walks(w[0], w[1]));
        if moved.len() > 2 && goes(&moved) {
            out.extend(&moved[1..]);
        } else if (a, b) == (points[k - 1], points[k]) || walks(a, b) {
            out.push(b);
        } else {
            return None;
        }
    }
    (out != points).then_some((out, at))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHORT: i64 = 57_000;

    fn moved(points: &[Xz], ground: impl Fn(Xz) -> bool) -> Vec<Xz> {
        let walks = |a: Xz, b: Xz| {
            (0..=100).all(|k| ground([0, 1].map(|i| a[i] + (b[i] - a[i]) * k / 100)))
        };
        roomy(points, None, SHORT, &ground, walks).map_or(points.to_vec(), |r| r.0)
    }

    #[test]
    fn a_line_along_a_wall_is_moved_off_it() {
        // Ground from x = 0 on: the line runs 3 mm inside its edge.
        let line = [
            [1_000_000, 0],
            [3_000, 1_000_000],
            [3_000, 5_000_000],
            [1_000_000, 6_000_000],
        ];
        let by = moved(&line, |p| p[0] >= 0);
        assert_eq!(
            (by[0], by[by.len() - 1]),
            (line[0], line[3]),
            "its ends stay"
        );
        let along: Vec<_> = by
            .iter()
            .filter(|p| (1_000_000..=5_000_000).contains(&p[1]))
            .collect();
        assert!(
            along.len() >= 2 && along.iter().all(|p| p[0] >= SHORT - 2 * PLAIN),
            "{by:?}"
        );
    }

    #[test]
    fn a_gap_narrower_than_the_room_is_gone_through_in_its_middle() {
        // A door 40 mm wide for its middle, 2 m along the line, and open ground before and behind.
        let door = |p: Xz| !(2_000_000..=2_600_000).contains(&p[1]) || (0..=40_000).contains(&p[0]);
        let by = moved(&[[2_000, 0], [2_000, 5_000_000]], door);
        let within: Vec<_> = by
            .iter()
            .filter(|p| (2_000_000..=2_600_000).contains(&p[1]))
            .collect();
        assert!(!within.is_empty(), "{by:?}");
        assert!(
            within.iter().all(|p| (p[0] - 20_000).abs() <= 2 * PLAIN),
            "{by:?}"
        );
    }

    #[test]
    fn a_line_with_room_and_a_stretch_nobody_searched_stay() {
        let line = [[500_000, 0], [500_000, 4_000_000]];
        assert_eq!(moved(&line, |p| p[0] >= 0), line);
        let near = [[500_000, 0], [3_000, 1_000_000], [3_000, 4_000_000]];
        let r = roomy(&near, Some(2), SHORT, |p| p[0] >= 0, |_, _| true);
        assert!(r.is_none_or(|(by, at)| {
            let k = at.unwrap();
            by[k - 1..=k] == near[1..]
        }));
    }
}
