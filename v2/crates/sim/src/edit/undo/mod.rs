//! Undo, redo and builds with steps (Engine v2 G4, #2795). History is never rewritten (T7): an undo is a new batch of
//! inverse effects appended to the log, and so is a redo. Nothing is rolled back and no checkpoint is restored into a
//! live world.
//!
//! - **Before-values.** When a batch commits, the history keeps what its changes overwrote: each moved or set node's
//!   old pose and fields, and each removed node's whole subtree with every link at it. The inverse follows from T6's
//!   generic layer alone: what the batch created is removed (a link it made, unlinked), what it removed is created
//!   again with the same ids, kinds, poses, audiences, fields and links, and what it moved or set is moved or set back.
//!   A field the batch added is set to the value its reader takes for none, which [`unset`] gives (a state's is its
//!   default in the thing's kind, #9876). A node in motion is brought back at rest where it was.
//! - **What has no inverse shuts nothing (#10422).** A field the batch added that has no such value (T6 has no unset),
//!   and a change of another sort than an edit's, stay as they are and are named ([`Why::Never`]); the rest of the batch
//!   is taken back, and so are the older ones.
//! - **Things, never a game (B10, #4239).** An activity node in what a batch removed (a game under its board) is
//!   left out of the before-values, with its membership links and its members' role links on the node it was under:
//!   undoing the board's removal brings back the board, its fields and its seats, and no activity or role link. The
//!   activity ended when its thing went (`sim::activity`, `souls:activity-ended`).
//! - **Undo, redo.** Undo reverses the newest batch not undone, redo the newest undo, and a new edit clears redo (the
//!   rules of `apps/server/src/god/god.ts`). Each is written by the creator under `Cause::Effect(first)`, where `first`
//!   is the sequence of the reversed batch's first effect ([`replica::edit::reverses`]).
//! - **Same ids.** Undoing a removal brings back the same things with their ids (TRUNK, "Settled at reconciliation";
//!   `v2/docs/ids.md` rule 4), so a redo of an undone place gives back the id the place minted, and later batches still
//!   point at what they named. A thing that was on its way comes back where it was put down last, not where its course has
//!   come to since. The timers of its forms, which its removal dropped, come back with it, due when they were: a count
//!   that refills refills, a wheel that was spun stops, at once where that time went by while the thing was gone. So
//!   do those of a thing that borrows its own entry again.
//! - **Checked like any batch.** An undo or redo passes G1's gate (the world's one creator) and the caller's rule: G2's
//!   guard and judge (#2761) where wired. A refusal changes nothing, neither the world nor the history. It is not asked
//!   how much it changes: that is what its batch did, whose size was.
//! - **Fact by fact ([`left`]).** What an undo or a redo writes is what its batch wrote, where that still reads as the
//!   batch left it. A fact somebody changed since stays as it is, and is named ([`Reversed::stays`]); so no undo takes a
//!   thing from a Soul's hands, for taking it moved it, and none is refused for good for what became of a thing since. A
//!   field holding the value that reads as unset (the values above) reads as an absent one, so an unset value an undo
//!   left where the field was absent before is never a later change: undo, undo again, redo, redo. What stayed is asked
//!   again, and named again where it stays, by the undo after a redo and the redo after that ([`Turned`]).
//! - **Beside what stands there by now ([`Asides`]).** The caller, who knows the solids, says which thing of an undo stands
//!   in another's way, and where it stands instead ([`Found`]); [`Reversed::beside`] says so in turn. One that has no such
//!   spot stays as it is ([`Held`]) and is named ([`Why::Taken`]), and the rest is taken back. Two that stood through each
//!   other before the batch are not in each other's way where they stand so again, which each batch keeps.
//! - **The sky changes by itself (#9771).** The timers of the light, the day and the weather write on the world's root,
//!   where a creator's claims, zones and arrival point are too. What they wrote is no change to such an edit. An edit
//!   that set the weather does compare it. A creator's weather ends by itself, though, and the timer writes only then:
//!   an undo after that takes back whatever else the edit did, leaves the weather of now, and says so
//!   ([`Reversed::weather_stays`]), so the edits before it can still be undone.
//!   A creator's weather with time left that an undo or a redo gives back is written whole, for the timer may have
//!   changed any of its facts since.
//! - **Builds.** A build is a label and step names on batches ([`Step`]). Rewinding to a step undoes the batches after
//!   it, newest first, and stops at the first refusal. A step here is a name on a batch, not K5's checkpoint.
//! - **Named.** Each effect of an undo that changes something carries the named event `souls:undone`, a redo's
//!   `souls:redone`, naming all its changes (#5006 row 14): with the creator as actor, they are its rows in the public
//!   event index, as an edit's `souls:placed` and the rest are ([`crate::edit::events_of`]).
//! - **Told to its creator (#8862).** With each batch it keeps when it was made and what it did to which thing
//!   ([`replica::edit::kept`]), so the creator can be told what is still undoable, what an undo took back and what a redo
//!   brought back, though the public index keeps silent on a closed container ([`History::told`]).
//! - **A start goes on with it ([`keep`]).** The world writes a copy beside itself, and its next start reads it. Where
//!   there is none that fits, a start has no history: a creator who edited before it and asks for an undo or a redo when
//!   none was made since is told so by a name of its own, [`BEFORE_START`] (#10099).
//! - **The one that is meant (#10541).** An undo or a redo may name its edit by its number in that list. That one is
//!   turned, wherever it is among those kept, and no other: what newer edits wrote stays as they left it, fact by fact, as
//!   what a Soul changed does; a thing that this one placed and a newer one changed stays with it. When it is not there
//!   to turn, for it was turned already, it is refused [`NOT_KEPT`]. So one that is sent twice, or after an edit from the
//!   creator's other window, never reaches an edit that was not meant. Where all of it stays, by what somebody put or
//!   changed there since, it is not turned: it stands as before and can be named again. The newest, when none is named, is
//!   turned all the same, or it would shut the older ones.
//!   A newer edit that took away what the older one had put there gives it back when it is undone in its turn, though
//!   the older one is undone: each is taken back by itself.
//! - **Each side by itself.** An operator of the site may edit a world beside its creator ([`replica::operator`]). An
//!   undo or a redo that names no edit is of the newest one of the asker's own side: the creator's (with a creator's
//!   before a hand-over, and a helper's), or that operator's. One of another side is turned only by its name. Newer
//!   edits of another side stand and keep what they wrote ([`Why::Edited`]), for a redo too, and where all of such an edit
//!   stays, some of it by them or by a thing of theirs, it is not turned: it is that side's next still
//!   ([`Reversed::stands`]), until theirs is gone or an older one is named. What only a Soul or the world changed holds it
//!   no more than without them. A new edit clears the redo of its own side alone.
//! - **Bound.** The history keeps at most [`KEPT_MOST`] bytes of inverse effects (64 MiB, an eighth of today's 512 MB
//!   journal cap), measured as their encoded size. What another side than the one that edits or undoes has undone leaves
//!   first, the furthest from being redone before its next; then the oldest batches, whichever side's they are, which can
//!   no longer be undone. What the asker's own side has undone stays, also over the bound, until its next edit clears it.

mod keep;
#[cfg(test)]
mod keep_tests;
mod left;
#[cfg(test)]
mod left_tests;
#[cfg(test)]
mod tests;
mod unset;

pub use self::keep::{FILED_MOST, Filed, Snapshot};
pub use self::left::{Fact, Stays, Why};
use self::left::{Left, Row, Since, Went};
use crate::commit::write;
use crate::edit::safety::{Stood, Who};
use crate::edit::{Committed, Planned, commit};
use replica::apply::Replica;
use replica::edit::kept::{self, Did, State, THINGS_MOST, Thing};
use replica::edit::{Refused, World};
use replica::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Event, Part, Rest, TimerRec,
};
use replica::encode::{Name, Value, encode};
use replica::ids::Id;
use replica::pose::{Frame, Pose, Vec3};
use replica::schedule::calls::F_CALLS;
use replica::schedule::{F_COURSE, F_STEER};
use replica::sky;
use replica::time::Micros;
use replica::tree::{F_BORROWS, Tree};
use replica::world_model::{Audience, End, plain};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;
use unset::{States, Unset};

/// The most bytes of inverse effects a history keeps (the module's notes).
pub const KEPT_MOST: usize = 64 << 20;

/// The refusal of an undo or a redo by a creator whose edits are all from before the world's start (#10099): they
/// stand, and the history a start begins with has none of them.
pub const BEFORE_START: &str = "undo.before-start";
/// An undo or a redo that names its edit, when that one is not there to turn (#10541).
pub const NOT_KEPT: &str = "undo.not-kept";
const BEFORE_START_SAYS: &str = "the world has started again since, and keeps no older edit for undo and redo. What \
     was edited before stands: change it by hand, naming the thing to move, set or remove";

/// Said when only another side has any (the module's notes).
const OTHERS_SAYS: &str = "none of your own edits is left to turn; the ones kept were made by somebody else who may edit \
     this world: ask which edits are kept, and name the one to turn";

/// What a refused undo says to do. Never to change something first and to ask again: that change is the creator's newest
/// edit then, so the next undo takes it back, and the one after is refused as before.
pub const BY_HAND: &str = "change by hand what should be otherwise";

/// The named events of an undo's and a redo's effects (#5006 row 14).
pub const EV_UNDONE: &str = "souls:undone";
pub const EV_REDONE: &str = "souls:redone";

/// The named event an undo (or, with `redo`, a redo) writes on each effect.
fn named(redo: bool) -> &'static str {
    if redo { EV_REDONE } else { EV_UNDONE }
}

