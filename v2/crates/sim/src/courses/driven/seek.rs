//! The search for a driven thing's way (#4932), in slices off the clock.
//!
//! First whether the ground joins the point to where the thing stands at all, over [`Blocks`], from both ends in turns:
//! the end that is shut in runs out first, and that proves that there is no way. Then a line over the free blocks, drawn
//! taut and out of the corners by as much as the thing's turning circle takes; and along it the thing's own way, with its
//! bends and its backing, each pose of it judged whole, and at last each as its course goes. A place on the line where it
//! does not come through is taken out and the next line tried, [`LINES`] in all: after those nothing is proven, and it is
//! said so, with the nearest place to the point that a way was found to ([`Seek::notes`]).
//!
//! What was read of the ground is kept for as long as the search goes on, from line to line and from place to place
//! ([`Seek::elsewhere`]): the ground is that of the moment the search was asked for, whoever and whatever moves is asked
//! about pose by pose, and the next search reads anew.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};
use std::sync::Arc;

use super::blocks::{Block, Blocks, Front, Is, LEAST, WIDE, bounds, middle, nearest_in, on_line};
use super::*;

/// How many blocks are judged, and how many poses a way is tried from, before the search gives up.
const BLOCKS_MOST: usize = 1_000_000;
const TRIES_MOST: usize = 6_000;
/// How many lines are tried.
const LINES: usize = 3;
/// How many poses are tried on a line without coming on by half a metre before the next is.
const STUCK: usize = 400;
/// And after how many it ends beside a place it may stand elsewhere near ([`Allows`]), so close to it, µm.
const SOON: usize = 40;
const CLOSE: i64 = 1_000_000;
/// How many blocks a slice judges at most for each of its poses.
pub(super) const BLOCKS_A_POSE: usize = 128;
/// And from how many it goes on, all of them read already.
const STEPS_A_POSE: usize = 64;
/// How many of the poses tried nearest to the point are asked at most for one that the thing comes to as it goes.
const NEAREST: usize = 8;
/// How much what is left of a way counts, in hundredths of what is gone: twice as much, so the search goes on rather
/// than about, and a way may be a little longer than the shortest.
const ON: i64 = 200;
/// For how many poses the ground is asked at most.
const ASKS_MOST: usize = 100_000;
/// How often a block is quartered at most where the nearest place is looked for: to half a metre.
const NAMED: u8 = 4;
/// How far off a place is at most that a way is laid straight to in one step, µm.
const AIM: i64 = 64_000_000;
/// How far a bend may lead off the line that the tightest one gives, µm, for the thing to go through it faster.
const STRAYS: i64 = 1_000_000;
/// How long a piece of such a bend is, µm.
const BENDS: i64 = 2_000_000;
/// The squares by which it is kept where the ground ends near them, µm a side.
const EASY: i64 = 4_000_000;

/// A pose a way was tried from: where, how it came there, how far it has come, and the point of the line it goes toward.
struct Tried {
    pose: Pose,
    from: Option<(usize, Vec<Pose>)>,
    gone: i64,
    back: bool,
    next: usize,
}

/// Whether the ground joins the point to where the thing stands: read from both, a block each in turns.
struct Joined {
    here: Front,
    there: Front,
    /// The blocks the thing's middle can be in as it sets off, and as it comes to the point.
    starts: BTreeSet<Block>,
    ends: BTreeSet<Block>,
    turn: bool,
}

/// Which ground nearest to the point is joined to where the thing stands: that about the point is read outward, and each
/// part of it that is free is asked.
struct Near {
    here: Front,
    starts: BTreeSet<Block>,
    /// All that the thing can come to has been read.
    all: bool,
    out: BinaryHeap<Reverse<(i64, Block)>>,
    seen: BTreeSet<Block>,
    /// Blocks that are joined to the point or to one asked before, and not to the thing.
    shut: BTreeSet<Block>,
    asked: Option<(Block, Front)>,
    turn: bool,
}

/// The line the way is searched along: its points, and how far it is from each to the end.
struct Line {
    at: Vec<Xz>,
    left: Vec<i64>,
}

enum Stage {
    Joined(Joined),
    Near(Near),
    Way(Line),
}

/// Where else than at the point a thing may come to stand ([`Search::near`]): how far from the place asked for, µm, and
/// what stands or comes to stand about there.
#[derive(Clone)]
pub(super) struct Allows {
    pub asked: Xz,
    pub far: i64,
    pub kept: Arc<[Parked]>,
}

/// The lines where the ground ends about some square of it.
type Ends = Arc<Vec<[Xz; 2]>>;
/// By square of [`EASY`]: those within the thing's reach of it, and whether its middle is ground.
type Easy = BTreeMap<(i64, i64), (Ends, bool)>;

/// The search for a way, in slices ([`Seek::go`]).
pub struct Seek {
    pub ground: Ground,
    pub make: Make,
    from: Pose,
    to: Xz,
    /// The point asked for: `to` is another once no way there is proven.
    point: Xz,
    pub(super) blocks: Blocks,
    /// How far from its origin the thing asks for ground at most, its riders' steps off it among it, µm.
    far: i64,
    /// Where the ground ends.
    easy: Easy,
    stage: Stage,
    tried: Vec<Tried>,
    open: BinaryHeap<Reverse<(i64, usize)>>,
    been: BTreeMap<(i64, i64, i64), i64>,
    /// How many poses may still be tried, how many blocks judged in all, and how many were tried without coming on.
    pub(super) tries: usize,
    pub(super) most: usize,
    since: usize,
    lines: usize,
    /// For how many poses the ground was asked, and for how many it may be.
    asked: usize,
    asks: usize,
    /// Set once no way to the point asked for is proven: the search is for the nearest place, and this says so.
    short: bool,
    /// Set once nothing more can be proven.
    cut: bool,
    /// The place nearest to the point that a way was found to along the lines tried before, nearer than where the thing
    /// stands: how far from the point it is, and where.
    nearest: Option<(i64, Xz)>,
    /// The pose tried along this line with the least way left: how much, where, and the point of the line it goes toward.
    came: Option<(i64, Xz, usize)>,
    /// Where else it may end, if anywhere; and the first pose tried along this line that is so close to the point.
    pub(super) allows: Option<Allows>,
    close: Option<usize>,
}

