//! The log as the public has it (#8861): the world's entries with what is in a closed container left out, for the
//! saved bundles. What is inside is asked of the event index's rule ([`super::events`], #8837), entry by entry, as the
//! world stood at each.
//!
//! - **An entry about things in the open** is passed on as it is. One about things inside is not; of one about both,
//!   the changes to those in the open are kept, and an event is kept as the index keeps its row.
//! - **A thing put inside** is taken out of the public's world where it lands: a removal by the world with no event,
//!   which says neither where it went nor who put it there.
//! - **A thing taken out** comes into the public's world where it lands, with what it holds: made there, by who took it.
//! - **What passes between two closed places** is not told.
//!
//! The public's world is a copy without those things, so the entries given here apply to it, each after the last, and
//! a reader that applies them to a snapshot of it has what the public may see. No entry given here is one that copy
//! refuses (#8938):
//!
//! - **A link from a node in the open to a thing inside** goes from the copy with the thing, and is made again, by
//!   the world, when the thing comes out, whenever it was first made; if its owner is in flight then, when that lands.
//! - **A thing in flight that the public saw leave**, whose old place or whose destination then goes inside, is put
//!   back where it was first (a return), so it goes or stays as a thing whose leaving was never told.
//! - **A thing whose leaving was not told** is shown where it was until it lands: gone if it lands inside, moved by a
//!   leave and an arrive told together if it lands in the open after all. A leave is told only when the copy has the
//!   thing and, in this zone, the place it goes to; a link only when the copy has its ends (#8954).
//! - **A thing shown where it was, whose holder the copy has in flight when it lands**: that flight is put back
//!   first, so the thing is taken from its holder or moved from it, and is in the copy once.
//! - **A link owned by a thing in flight that the copy shows where it was**, lost when its other end went inside and
//!   came out meanwhile, is made again when its owner lands or comes back.
//! - **A link that a thing in flight carries to a thing gone inside meanwhile** ends when the first lands or comes back,
//!   and is made again when the other comes out (#3915).
//!
//! Cost: for an entry of things in the open, a walk up to the root for each node it names. The whole world is kept
//! beside the public's copy, so that a thing taken out is known; a world with no closed kind keeps none.

use std::collections::{BTreeMap, BTreeSet};

use crate::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Event, Flight, Header, LinkState,
    NodeState, Refusal, Rest, State, TimerRec, TransferRec,
};
#[cfg(test)]
use crate::encode::encode;
use crate::encode::{Name, Value};
use crate::ids::Id;
use crate::kinds::on_top::At;
use crate::kinds::solid::F_SOLIDS;
use crate::pose::Pose;
use crate::world_model::{End, plain};

use super::events::{ClosedKinds, KeptFields, Places, Shut, at_of, pose_of, silent};

type R<T> = Result<T, Refusal>;

/// What the public is told instead of an entry; none for the entry as it is.
pub type Told = Option<Vec<Effect>>;

/// The whole world beside the public's copy of it, followed entry by entry.
pub struct Shown {
    closed: ClosedKinds,
    /// The fields the public is not told, by plain kind; none when the public's copy was begun with them
    /// ([`Shown::keeping`]).
    kept: Option<BTreeMap<String, BTreeSet<u64>>>,
    world: State,
}

/// Adds to `kept` the kept fields of a kind a creator made in the world (`crate::kinds::defined`), from the fields of
/// its definition's node, of kind `kind`: nothing for any other node, or a record that does not read. A kind's
/// revisions share a plain name: what any of them keeps stays kept. (A creator's kind is never a closed container:
/// its record has no such section.)
fn learn(kept: &mut BTreeMap<String, BTreeSet<u64>>, kind: &str, fields: &BTreeMap<u64, Value>) {
    use crate::kinds::defined;
    if !defined::is_definition(kind) {
        return;
    }
    let Some(Value::Bytes(bytes)) = fields.get(&defined::ENTRY) else {
        return;
    };
    if bytes.is_empty() {
        return;
    }
    let d = match defined::named(fields) {
        Some(full) => defined::stored(full, bytes),
        None => defined::read(bytes, &|_| false)
            .ok()
            .map(std::sync::Arc::new),
    };
    let Some(d) = d else { return };
    let name = plain(&d.full);
    let new = crate::unnamed::kept_fields(&d.entry);
    if !new.is_empty() {
        kept.entry(name.to_owned()).or_default().extend(new);
    }
}

/// The kind of each node `effects` make, an arrival's among them.
fn kinds_made(effects: &[&Effect]) -> BTreeMap<Id, Name> {
    let mut out = BTreeMap::new();
    for e in effects {
        let changes = match &e.body {
            Body::Changes(cs) => cs.as_slice(),
            Body::Transfer(TransferRec::Arrive { carried, .. }) => carried.as_slice(),
            _ => &[],
        };
        for c in changes {
            if let Change::Create { node, kind, .. } = &c.change {
                out.insert(*node, kind.clone());
            }
        }
    }
    out
}

impl Shown {
    /// `world` as it stands, and the public's copy of it.
    pub fn new(world: State, closed: ClosedKinds) -> (Shown, State) {
        Shown::keeping(world, closed, None)
    }

    /// [`Shown::new`], the public's copy without the fields `kept` names when given, and then without the kept
    /// fields of the kinds a creator defined in the world too.
    pub fn keeping(world: State, closed: ClosedKinds, kept: Option<KeptFields>) -> (Shown, State) {
        let mut kept = kept.map(|k| BTreeMap::clone(&k));
        if let Some(kept) = &mut kept {
            let root = world
                .nodes
                .values()
                .filter(|n| n.parent == Some(world.root));
            for n in root {
                learn(kept, n.kind.as_str(), &n.fields);
            }
        }
        let mut public = world.clone();
        if let Some(kept) = kept.as_ref().filter(|k| !k.is_empty()) {
            let flying = public
                .in_flight
                .values_mut()
                .flat_map(|f| f.nodes.values_mut());
            for n in public.nodes.values_mut().chain(flying) {
                if let Some(fields) = kept.get(plain(n.kind.as_str())) {
                    n.fields.retain(|f, _| !fields.contains(f));
                }
            }
        }
        let inside = {
            let places = Places::new(&world, &closed);
            let live = world.nodes.keys();
            live.filter(|n| places.inside(**n)).copied().collect()
        };
        leave_out(&mut public, &inside);
        {
            // A flight into a closed place, or out of one (its thing was inside: #8981), is not the public's; nor one
            // out of a closed container that is itself in flight now, or out of a place in one (`Places` reads only
            // what is not in flight).
            let places = Places::new(&world, &closed);
            let root = public.root;
            let flying_shut = |from: Id| {
                let mut seen = BTreeSet::new();
                let mut at = Some(from);
                while let Some(id) = at.filter(|id| seen.insert(*id)) {
                    let Some(n) = world.in_flight.values().find_map(|f| f.nodes.get(&id)) else {
                        return false;
                    };
                    if closed.contains(plain(n.kind.as_str())) {
                        return true;
                    }
                    at = n.parent;
                }
                false
            };
            let flights = &mut public.in_flight;
            flights.retain(|_, f| {
                let from = left(f, root);
                let (to, was) = (At::from(&f.pose), f.nodes.get(&f.root).and_then(at_of));
                !places.takes(f.pose.frame.node, Some(to))
                    && !places.takes(from, was)
                    && !flying_shut(from)
            });
        }
        for f in public.in_flight.values_mut() {
            strip(f, &closed);
        }
        // A flight whose old place the copy lacks could not be told to come back: left out until it lands.
        loop {
            let has = |n: &Id| {
                let flying = |f: &Flight| f.nodes.contains_key(n);
                public.nodes.contains_key(n) || public.in_flight.values().any(flying)
            };
            let lost = |f: &Flight| !has(&left(f, public.root));
            let flights = public.in_flight.iter();
            let lost: Vec<Id> = flights.filter(|(_, f)| lost(f)).map(|(t, _)| *t).collect();
            if lost.is_empty() {
                break;
            }
            public.in_flight.retain(|t, _| !lost.contains(t));
        }
        // A link is in the copy while both its ends are (#3915): one at a thing the copy begins without is made once
        // that thing is in it.
        let half = |l: &LinkState| {
            let lacks = |n: &Id| !holds_node(&public, n) && holds_node(&world, n);
            l.ends.iter().any(lacks)
        };
        let flying = public.in_flight.values().flat_map(|f| f.links.iter());
        let lost: BTreeSet<Id> = public
            .links
            .iter()
            .chain(flying)
            .filter(|(_, l)| half(l))
            .map(|(id, _)| *id)
            .collect();
        public.links.retain(|id, _| !lost.contains(id));
        for f in public.in_flight.values_mut() {
            f.links.retain(|id, _| !lost.contains(id));
        }
        let shown = Shown {
            closed,
            kept,
            world,
        };
        (shown, public)
    }

    /// The whole world, what is inside closed containers with it.
    pub fn world(&self) -> &State {
        &self.world
    }