/// A build's label and a step's name on a batch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub build: String,
    pub name: String,
}

/// The rule an undo or redo passes before it is written: G2's guard and judge (#2761) where wired. It sees the live
/// replica and the effects about to be written.
pub type Rule<'a> = &'a mut dyn FnMut(&Replica, &[Effect]) -> Result<(), Refused>;

/// One change of an inverse, with the node that writes it (T6 rule 6) and its audience.
#[derive(Clone, Debug)]
struct Write {
    node: Id,
    audience: Audience,
    change: Change,
}

/// A committed batch as the history keeps it.
#[derive(Clone, Debug)]
struct Batch {
    /// The sequence of its first effect: how an undo or redo names it.
    first: u64,
    /// Whose undo and redo it is of, and its number among the edits made: its undo and its redo keep both.
    side: Side,
    made: u64,
    /// What it left of the fact that each change of its inverse writes, in their order.
    left: Vec<Left>,
    /// The sky's facts before and after it, of each timer whose facts it set itself.
    sky: Vec<Sky>,
    /// The changes that reverse it.
    inverse: Vec<Write>,
    /// What of it they do not reverse, and what an undo or a redo of it did not reverse before it.
    never: Vec<Stays>,
    turned_never: Vec<Stays>,
    /// Both ends of each link that its inverse takes away or brings back.
    joined: BTreeSet<Id>,
    /// The things that were in motion and that its inverse brings back at rest.
    stopped: BTreeSet<Id>,
    /// The timers that were pending on each thing its inverse brings back, or gives the entry back that it borrowed.
    timers: BTreeMap<Id, Vec<TimerRec>>,
    /// What each thing it moved or removed went with on a line, and what one that its redo or its undo moves or removes
    /// again went with then.
    rows: BTreeMap<Id, Went>,
    /// What the undo or the redo that wrote it left ([`Turned`]).
    turned: Turned,
    /// What the turn before that one left of the sky, which no undo and no redo takes back, and whether that was a
    /// creator's weather that had ended.
    sky_stays: Vec<Stays>,
    weather_stays: bool,
    /// Those of its things that not everybody may be told of, as they were when it was made ([`unshown`]).
    unshown: BTreeSet<Id>,
    /// What each thing it moved, removed or reshaped stood through before it, and what one that its undo or its redo did
    /// so to did then: where the two stand so again, neither is in the other's way.
    stood: Stood,
    /// What this undo or redo put beside its place.
    put_beside: BTreeSet<Id>,
    step: Option<Step>,
    /// What the edit did, which its undo and its redo keep.
    told: Told,
    /// The encoded size of its inverse and of what is told of it.
    kept: usize,
}

/// What an undo or a redo left as it is, for the batch that the next one writes: its own undo or redo asks for it again.
#[derive(Clone, Debug, Default)]
struct Turned {
    kept: left::Kept,
    /// The timers that go with it.
    timers: BTreeMap<Id, Vec<TimerRec>>,
    sky_stays: Vec<Stays>,
    weather_stays: bool,
}

/// A timer's facts, whole, as they stood before and after a batch. The inverse has only those the batch changed, and
/// the timer may have written the others since.
#[derive(Clone, Debug)]
struct Sky {
    /// Its place in [`SKY`].
    which: usize,
    before: BTreeMap<u64, Value>,
    after: BTreeMap<u64, Value>,
}

/// What the creator is told of a batch: when it was made, what it did, and whether it was undone or redone since.
#[derive(Clone, Debug, Default)]
struct Told {
    at: Micros,
    things: Vec<Thing>,
    more: u64,
    state: State,
    turned: Option<Micros>,
    /// The creator who made it, and who last undid or redid it: not the same one after a hand-over.
    by: Option<Id>,
    turned_by: Option<Id>,
    /// Its encoded size as it was made.
    size: usize,
}

/// When a batch was committed and by whom: an edit that wrote nothing has no effect to say it (#8380).
#[derive(Clone, Copy, Debug)]
pub struct When {
    pub at: Micros,
    pub actor: Actor,
}

/// Whether what is in a node of a tree is in a closed container: the world's own rule, which this crate does not hold.
pub type Closes<'a> = &'a dyn Fn(&Tree, Id) -> bool;

fn by(actor: Actor) -> Option<Id> {
    match actor {
        Actor::Creator(c) => Some(c),
        _ => None,
    }
}

/// Whose edits an undo with no name reaches (the module's notes): the creator's side, or one operator's, by its id.
type Side = Option<Id>;

fn side(actor: Actor) -> Side {
    by(actor).filter(|id| replica::operator::is(*id))
}

impl Told {
    /// What `part` did: each thing it placed (with what it placed in it as one), moved, changed or removed, once each,
    /// at most [`THINGS_MOST`] and the rest counted. A thing removed is told as `before` had it.
    fn of(before: &Before, tree: &Tree, part: &Part, closes: Closes<'_>) -> Told {
        let mut told = Told {
            at: part.effects.first().map_or(0, |e| e.envelope.at),
            by: part.effects.first().and_then(|e| by(e.envelope.actor)),
            ..Told::default()
        };
        let made: BTreeSet<Id> = part
            .effects
            .iter()
            .flat_map(|e| match &e.body {
                Body::Changes(cs) => cs.as_slice(),
                _ => &[],
            })
            .filter_map(|c| match &c.change {
                Change::Create { node, .. } => Some(*node),
                _ => None,
            })
            .collect();
        let now = |id: Id| tree.handle(id).and_then(|h| tree.node(h));
        let mut seen = BTreeSet::new();
        for e in &part.effects {
            let Body::Changes(cs) = &e.body else { continue };
            for c in cs {
                let (did, node) = match &c.change {
                    Change::Create { node, .. } => (Did::Placed, *node),
                    Change::Reparent { node, .. } => (Did::Moved, *node),
                    Change::Remove { node } => (Did::Removed, *node),
                    Change::Set { node, .. } | Change::Rows { node, .. } => (Did::Changed, *node),
                    _ => (Did::Changed, e.envelope.node),
                };
                if did != Did::Placed && made.contains(&node) {
                    continue;
                }
                let was = before.nodes.get(&node);
                let (kind, parent) = match (now(node), was) {
                    (Some(n), _) => (n.kind().clone(), n.parent()),
                    (None, Some(w)) => (w.kind.clone(), w.parent),
                    (None, None) => continue,
                };
                if did == Did::Placed && parent.is_some_and(|p| made.contains(&p)) {
                    continue;
                }
                if !seen.insert((did, node)) {
                    continue;
                }
                if told.things.len() == THINGS_MOST {
                    told.more += 1;
                    continue;
                }
                let short = |k: &Name| Name::new(plain(k.as_str())).unwrap_or_else(|| k.clone());
                // What it is in now, or was in before the edit when it is gone: that may be gone with it.
                let gone = now(node).is_none();
                let within = |p: Id| match gone {
                    true => before.within.get(&node).cloned(),
                    false => now(p).map(|n| n.kind().clone()),
                };
                told.things.push(Thing {
                    did,
                    node,
                    kind: short(&kind),
                    parent: parent.and_then(|p| within(p).map(|k| (p, short(&k)))),
                    closed: match gone {
                        true => before.closed.contains(&node),
                        false => parent.is_some_and(|p| closes(tree, p)),
                    },
                });
            }
        }
        let size = |t: &Thing| encode(&t.to_value()).map_or(0, |b| b.len());
        told.size = told.things.iter().map(size).sum();
        told
    }

    /// This edit as undone, or redone, at `at`.
    fn turned(&self, redo: bool, at: Micros, actor: Actor) -> Told {
        Told {
            state: if redo { State::Redone } else { State::Undone },
            turned: Some(at),
            turned_by: by(actor),
            ..self.clone()
        }
    }
}

impl Batch {
    /// The things its undo is about.
    fn ids(&self) -> impl Iterator<Item = Id> + '_ {
        let written = self.inverse.iter().filter_map(|w| left::node_of(&w.change));
        let within = self.left.iter().flat_map(Left::within);
        written.chain(within).chain(self.turned.kept.ids())
    }

    /// What the things its inverse puts somewhere went with there, as they stood `before`.
    fn goes_with(&mut self, before: &Before) {
        let row = |id| before.nodes.get(&id)?.row.clone();
        self.rows = left::went(&self.inverse, row);
    }

    /// About how much of the history's limit its rows take.
    fn rows_size(&self) -> usize {
        self.rows.values().map(|went| went.row.len() * 96).sum()
    }

    /// Asks again for what the turn before the last one left: `turned`, and the `rows` of the last one.
    fn asks_again(&mut self, turned: &Turned, rows: &BTreeMap<Id, Went>) {
        for (id, went) in rows {
            // Put back by itself to the same place, it may still say that it goes behind the first.
            let own = self.rows.get(id);
            if own.is_none_or(|own| own.at == went.at) {
                self.rows.insert(*id, went.clone());
            }
        }
        self.sky_stays.clone_from(&turned.sky_stays);
        self.weather_stays = turned.weather_stays;
        turned.kept.again(&mut self.inverse, &mut self.left);
        for (id, timers) in &turned.timers {
            let own = self.timers.entry(*id);
            own.or_insert_with(|| timers.clone());
        }
    }

    /// Those, and the things of what it does not reverse.
    fn told_of(&self) -> impl Iterator<Item = Id> + '_ {
        self.ids().chain(self.never.iter().map(|s| s.thing))
    }

    fn tell(&self) -> kept::Edit {
        kept::Edit {
            first: self.first,
            at: self.told.at,
            state: self.told.state,
            turned: self.told.turned,
            by: self.told.by,
            turned_by: self.told.turned_by,
            things: self.told.things.clone(),
            more: self.told.more,
            step: self
                .step
                .as_ref()
                .map(|s| (s.build.clone(), s.name.clone())),
        }
    }
}

