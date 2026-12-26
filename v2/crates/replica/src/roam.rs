//! The walk of a thing the world itself moves (#10179): a body with no Soul that wanders round its home. The world
//! picks a few resting places once and checks the ways between them; from then on every copy (the world, a Soul's
//! client, the page) reads where the thing is from this one formula of world time. Nothing is stepped or written per
//! tick.
//!
//! - **The walk** ([`Walk`]): one to [`PLACES_MOST`] resting places, a speed, the shortest and longest rest, how far a
//!   way may bow off the straight line, and a seed. The thing rests at a place, turns to its next way, walks it, rests
//!   again.
//! - **Rounds.** World time is cut in rounds of [`ROUND`], each thing's shifted by its seed. The place a round starts at
//!   follows from the seed and the round's number alone, and the last step of a round ends at the next round's first
//!   place, so any moment, past or to come, is read without adding up from the start ([`Roam::at`]).
//! - **Ways bow.** A way is the straight line between two places plus two smooth sideways terms drawn for that step,
//!   never farther off the line than [`envelope`] says, which is what the world checks: the same two places are joined a
//!   little differently each time.
//! - **A change** ([`Change`]): what the world writes when somebody is in the way: a few runs with a stay after each, the
//!   last to a place where the walk rests by then. What is left of the speed it had glides out on top of the first. When it
//!   is over, the walk holds again by itself.
//! - **Stored** as two fields of the thing's node, both written by the world alone: [`F_ROAM`], the walk, `{1: [[x, y, z],
//!   ...], 2: speed, 3: [shortest, longest rest], 4: bow, 5: seed, 6: the formula}`, and [`F_ROAM_NOW`], the last change,
//!   `{1: since, 2: [x, y, z], 3: facing, 4: glide, 5: went, 6: [[[x, y, z], speed, stay, 1 when it hurries, facing it
//!   sees], ...], 7: last facing, 9: the way it glides}` (the last item of a run only when it stays for somebody, 9 only
//!   when it is not 3). µm, µs and µm a second. A thing that has no walk holds an empty map, or none, in the first; one
//!   with nowhere to go may say in the second why ([`WHY`]). A walk of another formula than this one's ([`FORMULA`]) is not
//!   read: the thing is at its home until the world has chosen it another.
//!
//! Whole numbers only (T4 rule 3), no platform `sin` or `cos`: every copy agrees to the micrometre. Choices come from
//! the seed and counters, never from the world's random source. A facing is a unit vector on the ground, `[x, z]` in
//! millionths.
//!
//! Not here: choosing the places and keeping clear of others (`sim::roam`).

use crate::effects::Refusal;
use crate::encode::Value;
use crate::pose::Vec3;
use crate::sky::{as_int, int};
use crate::time::Micros;
use std::collections::BTreeMap;

/// The walk of a thing the world itself moves.
pub const F_ROAM: u64 = 112;
/// Its last change: what it does until its walk holds again.
pub const F_ROAM_NOW: u64 = 113;

/// Which formula a walk is read by, said with it: another number when the same fields would put the thing elsewhere. Every
/// copy reads the world's own number or none, so no two ever have one thing at two places.
pub const FORMULA: u64 = 2;

/// Whether the node of `fields` holds a walk: one that ceased to have any holds an empty one.
pub fn has_walk(fields: &BTreeMap<u64, Value>) -> bool {
    matches!(fields.get(&F_ROAM), Some(Value::Map(m)) if !m.is_empty())
}

/// The key of [`F_ROAM_NOW`] that says why the thing only stands: beside an empty walk where it was placed, beside one of one
/// place, and the change that took it there, where it stopped. And the one reason there is: neither there nor right beside
/// it is ground it could walk on.
pub const WHY: u64 = 8;
pub const NO_GROUND: &str = "souls:no-open-ground";

/// The refusal of anybody else's write of either.
pub const WORLD_ONLY: &str = "edit.roam-walk";

/// One round of a walk, world time µs.
pub const ROUND: Micros = 600_000_000;
/// How long a resting thing takes to turn to its next way, µs.
pub const TURN: Micros = 2_000_000;
/// How long one that makes way takes for up to a quarter turn, µs; twice that for more, so it never whips round. It goes as
/// it turns: whoever sets out beside it is on it before it could have turned first.
pub const HASTE: Micros = 800_000;
/// How long it takes to come to its speed, and to stop from it, µs.
pub const EASE: Micros = 600_000;
/// How long the speed it had takes to glide out when a change begins on the way, µs.
pub const GLIDE: Micros = 400_000;
/// The most places a walk has.
pub const PLACES_MOST: usize = 8;
/// The most runs a change has.
pub const RUNS_MOST: usize = 6;
/// The farthest two places of one walk, or two ends of one run, may be apart, µm.
pub const APART_MOST: i64 = 1_000_000_000;
/// The fastest a walk or a run may be, µm a second.
pub const SPEED_MOST: i64 = 20_000_000;
/// A whole: a unit facing's length, and a way's end as a share of it.
pub const ONE: i64 = 1_000_000;
/// The farthest from its frame's middle a place may be, µm.
const OUT_MOST: i64 = 1_000_000_000_000;
/// The latest a change may begin, world time µs: some seventy thousand years.
const LATE_MOST: Micros = Micros::MAX / 4;
/// The pieces [`envelope`] cuts a way in.
const PIECES: i64 = 8;