    /// Follows entry `e`: none when the public is told it as it is, else what it is told instead, to be applied in
    /// order to `public`, its copy before `e`. Each has `e`'s sequence and time; there is more than one when a thing
    /// comes out with what is not everyone's in it or with links to it, when flights are put back before a thing goes
    /// in or lands, and when a leave is told with its arrive.
    pub fn follow(&mut self, header: &Header, e: &Effect, public: &State) -> R<Told> {
        let told = match &e.body {
            Body::Changes(changes) => match self.turned(header, e, changes, public)? {
                Some(told) => Some(told),
                None => self.changes(e, changes, public, &BTreeSet::new()),
            },
            Body::Transfer(t) => self.transfer(header, e, t, public)?,
            Body::Timers(timers) => self.timers(e, timers, public),
            Body::Time(_) => None,
        };
        let told = self.unkept(e, told);
        if let (Some(kept), Body::Changes(cs)) = (&mut self.kept, &e.body) {
            for c in cs {
                if let Change::Create { kind, fields, .. } = &c.change {
                    learn(kept, kind.as_str(), fields);
                }
            }
        }
        self.world.apply_entry(header, e)?;
        Ok(told)
    }

    /// `told`, what the public is told instead of `e` (none: `e` as it is), without the fields kept from it
    /// ([`crate::unnamed::entry_unkept`]), by the kind of each node as the world has it before `e`, or as the entry
    /// makes it.
    fn unkept(&self, e: &Effect, told: Told) -> Told {
        let Some(kept) = self.kept.as_ref().filter(|k| !k.is_empty()) else {
            return told;
        };
        let all: Vec<&Effect> = match &told {
            Some(t) => t.iter().chain([e]).collect(),
            None => vec![e],
        };
        let made = kinds_made(&all);
        let keeps = |node: Id, field: u64| {
            let flying = || {
                self.world
                    .in_flight
                    .values()
                    .find_map(|f| f.nodes.get(&node))
            };
            let kind = made
                .get(&node)
                .or_else(|| self.world.nodes.get(&node).map(|n| &n.kind))
                .or_else(|| flying().map(|n| &n.kind));
            kind.and_then(|k| kept.get(plain(k.as_str())))
                .is_some_and(|f| f.contains(&field))
        };
        match told {
            Some(t) => {
                let cut = t
                    .iter()
                    .filter_map(|e| crate::unnamed::entry_unkept(e, &keeps));
                Some(cut.collect())
            }
            None => {
                let mut writes = false;
                crate::unnamed::entry_writes(e, &mut |n, f| writes |= keeps(n, f));
                writes.then(|| {
                    crate::unnamed::entry_unkept(e, &keeps)
                        .into_iter()
                        .collect()
                })
            }
        }
    }