/// A node as it was before a batch.
#[derive(Clone, Debug)]
struct Was {
    kind: Name,
    parent: Option<Id>,
    /// Its pose in its parent's frame; none for the zone's root.
    pose: Option<Pose>,
    audience: Audience,
    /// Shared with the tree they were read from: the open ground's hold all its tiles.
    fields: Arc<BTreeMap<u64, Value>>,
    moving: bool,
    /// The timers of its forms, pending. How long a thing left lying lasts begins anew ([`crate::expiry`]).
    timers: Vec<TimerRec>,
    /// What it goes with on a line ([`left::row`]).
    row: Option<Row>,
}

/// A link as it was before a batch.
#[derive(Clone, Debug)]
struct LinkWas {
    ty: Name,
    ends: [Id; 2],
    owner: End,
    audience: Audience,
}

/// The before-values of the nodes a batch is about to touch: read with [`Before::of`] just before the batch is
/// written, and handed to [`History::record`] with the part it wrote.
#[derive(Default)]
pub struct Before {
    nodes: BTreeMap<Id, Was>,
    links: BTreeMap<Id, LinkWas>,
    /// The kind each of them was in, and those that were in a closed container ([`Before::closing`]): a thing may go
    /// together with what it was in (#8862).
    within: BTreeMap<Id, Name>,
    closed: BTreeSet<Id>,
    /// What each of them stood through ([`Before::through`]).
    stood: Stood,
}

impl Before {
    /// These, with which of them are in a closed container on `tree`, the one they were read on.
    pub fn closing(mut self, tree: &Tree, closes: Closes<'_>) -> Before {
        let inside = |(id, w): (&Id, &Was)| w.parent.filter(|p| closes(tree, *p)).map(|_| *id);
        self.closed = self.nodes.iter().filter_map(inside).collect();
        self
    }

    /// These, with what the things among them stood through, which the check of the batch found
    /// (`crate::edit::safety::stood`).
    pub fn through(self, stood: Stood) -> Before {
        Before { stood, ..self }
    }

    /// The nodes `ids` (and the links at them) as they stand on `tree`.
    pub fn of(tree: &Tree, ids: impl IntoIterator<Item = Id>) -> Before {
        let mut b = Before::default();
        for id in ids {
            if b.nodes.contains_key(&id) {
                continue;
            }
            let Some(h) = tree.handle(id) else { continue };
            let Some(n) = tree.node(h) else { continue };
            let pose = n.parent().zip(n.place()).map(|(p, at)| Pose {
                frame: Frame {
                    node: p,
                    slot: n.slot(),
                },
                position: at.position,
                orientation: at.orientation,
                support: at.support,
            });
            let parent = n.parent().and_then(|p| tree.handle(p));
            if let Some(p) = parent.and_then(|h| tree.node(h)) {
                b.within.insert(id, p.kind().clone());
            }
            b.nodes.insert(
                id,
                Was {
                    kind: n.kind().clone(),
                    parent: n.parent(),
                    pose,
                    audience: n.audience(),
                    fields: Arc::clone(n.shared_fields()),
                    moving: n.moved().is_some(),
                    timers: tree
                        .timers_on(id)
                        .filter(|(_, t)| t.name.as_str() != crate::expiry::ENDS)
                        .map(|(timer, t)| TimerRec::Set {
                            timer,
                            due: t.due,
                            name: t.name.clone(),
                        })
                        .collect(),
                    row: left::row(tree, id),
                },
            );
            for e in tree.links_of(h).unwrap_or(&[]) {
                if let Some((ty, ends, owner, audience)) = tree.link(e.link) {
                    b.links.insert(
                        e.link,
                        LinkWas {
                            ty: ty.clone(),
                            ends,
                            owner,
                            audience,
                        },
                    );
                }
            }
        }
        b.without_activities();
        b
    }

    /// B10 (#4239): an undo restores things, never a game. An activity node among them (its fields an activity's,
    /// `replica::activity::Node`) is left out, with every link at it (its memberships) and each member's role link on
    /// the node it was under (a link of the member's role's type between that node and the member's body or Soul).
    /// So undoing a board's removal brings the board, its fields and its seats back, and no activity or role link.
    fn without_activities(&mut self) {
        let games: Vec<(Id, Option<Id>, Vec<replica::activity::Member>)> = self
            .nodes
            .iter()
            .filter_map(|(id, w)| {
                let n = replica::activity::Node::from_fields(&w.fields).ok()?;
                Some((*id, w.parent, n.members))
            })
            .collect();
        for (id, under, members) in &games {
            self.nodes.remove(id);
            self.links.retain(|_, l| {
                if l.ends.contains(id) {
                    return false;
                }
                let Some(at) = under.filter(|p| l.ends.contains(p)) else {
                    return true;
                };
                let other = if l.ends[0] == at {
                    l.ends[1]
                } else {
                    l.ends[0]
                };
                !members
                    .iter()
                    .any(|m| m.role == l.ty && (m.body == other || m.soul == other))
            });
        }
    }
}

/// `id` and every node below it on `tree`.
fn subtree(tree: &Tree, id: Id) -> Vec<Id> {
    let mut out = Vec::new();
    let mut stack = vec![id];
    while let Some(id) = stack.pop() {
        let Some(h) = tree.handle(id) else { continue };
        out.push(id);
        for c in tree.children(h).unwrap_or(&[]) {
            if let Some(n) = tree.node(*c) {
                stack.push(n.id());
            }
        }
    }
    out
}

/// Those of `ids` that not everybody may be told of, on `tree` or, of one that is gone, as `before` had it: in a closed
/// container by `closes`, or with it or anything it is in for some alone.
fn unshown(
    ids: impl IntoIterator<Item = Id>,
    before: &Before,
    tree: &Tree,
    closes: Closes<'_>,
) -> BTreeSet<Id> {
    let hidden = |id: &Id| {
        let mut above = Some(*id);
        while let Some(id) = above {
            let (audience, parent, closed) = match tree.handle(id).and_then(|h| tree.node(h)) {
                Some(n) => (
                    n.audience(),
                    n.parent(),
                    n.parent().is_some_and(|p| closes(tree, p)),
                ),
                None => match before.nodes.get(&id) {
                    Some(w) => (w.audience, w.parent, before.closed.contains(&id)),
                    None => return false,
                },
            };
            if closed || audience != Audience::Everyone {
                return true;
            }
            above = parent;
        }
        false
    };
    let all: BTreeSet<Id> = ids.into_iter().collect();
    all.into_iter().filter(hidden).collect()
}

/// What the timer of the light, of the day and of the weather each write on the world's root. A creator sets the
/// weather's too (`crate::edit::weather`).
const SKY: [std::ops::RangeInclusive<u64>; 3] = [
    sky::F_LIGHT..=sky::F_LIGHT_NEXT,
    sky::F_DATE..=sky::F_DAY_NEXT,
    sky::F_WEATHER..=sky::F_WEATHER_NEXT,
];
const WEATHER: usize = 2;

/// The value `write` sets a field of the world's root to, when it is a field `wanted`.
fn sets_on_root<'a>(
    tree: &Tree,
    write: &'a Write,
    wanted: &dyn Fn(u64) -> bool,
) -> Option<&'a Value> {
    match &write.change {
        Change::Set {
            node, field, to, ..
        } if wanted(*field) && tree.handle(*node) == Some(tree.root()) => Some(to),
        _ => None,
    }
}

/// The sky's facts of the timer `which` ([`SKY`]) among the root's `fields`.
fn sky_in(fields: Option<&BTreeMap<u64, Value>>, which: usize) -> BTreeMap<u64, Value> {
    let facts = fields.into_iter().flat_map(|f| f.range(SKY[which].clone()));
    facts.map(|(k, v)| (*k, v.clone())).collect()
}

/// [`sky_in`], as they stand.
fn sky_on(tree: &Tree, which: usize) -> BTreeMap<u64, Value> {
    sky_in(tree.node(tree.root()).map(|n| n.fields()), which)
}

/// `writes`, with the root's weather written whole as `back` in place of what they write of it.
fn with_weather(tree: &Tree, writes: &mut Vec<Write>, back: &BTreeMap<u64, Value>) {
    let of = |w: &Write| sets_on_root(tree, w, &|k| SKY[WEATHER].contains(&k)).is_some();
    let ends = |w: &Write| sets_on_root(tree, w, &|k| k == sky::F_WEATHER_UNTIL).is_some();
    let Some(first) = writes.iter().position(|w| of(w) || ends(w)) else {
        return;
    };
    let (node, audience) = (writes[first].node, writes[first].audience);
    let now = sky_on(tree, WEATHER);
    writes.retain(|w| !of(w));
    let facts = back.iter().filter(|(k, v)| now.get(k) != Some(v));
    let facts = facts.map(|(k, v)| Write {
        node,
        audience,
        change: Change::Set {
            node,
            field: *k,
            to: v.clone(),
            by: None,
        },
    });
    let facts: Vec<Write> = facts.collect();
    writes.splice(first..first, facts);
}

/// Whether a creator's weather holds at `at`: as the world stands, and once `writes` are written. While one holds, the
/// timer leaves the weather alone (`crate::daylight`).
fn creators_weather(tree: &Tree, writes: &[Write], at: Micros) -> (bool, bool) {
    let holds = |until: &Value| sky::as_int(until).is_some_and(|u| u > at);
    let now = tree.node(tree.root());
    let now = now.and_then(|n| n.fields().get(&sky::F_WEATHER_UNTIL));
    let then = writes
        .iter()
        .find_map(|w| sets_on_root(tree, w, &|k| k == sky::F_WEATHER_UNTIL));
    (now.is_some_and(holds), then.or(now).is_some_and(holds))
}

