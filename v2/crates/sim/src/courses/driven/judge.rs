//! The search as it was before it went over blocks (#4932), kept as the judge of the one that is used: slow, and right
//! about every way it finds. Only the tests have it.

#![allow(dead_code)]

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, VecDeque};

use super::*;

/// The guide's squares, µm a side, and how many of them it reads and how many poses it tries before it gives up.
const SQUARE: i64 = 500_000;
const SQUARES_MOST: usize = 1_500_000;
const TRIES_MOST: usize = 6_000;

/// One of the guide's squares, and the same with what is to be read next: the least the whole way can be, how far it is.
type Square = (i64, i64);
type Next = Reverse<(i64, i64, Square)>;

/// The squares next to a square.
const ROUND: [Square; 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];

/// How many squares the guide may still read: in all, and before the search lets others have their turn.
struct May {
    left: usize,
    now: usize,
}

/// What the guide says of a square: that; that there is no way there, or none within what it may read; or that it has to
/// read on first, in the next slice.
enum Read<T> {
    Is(T),
    No,
    Later,
}

/// How far each square of the ground about a point is from it, the way the thing's middle can go: read from the point
/// toward where it is asked for, and no farther.
struct Guide {
    to: Xz,
    toward: (i64, i64),
    open: BinaryHeap<Next>,
    best: BTreeMap<Square, i64>,
    done: BTreeMap<Square, i64>,
    /// Whether a square is free, asked once.
    free: BTreeMap<Square, bool>,
}

/// The least way between two squares, all of them free: straight and across.
fn least(a: (i64, i64), b: (i64, i64)) -> i64 {
    let [x, z] = [(a.0 - b.0).abs(), (a.1 - b.1).abs()];
    let (most, least) = (x.max(z), x.min(z));
    (most - least) * 1000 + least * 1414
}

/// How many squares away the nearest one with room for a round as wide as the thing may be from where the thing stands.
fn beyond(make: &Make) -> i64 {
    make.half[0] / SQUARE + 1
}

/// The squares within `n` of one, itself left out, the nearest first.
fn within(n: i64) -> Vec<Square> {
    let mut out: Vec<Square> = (-n..=n)
        .flat_map(|x| (-n..=n).map(move |z| (x, z)))
        .filter(|s| *s != (0, 0))
        .collect();
    out.sort_by_key(|s| (least((0, 0), *s), *s));
    out
}

impl Guide {
    fn new(to: Xz, toward: Xz) -> Guide {
        let mut g = Guide {
            to,
            toward: (0, 0),
            open: BinaryHeap::new(),
            best: BTreeMap::from([((0, 0), 0)]),
            done: BTreeMap::new(),
            free: BTreeMap::new(),
        };
        g.toward = g.square(toward);
        g.open.push(Reverse((least((0, 0), g.toward), 0, (0, 0))));
        g
    }

    fn square(&self, p: Xz) -> (i64, i64) {
        let k = |i: usize| (p[i] - self.to[i] + SQUARE / 2).div_euclid(SQUARE);
        (k(0), k(1))
    }

    fn middle(&self, s: (i64, i64)) -> Xz {
        [self.to[0] + s.0 * SQUARE, self.to[1] + s.1 * SQUARE]
    }

    /// Whether a round as wide as the thing has room at square `s`: it goes along its length, so its width is what its
    /// way needs, however short it is.
    fn free(&mut self, ground: &Ground, make: &Make, s: (i64, i64)) -> bool {
        if let Some(f) = self.free.get(&s) {
            return *f;
        }
        let m = self.middle(s);
        let round = make.half[0] - COVERS;
        let ring = [
            [0, 1],
            [1, 0],
            [0, -1],
            [-1, 0],
            [1, 1],
            [1, -1],
            [-1, 1],
            [-1, -1],
        ];
        let least = make.half[0];
        let free = ground.open(m)
            && (ground.about.iter()).all(|(q, r)| len([m[0] - q[0], m[1] - q[1]]) >= r + least)
            && (round <= 0
                || ring.iter().all(|d| {
                    let r = if d[0] != 0 && d[1] != 0 {
                        round * 7 / 10
                    } else {
                        round
                    };
                    ground.open([m[0] + d[0] * r, m[1] + d[1] * r])
                }));
        self.free.insert(s, free);
        free
    }

