//! Which way a locked door keeps out (#11442).
//!
//! With every locked door shut the map falls into parts. Outside is, of the parts that locked doors join, the one that
//! reaches the rim of the ground on the most sides, so a fence round most of a small world still has its yard inside it;
//! among equals the one with the most open ground. Every other is as many locks away from it as the fewest that lie
//! between. Through a lock toward fewer everybody goes; through one the other way, or between two parts equally far in,
//! only who may undo it. So from every part there is a way out, through two doors one behind the other and out of a yard
//! with a locked gate too, and nobody is ever shut in. Parts that no way joins to that ground (an island) have an outside
//! of their own, found the same way.

use super::{CLIMB, HANDS, LINK, Map, Mask, NONE, needs};
use crate::links::locks::Locks;
use replica::ids::Id;
use std::cmp::Reverse;
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};

/// What a walker may use: its abilities, and with `who` the locked doors that stop it. Abilities alone read no lock.
#[derive(Clone, Copy)]
pub struct By<'a> {
    pub has: Mask,
    pub who: Option<(Id, &'a Arc<Locks>)>,
}

impl From<Mask> for By<'_> {
    fn from(has: Mask) -> Self {
        By { has, who: None }
    }
}

/// How many locks away from the outside each piece is, for one set of locked doors.
#[derive(Debug)]
struct Levels {
    doors: BTreeSet<Id>,
    of: Vec<u32>,
}

/// A box: x and z, the least and the most, mm, as a triangle's.
type Wide = [i64; 4];
const NOWHERE: Wide = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
/// How near the farthest ground a part reaches the rim, mm.
const RIM: u64 = 500;

