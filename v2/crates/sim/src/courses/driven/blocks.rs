//! The walkers' ground in blocks, for where a driven thing's middle can go at all (#4932).
//!
//! A block is a square of ground, [`SIDE`] wide where nothing stands near it and quartered down to [`LEAST`] beside what
//! does. It is [`Is::Shut`] only where the middle of the thing can be nowhere in it, whichever way it is turned; every
//! other is free, though the thing may not fit there. So where the free blocks do not join two places there is no way
//! between them, and where they do there may be one.
//!
//! Where nothing ends the ground near a block all of it is alike, so one point of it says what it is. Not so in what the
//! thing's own boxes cut out of the ground ([`Ground::own_near`]): there a block is shut only by a box beside the thing.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};
use std::sync::Arc;

use super::{BODY, COVERS, Ground, Make, Size, cut_round, len, off_ring};
use crate::ground::SQUARE;
use crate::ground::scene::Xz;

/// A block's side where nothing stands, µm: half a square of the walkers' ground.
const SIDE: i64 = SQUARE * 1000 / 2;
/// How often a block is quartered at most: to [`LEAST`].
const DEEPEST: u8 = 6;
/// Blocks quartered no oftener are wide: two metres.
pub(super) const WIDE: u8 = 2;
/// What a way over a block counts by how often it was quartered, in quarters: a path keeps to wide ground, and goes
/// through a gap that is as narrow as the thing only where the way round is four times as long.
const DEAR: [i64; DEEPEST as usize + 1] = [4, 4, 4, 6, 10, 16, 16];
/// The side of the smallest, µm.
pub(super) const LEAST: i64 = SIDE >> DEEPEST;

/// From a place that a thing takes up, how far off a point of it may be at most that no body can stand at because of
/// that place, µm ([`Blocks::round`]).
const INSIDE: i64 = COVERS * 20 / 9;

/// The small squares by which it is kept whether a body could stand there ([`Blocks::open`]), µm a side, and how many of
/// them lie along a wide one, which are kept together.
const SMALL: i64 = 250_000;
const ALONG: i64 = 16;

/// How often [`SIDE`] was halved for it, and which it is of its size.
pub(super) type Block = (u8, i64, i64);
/// Where the ground ends: the ground on the left, from the first end to the second.
type Edge = [Xz; 2];

/// What a block is to the thing's middle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Is {
    /// It may be there.
    Free,
    /// It can be nowhere in it.
    Shut,
    /// It is judged by its quarters.
    Split,
}

/// What is known of a small square of the ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Floor {
    Unasked,
    /// A body could stand at each point of it, or at none.
    All,
    None,
    /// The ground may end in it, or what the thing's own boxes cut out of it does: each point is asked.
    Each,
}

/// The small squares of a wide one.
type Floors = [Floor; (ALONG * ALONG) as usize];

/// The blocks read so far, for one thing on one ground: as long as the search they are read for, which has a ground of its
/// own, and thrown away with it.
pub(super) struct Blocks {
    /// How far about the thing's middle a body could stand wherever the thing has room, µm; under 0 for a thing so
    /// narrow that nothing is known.
    round: i64,
    /// Half its width, µm.
    wide: i64,
    /// Where the ground ends, by the walkers' own squares.
    squares: BTreeMap<(i64, i64), Arc<Vec<Edge>>>,
    /// Each block judged, and for one that is split the edges near it.
    judged: BTreeMap<Block, (Is, Arc<Vec<Edge>>)>,
    /// Places taken out: the thing was tried there and did not come through.
    plugs: Vec<(Xz, i64)>,
    /// Where a body could stand, by wide squares: which place in the list each has, and the one asked last.
    floors: Vec<Floors>,
    wides: BTreeMap<Xz, usize>,
    last: Option<(Xz, usize)>,
    /// How many blocks were judged.
    pub read: usize,
    /// Nothing is kept: each point is asked, and all blocks are judged anew once a place is taken out.
    #[cfg(test)]
    pub forgets: bool,
}

pub(super) fn side(b: Block) -> i64 {
    SIDE >> b.0
}

/// Its least and its most, x and z.
pub(super) fn bounds(b: Block) -> [Xz; 2] {
    let s = side(b);
    [[b.1 * s, b.2 * s], [(b.1 + 1) * s, (b.2 + 1) * s]]
}

