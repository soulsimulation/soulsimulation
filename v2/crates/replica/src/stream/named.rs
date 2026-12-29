//! Large grounds in a copy of the public's world that is followed entry by entry (#10197): a world's saved history. Each
//! of its bundles holds the world's whole public state, one bundle for each minute in which something happened, and so
//! each held a large ground's tiles: 86 MB at 4 km a side, and twice that in a fork's, more than a bundle may unpack to.
//!
//! Here such a ground's field of tiles is its sheets' names, as in the stream ([`super::far`]), in the copy's state and
//! in every entry told to it; the sheets and squares are files beside the bundles. An entry that changes tiles is told
//! as the field's new value, a few hundred bytes. The files come to hand as the entries are told
//! ([`Named::take`]), to be stored before a bundle that names them.
//!
//! Which grounds: those in a world that keeps tiles in blocks, open to everyone, and large as they stand
//! ([`super::far::large`]). It follows from the ground alone, whatever it was before, so a history made again from the
//! log says the same. An entry that ends it tells the tiles whole again, and the entry that turns a world made before
//! there were blocks ([`crate::tree::F_IN_BLOCKS`]) tells the names of the grounds that are large already
//! ([`Named::turned`]): the copy holds their tiles until then, also in the middle of a minute. One that turns it back
//! tells those grounds' tiles whole, and none is named from there on.

use super::far::{Far, File, TILE_SIZE, TILES};
use crate::effects::{
    Body, Change, ChangeRec, Effect, Envelope, NodeState, Refusal, State, TransferRec,
};
use crate::encode::Value;
use crate::ids::{Hash, Id};
use crate::tree::F_IN_BLOCKS;
use crate::world_model::Audience;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

type R<T> = Result<T, Refusal>;
type Fields = BTreeMap<u64, Value>;

/// The large grounds as they stand, tiles and names.
#[derive(Default)]
pub struct Named {
    of: BTreeMap<Id, (Arc<Fields>, Far)>,
    /// Files of grounds no longer large, not taken yet.
    left: Vec<File>,
    /// The world was turned back: no ground is named.
    off: bool,
}

/// A node's tiles and their size, all that a large ground is told by.
fn tiles(of: &Fields) -> Fields {
    let mut out = BTreeMap::new();
    for k in [TILE_SIZE, TILES] {
        out.extend(of.get(&k).map(|v| (k, v.clone())));
    }
    out
}

impl Named {
    /// Names the large grounds of `state` in place of their tiles.
    pub fn begin(&mut self, state: &mut State) -> R<()> {
        let flying = state.in_flight.values_mut().flat_map(|f| &mut f.nodes);
        for (id, n) in state.nodes.iter_mut().chain(flying) {
            self.node(*id, n)?;
        }
        Ok(())
    }

    /// Whether `e` is the entry that turns the world whose root is `root`: to tiles in blocks, or back.
    pub fn turns(e: &Effect, root: Id) -> Option<bool> {
        changes(&e.body).iter().find_map(|c| match &c.change {
            Change::Set {
                node,
                field: F_IN_BLOCKS,
                to,
                ..
            } if *node == root => Some(*to == crate::tree::mark()),
            _ => None,
        })
    }

    /// What is told after `e`, the entry that turns the world, to `public`, the copy before it, at the same place in the
    /// log: an entry for every ground that is large, for an entry writes its own node alone. It holds the ground's names
    /// in place of the tiles that the copy holds; turned back (`on` not), the tiles in place of the names.
    pub fn turned(&mut self, e: &Effect, public: &State, on: bool) -> R<Vec<Effect>> {
        self.off = !on;
        let mut now = Vec::new();
        if self.off {
            for (id, (fields, mut far)) in std::mem::take(&mut self.of) {
                self.left.extend(far.take());
                // One that is on its way comes with its tiles.
                if public.nodes.contains_key(&id) {
                    now.extend(fields.get(&TILES).map(|v| (id, v.clone())));
                }
            }
        }
        for (id, n) in public.nodes.iter().filter(|_| on) {
            if n.audience == Audience::Everyone && n.fields.contains_key(&TILES) {
                let named = self.now(*id, &Arc::new(tiles(&n.fields)))?;
                now.extend(named.map(|v| (*id, v)));
            }
        }
        let told = now.into_iter().map(|(node, v)| Effect {
            envelope: Envelope { node, ..e.envelope },
            body: Body::Changes(vec![ChangeRec {
                change: set(node, v),
                rest: BTreeMap::new(),
            }]),
            events: None,
            rest: BTreeMap::new(),
        });
        Ok(told.collect())
    }