type R<T> = Result<T, Refusal>;

fn malformed<T>(detail: impl Into<String>) -> R<T> {
    Err(Refusal {
        name: "roam-malformed",
        detail: detail.into(),
    })
}

/// What a thing on its walk is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    Walks,
    /// Turns on the spot.
    Turns,
    Stands,
    /// Rests and looks about.
    Looks,
    /// Gets out of somebody's way.
    Hurries,
    /// Stands because somebody is there.
    Waits,
}

/// Where a thing is at one world time, and what it is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    /// µm, in its parent's frame.
    pub at: Vec3,
    pub facing: [i64; 2],
    /// The direction it moves in: its facing, but while it hurries and still turns.
    pub heads: [i64; 2],
    /// Over the ground, µm a second.
    pub speed: i64,
    /// Walked on this way so far, µm along the way as walked; 0 at rest.
    pub went: i64,
    pub doing: Doing,
    /// While it waits: the direction of the one it waits for.
    pub sees: Option<[i64; 2]>,
}

/// The walk as data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Walk {
    /// Where it rests, µm in its parent's frame.
    pub places: Vec<Vec3>,
    /// µm a second.
    pub speed: i64,
    /// The shortest and the longest rest, µs. The turn to the next way is part of the rest.
    pub rest: [Micros; 2],
    /// The farthest a way bows off the straight line, µm.
    pub bow: i64,
    pub seed: u64,
}

/// `n / d`, halves away from zero (T4 rule 3); `d` is positive.
fn div_round(n: i128, d: i128) -> i64 {
    let q = if n >= 0 {
        (n + d / 2) / d
    } else {
        -((-n + d / 2) / d)
    };
    // Every quotient here is a place, a speed or a share of one, inside the bounds a walk is loaded with.
    q as i64
}

/// The most a walk's seed may be, 2^63 - 1: a record of the log holds whole numbers up to there and no part with a larger one
/// is read (`effects.int-out-of-range`). [`Walk::load`] refuses a larger one, and whoever draws one takes [`seed`] of it.
pub const SEED_MOST: u64 = u64::MAX >> 1;

/// `h` as a walk's seed.
pub const fn seed(h: u64) -> u64 {
    h & SEED_MOST
}

/// A hash of the seed, two counters and what is chosen: the walk's only source of choice.
pub fn mix(seed: u64, a: i64, b: i64, tag: u64) -> u64 {
    let mut h = seed;
    for x in [a as u64, b as u64, tag] {
        h = (h ^ x).wrapping_add(0x9e37_79b9_7f4a_7c15);
        h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        h ^= h >> 31;
    }
    h
}

/// A whole number from `lo` to `hi`, both included, by `h`.
pub fn between(h: u64, lo: i64, hi: i64) -> i64 {
    let span = u64::try_from(hi - lo).unwrap_or(0) + 1;
    lo + i64::try_from(h % span).unwrap_or(0)
}

/// `v` as a unit facing; +z for no direction at all.
pub fn unit(v: [i128; 2]) -> [i64; 2] {
    // A short vector is made longer first: its length is a whole number too.
    let v = match v.iter().all(|c| c.abs() < 1 << 40) {
        true => v.map(|c| c << 22),
        false => v,
    };
    let n = (v[0] * v[0] + v[1] * v[1]).isqrt();
    if n == 0 {
        return [0, ONE];
    }
    v.map(|c| div_round(c * i128::from(ONE), n))
}

/// What a choice is for, so two choices of one step never share a hash.
const TAG_SHIFT: u64 = 1;
const TAG_START: u64 = 2;
const TAG_NEXT: u64 = 3;
const TAG_REST: u64 = 4;
const TAG_ARCH: u64 = 5;
const TAG_SNAKE: u64 = 6;
const TAG_FACING: u64 = 7;

/// One way: from `a` to `c`, bowed by two terms, `arch` (one side) and `snake` (one side, then the other), µm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Way {
    a: Vec3,
    c: Vec3,
    /// The straight line's length, µm.
    len: i64,
    arch: i64,
    snake: i64,
    /// How long the straight line takes at the most speed it comes to, µs.
    run: Micros,
    /// How long it takes to come to that speed, µs.
    ease: Micros,
}

/// The most the two sideways terms may be on a way of length `len`, for a walk that bows at most `bow` (and never over
/// an eighth of the way's length): six tenths arch, four tenths snake.
fn terms(bow: i64, len: i64) -> [i64; 2] {
    let bow = bow.min(len / 8);
    // The arch term `4 u (1 - u)` peaks at 1. The snake term `u (1 - u) (1 - 2 u)` peaks at 0.0963, so its factor is
    // 10.38 times its share.
    [bow * 6 / 10, bow * 4 * 1038 / 1000]
}

impl Way {
    fn new(a: Vec3, c: Vec3, speed: i64, [arch, snake]: [i64; 2]) -> Way {
        let d = [c.x - a.x, c.z - a.z].map(i128::from);
        let len = (d[0] * d[0] + d[1] * d[1]).isqrt() as i64;
        let v = i128::from(speed.max(1));
        // Rounded up: never faster than its speed.
        let run = (i128::from(len) * i128::from(ONE) + v - 1) / v;
        let ease = i128::from(EASE);
        // A way too short to come to its speed: it speeds up to the middle, no harder than on a long one, and slows.
        let (run, ease) = if run < ease {
            let half = (run * ease).isqrt();
            (half, half)
        } else {
            (run, ease)
        };
        Way {
            a,
            c,
            len,
            arch,
            snake,
            run: run as Micros,
            ease: ease as Micros,
        }
    }