    fn places(&self) -> Places<'_> {
        Places::new(&self.world, &self.closed)
    }

    /// What is told of an entry that puts a thing on top of a closed container out of it, or into it from on top, with
    /// no leave: moved about there, or as the container's own boxes change. None for any other entry. One that goes in
    /// is taken out of the public's world, as one put inside is; one that comes out on top is made there, with what it
    /// holds, as the world has it after the entry; then the rest of the entry, without its changes to either.
    fn turned(
        &self,
        header: &Header,
        e: &Effect,
        changes: &[ChangeRec],
        public: &State,
    ) -> R<Told> {
        if !self.closed.tells_tops() {
            return Ok(None);
        }
        let (before, mut places) = (self.places(), self.places());
        let mut asked = BTreeSet::new();
        for c in changes {
            match &c.change {
                Change::Reparent { node, .. } => {
                    asked.insert(*node);
                }
                Change::Motion(m) => {
                    asked.insert(m.node);
                }
                Change::Set { node, field, .. } if *field == F_SOLIDS && before.has_top(*node) => {
                    let nodes = self.world.nodes.iter();
                    let on = nodes.filter(|(_, n)| n.parent == Some(*node));
                    asked.extend(on.map(|(id, _)| *id));
                }
                _ => {}
            }
        }
        asked.retain(|n| before.at_one(*n));
        if asked.is_empty() {
            return Ok(None);
        }
        places.follow(&e.body);
        asked.retain(|n| before.inside(*n) != places.inside(*n));
        if asked.is_empty() {
            return Ok(None);
        }
        // Rare (a creator moves a thing about in a container): whole copies are made of both worlds.
        let (mut after, mut copy) = (self.world.clone(), public.clone());
        after.apply_entry(header, e)?;
        let places = Places::new(&after, &self.closed);
        let (mut out, mut about) = (Vec::new(), BTreeSet::new());
        for state in [&self.world, &after] {
            for n in asked.iter().filter(|n| state.nodes.contains_key(n)) {
                about.extend(state.subtree(*n)?);
            }
        }
        for n in &asked {
            let told = match after.nodes.get(n) {
                // Out on top, unless it is under another that is.
                Some(_) if !places.inside(*n) => {
                    if copy.nodes.contains_key(n) {
                        continue;
                    }
                    let f = lifted(header, &after, *n)?;
                    let e = Effect {
                        events: None,
                        ..e.clone()
                    };
                    self.appears(&e, &f, f.pose, (&after, &places), &copy)?
                }
                _ => gone(e, *n, &self.world, &copy),
            };
            for t in &told {
                copy.next = t.envelope.sequence;
                copy.apply_entry(header, t)?;
            }
            out.extend(told);
        }
        match self.changes(e, changes, &copy, &about) {
            Some(rest) => out.extend(rest),
            None => out.push(e.clone()),
        }
        Ok(Some(out))
    }

    /// What is told of an entry of changes; nothing of those to the nodes `about`, told already ([`Shown::turned`]).
    fn changes(
        &self,
        e: &Effect,
        changes: &[ChangeRec],
        public: &State,
        about: &BTreeSet<Id>,
    ) -> Told {
        let mut places = self.places();
        places.follow(&e.body);
        let touched = places.touched(&e.body);
        let inside: Vec<bool> = touched
            .iter()
            .map(|n| n.is_some_and(|n| places.inside(n)))
            .collect();
        let mut keep = kept(&places, &self.world, changes, &inside, public);
        if !about.is_empty() {
            for ((k, c), node) in keep.iter_mut().zip(changes).zip(&touched) {
                let link = |ends: &[Id; 2]| ends.iter().any(|n| about.contains(n));
                *k &= match &c.change {
                    Change::Link { ends, .. } => !link(ends),
                    Change::Unlink { link: l } => {
                        let had = |s: &State| s.links.get(l).is_some_and(|l| link(&l.ends));
                        !had(public) && !had(&self.world)
                    }
                    _ => node.is_none_or(|n| !about.contains(&n)),
                };
            }
        }
        let at = places.inside(e.envelope.node);
        if !at && keep.iter().all(|k| *k) {
            return None;
        }
        if at || !keep.contains(&true) {
            return Some(Vec::new());
        }
        // The numbers of the changes kept, as the events name them.
        let mut number = BTreeMap::new();
        for (i, _) in keep.iter().enumerate().filter(|(_, k)| **k) {
            number.insert(i as u64, number.len() as u64);
        }
        let events: Vec<Event> = e
            .events
            .iter()
            .flatten()
            .filter(|ev| {
                let named = ev.changes.iter().filter_map(|i| {
                    let i = usize::try_from(*i).ok()?;
                    touched.get(i).copied().flatten().map(|_| inside[i])
                });
                !silent(at, named)
            })
            .map(|ev| Event {
                changes: ev
                    .changes
                    .iter()
                    .filter_map(|i| number.get(i).copied())
                    .collect(),
                ..ev.clone()
            })
            .collect();
        let kept = changes.iter().zip(&keep).filter(|(_, k)| **k);
        Some(vec![Effect {
            envelope: e.envelope,
            body: Body::Changes(kept.map(|(c, _)| c.clone()).collect()),
            events: (!events.is_empty()).then_some(events),
            rest: e.rest.clone(),
        }])
    }

    fn timers(&self, e: &Effect, timers: &[TimerRec], public: &State) -> Told {
        if self.places().inside(e.envelope.node) {
            return Some(Vec::new());
        }
        // A timer set where the public could not see it is cleared there too.
        let mut set = BTreeSet::new();
        let known: Vec<bool> = timers
            .iter()
            .map(|t| match t {
                TimerRec::Set { timer, .. } => set.insert(*timer),
                TimerRec::Clear { timer } => {
                    public.timers.contains_key(timer) || set.contains(timer)
                }
            })
            .collect();
        if known.iter().all(|k| *k) {
            return None;
        }
        let kept = timers.iter().zip(&known).filter(|(_, k)| **k);
        let kept: Vec<TimerRec> = kept.map(|(t, _)| t.clone()).collect();
        if kept.is_empty() {
            return Some(Vec::new());
        }
        Some(vec![Effect {
            body: Body::Timers(kept),
            ..e.clone()
        }])
    }

    fn transfer(&self, header: &Header, e: &Effect, t: &TransferRec, public: &State) -> R<Told> {
        let places = self.places();
        let nothing = Some(Vec::new());
        match t {
            // Between two places in the open, as it is. Into a closed one or out of one, told where it lands; so is one
            // to a place the copy lacks (a thing in flight out of a closed place, #8954), which it could not land at.
            TransferRec::Leave {
                node,
                pose,
                lineage,
                zone,
                ..
            } => {
                let here = (*lineage, *zone) == (header.lineage, header.zone);
                let to = pose.frame.node;
                let known = public.nodes.contains_key(node) && (!here || holds_node(public, &to));
                let told = known && !places.inside(*node) && !places.takes(to, Some(pose.into()));
                Ok(if told { None } else { nothing })
            }
            TransferRec::Arrive { transfer, carried } if !carried.is_empty() => {
                let mut places = self.places();
                places.follow(&e.body);
                let inside: Vec<bool> = places
                    .touched(&e.body)
                    .iter()
                    .map(|n| n.is_some_and(|n| places.inside(n)))
                    .collect();
                // A carried link is told as any link is: when both its ends are in the open.
                let keep = kept(&places, &self.world, carried, &inside, public);
                if keep.iter().all(|k| *k) {
                    return Ok(None);
                }
                // What is carried lands inside when the first of it does, the rest being in it.
                let first = carried.iter().find_map(|c| match &c.change {
                    Change::Create { node, .. } => Some(*node),
                    _ => None,
                });
                let shut = match first {
                    Some(node) => places.inside(node),
                    None => places.takes(e.envelope.node, None),
                };
                if !keep.contains(&true) || shut {
                    return Ok(nothing);
                }
                let open = carried.iter().zip(&keep).filter(|(_, k)| **k);
                Ok(Some(vec![Effect {
                    body: Body::Transfer(TransferRec::Arrive {
                        transfer: *transfer,
                        carried: open.map(|(c, _)| c.clone()).collect(),
                    }),
                    ..e.clone()
                }]))
            }
            TransferRec::Arrive { transfer, .. } => {
                let whole = self.world.in_flight.get(transfer);
                // (On top of a container as it left may be in it as it lands: the container's boxes changed since.)
                let takes = |f: &Flight| places.takes(f.pose.frame.node, Some((&f.pose).into()));
                if let Some(had) = public.in_flight.get(transfer)
                    && !whole.is_some_and(takes)
                {
                    return Ok(self.lands(e, *transfer, had, public));
                }
                if public.arrived.contains(transfer) {
                    return Ok(None);
                }
                let Some(f) = whole else {
                    return Ok(nothing);
                };
                let (mut out, back) = unflown(e, &self.world, public, f.root);
                let public = back.as_ref().unwrap_or(public);
                let shown = public.nodes.get(&f.root);
                let rest = match (shown, takes(f)) {
                    (_, true) => gone(e, f.root, &self.world, public),
                    // Its leaving was not told and it lands in the open after all: both are told here.
                    (Some(n), false) => {
                        let leave = Effect {
                            envelope: Envelope {
                                audience: n.audience,
                                node: f.root,
                                ..e.envelope
                            },
                            body: Body::Transfer(TransferRec::Leave {
                                transfer: *transfer,
                                node: f.root,
                                lineage: f.lineage,
                                zone: f.zone,
                                pose: f.pose,
                            }),
                            events: None,
                            rest: Rest::new(),
                        };
                        let mut told = vec![leave, e.clone()];
                        self.relinked(&mut told, e, f, None, public);
                        told
                    }
                    (None, false) => self.appears(e, f, f.pose, (&self.world, &places), public)?,
                };
                out.extend(rest);
                Ok(Some(out))
            }
            TransferRec::Settle { transfer } | TransferRec::Return { transfer, .. } => {
                let whole = self.world.in_flight.get(transfer);
                let settles = matches!(t, TransferRec::Settle { .. });
                // Whether what comes back is inside there.
                let shut = |f: &Flight| {
                    let was = f.nodes.get(&f.root);
                    let to = was.and_then(|n| n.parent);
                    to.is_some_and(|to| places.takes(to, was.and_then(at_of)))
                };
                if let Some(had) = public.in_flight.get(transfer) {
                    let Some(f) = whole.filter(|f| !settles && shut(f)) else {
                        let told = || self.lands(e, *transfer, had, public);
                        return Ok(if settles { None } else { told() });
                    };
                    // Back on top of a container whose boxes are over it by now.
                    let (mut out, back) = unflown(e, &self.world, public, f.root);
                    let public = back.as_ref().unwrap_or(public);
                    out.extend(gone(e, f.root, &self.world, public));
                    return Ok(Some(out));
                }
                let Some(f) = whole else {
                    return Ok(nothing);
                };
                // Gone to another zone from where the public still had it; or shown on top of a container all along,
                // its leaving not told, and back there with the container's boxes over it by now.
                if settles || (public.nodes.contains_key(&f.root) && shut(f)) {
                    return Ok(Some(gone(e, f.root, &self.world, public)));
                }
                // Back where it was: all along for the public, or in a place it cannot see. One that left from inside
                // a thing since taken out comes into sight there.
                let root = f.nodes.get(&f.root);
                let Some(to) = root.and_then(|n| n.parent) else {
                    return Ok(nothing);
                };
                let unseen = public.nodes.contains_key(&f.root)
                    || !public.nodes.contains_key(&to)
                    || shut(f);
                match root {
                    Some(n) if !unseen => {
                        let there = (&self.world, &places);
                        self.appears(e, f, pose_of(n)?, there, public).map(Some)
                    }
                    // Shown there all along: the links it owns that the copy lost meanwhile are made again.
                    _ => {
                        let mut out = Vec::new();
                        self.relinked(&mut out, e, f, None, public);
                        Ok(Some(out))
                    }
                }
            }
        }
    }

    /// What flight `f` brings into the public's sight, made where it lands, at `pose`: an entry for each run of nodes
    /// of one audience, a parent before what is in it. Then the links to them that nodes in the open own, which went
    /// from the copy when they went inside or were made while they were there: an entry by the world for each owner.
    /// `there`: the world's links, and who is inside. No link is told to an end the copy lacks ([`sees`]).
    fn appears(
        &self,
        e: &Effect,
        f: &Flight,
        pose: Pose,
        (world, places): (&State, &Places),
        public: &State,
    ) -> R<Vec<Effect>> {
        let mut f = f.clone();
        strip(&mut f, &self.closed);
        let has = |n: &Id| f.nodes.contains_key(n) || sees(places, world, public, n);
        f.links.retain(|_, l| l.ends.iter().all(has));
        let mut out = made(e, &f, pose)?;
        let nodes: BTreeSet<Id> = f.nodes.keys().copied().collect();
        for link in world.links.touching(&nodes) {
            let Some(l) = world.links.get(&link) else {
                continue;
            };
            let owner = l.ends[usize::from(l.owner == End::Second)];
            if public.links.contains_key(&link)
                || !public.nodes.contains_key(&owner)
                || !l.ends.iter().all(has)
            {
                continue;
            }
            linked(&mut out, e, link, l);
        }
        Ok(out)
    }

    /// A flight the copy has, `had`, lands or comes back as the world's entry says. The links its nodes own that the
    /// copy's flight lacks and whose ends the copy now has (to a thing taken out of a closed container while their
    /// owner flew) are then made, by the world, and those it carries to a thing out of sight since end ([`parted`]);
    /// none, the usual case, tells the entry as it is.
    fn lands(&self, e: &Effect, transfer: Id, had: &Flight, public: &State) -> Told {
        let whole = self.world.in_flight.get(&transfer)?;
        let mut out = parted(e, &self.world, public, had);
        self.relinked(&mut out, e, whole, Some(had), public);
        if out.is_empty() {
            return None;
        }
        out.insert(0, e.clone());
        Some(out)
    }

    /// Adds to `out` the making, by the world, of each link the world's flight `whole` carries that the copy lacks,
    /// though it has the link's owner and both its ends in the open. The copy has `whole`'s nodes in its own flight
    /// `had`, or, with none, where they were (a leave not told, or a flight put back, #8954).
    fn relinked(
        &self,
        out: &mut Vec<Effect>,
        e: &Effect,
        whole: &Flight,
        had: Option<&Flight>,
        public: &State,
    ) {
        let places = self.places();
        let held = |n: &Id| match had {
            Some(f) => f.nodes.contains_key(n),
            None => whole.nodes.contains_key(n) && public.nodes.contains_key(n),
        };
        // An end the copy has, in place or in a flight, or one that is no node of the world (a Soul).
        let has = |n: &Id| held(n) || holds_node(public, n) || !holds_node(&self.world, n);
        for (link, l) in &whole.links {
            let owner = l.ends[usize::from(l.owner == End::Second)];
            let lost = !had.is_some_and(|f| f.links.contains_key(link))
                && !public.links.contains_key(link);
            let open = |n: &Id| has(n) && !places.inside(*n);
            if lost && held(&owner) && l.ends.iter().all(open) {
                linked(out, e, *link, l);
            }
        }
    }
}

/// Adds link `link` as the world makes it again in the public's copy ([`by_world`]).
fn linked(out: &mut Vec<Effect>, e: &Effect, link: Id, l: &LinkState) {
    let change = Change::Link {
        link,
        ty: l.ty.clone(),
        ends: l.ends,
        owner: l.owner,
        audience: l.audience,
    };
    by_world(out, e, l, change);
}

