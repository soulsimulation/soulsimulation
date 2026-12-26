//! The choice of a walk's resting places (#10179), and the check of a walk whose ground was cut again. Candidates round the
//! home follow from the seed alone, so the same thing on the same ground chooses the same. A candidate is taken when the
//! thing may rest there and every way between it and each place taken before is free, as wide as ways bow.
//!
//! Both go a little a step ([`Choice::step`], [`Check::step`]): one step asks for no more than one short piece of a way, or
//! one straight way from where the thing is. Work in one step is bounded.

use replica::pose::Vec3;
use replica::roam::{self, PLACES_MOST, Walk, between, envelope, mix};

use super::{Ground, Still, Wants, dist, flat, off_line};

/// The farthest a way bows off the straight line, µm. Ground a grown body may stand on has no hole this narrow: every
/// hole in it is a thing's own width and that body's room on both sides.
pub const BOW: i64 = 300_000;
/// How many candidates a choice looks at.
pub const TRIES: i64 = 96;
/// The nearest two resting places are, µm.
const APART: i64 = 600_000;
/// How far the ground on a way may lie above or below the straight line between its ends, µm: the walk says the line's
/// height.
const EVEN: i64 = 250_000;
/// What a choice's hashes are for.
const TAG_X: u64 = 21;
const TAG_Z: u64 = 22;

/// A choice under way.
#[derive(Clone, Debug)]
pub struct Choice {
    seed: u64,
    home: [i64; 2],
    wants: Wants,
    stills: Vec<Still>,
    taken: Vec<[i64; 2]>,
    tried: i64,
    from: Vec3,
    places: Vec<Vec3>,
    /// The candidate whose ways to the places are being looked at, and how many of them are open.
    at: Option<(Vec3, usize, Option<Open>)>,
}

/// Every way between two places, whatever its bow: open ground or not, a piece at a time.
#[derive(Clone, Debug)]
struct Open {
    lines: [Vec<Vec3>; 3],
    line: usize,
    piece: usize,
    /// How far along the line the ground was walked.
    at: Vec3,
}

impl Open {
    fn new(a: Vec3, c: Vec3) -> Open {
        Open {
            lines: envelope(a, c, BOW),
            line: 0,
            piece: 1,
            at: a,
        }
    }

    fn step(&mut self, ground: &impl Ground) -> Option<bool> {
        let Some(line) = self.lines.get(self.line) else {
            return Some(true);
        };
        let Some(to) = line.get(self.piece) else {
            self.line += 1;
            self.piece = 1;
            self.at = line[0];
            return None;
        };
        let ends = ground.way(self.at, flat(*to));
        match ends.filter(|e| (e.y - to.y).abs() <= EVEN) {
            Some(e) => {
                self.at = e;
                self.piece += 1;
                None
            }
            None => Some(false),
        }
    }
}

impl Choice {
    /// A choice for a thing at home at `home`, standing at `now` on its walk's ground, among `stills`, with the resting
    /// places `taken` by others. The place it stands at is the first, so it need go through nothing to begin, unless
    /// somebody stands beside it: then every place is one it can go to straight, away from them.
    pub fn new(
        seed: u64,
        home: [i64; 2],
        now: Vec3,
        wants: Wants,
        stills: Vec<Still>,
        taken: Vec<[i64; 2]>,
    ) -> Choice {
        let crowded = stills.iter().any(|s| !clear_of(s, now, now, wants.half));
        Choice {
            seed: roam::seed(seed),
            home,
            wants,
            stills,
            taken,
            tried: 0,
            from: now,
            places: if crowded { Vec::new() } else { vec![now] },
            at: None,
        }
    }

