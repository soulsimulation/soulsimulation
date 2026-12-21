//! How near two bodies pass (#9191; the design is on #5643), in one place: every distance is a share of the pair's
//! room, the sum of the two bodies' radii ([`replica::host::Host::apart`], `Size::apart_mm`), which is what they keep
//! at rest.
//!
//! - **Passing** ([`passing`]): three quarters of it. Shoulders may brush while one of the two moves past.
//! - **A squeeze** ([`tries`], [`widest`]): the passing distance, else half the room, else three tenths, the widest
//!   that leaves a way past on the ground. Only past a still body the world named ([`replica::host::F_SHOULDER`]) or one that gives way.
//!
//! Two standard bodies: 560 mm at rest, 420 passing, 280 and 168 in a squeeze. Two medium: 780, 585, 390 and 234.

use crate::route::{ROOM, SLACK};

/// A share of a pair's room: so many of so many parts.
type Share = (i64, i64);

/// What two bodies keep while one passes the other.
pub const PASSING: Share = (3, 4);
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
        assert_eq!(least(None), 165_000);
    }

    #[test]
    fn a_squeeze_takes_the_widest_that_leaves_a_way() {
        for k in 0..3 {
            assert_eq!(widest(|i| (i >= k).then_some(i * 10)), Some((k, k * 10)));
        }
        assert_eq!(widest(|_| None::<()>), None);
    }
}