impl Seek {
    pub fn new(ground: Ground, make: Make, from: Pose, to: Xz) -> Seek {
        let blocks = Blocks::new(&make);
        Seek::over((ground, blocks, BTreeMap::new()), make, from, to)
    }

    /// The search for a way from the same place to the point `to`: all that was read of the ground stays read.
    pub(super) fn elsewhere(&mut self, to: Xz) {
        let blocks = std::mem::replace(&mut self.blocks, Blocks::new(&self.make));
        let known = (
            self.ground.clone(),
            blocks.untouched(),
            std::mem::take(&mut self.easy),
        );
        let allows = self.allows.take();
        *self = Seek::over(known, self.make.clone(), self.from, to);
        self.allows = allows;
    }

    /// The same, `blocks` and `easy` being what is known of the ground.
    fn over(
        (ground, mut blocks, easy): (Ground, Blocks, Easy),
        make: Make,
        from: Pose,
        to: Xz,
    ) -> Seek {
        let stage = Stage::Joined(Joined::new(&mut blocks, &ground, &make, from, to));
        let stands = make.stands.iter().map(|s| len(*s)).max();
        Seek {
            far: make.reach().max(stands.unwrap_or(0)) + 2_000,
            ground,
            make,
            from,
            to,
            point: to,
            blocks,
            easy,
            stage,
            tried: Vec::new(),
            open: BinaryHeap::new(),
            been: BTreeMap::new(),
            tries: TRIES_MOST,
            most: BLOCKS_MOST,
            since: 0,
            lines: 0,
            asked: 0,
            asks: ASKS_MOST,
            short: false,
            cut: false,
            nearest: None,
            came: None,
            allows: None,
            close: None,
        }
    }

    /// Goes on by `slice` poses at most, and by [`BLOCKS_A_POSE`] blocks of the ground for each, or over
    /// [`STEPS_A_POSE`] of those read before: what it came to, once that is known. Where a slice ends changes nothing of
    /// what is found.
    pub fn go(&mut self, slice: usize) -> Option<Found> {
        let most = self.blocks.read + slice * BLOCKS_A_POSE;
        let (mut poses, mut steps) = (slice, slice * STEPS_A_POSE);
        while self.blocks.read < most && poses > 0 && steps > 0 {
            if self.blocks.read >= self.most {
                self.cut |= !self.short;
                return Some(self.none());
            }
            let found = if let Stage::Way(_) = self.stage {
                poses -= 1;
                self.tries_on()
            } else {
                steps -= 1;
                self.reads_on()
            };
            if found.is_some() {
                return found;
            }
        }
        None
    }

    /// The same, that gives up once it has asked for `most` poses, or judged [`BLOCKS_A_POSE`] blocks for each.
    pub(super) fn within(mut self, most: usize) -> Seek {
        self.asks = most.min(ASKS_MOST);
        self.most = (most * BLOCKS_A_POSE).min(BLOCKS_MOST);
        self
    }

    /// For how many poses the ground was asked, and the blocks judged, as so many poses.
    pub(super) fn spent(&self) -> usize {
        self.asked + self.blocks.read / BLOCKS_A_POSE
    }

    /// For how many poses the ground was asked.
    #[cfg(test)]
    pub(super) fn asked(&self) -> usize {
        self.asked
    }

    /// What it was asked till now for something else counts no more.
    pub(super) fn afresh(&mut self) {
        self.asked = 0;
    }

    /// No way, and the nearest place one was found to: where the thing stands, if none is nearer to the point; none if it
    /// was not tried from there at all.
    fn none(&mut self) -> Found {
        self.notes();
        let near = self.nearest.map(|n| n.1);
        self.told(near.or((self.lines > 0).then_some(self.from.at)))
    }

    fn told(&self, near: Option<Xz>) -> Found {
        if self.cut {
            Found::Unsure(near)
        } else {
            Found::None(near)
        }
    }

    /// What is known by now, for whoever waits no longer.
    pub(super) fn so_far(&mut self) -> Found {
        self.cut = true;
        self.none()
    }

    /// Whether whoever steps off it has room beside it at `p`, also where that is so near the place it set off from that
    /// its way was not asked for it.
    pub(super) fn lets_off(&mut self, p: Pose) -> bool {
        let (ground, blocks, axes) = (&self.ground, &mut self.blocks, axes(p.yaw));
        let mut stands = self.make.stands.iter();
        stands.all(|&s| blocks.open(ground, put(p.at, axes, s)))
    }

    /// Notes which of the poses tried along this line is nearest to the point, if it is nearer than where the thing stands
    /// and than the nearest before: one that it comes to as its course goes, with room for its riders to step off.
    fn notes(&mut self) {
        let off = |p: Xz| len([p[0] - self.point[0], p[1] - self.point[1]]);
        let least = (self.nearest).map_or(off(self.from.at) - SQUARE, |(by, _)| by);
        let tried = self.tried.iter().enumerate();
        let mut near: Vec<(i64, usize)> = tried
            .map(|(k, t)| (off(t.pose.at), k))
            .filter(|(by, _)| *by < least)
            .collect();
        near.sort_unstable();
        let mut most = NEAREST;
        for (by, k) in near {
            let pose = self.tried[k].pose;
            if most == 0 {
                break;
            }
            if !self.lets_off(pose) {
                continue;
            }
            most -= 1;
            let way = self.way(k, Vec::new());
            if self.slips(&way).is_none() {
                self.nearest = Some((by, pose.at));
                break;
            }
        }
        self.tried.clear();
    }