    fn node(&mut self, id: Id, n: &mut NodeState) -> R<()> {
        if n.audience != Audience::Everyone || !n.fields.contains_key(&TILES) {
            return Ok(());
        }
        // Moved out and back, never copied: the tiles are most of the state.
        let mut had = BTreeMap::new();
        for k in [TILE_SIZE, TILES] {
            had.extend(n.fields.remove(&k).map(|v| (k, v)));
        }
        let had = Arc::new(had);
        let named = self.now(id, &had)?;
        let mut back = Arc::try_unwrap(had).unwrap_or_else(|a| match &named {
            Some(_) => BTreeMap::from_iter(a.get(&TILE_SIZE).map(|v| (TILE_SIZE, v.clone()))),
            None => (*a).clone(),
        });
        back.extend(named.map(|v| (TILES, v)));
        n.fields.extend(back);
        Ok(())
    }

    /// The names of the ground `id`, whose tiles are `now`; none when it is not large.
    fn now(&mut self, id: Id, now: &Arc<Fields>) -> R<Option<Value>> {
        if self.off {
            return Ok(None);
        }
        let (_, mut far) = self.of.remove(&id).unwrap_or_default();
        let named = far.field(id, now, false)?;
        match &named {
            Some(_) => {
                self.of.insert(id, (Arc::clone(now), far));
            }
            None => self.left.extend(far.take()),
        }
        Ok(named)
    }

    /// What is told instead of `list`, entries told one after the other to `public`, the copy as it is before them; none
    /// for the entries as they are.
    pub fn told(&mut self, list: &[Effect], public: &State) -> R<Option<Vec<Effect>>> {
        // The grounds that this may make large, and the tiles of those still small as the changes so far leave them.
        let (mut may, mut small) = (BTreeSet::new(), BTreeMap::new());
        for c in list.iter().flat_map(|e| changes(&e.body)) {
            match &c.change {
                Change::Set {
                    node,
                    field: TILES | TILE_SIZE,
                    ..
                }
                | Change::Rows {
                    node,
                    field: TILES,
                    len: Some(_),
                    ..
                } => {
                    may.insert(*node);
                }
                Change::Create { node, fields, .. } if fields.contains_key(&TILES) => {
                    may.insert(*node);
                }
                _ => {}
            }
        }
        let mut out: Option<Vec<Effect>> = None;
        for (i, e) in list.iter().enumerate() {
            let mut new: Vec<(usize, Change)> = Vec::new();
            // Tiles named, or whole again, by a change that is not to the tiles: told after it, at the entry's end, for
            // the entry's events count its changes.
            let mut after = BTreeMap::new();
            for (k, c) in changes(&e.body).iter().enumerate() {
                let mut one = self.change(&c.change, public, &may, &mut small)?;
                if let Change::Set {
                    node,
                    field: TILE_SIZE,
                    ..
                } = &c.change
                {
                    after.extend(one.map(|c| (*node, c)));
                    continue;
                }
                // The copy still holds the tiles as `after` has not told them yet: rows go into tiles, never into names,
                // so where the tiles are whole again the first rows after it are told as the tiles they leave.
                if let Some(node) = ground_of(&c.change)
                    && after.remove(&node).is_some()
                    && one.is_none()
                    && matches!(c.change, Change::Rows { .. })
                {
                    let now = small.get(&node).and_then(|f| f.get(&TILES));
                    one = now.map(|v| set(node, v.clone()));
                }
                new.extend(one.map(|c| (k, c)));
            }
            if new.is_empty() && after.is_empty() {
                continue;
            }
            let told = &mut out.get_or_insert_with(|| list.to_vec())[i];
            let (Body::Changes(cs) | Body::Transfer(TransferRec::Arrive { carried: cs, .. })) =
                &mut told.body
            else {
                unreachable!("read above")
            };
            for (k, change) in new {
                cs[k].change = change;
            }
            cs.extend(after.into_values().map(|change| ChangeRec {
                change,
                rest: BTreeMap::new(),
            }));
        }
        Ok(out)
    }