    /// Reads on until square `s` is reached: how far it is, in thousandths of a square's side.
    fn far(&mut self, ground: &Ground, make: &Make, s: Square, may: &mut May) -> Read<i64> {
        loop {
            if let Some(d) = self.done.get(&s) {
                return Read::Is(*d);
            }
            let Some(&Reverse((_, g, at))) = self.open.peek() else {
                return Read::No;
            };
            if self.done.contains_key(&at) {
                self.open.pop();
                continue;
            }
            if may.left == 0 {
                return Read::No;
            }
            if may.now == 0 {
                return Read::Later;
            }
            may.left -= 1;
            may.now -= 1;
            self.open.pop();
            self.done.insert(at, g);
            // Beside a wall a thing has room as it is turned there and a round has none: from such a point it is read on
            // from the nearest squares that have.
            let wide = at == (0, 0) && !self.free(ground, make, at);
            let round = if wide {
                within(beyond(make))
            } else {
                ROUND.to_vec()
            };
            for (x, z) in round {
                let next = (at.0 + x, at.1 + z);
                let g = g + least((0, 0), (x, z));
                if self.done.contains_key(&next)
                    || self.best.get(&next).is_some_and(|b| *b <= g)
                    || !self.free(ground, make, next)
                {
                    continue;
                }
                self.best.insert(next, g);
                self.open
                    .push(Reverse((g + least(next, self.toward), g, next)));
            }
        }
    }

    /// How far `p` is, µm, by its square or the nearest one beside it that is reached, and that square.
    fn at(&mut self, ground: &Ground, make: &Make, p: Xz, may: &mut May) -> Read<(i64, Square)> {
        let s = self.square(p);
        // A pose with room can lie on a square whose middle has none, or where a round as wide as the thing has none.
        for (x, z) in [(0, 0)].into_iter().chain(within(beyond(make))) {
            let s = (s.0 + x, s.1 + z);
            if s != (0, 0) && !self.free(ground, make, s) {
                continue;
            }
            match self.far(ground, make, s, may) {
                Read::Is(d) => {
                    let m = self.middle(s);
                    return Read::Is((d * (SQUARE / 1000) + len([p[0] - m[0], p[1] - m[1]]), s));
                }
                Read::Later => return Read::Later,
                Read::No => {}
            }
        }
        Read::No
    }

    /// The points down the way from square `s`, 4, 8, 16, 32 and 64 m on, the last first.
    fn ahead(&self, mut s: (i64, i64)) -> Vec<Xz> {
        let mut out = Vec::new();
        let mut gone = 0;
        let mut next = 4_000_000 / SQUARE;
        while let Some(d) = self.done.get(&s) {
            if gone == next {
                out.push(self.middle(s));
                next *= 2;
            }
            if next * SQUARE > 64_000_000 {
                break;
            }
            let down = ROUND
                .iter()
                .map(|(x, z)| (s.0 + x, s.1 + z))
                .filter_map(|n| Some((*self.done.get(&n)?, n)))
                .min();
            match down {
                Some((n, at)) if n < *d => s = at,
                _ => break,
            }
            gone += 1;
        }
        out.reverse();
        out
    }
}

/// A pose a way was tried from: where, how it came there, and how far it has come.
struct Tried {
    pose: Pose,
    from: Option<(usize, Vec<Pose>)>,
    gone: i64,
    back: bool,
}

/// A step from a pose tried, by its number: the poses on, how far it had come with what turning round costs, and whether
/// it goes backward.
type Step = (usize, Vec<Pose>, i64, bool);