/// The changes that reverse a batch, and what of it has none.
#[derive(Default)]
struct Inverse {
    writes: Vec<Write>,
    never: Vec<Stays>,
    /// [`Batch::stopped`].
    stopped: BTreeSet<Id>,
}

/// The changes that reverse `part`, read from what it overwrote (`before`) and the live tree after it.
fn inverse(before: &Before, unset: &Unset<'_>, part: &Part) -> Inverse {
    let tree = unset.tree;
    let mut never: Vec<Stays> = Vec::new();
    let mut stopped = BTreeSet::new();
    let mut has_none = |thing: Id, fact: Fact| {
        let now = tree.handle(thing).and_then(|h| tree.node(h));
        let kind = now.map(|n| n.kind().clone());
        let kind = kind.or_else(|| before.nodes.get(&thing).map(|w| w.kind.clone()));
        let said = |s: &Stays| (s.thing, s.fact) == (thing, fact);
        if let Some(kind) = kind
            && !never.iter().any(said)
        {
            let why = Why::Never;
            never.push(Stays {
                thing,
                kind,
                fact,
                why,
            });
        }
    };
    let alive = |id: Id| tree.handle(id).is_some();
    let mut created = Vec::new();
    let mut linked = Vec::new();
    let mut changed = BTreeSet::new();
    // The fields the batch wrote as rows, with the rows it wrote: they go back as rows too (#8380). And the fields it
    // set whole.
    let mut rowed: BTreeMap<(Id, u64), Vec<&Value>> = BTreeMap::new();
    let mut set = BTreeSet::new();
    for e in &part.effects {
        let cs = match &e.body {
            Body::Changes(cs) => cs,
            // Those of a thing it brought back, which go with the thing.
            Body::Timers(_) => continue,
            _ => {
                has_none(e.envelope.node, Fact::Place);
                continue;
            }
        };
        for c in cs {
            match &c.change {
                Change::Create { node, .. } => created.push(*node),
                Change::Link { link, .. } => linked.push(*link),
                Change::Remove { .. } => {}
                Change::Rows {
                    node, field, rows, ..
                } => {
                    changed.insert(*node);
                    rowed.entry((*node, *field)).or_default().extend(rows);
                }
                Change::Set { node, field, .. } => {
                    changed.insert(*node);
                    set.insert((*node, *field));
                }
                Change::Reparent { node, .. } => {
                    changed.insert(*node);
                }
                // A link it took away, which one of its ends had before.
                Change::Unlink { link } if before.links.contains_key(link) => {}
                Change::Unlink { .. } => has_none(e.envelope.node, Fact::Join),
                Change::Motion(m) => has_none(m.node, Fact::Place),
            }
        }
    }
    let now = |id: Id| tree.handle(id).and_then(|h| tree.node(h));
    let mut out = Vec::new();
    // What the batch placed and is still here: the topmost of each, newest first, by itself.
    let made: BTreeSet<Id> = created.iter().copied().filter(|id| alive(*id)).collect();
    for id in created.iter().rev().filter(|id| made.contains(id)) {
        let n = now(*id).expect("alive");
        if n.parent().is_some_and(|p| made.contains(&p)) {
            continue;
        }
        out.push(Write {
            node: *id,
            audience: n.audience(),
            change: Change::Remove { node: *id },
        });
    }
    // The links it made that removing those leaves, by their owning ends.
    for link in linked.iter().rev() {
        let Some((_, ends, owner, audience)) = tree.link(*link) else {
            continue;
        };
        if ends.iter().any(|e| made.contains(e)) {
            continue;
        }
        out.push(Write {
            node: ends[usize::from(owner == End::Second)],
            audience,
            change: Change::Unlink { link: *link },
        });
    }
    // What it removed, parents first, each created by its parent; then the links at it.
    let gone: BTreeMap<Id, &Was> = before
        .nodes
        .iter()
        .filter(|(id, _)| !alive(**id))
        .map(|(id, w)| (*id, w))
        .collect();
    let mut kids: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
    for (id, w) in &gone {
        if let Some(p) = w.parent {
            kids.entry(p).or_default().push(*id);
        }
    }
    let mut stack: Vec<Id> = gone
        .iter()
        .filter(|(_, w)| w.parent.is_none_or(|p| !gone.contains_key(&p)))
        .map(|(id, _)| *id)
        .rev()
        .collect();
    while let Some(id) = stack.pop() {
        let w = gone[&id];
        let Some(pose) = w.pose else {
            has_none(id, Fact::There);
            continue;
        };
        if w.moving {
            stopped.insert(id);
        }
        out.push(Write {
            node: pose.frame.node,
            audience: w.audience,
            change: Change::Create {
                node: id,
                kind: w.kind.clone(),
                pose,
                audience: w.audience,
                fields: brought_back(&w.fields),
            },
        });
        stack.extend(kids.get(&id).into_iter().flatten().rev());
    }
    for (link, l) in &before.links {
        if tree.link(*link).is_none() {
            out.push(Write {
                node: l.ends[usize::from(l.owner == End::Second)],
                audience: l.audience,
                change: Change::Link {
                    link: *link,
                    ty: l.ty.clone(),
                    ends: l.ends,
                    owner: l.owner,
                    audience: l.audience,
                },
            });
        }
    }
    // What it moved or set and is still here: back to its old pose and fields.
    for id in &changed {
        let (Some(w), Some(n)) = (before.nodes.get(id), now(*id)) else {
            continue;
        };
        if n.parent() != w.parent {
            has_none(*id, Fact::Place);
        } else if let (Some(pose), Some(p), Some(at)) = (w.pose, n.parent(), n.place()) {
            let here = (n.slot(), at.position, at.orientation, at.support);
            if here
                != (
                    pose.frame.slot,
                    pose.position,
                    pose.orientation,
                    pose.support,
                )
            {
                out.push(Write {
                    node: *id,
                    audience: n.audience(),
                    change: Change::Reparent {
                        node: *id,
                        from: Frame {
                            node: p,
                            slot: n.slot(),
                        },
                        pose,
                    },
                });
            }
        }
        let none = unset.of(&n);
        let added = |k: &u64| n.fields().contains_key(k) && !w.fields.contains_key(k);
        // The entry a thing borrows for the first time stays, and with it what the edit gave the thing by it: all but
        // the engine's own fields, which mean the same with any entry.
        let borrows = added(&F_BORROWS) && none(F_BORROWS).is_none();
        let goes = |k: u64| !borrows || replica::edit::claims::neutral(k).is_some();
        for k in n.fields().keys().filter(|k| added(k)) {
            // A field the batch added is set back to the value that reads as unset, where its reader has one (a
            // claim list, a plan; a state of the thing's kind; on the world's root, a creator's weather end or
            // strike); any other has no inverse, since T6 has no unset.
            let Some(to) = none(*k).filter(|_| goes(*k)) else {
                has_none(*id, Fact::Field(*k));
                continue;
            };
            out.push(Write {
                node: *id,
                audience: n.audience(),
                change: Change::Set {
                    node: *id,
                    field: *k,
                    to,
                    by: None,
                },
            });
        }
        for (field, to) in w.fields.iter() {
            let at = (*id, *field);
            let here = n.fields().get(field);
            // #10197: of a field in blocks, which may be as large as the world, only the rows written are compared, and
            // how many there are (#10541).
            let written = here.zip(rowed.get(&at));
            let only = written
                .filter(|(h, _)| !set.contains(&at) && tree.keeps_in_blocks(*field, h))
                .and_then(|(h, rows)| tree.rows_undone(*field, h, to, rows));
            let same = match &only {
                Some((rows, len)) => rows.is_empty() && len.is_none(),
                None => here == Some(to),
            };
            if same {
                continue;
            }
            if !goes(*field) {
                has_none(*id, Fact::Field(*field));
                continue;
            }
            // #8380: a field the batch wrote as rows goes back as the rows it changed.
            let rows = match only {
                Some(one) => Some(vec![one]),
                None => written.and_then(|(h, _)| tree.rows_to(*field, h, to)),
            };
            let changes = match rows {
                Some(all) => all
                    .into_iter()
                    .map(|(rows, len)| Change::Rows {
                        node: *id,
                        field: *field,
                        rows,
                        len,
                    })
                    .collect(),
                None => vec![Change::Set {
                    node: *id,
                    field: *field,
                    to: to.clone(),
                    by: None,
                }],
            };
            out.extend(changes.into_iter().map(|change| Write {
                node: *id,
                audience: n.audience(),
                change,
            }));
        }
    }
    Inverse {
        writes: out,
        never,
        stopped,
    }
}

/// What a removed thing with these `fields` comes back with: all of them, but for one that was driven or went from stop to
/// stop, what had it on its way (#4932, #10182). Its course went on while it was gone, so with it the thing would be
/// wherever that has come to by now, where nobody asked who stands there. It comes back where it was put down last, as the
/// guard asks about it, and sets off anew. One that went from stop to stop once keeps an empty field for it, and the
/// course it was given since is its own.
fn brought_back(fields: &BTreeMap<u64, Value>) -> BTreeMap<u64, Value> {
    let mut out = fields.clone();
    if left::has_line(fields) || crate::ground::scene::under_way(fields) {
        out.retain(|k, _| ![F_COURSE, F_STEER, F_CALLS].contains(k));
    }
    out
}

