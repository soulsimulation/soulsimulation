//! One search from a body's place, gone on with from goal to goal (#11751). A place beside a thing is chosen by the walk
//! to each of many (`crate::spots`): a search of its own for each ([`Map::route`]) goes over the same ground again and
//! again, and over all of it, twice, for a place no walk leads to. A [`Reach`] keeps what it has gone over: the next goal
//! goes on from there, and once it has seen all the ground it can, one more place without a way costs nothing.
//!
//! - **The same least cost.** Over the same portals, legs and links as [`Map::search`], and `None` where [`Map::route`]
//!   refuses. It names no reason: whoever needs one asks for the route.
//! - **Nearly the same walk.** [`Map::walked_in`]'s shorter line along the ways it found. Where two ways cost the same, a
//!   search aimed at one goal may have taken the other, whose line is a little longer or shorter (tests/routes.rs says by
//!   how much). Of the places one asker weighs, the first has a route of its own and one search measures all the others.
//! - **By abilities alone.** It reads no locked door ([`super::By`]), as the search for a place by a thing does not.
//! - **The same ground.** What it has seen holds for one map and one tree, unchanged; a caller drops it before either
//!   changes.

use super::{Key, LINK, Map, Mask, NONE, Scratch, Spot, len2};
use crate::links::Kind;
use replica::tree::Tree;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// How much shorter a line inside a piece may measure than the straight way between its ends, mm: each of its legs is
/// rounded down on its own.
const ROUNDED: u32 = 64;

/// A search from one place, as far as it has gone.
pub struct Reach {
    from: Spot,
    has: Mask,
    begun: bool,
    /// Per portal: how far it is, the portal before it and how it was reached; `None` until it is come to.
    seen: Vec<Option<(u32, u32, u32)>>,
    /// Per portal: whether that is settled.
    closed: Vec<bool>,
    heap: BinaryHeap<Reverse<(u32, Key, u32)>>,
}

impl Reach {
    /// From `from`, for a body with abilities `has`.
    pub fn new(from: Spot, has: Mask) -> Reach {
        Reach {
            from,
            has,
            begun: false,
            seen: Vec::new(),
            closed: Vec::new(),
            heap: BinaryHeap::new(),
        }
    }

    /// Where it starts.
    pub fn from(&self) -> Spot {
        self.from
    }

    fn relax(&mut self, map: &Map, p: u32, cost: u32, prev: u32, via: u32) {
        let key = |p: u32| -> Key {
            if p == NONE {
                return ([i64::MIN; 3], [i64::MIN; 2], [i64::MIN; 2]);
            }
            let q = &map.portals[p as usize];
            (q.world, q.a, q.b)
        };
        let s = &mut self.seen[p as usize];
        let better = s.is_none_or(|(c, before, _)| {
            !self.closed[p as usize] && (cost, key(prev)) < (c, key(before))
        });
        if better {
            *s = Some((cost, prev, via));
            self.heap.push(Reverse((cost, key(p), p)));
        }
    }
}

impl Map {
    /// How far it is from `reach`'s start to `to`, mm: as a body could walk it ([`Map::walked_in`]) and by the coarse
    /// search ([`super::Route::length`]), or `None` where [`Map::route_in`] finds no way. `sc` keeps the lines it measures.
    pub fn reached(
        &self,
        sc: &mut Scratch,
        reach: &mut Reach,
        tree: &Tree,
        to: Spot,
    ) -> Option<(u64, u64)> {
        crate::commit::off_clock();
        let from = reach.from;
        let xz = |s: Spot| [s.at[0], s.at[2]];
        let same = from.piece == to.piece;
        let direct = same.then(|| u64::from(self.run(sc, from.piece, xz(from), xz(to))));
        if direct.is_some() && !self.leaves_and_returns(from.piece, reach.has) {
            return direct.map(|d| (d, d));
        }
        let found = self.nearest_end(sc, reach, tree, to);
        match (direct, found) {
            (Some(d), None) => Some((d, d)),
            (Some(d), Some((cost, _))) if u64::from(cost) >= d => Some((d, d)),
            (_, None) => None,
            (_, Some((cost, last))) => {
                let mut chain = vec![(self.portals.len() as u32, to.piece)];
                let mut at = last;
                while at != NONE {
                    let (_, prev, via) = reach.seen[at as usize]?;
                    chain.push((at, via));
                    at = prev;
                }
                chain.reverse();
                let cost = u64::from(cost);
                Some((self.through(sc, xz(from), xz(to), &chain).min(cost), cost))
            }
        }
    }

