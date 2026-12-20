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
//! a reader that applies them to a snapshot of it has what the public may see. One thing it lacks: a link from a node
//! in the open to a thing inside, made before the thing came out, is not told when it does.
//!
//! Cost: for an entry of things in the open, a walk up to the root for each node it names. The whole world is kept
//! beside the public's copy, so that a thing taken out is known; a world with no closed kind keeps none.

use std::collections::{BTreeMap, BTreeSet};

use crate::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Event, Flight, Header, NodeState,
    Refusal, Rest, State, TimerRec, TransferRec, read_pose,
};
use crate::encode::Value;
use crate::ids::Id;
use crate::pose::{Frame, Pose};
use crate::world_model::{End, plain};

use super::events::{ClosedKinds, Places, silent};

type R<T> = Result<T, Refusal>;

/// What the public is told instead of an entry; none for the entry as it is.
pub type Told = Option<Vec<Effect>>;

/// The whole world beside the public's copy of it, followed entry by entry.
pub struct Shown {
    closed: ClosedKinds,
    world: State,
}

impl Shown {
    /// `world` as it stands, and the public's copy of it.
    pub fn new(world: State, closed: ClosedKinds) -> (Shown, State) {
        let mut public = world.clone();
        let inside = {
            let places = Places::new(&world, &closed);
            let live = world.nodes.keys();
            live.filter(|n| places.inside(**n)).copied().collect()
        };
        leave_out(&mut public, &inside);
        {
            let places = Places::new(&world, &closed);
            let flights = &mut public.in_flight;
            flights.retain(|_, f| !places.holds(f.pose.frame.node));
        }
        for f in public.in_flight.values_mut() {
            strip(f, &closed);
        }
        (Shown { closed, world }, public)
    }

    /// The whole world, what is inside closed containers with it.
    pub fn world(&self) -> &State {
        &self.world
    }

    /// Follows entry `e`: none when the public is told it as it is, else what it is told instead, to be applied in
    /// order to `public`, its copy before `e`. Each has `e`'s sequence and time, and a thing that comes out with what
    /// is not everyone's in it is the one case of more than one.
    pub fn follow(&mut self, header: &Header, e: &Effect, public: &State) -> R<Told> {
        let told = match &e.body {
            Body::Changes(changes) => self.changes(e, changes, public),
            Body::Transfer(t) => self.transfer(e, t, public)?,
            Body::Timers(timers) => self.timers(e, timers, public),
            Body::Time(_) => None,
        };
        self.world.apply_entry(header, e)?;
        Ok(told)
    }

    fn places(&self) -> Places<'_> {
        Places::new(&self.world, &self.closed)
    }

    fn changes(&self, e: &Effect, changes: &[ChangeRec], public: &State) -> Told {
        let mut places = self.places();
        places.follow(&e.body);
        let touched = places.touched(&e.body);
        let inside: Vec<bool> = touched
            .iter()
            .map(|n| n.is_some_and(|n| places.inside(n)))
            .collect();
        // A link is told when both its ends are in the open, and its end when it was told.
        let mut made = BTreeSet::new();
        let keep: Vec<bool> = changes
            .iter()
            .zip(&inside)
            .map(|(c, inside)| match &c.change {
                Change::Link { link, ends, .. } => {
                    let open = ends.iter().all(|n| !places.known(*n) || !places.inside(*n));
                    if open {
                        made.insert(*link);
                    }
                    open
                }
                Change::Unlink { link } => public.links.contains_key(link) || made.contains(link),
                _ => !inside,
            })
            .collect();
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

    fn transfer(&self, e: &Effect, t: &TransferRec, public: &State) -> R<Told> {
        let places = self.places();
        let nothing = Some(Vec::new());
        match t {
            // Between two places in the open, as it is. Into a closed one or out of one, told where it lands.
            TransferRec::Leave { node, pose, .. } => {
                let told = !places.inside(*node) && !places.holds(pose.frame.node);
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
                if !inside.contains(&true) {
                    return Ok(None);
                }
                if !inside.contains(&false) || places.holds(e.envelope.node) {
                    return Ok(nothing);
                }
                let open = carried.iter().zip(&inside).filter(|(_, i)| !**i);
                Ok(Some(vec![Effect {
                    body: Body::Transfer(TransferRec::Arrive {
                        transfer: *transfer,
                        carried: open.map(|(c, _)| c.clone()).collect(),
                    }),
                    ..e.clone()
                }]))
            }
            TransferRec::Arrive { transfer, .. } => {
                if public.in_flight.contains_key(transfer) || public.arrived.contains(transfer) {
                    return Ok(None);
                }
                let Some(f) = self.world.in_flight.get(transfer) else {
                    return Ok(nothing);
                };
                if places.holds(f.pose.frame.node) {
                    return Ok(Some(gone(e, f, public).into_iter().collect()));
                }
                let mut f = f.clone();
                strip(&mut f, &self.closed);
                f.links
                    .retain(|_, l| !l.ends.iter().any(|n| places.inside(*n)));
                appears(e, &f).map(Some)
            }
            // Where it was all along, or gone from a place the public never saw.
            TransferRec::Settle { transfer } | TransferRec::Return { transfer, .. } => {
                let told = public.in_flight.contains_key(transfer);
                Ok(if told { None } else { nothing })
            }
        }
    }
}