    /// Reads one block on.
    fn reads_on(&mut self) -> Option<Found> {
        let (blocks, ground) = (&mut self.blocks, &self.ground);
        match &mut self.stage {
            Stage::Way(_) => None,
            Stage::Joined(j) => {
                j.turn = !j.turn;
                let (front, aims) = if j.turn {
                    (&mut j.there, &j.starts)
                } else {
                    (&mut j.here, &j.ends)
                };
                match front.on(blocks, ground) {
                    Some(b) if aims.contains(&b) => {
                        let mut path = front.back(b);
                        if !j.turn {
                            path.reverse();
                        }
                        self.along(&path);
                        None
                    }
                    Some(_) => None,
                    // No other line, the places taken out being shut: that is no proof.
                    None if blocks.plugged() => {
                        self.cut |= !self.short;
                        Some(self.none())
                    }
                    None => {
                        let all = !j.turn;
                        let here = std::mem::replace(&mut j.here, Front::new([], self.to, self.to));
                        let (first, _) = blocks.find(ground, self.to);
                        self.stage = Stage::Near(Near {
                            here,
                            starts: std::mem::take(&mut j.starts),
                            all,
                            out: BinaryHeap::from([Reverse((0, first))]),
                            seen: BTreeSet::from([first]),
                            shut: std::mem::take(&mut j.there.done),
                            asked: None,
                            turn: false,
                        });
                        None
                    }
                }
            }
            Stage::Near(n) => {
                let near = n.on(blocks, ground, self.from.at, self.to)?;
                let Some(b) = near else {
                    return Some(self.told(None));
                };
                // Its middle, for a small one; else half a metre inside it.
                let [lo, hi] = bounds(b);
                let within = ((hi[0] - lo[0]) / 2).min(SQUARE);
                self.to = [0, 1].map(|k| self.to[k].clamp(lo[k] + within, hi[k] - within));
                self.short = true;
                self.tries = self.tries.min(TRIES_MOST / 4);
                let joined = Joined::new(blocks, ground, &self.make, self.from, self.to);
                self.stage = Stage::Joined(joined);
                None
            }
        }
    }

    /// The line along `path`, and the search for a way along it.
    fn along(&mut self, path: &[Block]) {
        let (blocks, ground) = (&mut self.blocks, &self.ground);
        let mut at = vec![self.make.mid(self.from)];
        for w in path.windows(2) {
            let ([a, b], [c, d]) = (bounds(w[0]), bounds(w[1]));
            at.push([0, 1].map(|k| (a[k].max(c[k]) + b[k].min(d[k])) / 2));
        }
        at.push(self.to);
        // How small the blocks are from each point to the next: a straight line may go over none smaller than those it
        // comes in the place of, so it is not drawn through a gap that the path went round.
        let mut deep: Vec<u8> = path.iter().map(|b| b.0.max(WIDE)).collect();
        // Taut, from the one end and then from the other: on from each point to a far one that is seen from there, looked
        // for twice as far each time and then between the last seen and the first not seen. So few long looks are taken.
        for _ in 0..2 {
            let last = at.len() - 1;
            let (mut taut, mut k) = (vec![at[0]], 0);
            let mut over = Vec::new();
            let worst = |k: usize, to: usize| deep[k..to].iter().copied().max().unwrap_or(WIDE);
            while k < last {
                let (mut seen, mut by) = (k + 1, 2);
                let mut past = loop {
                    let to = (k + by).min(last);
                    if to == seen {
                        break to + 1;
                    }
                    if !blocks.sees_over(ground, at[k], at[to], worst(k, to)) {
                        break to;
                    }
                    (seen, by) = (to, by * 2);
                };
                while past - seen > 1 {
                    let mid = (seen + past) / 2;
                    if blocks.sees_over(ground, at[k], at[mid], worst(k, mid)) {
                        seen = mid;
                    } else {
                        past = mid;
                    }
                }
                taut.push(at[seen]);
                over.push(worst(k, seen));
                k = seen;
            }
            taut.reverse();
            over.reverse();
            (at, deep) = (taut, over);
        }
        // Out of each corner, as far as a bend on its turning circle takes and there is room.
        for k in 1..at.len() - 1 {
            let way = |a: Xz, b: Xz| {
                let d = [b[0] - a[0], b[1] - a[1]];
                let l = len(d).max(1);
                d.map(|v| (i128::from(v) * 1_000_000 / i128::from(l)) as i64)
            };
            let (a, b) = (way(at[k - 1], at[k]), way(at[k], at[k + 1]));
            let cos = (a[0] * b[0] + a[1] * b[1]) / 1_000_000;
            let half = ((1_000_000 + cos).max(0) * 500_000).isqrt().max(1);
            let by = (i128::from(self.make.turn) * i128::from(1_000_000 - half) / i128::from(half))
                .min(i128::from(self.make.turn)) as i64;
            let out = [a[0] - b[0], a[1] - b[1]];
            let l = len(out).max(1);
            for by in [by, by / 2, by / 4] {
                let to = [0, 1].map(|i| {
                    at[k][i] + (i128::from(out[i]) * i128::from(by) / i128::from(l)) as i64
                });
                if by > LEAST
                    && blocks.sees_over(ground, at[k - 1], to, deep[k - 1])
                    && blocks.sees_over(ground, to, at[k + 1], deep[k])
                {
                    at[k] = to;
                    break;
                }
            }
        }
        let mut left = vec![0; at.len()];
        for k in (0..at.len() - 1).rev() {
            left[k] = left[k + 1] + len([at[k + 1][0] - at[k][0], at[k + 1][1] - at[k][1]]);
        }
        self.stage = Stage::Way(Line { at, left });
        self.lines += 1;
        self.since = 0;
        self.came = None;
        self.close = None;
        self.tried = vec![Tried {
            pose: self.from,
            from: None,
            gone: 0,
            back: false,
            next: 1,
        }];
        self.open = BinaryHeap::from([Reverse((0, 0))]);
        self.been.clear();
    }