    /// The whole way's time, µs; 0 for no way at all.
    fn dur(&self) -> Micros {
        if self.len == 0 {
            0
        } else {
            self.run + self.ease
        }
    }

    /// How far along the straight line it is `t` µs into the way, µm: eased in, even, eased out.
    fn along(&self, t: Micros) -> i64 {
        if self.len == 0 || t >= self.dur() {
            return self.len;
        }
        let [t, run, ease, len] = [t.max(0), self.run, self.ease, self.len].map(i128::from);
        let left = run + ease - t;
        if t < ease {
            div_round(len * t * t, 2 * ease * run)
        } else if left < ease {
            self.len - div_round(len * left * left, 2 * ease * run)
        } else {
            div_round(len * (2 * t - ease), 2 * run)
        }
    }

    /// `d` of the straight line as a share of it, in millionths.
    fn share(&self, d: i64) -> i128 {
        i128::from(d) * i128::from(ONE) / i128::from(self.len.max(1))
    }

    /// How far off the line it is at share `u`, µm.
    fn off(&self, u: i128) -> i128 {
        let one = i128::from(ONE);
        let hump = u * (one - u);
        let n = hump * (4 * i128::from(self.arch) * one + i128::from(self.snake) * (one - 2 * u));
        i128::from(div_round(n, one * one * one))
    }

    /// How fast it moves off the line there, µm a whole way.
    fn slope(&self, u: i128) -> i128 {
        let one = i128::from(ONE);
        let n = 4 * i128::from(self.arch) * (one - 2 * u) * one
            + i128::from(self.snake) * (one * one - 6 * u * one + 6 * u * u);
        i128::from(div_round(n, one * one))
    }

    /// The point `off` µm to the side of the line's point at `d`.
    fn point(&self, d: i64, off: i128) -> Vec3 {
        let len = i128::from(self.len.max(1));
        let (a, c, d) = (self.a, self.c, i128::from(d));
        let [x, y, z] = [c.x - a.x, c.y - a.y, c.z - a.z].map(i128::from);
        Vec3::new(
            a.x + div_round(x * d - z * off, len),
            a.y + div_round(y * d, len),
            a.z + div_round(z * d + x * off, len),
        )
    }

    fn facing(&self, u: i128) -> [i64; 2] {
        let (len, s) = (i128::from(self.len), self.slope(u));
        let [x, z] = [self.c.x - self.a.x, self.c.z - self.a.z].map(i128::from);
        unit([x * len - z * s, z * len + x * s])
    }

    /// How much way there is at share `u`, µm for a whole line: the line's own length where the way runs along it.
    fn stretch(&self, u: i128) -> i128 {
        let (len, s) = (i128::from(self.len), self.slope(u));
        (len * len + s * s).isqrt()
    }

    /// The way walked up to share `u`, µm: the curve's own length, in 32 parts.
    fn walked(&self, u: i128) -> i64 {
        let sum: i128 = (0..32).map(|k| self.stretch(u * (2 * k + 1) / 64)).sum();
        div_round(sum * u, 32 * i128::from(ONE))
    }

    fn read(&self, t: Micros, doing: Doing) -> Reading {
        let d = self.along(t);
        let u = self.share(d);
        let pace = t.min(self.dur() - t).clamp(0, self.ease);
        // Its speed along the line, then along the curve.
        let v = i128::from(self.len) * i128::from(ONE) * i128::from(pace)
            / (i128::from(self.run.max(1)) * i128::from(self.ease.max(1)));
        Reading {
            at: self.point(d, self.off(u)),
            facing: self.facing(u),
            heads: self.facing(u),
            speed: div_round(v * self.stretch(u), i128::from(self.len.max(1))),
            went: self.walked(u),
            doing,
            sees: None,
        }
    }
}

/// The lines every way from `a` to `c` (or back) of a walk that bows at most `bow` lies between: its outermost bow on
/// each side and the straight line, as points. Ground that holds all three, and has no hole as narrow as `bow`, holds
/// every way.
pub fn envelope(a: Vec3, c: Vec3, bow: i64) -> [Vec<Vec3>; 3] {
    let mut w = Way::new(a, c, ONE, [0, 0]);
    [w.arch, w.snake] = terms(bow, w.len);
    let one = i128::from(ONE);
    [-1_i128, 0, 1].map(|side| {
        (0..=PIECES)
            .map(|k| {
                let u = one * i128::from(k) / i128::from(PIECES);
                let d = div_round(i128::from(w.len) * u, one);
                // Both terms on one side all the way: the snake's second half is turned over.
                w.point(d, side * w.off(u.min(one - u)))
            })
            .collect()
    })
}

