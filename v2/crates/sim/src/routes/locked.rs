//! Which way a locked door keeps out (#11442).
//!
//! With every locked door shut the map falls into parts. Outside is the part with the most open ground; every other is as
//! many locks away from it as the fewest that lie between. Through a lock toward fewer everybody goes; through one the
//! other way, or between two parts equally far in, only who may undo it. So from every part there is a way out, through
//! two doors one behind the other and out of a yard with a locked gate too, and nobody is ever shut in. Parts that no
//! way joins to that ground (an island) have an outside of their own, found the same way.

use super::{CLIMB, HANDS, LINK, Map, Mask, NONE, needs};
use crate::links::locks::Locks;
use replica::ids::Id;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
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
        // Each part's pieces of open ground and its pieces, and the parts a locked door leads to from it.
        let mut size: BTreeMap<u32, (u32, u32)> = BTreeMap::new();
        for (q, &p) in part.iter().enumerate() {
            let s = size.entry(p).or_default();
            s.0 += u32::from(self.pieces[q].at.square.is_some());
            s.1 += 1;
        }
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
        let mut order: Vec<u32> = size.keys().copied().collect();
        order.sort_by_key(|p| (std::cmp::Reverse(size[p]), *p));
        let mut level: BTreeMap<u32, u32> = BTreeMap::new();
        for outside in order {
            if level.contains_key(&outside) {
                continue;
            }
            level.insert(outside, 0);
            let mut from = VecDeque::from([outside]);
            while let Some(p) = from.pop_front() {
                let on = level[&p] + 1;
                for &q in next.get(&p).into_iter().flatten() {
                    if let std::collections::btree_map::Entry::Vacant(e) = level.entry(q) {
                        e.insert(on);
                        from.push_back(q);
                    }
                }
            }
        }
        Levels {
            doors: locks.0.keys().copied().collect(),
            of: part.iter().map(|p| level[p]).collect(),
        }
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