    /// Tries the way on from one pose.
    fn tries_on(&mut self) -> Option<Found> {
        // It came close to a place it may stand elsewhere near, and only turns about there: that will do.
        let turns = self.since >= SOON || self.open.is_empty();
        if let Some(k) = self.close.filter(|_| turns) {
            let way = self.way(k, Vec::new());
            if self.slips(&way).is_none() {
                return Some(Found::Way(way));
            }
            self.close = None;
        }
        let may = self.tries > 0 && self.asked < self.asks && self.since < STUCK;
        if may && self.open.is_empty() && self.lines == 1 && self.came.is_none() {
            // Not one step from where it stands has room: no other line changes that.
            return Some(Found::None(None));
        }
        let Some(Reverse((_, k))) = self.open.pop().filter(|_| may) else {
            return self.other();
        };
        self.tries -= 1;
        self.since += 1;
        let way = if self.there(self.tried[k].pose) {
            self.way(k, Vec::new())
        } else {
            self.onward(k)?
        };
        if let Some(p) = self.slips(&way) {
            self.came = Some((0, p.at, self.beside_line(p.at)));
            return self.other();
        }
        if self.short {
            let off = |p: Pose| len([p.at[0] - self.point[0], p.at[1] - self.point[1]]);
            let end = way.last().map(|p| (off(*p), *p));
            let end = end.filter(|(by, _)| *by <= off(self.from) - SQUARE);
            let end = end.filter(|(_, p)| self.lets_off(*p));
            // Or one that a line before came nearer by.
            let all = self.nearest.into_iter().chain(end.map(|(by, p)| (by, p.at)));
            let nearest = all.min_by_key(|(by, _)| *by);
            return Some(self.told(Some(nearest.map_or(self.from.at, |(_, at)| at))));
        }
        Some(Found::Way(way))
    }

    /// Where a thing that goes `way` at its pace has no room after all. Its course is cut into other poses than those
    /// the way was tried with, so between two that had room it may meet one that has none.
    pub(super) fn slips(&mut self, way: &[Pose]) -> Option<Pose> {
        let first = *way.first().filter(|_| way.len() > 1)?;
        let course = course(way, &self.make, |p| self.ground.height(p), 0);
        let table = course.ok()?.load().ok()?;
        let goes: Vec<Pose> = passing(&table, &self.make, first.yaw, 0)
            .map(|(_, p)| p)
            .collect();
        goes.into_iter().find(|p| !self.clear(*p))
    }

    /// How long a thing takes that goes `way` at its pace.
    pub(super) fn takes(&self, way: &[Pose]) -> Option<Micros> {
        let course = course(way, &self.make, |p| self.ground.height(p), 0);
        Some(course.ok()?.within)
    }

    /// The point of the line that a way there goes toward from `p`.
    fn beside_line(&self, p: Xz) -> usize {
        let Stage::Way(line) = &self.stage else {
            return 1;
        };
        let off = |k: &usize| {
            let q = on_line(p, [line.at[k - 1], line.at[*k]]);
            len([p[0] - q[0], p[1] - q[1]])
        };
        (1..line.at.len()).min_by_key(off).unwrap_or(1)
    }

    /// The thing does not come through along this line: where it came to a stop is taken out, and another is looked for.
    fn other(&mut self) -> Option<Found> {
        self.cut |= !self.short;
        if self.tries == 0 || self.asked >= self.asks || self.lines >= LINES {
            return Some(self.none());
        }
        self.notes();
        let Stage::Way(line) = &self.stage else {
            return None;
        };
        // The narrowest place of the line within its own length and a bend of the pose that came farthest.
        let (at, next) = (self.came).map_or((self.from.at, 1), |(_, at, next)| (at, next));
        let far = 2 * self.make.reach() + self.make.turn;
        let points = ahead(line, at, next, (0..=far / 250_000).map(|k| k * 250_000));
        let points = points.map(|(p, _)| p);
        let most = 4_000_000;
        let (blocks, ground) = (&mut self.blocks, &self.ground);
        let room = points.map(|p| (blocks.room(ground, p, most), p));
        let narrow = room.collect::<Vec<_>>();
        let Some((room, p)) = narrow.into_iter().min_by_key(|r| r.0) else {
            return Some(self.none());
        };
        self.blocks
            .plug(p, (room - self.blocks.round()).max(0) + 2 * LEAST);
        let joined = Joined::new(
            &mut self.blocks,
            &self.ground,
            &self.make,
            self.from,
            self.to,
        );
        self.stage = Stage::Joined(joined);
        None
    }

    /// Whether the thing standing at `p` has come to the point asked for. The nearest place is only named: it lies
    /// beside what is in the way, where the middle of a long thing may never come, so its own length from there will do.
    fn there(&self, p: Pose) -> bool {
        let near = if self.short { self.make.reach() } else { 0 };
        len([p.at[0] - self.to[0], p.at[1] - self.to[1]]) <= near + SQUARE / 2
    }

    /// Whether it may end at `p`, close to the point, where it is allowed to stand elsewhere near it: no farther from the
    /// place asked for than it says, on no road, with nothing between, and with room for its riders and for what is kept.
    fn may_end(&mut self, p: Pose) -> bool {
        let off = |q: Xz| len([p.at[0] - q[0], p.at[1] - q[1]]);
        let Some(allows) = self.allows.clone().filter(|_| !self.short) else {
            return false;
        };
        let near = off(self.to) <= CLOSE && off(allows.asked) <= allows.far;
        near && !self.ground.in_road(p.at)
            && allows.kept.iter().all(|k| k.leaves(&self.make, p, 0))
            && self.lets_off(p)
            && self.blocks.sees(&self.ground, self.make.mid(p), self.to)
    }