/// The facing `s` (millionths) of the shorter way round from `a` to `b`.
fn turned(mut a: [i64; 2], mut b: [i64; 2], s: i64) -> [i64; 2] {
    if s <= 0 || a == b {
        return a;
    }
    let mut s = i128::from(s.min(ONE));
    let one = i128::from(ONE);
    let left = i128::from(a[0]) * i128::from(b[1]) < i128::from(a[1]) * i128::from(b[0]);
    // The middle of the two, three times over: what is left is at most an eighth of a half turn, which mixes evenly.
    for _ in 0..3 {
        let sum = [0, 1].map(|k| i128::from(a[k]) + i128::from(b[k]));
        let half = if sum[0] * sum[0] + sum[1] * sum[1] < one * one {
            // Over a third of a turn apart: across their difference, on the side of the shorter way.
            let d = [0, 1].map(|k| i128::from(b[k]) - i128::from(a[k]));
            unit(if left { [-d[1], d[0]] } else { [d[1], -d[0]] })
        } else {
            unit(sum)
        };
        s *= 2;
        if s < one {
            b = half;
        } else {
            a = half;
            s -= one;
        }
    }
    unit([0, 1].map(|k| i128::from(a[k]) * (one - s) + i128::from(b[k]) * s))
}

/// The share of a turn done `t` µs into one of `dur`: slow at both ends.
fn smooth(t: Micros, dur: Micros) -> i64 {
    let one = i128::from(ONE);
    let u = i128::from(t.clamp(0, dur)) * one / i128::from(dur.max(1));
    div_round(u * u * (3 * one - 2 * u), one * one)
}

/// One step of a round: a rest at place `from`, then `way`.
#[derive(Clone, Copy, Debug)]
struct Step {
    /// Into the round, µs.
    start: Micros,
    rest: Micros,
    from: usize,
    way: Option<Way>,
}

/// A rest of the walk: at `at` from `from` until `until` (world µs, the turn to the next way included), facing `facing`
/// until that turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rest {
    pub at: Vec3,
    pub from: Micros,
    pub until: Micros,
    pub facing: [i64; 2],
}

/// A checked walk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Roam {
    walk: Walk,
    /// The shortest rest and the longest way: what a round keeps for its last step.
    last: Micros,
}

/// Whether `a` and `c` are inside the bounds the arithmetic is safe in.
fn in_bounds(a: Vec3, c: Vec3) -> bool {
    let inside = |v: Vec3| {
        [v.x, v.y, v.z]
            .iter()
            .all(|k| (-OUT_MOST..=OUT_MOST).contains(k))
    };
    inside(a)
        && inside(c)
        && [c.x - a.x, c.y - a.y, c.z - a.z]
            .iter()
            .all(|k| (-APART_MOST..=APART_MOST).contains(k))
}

impl Walk {
    /// The walk, checked: one to [`PLACES_MOST`] places, no two of them one point, a speed, a rest long enough for the
    /// turn, and steps short enough that a round holds several.
    pub fn load(self) -> R<Roam> {
        let n = self.places.len();
        if n == 0 || n > PLACES_MOST {
            return malformed(format!("{n} places; it takes 1 to {PLACES_MOST}"));
        }
        if !(1..=SPEED_MOST).contains(&self.speed) || !(0..=APART_MOST).contains(&self.bow) {
            return malformed(format!("speed {} um/s, bow {} um", self.speed, self.bow));
        }
        if self.seed > SEED_MOST {
            return malformed(format!("seed {}", self.seed));
        }
        let [least, most] = self.rest;
        if least < TURN || most < least || most > ROUND {
            return malformed(format!("rests of {least} to {most} us"));
        }
        let mut longest = 0;
        for (i, a) in self.places.iter().enumerate() {
            for c in &self.places[..=i] {
                if !in_bounds(*a, *c) {
                    return malformed("places too far out or apart");
                }
            }
            for c in &self.places[..i] {
                let w = Way::new(*a, *c, self.speed, [0, 0]);
                if w.len == 0 {
                    return malformed("two places at one point");
                }
                longest = longest.max(w.dur());
            }
        }
        if longest > ROUND || 2 * longest + most + least > ROUND {
            return malformed(format!(
                "a way of {longest} us and a rest of {most} us do not fit a round twice"
            ));
        }
        Ok(Roam {
            last: least + longest,
            walk: self,
        })
    }
}

impl Roam {
    pub fn walk(&self) -> &Walk {
        &self.walk
    }

    fn pick(&self, a: i64, b: i64, tag: u64) -> usize {
        let n = self.walk.places.len() as u64;
        // Below the number of places.
        (mix(self.walk.seed, a, b, tag) % n) as usize
    }

    /// How far this walk's rounds are shifted, µs.
    fn shift(&self) -> Micros {
        between(mix(self.walk.seed, 0, 0, TAG_SHIFT), 0, ROUND - 1)
    }

    /// Step `j` of round `r` from place `from` to place `to`.
    fn way(&self, r: i64, j: i64, from: usize, to: usize) -> Way {
        let w = &self.walk;
        let straight = Way::new(w.places[from], w.places[to], w.speed, [0, 0]);
        let [arch, snake] = terms(w.bow, straight.len);
        Way {
            arch: between(mix(w.seed, r, j, TAG_ARCH), -arch, arch),
            snake: between(mix(w.seed, r, j, TAG_SNAKE), -snake, snake),
            ..straight
        }
    }