/// `writes` as effects from sequence `first`: a run of writes with the same writer and audience shares one effect,
/// each with the named event `event` naming all its changes, when given.
fn effects(
    writes: &[Write],
    first: u64,
    at: Micros,
    cause: Cause,
    actor: Actor,
    event: Option<&str>,
) -> Vec<Effect> {
    let mut groups: Vec<(Id, Audience, Vec<ChangeRec>)> = Vec::new();
    for w in writes {
        let rec = ChangeRec {
            change: w.change.clone(),
            rest: Rest::new(),
        };
        match groups.last_mut() {
            Some((n, a, list)) if *n == w.node && *a == w.audience => list.push(rec),
            _ => groups.push((w.node, w.audience, vec![rec])),
        }
    }
    groups
        .into_iter()
        .zip(first..)
        .map(|((node, audience, changes), sequence)| Effect {
            envelope: Envelope {
                sequence,
                at,
                cause,
                actor,
                audience,
                node,
            },
            events: event.map(|name| {
                vec![Event {
                    name: Name::new(name).expect("a constant name"),
                    fields: BTreeMap::new(),
                    changes: (0..changes.len() as u64).collect(),
                    rest: Rest::new(),
                }]
            }),
            body: Body::Changes(changes),
            rest: Rest::new(),
        })
        .collect()
}

/// The thing whose timers go back with `change`: one brought back, and one given the entry back whose forms they are of
/// (another entry knows no such form, so one that came due meanwhile came to nothing).
fn has_timers(change: &Change) -> Option<Id> {
    match change {
        Change::Create { node, .. } => Some(*node),
        Change::Set { node, field, .. } if *field == F_BORROWS => Some(*node),
        _ => None,
    }
}

impl Batch {
    /// `writes` of its inverse as effects on `live`, then the timers that go back with them ([`has_timers`]) and are not
    /// pending, due when they were: the time a thing was gone counts, so one that came due meanwhile fires at once.
    fn effects(
        &self,
        writes: &[Write],
        live: &Replica,
        at: Micros,
        actor: Actor,
        event: &str,
    ) -> Vec<Effect> {
        let cause = Cause::Effect(self.first);
        let first = live.version();
        let mut all = effects(writes, first, at, cause, actor, Some(event));
        for w in writes {
            let Some(node) = has_timers(&w.change) else {
                continue;
            };
            let pending = live.tree().timers();
            let gone = |t: &&TimerRec| match t {
                TimerRec::Set { timer, .. } => !pending.contains_key(timer),
                TimerRec::Clear { .. } => false,
            };
            let timers = self.timers.get(&node).into_iter().flatten();
            let timers: Vec<_> = timers.filter(gone).cloned().collect();
            if timers.is_empty() {
                continue;
            }
            all.push(Effect {
                envelope: Envelope {
                    sequence: first + all.len() as u64,
                    at,
                    cause,
                    actor,
                    audience: w.audience,
                    node,
                },
                body: Body::Timers(timers),
                events: None,
                rest: Rest::new(),
            });
        }
        all
    }
}

/// The nodes an inverse overwrites, read before it is written: each moved or set node, a removed node's subtree.
fn reads(tree: &Tree, writes: &[Write]) -> Vec<Id> {
    let mut ids = Vec::new();
    for w in writes {
        match &w.change {
            Change::Remove { node } => ids.extend(subtree(tree, *node)),
            Change::Reparent { node, .. }
            | Change::Set { node, .. }
            | Change::Rows { node, .. } => ids.push(*node),
            _ => {}
        }
    }
    ids
}

/// What an undo or redo wrote: its part, for the log and the views.
#[derive(Clone, Debug)]
pub struct Reversed {
    pub part: Arc<Part>,
    /// The sequence of the reversed batch's first effect, which the part's cause names.
    pub reverses: u64,
    /// The batch set the weather, a creator's weather has ended by itself since, and the weather of now was left (the
    /// module's notes).
    pub weather_stays: bool,
    /// What the batch had written and somebody changed since, or what has no inverse: left as it is now, everything else
    /// taken back ([`left`]). And what is back but goes with the others of its line no more ([`Why::GoneOn`]).
    pub stays: Vec<Stays>,
    /// What it put beside its place.
    pub beside: Asides,
    /// What it brought back at rest where it was, that was in motion when it was taken away.
    pub stopped: Vec<Id>,
    /// Those of the batch's things that not everybody may be told of, as they were when it was made.
    pub unshown: BTreeSet<Id>,
    /// Who made the batch, and when.
    pub made: Made,
    /// It was asked for without its name, and all of it stays, some by a newer edit of another side: it was not turned and
    /// is the next one of its side still.
    pub stands: bool,
}

/// Who made an edit (none: no creator did), and when.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Made {
    pub by: Option<Id>,
    pub at: Micros,
}

/// What an undo or a redo would write ([`History::preview`]).
#[derive(Clone, Debug)]
pub struct Preview {
    pub effects: Vec<Effect>,
    /// Those of its things that fit nowhere but where they go: they go with others on a line there.
    pub exact: BTreeSet<Id>,
    /// What stood through what before the batch it takes back.
    pub stood: Stood,
    again: Again,
}

/// What an undo or a redo is found from once more, off the clock.
#[derive(Clone, Debug)]
struct Again {
    batch: Arc<Batch>,
    states: Arc<States>,
    since: Since,
    beside: Beside,
    newer: Newer,
    actor: Actor,
    at: Micros,
    redo: bool,
    of: Option<u64>,
}

impl Preview {
    /// The one it was asked of by its `first`, none when the newest was meant.
    pub fn of(&self) -> Option<u64> {
        self.again.of
    }

    /// What it would write on `copy` with what `held` names left as it is, and which of its things fit nowhere else then.
    pub fn without(
        &self,
        held: &Held,
        copy: &Replica,
    ) -> Result<(Vec<Effect>, BTreeSet<Id>), Refused> {
        let Again {
            batch,
            states,
            since,
            beside,
            newer,
            actor,
            at,
            redo,
            ..
        } = &self.again;
        let seen = Seen {
            states,
            since,
            beside,
            newer,
        };
        let admitted = admit(batch, seen, copy, *at, held)?;
        let event = named(*redo);
        let effects = batch.effects(&admitted.writes, copy, *at, *actor, event);
        Ok((effects, admitted.exact))
    }
}

/// What an undo or a redo leaves as it is because something else stands there by now, each with what does, where that is
/// known: the things that it does not put back where they were, one that is gone among them, and those whose shape it
/// leaves.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub places: BTreeMap<Id, Option<Id>>,
    pub shapes: BTreeMap<Id, Option<Id>>,
}

/// What the check of an undo or a redo found on the solids of the world, which the history does not read.
#[derive(Clone, Debug, Default)]
pub struct Found {
    /// The things that have to stand beside their places.
    pub asides: Asides,
    /// Those that have no such spot.
    pub held: Held,
    /// What the things it moves, removes or reshapes stand through before it.
    pub stood: Stood,
    /// What then stands of the things whose state or size it gives back, written after the rest (#11564).
    pub follows: Vec<Effect>,
}

/// Where a thing that an undo or a redo brings back or moves back stands instead: at `at` and not at `from`, both in the
/// frame of what it is in, for `by` stands there by now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aside {
    pub from: Vec3,
    pub at: Vec3,
    pub by: Id,
}

/// The things put beside their place, by their ids.
pub type Asides = BTreeMap<Id, Aside>;

/// The place that each thing put beside its place stands for, by where it stands.
type Beside = BTreeMap<(Id, Vec3), Vec3>;

fn stands_for(asides: &Asides) -> impl Iterator<Item = ((Id, Vec3), Vec3)> + '_ {
    asides.iter().map(|(id, a)| ((*id, a.at), a.from))
}

/// The encoded size of `writes`.
fn size(writes: &[Write]) -> usize {
    let effects = effects(writes, 0, 0, Cause::World, Actor::World, None);
    let bytes = effects.iter().map(|e| encode(&e.to_value()));
    bytes.map(|b| b.map_or(0, |b| b.len())).sum()
}

impl Turned {
    /// About how much of the history's limit it takes.
    fn size(&self) -> usize {
        let timers: usize = self.timers.values().map(Vec::len).sum();
        size(&self.kept.writes) + self.kept.ids().count() * 32 + timers * 64
    }
}

/// What of a batch's inverse is written on the world as it stands.
struct Admitted {
    writes: Vec<Write>,
    /// [`Reversed::stays`] and [`Reversed::weather_stays`].
    stays: Vec<Stays>,
    weather_stays: bool,
    /// What its redo writes besides, and what fits nowhere else ([`left::Admits`]).
    again: Vec<Write>,
    exact: BTreeSet<Id>,
    turned: Turned,
}

/// The facts that newer edits which stand wrote, of things of one that is undone before them ([`History::newer`]).
type Newer = BTreeSet<(Id, Fact)>;

/// What the history knows of the things its batches name.
#[derive(Clone, Copy)]
struct Seen<'a> {
    states: &'a States,
    since: &'a Since,
    beside: &'a Beside,
    newer: &'a Newer,
}