    /// How far it is from `pose` to the end along the line, whose point `next` a way there goes toward: straight to the
    /// farthest point of it that is seen from there, with what turning toward it takes, and that point.
    fn left(&mut self, pose: Pose, next: usize) -> (i64, usize) {
        let p = self.make.mid(pose);
        let Stage::Way(line) = &self.stage else {
            return (0, next);
        };
        let far = |k: usize| len([line.at[k][0] - p[0], line.at[k][1] - p[1]]) + line.left[k];
        let last = line.at.len() - 1;
        let seen = |blocks: &mut Blocks, k: &usize| blocks.sees(&self.ground, p, line.at[*k]);
        // And the point after the piece of the line it is beside: it may have come past several, by a way that sees none of
        // the next ones any more, as round what stands beside it when it sets off.
        let beside = self.beside_line(p);
        let near = [
            (next + 1).min(last),
            next,
            next.saturating_sub(1).max(1),
            beside,
        ];
        if let Some(mut k) = near.into_iter().find(|k| seen(&mut self.blocks, k)) {
            while k < last && k > next && seen(&mut self.blocks, &(k + 1)) {
                k += 1;
            }
            return (far(k) + turning(&self.make, pose, p, line.at[k]), k);
        }
        // Behind a corner: only when there is nothing better.
        (far(next) + 2 * self.make.turn, next)
    }

    /// Tries on from pose `k`: the whole way, when one step from it ends at the point asked for.
    fn onward(&mut self, k: usize) -> Option<Vec<Pose>> {
        let (pose, gone, back, next) = {
            let t = &self.tried[k];
            (t.pose, t.gone, t.back, t.next)
        };
        // Straight to the point, turning toward it first; then to places down the line, the farthest first: one that is
        // reached makes the nearer ones needless. None is farther than [`AIM`]: a straight line is read pose by pose.
        let mid = self.make.mid(pose);
        let mut aims = vec![(self.to, next)];
        if let Stage::Way(line) = &self.stage {
            let far = [AIM, AIM / 2, AIM / 4, AIM / 8, AIM / 16];
            aims.extend(ahead(line, mid, next, far.into_iter()));
        }
        for (n, (aim, next)) in aims.into_iter().enumerate() {
            let far = len([aim[0] - mid[0], aim[1] - mid[1]]) > AIM + SQUARE;
            if far || !self.blocks.sees(&self.ground, mid, aim) {
                continue;
            }
            let Some(line) = self.toward(pose, aim, self.make.turn) else {
                continue;
            };
            if self.goes(pose, &line) {
                let line = self.wider(pose, aim, line);
                if n == 0 {
                    return Some(self.way(k, line));
                }
                self.step((k, next), line, gone, false);
                break;
            }
        }
        // A bend either way and a short straight, onward and back.
        for backward in [false, true] {
            for side in [0, -1, 1] {
                let line = self.piece(pose, side, backward);
                if self.goes(pose, &line) {
                    let turned = if backward == back { 0 } else { 2_000_000 };
                    self.step((k, next), line, gone + turned, backward);
                }
            }
        }
        None
    }

    /// `line`, which goes from `pose` to `aim`, with its bend as wide as the thing needs to go through it at its full speed,
    /// or as wide as leads it at most [`STRAYS`] off; half as wide where that has no room; else as it is.
    fn wider(&mut self, pose: Pose, aim: Xz, line: Vec<Pose>) -> Vec<Pose> {
        let turns = |line: &[Pose]| -> i64 {
            let ends = std::iter::once(&pose).chain(line).zip(line);
            ends.map(|(a, b)| turn(a.yaw, b.yaw).abs()).sum()
        };
        let by = turns(&line);
        if by == 0 || by > 90_000 {
            return line;
        }
        // On a circle of radius r it comes r · (1 - cos a) to the side in a bend of the angle a.
        let full = i128::from(self.make.speed) * i128::from(self.make.speed);
        let widest = |by: i64| {
            let aside = i128::from(ONE - axes(by.min(180_000))[1][1]).max(1);
            let most = i128::from(STRAYS) * i128::from(ONE) / aside;
            most.min(full / i128::from(SIDEWAYS)) as i64
        };
        // The wider the bend the more it has to turn to face the point: the angle of one too wide is on the safe side.
        let more = self.toward(pose, aim, widest(by));
        let most = widest(more.map_or(2 * by, |on| turns(&on)));
        for wide in [most, most / 2] {
            if wide <= self.make.turn {
                break;
            }
            let Some(on) = self.toward(pose, aim, wide) else {
                continue;
            };
            // A point too near for so wide a bend is come to only by going about.
            if turns(&on) <= 2 * by && self.goes(pose, &on) {
                return on;
            }
        }
        line
    }

    /// Whether the thing has room all along `line` from pose `from`. Every pose is read, those far apart first: a long
    /// line that is walled is so found out with few of them.
    pub(super) fn goes(&mut self, from: Pose, line: &[Pose]) -> bool {
        let ends = std::iter::once(&from).chain(line).zip(line);
        let poses: Vec<Pose> = ends.flat_map(|(a, b)| self.make.between(*a, *b)).collect();
        [(16, 16), (4, 16), (1, 4)].into_iter().all(|(by, read)| {
            let mut some = (0..poses.len()).step_by(by);
            some.all(|k| (by < read && k % read == 0) || self.clear(poses[k]))
        })
    }