    /// The steps of round `r`, in order; the last ends with the round, at the next round's first place. The time left
    /// over is spread over the round's rests, none longer than the longest while there is room.
    fn round(&self, r: i64) -> Vec<Step> {
        let n = self.walk.places.len();
        if n == 1 {
            return vec![Step {
                start: 0,
                rest: ROUND,
                from: 0,
                way: None,
            }];
        }
        let end = self.pick(r + 1, 0, TAG_START);
        let [least, most] = self.walk.rest;
        let (mut from, mut was) = (self.pick(r, 0, TAG_START), n);
        let mut out: Vec<Step> = Vec::new();
        let mut start = 0;
        let mut spare = 0;
        for j in 0.. {
            let mut to = self.pick(r, j, TAG_NEXT);
            // Never to where it is, nor straight back while there is another place.
            while to == from || (n > 2 && to == was) {
                to = (to + 1) % n;
            }
            let rest = between(mix(self.walk.seed, r, j, TAG_REST), least, most);
            let way = self.way(r, j, from, to);
            let next = start + rest + way.dur();
            if next + self.last > ROUND {
                // Never less than the shortest rest: the step before left room for that and the longest way.
                let way = (from != end).then(|| self.way(r, j, from, end));
                let room = ROUND - start - way.map_or(0, |w| w.dur());
                let rest = rest.min(room);
                spare = room - rest;
                out.push(Step {
                    start,
                    rest,
                    from,
                    way,
                });
                break;
            }
            out.push(Step {
                start,
                rest,
                from,
                way: Some(way),
            });
            (start, was, from) = (next, from, to);
        }
        let room: Micros = out.iter().map(|s| most - s.rest).sum();
        let spread = spare.min(room);
        let (mut later, last) = (0, out.len() - 1);
        for (i, s) in out.iter_mut().enumerate() {
            s.start += later;
            let more = if i == last {
                spare - later
            } else {
                (i128::from(most - s.rest) * i128::from(spread) / i128::from(room.max(1))) as i64
            };
            s.rest += more;
            later += more;
        }
        out
    }

    /// The round world time `t` falls in, laid out once: for reading many times near each other.
    pub fn open(&self, t: Micros) -> Round<'_> {
        let r = (t + self.shift()).div_euclid(ROUND);
        Round {
            roam: self,
            r,
            start: r * ROUND - self.shift(),
            steps: self.round(r),
        }
    }

    /// Where it is at world time `t` with nobody in its way.
    pub fn at(&self, t: Micros) -> Reading {
        self.open(t).read(t)
    }

    /// Its rests that end after world time `t`, in order, to the end of the round after `t`'s.
    pub fn rests(&self, t: Micros) -> Vec<Rest> {
        let now = self.open(t);
        let mut out = now.rests();
        out.extend(self.open(now.ends()).rests());
        out.retain(|r| r.until > t);
        out
    }
}

/// The facing the last way of `steps` ends with.
fn ends_facing(steps: &[Step]) -> Option<[i64; 2]> {
    let way = steps.iter().rev().find_map(|s| s.way)?;
    Some(way.facing(i128::from(ONE)))
}

/// One round of a walk, laid out ([`Roam::open`]).
#[derive(Clone, Debug)]
pub struct Round<'a> {
    roam: &'a Roam,
    r: i64,
    /// World time the round begins, µs.
    start: Micros,
    steps: Vec<Step>,
}

impl Round<'_> {
    /// Whether world time `t` is in this round.
    pub fn holds(&self, t: Micros) -> bool {
        (self.start..self.ends()).contains(&t)
    }

    /// The facing it came to step `i`'s place with.
    fn came(&self, i: usize) -> [i64; 2] {
        ends_facing(&self.steps[..i])
            .or_else(|| ends_facing(&self.roam.round(self.r - 1)))
            .unwrap_or_else(|| {
                // It has not walked for a round, or never does: it faces the way its seed says.
                let side = |b| {
                    let h = mix(self.roam.walk.seed, 0, b, TAG_FACING);
                    i128::from(between(h, -ONE, ONE))
                };
                unit([side(0), side(1)])
            })
    }

    /// World time the next round begins, µs.
    pub fn ends(&self) -> Micros {
        self.start + ROUND
    }

    /// Where it is at `t`; a time outside the round is read in its own.
    pub fn read(&self, t: Micros) -> Reading {
        if !self.holds(t) {
            return self.roam.at(t);
        }
        let into = t - self.start;
        // The first step starts with the round, so there is always one.
        let i = self.steps.partition_point(|s| s.start <= into) - 1;
        let s = &self.steps[i];
        let rested = into - s.start;
        if let Some(w) = s.way
            && rested >= s.rest
        {
            return w.read(rested - s.rest, Doing::Walks);
        }
        let came = self.came(i);
        let left = s.rest - rested;
        let (facing, doing) = match s.way {
            Some(w) if left < TURN => {
                let done = smooth(TURN - left, TURN);
                (turned(came, w.facing(0), done), Doing::Turns)
            }
            // A second to settle, then it looks about until half a second before it goes on.
            _ if rested >= ONE && left >= TURN + ONE / 2 => (came, Doing::Looks),
            _ => (came, Doing::Stands),
        };
        still(self.roam.walk.places[s.from], facing, doing, None)
    }

    fn rests(&self) -> Vec<Rest> {
        let rest = |(i, s): (usize, &Step)| Rest {
            at: self.roam.walk.places[s.from],
            from: self.start + s.start,
            until: self.start + s.start + s.rest,
            facing: self.came(i),
        };
        self.steps.iter().enumerate().map(rest).collect()
    }
}