/// What of `b`'s inverse is written on `live` at `at` ([`left`]) with what `held` names left as it is, or why nothing is.
fn admit(
    b: &Batch,
    seen: Seen<'_>,
    live: &Replica,
    at: Micros,
    held: &Held,
) -> Result<Admitted, Refused> {
    let inverse = &b.inverse;
    let tree = live.tree();
    let unset = Unset::on(tree, seen.states);
    let left::Admits {
        mut writes,
        mut stays,
        again,
        kept,
        exact,
    } = left::admit(
        &unset,
        inverse,
        (&b.left, &b.rows),
        (seen.since, seen.newer),
        seen.beside,
        held,
    )?;
    let mut weather_stays = b.weather_stays;
    let mut sky_stays = b.sky_stays.clone();
    for Sky {
        which,
        before,
        after,
    } in &b.sky
    {
        // A creator's weather may be held by its end alone.
        let of = |k| SKY[*which].contains(&k) || (*which == WEATHER && k == sky::F_WEATHER_UNTIL);
        let writes_it = |w: &Write| sets_on_root(tree, w, &of).is_some();
        // Its end was changed since, by somebody else: the weather stays with it, and is named.
        if sky_on(tree, *which) == *after || !writes.iter().any(writes_it) {
            continue;
        }
        // The end of a creator's weather is no timer's to write, so it is as the batch left it here: when no
        // creator's weather holds, only the timer has changed the weather since.
        let (holds, then) = creators_weather(tree, &writes, at);
        if *which != WEATHER || holds {
            writes.retain(|w| !writes_it(w));
            if let Some(root) = tree.node(tree.root()) {
                sky_stays.push(Stays {
                    thing: root.id(),
                    kind: root.kind().clone(),
                    fact: Fact::Field(*SKY[*which].start()),
                    why: Why::Changed(None),
                });
            }
            continue;
        }
        // A creator's weather with time left comes back whole; one that is past, or the world's own of then, does not.
        if then {
            with_weather(tree, &mut writes, before);
        } else {
            writes.retain(|w| sets_on_root(tree, w, &|k| SKY[WEATHER].contains(&k)).is_none());
            weather_stays = true;
        }
    }
    stays.extend(sky_stays.iter().cloned());
    let of = |w: &Write| has_timers(&w.change).filter(|id| b.timers.contains_key(id));
    let timers = kept.writes.iter().filter_map(of);
    let timers = timers.map(|id| (id, b.timers[&id].clone())).collect();
    Ok(Admitted {
        writes,
        stays,
        weather_stays,
        again,
        exact,
        turned: Turned {
            kept,
            timers,
            sky_stays,
            weather_stays,
        },
    })
}

/// What a rewind did: the parts it wrote, newest batch's undo first, and the refusal it stopped at, if any.
#[derive(Clone, Debug)]
pub struct Rewound {
    pub parts: Vec<Reversed>,
    pub stopped: Option<Refused>,
}

/// The history of one world's edits: the batches that can be undone and the undos that can be redone.
#[derive(Debug)]
pub struct History {
    done: VecDeque<Arc<Batch>>,
    undone: Vec<Arc<Batch>>,
    kept: usize,
    limit: usize,
    /// The defaults of the states of the world's kinds, which the first value of a state is undone to (#9876).
    states: Arc<States>,
    /// Who changed what since of the things the batches kept name.
    since: Since,
    /// Where an undo or a redo put things beside their places, as long as an edit kept names the thing: one that was
    /// moved from there stands there again once that is taken back.
    beside: Beside,
    /// The `first` the next edit that writes nothing is told by (#8380): counted down from 2^53 - 1, the largest whole
    /// number a JavaScript reader holds exactly, so it is never an effect's sequence nor another kept edit's.
    nothing: u64,
    /// How many edits were made ([`Batch::made`]).
    made: u64,
    /// The creators an earlier run of the world took an edit of (#10099).
    earlier: BTreeSet<Id>,
}

/// The first `first` an edit that wrote nothing is told by (#8380): 2^53 - 1, exact in a JavaScript number.
pub const NOTHING_TOP: u64 = (1 << 53) - 1;

impl Default for History {
    fn default() -> History {
        History::with_limit(KEPT_MOST)
    }
}

impl History {
    /// The history of a world whose kinds' entries are `entries` (`{kind: entry}`).
    pub fn of(entries: &replica::rules::json::Value) -> History {
        History {
            states: Arc::new(States::of(entries)),
            ..History::default()
        }
    }

    /// A history that keeps at most `limit` bytes of inverse effects.
    pub fn with_limit(limit: usize) -> History {
        History {
            done: VecDeque::new(),
            undone: Vec::new(),
            kept: 0,
            limit,
            states: Arc::default(),
            since: Since::default(),
            beside: Beside::new(),
            nothing: NOTHING_TOP,
            made: 0,
            earlier: BTreeSet::new(),
        }
    }

    /// The history of a world that starts again: an earlier run took edits of `creators` (#10099).
    pub fn after(self, creators: BTreeSet<Id>) -> History {
        History {
            earlier: creators,
            ..self
        }
    }

    /// The refusal of an undo (or, with `redo`, a redo) that `actor` asks for when its side has none.
    fn none(&self, redo: bool, actor: Actor) -> Refused {
        let own = side(actor);
        let mut kept = self.done.iter().chain(&self.undone);
        let since = kept.any(|b| b.side == own);
        let earlier = by(actor).is_some_and(|id| self.earlier.contains(&id));
        let (name, detail) = match redo {
            // Undone since the start or not: what an undo would go on to is from before it.
            false if earlier => (BEFORE_START, BEFORE_START_SAYS),
            true if earlier && !since => (BEFORE_START, BEFORE_START_SAYS),
            false if !self.done.is_empty() => ("undo.nothing", OTHERS_SAYS),
            false => ("undo.nothing", "no batch to undo"),
            true if !self.undone.is_empty() => ("undo.nothing-to-redo", OTHERS_SAYS),
            true => ("undo.nothing-to-redo", "no undo to redo"),
        };
        Refused {
            op: None,
            name,
            detail: detail.to_owned(),
        }
    }

    /// Batches that can be undone, and undos that can be redone.
    pub fn depth(&self) -> (usize, usize) {
        (self.done.len(), self.undone.len())
    }

    /// Bytes of inverse effects kept.
    pub fn kept(&self) -> usize {
        self.kept
    }

    /// Commits a planned edit through G1 (`crate::edit::commit`, which judges the safety rule against `bodies`),
    /// keeping its before-values, with `step` its build step's name if any. A new edit clears redo. A test's: a placed
    /// thing gets no timed field (#6371); the world commits through `commit_guarded_classes` and [`History::record`].
    pub fn edit(
        &mut self,
        live: &mut Replica,
        minter: &mut replica::ids::Minter,
        planned: &Planned,
        bodies: &[Who],
        at: Micros,
        step: Option<Step>,
    ) -> Result<Committed, Refused> {
        let checked = &planned.checked;
        let before = Before::of(live.tree(), checked.reads.iter().map(|(_, id)| *id));
        let before = before.through(planned.stood.clone());
        let c = commit(live, minter, planned, bodies, at)?;
        let when = When {
            at,
            actor: checked.edit.actor,
        };
        self.record(&before, live, &c.part, step, when);
        Ok(c)
    }

    /// Keeps a batch committed elsewhere (the world's own commit path) as [`History::edit`] keeps its own: `before`
    /// read just before `part` was written on `live`, `step` its build step's name if any, `when` its commit.
    /// A new edit clears redo.
    pub fn record(
        &mut self,
        before: &Before,
        live: &Replica,
        part: &Part,
        step: Option<Step>,
        when: When,
    ) {
        self.record_told(before, live, part, step, when, &|_, _| false);
    }

    /// [`History::record`], with `closes` saying what is in a closed container, for what the creator is told of it.
    pub fn record_told(
        &mut self,
        before: &Before,
        live: &Replica,
        part: &Part,
        step: Option<Step>,
        when: When,
        closes: Closes<'_>,
    ) {
        let own = side(when.actor);
        let undone = std::mem::take(&mut self.undone).into_iter();
        let (cleared, others): (Vec<_>, Vec<_>) = undone.partition(|b| b.side == own);
        self.undone = others;
        for b in cleared {
            self.since.forget(b.told_of());
        }
        let mut told = Told::of(before, live.tree(), part, closes);
        // #8380: an edit that wrote nothing has no effect to say when it was made and by whom: its commit says.
        if part.effects.is_empty() {
            told.at = when.at;
            told.by = by(when.actor);
        }
        // With no effect to name it, it is named by a number of its own, so the pages of `told` step past it.
        let nothing = self.nothing;
        if part.effects.is_empty() {
            self.nothing -= 1;
        }
        let written: (&Part, &[Write]) = (part, &[]);
        let mut batch = self.batch(before, live, written, step, told, nothing, &self.beside);
        self.made += 1;
        (batch.side, batch.made) = (own, self.made);
        batch.goes_with(before);
        left::lies(live.tree(), &batch.inverse, &mut batch.left);
        batch.kept += batch.rows_size() + batch.stood.size();
        batch.unshown = unshown(batch.told_of(), before, live.tree(), closes);
        self.since.watch(batch.told_of());
        self.done.push_back(Arc::new(batch));
        self.trim(own);
    }

    /// The world wrote `part`: who changed the things that the batches kept name is told with what an undo leaves
    /// ([`Why::Changed`]). A lookup for each change, and none while no batch is kept.
    pub fn saw(&mut self, part: &Part) {
        self.since.saw(part);
    }

