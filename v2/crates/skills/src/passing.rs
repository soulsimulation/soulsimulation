//! How near two bodies pass (#9191; the design is on #5643), in one place: every distance is a share of the pair's
//! room, the sum of the two bodies' radii ([`replica::host::Host::apart`], `Size::apart_mm`), which is what they keep
//! at rest.
//!
//! - **Passing** ([`passing`]): three quarters of it. Shoulders may brush while one of the two moves past.
//! - **Between two bodies at rest** ([`gate`]): where they stand too close together for that, what the gap leaves, down to
//!   nine sixteenths. Shut in by several, with no way round ([`narrower`]): the widest of three distances down to
//!   the same, at half speed.
//! - **A squeeze** ([`tries`], [`widest`]): the passing distance, else half the room, else three tenths, the widest
//!   that leaves a way past on the ground. Only past a still body the world named ([`replica::host::F_SHOULDER`]) or one that gives way.
//!
//! Two standard bodies: 560 mm at rest, 420 passing, 280 and 168 in a squeeze. Two medium: 780, 585, 390 and 234.

use crate::route::{ROOM, SLACK};

/// A share of a pair's room: so many of so many parts.
type Share = (i64, i64);

/// What two bodies keep while one passes the other.
pub const PASSING: Share = (3, 4);
/// What a walker shut in by bodies at rest keeps from them, in order, when no way is left at [`PASSING`].
pub const NARROWER: [Share; 3] = [(11, 16), (10, 16), (9, 16)];
/// What a squeeze tries, in order.
pub const SQUEEZE: [Share; 3] = [PASSING, (1, 2), (3, 10)];

/// What is kept from something whose room with the walker is not known, µm: a load, a body held in a place, a touch
/// partner (their own guards keep them). A squeeze past it keeps one radius and slack.
pub const UNKNOWN: i64 = 2 * ROOM + SLACK;

const fn part(apart: i64, (of, parts): Share) -> i64 {
    apart * of / parts
}

/// The distance between centres a walker keeps from a body whose room with it is `apart`, µm.
pub const fn passing(apart: Option<i64>) -> i64 {
    match apart {
        Some(a) => part(a, PASSING),
        None => UNKNOWN,
    }
}

/// The `k`th distance of [`NARROWER`] from a body at rest whose room with it is `apart`, µm.
pub const fn narrower(apart: Option<i64>, k: usize) -> i64 {
    match apart {
        Some(a) => part(a, NARROWER[k]),
        None => UNKNOWN,
    }
}

/// What a walker passing between two bodies at rest, `gap` apart, keeps from the first and the second, whose rooms with it
/// are `a` and `b`, µm: half way from the least ([`NARROWER`]'s last) to an even share of the gap. None when the gap is wide
/// enough to pass both at [`PASSING`], or under the least.
pub const fn gate(gap: i64, (a, b): (i64, i64)) -> Option<(i64, i64)> {
    let least = (part(a, NARROWER[2]), part(b, NARROWER[2]));
    if gap >= part(a, PASSING) + part(b, PASSING) || gap < least.0 + least.1 {
        return None;
    }
    let both = a + b;
    Some((
        (least.0 + gap * a / both) / 2,
        (least.1 + gap * b / both) / 2,
    ))
}

/// The distances a squeeze past that body tries, widest first, µm.
pub const fn tries(apart: Option<i64>) -> [i64; 3] {
    match apart {
        Some(a) => [
            part(a, SQUEEZE[0]),
            part(a, SQUEEZE[1]),
            part(a, SQUEEZE[2]),
        ],
        None => [UNKNOWN, ROOM + SLACK, ROOM + SLACK],
    }
}

/// The least a squeeze past that body keeps, µm: its last try.
pub const fn least(apart: Option<i64>) -> i64 {
    tries(apart)[2]
}

/// The first try that `leaves` a way past, an index into [`tries`], with that way. None when none does.
pub fn widest<T>(leaves: impl FnMut(usize) -> Option<T>) -> Option<(usize, T)> {
    let mut leaves = leaves;
    (0..SQUEEZE.len()).find_map(|k| leaves(k).map(|way| (k, way)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::kinds::sizes::Size;

    #[test]
    fn each_distance_is_a_share_of_the_two_bodies_room() {
        let of = |a: Size, b: Size| Some(a.apart_mm(b) * 1000);
        let (s, m) = (Size::Standard, Size::Medium);
        assert_eq!(tries(of(s, s)), [420_000, 280_000, 168_000]);
        assert_eq!(tries(of(s, m)), [502_500, 335_000, 201_000]);
        assert_eq!(tries(of(m, m)), [585_000, 390_000, 234_000]);
        assert_eq!(passing(of(m, m)), 585_000);
        assert_eq!(
            [0, 1, 2].map(|k| narrower(of(s, s), k)),
            [385_000, 350_000, 315_000]
        );
        assert_eq!(narrower(of(m, m), 2), 438_750);
        assert_eq!(least(None), 165_000);
    }

    #[test]
    fn two_bodies_at_rest_are_passed_between_where_the_gap_lets_a_walker() {
        assert_eq!(gate(840_000, (560_000, 560_000)), None);
        assert_eq!(gate(800_000, (560_000, 560_000)), Some((357_500, 357_500)));
        assert_eq!(gate(630_000, (560_000, 560_000)), Some((315_000, 315_000)));
        assert_eq!(gate(629_000, (560_000, 560_000)), None);
        let (a, b) = gate(900_000, (560_000, 780_000)).unwrap();
        assert!(a >= 315_000 && b >= 438_750 && a + b < 900_000, "{a} {b}");
    }

    #[test]
    fn a_squeeze_takes_the_widest_that_leaves_a_way() {
        for k in 0..3 {
            assert_eq!(widest(|i| (i >= k).then_some(i * 10)), Some((k, k * 10)));
        }
        assert_eq!(widest(|_| None::<()>), None);
    }
}