/// The ends, by the world, of the links that flight `f` of the copy carries to a thing the world has and the copy no
/// longer: it went out of sight while the link's owner flew. Told as the flight lands or comes back, as a removal ends
/// the links of what is in place.
fn parted(e: &Effect, world: &State, public: &State, f: &Flight) -> Vec<Effect> {
    let lost = |n: &Id| !f.nodes.contains_key(n) && !holds_node(public, n) && holds_node(world, n);
    let mut out = Vec::new();
    for (link, l) in &f.links {
        if l.ends.iter().any(lost) {
            by_world(&mut out, e, l, Change::Unlink { link: *link });
        }
    }
    out
}

/// Adds `change`, to link `l`, to the world's entry at its owner in `out`, or to a new one after them.
fn by_world(out: &mut Vec<Effect>, e: &Effect, l: &LinkState, change: Change) {
    let owner = l.ends[usize::from(l.owner == End::Second)];
    let change = rec(change);
    let its = |o: &Effect| {
        let env = o.envelope;
        env.actor == Actor::World && env.node == owner && env.audience == l.audience
    };
    match out.iter_mut().find(|o| its(o)) {
        Some(Effect {
            body: Body::Changes(c),
            ..
        }) => c.push(change),
        _ => out.push(Effect {
            envelope: Envelope {
                cause: Cause::World,
                actor: Actor::World,
                audience: l.audience,
                node: owner,
                ..e.envelope
            },
            body: Body::Changes(vec![change]),
            events: None,
            rest: Rest::new(),
        }),
    }
}

/// Which of an entry's `changes` the public is told, `inside` saying of each whether its node is inside: a change to
/// a node in the open; a link when both its ends are in the open, and none is a node of `world` in flight that the
/// copy lacks (#8954); a link's end when the public has the link.
fn kept(
    places: &Places,
    world: &State,
    changes: &[ChangeRec],
    inside: &[bool],
    public: &State,
) -> Vec<bool> {
    let mut made = BTreeSet::new();
    let told = |(c, inside): (&ChangeRec, &bool)| match &c.change {
        Change::Link { link, ends, .. } => {
            let open = ends.iter().all(|n| sees(places, world, public, n));
            if open {
                made.insert(*link);
            }
            open
        }
        Change::Unlink { link } => public.links.contains_key(link) || made.contains(link),
        _ => !inside,
    };
    changes.iter().zip(inside).map(told).collect()
}

/// Whether `n` may be an end of a link the public is told: it is in the open, or in a flight the copy has too
/// (#8954), or no node of the world (a Soul).
fn sees(places: &Places, world: &State, public: &State, n: &Id) -> bool {
    match places.known(*n) {
        true => !places.inside(*n),
        false => holds_node(public, n) || !holds_node(world, n),
    }
}

/// Whether `state` has node `n`, in place or in a flight.
fn holds_node(state: &State, n: &Id) -> bool {
    let carries = |f: &Flight| f.nodes.contains_key(n);
    state.nodes.contains_key(n) || state.in_flight.values().any(carries)
}

/// The node flight `f` left, which writes its return: its root's parent as it was.
fn left(f: &Flight, root: Id) -> Id {
    let parent = f.nodes.get(&f.root).and_then(|n| n.parent);
    parent.unwrap_or(root)
}

/// Why the public's copy has a thing in flight back where it was: where it was, or where it goes, is no longer told.
const NOT_TOLD: &str = "souls:not-told";

/// Before `root` and what is in it go from the public's copy: each flight the copy has that left a node of them, or
/// goes to one, is put back where it was, so no flight is left that the copy could neither land nor return (#8938).
/// One put back among them goes with them; one whose old place is itself in flight has that flight put back first.
fn recalled(e: &Effect, world: &State, public: &State, root: Id) -> Vec<Effect> {
    if public.in_flight.is_empty() {
        return Vec::new();
    }
    let mut gone = public.subtree(root).unwrap_or_default();
    let mut landed: BTreeSet<Id> = BTreeSet::new();
    let (mut back, mut stuck): (Vec<Id>, Vec<Id>) = (Vec::new(), Vec::new());
    loop {
        let waits = |t: &Id| !back.contains(t) && !stuck.contains(t);
        let hit =
            |f: &Flight| gone.contains(&left(f, public.root)) || gone.contains(&f.pose.frame.node);
        let mut flights = public.in_flight.iter();
        let Some((first, _)) = flights.find(|(t, f)| waits(t) && hit(f)) else {
            break;
        };
        // The flights to put back for this one, itself first: each next holds the old place of the one before.
        let mut chain = vec![*first];
        let lawful = loop {
            let last = &public.in_flight[&chain[chain.len() - 1]];
            let from = left(last, public.root);
            if public.nodes.contains_key(&from) || landed.contains(&from) {
                break true;
            }
            let holds = |(t, f): &(&Id, &Flight)| {
                waits(t) && !chain.contains(t) && f.nodes.contains_key(&from)
            };
            match public.in_flight.iter().find(holds) {
                Some((t, _)) => chain.push(*t),
                None => break false,
            }
        };
        if !lawful {
            stuck.extend(chain);
            continue;
        }
        for t in chain.into_iter().rev() {
            let f = &public.in_flight[&t];
            if gone.contains(&left(f, public.root)) {
                gone.extend(f.nodes.keys().copied());
            }
            landed.extend(f.nodes.keys().copied());
            back.push(t);
        }
    }
    back.iter()
        .flat_map(|t| returned(e, world, public, *t))
        .collect()
}

/// The copy's flight `t` put back where it was: a return by the world, then the ends of the links it brings back to
/// what the copy no longer has ([`parted`]).
fn returned(e: &Effect, world: &State, public: &State, t: Id) -> Vec<Effect> {
    let f = &public.in_flight[&t];
    let audience = f.nodes.get(&f.root).map(|n| n.audience);
    let back = Effect {
        envelope: Envelope {
            cause: Cause::World,
            actor: Actor::World,
            audience: audience.unwrap_or(e.envelope.audience),
            node: left(f, public.root),
            ..e.envelope
        },
        body: Body::Transfer(TransferRec::Return {
            transfer: t,
            reason: Name::new(NOT_TOLD).unwrap_or_else(|| unreachable!("a name")),
        }),
        events: None,
        rest: Rest::new(),
    };
    let mut out = vec![back];
    out.extend(parted(e, world, public, f));
    out
}

/// A thing whose leaving was not told lands, and the copy has it, `node`, inside a flight, on the holder it left
/// (#8954): that flight is put back first, after the flight that holds its old place, if any. The returns, and the
/// copy once they are applied; neither when the copy has `node` in no flight, or could not return the flight.
fn unflown(e: &Effect, world: &State, public: &State, node: Id) -> (Vec<Effect>, Option<State>) {
    let holds = |n: Id, but: &[Id]| {
        let flights = public.in_flight.iter();
        let mut held = flights.filter(|(t, f)| !but.contains(t) && f.nodes.contains_key(&n));
        held.next().map(|(t, _)| *t)
    };
    let Some(first) = holds(node, &[]) else {
        return (Vec::new(), None);
    };
    // Each next holds the old place of the one before.
    let mut chain = vec![first];
    loop {
        let from = left(&public.in_flight[&chain[chain.len() - 1]], public.root);
        if public.nodes.contains_key(&from) {
            break;
        }
        match holds(from, &chain) {
            Some(t) => chain.push(t),
            None => return (Vec::new(), None),
        }
    }
    chain.reverse();
    let told = |t: &Id| returned(e, world, public, *t);
    let out: Vec<Effect> = chain.iter().flat_map(told).collect();
    let mut back = public.clone();
    for t in &chain {
        if let Some(f) = back.in_flight.remove(t) {
            back.nodes.extend(f.nodes);
            back.links.extend(f.links);
        }
    }
    for t in &out {
        let Body::Changes(changes) = &t.body else {
            continue;
        };
        for c in changes {
            if let Change::Unlink { link } = &c.change {
                back.links.remove(link);
            }
        }
    }
    (out, Some(back))
}

/// `node` and what it holds in `state`, as a flight carries them: with the links they own.
fn lifted(header: &Header, state: &State, node: Id) -> R<Flight> {
    let ids = state.subtree(node)?;
    let has = |(id, n): (&Id, &NodeState)| ids.contains(id).then(|| (*id, n.clone()));
    let nodes: BTreeMap<Id, NodeState> = state.nodes.iter().filter_map(has).collect();
    let pose = match nodes.get(&node) {
        Some(n) => pose_of(n)?,
        None => {
            return Err(Refusal {
                name: "history-bad",
                detail: "a node to show that is not there".into(),
            });
        }
    };
    let owned = |l: &LinkState| ids.contains(&l.ends[usize::from(l.owner == End::Second)]);
    let links = state.links.iter().filter(|(_, l)| owned(l));
    Ok(Flight {
        root: node,
        lineage: header.lineage,
        zone: header.zone,
        pose,
        links: links.map(|(id, l)| (*id, l.clone())).collect(),
        nodes,
    })
}