    /// The place among the edits done (or, with `redo`, among those undone) of the one that `actor` asks to turn: the
    /// newest of its own side, or the one of this `first` ([`History::told`]) wherever it is; the refusal when there is
    /// none.
    fn which(&self, redo: bool, of: Option<u64>, actor: Actor) -> Result<usize, Refused> {
        let all = match redo {
            true => self.undone.len(),
            false => self.done.len(),
        };
        let Some(first) = of else {
            let own = |i: &usize| self.one(redo, *i).is_some_and(|b| b.side == side(actor));
            let newest = (0..all).rev().find(own);
            return newest.ok_or_else(|| self.none(redo, actor));
        };
        if all == 0 {
            return Err(self.none(redo, actor));
        }
        // From the newest on, where the one that is named mostly is.
        let is = |i: &usize| self.one(redo, *i).is_some_and(|b| b.first == first);
        (0..all).rev().find(is).ok_or_else(|| Refused {
            op: None,
            name: NOT_KEPT,
            detail: match redo {
                true => "nothing was redone: that edit is not among those undone; ask which edits are kept".to_owned(),
                false => "nothing was undone: that edit was undone already, or is older than what the world keeps; \
                          what its undo said stays is changed by hand; ask which edits are kept"
                    .to_owned(),
            },
        })
    }

    /// The edits that stand and are newer than the `i`th done, or with `redo` those of another side that were made since
    /// the `i`th undone was.
    fn later(&self, redo: bool, i: usize) -> Vec<&Arc<Batch>> {
        let of = self.one(redo, i).expect("one it names");
        match redo {
            false => self.done.range(i + 1..).collect(),
            true => {
                let others = |b: &&Arc<Batch>| b.side != of.side && b.made > of.made;
                self.done.iter().filter(others).collect()
            }
        }
    }

    /// Whether one of those ([`History::later`]) is why `s` stays: it wrote that itself, or what is in the way is a thing
    /// of its own that nobody but an edit has put there.
    fn edited(&self, redo: bool, i: usize, s: &Stays) -> bool {
        let by = match s.why {
            Why::Edited => return true,
            Why::Holds(by) | Why::With(by) | Why::Taken(Some(by)) => by,
            _ => return false,
        };
        let names = |b: &&Arc<Batch>| b.told_of().any(|id| id == by);
        self.since.by(by, Fact::Place).is_none() && self.later(redo, i).iter().any(names)
    }

    /// The facts of the things of the `i`th edit done that newer ones which stand wrote: an undo leaves them, for they are
    /// those edits' by now, also where one wrote again what this one had. None for the newest. With `redo`, of the things
    /// of the `i`th one undone, and only those that another side wrote since it was made: that side's edits cleared no redo.
    fn newer(&self, redo: bool, i: usize) -> Newer {
        let mut newer = Newer::new();
        let of = self.one(redo, i).expect("one it names");
        let since = self.later(redo, i);
        if since.is_empty() {
            return newer;
        }
        // Only the things that another edit kept names too are looked for: few, or none, mostly.
        let mut own: BTreeMap<Id, usize> = BTreeMap::new();
        for id in of.told_of() {
            *own.entry(id).or_default() += 1;
        }
        // Both ends of a link are its edit's, whichever of them has it.
        for b in &since {
            let ends = b.joined.iter().filter(|id| own.contains_key(id));
            newer.extend(ends.map(|id| (*id, Fact::Join)));
        }
        own.retain(|id, times| self.since.edits(*id) > *times);
        if !own.is_empty() {
            for b in &since {
                let never = b.never.iter().map(|s| (s.thing, s.fact));
                let wrote = b.inverse.iter().map(left::fact_of).chain(never);
                newer.extend(wrote.filter(|(id, _)| own.contains_key(id)));
            }
        }
        newer
    }

    fn one(&self, redo: bool, i: usize) -> Option<&Arc<Batch>> {
        match redo {
            true => self.undone.get(i),
            false => self.done.get(i),
        }
    }

    /// The effects an undo (or, with `redo`, a redo) would write on `live` now, after G1's gate and as its facts
    /// stand, numbered from `live`'s version; nothing is written. The world plans its guard and maps on these off the
    /// clock, then commits with [`History::undo`] or [`History::redo`], whose rule finds the same effects.
    pub fn preview(
        &self,
        redo: bool,
        of: Option<u64>,
        live: &Replica,
        world: &World,
        actor: Actor,
        at: Micros,
    ) -> Result<Preview, Refused> {
        let i = self.which(redo, of, actor)?;
        let b = self.one(redo, i).expect("one it names");
        let newer = self.newer(redo, i);
        let admitted = self.admit((b, &newer), live, world, actor, at, &Held::default())?;
        Ok(Preview {
            effects: b.effects(&admitted.writes, live, at, actor, named(redo)),
            exact: admitted.exact,
            stood: b.stood.clone(),
            again: Again {
                batch: Arc::clone(b),
                states: Arc::clone(&self.states),
                since: self.since.only(b.ids()),
                beside: self.beside.clone(),
                newer,
                actor,
                at,
                redo,
                of,
            },
        })
    }

    /// The step names of the batches that can be undone, oldest first (a build's steps, as `history` lists them).
    pub fn steps(&self) -> Vec<(u64, Option<Step>)> {
        self.done
            .iter()
            .map(|b| (b.first, b.step.clone()))
            .collect()
    }

    /// What the creator is told of the edits kept, newest first, at most `most` of them, and how many older ones are
    /// kept: every undone edit a redo would bring back, of each side its next one first, then those an undo would take
    /// back. With
    /// `before`, those before the edit of that `first` (which may be 0, the world's first effect: #8936).
    pub fn told(&self, before: Option<u64>, most: usize) -> (Vec<kept::Edit>, u64) {
        let all = self.undone.iter().rev().chain(self.done.iter().rev());
        let skip = match before {
            None => 0,
            // After one no longer kept nothing is told: asked from the newest again, the list is whole.
            Some(f) => all
                .clone()
                .position(|b| b.first == f)
                .map_or(usize::MAX, |i| i + 1),
        };
        let left = (self.undone.len() + self.done.len()).saturating_sub(skip);
        let edits: Vec<_> = all.skip(skip).take(most).map(|b| b.tell()).collect();
        let older = (left - edits.len()) as u64;
        (edits, older)
    }

    /// Undoes the newest batch not undone (the module's notes), or refuses and changes nothing.
    pub fn undo(
        &mut self,
        live: &mut Replica,
        world: &World,
        actor: Actor,
        at: Micros,
        rule: Rule<'_>,
    ) -> Result<Reversed, Refused> {
        self.turn(
            (false, None),
            live,
            world,
            actor,
            at,
            &Found::default(),
            rule,
        )
    }

    /// Redoes the newest undo, giving back the same ids, or refuses and changes nothing.
    pub fn redo(
        &mut self,
        live: &mut Replica,
        world: &World,
        actor: Actor,
        at: Micros,
        rule: Rule<'_>,
    ) -> Result<Reversed, Refused> {
        self.turn(
            (true, None),
            live,
            world,
            actor,
            at,
            &Found::default(),
            rule,
        )
    }

    /// [`History::undo`], or with `redo` [`History::redo`], with what its check `found`; `of` the newest, or of the one
    /// that has this `first`.
    #[allow(clippy::too_many_arguments)]
    pub fn turn(
        &mut self,
        (redo, of): (bool, Option<u64>),
        live: &mut Replica,
        world: &World,
        actor: Actor,
        at: Micros,
        found: &Found,
        rule: Rule<'_>,
    ) -> Result<Reversed, Refused> {
        let i = self.which(redo, of, actor)?;
        self.turn_at((redo, i, of.is_some()), live, world, actor, at, found, rule)
    }

    /// [`History::turn`] of the `i`th edit done, or with `redo` undone, `named_one` when it was asked for by its `first`.
    #[allow(clippy::too_many_arguments)]
    fn turn_at(
        &mut self,
        (redo, i, named_one): (bool, usize, bool),
        live: &mut Replica,
        world: &World,
        actor: Actor,
        at: Micros,
        found: &Found,
        rule: Rule<'_>,
    ) -> Result<Reversed, Refused> {
        let b = self.one(redo, i).expect("one it names");
        let newer = self.newer(redo, i);
        let of = (&**b, &newer);
        let (mut r, next) = self.reverse(of, live, world, actor, at, found, rule, named(redo))?;
        // One that is named and of which all stays is not turned: it can be named again, once what holds it is gone. Nor
        // is the next one while a newer edit of another side holds it; what a Soul changed would hold it for good, and
        // shut the older ones.
        let held = |s: &Stays| !matches!(s.why, Why::Gone | Why::Never);
        if r.part.effects.is_empty() {
            r.stands = !named_one && r.stays.iter().any(|s| self.edited(redo, i, s));
            if r.stands || (named_one && r.stays.iter().any(held)) {
                return Ok(r);
            }
        }
        self.since.watch(next.told_of());
        let was = match redo {
            true => Some(self.undone.remove(i)),
            false => self.done.remove(i),
        };
        if let Some(b) = was {
            self.since.forget(b.told_of());
        }
        let of = next.side;
        let next = Arc::new(next);
        match redo {
            true => self.done.push_back(next),
            false => self.undone.push(next),
        }
        self.trim(of);
        self.beside.extend(stands_for(&r.beside));
        let since = &self.since;
        self.beside.retain(|(id, _), _| since.names(*id));
        Ok(r)
    }

    /// Undoes the asker's own side's batches after the newest one named `step` of `build`, newest first, stopping at the
    /// first refusal.
    pub fn rewind(
        &mut self,
        live: &mut Replica,
        world: &World,
        actor: Actor,
        step: &Step,
        at: Micros,
        rule: Rule<'_>,
    ) -> Result<Rewound, Refused> {
        let own = side(actor);
        let is = |b: &Arc<Batch>| b.side == own && b.step.as_ref() == Some(step);
        let Some(i) = self.done.iter().rposition(is) else {
            return Err(Refused {
                op: None,
                name: "undo.step-unknown",
                detail: format!("no batch is step {} of build {}", step.name, step.build),
            });
        };
        let mut parts = Vec::new();
        let own = self.done.range(i + 1..).filter(|b| b.side == own);
        let own: Vec<u64> = own.map(|b| b.first).collect();
        for first in own.into_iter().rev() {
            let Some(i) = self.done.iter().rposition(|b| b.first == first) else {
                continue;
            };
            let turn = (false, i, false);
            match self.turn_at(turn, live, world, actor, at, &Found::default(), rule) {
                Ok(r) => parts.push(r),
                Err(e) => {
                    return Ok(Rewound {
                        parts,
                        stopped: Some(e),
                    });
                }
            }
        }
        Ok(Rewound {
            parts,
            stopped: None,
        })
    }