fn join(a: Wide, b: Wide) -> Wide {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

fn wide(bounds: &[Wide]) -> Wide {
    bounds.iter().fold(NOWHERE, |w, b| join(w, *b))
}

/// Where a piece is: its node, the open ground's square and its box.
type First = (Id, Option<(i32, i32)>, Wide);

/// What tells the outside from the parts behind locks.
struct Size {
    /// Its pieces of open ground, and all.
    open: u32,
    all: u32,
    /// How far it reaches on the widest ground.
    wide: Wide,
    /// Its first piece by where that is.
    first: Option<First>,
}

impl Default for Size {
    fn default() -> Size {
        Size {
            open: 0,
            all: 0,
            wide: NOWHERE,
            first: None,
        }
    }
}

/// Puts `from` at 0 and every part that locked doors join to it as many doors away as the fewest between; those parts.
fn spread(
    from: u32,
    next: &BTreeMap<u32, BTreeSet<u32>>,
    level: &mut BTreeMap<u32, u32>,
) -> Vec<u32> {
    level.insert(from, 0);
    let mut parts = vec![from];
    let mut k = 0;
    while let Some(&p) = parts.get(k) {
        k += 1;
        let on = level[&p] + 1;
        for &q in next.get(&p).into_iter().flatten() {
            if let Entry::Vacant(e) = level.entry(q) {
                e.insert(on);
                parts.push(q);
            }
        }
    }
    parts
}

/// The map for one body, by the doors it may open: its parts with the locked doors shut that this body can't undo, and
/// through which of those everybody goes, from a part to a part ([`Map::past`]).
#[derive(Clone, Debug)]
pub(crate) struct Past {
    pub(crate) part: Vec<u32>,
    next: BTreeMap<u32, BTreeSet<u32>>,
}

impl Past {
    /// `parts` are joined, each to the others: something between them was opened.
    pub(crate) fn join(&mut self, parts: BTreeSet<u32>) {
        // By way of the first of them.
        let Some(first) = parts.first().copied() else {
            return;
        };
        for p in parts.iter().filter(|p| **p != first) {
            self.next.entry(*p).or_default().insert(first);
        }
        self.next.entry(first).or_default().extend(parts);
    }

    /// The parts that the body may come to from `from`, those among them.
    pub(crate) fn comes_to(&self, from: impl IntoIterator<Item = u32>) -> BTreeSet<u32> {
        let mut all: BTreeSet<u32> = from.into_iter().collect();
        let mut on: Vec<u32> = all.iter().copied().collect();
        while let Some(p) = on.pop() {
            let next = self.next.get(&p).into_iter().flatten();
            on.extend(next.copied().filter(|q| all.insert(*q)));
        }
        all
    }

    /// Whether the body gets to one of the parts `to` from each of `comes`: a door that it goes out by and not in again
    /// never leaves it where it can't.
    pub(crate) fn always(&self, comes: &BTreeSet<u32>, to: &BTreeSet<u32>) -> bool {
        let gets = |p: &u32| !self.comes_to([*p]).is_disjoint(to);
        !comes.is_empty() && comes.iter().all(gets)
    }
}

/// The last [`Levels`] asked of a map, kept until the map or its locked doors change.
#[derive(Debug, Default)]
pub(super) struct Kept(Mutex<Option<Arc<Levels>>>);

impl Clone for Kept {
    fn clone(&self) -> Kept {
        Kept(Mutex::new(
            self.0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone(),
        ))
    }
}

impl Map {
    /// Whether `locks` keep `who` from crossing link `l` from its end `side`.
    pub(super) fn keeps_out(&self, (who, locks): (Id, &Arc<Locks>), l: u32, side: usize) -> bool {
        let door = self.links[l as usize].door;
        let Some(lock) = door.and_then(|d| locks.0.get(&d)) else {
            return false;
        };
        !lock.keys.contains(&who) && !self.leads_out(locks, l, side)
    }

    /// Whether `who` may cross the doorway of `door` from its end `side`, as `locks` stand.
    pub fn lets(&self, by: (Id, &Arc<Locks>), door: Id, side: usize) -> bool {
        let at = |l: &super::LinkRec| !l.gone && l.door == Some(door);
        let l = self.links.iter().position(at);
        l.is_none_or(|l| !self.keeps_out(by, l as u32, side))
    }

    /// The map for the body `by` names, with abilities `has`, as its locks stand.
    pub(crate) fn past(&self, has: Mask, by: (Id, &Arc<Locks>)) -> Past {
        let shut = |l: &super::LinkRec| {
            let lock = l.door.and_then(|d| by.1.0.get(&d));
            lock.is_some_and(|k| !k.keys.contains(&by.0))
        };
        let part = self.parts_by(&|l| l.lets(has) && !shut(l));
        let on = |end: &[u32]| {
            let first = end.first();
            first.map(|&p| part[self.portals[p as usize].pieces[0] as usize])
        };
        let mut next: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
        for (k, l) in self.links.iter().enumerate() {
            if l.gone || !l.lets(has) || !shut(l) {
                continue;
            }
            for side in [0, 1] {
                if let (Some(a), Some(b)) = (on(&l.ends[side]), on(&l.ends[1 - side]))
                    && !self.keeps_out(by, k as u32, side)
                {
                    next.entry(a).or_default().insert(b);
                }
            }
        }
        Past { part, next }
    }

    /// Whether crossing link `l` from its end `side` leads toward the outside.
    fn leads_out(&self, locks: &Locks, l: u32, side: usize) -> bool {
        let levels = self.levels(locks);
        let at = |k: usize| {
            let first = self.links[l as usize].ends[k].first();
            first.map(|&p| levels.of[self.portals[p as usize].pieces[0] as usize])
        };
        matches!((at(side), at(1 - side)), (Some(here), Some(there)) if here > there)
    }

    fn levels(&self, locks: &Locks) -> Arc<Levels> {
        let mut kept = self.locked.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(l) = kept.as_ref()
            && l.doors.iter().eq(locks.0.keys())
        {
            return Arc::clone(l);
        }
        let made = Arc::new(self.levels_of(locks));
        *kept = Some(Arc::clone(&made));
        made
    }

    fn levels_of(&self, locks: &Locks) -> Levels {
        let locked = |l: &super::LinkRec| l.door.is_some_and(|d| locks.0.contains_key(&d));
        let crossed = |l: &super::LinkRec| {
            !l.gone && l.blocked.is_none() && needs(l.kind) & !(HANDS | CLIMB) == 0
        };
        let part = self.parts_by(&|l| crossed(l) && !locked(l));
        let mut next: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
        for l in self.links.iter().filter(|l| crossed(l) && locked(l)) {
            let on = |k: usize| {
                let first = l.ends[k].first();
                first.map(|&p| part[self.portals[p as usize].pieces[0] as usize])
            };
            if let (Some(a), Some(b)) = (on(0), on(1)) {
                next.entry(a).or_default().insert(b);
                next.entry(b).or_default().insert(a);
            }
        }
        let mut level: BTreeMap<u32, u32> = BTreeMap::new();
        let mut group: Vec<Vec<u32>> = Vec::new();
        for &p in part.iter() {
            if !level.contains_key(&p) {
                group.push(spread(p, &next, &mut level));
            }
        }
        // Where no locked door leads out of a part there is nothing to find.
        for parts in group.iter().filter(|g| g.len() > 1) {
            let outside = self.outside(&part, parts);
            for p in parts {
                level.remove(p);
            }
            spread(outside, &next, &mut level);
        }
        Levels {
            doors: locks.0.keys().copied().collect(),
            of: part.iter().map(|p| level[p]).collect(),
        }
    }

    /// Which of these parts, joined by locked doors, is outside. Told from the world alone, not from how the map was
    /// built.
    fn outside(&self, part: &[u32], parts: &[u32]) -> u32 {
        let of: BTreeSet<u32> = parts.iter().copied().collect();
        let pieces: Vec<usize> = (0..part.len()).filter(|&q| of.contains(&part[q])).collect();
        // The ground most of them stand on, and how far it reaches: x and z, the least and the most.
        let mut grounds: BTreeMap<Id, u32> = BTreeMap::new();
        for &q in &pieces {
            let at = &self.pieces[q].at;
            *grounds.entry(at.node).or_default() += u32::from(at.square.is_some());
        }
        let ground = grounds.iter().max_by_key(|(n, k)| (**k, **n));
        let ground = ground.map(|(n, _)| *n);
        let mut sizes: BTreeMap<u32, Size> = BTreeMap::new();
        for q in pieces {
            let (piece, s) = (&self.pieces[q], sizes.entry(part[q]).or_default());
            let at = (piece.at.node, piece.at.square, wide(&piece.bounds));
            s.open += u32::from(piece.at.square.is_some());
            s.all += 1;
            if s.first.is_none_or(|f| at < f) {
                s.first = Some(at);
            }
            if Some(at.0) == ground && at.1.is_some() {
                s.wide = join(s.wide, at.2);
            }
        }
        let whole = sizes.values().fold(NOWHERE, |w, s| join(w, s.wide));
        let rank = |s: &Size| {
            let sides = (0..4).filter(|&k| s.wide[k].abs_diff(whole[k]) <= RIM);
            (sides.count(), s.open, s.all, Reverse(s.first))
        };
        let most = sizes.iter().max_by_key(|(_, s)| rank(s));
        most.map_or(parts[0], |(p, _)| *p)
    }

    /// The first link of the last search's way that `by` may not cross, and why.
    pub(super) fn first_shut(
        &self,
        tree: &replica::tree::Tree,
        chain: &[(u32, u32)],
        by: By<'_>,
    ) -> Option<(u32, &'static str)> {
        chain.iter().find_map(|&(p, via)| {
            if via == NONE || via & LINK == 0 {
                return None;
            }
            let near = 1 - self.portals[p as usize].side as usize;
            let l = via & !LINK;
            self.refuse(tree, l, near, by).map(|why| (l, why))
        })
    }
}