    /// [`Ground::clear`], asked first of where the ground ends: where no end of it comes to the thing, and its middle is
    /// on the ground, all of it is. Only else is each of its points asked, and always where its own boxes cut the ground.
    pub(super) fn clear(&mut self, p: Pose) -> bool {
        self.asked += 1;
        let at = p.at.map(|v| v.div_euclid(EASY));
        let near = self.easy.get(&(at[0], at[1])).cloned();
        let (ends, open) = near.unwrap_or_else(|| self.eases(at));
        let axes = axes(p.yaw);
        let (ground, make, blocks) = (&self.ground, &self.make, &mut self.blocks);
        if !ground.apart(make, p) {
            return false;
        }
        let mut stands = |q| blocks.open(ground, q);
        let room = if ground.own_near(p.at, self.far) {
            ground.room(make, p, axes, stands)
        } else if ends.is_empty() && open {
            true
        } else if ends.iter().any(|e| make.meets(p, axes, e)) || !stands(make.mid(p)) {
            ground.room(make, p, axes, stands)
        } else {
            ground.beside(make, p, axes, stands)
        };
        room && ground.level(make, p, axes)
    }

    /// Where the ground ends in the square `at` of [`EASY`] and as far about it as the thing reaches, and whether the
    /// square's middle is ground.
    fn eases(&mut self, at: Xz) -> (Arc<Vec<[Xz; 2]>>, bool) {
        let (lo, hi) = (at.map(|v| v * EASY), at.map(|v| (v + 1) * EASY));
        let ends = Arc::new(self.blocks.edges(&self.ground, lo, hi, self.far));
        let open = self.ground.surface.holds(at.map(|v| v * EASY + EASY / 2));
        self.easy.insert((at[0], at[1]), (ends.clone(), open));
        (ends, open)
    }