/// The search for a way, in slices ([`Seek::go`]).
pub struct Seek {
    pub ground: Ground,
    pub make: Make,
    from: Pose,
    to: Xz,
    guide: Guide,
    may: May,
    tried: Vec<Tried>,
    /// Steps there is room for, in the order they were found, until the guide has said how far their ends are.
    new: VecDeque<Step>,
    open: BinaryHeap<Reverse<(i64, usize)>>,
    been: BTreeMap<(i64, i64, i64), i64>,
    tries: usize,
    /// Set once no way to the point asked for was found: the search is for the nearest place, and this says so.
    short: bool,
    /// Set once it was not for want of room that nothing was found, but because one search may read and try no more.
    cut: bool,
    nearest: Option<(i64, Xz)>,
    /// The ground read from where the thing stands, once nothing is left to try, and what may be read of it.
    out: Option<(Guide, May)>,
}

/// How many squares a slice of the search reads at most for each of its poses.
const SQUARES_A_POSE: usize = 128;

impl Seek {
    /// The same, giving up after `tries` poses.
    pub fn at_most(self, tries: usize) -> Seek {
        Seek { tries, ..self }
    }

    pub fn new(ground: Ground, make: Make, from: Pose, to: Xz) -> Seek {
        let mut s = Seek {
            guide: Guide::new(to, from.at),
            ground,
            make,
            from,
            to,
            may: May {
                left: SQUARES_MOST,
                now: 0,
            },
            tried: Vec::new(),
            new: VecDeque::new(),
            open: BinaryHeap::new(),
            been: BTreeMap::new(),
            tries: TRIES_MOST,
            short: false,
            cut: false,
            nearest: None,
            out: None,
        };
        s.tried.push(Tried {
            pose: from,
            from: None,
            gone: 0,
            back: false,
        });
        s.open.push(Reverse((0, 0)));
        s
    }

    /// Goes on by `slice` poses at most, and by [`SQUARES_A_POSE`] squares of the ground for each: what it came to, once
    /// that is known. Where a slice ends changes nothing of what is found.
    pub fn go(&mut self, slice: usize) -> Option<Found> {
        let mut now = slice * SQUARES_A_POSE;
        for _ in 0..slice {
            if self.out.is_some() {
                return self.ended(now);
            }
            self.may.now = now;
            while let Some(new) = self.new.pop_front() {
                if let Err(new) = self.step(new) {
                    self.new.push_front(new);
                    return None;
                }
            }
            let next = self.open.pop().filter(|_| self.tries > 0);
            let Some(Reverse((rest, k))) = next else {
                return self.ended(self.may.now);
            };
            let pose = self.tried[k].pose;
            let way = if self.there(pose) {
                Some(self.way(k, Vec::new()))
            } else {
                let read = (self.guide).at(&self.ground, &self.make, pose.at, &mut self.may);
                match read {
                    Read::Is((far, square)) => self.onward(k, far, square),
                    Read::No => None,
                    Read::Later => {
                        self.open.push(Reverse((rest, k)));
                        return None;
                    }
                }
            };
            self.tries -= 1;
            if let Some(way) = way {
                return Some(if self.short {
                    self.none(way.last().map(|p| p.at))
                } else {
                    Found::Way(way)
                });
            }
            now = self.may.now;
        }
        None
    }

    /// Nothing left to try. The first time it is searched again for the nearest place to the point asked for that is
    /// joined to where the thing stands; that failing too, for the nearest pose the way was tried from. It reads `now`
    /// squares at most before it goes on in the next slice.
    fn ended(&mut self, now: usize) -> Option<Found> {
        let tried = self.nearest.map(|(_, at)| at);
        self.cut |= self.tries == 0 || self.may.left == 0;
        if self.short {
            return Some(self.none(tried));
        }
        // From where it stands, square by square toward the point, as far as it goes.
        let (out, may) = self.out.get_or_insert_with(|| {
            let left = SQUARES_MOST / 8;
            (Guide::new(self.from.at, self.to), May { left, now })
        });
        may.now = now;
        let aim = out.toward;
        if let Read::Later = out.far(&self.ground, &self.make, aim, may) {
            return None;
        }
        self.cut |= may.left == 0;
        let near = out
            .done
            .keys()
            .min_by_key(|s| (least(**s, aim), **s))
            .copied();
        let near = near.filter(|s| *s != (0, 0)).map(|s| out.middle(s));
        let Some(near) = near.or(tried) else {
            return Some(self.none(None));
        };
        let cut = self.cut;
        *self = Seek::new(self.ground.clone(), self.make.clone(), self.from, near);
        (self.short, self.cut) = (true, cut);
        self.tries = TRIES_MOST / 4;
        None
    }