    /// Whether a way from piece `q` back to it may be shorter than the line inside it: across a shore a body with `has`
    /// crosses, or by a doorway of the open ground from one side of something to the other (a gate, #11141).
    pub(super) fn leaves_and_returns(&self, q: u32, has: Mask) -> bool {
        self.pieces[q as usize].portals.iter().any(|&p| {
            let l = self.portals[p as usize].link;
            l != NONE
                && (has & (super::WADE | super::SWIM) != 0
                    && matches!(self.links[l as usize].kind, Kind::Wade | Kind::Swim)
                    || self.leads_back(l))
        })
    }

    /// The least cost to `to` and the portal it is reached from, the search gone on with until nothing nearer is left.
    fn nearest_end(
        &self,
        sc: &mut Scratch,
        reach: &mut Reach,
        tree: &Tree,
        to: Spot,
    ) -> Option<(u32, u32)> {
        let goal = [to.at[0], to.at[2]];
        let same = reach.from.piece == to.piece;
        self.begin(sc, reach);
        // Settled portals of the goal's piece by a bound below what they cost to the goal. From the start's own piece back
        // to it, only after leaving it: the line inside it is weighed by the caller.
        let mut ends: BinaryHeap<Reverse<(u32, u32)>> = BinaryHeap::new();
        let end = |reach: &Reach, p: u32| {
            let (cost, _, via) = reach.seen[p as usize]?;
            (reach.closed[p as usize] && !(same && via == to.piece)).then(|| {
                let least = len2(self.portals[p as usize].mid(), goal) as u32;
                Reverse((cost.saturating_add(least.saturating_sub(ROUNDED)), p))
            })
        };
        ends.extend((self.pieces[to.piece as usize].portals.iter()).filter_map(|&p| end(reach, p)));
        let mut best: Option<(u32, Key, u32)> = None;
        loop {
            let next = ends.peek().map(|Reverse((bound, _))| *bound);
            let open = reach.heap.peek().map(|Reverse((cost, ..))| *cost);
            let least = match (next, open) {
                (None, None) => break,
                (a, b) => a.unwrap_or(u32::MAX).min(b.unwrap_or(u32::MAX)),
            };
            if best.is_some_and(|b| least > b.0) {
                break;
            }
            if next == Some(least) {
                let Some(Reverse((_, p))) = ends.pop() else {
                    break;
                };
                let (cost, ..) = reach.seen[p as usize]?;
                let q = &self.portals[p as usize];
                let cost = cost.saturating_add(self.run(sc, to.piece, q.mid(), goal));
                let key = (cost, (q.world, q.a, q.b), p);
                if best.is_none_or(|b| key < b) {
                    best = Some(key);
                }
            } else if let Some(p) = self.step(sc, reach, tree)
                && self.portals[p as usize].pieces.contains(&to.piece)
            {
                ends.extend(end(reach, p));
            }
        }
        best.map(|(cost, _, p)| (cost, p))
    }

    /// The legs from its start to each portal of the piece it stands on, once.
    fn begin(&self, sc: &mut Scratch, reach: &mut Reach) {
        if std::mem::replace(&mut reach.begun, true) {
            return;
        }
        reach.seen = vec![None; self.portals.len()];
        reach.closed = vec![false; self.portals.len()];
        let (q, start) = (reach.from.piece, [reach.from.at[0], reach.from.at[2]]);
        for &p in self.pieces[q as usize].portals.iter() {
            if !self.shore_shut(p, reach.has) {
                let cost = self.run(sc, q, start, self.portals[p as usize].mid());
                reach.relax(self, p, cost, NONE, q);
            }
        }
    }

    /// Settles the nearest portal not settled yet and goes on from it, by [`Map::search`]'s rules; which, or `None` for one
    /// settled before.
    fn step(&self, sc: &mut Scratch, reach: &mut Reach, tree: &Tree) -> Option<u32> {
        let Reverse((cost, _, u)) = reach.heap.pop()?;
        if std::mem::replace(&mut reach.closed[u as usize], true) {
            return None;
        }
        let (_, _, via) = reach.seen[u as usize]?;
        let at = &self.portals[u as usize];
        for q in at.pieces.into_iter().filter(|&q| q != NONE) {
            for &r in self.pieces[q as usize].portals.iter() {
                if r != u && !reach.closed[r as usize] && !self.shore_shut(r, reach.has) {
                    let leg = self.between(sc, q, u, r);
                    reach.relax(self, r, cost.saturating_add(leg), u, q);
                }
            }
        }
        // Never straight back across the link just crossed (#3187).
        let l = at.link;
        if l != NONE
            && via != LINK | l
            && (self
                .refuse(tree, l, at.side as usize, reach.has.into())
                .is_none()
                || self.ashore(l, at.side))
        {
            let link = &self.links[l as usize];
            for &r in &link.ends[1 - at.side as usize] {
                reach.relax(self, r, cost.saturating_add(link.cost), u, LINK | l);
            }
        }
        Some(u)
    }
}