fn still(at: Vec3, facing: [i64; 2], doing: Doing, sees: Option<[i64; 2]>) -> Reading {
    Reading {
        at,
        facing,
        heads: facing,
        speed: 0,
        went: 0,
        doing,
        sees,
    }
}

/// One run of a change: straight to `to` at `speed`, then `stay` µs there. One to where it stands is a stay alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub to: Vec3,
    pub speed: i64,
    pub stay: Micros,
    /// It makes way for somebody: it turns fast, and as it goes.
    pub hurries: bool,
    /// It stays for somebody, who is in this direction.
    pub sees: Option<[i64; 2]>,
}

/// A run laid out: it turns for `turn` µs and sets out `first` µs into it.
struct Leg {
    turn: Micros,
    first: Micros,
    way: Way,
    /// The facing it ends with.
    to: [i64; 2],
}

impl Leg {
    /// Until it is there and has turned, µs.
    fn long(&self) -> Micros {
        self.turn.max(self.first + self.way.dur())
    }

    /// `into` µs into it, from `at` facing `facing`.
    fn read(&self, at: Vec3, facing: [i64; 2], run: &Run, into: Micros) -> Reading {
        let now = if into < self.turn {
            turned(facing, self.to, smooth(into, self.turn))
        } else {
            self.to
        };
        let gone = into - self.first;
        if gone < 0 {
            return still(at, now, Doing::Turns, None);
        }
        if gone >= self.way.dur() {
            return still(run.to, now, Doing::Turns, None);
        }
        let doing = if run.hurries {
            Doing::Hurries
        } else {
            Doing::Walks
        };
        Reading {
            facing: now,
            ..self.way.read(gone, doing)
        }
    }
}

/// What the world writes when somebody is in the way: from `since` on the thing makes its runs, from where it would glide to
/// a stand, and turns to `last`; then its walk holds again. The glide itself (when it was moving) lies on top of them: it
/// is on its way aside before it has lost the speed it had. The last run ends where the walk rests by then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub since: Micros,
    /// Where it was then, how it faced, which way it moved, how fast (µm a second) and how far it had walked.
    pub from: Vec3,
    pub facing: [i64; 2],
    pub heads: [i64; 2],
    pub glide: i64,
    pub went: i64,
    pub runs: Vec<Run>,
    pub last: [i64; 2],
}

impl Change {
    /// The change, checked: its runs few, its places and speeds inside the bounds a walk's are.
    pub fn load(self) -> R<Change> {
        if self.runs.len() > RUNS_MOST {
            return malformed(format!("{} runs; at most {RUNS_MOST}", self.runs.len()));
        }
        let level = |f: [i64; 2]| f.iter().all(|k| (-ONE..=ONE).contains(k));
        if !(0..=LATE_MOST).contains(&self.since)
            || !(0..=SPEED_MOST).contains(&self.glide)
            || !(0..=APART_MOST).contains(&self.went)
            || !level(self.facing)
            || !level(self.heads)
            || !level(self.last)
            || !in_bounds(self.from, self.from)
        {
            return malformed("a change that starts out of bounds");
        }
        let mut at = self.stands();
        for run in &self.runs {
            if !in_bounds(at, run.to)
                || !(1..=SPEED_MOST).contains(&run.speed)
                || !(0..=ROUND).contains(&run.stay)
                || !run.sees.is_none_or(level)
            {
                return malformed("a run out of bounds");
            }
            at = run.to;
        }
        Ok(self)
    }

    /// Where the glide ends.
    pub fn stands(&self) -> Vec3 {
        self.glided(GLIDE)
    }

    /// How far it has glided after `t` µs, in millionths of a µm: `v (t - t^2 / 2g)`.
    fn slid(&self, t: Micros) -> i128 {
        let [t, g] = [t.clamp(0, GLIDE), GLIDE].map(i128::from);
        i128::from(self.glide) * (2 * g * t - t * t) / (2 * g)
    }

    fn glided(&self, t: Micros) -> Vec3 {
        let (d, one) = (self.slid(t), i128::from(ONE));
        let along = |f: i64| div_round(d * i128::from(f), one * one);
        Vec3::new(
            self.from.x + along(self.heads[0]),
            self.from.y,
            self.from.z + along(self.heads[1]),
        )
    }

    fn gliding(&self) -> Micros {
        if self.glide > 0 { GLIDE } else { 0 }
    }

    /// Run `run` from `at`, facing `facing`.
    fn leg(at: Vec3, facing: [i64; 2], run: &Run) -> Leg {
        let way = Way::new(at, run.to, run.speed, [0, 0]);
        let to = if way.len == 0 { facing } else { way.facing(0) };
        let ahead = facing[0] * to[0] + facing[1] * to[1] >= 0;
        let turn = match (run.hurries, ahead) {
            _ if way.len == 0 => 0,
            (true, true) => HASTE,
            (true, false) => 2 * HASTE,
            (false, _) => TURN,
        };
        let first = if run.hurries { 0 } else { turn };
        Leg {
            turn,
            first,
            way,
            to,
        }
    }