    fn none(&self, near: Option<Xz>) -> Found {
        if self.cut {
            Found::Unsure(near)
        } else {
            Found::None(near)
        }
    }

    /// Whether the thing standing at `p` has come to the point asked for. The nearest place is only named: it lies
    /// beside what is in the way, where the middle of a long thing may never come, so its own length from there will do.
    fn there(&self, p: Pose) -> bool {
        let near = if self.short { self.make.reach() } else { 0 };
        len([p.at[0] - self.to[0], p.at[1] - self.to[1]]) <= near + SQUARE / 2
    }

    /// Tries on from pose `k`, which is `far` from the point by the guide's `square`: the whole way, when one step from
    /// it ends there.
    fn onward(&mut self, k: usize, far: i64, square: Square) -> Option<Vec<Pose>> {
        let (pose, gone, back) = (self.tried[k].pose, self.tried[k].gone, self.tried[k].back);
        if self.nearest.is_none_or(|(d, _)| far < d) && k > 0 {
            self.nearest = Some((far, pose.at));
        }
        // Straight to the point, turning toward it first; then to places down the guide's way, the farthest first: one
        // that is reached makes the nearer ones needless.
        let mut aims = vec![self.to];
        aims.extend(self.guide.ahead(square));
        for (n, aim) in aims.into_iter().enumerate() {
            let Some(line) = self.toward(pose, aim) else {
                continue;
            };
            if self.goes(pose, &line) {
                if n == 0 {
                    return Some(self.way(k, line));
                }
                self.new.push_back((k, line, gone, false));
                break;
            }
        }
        // A bend either way and a short straight, onward and back.
        for backward in [false, true] {
            for side in [0, -1, 1] {
                let line = self.piece(pose, side, backward);
                if self.goes(pose, &line) {
                    let turned = if backward == back { 0 } else { 2_000_000 };
                    self.new.push_back((k, line, gone + turned, backward));
                }
            }
        }
        None
    }

    /// Whether the thing has room all along `line` from pose `from`. Every pose is read, those far apart first: a long
    /// line that is walled is so found out with few of them.
    fn goes(&self, from: Pose, line: &[Pose]) -> bool {
        let ends = std::iter::once(&from).chain(line).zip(line);
        let poses: Vec<Pose> = ends.flat_map(|(a, b)| self.make.between(*a, *b)).collect();
        [(16, 16), (4, 16), (1, 4)].into_iter().all(|(by, read)| {
            let mut some = (0..poses.len()).step_by(by);
            some.all(|k| (by < read && k % read == 0) || self.ground.clear(&self.make, poses[k]))
        })
    }

    /// Notes a step from pose `k` along `line`, unless its end was come to as cheaply before or is on no way; given back
    /// while the guide has not read that far.
    fn step(&mut self, (k, line, gone, back): Step) -> Result<(), Step> {
        let Some(&end) = line.last() else {
            return Ok(());
        };
        let mut at = self.tried[k].pose.at;
        let mut far = 0;
        for p in &line {
            far += len([p.at[0] - at[0], p.at[1] - at[1]]);
            at = p.at;
        }
        // Backward costs three times its way: a driver goes back only where it must.
        let come = gone + if back { 3 * far } else { far };
        let cell = |v: i64| v.div_euclid(SQUARE / 2);
        let key = (
            cell(end.at[0]),
            cell(end.at[1]),
            end.yaw.rem_euclid(360_000) / 15_000,
        );
        if self.been.get(&key).is_some_and(|g| *g <= come) {
            return Ok(());
        }
        let read = (self.guide).at(&self.ground, &self.make, end.at, &mut self.may);
        let rest = match read {
            Read::Is((rest, _)) => rest,
            Read::No => return Ok(()),
            Read::Later => return Err((k, line, gone, back)),
        };
        self.been.insert(key, come);
        self.tried.push(Tried {
            pose: end,
            from: Some((k, line)),
            gone: come,
            back,
        });
        self.open.push(Reverse((come + rest, self.tried.len() - 1)));
        Ok(())
    }