    /// What is told instead of one change; none for the change as it is.
    fn change(
        &mut self,
        c: &Change,
        public: &State,
        may: &BTreeSet<Id>,
        small: &mut BTreeMap<Id, Fields>,
    ) -> R<Option<Change>> {
        let (id, now) = match c {
            Change::Create {
                node,
                kind,
                pose,
                audience,
                fields,
            } => {
                self.gone(*node);
                small.remove(node);
                if *audience != Audience::Everyone || !fields.contains_key(&TILES) {
                    return Ok(None);
                }
                let now = Arc::new(tiles(fields));
                let Some(named) = self.now(*node, &now)? else {
                    small.extend(Arc::try_unwrap(now).map(|f| (*node, f)));
                    return Ok(None);
                };
                let mut fields: Fields = fields
                    .iter()
                    .filter(|(k, _)| **k != TILES)
                    .map(|(k, v)| (*k, v.clone()))
                    .collect();
                fields.insert(TILES, named);
                return Ok(Some(Change::Create {
                    node: *node,
                    kind: kind.clone(),
                    pose: *pose,
                    audience: *audience,
                    fields,
                }));
            }
            Change::Remove { node } => {
                self.gone(*node);
                small.remove(node);
                return Ok(None);
            }
            Change::Set {
                node,
                field: field @ (TILES | TILE_SIZE),
                to,
                ..
            } => {
                let Some(mut now) = self.tiles_of(*node, public, small, Some(*field)) else {
                    return Ok(None);
                };
                now.insert(*field, to.clone());
                (*node, now)
            }
            Change::Rows {
                node,
                field: TILES,
                rows,
                len,
            } if may.contains(node) || self.of.contains_key(node) => {
                let Some(mut now) = self.tiles_of(*node, public, small, Some(TILES)) else {
                    return Ok(None);
                };
                let was = self.of.get(node).map(|(f, _)| &**f);
                let was = was.or_else(|| small.get(node)).or_else(|| {
                    let n = public.nodes.get(node)?;
                    Some(&n.fields)
                });
                let was = was.and_then(|f| f.get(&TILES));
                now.insert(TILES, crate::effects::rows_into(was, rows, *len)?);
                (*node, now)
            }
            _ => return Ok(None),
        };
        let (held, now) = (self.of.contains_key(&id), Arc::new(now));
        let named = self.now(id, &now)?;
        let whole = match (named, held) {
            (Some(v), _) => return Ok(Some(set(id, v))),
            // It was large and is not: its tiles again, whole.
            (None, true) => now.get(&TILES).cloned(),
            (None, false) => None,
        };
        small.extend(Arc::try_unwrap(now).map(|f| (id, f)));
        Ok(whole.map(|v| set(id, v)))
    }

    /// The ground's tiles and their size as they stand, without the field `but`, which is given anew; none when `node` is
    /// no node everyone may see.
    fn tiles_of(
        &self,
        node: Id,
        public: &State,
        small: &BTreeMap<Id, Fields>,
        but: Option<u64>,
    ) -> Option<Fields> {
        let of = match (self.of.get(&node), small.get(&node)) {
            (Some((f, _)), _) => f,
            (None, Some(f)) => f,
            (None, None) => {
                let n = public.nodes.get(&node)?;
                if n.audience != Audience::Everyone {
                    return None;
                }
                &n.fields
            }
        };
        let kept = [TILE_SIZE, TILES].into_iter().filter(|k| Some(*k) != but);
        Some(
            kept.filter_map(|k| of.get(&k).map(|v| (k, v.clone())))
                .collect(),
        )
    }

    fn gone(&mut self, node: Id) {
        if let Some((_, mut far)) = self.of.remove(&node) {
            self.left.extend(far.take());
        }
    }

    /// The files named since the last take, to be stored before anything that names them.
    pub fn take(&mut self) -> Vec<File> {
        let mut out = std::mem::take(&mut self.left);
        out.extend(self.of.values_mut().flat_map(|(_, far)| far.take()));
        out
    }

    /// Every file that the large grounds name as they stand.
    pub fn named(&self) -> BTreeSet<Hash> {
        self.of.values().flat_map(|(_, far)| far.named()).collect()
    }
}

/// The changes an entry carries.
fn changes(b: &Body) -> &[ChangeRec] {
    match b {
        Body::Changes(cs) => cs,
        Body::Transfer(TransferRec::Arrive { carried, .. }) => carried,
        _ => &[],
    }
}

/// The node whose tiles `c` gives anew, or takes away.
fn ground_of(c: &Change) -> Option<Id> {
    match c {
        Change::Create { node, .. }
        | Change::Remove { node }
        | Change::Set {
            node, field: TILES, ..
        }
        | Change::Rows {
            node, field: TILES, ..
        } => Some(*node),
        _ => None,
    }
}

fn set(node: Id, to: Value) -> Change {
    Change::Set {
        node,
        field: TILES,
        to,
        by: None,
    }
}