    /// Where it still goes at world time `t`, in order: where its glide ends, while it glides (it goes between there and the
    /// end of its first run, never outside the corner the two make with where it was), and the ends of its runs
    /// that are not over. None once the change is over.
    pub fn ahead(&self, t: Micros) -> Vec<Vec3> {
        let (mut at, mut facing) = (self.stands(), self.facing);
        let mut over = self.since;
        let mut out = Vec::new();
        if t < over + self.gliding() {
            out.push(at);
        }
        for run in &self.runs {
            let leg = Change::leg(at, facing, run);
            over += leg.long() + run.stay;
            if t < over {
                out.push(run.to);
            }
            (at, facing) = (run.to, leg.to);
        }
        out
    }

    /// World time it is over, µs.
    pub fn until(&self) -> Micros {
        self.ends(self.runs.len()) + TURN
    }

    /// World time the last of its runs is over that ends facing somebody, µs: it waits for them till then.
    pub fn waits(&self) -> Option<Micros> {
        let last = self.runs.iter().rposition(|r| r.sees.is_some())?;
        Some(self.ends(last + 1))
    }

    /// World time the first `n` of its runs are over, µs.
    fn ends(&self, n: usize) -> Micros {
        let (mut at, mut facing) = (self.stands(), self.facing);
        let mut t = self.since;
        for run in &self.runs[..n] {
            let leg = Change::leg(at, facing, run);
            t += leg.long() + run.stay;
            (at, facing) = (run.to, leg.to);
        }
        t
    }

    /// Where it is at world time `t`, until the change is over. Before the change began it stands where it began: a
    /// copy that never had the older fields has nothing better.
    pub fn read(&self, t: Micros) -> Option<Reading> {
        let into = t - self.since;
        if into < 0 {
            return Some(still(self.from, self.facing, Doing::Stands, None));
        }
        let (mut now, on) = self.runs_at(into)?;
        let glides = into < self.gliding();
        // It walks on from one into the other: what it has gone is one sum.
        if glides || on {
            now.went += self.went + div_round(self.slid(into), i128::from(ONE));
        }
        Some(if glides { self.over(now, into) } else { now })
    }

    /// Where its runs alone have it `into` µs into the change, and whether that is on the way of the first, set out on
    /// at once.
    fn runs_at(&self, mut into: Micros) -> Option<(Reading, bool)> {
        let (mut at, mut facing) = (self.stands(), self.facing);
        for (k, run) in self.runs.iter().enumerate() {
            let leg = Change::leg(at, facing, run);
            if into < leg.long() {
                let on = k == 0 && run.hurries && into < leg.way.dur();
                return Some((leg.read(at, facing, run, into), on));
            }
            into -= leg.long();
            (at, facing) = (run.to, leg.to);
            if into < run.stay {
                let doing = run.sees.map_or(Doing::Stands, |_| Doing::Waits);
                return Some((still(at, facing, doing, run.sees), false));
            }
            into -= run.stay;
        }
        let doing = if facing == self.last {
            Doing::Stands
        } else {
            Doing::Turns
        };
        (into < TURN).then(|| {
            let now = turned(facing, self.last, smooth(into, TURN));
            (still(at, now, doing, None), false)
        })
    }

    /// `now`, as its runs alone have it `into` µs into the change, with what is left of the glide on top.
    fn over(&self, now: Reading, into: Micros) -> Reading {
        let (at, stands) = (self.glided(into), self.stands());
        let left = div_round(
            i128::from(GLIDE - into) * i128::from(self.glide),
            i128::from(GLIDE),
        );
        let v = [0, 1].map(|k| {
            i128::from(now.speed) * i128::from(now.heads[k])
                + i128::from(left) * i128::from(self.heads[k])
        });
        let speed = ((v[0] * v[0] + v[1] * v[1]).isqrt() / i128::from(ONE)) as i64;
        Reading {
            at: Vec3::new(
                now.at.x + at.x - stands.x,
                now.at.y,
                now.at.z + at.z - stands.z,
            ),
            heads: if speed > 0 { unit(v) } else { now.heads },
            speed,
            doing: if now.speed > 0 {
                now.doing
            } else {
                Doing::Walks
            },
            sees: None,
            ..now
        }
    }
}

fn point_value(p: Vec3) -> Value {
    Value::Array(vec![int(p.x), int(p.y), int(p.z)])
}

fn facing_value(f: [i64; 2]) -> Value {
    Value::Array(f.map(int).to_vec())
}

fn ints<const N: usize>(v: &Value) -> Option<[i64; N]> {
    let Value::Array(items) = v else { return None };
    let items: Vec<i64> = items.iter().map(as_int).collect::<Option<_>>()?;
    items.try_into().ok()
}

fn point_of(v: &Value) -> Option<Vec3> {
    let [x, y, z] = ints(v)?;
    Some(Vec3::new(x, y, z))
}

impl Walk {
    /// The walk as the thing's field [`F_ROAM`] stores it (the module's notes).
    pub fn to_value(&self) -> Value {
        let places = self.places.iter().map(|p| point_value(*p)).collect();
        Value::Map(BTreeMap::from([
            (1, Value::Array(places)),
            (2, int(self.speed)),
            (3, Value::Array(self.rest.map(int).to_vec())),
            (4, int(self.bow)),
            (5, Value::Uint(self.seed)),
            (6, Value::Uint(FORMULA)),
        ]))
    }

