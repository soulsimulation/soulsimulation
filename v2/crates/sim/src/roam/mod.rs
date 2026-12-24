//! Where a thing the world itself moves may walk, and how it keeps clear of everybody (#10179). The walk itself, read
//! from world time, is [`replica::roam`]; here is what the world decides and then writes:
//!
//! - **The choice of its places** ([`choose::Choice`]): resting places round its home, each pair joined by ways it may
//!   walk whatever their bow, all of it on ground a grown body may stand on, clear of passages, of places where somebody
//!   stands to use a thing, and of everybody who stands still.
//! - **Setting out** ([`keep::onto`]): it goes within seconds of being given a walk, each in its own time.
//! - **Keeping clear** ([`keep::look`]): when somebody comes along its way, it goes aside or stands, waits, and goes back to
//!   its walk; when somebody comes to it, it waits for them. It never holds anybody up: nobody's way is planned round it.
//!
//! Both ask the ground through [`Ground`] and are given everybody near as plain data, so nothing here knows a world, a
//! kind or a Soul. Whole numbers only; every choice follows from the thing's seed and counters.

pub mod choose;
pub mod keep;

#[cfg(test)]
mod tests;

use replica::pose::Vec3;
use replica::time::Micros;

/// The ground, for a thing that wanders on it. Points are µm in the frame of the node it walks on.
pub trait Ground {
    /// The ground at `p` (x, z), when it may rest there: ground a grown body may stand on, clear of every passage and of
    /// every place where somebody stands to use a thing.
    fn rest(&self, p: [i64; 2]) -> Option<Vec3>;

    /// Where a straight walk from `from` to `to` (x, z) ends, when all of it lies on such ground, but for a few mm.
    fn way(&self, from: Vec3, to: [i64; 2]) -> Option<Vec3>;

    /// Told of `n` places compared with somebody's: for whoever bounds the work of one moment, ground and people together.
    fn compared(&self, _n: usize) {}
}

/// What its kind's entry says of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wants {
    /// How far from home it goes, µm.
    pub within: i64,
    /// How fast it walks, and how fast it gets out of somebody's way, µm a second.
    pub speed: i64,
    pub hurry: i64,
    /// The shortest and the longest rest, µs.
    pub rest: [Micros; 2],
    /// Half its longer side, µm: the room it takes, whichever way it faces.
    pub half: i64,
}

/// Somebody who stands still: where, and the room they take, µm from there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Still {
    pub at: [i64; 2],
    pub room: i64,
}

fn flat(p: Vec3) -> [i64; 2] {
    [p.x, p.z]
}

fn dist(a: [i64; 2], b: [i64; 2]) -> i64 {
    let d = [0, 1].map(|k| i128::from(b[k]) - i128::from(a[k]));
    (d[0] * d[0] + d[1] * d[1]).isqrt() as i64
}

/// Whether `a` and `b` are at most `most` apart, µm: as [`dist`] says, without its root.
pub fn within(a: [i64; 2], b: [i64; 2], most: i64) -> bool {
    let d = [0, 1].map(|k| i128::from(b[k]) - i128::from(a[k]));
    most >= 0 && d[0] * d[0] + d[1] * d[1] < (i128::from(most) + 1).pow(2)
}

/// How far `p` is from the straight line between `a` and `c`, µm.
pub fn off_line(p: [i64; 2], a: [i64; 2], c: [i64; 2]) -> i64 {
    let v = [0, 1].map(|k| i128::from(c[k]) - i128::from(a[k]));
    let w = [0, 1].map(|k| i128::from(p[k]) - i128::from(a[k]));
    let long = v[0] * v[0] + v[1] * v[1];
    if long == 0 {
        return dist(p, a);
    }
    let along = (v[0] * w[0] + v[1] * w[1]).clamp(0, long);
    let foot = [0, 1].map(|k| a[k] + (v[k] * along / long) as i64);
    dist(p, foot)
}