/// What flight `f` carries out of the public's sight: its removal, when the public has it.
fn gone(e: &Effect, f: &Flight, public: &State) -> Option<Effect> {
    let audience = public.nodes.get(&f.root)?.audience;
    Some(Effect {
        envelope: Envelope {
            cause: Cause::World,
            actor: Actor::World,
            audience,
            node: f.root,
            ..e.envelope
        },
        body: Body::Changes(vec![rec(Change::Remove { node: f.root })]),
        events: None,
        rest: Rest::new(),
    })
}

/// What flight `f` brings into the public's sight, made where it lands: an entry for each run of nodes of one
/// audience, a parent before what is in it.
fn appears(e: &Effect, f: &Flight) -> R<Vec<Effect>> {
    let mut out: Vec<Effect> = Vec::new();
    let mut todo = vec![f.root];
    let mut at: BTreeMap<Id, usize> = BTreeMap::new();
    while let Some(id) = todo.pop() {
        let Some(n) = f.nodes.get(&id) else { continue };
        let under = f.nodes.iter().filter(|(_, c)| c.parent == Some(id));
        todo.extend(under.map(|(c, _)| *c));
        let pose = if id == f.root { f.pose } else { pose_of(n)? };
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

/// A node's pose in its parent, as its state keeps it.
fn pose_of(n: &NodeState) -> R<Pose> {
    let missing = || Refusal {
        name: "history-bad",
        detail: "a node carried with no place".into(),
    };
    let (Some(parent), Some(Value::Map(place))) = (n.parent, &n.place) else {
        return Err(missing());
    };
    let frame = Frame {
        node: parent,
        slot: n.slot,
    };
    let mut pose = place.clone();
    pose.insert(1, frame.to_value());
    read_pose(&Value::Map(pose))
}

/// `state` without `ids`, the links at them and their timers.
fn leave_out(state: &mut State, ids: &BTreeSet<Id>) {
    state.nodes.retain(|id, _| !ids.contains(id));
    let open = |ends: &[Id; 2]| !ends.iter().any(|n| ids.contains(n));
    state.links.retain(|_, l| open(&l.ends));
    state.timers.retain(|_, t| !ids.contains(&t.node));
}

/// Flight `f` without what is in the closed containers it carries.
fn strip(f: &mut Flight, closed: &BTreeSet<String>) {
    let inside: BTreeSet<Id> = f
        .nodes
        .keys()
        .filter(|id| {
            let up = |n: &Id| f.nodes.get(n)?.parent;
            std::iter::successors(up(id), up)
                .filter_map(|p| f.nodes.get(&p))
                .any(|p| closed.contains(plain(p.kind.as_str())))
        })
        .copied()
        .collect();
    f.nodes.retain(|id, _| !inside.contains(id));
    f.links
        .retain(|_, l| !l.ends.iter().any(|n| inside.contains(n)));
}