/// What `node` going out of the public's sight is told as: its removal, when the public has it, after the flights that
/// left it or go to it are put back ([`recalled`]).
fn gone(e: &Effect, node: Id, world: &State, public: &State) -> Vec<Effect> {
    let Some(root) = public.nodes.get(&node) else {
        return Vec::new();
    };
    let mut out = recalled(e, world, public, node);
    out.push(Effect {
        envelope: Envelope {
            cause: Cause::World,
            actor: Actor::World,
            audience: root.audience,
            node,
            ..e.envelope
        },
        body: Body::Changes(vec![rec(Change::Remove { node })]),
        events: None,
        rest: Rest::new(),
    });
    out
}

/// The nodes and links of flight `f` made with its root at `pose`: an entry for each run of nodes of one audience, a
/// parent before what is in it.
fn made(e: &Effect, f: &Flight, root: Pose) -> R<Vec<Effect>> {
    let mut out: Vec<Effect> = Vec::new();
    let mut todo = vec![f.root];
    let mut at: BTreeMap<Id, usize> = BTreeMap::new();
    while let Some(id) = todo.pop() {
        let Some(n) = f.nodes.get(&id) else { continue };
        let under = f.nodes.iter().filter(|(_, c)| c.parent == Some(id));
        todo.extend(under.map(|(c, _)| *c));
        let pose = if id == f.root { root } else { pose_of(n)? };
        let create = rec(Change::Create {
            node: id,
            kind: n.kind.clone(),
            pose,
            audience: n.audience,
            fields: n.fields.clone(),
        });
        // With its parent's entry when that is of its audience; else one of its own, at its parent.
        let of = at
            .get(&pose.frame.node)
            .copied()
            .filter(|i| out[*i].envelope.audience == n.audience);
        let i = of.unwrap_or(out.len());
        if of.is_none() {
            out.push(Effect {
                envelope: Envelope {
                    audience: n.audience,
                    node: pose.frame.node,
                    ..e.envelope
                },
                body: Body::Changes(Vec::new()),
                events: if out.is_empty() {
                    e.events.clone()
                } else {
                    None
                },
                rest: Rest::new(),
            });
        }
        if let Body::Changes(c) = &mut out[i].body {
            c.push(create);
        }
        at.insert(id, i);
    }
    for (link, l) in &f.links {
        let owner = l.ends[usize::from(l.owner == End::Second)];
        // A link of another audience than its owner's entry is left out with the links into the open.
        if let Some(i) = at.get(&owner)
            && out[*i].envelope.audience == l.audience
            && l.ends
                .iter()
                .all(|n| at.get(n).is_none_or(|j| j <= i) || !f.nodes.contains_key(n))
            && let Body::Changes(c) = &mut out[*i].body
        {
            c.push(rec(Change::Link {
                link: *link,
                ty: l.ty.clone(),
                ends: l.ends,
                owner: l.owner,
                audience: l.audience,
            }));
        }
    }
    Ok(out)
}

fn rec(change: Change) -> ChangeRec {
    ChangeRec {
        change,
        rest: Rest::new(),
    }
}

/// `state` without `ids`, the links at them and their timers.
fn leave_out(state: &mut State, ids: &BTreeSet<Id>) {
    state.nodes.retain(|id, _| !ids.contains(id));
    let open = |ends: &[Id; 2]| !ends.iter().any(|n| ids.contains(n));
    state.links.retain(|_, l| open(&l.ends));
    state.timers.retain(|_, t| !ids.contains(&t.node));
}