    /// Notes a step from pose `k` along `line`, toward the point `next` of the line, unless its end was come to as cheaply
    /// before.
    fn step(&mut self, (k, next): (usize, usize), line: Vec<Pose>, gone: i64, back: bool) {
        let Some(&end) = line.last() else {
            return;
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
            return;
        }
        self.been.insert(key, come);
        let (left, next) = self.left(end, next);
        if self.came.is_none_or(|(l, ..)| left < l) {
            if self.came.is_none_or(|(l, ..)| left / SQUARE < l / SQUARE) {
                self.since = 0;
            }
            self.came = Some((left, end.at, next));
        }
        self.tried.push(Tried {
            pose: end,
            from: Some((k, line)),
            gone: come,
            back,
            next,
        });
        let k = self.tried.len() - 1;
        self.open.push(Reverse((come + left / 100 * ON, k)));
        if self.close.is_none() && self.may_end(end) {
            self.close = Some(k);
        }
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

    /// `pose` turned by `by` on a circle of the radius `turn`, going forward (or back).
    fn turned(&self, pose: Pose, by: i64, turn: i64, backward: bool) -> Pose {
        let yaw = (pose.yaw + by).rem_euclid(360_000);
        let ([a, _], [b, _]) = (axes(pose.yaw), axes(yaw));
        // Forward with the yaw growing it circles a point off its own +x; else one off its -x.
        let r = if (by > 0) != backward { turn } else { -turn };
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
        let turned = |by| self.turned(pose, side * by, self.make.turn, backward);
        vec![turned(PIECE), turned(2 * PIECE)]
    }

    /// The bend from `pose`, on a circle of the radius `turn`, that brings its front to face `aim`, and the straight there;
    /// `None` for a point inside that circle.
    pub(super) fn toward(&self, pose: Pose, aim: Xz, turn: i64) -> Option<Vec<Pose>> {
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
            let turned = |by: i64| self.turned(pose, to * by, turn, false);
            let past = |by: i64| {
                let (off, on) = side(turned(by));
                off * i128::from(to) <= 0 && on > 0
            };
            let mut hi = (1..=32).map(|k| k * PIECE).find(|by| past(*by))?;
            let mut lo = hi - PIECE;
            while hi - lo > 1 {
                let mid = (lo + hi) / 2;
                if past(mid) { hi = mid } else { lo = mid }
            }
            // In pieces of [`PIECE`], or shorter ones of a wide bend.
            let piece = (BENDS * 57_296 / turn.max(1)).clamp(1, PIECE);
            let pieces = (1..).map(|k| k * piece).take_while(|by| *by < hi);
            line.extend(pieces.map(turned));
            end = turned(hi);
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

impl Ground {
    /// Whether `at` is on a road.
    fn in_road(&self, at: Xz) -> bool {
        let mut roads = self.roads.iter();
        roads.any(|r| {
            let far = |w: &[Xz]| {
                let q = on_line(at, [w[0], w[1]]);
                len([q[0] - at[0], q[1] - at[1]])
            };
            r.line.windows(2).any(|w| far(w) <= r.wide / 2)
        })
    }
}

/// What is known of the room a thing has at the point it is steered to ([`Stand::go`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Room {
    /// A way is to be looked for, to here: the point, or another place as near to it as the steer allows.
    At(Xz),
    /// See [`Found::Full`] and [`Found::Taken`].
    Full(Xz),
    Taken(Option<Xz>),
}

/// Whether a thing has room at all at the point it is steered to, asked before any way there is looked for
/// ([`Stand::go`]): over the free blocks alone a point close before a wall, or at the foot of a jetty, is ground, and
/// every line there would be tried in vain. And where a steer lets it stand elsewhere near the point
/// ([`Stand::near`]), the nearest place there that it can have.
pub struct Stand {
    ground: Ground,
    make: Make,
    /// The places to judge: the point and close about it, [`Stand::HERE`] of them, then those about it, the nearest first.
    places: Vec<Xz>,
    next: usize,
    /// The open ground nearest to the point, once those at the point have none: the side of a fence it lies on.
    side: Option<Xz>,
    /// On that side the nearest place in the middle of a road, and how far that is: it is come to there though the road be
    /// too narrow to turn in. And the nearest place beyond where it has room.
    road: Option<(i64, Xz)>,
    over: Option<Xz>,
    /// How far from the point another place will do, µm; what stands or comes to stand about there; and the places given
    /// before that no way led to.
    near: i64,
    kept: Arc<[Parked]>,
    failed: Vec<Xz>,
    /// Whether it has room at the point but for what is kept there.
    pub(super) taken: bool,
}

impl Stand {
    /// How many places count as the point itself.
    const HERE: usize = 9;
    /// How far about the point another place is looked for, µm.
    pub const ABOUT: i64 = 8_000_000;
    /// How far another place given has to be from one that no way led to, µm.
    const ELSE: i64 = 2_000_000;

    pub fn new(ground: Ground, make: Make, to: Xz) -> Stand {
        let near = SQUARE / 2 - 10_000;
        let mut places = vec![to];
        for (x, z) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))) {
            if (x, z) != (0, 0) {
                let by = if x != 0 && z != 0 {
                    near * 7 / 10
                } else {
                    near
                };
                places.push([to[0] + x * by, to[1] + z * by]);
            }
        }
        let round = Stand::named(to);
        let most = Stand::ABOUT / SQUARE;
        let mut about: Vec<(i64, Xz)> = (-most..=most)
            .flat_map(|x| (-most..=most).map(move |z| [x, z]))
            .map(|k| [0, 1].map(|i| round[i] + k[i] * SQUARE))
            .map(|p| (len([p[0] - to[0], p[1] - to[1]]), p))
            .filter(|(far, _)| (SQUARE / 2..=Stand::ABOUT).contains(far))
            .collect();
        about.sort_unstable();
        places.extend(about.into_iter().map(|(_, p)| p));
        Stand {
            ground,
            make,
            places,
            next: 0,
            side: None,
            road: None,
            over: None,
            near: 0,
            kept: Arc::default(),
            failed: Vec::new(),
            taken: false,
        }
    }

    /// The same for a steer that lets the thing stand anywhere within `near` µm of the point, [`Stand::ABOUT`] at most,
    /// `kept` being what stands or comes to stand about there.
    pub fn near(mut self, near: i64, kept: Arc<[Parked]>) -> Stand {
        (self.near, self.kept) = (near - SQUARE / 2, kept);
        self
    }

    /// No way led to `at`, a place given: the next is another.
    pub(super) fn fails(&mut self, at: Xz) {
        self.failed.push(at);
    }

    /// Whether, standing at `at` whichever way it faces, it leaves all that stands or comes to stand there its room: also
    /// where it comes to stand only so near that place as a way ends.
    pub(super) fn leaves(&self, at: Xz) -> bool {
        let free = |yaw| {
            let mut kept = self.kept.iter();
            kept.all(|k| k.leaves(&self.make, Pose { at, yaw }, SQUARE / 2))
        };
        self.kept.is_empty() || (0..360_000).step_by(15_000).all(free)
    }

    /// To a tenth of a metre, as a place is named to whoever steers.
    fn named(p: Xz) -> Xz {
        p.map(|v| (v + 50_000).div_euclid(100_000) * 100_000)
    }

    /// The nearest place in the middle of a road on the point's side, where it has room facing some way.
    fn on_road(&self) -> Option<(i64, Xz)> {
        let p = self.places[0];
        let pieces = self.ground.roads.iter().flat_map(|r| r.line.windows(2));
        let middles = pieces.map(|w| Stand::named(on_line(p, [w[0], w[1]])));
        let by_far = middles.map(|q| (len([q[0] - p[0], q[1] - p[1]]), q));
        let room = |at| {
            let mut yaws = (0..360_000).step_by(15_000);
            yaws.any(|yaw| self.ground.clear(&self.make, Pose { at, yaw }))
        };
        by_far
            .filter(|(far, q)| *far <= Stand::ABOUT && !self.beyond(*q) && room(*q))
            .min()
    }

    /// The open ground nearest to the point, within two metres of it.
    fn beside(&self) -> Option<Xz> {
        let about = |far: i64| {
            (0..16).map(move |k| put(self.places[0], axes(k * 22_500), [0, far * 100_000]))
        };
        (0..=20).flat_map(about).find(|p| self.ground.open(*p))
    }

    /// Whether `at` lies beyond a wall or a fence from there: no straight line leads to it over open ground. By how long a
    /// way it is come to then nobody knows yet.
    fn beyond(&self, at: Xz) -> bool {
        let Some(side) = self.side else {
            return false;
        };
        let d = [0, 1].map(|k| at[k] - side[k]);
        let n = len(d) / (SQUARE / 2) + 1;
        (1..n).any(|k| !self.ground.open([0, 1].map(|i| side[i] + d[i] / n * k)))
    }

    /// Judges `slice` places on. The place named with no room at the point, whichever way it faces there, is the nearest
    /// where it has room whichever way it comes: on the point's side of a wall or a fence, if there is one, or on a road
    /// there if that is nearer. One within what the steer allows is on that side, too, and leaves what is kept its room.
    pub fn go(&mut self, slice: usize) -> Option<Room> {
        for _ in 0..slice {
            let Some(&at) = self.places.get(self.next) else {
                let named = self.road.map(|r| r.1).or(self.over);
                return Some(match named {
                    named if self.taken => Room::Taken(named),
                    Some(named) => Room::Full(named),
                    None => Room::At(self.places[0]),
                });
            };
            if self.next == Stand::HERE {
                self.side = self.beside();
                self.road = self.on_road();
            }
            let room = |yaw| self.ground.clear(&self.make, Pose { at, yaw });
            if self.next < Stand::HERE {
                if (0..360_000).step_by(5_000).any(room) {
                    if self.leaves(self.places[0]) {
                        return Some(Room::At(self.places[0]));
                    }
                    self.taken = true;
                }
                self.next += 1;
                continue;
            }
            let off = |p: Xz| len([at[0] - p[0], at[1] - p[1]]);
            let far = off(self.places[0]);
            let within = far <= self.near;
            let says = |taken: bool, p: Xz| match taken {
                true => Room::Taken(Some(p)),
                false => Room::Full(p),
            };
            if !within && let Some((_, road)) = self.road.filter(|(by, _)| *by <= far) {
                return Some(says(self.taken, road));
            }
            let other = self.failed.iter().all(|p| off(*p) >= Stand::ELSE);
            if other && (0..360_000).step_by(15_000).all(room) && self.leaves(at) {
                match (self.beyond(at), within) {
                    (true, _) => {
                        self.over.get_or_insert(at);
                    }
                    (false, false) => return Some(says(self.taken, at)),
                    (false, true) if !self.ground.in_road(at) => return Some(Room::At(at)),
                    // Nothing is stood on a road unasked: steered there it comes to stand in its lane.
                    (false, true) => {
                        self.over.get_or_insert(at);
                    }
                }
            }
            self.next += 1;
        }
        None
    }
}