    /// Looks a little further. The walk, once there are places enough or no more candidates; with one place it rests where
    /// it stands.
    pub fn step(&mut self, ground: &impl Ground) -> Option<Walk> {
        if let Some((p, with, open)) = &mut self.at {
            let free = match self.places.get(*with) {
                None => Some(true),
                Some(q) => match open.get_or_insert_with(|| Open::new(*q, *p)).step(ground) {
                    Some(true) => {
                        (*with, *open) = (*with + 1, None);
                        None
                    }
                    other => other,
                },
            };
            if let Some(free) = free {
                if free {
                    self.places.push(*p);
                }
                self.tried += 1;
                self.at = None;
            }
            return None;
        }
        if self.tried < TRIES && self.places.len() < PLACES_MOST {
            match self.candidate(ground) {
                Some(p) => self.at = Some((p, 0, None)),
                None => self.tried += 1,
            }
            return None;
        }
        let places = match self.places.is_empty() {
            true => vec![self.from],
            false => self.places.clone(),
        };
        Some(Walk {
            places,
            speed: self.wants.speed,
            rest: self.wants.rest,
            bow: BOW,
            seed: self.seed,
        })
    }

    /// How far apart places must be yet: far at first, so the walk goes all round its home, then as near as they may.
    fn apart(&self) -> i64 {
        let near = APART.max(2 * self.wants.speed).max(3 * self.wants.half);
        match 3 * self.tried / TRIES {
            0 => near.max(self.wants.within * 3 / 4),
            1 => near.max(self.wants.within / 2),
            _ => near,
        }
    }

    /// The next candidate, when it may rest there: its ways to the places are still to be looked at.
    fn candidate(&self, ground: &impl Ground) -> Option<Vec3> {
        let r = self.wants.within;
        let side = |tag| between(mix(self.seed, self.tried, 0, tag), -r, r);
        let p = [self.home[0] + side(TAG_X), self.home[1] + side(TAG_Z)];
        let apart = self.apart();
        let fits = dist(p, self.home) <= r
            && self.places.iter().all(|q| dist(flat(*q), p) >= apart)
            && self
                .taken
                .iter()
                .all(|q| dist(*q, p) >= APART.max(3 * self.wants.half));
        if !fits {
            return None;
        }
        let p = ground.rest(p)?;
        let half = self.wants.half;
        let clear = |a: Vec3| self.stills.iter().all(|s| clear_of(s, a, p, half));
        // Beside somebody it goes straight, and no nearer to them than it is.
        let begins = || {
            let away = |s: &Still| {
                let keeps = (s.room + half).min(dist(s.at, flat(self.from)));
                off_line(s.at, flat(self.from), flat(p)) >= keeps
            };
            self.stills.iter().all(away) && ground.way(self.from, flat(p)).is_some()
        };
        let free = clear(p)
            && self.places.iter().all(|q| clear(*q))
            && (self.places.first() == Some(&self.from) || begins());
        free.then_some(p)
    }
}

/// Whether all of a walk lies on open ground still, after the ground was cut again.
#[derive(Clone, Debug, Default)]
pub struct Check {
    /// The place looked at, and how many of its ways to the places before it are open.
    place: usize,
    with: usize,
    open: Option<Open>,
}

impl Check {
    /// Looks a little further: whether `walk` holds, once that is known.
    pub fn step(&mut self, walk: &Walk, ground: &impl Ground) -> Option<bool> {
        let Some(a) = walk.places.get(self.place) else {
            return Some(true);
        };
        let new = self.with == 0 && self.open.is_none();
        if new && ground.rest(flat(*a)).is_none() {
            return Some(false);
        }
        if self.with == self.place {
            (self.place, self.with) = (self.place + 1, 0);
            return None;
        }
        let c = walk.places[self.with];
        let open = self.open.get_or_insert_with(|| Open::new(*a, c));
        if !open.step(ground)? {
            return Some(false);
        }
        (self.with, self.open) = (self.with + 1, None);
        None
    }
}

/// Whether no way between `a` and `c` comes near `still`, for a thing `half` µm to each side.
fn clear_of(still: &Still, a: Vec3, c: Vec3, half: i64) -> bool {
    off_line(still.at, flat(a), flat(c)) > still.room + half + BOW
}

/// Whether `walk` has a way or a resting place near one of `stills`: it must be chosen again.
pub fn in_the_way(walk: &Walk, stills: &[Still], half: i64) -> bool {
    let p = &walk.places;
    stills.iter().any(|s| {
        p.iter()
            .enumerate()
            .any(|(i, a)| p[..=i].iter().any(|c| !clear_of(s, *a, *c, half)))
    })
}