pub(super) fn middle(b: Block) -> Xz {
    let s = side(b);
    [b.1 * s + s / 2, b.2 * s + s / 2]
}

fn off(a: Xz, b: Xz) -> i64 {
    len([a[0] - b[0], a[1] - b[1]])
}

/// How far the corners of `b` are from its middle.
fn corner(b: Block) -> i64 {
    side(b) * 70_711 / 100_000 + 1
}

/// The point of `b` nearest to `p`, and how far off that is.
pub(super) fn nearest_in(b: Block, p: Xz) -> (i64, Xz) {
    let [lo, hi] = bounds(b);
    let q = [0, 1].map(|k| p[k].clamp(lo[k], hi[k]));
    (off(p, q), q)
}

/// The point of the line from `a` to `b` that is nearest to `p`.
pub(super) fn on_line(p: Xz, [a, b]: Edge) -> Xz {
    let d = [b[0] - a[0], b[1] - a[1]].map(i128::from);
    let l = d[0] * d[0] + d[1] * d[1];
    let t = i128::from(p[0] - a[0]) * d[0] + i128::from(p[1] - a[1]) * d[1];
    let t = t.clamp(0, l);
    [0, 1].map(|k| a[k] + if l == 0 { 0 } else { (d[k] * t / l) as i64 })
}

impl Blocks {
    pub fn new(make: &Make) -> Blocks {
        // The thing has room where a body could stand at each of its points, and any point of it is within [`COVERS`] of
        // one. The walkers' ground is cut round a box by an eight-sided figure whose corners are less than a tenth farther
        // off than its sides: so whatever would keep a body from standing this far inside the thing's outline would keep
        // one from standing at one of its points too.
        let round = make.half[0].min(make.half[1]) - COVERS * 10 / 9;
        Blocks {
            round,
            wide: make.half[0].min(make.half[1]),
            squares: BTreeMap::new(),
            judged: BTreeMap::new(),
            plugs: Vec::new(),
            floors: Vec::new(),
            wides: BTreeMap::new(),
            last: None,
            read: 0,
            #[cfg(test)]
            forgets: false,
        }
    }

    #[cfg(test)]
    fn forgets(&self) -> bool {
        self.forgets
    }
    #[cfg(not(test))]
    fn forgets(&self) -> bool {
        false
    }

    /// Takes the ground within `r` of `p` out.
    pub fn plug(&mut self, p: Xz, r: i64) {
        self.lets_go((p, r));
        self.plugs.push((p, r));
    }

    /// The same blocks with none of the ground taken out, for another search.
    pub fn untouched(mut self) -> Blocks {
        for plug in std::mem::take(&mut self.plugs) {
            self.lets_go(plug);
        }
        self.read = 0;
        self
    }

    /// The blocks a place taken out comes near are to be judged anew, by whole widest ones: a smaller one is no nearer to
    /// it, as [`Blocks::judge`] asks that. All others are what they are, with it and without it.
    fn lets_go(&mut self, (p, r): (Xz, i64)) {
        let forgets = self.forgets();
        self.judged.retain(|b, _| {
            let widest = (0, b.1 >> b.0, b.2 >> b.0);
            !forgets && off(middle(widest), p) - corner(widest) > r + 10
        });
    }

    /// [`Ground::open`], asked once for all of a small square in which it is the same.
    pub fn open(&mut self, ground: &Ground, p: Xz) -> bool {
        let at = p.map(|v| v.div_euclid(SMALL));
        let wide = at.map(|v| v.div_euclid(ALONG));
        let of = match self.last.filter(|(at, _)| *at == wide) {
            Some((_, of)) => of,
            None => {
                let next = self.floors.len();
                let of = *self.wides.entry(wide).or_insert(next);
                if of == next {
                    let all = [Floor::Unasked; (ALONG * ALONG) as usize];
                    self.floors.push(all);
                }
                self.last = Some((wide, of));
                of
            }
        };
        let k = (at[0].rem_euclid(ALONG) * ALONG + at[1].rem_euclid(ALONG)) as usize;
        if self.floors[of][k] == Floor::Unasked {
            self.floors[of][k] = self.floor(ground, at);
        }
        match self.floors[of][k] {
            Floor::All => true,
            Floor::None => false,
            _ => ground.open(p),
        }
    }