    /// The poses to pose `k`, and `last` on from there.
    fn way(&self, mut k: usize, last: Vec<Pose>) -> Vec<Pose> {
        let mut lines = vec![&last];
        while let Some((from, line)) = &self.tried[k].from {
            lines.push(line);
            k = *from;
        }
        let mut out = vec![self.from];
        out.extend(lines.into_iter().rev().flatten().copied());
        out
    }

    /// `pose` turned by `by` on its turning circle, going forward (or back).
    fn turned(&self, pose: Pose, by: i64, backward: bool) -> Pose {
        let yaw = (pose.yaw + by).rem_euclid(360_000);
        let ([a, _], [b, _]) = (axes(pose.yaw), axes(yaw));
        // Forward with the yaw growing it circles a point off its own +x; else one off its -x.
        let r = if (by > 0) != backward {
            self.make.turn
        } else {
            -self.make.turn
        };
        let on = |k: usize| ((i128::from(a[k] - b[k]) * i128::from(r)) >> 20) as i64;
        Pose {
            at: [pose.at[0] + on(0), pose.at[1] + on(1)],
            yaw,
        }
    }

    /// One step of the search: a bend to a side (or straight on, `side` 0), forward or back.
    fn piece(&self, pose: Pose, side: i64, backward: bool) -> Vec<Pose> {
        if side == 0 {
            let far = (self.make.turn * 2 / 5).max(SQUARE);
            let far = if backward { -far } else { far };
            return vec![Pose {
                at: put(pose.at, axes(pose.yaw), [0, far]),
                yaw: pose.yaw,
            }];
        }
        let half = self.turned(pose, side * PIECE, backward);
        vec![half, self.turned(pose, side * 2 * PIECE, backward)]
    }

    /// The bend from `pose` that brings its front to face `aim`, and the straight there; `None` for a point inside its
    /// turning circle.
    fn toward(&self, pose: Pose, aim: Xz) -> Option<Vec<Pose>> {
        // Which side the point lies of the front, seen from pose `p`: +, its own +x; 0, straight on.
        let side = |p: Pose| {
            let [right, ahead] = axes(p.yaw);
            let d = [aim[0] - p.at[0], aim[1] - p.at[1]];
            let dot =
                |a: Xz| i128::from(a[0]) * i128::from(d[0]) + i128::from(a[1]) * i128::from(d[1]);
            (dot(right), dot(ahead))
        };
        let (off, on) = side(pose);
        let mut line = Vec::new();
        let mut end = pose;
        // Off by less than a thousandth of the way it is straight on.
        if on <= 0 || off.abs() * 1000 > on {
            let to = if off >= 0 { 1 } else { -1 };
            let past = |by: i64| {
                let (off, on) = side(self.turned(pose, to * by, false));
                off * i128::from(to) <= 0 && on > 0
            };
            let mut hi = (1..=32).map(|k| k * PIECE).find(|by| past(*by))?;
            let mut lo = hi - PIECE;
            line.extend(
                (1..)
                    .map(|k| k * PIECE)
                    .take_while(|by| *by <= lo)
                    .map(|by| self.turned(pose, to * by, false)),
            );
            while hi - lo > 1 {
                let mid = (lo + hi) / 2;
                if past(mid) { hi = mid } else { lo = mid }
            }
            end = self.turned(pose, to * hi, false);
            line.push(end);
        }
        if end.at != aim {
            line.push(Pose {
                at: aim,
                yaw: end.yaw,
            });
        }
        Some(line)
    }
}