/// Flight `f` without what is in the closed containers it carries.
fn strip(f: &mut Flight, closed: &Shut) {
    let inside: BTreeSet<Id> = f
        .nodes
        .keys()
        .filter(|id| {
            let up = |n: &Id| Some((*n, f.nodes.get(n)?.parent?));
            std::iter::successors(up(id), |(_, p)| up(p)).any(|(child, p)| {
                let of = f.nodes.get(&p).zip(f.nodes.get(&child));
                of.is_some_and(|(of, child)| closed.holds(p, of, child))
            })
        })
        .copied()
        .collect();
    f.nodes.retain(|id, _| !inside.contains(id));
    f.links
        .retain(|_, l| !l.ends.iter().any(|n| inside.contains(n)));
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::effects::{FIXTURE_HEADER, fixture_bytes};
    use crate::ids::Scope;
    use crate::pose::{Frame, Quat, Support, Vec3};
    use crate::world_model::Audience;

    /// The world and the public's copy of it, fed as the bundler feeds them: what is told of each entry is applied to
    /// the copy, and a refusal there is what stops the bundler.
    struct Fed {
        h: Header,
        shown: Shown,
        public: State,
        ground: Id,
        ids: u64,
    }

    fn pose(node: Id) -> Pose {
        Pose {
            frame: Frame { node, slot: None },
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: node,
                height: 0,
            },
        }
    }

    /// `y` mm up in `container`, resting on it.
    fn up(container: Id, y: i64) -> Pose {
        Pose {
            position: Vec3::new(0, y * 1_000, 0),
            ..pose(container)
        }
    }

    fn set(node: Id, field: u64, to: Value) -> Change {
        Change::Set {
            node,
            field,
            to,
            by: None,
        }
    }

    impl Fed {
        /// A world of the fixture's kinds, its crate the one closed kind.
        fn new() -> Fed {
            Fed::closing(Shut::from(["souls:crate".to_owned()]))
        }

        /// The same with what stands on a crate told from what is in it.
        fn tops() -> Fed {
            let tops = BTreeMap::from([("souls:crate".to_owned(), Default::default())]);
            Fed::closing(Shut::from(["souls:crate".to_owned()]).with_tops(tops))
        }

        fn closing(closed: Shut) -> Fed {
            let h = Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap();
            let world = State::start(h.zone, kind(&h, "souls:place"));
            let (shown, public) = Shown::new(world, Arc::new(closed));
            Fed {
                ground: h.zone,
                h,
                shown,
                public,
                ids: 0,
            }
        }

        fn id(&mut self) -> Id {
            self.ids += 1;
            Id::new(Scope([0x89; 16]), self.ids).unwrap()
        }

        /// One entry of the world's at `node`; what the public was told of it.
        fn feed(&mut self, node: Id, body: Body) -> R<Vec<Effect>> {
            let e = Effect {
                envelope: Envelope {
                    sequence: self.shown.world().next,
                    at: 0,
                    cause: Cause::World,
                    actor: Actor::Soul(Id::new(Scope([0x50; 16]), 1).unwrap()),
                    audience: Audience::Everyone,
                    node,
                },
                body,
                events: None,
                rest: Rest::new(),
            };
            let told = self.shown.follow(&self.h, &e, &self.public)?;
            let told = told.unwrap_or_else(|| vec![e.clone()]);
            for t in &told {
                self.public.next = t.envelope.sequence;
                self.public.apply_entry(&self.h, t)?;
            }
            self.public.next = e.envelope.sequence + 1;
            Ok(told)
        }

        fn changes(&mut self, node: Id, list: Vec<Change>) -> R<Vec<Effect>> {
            self.feed(node, Body::Changes(list.into_iter().map(rec).collect()))
        }

        fn create(&self, node: Id, of: &str, parent: Id) -> Change {
            Change::Create {
                node,
                kind: kind(&self.h, of),
                pose: pose(parent),
                audience: Audience::Everyone,
                fields: BTreeMap::new(),
            }
        }

        fn make(&mut self, of: &str, parent: Id) -> Id {
            let node = self.id();
            let create = self.create(node, of, parent);
            self.changes(parent, vec![create]).unwrap();
            node
        }

        fn leave(&mut self, node: Id, to: Id) -> Id {
            self.leave_at(node, to, 0)
        }

        /// `node` leaves for `to`, `y` mm up in it.
        fn leave_at(&mut self, node: Id, to: Id, y: i64) -> Id {
            let transfer = self.id();
            let leave = TransferRec::Leave {
                transfer,
                node,
                lineage: self.h.lineage,
                zone: self.h.zone,
                pose: up(to, y),
            };
            self.feed(node, Body::Transfer(leave)).unwrap();
            transfer
        }

        fn arrive(&mut self, transfer: Id, at: Id) -> R<Vec<Effect>> {
            let carried = Vec::new();
            self.feed(
                at,
                Body::Transfer(TransferRec::Arrive { transfer, carried }),
            )
        }

        fn back(&mut self, transfer: Id, from: Id) -> R<Vec<Effect>> {
            let reason = Name::new("souls:refused").unwrap();
            self.feed(
                from,
                Body::Transfer(TransferRec::Return { transfer, reason }),
            )
        }

        fn carry(&mut self, node: Id, to: Id) {
            self.carry_at(node, to, 0);
        }

        fn carry_at(&mut self, node: Id, to: Id, y: i64) {
            let t = self.leave_at(node, to, y);
            self.arrive(t, to).unwrap();
        }

        /// The crate `node` is given one box, `height` mm high.
        fn high(&mut self, node: Id, height: u64) -> Vec<Effect> {
            let row = [0, 0, 300, 300, 0, 0, height].map(Value::Uint);
            let to = Value::Array(vec![Value::Array(row.into())]);
            self.changes(node, vec![set(node, F_SOLIDS, to)]).unwrap()
        }

        /// `node` is moved to `y` mm up in what has it, with no leave.
        fn slide(&self, node: Id, y: i64) -> Change {
            let n = &self.shown.world().nodes[&node];
            let pose = up(n.parent.unwrap(), y);
            Change::Reparent {
                node,
                from: pose.frame,
                pose,
            }
        }

        fn has(&self, node: Id) -> bool {
            self.public.nodes.contains_key(&node)
        }

        /// The copy is begun anew from the world as it stands, as at a start: each link in it has both its ends.
        fn anew(&mut self) {
            let closed = Arc::clone(&self.shown.closed);
            (self.shown, self.public) = Shown::new(self.shown.world().clone(), closed);
            let (world, public) = (self.shown.world(), &self.public);
            let flying = public.in_flight.values().flat_map(|f| f.links.values());
            for l in public.links.values().chain(flying) {
                let lacks = |n: &Id| holds_node(world, n) && !holds_node(public, n);
                assert!(!l.ends.iter().any(lacks), "begun with {l:?}");
            }
        }

        /// With nothing in flight: the copy is the world without what is inside a closed thing and the links to it.
        fn check(&self) {
            let world = self.shown.world();
            assert!(world.in_flight.is_empty() && self.public.in_flight.is_empty());
            // On a crate is as high as its one box or over it, where the two are told apart: worked out here by hand.
            let on = |n: &Id, p: &Id| {
                let boxes = world.nodes[p].fields.get(&F_SOLIDS);
                let Some(Value::Array(rows)) = boxes.filter(|_| self.shown.closed.tells_tops())
                else {
                    return false;
                };
                let Value::Array(row) = &rows[0] else {
                    unreachable!("a row")
                };
                let y = pose_of(&world.nodes[n]).unwrap().position.y;
                matches!(row[6], Value::Uint(top) if y >= top as i64 * 1_000)
            };
            let shut = |n: &Id| {
                let up = |n: &Id| Some((*n, world.nodes.get(n)?.parent?));
                std::iter::successors(up(n), |(_, p)| up(p)).any(|(n, p)| {
                    plain(world.nodes[&p].kind.as_str()) == "souls:crate" && !on(&n, &p)
                })
            };
            let mut want = world.clone();
            want.nodes.retain(|n, _| !shut(n));
            want.links.retain(|_, l| !l.ends.iter().any(shut));
            assert_eq!(self.public.nodes, want.nodes);
            assert_eq!(*self.public.links, *want.links);
        }
    }

    fn kind(h: &Header, plain_name: &str) -> Name {
        let of = |k: &&Name| plain(k.as_str()) == plain_name;
        h.kinds.iter().find(of).unwrap().clone()
    }

    fn link(link: Id, ends: [Id; 2]) -> Change {
        Change::Link {
            link,
            ty: Name::new("souls:reserves").unwrap(),
            ends,
            owner: End::First,
            audience: Audience::Everyone,
        }
    }

    /// #3915: what stands on a closed crate is in the public's copy where the two are told apart, with what it holds and
    /// the links to it: set there, slid into the crate and out again with no leave, as the crate's box grows over it
    /// and back, with the crate carried off, and taken away. Where they are not, it is inside, as ever.
    #[test]
    fn i3915_what_stands_on_a_closed_crate_is_told_where_the_two_are_told_apart() {
        for (tops, mut w) in [(true, Fed::tops()), (false, Fed::new())] {
            let ground = w.ground;
            let chest = w.make("souls:crate", ground);
            w.high(chest, 500);
            let (sofa, mug) = (w.make("souls:sofa", ground), w.make("souls:sofa", ground));
            let (coin, tie, own) = (w.make("souls:key", mug), w.id(), w.id());
            let ties = vec![link(tie, [sofa, mug])];
            w.changes(sofa, ties).unwrap();
            let ties = vec![link(own, [mug, coin])];
            w.changes(mug, ties).unwrap();
            let seen = |w: &Fed, what: &str, want: bool| {
                w.check();
                assert_eq!([w.has(mug), w.has(coin)], [want; 2], "{what}");
                let ties = [tie, own].map(|l| w.public.links.contains_key(&l));
                assert_eq!(ties, [want; 2], "{what}");
            };
            w.carry_at(mug, chest, 500);
            seen(&w, "set on it", tops);
            let slid = w.slide(mug, 100);
            let told = w.changes(mug, vec![slid]).unwrap();
            seen(&w, "slid into it", false);
            assert_eq!(told.len(), usize::from(tops), "only that it is gone");
            assert!(told.iter().all(|e| e.envelope.actor == Actor::World));
            // Out on top in one entry with a change to it.
            let out = vec![w.slide(mug, 500), set(mug, 40, Value::Uint(1))];
            w.changes(mug, out).unwrap();
            seen(&w, "out on top", tops);
            w.high(chest, 800);
            seen(&w, "a taller box", false);
            w.high(chest, 500);
            seen(&w, "the old one", tops);
            w.carry(chest, sofa);
            seen(&w, "the crate carried", tops);
            // Begun again now, the copy is the same.
            let (_, again) = Shown::new(w.shown.world().clone(), w.shown.closed.clone());
            assert_eq!(again.nodes, w.public.nodes);
            // On top as it leaves, and in it as it lands: its box grew meanwhile. And back on one that grew.
            w.carry(mug, ground);
            seen(&w, "taken away", true);
            let t = w.leave_at(mug, chest, 500);
            w.high(chest, 800);
            w.arrive(t, chest).unwrap();
            seen(&w, "landed in it", false);
            w.high(chest, 500);
            seen(&w, "on it since", tops);
            let t = w.leave(mug, ground);
            w.high(chest, 800);
            w.back(t, chest).unwrap();
            seen(&w, "back in it", false);
            // On its way from on top to inside, which is not told, and back where the box has grown over it.
            w.high(chest, 500);
            seen(&w, "out again", tops);
            let t = w.leave_at(mug, chest, 100);
            w.high(chest, 800);
            w.back(t, chest).unwrap();
            seen(&w, "back, and in it since", false);
        }
    }

    /// #3915: a link has both its ends in the copy. One that a thing in flight carries to a thing gone inside
    /// meanwhile ends as the first lands or comes back, and is made again as the other comes out; one to an end that is
    /// no node of the world stays. A thing that comes out linked to one the copy lacks has that link when the other
    /// lands in the open. And an owner that lands while the other end is in flight, told, has its link there.
    #[test]
    fn i3915_a_link_is_in_the_copy_while_both_its_ends_are() {
        let mut w = Fed::new();
        let ground = w.ground;
        let chest = w.make("souls:crate", ground);
        let stand = w.make("souls:sofa", ground);
        let mug = w.make("souls:key", ground);
        let (tie, soul, own) = (w.id(), w.id(), w.id());
        let ties = vec![link(tie, [stand, mug]), link(own, [stand, soul])];
        w.changes(stand, ties).unwrap();
        let has = |w: &Fed, l: Id| w.public.links.contains_key(&l);
        for back in [false, true] {
            let t = w.leave(stand, ground);
            w.carry(mug, chest);
            let told = if back {
                w.back(t, ground)
            } else {
                w.arrive(t, ground)
            };
            assert_eq!(told.unwrap().len(), 2, "it is there, and its link ends");
            w.check();
            assert!(!has(&w, tie) && has(&w, own));
            w.carry(mug, ground);
            w.check();
            assert!(has(&w, tie) && has(&w, own));
        }
        // The mug out of the crate, its coin still on the way out of it.
        w.carry(mug, chest);
        let (coin, to_coin) = (w.make("souls:key", chest), w.id());
        w.changes(mug, vec![link(to_coin, [mug, coin])]).unwrap();
        let t = w.leave(coin, ground);
        w.carry(mug, ground);
        assert!(!has(&w, to_coin) && has(&w, tie));
        w.arrive(t, ground).unwrap();
        w.check();
        assert!(has(&w, to_coin));
        // The stand lands with the mug back out and on its way.
        w.carry(mug, chest);
        let stands = w.leave(stand, ground);
        w.carry(mug, ground);
        let flies = w.leave(mug, ground);
        w.arrive(stands, ground).unwrap();
        assert!(has(&w, tie));
        w.arrive(flies, ground).unwrap();
        w.check();
        // A copy begun with the coin on its way, which then comes back into the crate, and out again.
        w.carry(coin, chest);
        let t = w.leave(coin, ground);
        w.anew();
        assert!(!has(&w, to_coin));
        w.back(t, chest).unwrap();
        w.check();
        w.carry(coin, ground);
        w.check();
        assert!(has(&w, to_coin));
    }

    /// #3915: random moves of things onto a closed crate, into it and out of it, into a bag that does the same, with a
    /// leave or without, their flights left open, links between them and a box that changes height: the public's copy,
    /// begun anew now and then, refuses nothing it is told, and with nothing in flight is the world without what is
    /// inside. By either rule.
    #[test]
    fn i3915_random_moves_on_and_in_a_crate_never_part_the_copy_from_the_world() {
        for seed in 1..=12u64 {
            let mut w = if seed % 2 == 0 {
                Fed::tops()
            } else {
                Fed::new()
            };
            let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            let mut pick = |n: u64| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                state % n
            };
            let ground = w.ground;
            let chest = w.make("souls:crate", ground);
            w.high(chest, 500);
            let bags = [(); 2].map(|()| w.make("souls:sofa", ground));
            let things = [(); 4].map(|()| w.make("souls:key", ground));
            let all = [&bags[..], &things[..]].concat();
            let mut flights: Vec<(Id, Id, Id)> = Vec::new();
            let mut checked = 0;
            for step in 0..600 {
                let here = |w: &Fed, n: Id| w.shown.world().nodes.contains_key(&n);
                let node = all[pick(all.len() as u64) as usize];
                let y = [0, 100, 500, 500, 800][pick(5) as usize];
                match pick(8) {
                    0..=2 if here(&w, node) => {
                        // A bag goes to the crate or the ground, a thing into a bag too.
                        let to = match pick(if bags.contains(&node) { 3 } else { 5 }) {
                            0 => ground,
                            1 | 2 => chest,
                            n => bags[n as usize - 3],
                        };
                        if !here(&w, to) {
                            continue;
                        }
                        let from = w.shown.world().nodes[&node].parent.unwrap();
                        let t = w.leave_at(node, to, y);
                        flights.push((t, from, to));
                    }
                    3 if here(&w, node) => {
                        let slid = w.slide(node, y);
                        let touched = set(node, 40, Value::Uint(step));
                        w.changes(node, vec![slid, touched]).unwrap();
                    }
                    4 if here(&w, chest) => {
                        w.high(chest, [500, 800][pick(2) as usize]);
                    }
                    5 if here(&w, node) => {
                        let (l, end) = (w.id(), all[pick(all.len() as u64) as usize]);
                        if end != node && here(&w, end) {
                            w.changes(node, vec![link(l, [node, end])]).unwrap();
                        }
                    }
                    6 if here(&w, chest) && pick(4) == 0 => {
                        let t = w.leave(chest, ground);
                        flights.push((t, ground, ground));
                    }
                    7 if pick(3) == 0 => w.anew(),
                    _ => {}
                }
                // Some of what flies lands or comes back; every fortieth step, all of it, as its place is there.
                let all_of_it = step % 40 == 39;
                while let Some(i) = flights
                    .iter()
                    .position(|(_, from, to)| here(&w, *from) && here(&w, *to))
                    .filter(|_| all_of_it || pick(3) == 0)
                {
                    let (t, from, to) = flights.remove(i);
                    let landed = if pick(4) == 0 {
                        w.back(t, from)
                    } else {
                        w.arrive(t, to)
                    };
                    landed.unwrap_or_else(|e| panic!("seed {seed}, step {step}: {e:?}"));
                }
                if flights.is_empty() {
                    w.check();
                    checked += 1;
                }
            }
            assert!(checked > 100, "seed {seed}: {checked} moments compared");
        }
    }

    /// #8938 (1): a thing the public saw leave, whose destination goes inside before it lands, lands inside without
    /// the copy refusing its arrive (`arrive-parent-missing`), and is gone from the copy.
    #[test]
    fn a_flight_whose_destination_went_inside_does_not_stop_the_copy() {
        let mut w = Fed::new();
        let ground = w.ground;
        let chest = w.make("souls:crate", ground);
        let bag = w.make("souls:sofa", ground);
        let mug = w.make("souls:key", ground);
        let t = w.leave(mug, bag);
        w.carry(bag, chest);
        assert!(
            w.public.in_flight.is_empty(),
            "put back before the bag goes"
        );
        w.arrive(t, bag).expect("the copy takes what it is told");
        w.check();
        assert!(!w.public.nodes.contains_key(&mug));
    }

    /// #8938 (1): a thing the public saw leave a bag that then goes inside comes back to the bag (the copy has no
    /// node to write the return, `node-missing`), or lands in the open and is made there.
    #[test]
    fn a_flight_whose_old_place_went_inside_does_not_stop_the_copy() {
        let mut w = Fed::new();
        let ground = w.ground;
        let chest = w.make("souls:crate", ground);
        for lands in [false, true] {
            let bag = w.make("souls:sofa", ground);
            let coin = w.make("souls:key", bag);
            let t = w.leave(coin, ground);
            w.carry(bag, chest);
            if lands {
                w.arrive(t, ground).expect("lands");
            } else {
                w.back(t, bag).expect("comes back");
            }
            w.check();
            assert_eq!(w.public.nodes.contains_key(&coin), lands);
        }
    }

    /// #8938 (1): a thing whose leaving was not told, for a bag inside, lands in the open when the bag is taken out
    /// first (the copy still has it where it was, `id-duplicate`); one that left a bag inside comes back to the bag
    /// after it is taken out, and is made in it.
    #[test]
    fn a_flight_not_told_that_ends_in_the_open_is_told_there() {
        let mut w = Fed::new();
        let ground = w.ground;
        let chest = w.make("souls:crate", ground);
        let bag = w.make("souls:sofa", chest);
        let ring = w.make("souls:key", bag);
        let mug = w.make("souls:key", ground);
        let in_ = w.leave(mug, bag);
        let out = w.leave(ring, ground);
        w.carry(bag, ground);
        let told = w.arrive(in_, bag).expect("lands in the bag");
        assert_eq!(told.len(), 2, "its leave and its arrive");
        w.back(out, bag).expect("comes back");
        w.check();
        let parent = |n: Id| w.public.nodes[&n].parent;
        assert_eq!((parent(mug), parent(ring)), (Some(bag), Some(bag)));
    }

    /// #8938 (1): a copy begun while a thing is in flight from a bag inside has no flight it could not return.
    #[test]
    fn a_copy_begun_in_mid_flight_has_no_flight_it_could_not_end() {
        let mut w = Fed::new();
        let ground = w.ground;
        let chest = w.make("souls:crate", ground);
        let bag = w.make("souls:sofa", chest);
        let ring = w.make("souls:key", bag);
        let t = w.leave(ring, ground);
        let closed = Arc::new(Shut::from(["souls:crate".to_owned()]));
        (w.shown, w.public) = Shown::new(w.shown.world().clone(), closed);
        assert!(w.public.in_flight.is_empty());
        w.back(t, bag).expect("comes back");
        w.check();
    }

    /// #8981: a copy begun while a thing is in flight straight out of a closed container has no such flight: the
    /// container is in the copy, but the thing was inside it. Kept, the flight's return was told as it is and put the
    /// thing in the copy inside the container for good.
    #[test]
    fn a_copy_begun_in_mid_flight_out_of_a_closed_container_has_no_such_flight() {
        let mut w = Fed::new();
        let ground = w.ground;
        let chest = w.make("souls:crate", ground);
        let ring = w.make("souls:key", chest);
        let t = w.leave(ring, ground);
        let closed = Arc::new(Shut::from(["souls:crate".to_owned()]));
        (w.shown, w.public) = Shown::new(w.shown.world().clone(), closed);
        assert!(w.public.in_flight.is_empty(), "{:?}", w.public.in_flight);
        w.back(t, chest).expect("comes back");
        w.check();
        assert!(!w.public.nodes.contains_key(&ring), "not in the copy");
    }

    /// #8981: and a copy begun after the container itself has left its place, the thing still in flight out of it,
    /// has neither flight's thing in the container: the container lands, the thing comes back to it, and the copy is the
    /// world less what is inside.
    #[test]
    fn a_copy_begun_while_the_closed_container_a_thing_left_is_in_flight_too_has_no_such_flight() {
        let mut w = Fed::new();
        let ground = w.ground;
        let chest = w.make("souls:crate", ground);
        let ring = w.make("souls:key", chest);
        let out = w.leave(ring, ground);
        let moved = w.leave(chest, ground);
        let closed = Arc::new(Shut::from(["souls:crate".to_owned()]));
        (w.shown, w.public) = Shown::new(w.shown.world().clone(), closed);
        w.arrive(moved, ground).expect("the crate lands");
        w.back(out, chest).expect("comes back");
        w.check();
        assert!(!w.public.nodes.contains_key(&ring), "not in the copy");
    }

    /// #8938 (2): an arrive from another zone that carries a link with an end inside tells neither the link nor the
    /// id of that end; a carried link between things in the open is told.
    #[test]
    fn a_carried_link_to_a_thing_inside_is_not_told() {
        let mut w = Fed::new();
        let ground = w.ground;
        let (chest, ring, to_ring, to_ground, t) = (w.id(), w.id(), w.id(), w.id(), w.id());
        let carried = vec![
            w.create(chest, "souls:crate", ground),
            w.create(ring, "souls:key", chest),
            link(to_ring, [chest, ring]),
            link(to_ground, [chest, ground]),
        ];
        let carried = carried.into_iter().map(rec).collect();
        let arrive = TransferRec::Arrive {
            transfer: t,
            carried,
        };
        let told = w.feed(ground, Body::Transfer(arrive)).expect("arrives");
        w.check();
        assert!(w.public.links.contains_key(&to_ground));
        let ring = encode(&ring.to_value()).unwrap();
        let bytes = encode(&told[0].to_value()).unwrap();
        assert!(!bytes.windows(ring.len()).any(|b| b == ring));
    }

    /// #8938 (2): a carried link owned by a thing inside does not stop the copy (`not-own-node`: its owner is not
    /// made there).
    #[test]
    fn a_carried_link_owned_inside_does_not_stop_the_copy() {
        let mut w = Fed::new();
        let ground = w.ground;
        let (chest, ring, from_ring, t) = (w.id(), w.id(), w.id(), w.id());
        let carried = vec![
            w.create(chest, "souls:crate", ground),
            w.create(ring, "souls:key", chest),
            link(from_ring, [ring, chest]),
        ];
        let carried = carried.into_iter().map(rec).collect();
        let arrive = TransferRec::Arrive {
            transfer: t,
            carried,
        };
        w.feed(ground, Body::Transfer(arrive)).expect("arrives");
        w.check();
    }

    /// #8938 (3): links a node in the open owns to a thing, one made before the thing went inside and one while it
    /// was there, are in the copy again when it comes out: one entry by the world at their owner. A link to a thing
    /// still inside is not.
    #[test]
    fn links_owned_in_the_open_are_back_when_their_end_comes_out() {
        let mut w = Fed::new();
        let ground = w.ground;
        let chest = w.make("souls:crate", ground);
        let stand = w.make("souls:sofa", ground);
        let mug = w.make("souls:key", ground);
        let stays = w.make("souls:key", chest);
        let (before, during, other) = (w.id(), w.id(), w.id());
        w.changes(stand, vec![link(before, [stand, mug])]).unwrap();
        w.carry(mug, chest);
        w.check();
        let hidden = vec![link(during, [stand, mug]), link(other, [stand, stays])];
        assert_eq!(w.changes(stand, hidden).unwrap(), [], "not told");
        let t = w.leave(mug, ground);
        let told = w.arrive(t, ground).expect("comes out");
        w.check();
        assert!(w.public.links.contains_key(&before) && w.public.links.contains_key(&during));
        assert!(!w.public.links.contains_key(&other));
        assert_eq!(
            told.len(),
            2,
            "the mug made, and one entry at the links' owner"
        );
        let env = told[1].envelope;
        assert_eq!((env.node, env.actor), (stand, Actor::World));
        // One whose owner is itself in flight when its end comes out is made when the owner lands.
        w.carry(mug, chest);
        let flies = w.leave(stand, ground);
        w.carry(mug, ground);
        assert!(
            !w.public.links.contains_key(&before),
            "its owner is not there"
        );
        assert_eq!(w.arrive(flies, ground).expect("lands").len(), 2);
        w.check();
        assert!(w.public.links.contains_key(&before) && w.public.links.contains_key(&during));
        // The world ends them as any link: the copy has them to end.
        let ends = vec![
            Change::Unlink { link: before },
            Change::Unlink { link: during },
        ];
        assert_eq!(w.changes(stand, ends).unwrap().len(), 1);
        w.check();
    }

    /// #8954 (1): a leave aimed at a thing in flight out of a closed place is not told (on main it is, with that
    /// thing's id, and the copy then refuses the arrive: `node-missing`), nor is a link to such a thing. The leaver
    /// is gone from the copy if it lands inside, moved if the thing came out first; the link is made when it does.
    #[test]
    fn a_leave_or_a_link_to_a_thing_the_copy_lacks_is_not_told() {
        let mut w = Fed::new();
        let ground = w.ground;
        let chest = w.make("souls:crate", ground);
        let stand = w.make("souls:sofa", ground);
        for comes_out in [false, true] {
            let bag = w.make("souls:sofa", chest);
            let mug = w.make("souls:key", ground);
            let out = w.leave(bag, ground);
            let hidden = encode(&bag.to_value()).unwrap();
            let names = |told: &[Effect]| {
                let bytes = |t: &Effect| encode(&t.to_value()).unwrap();
                let named = |b: Vec<u8>| b.windows(hidden.len()).any(|w| w == hidden);
                told.iter().map(bytes).any(named)
            };
            let leave = TransferRec::Leave {
                transfer: w.id(),
                node: mug,
                lineage: w.h.lineage,
                zone: w.h.zone,
                pose: pose(bag),
            };
            let t = leave.transfer();
            let told = w.feed(mug, Body::Transfer(leave)).unwrap();
            assert!(!names(&told), "the leave names a thing not told of");
            let to_bag = w.id();
            let told = w.changes(stand, vec![link(to_bag, [stand, bag])]).unwrap();
            assert!(!names(&told), "the link names a thing not told of");
            assert!(w.public.in_flight.is_empty() && !w.public.links.contains_key(&to_bag));
            if comes_out {
                w.arrive(out, ground).expect("the bag comes out");
                assert!(w.public.links.contains_key(&to_bag), "made with the bag");
            } else {
                w.back(out, chest).expect("the bag goes back");
            }
            w.arrive(t, bag).expect("the copy takes what it is told");
            w.check();
            assert_eq!(w.public.nodes.contains_key(&mug), comes_out);
        }
    }

    /// #8954 (2): a thing whose leave into a closed place was not told is on its holder in the copy. The holder then
    /// flies, and the thing lands: inside (on main the copy keeps it on the holder for good), or in the open after
    /// all (on main it is made a second time, `id-duplicate`). The holder's flight is put back first.
    #[test]
    fn an_untold_leaver_the_copy_holds_in_a_flight_lands_once() {
        let mut w = Fed::new();
        let ground = w.ground;
        let chest = w.make("souls:crate", ground);
        for in_the_open in [false, true] {
            let bag = w.make("souls:sofa", chest);
            let tray = w.make("souls:sofa", ground);
            let mug = w.make("souls:key", tray);
            let coin = w.make("souls:key", mug);
            let t = w.leave(mug, bag);
            let flies = w.leave(tray, ground);
            assert!(w.public.in_flight[&flies].nodes.contains_key(&mug));
            if in_the_open {
                w.carry(bag, ground);
            }
            let told = w.arrive(t, bag).expect("the copy takes what it is told");
            assert!(w.public.in_flight.is_empty(), "the tray is put back");
            assert_eq!(told.len(), if in_the_open { 3 } else { 2 });
            let has = |w: &Fed, n: Id| w.public.nodes.contains_key(&n);
            assert_eq!((has(&w, mug), has(&w, coin)), (in_the_open, in_the_open));
            w.arrive(flies, ground).expect("the tray lands");
            w.check();
            // A later move of it is taken.
            if in_the_open {
                w.carry(mug, ground);
                w.check();
            }
        }
        // The holder's old place is itself in flight: both flights are put back, the outer first.
        let bag = w.make("souls:sofa", chest);
        let cart = w.make("souls:sofa", ground);
        let tray = w.make("souls:sofa", cart);
        let mug = w.make("souls:key", tray);
        let t = w.leave(mug, bag);
        let inner = w.leave(tray, ground);
        let outer = w.leave(cart, ground);
        assert_eq!(w.arrive(t, bag).expect("lands inside").len(), 3);
        assert!(w.public.in_flight.is_empty());
        w.arrive(outer, ground).expect("the cart lands");
        w.arrive(inner, ground).expect("the tray lands");
        w.check();
    }

    /// #8954 (3): a link owned by a thing in flight that the copy shows where it was (its leave not told, or its
    /// flight put back) is lost when the link's other end goes inside and comes out meanwhile. It is made again when
    /// the owner lands, or comes back.
    #[test]
    fn a_link_owned_by_a_flyer_shown_where_it_was_is_back_when_it_lands() {
        let mut w = Fed::new();
        let ground = w.ground;
        let chest = w.make("souls:crate", ground);
        let mug = w.make("souls:key", ground);
        for (put_back, lands) in [(false, false), (false, true), (true, false), (true, true)] {
            let stand = w.make("souls:sofa", ground);
            let owned = w.id();
            w.changes(stand, vec![link(owned, [stand, mug])]).unwrap();
            // Its leave is not told (for a bag inside), or is told and put back when the bag goes inside.
            let bag = w.make("souls:sofa", if put_back { ground } else { chest });
            let t = w.leave(stand, bag);
            assert_eq!(w.public.in_flight.contains_key(&t), put_back);
            if put_back {
                w.carry(bag, chest);
            }
            assert!(w.public.in_flight.is_empty() && w.public.links.contains_key(&owned));
            w.carry(mug, chest);
            w.carry(mug, ground);
            assert!(!w.public.links.contains_key(&owned), "its owner flies");
            let told = if lands {
                w.carry(bag, ground);
                w.arrive(t, bag).expect("lands")
            } else {
                w.back(t, ground).expect("comes back")
            };
            w.check();
            assert!(w.public.links.contains_key(&owned));
            let last = told[told.len() - 1].envelope;
            assert_eq!((last.node, last.actor), (stand, Actor::World));
            assert_eq!(told.len(), if lands { 3 } else { 1 });
        }
    }
}