impl Joined {
    fn new(blocks: &mut Blocks, ground: &Ground, make: &Make, from: Pose, to: Xz) -> Joined {
        let here = make.mid(from);
        let mut free = |at: Xz, by: i64| -> BTreeSet<Block> {
            let over = blocks.over(ground, at.map(|v| v - by), at.map(|v| v + by));
            let free = over.into_iter().filter(|(_, free)| *free);
            free.map(|(b, _)| b).collect()
        };
        // From where it stands to the first pose it has to have room at; and wherever its middle may be when it is there.
        let starts = free(here, POSES);
        let ends = free(to, len(make.middle) + SQUARE / 2);
        Joined {
            here: Front::new(starts.iter().copied(), here, to),
            there: Front::new(ends.iter().copied(), to, here),
            starts,
            ends,
            turn: false,
        }
    }
}

impl Near {
    /// Reads one block on: the block nearest to `to` that the thing can come to once it is known, `None` in it where
    /// there is none.
    fn on(
        &mut self,
        blocks: &mut Blocks,
        ground: &Ground,
        from: Xz,
        to: Xz,
    ) -> Option<Option<Block>> {
        if self.all {
            let all = self.here.done.iter().chain(&self.starts);
            return Some(all.copied().min_by_key(|b| (nearest_in(*b, to).0, *b)));
        }
        if let Some((b, front)) = &mut self.asked {
            self.turn = !self.turn;
            if self.turn {
                match front.on(blocks, ground) {
                    Some(n) if self.here.done.contains(&n) || self.starts.contains(&n) => {
                        return Some(Some(*b));
                    }
                    Some(_) => {}
                    None => {
                        self.shut.append(&mut front.done);
                        self.asked = None;
                    }
                }
            } else {
                match self.here.on(blocks, ground) {
                    Some(n) if n == *b || front.done.contains(&n) => return Some(Some(*b)),
                    Some(_) => {}
                    None => self.all = true,
                }
            }
            return None;
        }
        // The thing's own side in turns with that: where it is small it is read soon, and has the answer.
        self.turn = !self.turn;
        if self.turn {
            self.all = self.here.on(blocks, ground).is_none();
            return None;
        }
        // Ground that is free only in pieces smaller than half a metre is gone past, not asked: a place is named to that.
        let Reverse((_, b)) = self.out.pop()?;
        for n in blocks.about(ground, b, NAMED) {
            if self.seen.insert(n) {
                self.out.push(Reverse((nearest_in(n, to).0, n)));
            }
        }
        if blocks.is(ground, b) == Is::Free && !self.shut.contains(&b) {
            if self.here.done.contains(&b) || self.starts.contains(&b) {
                return Some(Some(b));
            }
            self.asked = Some((b, Front::new([b], middle(b), from)));
        }
        None
    }
}

/// How much farther than straight the way from `pose`, its middle at `p`, to a point `to` well off is, for it has to turn
/// toward that on its turning circle: for an angle a, a - sin a of the circle's radius.
fn turning(make: &Make, pose: Pose, p: Xz, to: Xz) -> i64 {
    // In thousandths of the radius, at each eighth of 1 - cos a, which goes from 0 to 2.
    const MORE: [i64; 9] = [0, 61, 181, 350, 571, 855, 1_228, 1_757, 3_142];
    let d = [to[0] - p[0], to[1] - p[1]];
    let l = len(d);
    if l < SQUARE {
        return 0;
    }
    let [_, front] = axes(pose.yaw);
    let dot = i128::from(front[0]) * i128::from(d[0]) + i128::from(front[1]) * i128::from(d[1]);
    // 1 - cos a, in millionths.
    let by = 1_000_000 - ((dot * 1_000_000 / i128::from(l)) >> 20) as i64;
    let by = by.clamp(0, 1_999_999);
    let (k, on) = ((by / 250_000) as usize, by % 250_000);
    let more = MORE[k] + (MORE[k + 1] - MORE[k]) * on / 250_000;
    make.turn / 1_000 * more
}

/// The points of `line` that are each so `far` along it from `p`, which goes toward its point `next`, each with the point
/// of the line that comes after it; none past its end.
fn ahead(
    line: &Line,
    p: Xz,
    next: usize,
    far: impl Iterator<Item = i64>,
) -> impl Iterator<Item = (Xz, usize)> {
    let mut at = vec![p];
    at.extend(&line.at[next..]);
    let on = move |mut far: i64| {
        for (k, w) in at.windows(2).enumerate() {
            let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
            let l = len(d);
            if far <= l {
                let on =
                    |k: usize| (i128::from(d[k]) * i128::from(far) / i128::from(l.max(1))) as i64;
                return Some(([w[0][0] + on(0), w[0][1] + on(1)], next + k));
            }
            far -= l;
        }
        None
    };
    far.filter_map(on)
}