    /// What the small square `at` is.
    fn floor(&mut self, ground: &Ground, at: Xz) -> Floor {
        let (lo, hi) = (at.map(|v| v * SMALL), at.map(|v| (v + 1) * SMALL));
        let mid = lo.map(|v| v + SMALL / 2);
        if self.forgets() || !self.edges(ground, lo, hi, 0).is_empty() {
            return Floor::Each;
        }
        if ground.surface.holds(mid) {
            return Floor::All;
        }
        let half = SMALL * 70_711 / 100_000 + 1;
        if !ground.own_near(mid, half) {
            return Floor::None;
        }
        // Off the ground, in what the thing's own boxes cut out of it: what is cut round a box has no dents, so all of the
        // square is in it where its corners are.
        let corners = [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]];
        let body = Size::Standard.radius_mm();
        let cut = |r| corners.iter().all(|p| cut_round(r, *p, body));
        let mut near = ground.near.iter();
        let free = near.all(|s| off_ring(&s.ring, mid) >= BODY + half);
        match free && ground.own.iter().any(cut) {
            true => Floor::All,
            false => Floor::Each,
        }
    }

    pub fn plugged(&self) -> bool {
        !self.plugs.is_empty()
    }

    /// Where the ground ends within `by` of the box `lo` to `hi`, and a little farther.
    pub fn edges(&mut self, ground: &Ground, lo: Xz, hi: Xz, by: i64) -> Vec<Edge> {
        let s = SQUARE * 1000;
        let on = |k: usize| ((lo[k] - by).div_euclid(s), (hi[k] + by).div_euclid(s));
        let ((x0, x1), (z0, z1)) = (on(0), on(1));
        let mut out = Vec::new();
        for at in (x0..=x1).flat_map(|x| (z0..=z1).map(move |z| (x, z))) {
            let all = self
                .squares
                .entry(at)
                .or_insert_with(|| Arc::new(ground.surface.edges(at)));
            out.extend(all.iter().copied().filter(|e| {
                (0..2).all(|k| {
                    e[0][k].min(e[1][k]) <= hi[k] + by && e[0][k].max(e[1][k]) >= lo[k] - by
                })
            }));
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// How far `p` is from where the ground ends or from who stands on it, µm, up to `most`.
    pub fn room(&mut self, ground: &Ground, p: Xz, most: i64) -> i64 {
        let edges = self.edges(ground, p, p, most);
        let edges = edges.into_iter().map(|e| off(p, on_line(p, e)));
        let about = ground.about.iter().map(|(q, r)| off(p, *q) - r);
        edges.chain(about).chain([most]).min().unwrap_or(most)
    }

    /// How much of what is about it the thing itself takes up at least.
    pub fn round(&self) -> i64 {
        self.round.max(0)
    }

    pub fn is(&mut self, ground: &Ground, b: Block) -> Is {
        if let Some((is, _)) = self.judged.get(&b) {
            return *is;
        }
        let edges = if b.0 == 0 {
            let [lo, hi] = bounds(b);
            Arc::new(self.edges(ground, lo, hi, self.round.max(0)))
        } else {
            let up = (b.0 - 1, b.1 >> 1, b.2 >> 1);
            match self.is(ground, up) {
                Is::Split => self.judged[&up].1.clone(),
                whole => return whole,
            }
        };
        self.read += 1;
        let (is, near) = self.judge(ground, b, &edges);
        self.judged.insert(b, (is, Arc::new(near)));
        is
    }

    fn judge(&self, ground: &Ground, b: Block, edges: &[Edge]) -> (Is, Vec<Edge>) {
        let c = middle(b);
        // How far its corners are from its middle.
        let half = corner(b);
        // Whoever stands on it: the thing's middle keeps half its width off besides.
        let about = || {
            let near = ground.about_near(c, self.wide + half);
            near.map(move |(q, r)| (off(c, q), r + self.wide))
        };
        let plugs = || self.plugs.iter().map(move |(q, r)| (off(c, *q), *r));
        if about().chain(plugs()).any(|(d, r)| d + half < r) {
            return (Is::Shut, Vec::new());
        }
        let near: Vec<(i64, Xz, Edge)> = (edges.iter())
            .map(|&e| {
                let q = on_line(c, e);
                (off(c, q), q, e)
            })
            .filter(|(d, ..)| d - half <= self.round.max(0))
            .collect();
        let open = || match ground.open(c) {
            true => Is::Free,
            false => Is::Shut,
        };
        let own = ground.own_near(c, half);
        if ground.own_near(c, self.round.max(0) + INSIDE) && self.beside(ground, c, half) {
            return (Is::Shut, Vec::new());
        }
        if !own && near.is_empty() && !about().chain(plugs()).any(|(d, r)| d - half < r) {
            return (open(), Vec::new());
        }
        // A place no body can stand, just off the ground's end, that is that near to all of the block. Not by the thing's
        // own cut, where a body may stand nearer to a box than the ground is cut round it: there [`Blocks::beside`] says.
        let shuts = near.iter().any(|&(d, q, [a, b])| {
            d + half + 2_000 <= self.round && {
                let out = [b[1] - a[1], a[0] - b[0]];
                let l = len(out).max(1);
                let past =
                    [0, 1].map(|k| q[k] + (i128::from(out[k]) * 1_000 / i128::from(l)) as i64);
                !ground.open(past) && !ground.own_near(past, INSIDE)
            }
        });
        if shuts {
            return (Is::Shut, Vec::new());
        }
        if b.0 == DEEPEST {
            let ends_in_it = near.iter().any(|(d, ..)| *d <= half);
            let is = if plugs().any(|(d, r)| d < r) {
                Is::Shut
            } else if ends_in_it || own {
                Is::Free
            } else {
                open()
            };
            return (is, Vec::new());
        }
        (Is::Split, near.into_iter().map(|(.., e)| e).collect())
    }

    /// Whether a box beside the thing shuts all that is within `half` of `c`: from each point of it there is one no body
    /// can stand at, toward that box, so near that the thing would have it inside its outline ([`Blocks::round`]).
    fn beside(&self, ground: &Ground, c: Xz, half: i64) -> bool {
        ground.near.iter().any(|s| {
            let d = off_ring(&s.ring, c);
            if d + half + 2_000 > BODY + self.round {
                return false;
            }
            let sides = [0, 1, 2, 3].map(|k| on_line(c, [s.ring[k], s.ring[(k + 1) % 4]]));
            let to = sides.into_iter().min_by_key(|q| off(c, *q)).unwrap_or(c);
            let by = i128::from((d - BODY + 1_000).max(0));
            let toward = |k: usize| (i128::from(to[k] - c[k]) * by / i128::from(d.max(1))) as i64;
            !ground.open([c[0] + toward(0), c[1] + toward(1)])
        })
    }

    /// The block that holds `p`, and whether it is free.
    pub fn find(&mut self, ground: &Ground, p: Xz) -> (Block, bool) {
        self.find_from(ground, p, 0)
    }

    /// The same, looked for first at the size `depth` halvings give: that of the block beside it, most often its own.
    fn find_from(&mut self, ground: &Ground, p: Xz, mut depth: u8) -> (Block, bool) {
        let of = |depth: u8| {
            let s = SIDE >> depth;
            (depth, p[0].div_euclid(s), p[1].div_euclid(s))
        };
        // A block is judged only where the one it is a quarter of is split.
        while depth > 0 && !self.judged.contains_key(&of(depth)) {
            depth -= 1;
        }
        loop {
            match self.is(ground, of(depth)) {
                Is::Split => depth += 1,
                is => return (of(depth), is == Is::Free),
            }
        }
    }

    /// Every block that has a point in the box `lo` to `hi`, and whether it is free.
    pub fn over(&mut self, ground: &Ground, lo: Xz, hi: Xz) -> Vec<(Block, bool)> {
        let all = self.over_to(ground, lo, hi, DEEPEST).into_iter();
        all.map(|(b, is)| (b, is == Is::Free)).collect()
    }

    /// The same, a block quartered `deepest` times at most: one that is free in part is [`Is::Split`].
    fn over_to(&mut self, ground: &Ground, lo: Xz, hi: Xz, deepest: u8) -> Vec<(Block, Is)> {
        let on = |v: i64| v.div_euclid(SIDE);
        let mut out = Vec::new();
        let mut rest: Vec<Block> = (on(lo[0]) - 1..=on(hi[0]))
            .flat_map(|x| (on(lo[1]) - 1..=on(hi[1])).map(move |z| (0, x, z)))
            .collect();
        while let Some(b) = rest.pop() {
            let [l, h] = bounds(b);
            if !(0..2).all(|k| l[k] <= hi[k] && lo[k] <= h[k]) {
                continue;
            }
            match self.is(ground, b) {
                Is::Split if b.0 < deepest => {
                    let (d, x, z) = (b.0 + 1, b.1 * 2, b.2 * 2);
                    rest.extend([(d, x, z), (d, x + 1, z), (d, x, z + 1), (d, x + 1, z + 1)]);
                }
                is => out.push((b, is)),
            }
        }
        out.sort_unstable_by_key(|(b, _)| *b);
        out
    }

    /// Every block that touches `b`, were it at a corner, and whether it is free.
    pub fn next_to(&mut self, ground: &Ground, b: Block) -> Vec<(Block, bool)> {
        let [lo, hi] = bounds(b);
        let mut out = self.over(ground, lo, hi);
        out.retain(|(n, _)| *n != b);
        out
    }

    /// Every block that touches `b`, quartered `deepest` times at most.
    pub fn about(&mut self, ground: &Ground, b: Block, deepest: u8) -> Vec<Block> {
        let [lo, hi] = bounds(b);
        let all = self.over_to(ground, lo, hi, deepest).into_iter();
        all.map(|(n, _)| n).filter(|n| *n != b).collect()
    }

    /// Whether the straight line from `a` to `b` goes over free blocks alone.
    pub fn sees(&mut self, ground: &Ground, a: Xz, b: Xz) -> bool {
        self.sees_over(ground, a, b, DEEPEST)
    }

    /// The same, over none that was quartered oftener than `deepest` times.
    pub fn sees_over(&mut self, ground: &Ground, a: Xz, b: Xz, deepest: u8) -> bool {
        let d = [b[0] - a[0], b[1] - a[1]];
        let far = len(d);
        let (mut gone, mut depth) = (0, 0);
        loop {
            let on = |k: usize| {
                a[k] + (i128::from(d[k]) * i128::from(gone) / i128::from(far.max(1))) as i64
            };
            let p = if gone >= far { b } else { [on(0), on(1)] };
            let (block, free) = self.find_from(ground, p, depth);
            depth = block.0;
            let free = free && depth <= deepest;
            if !free || gone >= far {
                return free;
            }
            // On to a millimetre past where it leaves the block.
            let [lo, hi] = bounds(block);
            let out = |k: usize| {
                let left = match d[k].signum() {
                    1 => hi[k] - a[k],
                    -1 => a[k] - lo[k],
                    _ => return i64::MAX / 2,
                };
                (i128::from(left) * i128::from(far) / i128::from(d[k].abs())) as i64
            };
            gone = out(0).min(out(1)).max(gone) + 1_000;
        }
    }
}

/// Blocks reached from some, the nearest first by the way and what is left of it straight to a point.
pub(super) struct Front {
    toward: Xz,
    open: BinaryHeap<Reverse<(i64, i64, Block)>>,
    best: BTreeMap<Block, (i64, Option<Block>)>,
    /// Those it has gone on from.
    pub done: BTreeSet<Block>,
}

impl Front {
    pub fn new(from: impl IntoIterator<Item = Block>, at: Xz, toward: Xz) -> Front {
        let mut f = Front {
            toward,
            open: BinaryHeap::new(),
            best: BTreeMap::new(),
            done: BTreeSet::new(),
        };
        for b in from {
            f.comes(b, off(middle(b), at), None);
        }
        f
    }

    fn comes(&mut self, b: Block, gone: i64, from: Option<Block>) {
        if self.best.get(&b).is_none_or(|(g, _)| gone < *g) {
            self.best.insert(b, (gone, from));
            let left = off(middle(b), self.toward);
            self.open.push(Reverse((gone + left, gone, b)));
        }
    }

    /// Goes on from the next block: that block; `None` once it has gone on from all it can reach.
    pub fn on(&mut self, blocks: &mut Blocks, ground: &Ground) -> Option<Block> {
        loop {
            let Reverse((_, gone, b)) = self.open.pop()?;
            if !self.done.insert(b) {
                continue;
            }
            for (n, free) in blocks.next_to(ground, b) {
                if free && !self.done.contains(&n) {
                    let dear = DEAR[usize::from(b.0)] + DEAR[usize::from(n.0)];
                    self.comes(n, gone + off(middle(b), middle(n)) * dear / 8, Some(b));
                }
            }
            return Some(b);
        }
    }

    /// The blocks from `b` back to where it began.
    pub fn back(&self, b: Block) -> Vec<Block> {
        std::iter::successors(Some(b), |b| self.best.get(b)?.1).collect()
    }
}