    /// The walk a field holds, or `None` when it is not one, or one of another formula. [`Walk::load`] checks it.
    pub fn read(v: &Value) -> Option<Walk> {
        let Value::Map(m) = v else { return None };
        if m.get(&6) != Some(&Value::Uint(FORMULA)) {
            return None;
        }
        let (Value::Array(places), Value::Uint(seed)) = (m.get(&1)?, m.get(&5)?) else {
            return None;
        };
        Some(Walk {
            places: places.iter().map(point_of).collect::<Option<_>>()?,
            speed: as_int(m.get(&2)?)?,
            rest: ints(m.get(&3)?)?,
            bow: as_int(m.get(&4)?)?,
            seed: *seed,
        })
    }
}

impl Run {
    fn to_value(self) -> Value {
        let mut row = vec![
            point_value(self.to),
            int(self.speed),
            int(self.stay),
            Value::Uint(u64::from(self.hurries)),
        ];
        row.extend(self.sees.map(facing_value));
        Value::Array(row)
    }

    fn read(v: &Value) -> Option<Run> {
        let Value::Array(row) = v else { return None };
        let (to, speed, stay, hurries, sees) = match row.as_slice() {
            [to, speed, stay, hurries] => (to, speed, stay, hurries, None),
            [to, speed, stay, hurries, sees] => (to, speed, stay, hurries, Some(ints(sees)?)),
            _ => return None,
        };
        Some(Run {
            to: point_of(to)?,
            speed: as_int(speed)?,
            stay: as_int(stay)?,
            hurries: as_int(hurries)? == 1,
            sees,
        })
    }
}

impl Change {
    /// The change as the thing's field [`F_ROAM_NOW`] stores it (the module's notes).
    pub fn to_value(&self) -> Value {
        let mut m = BTreeMap::from([
            (1, int(self.since)),
            (2, point_value(self.from)),
            (3, facing_value(self.facing)),
            (4, int(self.glide)),
            (5, int(self.went)),
            (
                6,
                Value::Array(self.runs.iter().map(|r| r.to_value()).collect()),
            ),
            (7, facing_value(self.last)),
        ]);
        if self.heads != self.facing {
            m.insert(9, facing_value(self.heads));
        }
        Value::Map(m)
    }

    /// The change a field holds, or `None` when it is not one. [`Change::load`] checks it.
    pub fn from_value(v: &Value) -> Option<Change> {
        let Value::Map(m) = v else { return None };
        let Value::Array(runs) = m.get(&6)? else {
            return None;
        };
        let facing = ints(m.get(&3)?)?;
        Some(Change {
            since: as_int(m.get(&1)?)?,
            from: point_of(m.get(&2)?)?,
            facing,
            heads: m.get(&9).map_or(Some(facing), ints)?,
            glide: as_int(m.get(&4)?)?,
            went: as_int(m.get(&5)?)?,
            runs: runs.iter().map(Run::read).collect::<Option<_>>()?,
            last: ints(m.get(&7)?)?,
        })
    }
}

/// A thing's walk and its last change, as its node's fields hold them: for reading where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved {
    pub roam: Roam,
    pub change: Option<Change>,
}

impl Moved {
    /// The walk in `fields`, or `None` when the thing has none that loads: it stands where it was placed. A change that
    /// does not load is none.
    pub fn of(fields: &BTreeMap<u64, Value>) -> Option<Moved> {
        Moved::read(fields.get(&F_ROAM)?, fields.get(&F_ROAM_NOW))
    }

    pub fn read(walk: &Value, change: Option<&Value>) -> Option<Moved> {
        Some(Moved {
            roam: Walk::read(walk)?.load().ok()?,
            change: change
                .and_then(Change::from_value)
                .and_then(|c| c.load().ok()),
        })
    }

    /// Where the thing is at world time `t`. The world's reads, a Soul's client and the page (`roamAt`) are this.
    pub fn at(&self, t: Micros) -> Reading {
        self.held(t).unwrap_or_else(|| self.roam.at(t))
    }

    fn held(&self, t: Micros) -> Option<Reading> {
        self.change.as_ref().and_then(|c| c.read(t))
    }

    /// Where it is at `count` times from `from` on, `step` µs apart: as [`Moved::at`], each round laid out once.
    pub fn window(&self, from: Micros, step: Micros, count: usize) -> Vec<Reading> {
        let mut round = self.roam.open(from);
        let mut t = from;
        let mut out = Vec::with_capacity(count.min(1024));
        for _ in 0..count {
            out.push(self.held(t).unwrap_or_else(|| {
                if !round.holds(t) {
                    round = self.roam.open(t);
                }
                round.read(t)
            }));
            t += step;
        }
        out
    }
}

/// Where a thing with the fields `fields`, placed at `placed` in its parent's frame, is at world time `t`, in that
/// frame: where its walk has it, or where it was placed when it has none.
pub fn place_at(fields: &BTreeMap<u64, Value>, placed: Vec3, t: Micros) -> Vec3 {
    Moved::of(fields).map_or(placed, |m| m.at(t).at)
}

#[cfg(test)]
#[path = "roam_tests.rs"]
mod tests;