    /// Writes what is taken back of `b` ([`History::admit`]) after G1's gate and `rule`, giving the part and the batch it
    /// left (whose inverse reverses it in turn), its effects named `event`. Changes nothing on a refusal.
    #[allow(clippy::too_many_arguments)]
    fn reverse(
        &self,
        (b, newer): (&Batch, &Newer),
        live: &mut Replica,
        world: &World,
        actor: Actor,
        at: Micros,
        found: &Found,
        rule: Rule<'_>,
        event: &str,
    ) -> Result<(Reversed, Batch), Refused> {
        let Admitted {
            mut writes,
            mut stays,
            weather_stays,
            again,
            turned,
            ..
        } = self.admit((b, newer), live, world, actor, at, &found.held)?;
        let tree = live.tree();
        let mut beside = Asides::new();
        for w in &mut writes {
            let (Change::Create { node, pose, .. } | Change::Reparent { node, pose, .. }) =
                &mut w.change
            else {
                continue;
            };
            if let Some(a) = found.asides.get(node) {
                pose.position = a.at;
                beside.insert(*node, *a);
            }
        }
        let here = |s: &&Stays| s.fact == Fact::There || tree.handle(s.thing).is_some();
        stays.extend(b.never.iter().filter(here).cloned());
        let stopped = writes.iter().filter_map(|w| match w.change {
            Change::Create { node, .. } if b.stopped.contains(&node) => Some(node),
            _ => None,
        });
        let stopped = stopped.collect();
        let mut list = b.effects(&writes, live, at, actor, event);
        let mut read = reads(tree, &writes);
        for e in &found.follows {
            let mut e = e.clone();
            (e.envelope.at, e.envelope.actor) = (at, actor);
            e.envelope.sequence = live.version() + list.len() as u64;
            if let Body::Changes(changes) = &e.body {
                read.extend(changes.iter().filter_map(|c| match &c.change {
                    Change::Set { node, .. } => Some(*node),
                    _ => None,
                }));
            }
            list.push(e);
        }
        rule(live, &list)?;
        let before = Before::of(tree, read);
        let before = before.through(found.stood.clone());
        let part = write(live, &list).map_err(|r| Refused {
            op: None,
            name: "undo.conflict",
            detail: format!(
                "it can't go back as it was: {} ({}); next: ask again; if it is refused as before, {BY_HAND}",
                r.detail, r.name
            ),
        })?;
        let told = b.told.turned(event == EV_REDONE, at, actor);
        let mut stand = self.beside.clone();
        stand.extend(stands_for(&beside));
        let own: (&Part, &[Write]) = (&part, &again);
        let mut next = self.batch(&before, live, own, b.step.clone(), told, b.first, &stand);
        (next.side, next.made) = (b.side, b.made);
        // One that stands beside its place, and that `b` found there, goes back to where it found it.
        let found_there = |id: Id, at: Vec3, place: Vec3| {
            let stands = || left::along(&self.beside, id, at);
            !b.put_beside.contains(&id) && at != place && stands().contains(&place)
        };
        left::where_it_was_put(&mut next.inverse, &b.inverse, &b.left, found_there);
        left::lies(live.tree(), &next.inverse, &mut next.left);
        // What the first undo could not take back the next one cannot either, and says so too.
        for s in &b.turned_never {
            let said = |n: &Stays| (n.thing, n.fact) == (s.thing, s.fact);
            if !next.never.iter().any(said) {
                next.never.push(s.clone());
            }
        }
        next.turned_never.clone_from(&b.never);
        next.stopped.extend(&b.stopped);
        next.goes_with(&before);
        next.asks_again(&b.turned, &b.rows);
        next.stood.extend(&b.stood);
        next.put_beside.extend(beside.keys());
        next.kept += next.rows_size() + next.stood.size() + b.turned.size() + turned.size();
        next.kept += next.put_beside.len() * size_of::<Id>();
        next.turned = turned;
        // What is in a closed container was asked when the edit was made.
        next.unshown = unshown(next.told_of(), &before, live.tree(), &|_, _| false);
        next.unshown.extend(&b.unshown);
        Ok((
            Reversed {
                part,
                reverses: b.first,
                weather_stays,
                stays,
                beside,
                stopped,
                unshown: b.unshown.clone(),
                made: Made {
                    by: b.told.by,
                    at: b.told.at,
                },
                stands: false,
            },
            next,
        ))
    }

    /// G1's gate for writing `b`'s inverse on `live` at `at`, and what of it is written now ([`admit`]), or why nothing is.
    fn admit(
        &self,
        (b, newer): (&Batch, &Newer),
        live: &Replica,
        world: &World,
        actor: Actor,
        at: Micros,
        held: &Held,
    ) -> Result<Admitted, Refused> {
        if actor != Actor::Creator(world.creator) {
            return Err(Refused {
                op: None,
                name: "edit.not-the-creator",
                detail: "only the world's creator edits it".to_owned(),
            });
        }
        let seen = Seen {
            states: &self.states,
            since: &self.since,
            beside: &self.beside,
            newer,
        };
        admit(b, seen, live, at, held)
    }

    /// The history's record of a committed part, whose inverse writes `again` too, on a tree on which `beside` are the
    /// things put beside their places.
    #[allow(clippy::too_many_arguments)]
    fn batch(
        &self,
        before: &Before,
        live: &Replica,
        (part, again): (&Part, &[Write]),
        step: Option<Step>,
        told: Told,
        nothing: u64,
        beside: &Beside,
    ) -> Batch {
        let tree = live.tree();
        let unset = Unset::on(tree, &self.states);
        let Inverse {
            mut writes,
            never,
            stopped,
        } = inverse(before, &unset, part);
        writes.extend_from_slice(again);
        let left = left::left(&unset, &writes, part, beside);
        let root = tree.node(tree.root()).map(|n| n.id());
        let was = root.and_then(|r| before.nodes.get(&r)).map(|w| &*w.fields);
        let sky = (0..SKY.len())
            .filter(|which| {
                // A creator's weather may be set by its end alone.
                let ends = |k| *which == WEATHER && k == sky::F_WEATHER_UNTIL;
                let of = |k| SKY[*which].contains(&k) || ends(k);
                writes.iter().any(|w| sets_on_root(tree, w, &of).is_some())
            })
            .map(|which| Sky {
                which,
                before: sky_in(was, which),
                after: sky_on(tree, which),
            })
            .collect();
        let kept = size(&writes);
        let pending = writes.iter().filter_map(|w| {
            let id = has_timers(&w.change)?;
            Some((id, before.nodes.get(&id)?.timers.clone()))
        });
        let timers: BTreeMap<_, _> = pending.filter(|(_, t)| !t.is_empty()).collect();
        let ends = writes.iter().filter_map(|w| match &w.change {
            Change::Link { ends, .. } => Some(*ends),
            Change::Unlink { link } => tree.link(*link).map(|(_, ends, ..)| ends),
            _ => None,
        });
        let joined: BTreeSet<Id> = ends.flatten().collect();
        // An id in each batch that names it, and what the history sees of it; and each timer.
        let ids: usize = left.iter().map(|l| l.within().count()).sum();
        let ids = ids + never.len() + stopped.len() + joined.len();
        let set: usize = timers.values().map(Vec::len).sum();
        let kept = kept + ids * 32 + set * 64;
        let mut b = Batch {
            // Its maker's: set where it is kept.
            side: None,
            made: 0,
            joined,
            // `nothing` when it wrote nothing: its own number, or that of the batch it undoes or redoes.
            first: part
                .effects
                .first()
                .map_or(nothing, |e| e.envelope.sequence),
            left,
            sky,
            inverse: writes,
            never,
            turned_never: Vec::new(),
            stopped,
            timers,
            rows: BTreeMap::new(),
            turned: Turned::default(),
            sky_stays: Vec::new(),
            weather_stays: false,
            unshown: BTreeSet::new(),
            stood: before.stood.clone(),
            put_beside: BTreeSet::new(),
            step,
            kept: kept + told.size,
            told,
        };
        // #8380: one that wrote nothing keeps no inverse and no thing, yet is told: it costs what telling it costs, so
        // the limit trims it as it trims every other.
        if part.effects.is_empty() {
            b.kept = b
                .kept
                .max(encode(&b.tell().to_value()).map_or(1, |v| v.len()));
        }
        b
    }

    /// Drops batches while more than the limit is kept, `own` the side whose edit was made or turned: those another side
    /// has undone first, which it may never do again and which nothing else would clear, then the oldest done.
    fn trim(&mut self, own: Side) {
        self.kept = self.done.iter().chain(&self.undone).map(|b| b.kept).sum();
        while self.kept > self.limit {
            // The first undone is the furthest from its side's next redo.
            let others = self.undone.iter().position(|b| b.side != own);
            let b = match others {
                Some(i) => Some(self.undone.remove(i)),
                None => self.done.pop_front(),
            };
            let Some(b) = b else { break };
            self.kept -= b.kept;
            self.since.forget(b.told_of());
        }
    }
}
