//! Amounts, take and put, make and remove (Engine v2 F4, #2769): what each of a form's effects writes, worked out at
//! the effect's instant against the tree as of the tick's start and the entries the forms wrote since ([`View`]), so
//! two effects in one tick never read the same stale amount or the same free slot. No code here names a kind.
//!
//! - **Amounts** are whole numbers in the field's unit, with the least and the capacity its kind gives (K3 section 3,
//!   [`replica::kinds::Field`]). A transfer names its field, and each end finds that field by name on the entry it
//!   borrows ([`F_ENTRY`], #4090), else on its own kind
//!   (`field-unknown` when it has none, or it is not an `int`); the two ends' units must be one (`units-differ`). It
//!   works out one number, as the reference's `measure` does: the least of what was asked and what the source has
//!   above its least (`"room"` asks the room the target has left). More than that room is refused `no-room`, never
//!   moved in part; nothing to move (an ask of 0, or a source at its least) is never refused: it writes both fields
//!   as they are, as the reference does. It writes the source's set (minus it) and the
//!   target's (plus it), each with its signed `by`, as two entries of one part: the tree's balance check sums them to
//!   zero. The two ends' kinds may number the field differently: the tree's balance sums by the field's name (T6
//!   rule 3.4, E5b). Between two fields of one thing (`into_field`, #4103: a stock into a well) the same one number
//!   is worked out from the two fields, and written as the two plain sets of one part: the tree balances `by`s by the
//!   field's name, and these are two names, so what keeps the total here is this one number.
//! - **Into a timed field, or a finer unit** (#7264: a can poured on a planter whose water dries). The target may be a
//!   timed field ([`crate::timed::Declared`]), settled to the effect's instant: its room is its capacity less that
//!   value, and it is written as F5's three numbers, the value plus what landed, its rate kept, set now. The two units
//!   are one, or the target's is a finer unit of the same quantity ([`replica::rules::FINER`]: grams into milligrams), and the target
//!   gains the amount times their scale; the room is counted in the source's unit, rounded down. Either way the two
//!   sets are plain, as between two fields of one thing: the balance sums `by`s of one field in one unit.
//! - **Take and put** are B4's transfer ([`crate::slots::transfer`], called, not edited): T1's leave and arrive under
//!   one transfer id, into a free hand of the body or a slot of the node. A put moves a thing the body holds, or one
//!   standing loose on what the body stands on (wheeled or pushed in, C12) within the form's reach of where the body
//!   stands at the put (#7235: the world's [`crate::host::Geometry::reach_gap`]; `out-of-reach` beyond it, #8799).
//! - **Make** creates a thing of a kind into a free hand of the body or a slot of the node, written by its parent's
//!   entry; a place that is not free is refused (`hands-full`, `slot-occupied`). It writes nothing about how long the
//!   thing lasts: that is its kind's data (F10). The fields its `create` sets (#4104) are read against the made kind's
//!   own, by name: a field it lacks is `field-unknown`, a number outside its bounds `out-of-range`, a name its enum
//!   does not list `not-allowed`, a value of another type `value-type`; refused, nothing is made.
//! - **Remove** takes only the node itself, a thing it contains or one the body holds (`not-held` otherwise), written
//!   by its own entry; its subtree goes with it (T2).
//!
//! - **Timers, timed values, a body staying, and what a body uses** (C24, #3495). A timer is the node's timer record,
//!   clearing that form's timer pending there; a kept timer (#6372) leaves a pending one as it is, its entry carrying
//!   no change. A timed set settles the value to the effect's instant and writes F5's three numbers. The actor `here`
//!   moves nothing (`body-seated` while it is in a slot of the node). BUILDSAFE: a take or put of a thing another run
//!   reserves, or of one holding it, and an unlink of every end of a node another run holds, are refused
//!   `thing-reserved`, never done from under the body using it.
//!
//! - **Make here** (#6520) writes the place the world planned off the clock for each piece ([`Cx::made_here`]).
//!
//! Not here: a source whose amount changes with time (a timed field is only ever a transfer's target), a thing set down
//! where there is no slot (E4).

use std::borrow::Cow;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use replica::effects::{
    Body, Change, ChangeRec, Effect, Header, Refusal, Rest, TimerRec, TransferRec,
};
use replica::encode::{Name, Value};
use replica::host::Made;
use replica::ids::{Id, Minter};
use replica::kinds::solid::Solid;
use replica::kinds::{Field, Kinds, Type};
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::rules::json::Value as Json;
use replica::rules::unit_scale;
use replica::time::Micros;
use replica::timed::Timed;
use replica::tree::Tree;
use replica::world_model::{Audience, plain, show};
use skills::form_runner::{Amount, Effect as Bound, Init, Of, Outcome, Place, Step, Weight};

use crate::compare::{Boxes, Pairs};
use crate::slots::{Entry, gone, in_slot, transfer, transfer_at};

type R<T> = Result<T, Refusal>;

/// What an `out-of-range` refusal says of a field's amount: the field, its node, what it was to move by (none when
/// it was only read) and which end it would pass, its least or its most. Never the amount it holds: one who may be
/// told the field reads it there.
pub(super) fn past(field: u64, node: Id, by: Option<i64>, most: bool) -> String {
    let end = if most { "most" } else { "least" };
    match by {
        Some(by) => format!("field {field} of {}: by {by}, past its {end}", show(node)),
        None => format!("field {field} of {}: past its {end}", show(node)),
    }
}

/// The refusal of an act whose transfers would all move nothing, its sources having none ([`Cx::nothing_to_move`]).
pub const NOTHING_TO_MOVE: &str = "nothing-to-move";

/// What an act is answered with that was to fill what is full already ([`Cx::already`]): it is done, and nothing of it was
/// needed. Never a refusal: what its asker wanted is so.
pub const NOTHING_NEEDED: &str = "nothing-needed";

/// The words of [`NOTHING_NEEDED`], for its act's end. They go to everybody, and name no thing and no amount.
pub const FULL_ALREADY: &str =
    "nothing was needed: what it was to fill is full already, so nothing was moved";

/// Whether `node` has any of its amount `field` to give: more than its least.
pub(super) fn gives(view: &View<'_>, limits: &Limits, node: Id, field: &Name) -> bool {
    fields_of(view, limits, node).is_some_and(|fs| {
        (fs.iter().find(|(_, l)| l.name == *field && l.int))
            .is_some_and(|(n, l)| view.amount(node, *n).unwrap_or(l.default) > l.min.unwrap_or(0))
    })
}

/// What [`NOTHING_TO_MOVE`] says: which thing has none of what.
pub fn none_to_give(from: Id, field: &Name) -> String {
    let field = field.as_str();
    let field = field.split_once(':').map_or(field, |(_, f)| f);
    format!(
        "{} has no {field} to give, so nothing would change",
        show(from)
    )
}

/// What a `no-room` refusal says to do.
const MAKE_ROOM: &str = "make room in it, or give it to one that has room";

/// What a `no-room` refusal says: the thing and the amount the act itself names (`"room"` names none). Never the room
/// the thing has left, which with its most is the amount it holds, nor the amount as cut down to what its source has:
/// one who may be told either field reads it there.
pub(super) fn no_room(node: Id, amount: &Amount) -> String {
    match amount {
        Amount::Units(n) => format!("{} has no room for the {n} asked", show(node)),
        Amount::Room => format!("{} has no room for it", show(node)),
    }
}

fn refuse<T>(name: &'static str, detail: impl Into<String>) -> R<T> {
    Err(Refusal {
        name,
        detail: detail.into(),
    })
}

/// An amount field as its kind gives it: its name, its default, its least and its capacity, in its unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limit {
    pub name: Name,
    pub default: i64,
    pub min: Option<i64>,
    pub max: Option<i64>,
    /// Its unit (`g`, `count`, ...): a transfer's two ends must share it.
    pub unit: Option<Name>,
    /// Whether it is an `int` (a flag or a duration also has a whole-number default; a transfer moves neither).
    pub int: bool,
}

/// Where a transfer lands: the field's number, its unit, its value now and its capacity, and, for a timed field, the
/// rate it keeps.
struct Lands {
    n: u64,
    unit: Option<String>,
    has: i64,
    max: Option<i64>,
    per_s: Option<i64>,
}

/// The amount fields of every kind loaded, by the kind's full name and the field's number.
pub type Limits = BTreeMap<String, BTreeMap<u64, Limit>>;

fn int(v: &Value) -> Option<i64> {
    match v {
        Value::Uint(u) => i64::try_from(*u).ok(),
        Value::Nint(n) => i64::try_from(*n).ok().map(|n| -1 - n),
        _ => None,
    }
}

fn value(n: i64) -> Value {
    match u64::try_from(n) {
        Ok(u) => Value::Uint(u),
        Err(_) => Value::Nint(n.unsigned_abs() - 1),
    }
}

/// The amount fields of `kinds`: each `int` field, with its default, least and capacity.
pub fn limits(kinds: &Kinds) -> Limits {
    kinds
        .admits()
        .keys()
        .filter_map(|k| kinds.get(k))
        .map(|def| (def.name.as_str().to_owned(), limits_in(&def.state)))
        .collect()
}

/// The amount fields among a kind's state fields ([`limits`]).
fn limits_in(state: &BTreeMap<u64, Field>) -> BTreeMap<u64, Limit> {
    state
        .iter()
        .filter_map(|(n, f)| {
            let limit = Limit {
                name: f.name.clone(),
                default: int(&f.default)?,
                min: f.min,
                max: f.max,
                unit: f.unit.clone(),
                int: matches!(f.ty, Type::Int),
            };
            Some((*n, limit))
        })
        .collect()
}

/// The state fields of every kind loaded, by the kind's full name and the field's number (#4104).
pub type Defs = BTreeMap<String, BTreeMap<u64, Field>>;

/// The state fields of `kinds`, which a made thing's fields are read against.
pub fn defs(kinds: &Kinds) -> Defs {
    kinds
        .admits()
        .keys()
        .filter_map(|k| kinds.get(k))
        .map(|def| (def.name.as_str().to_owned(), def.state.clone()))
        .collect()
}

/// The field in which a thing names the Soul Actions entry its world's map gives it, when it borrows another kind's
/// (the import's field 27, `import_eden::F_ENTRY`: a Mars sink borrows `eden:sink`).
pub const F_ENTRY: u64 = 27;

/// The field of a thing's scale in parts per million, when it is not 1 (the import's field 23, `import_eden::F_SCALE`).
const F_SCALE: u64 = 23;

/// `kind`'s entry in `by_kind`: by its full name, or, for a kind written without its hash, the one revision loaded of
/// that `namespace:name`.
pub(super) fn of_kind<'m, T>(by_kind: &'m BTreeMap<String, T>, kind: &str) -> Option<&'m T> {
    by_kind.get(kind).or_else(|| {
        let mut same = by_kind.iter().filter(|(n, _)| plain(n) == plain(kind));
        match (same.next(), same.next()) {
            (Some((_, x)), None) => Some(x),
            _ => None,
        }
    })
}

/// The thing in slot `slot` of `parent`, once the entries `out` this tick wrote so far are counted (#9210): made, taken or
/// put there, and not since moved or removed. What a need of the hands is decided on, as the effects themselves are.
pub fn in_slot_now(tree: &Tree, out: &[Effect], parent: Id, slot: u64) -> Option<Id> {
    View { tree, out }.occupant(parent, slot)
}

/// Whether `node` is in the world no more, or never was, as the tree and the entries `out` written since leave it (#9211).
pub fn gone_now(tree: &Tree, out: &[Effect], node: Id) -> bool {
    let view = View { tree, out };
    view.kind(node).is_none() || view.removed(node)
}

/// The kind of `node`, one made by the entries `out` included.
pub fn kind_now(tree: &Tree, out: &[Effect], node: Id) -> Option<Name> {
    View { tree, out }.kind(node)
}

/// What holds `node`, as the tree and the entries `out` written since leave it.
pub fn parent_now(tree: &Tree, out: &[Effect], node: Id) -> Option<Id> {
    View { tree, out }.at(node).map(|f| f.node)
}

/// Field `field` of `node`, as the tree and the entries `out` written since leave it (#9214).
pub fn field_now(tree: &Tree, out: &[Effect], node: Id, field: u64) -> Option<Value> {
    View { tree, out }.field(node, field)
}

/// The far ends of the links of type `ty` at `node`, as the tree and the entries `out` written since leave them (#9214).
pub fn ends_now(tree: &Tree, out: &[Effect], node: Id, ty: &str) -> Vec<Id> {
    View { tree, out }.ends(node, ty)
}

/// Of [`ends_now`]'s, those of the links `node` made itself, which it owns (#9211).
pub fn made_now(tree: &Tree, out: &[Effect], node: Id, ty: &Name) -> Vec<Id> {
    super::links::made(&View { tree, out }, node, ty)
}

/// The tree as of the tick's start, and the entries written since, latest last.
#[derive(Clone, Copy)]
pub(crate) struct View<'a> {
    pub tree: &'a Tree,
    pub out: &'a [Effect],
}

impl View<'_> {
    fn changes(&self) -> impl Iterator<Item = &Change> {
        self.out.iter().rev().flat_map(|e| match &e.body {
            Body::Changes(c) => c.iter().rev().map(|c| &c.change).collect::<Vec<_>>(),
            _ => Vec::new(),
        })
    }

    /// Where `node` is: its parent and slot, or `None` once removed (or never there).
    pub fn at(&self, node: Id) -> Option<Frame> {
        for e in self.out.iter().rev() {
            match &e.body {
                Body::Transfer(TransferRec::Leave { node: n, pose, .. }) if *n == node => {
                    return Some(pose.frame);
                }
                Body::Changes(cs) => {
                    for c in cs.iter().rev() {
                        match &c.change {
                            Change::Remove { node: n } if *n == node => return None,
                            Change::Create { node: n, pose, .. }
                            | Change::Reparent { node: n, pose, .. }
                                if *n == node =>
                            {
                                return Some(pose.frame);
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        let n = self.tree.node(self.tree.handle(node)?)?;
        Some(Frame {
            node: n.parent()?,
            slot: n.slot(),
        })
    }

    /// Whether `node` is `thing` or under it.
    pub fn within(&self, node: Id, thing: Id) -> bool {
        let mut at = Some(node);
        for _ in 0..64 {
            match at {
                Some(n) if n == thing => return true,
                Some(n) => at = self.at(n).map(|f| f.node),
                None => return false,
            }
        }
        false
    }

    /// Whether the entries written since remove `node`, or a node it is under.
    pub fn removed(&self, node: Id) -> bool {
        let mut n = node;
        for _ in 0..64 {
            if self
                .changes()
                .any(|c| matches!(c, Change::Remove { node: r } if *r == n))
            {
                return true;
            }
            match self.at(n) {
                Some(f) => n = f.node,
                None => return false,
            }
        }
        false
    }

    /// The own offsets of what slot `slot` of `parent` holds, or is given this tick (#7748: the places taken).
    fn taken_in(&self, parent: Id, slot: u64) -> Vec<Vec3> {
        let here = Frame {
            node: parent,
            slot: Some(slot),
        };
        let mut out = Vec::new();
        if let Some(h) = self.tree.handle(parent) {
            for c in self.tree.children(h).unwrap_or(&[]) {
                if let Some(n) = self.tree.node(*c)
                    && self.at(n.id()) == Some(here)
                    && let Some(p) = n.place()
                {
                    out.push(p.position);
                }
            }
        }
        for e in self.out {
            match &e.body {
                Body::Transfer(TransferRec::Leave { pose, .. }) if pose.frame == here => {
                    out.push(pose.position);
                }
                Body::Changes(cs) => out.extend(cs.iter().filter_map(|c| match &c.change {
                    Change::Create { pose, .. } if pose.frame == here => Some(pose.position),
                    _ => None,
                })),
                _ => {}
            }
        }
        out
    }

    /// The thing in slot `slot` of `parent`, if any.
    fn occupant(&self, parent: Id, slot: u64) -> Option<Id> {
        let here = Frame {
            node: parent,
            slot: Some(slot),
        };
        let mut seen = in_slot(self.tree, parent, slot)
            .into_iter()
            .collect::<Vec<_>>();
        for e in self.out {
            match &e.body {
                Body::Transfer(TransferRec::Leave { node, pose, .. }) if pose.frame == here => {
                    seen.push(*node);
                }
                Body::Changes(cs) => seen.extend(cs.iter().filter_map(|c| match &c.change {
                    Change::Create { node, pose, .. } if pose.frame == here => Some(*node),
                    _ => None,
                })),
                _ => {}
            }
        }
        seen.into_iter().find(|t| self.at(*t) == Some(here))
    }

    /// Every thing slot `slot` of `parent` holds, or is given this tick (#7898: what a slot of several counts).
    pub(super) fn holders(&self, parent: Id, slot: u64) -> Vec<Id> {
        let here = Frame {
            node: parent,
            slot: Some(slot),
        };
        let mut seen: Vec<Id> = self
            .tree
            .handle(parent)
            .and_then(|h| self.tree.children(h))
            .unwrap_or(&[])
            .iter()
            .filter_map(|c| self.tree.node(*c))
            .filter(|n| n.slot() == Some(slot))
            .map(|n| n.id())
            .collect();
        for e in self.out {
            match &e.body {
                Body::Transfer(TransferRec::Leave { node, pose, .. }) if pose.frame == here => {
                    seen.push(*node);
                }
                Body::Changes(cs) => seen.extend(cs.iter().filter_map(|c| match &c.change {
                    Change::Create { node, pose, .. } if pose.frame == here => Some(*node),
                    _ => None,
                })),
                _ => {}
            }
        }
        let mut out: Vec<Id> = Vec::new();
        for t in seen {
            if !out.contains(&t) && self.at(t) == Some(here) {
                out.push(t);
            }
        }
        out
    }

    /// Every thing `body` holds now (its children, and what this tick's entries put in its hands), by id: what a
    /// `remove` of `{"held": <kind>}` reads (#8219).
    pub(super) fn held_by(&self, body: Id) -> Vec<Id> {
        let mut seen: Vec<Id> = self
            .tree
            .handle(body)
            .and_then(|h| self.tree.children(h))
            .unwrap_or(&[])
            .iter()
            .filter_map(|c| self.tree.node(*c))
            .map(|n| n.id())
            .collect();
        for e in self.out {
            match &e.body {
                Body::Transfer(TransferRec::Leave { node, pose, .. })
                    if pose.frame.node == body =>
                {
                    seen.push(*node);
                }
                Body::Changes(cs) => seen.extend(cs.iter().filter_map(|c| match &c.change {
                    Change::Create { node, pose, .. } | Change::Reparent { node, pose, .. }
                        if pose.frame.node == body =>
                    {
                        Some(*node)
                    }
                    _ => None,
                })),
                _ => {}
            }
        }
        seen.sort();
        seen.dedup();
        seen.retain(|t| self.at(*t).is_some_and(|f| f.node == body) && !self.removed(*t));
        seen
    }

    /// A node's kind (a thing made this tick has the kind its create names).
    pub(super) fn kind(&self, node: Id) -> Option<Name> {
        let made = self.changes().find_map(|c| match c {
            Change::Create { node: n, kind, .. } if *n == node => Some(kind.clone()),
            _ => None,
        });
        made.or_else(|| {
            self.tree
                .handle(node)
                .and_then(|h| self.tree.node(h))
                .map(|n| n.kind().clone())
        })
    }

    pub(super) fn audience(&self, node: Id) -> Audience {
        self.tree
            .handle(node)
            .and_then(|h| self.tree.node(h))
            .map_or(Audience::Everyone, |n| n.audience())
    }

    /// Field `field` of `node` as written: the last value written this tick, else the tree's (C24).
    pub fn field(&self, node: Id, field: u64) -> Option<Value> {
        self.read(node, field).cloned()
    }

    /// [`View::field`] as it stands, not copied.
    fn read(&self, node: Id, field: u64) -> Option<&Value> {
        let written = self.changes().find_map(|c| match c {
            Change::Set {
                node: n,
                field: f,
                to,
                ..
            } if *n == node && *f == field => Some(to),
            _ => None,
        });
        written.or_else(|| {
            let n = self.tree.node(self.tree.handle(node)?)?;
            n.fields().get(&field)
        })
    }

    /// The timers pending on `node` named `name`: the tree's, then those set and cleared this tick (C24).
    pub fn timers(&self, node: Id, name: &Name) -> Vec<Id> {
        let mut all: Vec<Id> = self
            .tree
            .timers()
            .iter()
            .filter(|(_, t)| t.node == node && &t.name == name)
            .map(|(id, _)| *id)
            .collect();
        for e in self.out {
            let Body::Timers(ts) = &e.body else { continue };
            for t in ts {
                match t {
                    TimerRec::Set { timer, name: n, .. }
                        if e.envelope.node == node && n == name =>
                    {
                        all.push(*timer);
                    }
                    TimerRec::Clear { timer } => all.retain(|t| t != timer),
                    _ => {}
                }
            }
        }
        all
    }

    /// Field `field` of `node`: the last value written, else the tree's, else `None` (the kind's default).
    pub fn amount(&self, node: Id, field: u64) -> Option<i64> {
        let written = self.changes().find_map(|c| match c {
            Change::Set {
                node: n,
                field: f,
                to,
                ..
            } if *n == node && *f == field => Some(to),
            _ => None,
        });
        match written {
            Some(v) => int(v),
            None => {
                let n = self.tree.node(self.tree.handle(node)?)?;
                n.fields().get(&field).and_then(int)
            }
        }
    }
}

/// What an effect works on: the view, the amount fields, the zone's header (for B4's transfer), the body, its hands'
/// slots, and the node the form is done at.
pub(crate) struct Cx<'a> {
    pub view: View<'a>,
    pub limits: &'a Limits,
    /// Every kind's state fields: a made thing's fields are read against its kind's (#4104).
    pub defs: &'a Defs,
    pub header: Option<&'a Header>,
    pub body: Id,
    /// The actor's Soul (the body, when the actor is not a Soul): a link `from: soul` ends at it (F15).
    pub soul: Id,
    /// The body's hands, its family's ([`crate::slots::hands::hands`]).
    pub hands: &'a [crate::slots::hands::Hand],
    /// The bodies and their families: a thing in another body's hand is not taken (#5275).
    pub controller: &'a crate::controller::Controller,
    pub node: Id,
    /// The things other runs reserve: none is removed, nor anything holding one.
    pub reserved: &'a [Id],
    /// #8725: each thing a body uses a place of (sits, lies or is joined at, is on its way into, climbs down), with that
    /// body ([`crate::slots::Slots::in_use`]): none is taken or put, nor anything it rests on.
    pub used: &'a [(Id, Id)],
    /// The effect's instant, world time (C24: a timed field settles to it, a timer counts from it).
    pub now: Micros,
    /// The world's stocked containers (#4837): a make of a stock's kind at one carries its pile's top row.
    pub stocks: &'a super::Stocks,
    /// Every kind's timed fields' defaults (#6371): a made thing has each set at the make.
    pub timed: &'a crate::timed::Defaults,
    /// Whether a thing is within a form's reach of where the body stands now (the world's geometry,
    /// [`crate::host::Geometry::reach_gap`]), or the words of why not; `None` where it is not measured.
    pub within_reach: &'a dyn Fn(Id) -> Option<Result<(), String>>,
    /// How a thing no hand carries moves instead ([`crate::moves::Reach::pushed`]).
    pub pushed: &'a dyn Fn(&[Effect], crate::slots::hands::Going<'_>) -> Option<String>,
    /// The things the form needs to move by push: they alone of those go into the hand.
    pub pushes: &'a std::collections::BTreeSet<Id>,
    /// Whether the world holds slot `slot` of a thing as a seat (#7898: a body's place, [`crate::slots::Slots`]): no
    /// thing is put or made into one.
    pub body_place: &'a dyn Fn(Id, u64) -> bool,
    /// The kinds of the things the run names, as they were when it started ([`kinds_named`], #8632): how one of them
    /// gone since, which the tree no longer holds, is still named in its refusal.
    pub kinds: &'a BTreeMap<Id, Name>,
    /// #8809: every kind and what each slot takes (the clock's, held once): a put or a make into a slot asks it
    /// ([`takes_there`]). Empty asks nothing.
    pub rules: &'a replica::tree::Rules,
}

/// Whether form `form` of `entry`, bound to `steps` and `effects`, is a leave (#9728): it hands the actor's body out, or
/// it is only for one who holds a link and takes that same link down (a player's `leave`, a drummer's `stop`); and it
/// links the actor to nothing. A form whose every step is a rise carries its `here` in them, not in its effects. A form
/// for anyone that takes a link down on its way (a fridge's `close`, a chest's `unlock`) is none. A leave is accepted
/// also when the thing left is gone.
pub(crate) fn lets_go(entry: &Json, form: &str, steps: &[Step], effects: &[Bound]) -> bool {
    let who = entry.get("forms").and_then(|f| f.get(form)?.get("who"));
    let role = who.and_then(|w| w.get("link")).and_then(Json::str);
    let kind = entry.get("kind").and_then(Json::str).unwrap_or_default();
    let role = role.map(|l| replica::audience::link_type(kind, l));
    let own = |e: &Bound| match e {
        Bound::Unlink { ty, all: false, .. } => role.as_deref() == Some(ty.as_str()),
        _ => false,
    };
    let out = |e: &Bound| own(e) || matches!(e, Bound::Here);
    let joins = |e: &Bound| matches!(e, Bound::Link { .. });
    let rises = !steps.is_empty() && steps.iter().all(|s| matches!(s, Step::Rise));
    (rises || effects.iter().any(out)) && !effects.iter().any(joins)
}

/// The things effect `e` of a run on `this` names: each must be in the world when the effect is worked out.
fn things(e: &Bound, this: Id) -> Vec<Id> {
    let of = |o: &Of| match o {
        Of::This => this,
        Of::Node(id) => *id,
    };
    match e {
        Bound::Set { .. }
        | Bound::Add { .. }
        | Bound::AddWithin { .. }
        | Bound::Draw { .. }
        | Bound::Link { .. }
        | Bound::Unlink { .. }
        | Bound::Timer { .. }
        | Bound::Timed { .. }
        | Bound::End { .. }
        | Bound::RemoveHeld { .. }
        | Bound::TransferHeld { .. }
        | Bound::Offer { .. }
        | Bound::Here => Vec::new(),
        Bound::Tie { to, .. } => vec![*to],
        Bound::Transfer { from, into, .. } => vec![of(from), of(into)],
        Bound::Make { .. } => vec![this],
        Bound::Remove { what } | Bound::Take { what } => vec![of(what)],
        Bound::Put { what, on, .. } => vec![of(what), on.unwrap_or(this)],
    }
}

/// The kind of the thing a run is on and of each thing its effects name, read off the tree as the run starts (#8632):
/// what the world still knows of one of them once it is gone, for [`gone`]'s words.
pub(crate) fn kinds_named(tree: &Tree, node: Id, effects: &[Bound]) -> BTreeMap<Id, Name> {
    std::iter::once(node)
        .chain(effects.iter().flat_map(|e| things(e, node)))
        .filter_map(|t| {
            let n = tree.node(tree.handle(t)?)?;
            Some((t, n.kind().clone()))
        })
        .collect()
}

fn set(node: Id, field: u64, to: i64, by: Option<i64>) -> Entry {
    (
        node,
        Audience::Everyone,
        Body::Changes(vec![ChangeRec {
            change: Change::Set {
                node,
                field,
                to: value(to),
                by,
            },
            rest: Rest::new(),
        }]),
    )
}

fn mint(m: &mut Minter) -> R<Id> {
    m.mint().map_err(|e| Refusal {
        name: "id-counter-exhausted",
        detail: e.to_string(),
    })
}

/// The name of `node`'s entry: the one it borrows ([`F_ENTRY`]), else its own kind's plain name.
fn entry_of(view: &View, node: Id) -> Option<String> {
    match view.field(node, F_ENTRY) {
        Some(Value::Text(e)) => Some(plain(e.as_str()).to_owned()),
        _ => view.kind(node).map(|k| plain(k.as_str()).to_owned()),
    }
}

/// [`Cx::fields`], on a view alone.
fn fields_of<'l>(
    view: &View,
    limits: &'l Limits,
    node: Id,
) -> Option<Cow<'l, BTreeMap<u64, Limit>>> {
    if let Some(Value::Text(entry)) = view.field(node, F_ENTRY)
        && let Some(fields) = of_kind(limits, entry.as_str())
    {
        return Some(Cow::Borrowed(fields));
    }
    let kind = view.kind(node)?;
    if let Some(fields) = of_kind(limits, kind.as_str()) {
        return Some(Cow::Borrowed(fields));
    }
    // A kind the world defines is read from its record as the tree holds it (#9836), as its timed fields are (#7636).
    replica::kinds::defined::defined_named(view.tree, kind.as_str())
        .map(|d| Cow::Owned(limits_in(&d.state)))
}

/// #8854: whether `thing` still holds some of a field in `moved`, above that field's least: a form that moves those out
/// of what is held never removes such a thing, so what did not fit is not lost.
pub(super) fn still_holds(view: &View, limits: &Limits, thing: Id, moved: &[Name]) -> bool {
    fields_of(view, limits, thing).is_some_and(|fields| {
        fields.iter().any(|(n, l)| {
            l.int
                && moved.contains(&l.name)
                && view.amount(thing, *n).unwrap_or(l.default) > l.min.unwrap_or(0)
        })
    })
}

/// #8854: the sets that move `amount` of field `field` to `node` out of what `body` holds of kind `kind`, but what is
/// `busy` (another run has it in use, or it holds such a thing). Every thing held of that kind with such a field counts
/// as one amount, drawn in order of their ids. The sets balance, and land in one part with the form's other effects, so
/// the amount is in one place at every moment. Holding none is refused `not-held` and more than `node` has room for
/// `no-room`, but never in a `leave`: that moves what there is and what fits.
#[allow(clippy::too_many_arguments)]
pub(super) fn out_of_hands(
    view: &View,
    limits: &Limits,
    node: Id,
    body: Id,
    (kind, field): (&Name, &Name),
    amount: Amount,
    leave: bool,
    busy: &[Id],
) -> R<Vec<Entry>> {
    let on = |t: Id| {
        fields_of(view, limits, t)?
            .iter()
            .find(|(_, l)| l.name == *field && l.int)
            .map(|(n, l)| (t, *n, l.clone(), view.amount(t, *n).unwrap_or(l.default)))
    };
    let Some((_, to, into, has)) = on(node) else {
        return match leave {
            true => Ok(Vec::new()),
            false => refuse(
                "field-unknown",
                format!("field {} of {}", field.as_str(), show(node)),
            ),
        };
    };
    let held: Vec<_> = view
        .held_by(body)
        .into_iter()
        .filter(|t| {
            view.kind(*t)
                .is_some_and(|k| plain(k.as_str()) == plain(kind.as_str()))
        })
        .filter(|t| !busy.iter().any(|r| view.within(*r, *t)))
        .filter_map(on)
        .filter(|(_, _, l, _)| l.unit == into.unit)
        .map(|(t, n, l, there)| (t, n, there, there.saturating_sub(l.min.unwrap_or(0)).max(0)))
        .collect();
    if held.is_empty() && !leave {
        return refuse(
            "not-held",
            format!(
                "{} holds no {}; next: take one in hand, then ask again",
                show(body),
                plain(kind.as_str())
            ),
        );
    }
    let room = into
        .max
        .map_or(i64::MAX - has.max(0), |m| m.saturating_sub(has).max(0));
    let all = held.iter().fold(0i64, |n, h| n.saturating_add(h.3));
    let asked = match amount {
        Amount::Units(n) => n.min(all),
        Amount::Room => room.min(all),
    };
    if asked > room && !leave {
        return refuse(
            "no-room",
            format!("{}; next: {MAKE_ROOM}", no_room(node, &amount)),
        );
    }
    let moved = asked.min(room);
    let mut out = Vec::new();
    let mut left = moved;
    for (t, n, there, above) in held {
        let some = left.min(above);
        if some > 0 {
            out.push(set(t, n, there - some, Some(-some)));
        }
        left -= some;
    }
    if moved > 0 {
        out.push(set(node, to, has + moved, Some(moved)));
    }
    Ok(out)
}

impl Cx<'_> {
    fn of(&self, o: Of) -> Id {
        match o {
            Of::This => self.node,
            Of::Node(id) => id,
        }
    }

    /// `thing-missing` for `thing` ([`gone`], #8632), named by its kind: the one its node has, while the tree as of the
    /// tick's start holds it or this tick's entries made it, else the one the run kept from its start.
    fn gone<T>(&self, thing: Id) -> R<T> {
        let kind = self
            .view
            .kind(thing)
            .or_else(|| self.kinds.get(&thing).cloned());
        Err(gone(thing, kind.as_ref().map(Name::as_str)))
    }

    /// Whether the run's own thing has gone out of the world since the run started (#9680): by an entry of this tick, or
    /// before it.
    fn left(&self) -> bool {
        // (`kinds` holds the run's thing only when it was there as the run started)
        let before =
            || self.kinds.contains_key(&self.node) && self.view.tree.handle(self.node).is_none();
        self.view.removed(self.node) || before()
    }

    /// Whether what refuses effect `e` now may pass by itself (#9940): an amount moved into a timed field, whose room
    /// comes and goes with time.
    pub fn changes_by_itself(&self, e: &Bound) -> bool {
        let Bound::Transfer {
            field,
            into,
            into_field,
            ..
        } = e
        else {
            return false;
        };
        self.lands(self.of(*into), into_field.as_ref().unwrap_or(field))
            .is_ok_and(|l| l.per_s.is_some_and(|p| p != 0))
    }

    /// Whether transfer `e` asks for what its target has room for, and that is none: less than one of the source's unit.
    fn full(&self, e: &Bound) -> bool {
        let Bound::Transfer {
            field,
            from,
            into,
            into_field,
            amount: Amount::Room,
        } = e
        else {
            return false;
        };
        let (Ok((_, src)), Ok(dst)) = (
            self.named(self.of(*from), field),
            self.lands(self.of(*into), into_field.as_ref().unwrap_or(field)),
        ) else {
            return false;
        };
        unit_scale(src.unit.as_ref().map(Name::as_str), dst.unit.as_deref()).is_some_and(|scale| {
            dst.max
                .is_some_and(|m| m.saturating_sub(dst.has).max(0) < scale)
        })
    }

    /// Whether what an act is for is so already (#11753): it only fills, and all it fills is full (a can, a bed at its most
    /// watered), whether or not its source has any. Such an act is done, never refused. Timers it sets only where none
    /// is pending follow from what it fills, and count for nothing here; any other effect stands by itself.
    pub fn already(&self, effects: &[Bound]) -> bool {
        let mut fills = false;
        for e in effects {
            match e {
                Bound::Timer { keep: true, .. } => {}
                Bound::Transfer {
                    amount: Amount::Units(n),
                    ..
                } if *n <= 0 => {}
                _ if self.full(e) => fills = true,
                _ => return false,
            }
        }
        fills
    }

    /// What an act made of transfers alone is refused for when they would all move nothing, though it asks for some,
    /// because there is none to be had (#11753), with the first such transfer's number: a can filled at a dry barrel. It
    /// would be called done with nothing changed. None when any of them moves something, when it asks for none, when what
    /// it fills is full ([`Cx::already`]), and when it has another effect, which stands by itself (a place left, a plant
    /// fed).
    pub fn nothing_to_move(&self, effects: &[Bound]) -> Option<(usize, Refusal)> {
        let mut found = None;
        for (i, e) in effects.iter().enumerate() {
            let Bound::Transfer {
                field,
                from,
                into,
                into_field,
                amount,
            } = e
            else {
                return None;
            };
            if matches!(amount, Amount::Units(n) if *n <= 0) || self.full(e) {
                continue;
            }
            let (from, into) = (self.of(*from), self.of(*into));
            // One that cannot be worked out is refused by its own name, as it is written.
            let (nf, src) = self.named(from, field).ok()?;
            self.lands(into, into_field.as_ref().unwrap_or(field))
                .ok()?;
            if self.view.amount(from, nf).unwrap_or(src.default) > src.min.unwrap_or(0) {
                return None;
            }
            found.get_or_insert_with(|| {
                let detail = format!("{}; next: use one that has some", none_to_give(from, field));
                (
                    i,
                    Refusal {
                        name: NOTHING_TO_MOVE,
                        detail,
                    },
                )
            });
        }
        found
    }

    /// Whether effect `e` writes on the run's own thing, or takes from it or puts into it.
    fn on_it(&self, e: &Bound) -> bool {
        matches!(
            e,
            Bound::Set { .. }
                | Bound::Add { .. }
                | Bound::AddWithin { .. }
                | Bound::Draw { .. }
                | Bound::Timed { .. }
                | Bound::Timer { .. }
                | Bound::Link { .. }
                | Bound::Tie { .. }
                | Bound::TransferHeld { .. }
        ) || things(e, self.node).contains(&self.node)
    }

    /// Whether effect `e` of a leave falls away (#9728): the thing left is gone, and `e` would only change that thing
    /// (the music it plays, the phase of its game). The rest of the leave stands.
    pub fn falls_away(&self, e: &Bound) -> bool {
        self.on_it(e) && self.left()
    }

    /// The amount fields of `node`: those of the entry its map row borrows ([`F_ENTRY`]; W14, #4090), as its needs and
    /// its forms are read, else its own kind's: by its full name, or, for a kind written without its hash, the one
    /// revision loaded of that `namespace:name`. Before, a transfer from a thing that borrows its entry (a Mars sink
    /// that borrows the sink's) was refused `field-unknown`: its own kind has no fields. A kind the world defines after its
    /// start (a creator's) is read from its record in the tree (#9836).
    fn fields(&self, node: Id) -> Option<Cow<'_, BTreeMap<u64, Limit>>> {
        fields_of(&self.view, self.limits, node)
    }

    /// Field `name` of a thing of kind `kind` made with it set to `to` (#4104), read against that kind's own field
    /// of the name: its number and the value written. A whole number within its least and capacity (`out-of-range`),
    /// a flag, or one of its enum's values, written as a name in the made kind's namespace as a set writes one
    /// (`not-allowed`). A kind the world defines after its start (a creator's) is read from its record in the tree, as
    /// its amounts are (#11041). Refused `field-unknown` when the kind has no such field, or its fields are not loaded
    /// here (a kind loaded only for its places, areas, stocks or rides), `value-type` for a value of another type.
    fn init(&self, kind: &Name, name: &Name, to: &Init) -> R<(u64, Value)> {
        let own;
        let fields = if let Some(fields) = of_kind(self.defs, kind.as_str()) {
            fields
        } else {
            own = replica::kinds::defined::defined_named(self.view.tree, kind.as_str());
            let Some(d) = &own else {
                return refuse(
                    "field-unknown",
                    format!(
                        "field {} of {}: kind not loaded",
                        name.as_str(),
                        kind.as_str()
                    ),
                );
            };
            &d.state
        };
        let (n, f) = fields
            .iter()
            .find(|(_, f)| f.name == *name)
            .ok_or_else(|| Refusal {
                name: "field-unknown",
                detail: format!("field {} of {}", name.as_str(), kind.as_str()),
            })?;
        let at = || format!("{} of {}: {to:?}", name.as_str(), kind.as_str());
        let v = match (to, &f.ty) {
            (Init::Int(i), Type::Int | Type::Duration) => {
                let least = f.min.or(matches!(f.ty, Type::Duration).then_some(0));
                if least.is_some_and(|m| *i < m) || f.max.is_some_and(|m| *i > m) {
                    return refuse("out-of-range", at());
                }
                value(*i)
            }
            (Init::Flag(b), Type::Bool) => Value::Uint(u64::from(*b)),
            (Init::Name(v), Type::Enum(values)) => {
                let bare = |t: &str| t.rsplit(':').next().unwrap_or(t).to_owned();
                let ns = plain(kind.as_str())
                    .split_once(':')
                    .map_or("souls", |(ns, _)| ns);
                let listed = values.iter().any(|x| bare(x.as_str()) == bare(v));
                match Name::new(&format!("{ns}:{}", bare(v))) {
                    Some(n) if listed => Value::Text(n),
                    _ => return refuse("not-allowed", at()),
                }
            }
            _ => return refuse("value-type", at()),
        };
        Ok((*n, v))
    }

    /// Field `field`'s limit on `node`'s kind, refused `field-unknown` when the kind has no such amount field: the
    /// words name the entry or kind it was looked for in (#8267), as a field number alone tells an agent nothing.
    fn limit(&self, node: Id, field: u64) -> R<Limit> {
        self.fields(node)
            .and_then(|fs| fs.get(&field).cloned())
            .ok_or_else(|| {
                let of = match self.view.field(node, F_ENTRY) {
                    Some(Value::Text(e)) => Some(e.as_str().to_owned()),
                    _ => self.view.kind(node).map(|k| plain(k.as_str()).to_owned()),
                };
                let of =
                    of.map_or_else(|| "it has no kind".to_owned(), |k| format!("its kind {k}"));
                Refusal {
                    name: "field-unknown",
                    detail: format!(
                        "amount {field} of {}: {of} has no amount numbered so",
                        show(node)
                    ),
                }
            })
    }

    /// The amount field named `name` on `node` ([`Cx::fields`]), with its number (E5: a transfer's two ends may be
    /// of kinds that number it differently), refused `field-unknown` when the kind has no `int` field of that name.
    fn named(&self, node: Id, name: &Name) -> R<(u64, Limit)> {
        self.fields(node)
            .and_then(|fs| {
                let (n, l) = fs.iter().find(|(_, l)| l.name == *name && l.int)?;
                Some((*n, l.clone()))
            })
            .ok_or_else(|| Refusal {
                name: "field-unknown",
                detail: format!("field {} of {}", name.as_str(), show(node)),
            })
    }

    /// The field named `name` on `node` a transfer lands in: an amount field ([`Cx::named`]), else a timed field of its
    /// entry, settled to now (#7264); refused `field-unknown` when it has neither.
    fn lands(&self, node: Id, name: &Name) -> R<Lands> {
        if let Ok((n, l)) = self.named(node, name) {
            return Ok(Lands {
                n,
                unit: l.unit.map(|u| u.as_str().to_owned()),
                has: self.view.amount(node, n).unwrap_or(l.default),
                max: l.max,
                per_s: None,
            });
        }
        let entry = match self.view.field(node, F_ENTRY) {
            Some(Value::Text(e)) => Some(e.as_str().to_owned()),
            _ => self.view.kind(node).map(|k| k.as_str().to_owned()),
        };
        // A kind the world defines is read from its record as the tree holds it, in the same rows (#7636).
        let held = |full: &str| replica::kinds::defined::defined_named(self.view.tree, full);
        let Some((n, d)) = entry.and_then(|e| self.timed.named(&e, name.as_str(), &held)) else {
            return refuse(
                "field-unknown",
                format!("field {} of {}", name.as_str(), show(node)),
            );
        };
        let held = self
            .view
            .field(node, n)
            .and_then(|v| Timed::from_value(&v))
            .unwrap_or(d.default);
        let has = held.at(d.bounds, self.now).map_err(|e| Refusal {
            name: e.name(),
            detail: format!("field {n} of {}", show(node)),
        })?;
        // A value below zero (a timed field with no least) holds no amount, as the reference refuses it.
        if has < 0 {
            return refuse("out-of-range", past(n, node, None, false));
        }
        Ok(Lands {
            n,
            unit: d.unit,
            has,
            max: d.bounds.max,
            per_s: Some(held.per_s),
        })
    }

    /// The one this act is for, as [`Around::clear`] asks.
    fn asks(&self) -> Asks {
        Asks {
            hands: self.hands.len(),
            soul: self.soul,
        }
    }

    /// The first of the body's free hands, when it has the `need` free that a thing going into a hand takes:
    /// `take-needs-hands` with none, `hands-full` with too few free. Free by the one rule
    /// ([`crate::slots::hands::free_hands`], #8899): a two-handed thing held takes the other hand too, and a crew's load
    /// or a part held up the hands its grip takes; what a hand holds is read with this tick's entries.
    fn free_hand(&self, need: u8) -> R<Frame> {
        use crate::slots::hands::{free_of, hands_on_load, on_load};
        if self.hands.is_empty() {
            return refuse(
                "take-needs-hands",
                format!("{} has no hands", show(self.body)),
            );
        }
        let tree = self.view.tree;
        // A thing made earlier in this run is not in the tick's tree: its kind is read from the entries written since.
        let fills = |t: Id| {
            let n = self.rules.hands_of(tree, t).or_else(|| {
                self.view
                    .kind(t)
                    .and_then(|k| crate::slots::hands::occupies(self.rules, k.as_str()))
            });
            usize::from(n.unwrap_or(1).max(1))
        };
        let load = on_load(tree, self.body);
        let free = free_of(
            self.hands,
            |slot| self.view.occupant(self.body, slot),
            fills,
            load.map_or(0, |on| on.hands),
        );
        match free.first() {
            Some(h) if free.len() >= usize::from(need.max(1)) => Ok(Frame {
                node: self.body,
                slot: Some(h.slot),
            }),
            _ => match load {
                Some(on) => Err(hands_on_load(self.body, on)),
                None if free.is_empty() => refuse(
                    "hands-full",
                    format!(
                        "{} has no free hand; next: put down what you hold, then ask again",
                        show(self.body)
                    ),
                ),
                None => refuse(
                    "hands-full",
                    format!(
                        "{} has {} free of {need} needed; next: put down what you hold, then ask again",
                        show(self.body),
                        free.len()
                    ),
                ),
            },
        }
    }

    /// Slot `slot` of `node` (the form's node, or another thing a slot argument names, E14), refused `slot-occupied`
    /// when it holds as many as its slots row's `most` (else one), the rule the auditor's `slot-over-full` reads
    /// (`ground::scene::slot_most`, #7898).
    fn free_slot(&self, node: Id, slot: u64) -> R<Frame> {
        // #7898: a slot the world holds as a seat is a body's place, never a thing's, whatever its `most`
        if (self.body_place)(node, slot) {
            return refuse(
                "slot-occupied",
                format!(
                    "slot {slot} of {} is a body's place: it holds bodies, not things; next: choose a place that \
                     holds things",
                    show(node)
                ),
            );
        }
        let most = self
            .view
            .field(node, crate::ground::scene::F_SLOTS)
            .and_then(|v| crate::ground::scene::slot_most(&v, slot))
            .map_or(1, |m| usize::try_from(m).unwrap_or(usize::MAX))
            .max(1);
        if self.view.holders(node, slot).len() >= most {
            return Err(crate::slots::slot_taken(node, slot, most));
        }
        Ok(Frame {
            node,
            slot: Some(slot),
        })
    }

    /// Where a thing goes in slot `slot` of `into`, for a put and a make alike (#7748, #7898): a slot whose row names
    /// places or hangs what it holds takes it at a free place ([`Around::spot`]), with its pose there; every place taken
    /// is `slot-occupied`. Any other slot takes it at its point while it holds fewer than its `most`
    /// ([`Cx::free_slot`]), with no pose of its own (`None`).
    fn slot_place(&self, around: &Around, into: Id, slot: u64) -> R<(Frame, Option<(Vec3, Quat)>)> {
        let slots = self.view.field(into, crate::ground::scene::F_SLOTS);
        let Some(v) = slots.filter(|v| crate::ground::scene::slot_has_places(v, slot)) else {
            return Ok((self.free_slot(into, slot)?, None));
        };
        let taken = self.view.taken_in(into, slot).len();
        let places = crate::ground::scene::slot_places(&v, slot);
        let spot = (taken < places).then(|| around.spot(into, slot)).flatten();
        let Some(spot) = spot else {
            // Of very many places the first ones are looked at: with those taken it holds what it holds.
            let read = crate::ground::scene::slot_spots(&v, slot).map_or(0, |(s, _)| s.len());
            return Err(crate::slots::slot_taken(
                into,
                slot,
                places.min(taken.max(read)),
            ));
        };
        Ok((
            Frame {
                node: into,
                slot: Some(slot),
            },
            Some(spot),
        ))
    }

    fn transfer(&self, m: &mut Minter, thing: Id, to: Frame) -> R<Vec<Entry>> {
        let Some(header) = self.header else {
            return refuse("zone-unknown", "a transfer needs the zone's header");
        };
        let id = mint(m)?;
        Ok(transfer(header, thing, self.view.audience(thing), to, id).to_vec())
    }

    /// A thing of `kind` made where the body stands (#6520), at the place the world planned for it off the clock: one
    /// `Create` with the planned id, parent and pose, written by its parent's entry, with the kind's made fields, the
    /// planner's and those its `create` sets (#4104, read against the kind's own; one refused, nothing is made). The
    /// planner's id is the one committed, so no id is minted here. Refused `thing-missing` when the parent is gone, and
    /// `effect-not-built` for a place planned for another kind.
    pub fn made_here(&self, kind: &Name, inits: &[(Name, Init)], place: Made) -> R<Vec<Entry>> {
        // The place planned for this piece: the same kind, whichever revision the planner read it by.
        if plain(place.kind.as_str()) != plain(kind.as_str()) {
            return refuse(
                "effect-not-built",
                format!(
                    "a place for {} given to {}",
                    place.kind.as_str(),
                    kind.as_str()
                ),
            );
        }
        let root = self.view.tree.handle(place.parent) == Some(self.view.tree.root());
        if self.view.at(place.parent).is_none() && !root {
            return self.gone(place.parent);
        }
        let inits = inits
            .iter()
            .map(|(name, to)| self.init(kind, name, to))
            .collect::<R<Vec<_>>>()?;
        self.stands_as_made(kind, &inits)?;
        let mut fields = made_fields(self.view.tree, kind);
        fields.extend(place.fields);
        fields.extend(inits);
        Ok(vec![(
            place.parent,
            Audience::Everyone,
            Body::Changes(vec![ChangeRec {
                change: Change::Create {
                    node: place.node,
                    kind: kind.clone(),
                    pose: place.pose,
                    audience: Audience::Everyone,
                    fields,
                },
                rest: Rest::new(),
            }]),
        )])
    }

    /// Refused when a make gives a thing of `kind` a state that its boxes follow (#11564): the thing was judged where it
    /// goes with the boxes it is made with. Its own forms change that state once it is there.
    fn stands_as_made(&self, kind: &Name, inits: &[(u64, Value)]) -> R<()> {
        let own = replica::kinds::defined::defined_named(self.view.tree, kind.as_str());
        let followed = own.map_or_else(Vec::new, |d| replica::kinds::follows::fields(&d.entry));
        match inits.iter().any(|(f, _)| followed.contains(f)) {
            true => refuse(
                "effect-not-built",
                "what is made can't be given a state that its walk boxes follow (geometry.while); next: make it without, then set the state by a form of its own",
            ),
            false => Ok(()),
        }
    }

    /// The entries effect `e` writes, in order, as one part: refused by name when it cannot be done. A thing it names
    /// that is gone (removed, or under a thing removed, this tick or before) is refused `thing-missing`. So is an effect
    /// that writes on the run's own thing once that is gone (#9680): its entry would name a node the world has no more.
    /// What only lets go is done there (#9728): the links went with the thing, and the body is in no place of it. An
    /// unlink or a `here` then writes its entry of no change at the body, so a leave is accepted; what else a leave
    /// writes on the thing falls away ([`Cx::falls_away`]).
    pub fn entries(&self, m: &mut Minter, e: &Bound) -> R<Vec<Entry>> {
        let named = things(e, self.node);
        let missing = |t: &Id| self.view.at(*t).is_none() || self.view.removed(*t);
        if let Some(t) = named.iter().find(|t| missing(t)) {
            return self.gone(*t);
        }
        if self.left() {
            if matches!(e, Bound::Unlink { .. } | Bound::Here) {
                let nothing = Body::Changes(Vec::new());
                return Ok(vec![(self.body, Audience::Everyone, nothing)]);
            }
            if self.on_it(e) {
                return self.gone(self.node);
            }
        }
        match e {
            Bound::Set { field, to } => Ok(vec![(
                self.node,
                Audience::Everyone,
                Body::Changes(vec![ChangeRec {
                    change: Change::Set {
                        node: self.node,
                        field: *field,
                        to: to.clone(),
                        by: None,
                    },
                    rest: Rest::new(),
                }]),
            )]),
            // One of its outcomes, by weight (#2785): what it sets, all in one part, also when that is nothing.
            Bound::Draw { outcomes } => {
                let weighs = |o: &Outcome| -> R<u64> {
                    let field = match o.weight {
                        Weight::Is(n) => return Ok(n),
                        Weight::Held(field) => field,
                    };
                    let l = self.limit(self.node, field)?;
                    let has = self.view.amount(self.node, field).unwrap_or(l.default);
                    Ok(u64::try_from(has).unwrap_or(0))
                };
                let weights = outcomes.iter().map(weighs).collect::<R<Vec<_>>>()?;
                let total = weights.iter().fold(0u64, |t, w| t.saturating_add(*w));
                if total == 0 {
                    return refuse(
                        "nothing-to-draw",
                        "none of its outcomes weighs anything now",
                    );
                }
                let r = super::chance::below(mint(m)?, self.now, total);
                let drawn = super::chance::pick(&weights, r).and_then(|i| outcomes.get(i));
                let sets = drawn
                    .into_iter()
                    .flat_map(|o| &o.sets)
                    .map(|(field, to)| ChangeRec {
                        change: Change::Set {
                            node: self.node,
                            field: *field,
                            to: to.clone(),
                            by: None,
                        },
                        rest: Rest::new(),
                    });
                Ok(vec![(
                    self.node,
                    Audience::Everyone,
                    Body::Changes(sets.collect()),
                )])
            }
            // One moved as far as its least and its capacity let it (#2853).
            Bound::AddWithin { field, by } => {
                let l = self.limit(self.node, *field)?;
                let has = self.view.amount(self.node, *field).unwrap_or(l.default);
                let to = has.saturating_add(*by).max(l.min.unwrap_or(0));
                Ok(vec![(
                    self.node,
                    Audience::Everyone,
                    Body::Changes(vec![ChangeRec {
                        change: Change::Set {
                            node: self.node,
                            field: *field,
                            to: value(l.max.map_or(to, |m| to.min(m))),
                            by: None,
                        },
                        rest: Rest::new(),
                    }]),
                )])
            }
            // A count moved by a whole number (C22): its value now (or its default) plus `by`, within its least and
            // its capacity, written as a plain set, as today's engine writes it; nothing balances it.
            Bound::Add { field, by } => {
                let l = self.limit(self.node, *field)?;
                let has = self.view.amount(self.node, *field).unwrap_or(l.default);
                match has.checked_add(*by) {
                    Some(to) if to >= l.min.unwrap_or(0) && l.max.is_none_or(|m| to <= m) => {
                        Ok(vec![(
                            self.node,
                            Audience::Everyone,
                            Body::Changes(vec![ChangeRec {
                                change: Change::Set {
                                    node: self.node,
                                    field: *field,
                                    to: value(to),
                                    by: None,
                                },
                                rest: Rest::new(),
                            }]),
                        )])
                    }
                    over => {
                        let most = match over {
                            Some(to) => l.max.is_some_and(|m| to > m),
                            None => *by > 0,
                        };
                        refuse("out-of-range", past(*field, self.node, Some(*by), most))
                    }
                }
            }
            Bound::Transfer {
                field,
                from,
                into,
                into_field,
                amount,
            } => {
                let (from, into) = (self.of(*from), self.of(*into));
                // The field it lands in: the same on another thing, or another field of the one thing (#4103).
                let lands = into_field.as_ref().unwrap_or(field);
                if from == into && lands == field {
                    return refuse("transfer-to-itself", show(from));
                }
                let ((nf, src), dst) = (self.named(from, field)?, self.lands(into, lands)?);
                let Some(scale) =
                    unit_scale(src.unit.as_ref().map(Name::as_str), dst.unit.as_deref())
                else {
                    return refuse(
                        "units-differ",
                        format!("{} into {}", field.as_str(), lands.as_str()),
                    );
                };
                let there = self.view.amount(from, nf).unwrap_or(src.default);
                let above = there.saturating_sub(src.min.unwrap_or(0)).max(0);
                // The target's room in the source's unit, rounded down (#7264).
                let room = dst
                    .max
                    .map_or(i64::MAX, |m| m.saturating_sub(dst.has).max(0))
                    / scale;
                // The reference's one number (`measure`, form-rules): what is asked, down to what the source has above
                // its least. A count beyond the target's room is refused, never moved in part; `"room"` asks just that.
                let moved = match amount {
                    Amount::Units(n) => (*n).min(above),
                    Amount::Room => room.min(above),
                };
                if moved > room {
                    return refuse(
                        "no-room",
                        format!("{}; next: {MAKE_ROOM}", no_room(into, amount)),
                    );
                }
                // Nothing to move (an ask of 0, as a caddy's blend of no mint, or a source at its least, as a caddy's
                // recover of an empty mint well) is never refused, as the reference never refuses it: both fields are
                // written as they are, so its receipt is in the log like any other effect's and the form's other
                // effects stand.
                // Between two fields of one thing the two sets are plain: the tree balances `by`s by the field's
                // name, and these are two names. Both come from the one number worked out here.
                // So are the two sets into a timed field or a finer unit (#7264): `by`s balance one field in one unit.
                let by = |b: i64| (from != into && scale == 1 && dst.per_s.is_none()).then_some(b);
                let landed = moved
                    .checked_mul(scale)
                    .and_then(|m| dst.has.checked_add(m))
                    .ok_or_else(|| Refusal {
                        name: "out-of-range",
                        detail: format!("field {} of {}", dst.n, show(into)),
                    })?;
                let lands_at = match dst.per_s {
                    None => set(into, dst.n, landed, by(moved)),
                    Some(per_s) => (
                        into,
                        Audience::Everyone,
                        Body::Changes(vec![ChangeRec {
                            change: Change::Set {
                                node: into,
                                field: dst.n,
                                to: Timed {
                                    value: landed,
                                    per_s,
                                    set_us: self.now,
                                }
                                .to_value(),
                                by: None,
                            },
                            rest: Rest::new(),
                        }]),
                    ),
                };
                Ok(vec![set(from, nf, there - moved, by(-moved)), lands_at])
            }
            Bound::Make {
                kind,
                into,
                set: inits,
            } => {
                // #7898: made into a slot, it goes where a put would put it (`slot_place`): a place of a slot that
                // names places, else the slot's point.
                let (frame, spot) = match into {
                    Place::Hand => {
                        let going = crate::slots::hands::Going::Kind(kind.as_str());
                        let how = (self.pushed)(self.view.out, going);
                        crate::slots::hands::not_pushed(self.node, how)?;
                        let need = crate::slots::hands::occupies(self.rules, kind.as_str());
                        (self.free_hand(need.unwrap_or(1))?, None)
                    }
                    Place::Slot(s) => {
                        // #8809: made into a slot that does not take its kind, nothing is made.
                        if let Some(of) = self.view.kind(self.node) {
                            self.rules
                                .takes_in(
                                    self.view.tree,
                                    self.node,
                                    kind.as_str(),
                                    self.node,
                                    of.as_str(),
                                    *s,
                                )
                                .map_err(|r| Refusal {
                                    name: r.name,
                                    detail: format!(
                                        "slot {s} of {} does not take a {}; {}",
                                        show(self.node),
                                        plain(kind.as_str()),
                                        r.detail
                                    ),
                                })?;
                            point_there(&self.view, self.rules, self.node, *s)?;
                            // (nor one it has no room for)
                            room_there(&self.view, self.rules, (None, kind), self.node, *s)
                                .map_err(|r| Refusal {
                                    name: r.name,
                                    detail: format!(
                                        "slot {s} of {} does not take a {}; {}",
                                        show(self.node),
                                        plain(kind.as_str()),
                                        r.detail
                                    ),
                                })?;
                        }
                        let around = Around::of(self.view, self.rules, (None, kind));
                        let to = self.slot_place(&around, self.node, *s)?;
                        around.clear(self.asks(), self.node, *s)?;
                        to
                    }
                    // Placed by the world off the clock ([`Cx::made_here`]): never worked out here.
                    Place::Here => return refuse("effect-not-built", "create here with no place"),
                };
                let (position, orientation) = spot.unwrap_or((Vec3::ZERO, Quat::IDENTITY));
                // The fields its `create` sets (#4104), each read against the made kind's own before any id is
                // minted: one refused, nothing is made.
                let inits = inits
                    .iter()
                    .map(|(name, to)| self.init(kind, name, to))
                    .collect::<R<Vec<_>>>()?;
                self.stands_as_made(kind, &inits)?;
                let node = mint(m)?;
                let mut fields = made_fields(self.view.tree, kind);
                // A stock's take (#4837): the made thing carries the top row of the container's pile that is not out
                // in the world (#11584).
                if let Some(s) = entry_of(&self.view, self.node)
                    .and_then(|e| self.stocks.pile(self.node, &e))
                    .filter(|s| s.kind == plain(kind.as_str()))
                {
                    fields.extend(s.taken(self.view.amount(self.node, s.count), &self.view));
                }
                fields.extend(inits);
                // Its kind's timed fields, set now (#6371), where the make writes none itself.
                // A kind the world defines is read from its record as the tree holds it (#6780).
                self.timed
                    .fill(kind.as_str(), &mut fields, self.now, &|full| {
                        replica::kinds::defined::defined_named(self.view.tree, full)
                    });
                Ok(vec![(
                    frame.node,
                    Audience::Everyone,
                    Body::Changes(vec![ChangeRec {
                        change: Change::Create {
                            node,
                            kind: kind.clone(),
                            pose: Pose {
                                frame,
                                position,
                                orientation,
                                support: Support::Slot,
                            },
                            audience: Audience::Everyone,
                            fields,
                        },
                        rest: Rest::new(),
                    }]),
                )])
            }
            Bound::Remove { what } => {
                let thing = self.of(*what);
                self.no_body(thing)?;
                // #8725: nor one a body uses a place of, wherever it is held (a thing parked in this one's slot).
                self.not_in_use(thing)?;
                // The node the form is done at may remove itself (#6520: a loaf portioned where it lies). It, or a
                // thing in it or in the hand, never goes with a body on or in it: its subtree goes with it.
                if let Some(b) = self.controller.ids().find(|b| self.view.within(*b, thing)) {
                    return refuse(
                        crate::slots::THING_IN_USE,
                        format!("{} is on or in {}", show(b), show(thing)),
                    );
                }
                match self.view.at(thing) {
                    Some(f) if thing == self.node || f.node == self.node || f.node == self.body => {
                        Ok(vec![(
                            thing,
                            self.view.audience(thing),
                            Body::Changes(vec![ChangeRec {
                                change: Change::Remove { node: thing },
                                rest: Rest::new(),
                            }]),
                        )])
                    }
                    _ => refuse(
                        "not-held",
                        format!(
                            "neither {} nor {} holds {}",
                            show(self.node),
                            show(self.body),
                            show(thing)
                        ),
                    ),
                }
            }
            Bound::TransferHeld {
                field,
                kind,
                amount,
                leave,
            } => out_of_hands(
                &self.view,
                self.limits,
                self.node,
                self.body,
                (kind, field),
                *amount,
                *leave,
                self.reserved,
            ),
            // #8219: what the body holds of the kind, every one, each removed with what it holds. One another run of
            // the body's holds (reserved) stays in its hand. None held is refused `not-held` (#8880), as a transfer
            // out of what is held, but never in a leave: there it writes nothing, so a leave stays always accepted.
            // One that still holds some of what the form moves out of it is kept (#8854), while the thing that takes it
            // back is there: once that is gone nothing ever will, and what it lent goes with it (#10068).
            Bound::RemoveHeld { kind, moved, leave } => {
                let back = !self.left();
                let held: Vec<Id> = self
                    .view
                    .held_by(self.body)
                    .into_iter()
                    .filter(|t| {
                        self.view
                            .kind(*t)
                            .is_some_and(|k| plain(k.as_str()) == plain(kind.as_str()))
                    })
                    .filter(|t| !self.reserved.iter().any(|r| self.view.within(*r, *t)))
                    .collect();
                if held.is_empty() && !leave {
                    return refuse(
                        "not-held",
                        format!(
                            "{} holds no {}; next: take one in hand, then ask again",
                            show(self.body),
                            plain(kind.as_str())
                        ),
                    );
                }
                Ok(held
                    .into_iter()
                    .filter(|t| !(back && still_holds(&self.view, self.limits, *t, moved)))
                    .map(|thing| {
                        (
                            thing,
                            self.view.audience(thing),
                            Body::Changes(vec![ChangeRec {
                                change: Change::Remove { node: thing },
                                rest: Rest::new(),
                            }]),
                        )
                    })
                    .collect())
            }
            Bound::Take { what } => {
                let thing = self.of(*what);
                self.no_body(thing)?;
                crate::slots::hands::not_held_by_another(
                    self.controller,
                    self.view.at(thing),
                    self.body,
                    thing,
                )?;
                if !self.pushes.contains(&thing) {
                    let going = crate::slots::hands::Going::Thing(thing);
                    crate::slots::hands::not_pushed(thing, (self.pushed)(self.view.out, going))?;
                }
                self.not_in_use(thing)?;
                let need = self.rules.hands_of(self.view.tree, thing).unwrap_or(1);
                let to = self.free_hand(need)?;
                self.transfer(m, thing, to)
            }
            Bound::Put { what, slot, on } => {
                let thing = self.of(*what);
                self.no_body(thing)?;
                let into = on.unwrap_or(self.node);
                // Held by the body, or standing loose beside it, on what the body stands on (a thing wheeled or
                // pushed into the slot, C12). Beside is measured at the put (#7235): within the form's reach of where
                // the body stands now, never anywhere on the same ground, so nothing is put in from afar.
                let loose = |f: Frame| {
                    f.slot.is_none() && self.view.at(self.body).is_some_and(|b| b.node == f.node)
                };
                match self.view.at(thing) {
                    Some(f) if f.node == self.body => {}
                    Some(f) if loose(f) => {
                        if let Some(Err(words)) = (self.within_reach)(thing) {
                            return refuse("out-of-reach", words);
                        }
                    }
                    _ => {
                        return refuse(
                            "not-held",
                            format!("{} holds no {}", show(self.body), show(thing)),
                        );
                    }
                }
                if self.view.within(into, thing) {
                    return refuse(
                        "would-hold-itself",
                        format!("{} is {} or in it", show(into), show(thing)),
                    );
                }
                self.not_in_use(thing)?;
                takes_there(&self.view, self.rules, thing, into, *slot)?;
                // #7748: at a free place of the slot when its row names places or hangs what it holds, else at its
                // point while it holds fewer than its `most` (`slot_place`).
                let Some(kind) = self.view.kind(thing) else {
                    return self.gone(thing);
                };
                let around = Around::of(self.view, self.rules, (Some(thing), &kind));
                let to = self.slot_place(&around, into, *slot)?;
                around.clear(self.asks(), into, *slot)?;
                match to {
                    (frame, Some((position, orientation))) => {
                        let Some(header) = self.header else {
                            return refuse("zone-unknown", "a transfer needs the zone's header");
                        };
                        let pose = Pose {
                            frame,
                            position,
                            orientation,
                            support: Support::Slot,
                        };
                        Ok(
                            transfer_at(header, thing, self.view.audience(thing), pose, mint(m)?)
                                .to_vec(),
                        )
                    }
                    (to, None) => self.transfer(m, thing, to),
                }
            }
            Bound::Link {
                ty,
                soul,
                most,
                next,
            } => super::links::link(self, m, ty, *soul, *most, next.as_ref()),
            Bound::Tie {
                ty,
                to,
                most,
                clears,
            } => super::links::tie(self, m, ty, *to, *most, clears),
            Bound::Unlink { ty, soul, all, to } => {
                // Every end freed changes what those bodies use (BUILDSAFE, C24): not while another run holds it.
                if *all && self.reserved.contains(&self.node) {
                    return refuse(
                        "thing-reserved",
                        format!(
                            "{} is held by another run; next: wait until it is free, then ask again",
                            show(self.node)
                        ),
                    );
                }
                super::links::unlink(self, m, ty, *soul, *all, to.as_ref())
            }
            Bound::Timer { form, after, keep } => {
                let pending = self.view.timers(self.node, form);
                // A kept timer (#6372): one pending stays as it is and none is set; the entry writes nothing, as `here`
                // does, so the form's events keep their numbers.
                if *keep && !pending.is_empty() {
                    return Ok(vec![(
                        self.node,
                        Audience::Everyone,
                        Body::Changes(Vec::new()),
                    )]);
                }
                let mut timers: Vec<TimerRec> = pending
                    .into_iter()
                    .map(|timer| TimerRec::Clear { timer })
                    .collect();
                timers.push(TimerRec::Set {
                    timer: mint(m)?,
                    due: self.now.saturating_add(*after),
                    name: form.clone(),
                });
                Ok(vec![(self.node, Audience::Everyone, Body::Timers(timers))])
            }
            Bound::Timed {
                field,
                to,
                per_s,
                default,
                bounds,
            } => {
                let held = self
                    .view
                    .field(self.node, *field)
                    .and_then(|v| Timed::from_value(&v))
                    .unwrap_or(*default);
                let now = held.at(*bounds, self.now).map_err(|e| Refusal {
                    name: e.name(),
                    detail: format!("field {field} of {}", show(self.node)),
                })?;
                let three = Timed {
                    value: to.unwrap_or(now),
                    per_s: *per_s,
                    set_us: self.now,
                };
                Ok(vec![(
                    self.node,
                    Audience::Everyone,
                    Body::Changes(vec![ChangeRec {
                        change: Change::Set {
                            node: self.node,
                            field: *field,
                            to: three.to_value(),
                            by: None,
                        },
                        rest: Rest::new(),
                    }]),
                )])
            }
            // Told by the forms' own writer (`Forms::emit`, #6929), each member at its node: here it changes nothing.
            Bound::End { .. } => Ok(vec![(
                self.node,
                Audience::Everyone,
                Body::Changes(Vec::new()),
            )]),
            // The world makes the give itself (`Forms::emit`, #10932): here it is only asked whether there is one to make.
            Bound::Offer { kind, to, .. } => self.offered(kind, to).map(|_| {
                let nothing = Body::Changes(Vec::new());
                vec![(self.node, Audience::Everyone, nothing)]
            }),
            Bound::Here => match self.view.at(self.body) {
                Some(f) if f.node == self.node && f.slot.is_some() => refuse(
                    "body-seated",
                    format!("{} is in a slot of {}", show(self.body), show(self.node)),
                ),
                _ => Ok(vec![(
                    self.node,
                    Audience::Everyone,
                    Body::Changes(Vec::new()),
                )]),
            },
        }
    }

    /// What an `offer` of kind `kind` to the holders of role link `to` offers, and whom it asks (#10932): the first thing
    /// of the kind in the body's hands that everybody sees and no other run has in use, and every holder of that role
    /// but the body itself. `not-held`, `offer-not-for-all` (each it holds is shown to some alone), `offer-to-nobody`.
    pub fn offered(&self, kind: &Name, to: &Name) -> R<(Id, BTreeSet<Id>)> {
        let mut held: Vec<Id> = self.view.held_by(self.body);
        held.retain(|t| {
            let of = self.view.kind(*t);
            of.is_some_and(|k| plain(k.as_str()) == plain(kind.as_str()))
                && !self.reserved.iter().any(|r| self.view.within(*r, *t))
        });
        if held.is_empty() {
            return refuse(
                "not-held",
                format!(
                    "{} holds no {}; next: take one in hand, then ask again",
                    show(self.body),
                    plain(kind.as_str())
                ),
            );
        }
        let Some(thing) = (held.into_iter()).find(|t| self.view.audience(*t) == Audience::Everyone)
        else {
            return refuse(
                "offer-not-for-all",
                format!(
                    "the {} {} holds is not shown to everybody; next: give it yourself",
                    plain(kind.as_str()),
                    show(self.body)
                ),
            );
        };
        let mut asked: BTreeSet<Id> =
            super::links::holders(&self.view, self.node, std::slice::from_ref(to))
                .into_iter()
                .collect();
        asked.remove(&self.body);
        if asked.is_empty() {
            return refuse(
                "offer-to-nobody",
                format!(
                    "nobody else holds {} at {}; next: wait until somebody joins there, or keep it",
                    to.as_str(),
                    show(self.node)
                ),
            );
        }
        Ok((thing, asked))
    }

    /// BUILDSAFE for a take, a put or a removal (C24): a thing another run reserves, or one holding such a thing (a seat a body
    /// uses, a bed it lies in), is refused `thing-reserved`, never moved from under it.
    ///
    /// #8725: so is one a body uses a place of, or one such a thing rests on (a seat, a bed, a join point, the same for
    /// every thing that offers places): refused `thing-in-use`, naming the body and the way out, and nothing moves.
    fn not_in_use(&self, thing: Id) -> R<()> {
        if let Some(t) = self.reserved.iter().find(|t| self.view.within(**t, thing)) {
            return refuse(
                "thing-reserved",
                format!(
                    "{} is held by another run; next: wait until it is free, then ask again",
                    show(*t)
                ),
            );
        }
        match self.used.iter().find(|(t, _)| self.view.within(*t, thing)) {
            Some((t, user)) => Err(crate::slots::thing_in_use(Some(self.body), *t, *user)),
            None => Ok(()),
        }
    }

    /// `not-a-thing` for a body, by the controller or by its Soul's link: it goes where its own acts take it, never into
    /// a hand or a place, or out of the world, by another's.
    fn no_body(&self, thing: Id) -> R<()> {
        let links = self.view.tree.links_at(thing);
        let a_body = self.controller.body(thing).is_some()
            || (links.iter()).any(|e| self.view.tree.ty(e).as_str() == super::BODY_OF);
        if a_body {
            return refuse(
                "not-a-thing",
                format!(
                    "{} is a body; next: name a thing; a Soul goes only by its own acts",
                    show(thing)
                ),
            );
        }
        Ok(())
    }
}

/// #8809: whether place `slot` of `into` takes `thing`, one question for every asker: the put where it is judged
/// ([`Cx`]'s `Bound::Put`, the run alone refused and the thing left in the hand) and the act before any walk, for a
/// named place and for each place the world may choose ([`place_takes`]), so a place chosen is never one the put
/// refuses. Three answers, in this order:
/// - **kind**: the slot's list, or the list of the entry `into` borrows (field 27), holds the thing's kind or category
///   ([`replica::tree::Rules::takes_in`]), else `child-not-admitted`, saying what the slot takes and never what is in
///   it. A body is not asked: its place is the seats' matter.
/// - **room**: a place that states its room and names no kinds takes what stands in it ([`room_there`]), else
///   `child-not-admitted` too, saying both sizes.
/// - **a point to stand at**: a place its entry gives a point, on a thing that lists none for it, is refused
///   `slot-unknown` ([`no_point`]): what went there would stand at the thing's own origin.
/// - **judged where fixed**: a thing of a creator's kind with solids goes where it is fixed geometry (a slot its holder
///   gives a point, N19) only by an edit or a set-down, which judge what it would bury or cut off (BUILDSAFE). A form's
///   put or reparent judges nothing, so it is refused `solid-into-slot` (#3697 re-review); a boot thing keeps today's
///   behaviour (C12).
///
/// Whether a place is free (the slot's `most`, its places) is not asked here: it changes with time, and is `slot-occupied` or
/// `place.none-free`. Cost: two kind lookups, one list scan and two field reads; a holder that borrows an entry adds one
/// lookup in the rules' plain-name index, and only rules with no index read every kind's name for it (#8951).
pub(crate) fn takes_there(
    view: &View,
    rules: &replica::tree::Rules,
    thing: Id,
    into: Id,
    slot: u64,
) -> R<()> {
    let tree = view.tree;
    let Some(kind) = view.kind(thing) else {
        return Ok(());
    };
    if let Some(of) = view.kind(into) {
        rules
            .takes_in(tree, thing, kind.as_str(), into, of.as_str(), slot)
            .map_err(|r| Refusal {
                name: r.name,
                detail: format!(
                    "slot {slot} does not take {}; {}; next: name a place that takes it, or put it somewhere else",
                    show(thing),
                    r.detail
                ),
            })?;
    }
    point_there(view, rules, into, slot)?;
    room_there(view, rules, (Some(thing), &kind), into, slot).map_err(|r| Refusal {
        name: r.name,
        detail: format!(
            "slot {slot} does not take {}; {}; next: name a place with room for it, or put it somewhere else",
            show(thing),
            r.detail
        ),
    })?;
    if replica::kinds::defined::defined_named(tree, kind.as_str()).is_none() {
        return Ok(());
    }
    let solid = view.read(thing, crate::ground::scene::F_SOLIDS).is_some()
        || !made_fields(tree, &kind).is_empty();
    let pointed = matches!(
        view.field(into, crate::ground::scene::F_SLOTS),
        Some(Value::Array(rows)) if rows.iter().any(|r| matches!(
            r,
            Value::Array(c) if c.first().and_then(int) == i64::try_from(slot).ok()
        ))
    );
    if solid && pointed {
        return refuse(
            "solid-into-slot",
            format!(
                "{} has solids and slot {slot} of {} is fixed ground, where nothing judges it; next: set it down instead",
                show(thing),
                show(into)
            ),
        );
    }
    Ok(())
}

/// Whether `into` has a point for slot `slot`, where its entry gives that place one ([`no_point`]): a put or a make asks.
fn point_there(view: &View, rules: &replica::tree::Rules, into: Id, slot: u64) -> R<()> {
    let Some(of) = view.kind(into) else {
        return Ok(());
    };
    let Some(holder) = sizes(view, rules, Some(into), &of) else {
        return Ok(());
    };
    let listed = view.field(into, crate::ground::scene::F_SLOTS);
    match no_point(&holder, listed.as_ref(), slot) {
        Some(why) => refuse(
            "slot-unknown",
            format!("slot {slot} of {}: {why}", show(into)),
        ),
        None => Ok(()),
    }
}

/// Why a thing goes in no slot `slot` of one whose entry states `holder` and whose slots field is `listed`: the entry
/// gives the place a point and this thing lists none for it (a smaller one of its kind), so what went there would stand
/// at the thing's own origin; or it lists, under the place's number, another point, which what stands there keeps (its
/// row holds 0). None where the entry gives the slot no point (a hand, a carry), and none for a thing with no
/// slots field at all: the world gives it every point with the next thing taken (`worldd`'s resting geometry), or it goes
/// by another kind's entry, whose places it has without a point.
pub fn no_point(
    holder: &replica::tree::Sizes,
    listed: Option<&Value>,
    slot: u64,
) -> Option<String> {
    use crate::ground::scene::slot_most;
    let listed = listed?;
    let has = |n: u64| slot_most(listed, n).is_some_and(|most| most > 0);
    if !holder.pointed.contains(&slot) || has(slot) {
        return None;
    }
    let others: Vec<String> = (holder.pointed.iter().filter(|n| has(**n)).take(5))
        .map(u64::to_string)
        .collect();
    let why = match slot_most(listed, slot) {
        Some(_) => "what is there now stands at a point of this one that is no place for things",
        None => "this one has no point for it",
    };
    Some(format!(
        "others of its kind have this place, {why}; next: {}put it somewhere else",
        match others.is_empty() {
            true => String::new(),
            false => format!("name a place it has ({}), or ", others.join(", ")),
        }
    ))
}

/// Whether slot `slot` of `into` has room for a thing of `kind` ([`replica::tree::Rules::room_in`]), each scaled as it is
/// placed: `thing`, or one about to be made. Each one's sizes are its entry's: the one it borrows, else its kind's, else a
/// creator's definition in the tree. Asked as a thing is put, so one that stands there already stays, and can be taken out.
fn room_there(
    view: &View,
    rules: &replica::tree::Rules,
    (thing, kind): (Option<Id>, &Name),
    into: Id,
    slot: u64,
) -> R<()> {
    let Some(holder) = view
        .kind(into)
        .and_then(|of| sizes(view, rules, Some(into), &of))
    else {
        return Ok(());
    };
    if !holder.places.contains_key(&slot) {
        return Ok(());
    }
    let size = sizes(view, rules, thing, kind).and_then(|s| s.thing);
    replica::tree::Rules::room_in(&holder, size, slot)
}

/// The sizes of a thing of `kind`, as [`room_there`] reads them: `node`, or one about to be made.
fn sizes(
    view: &View,
    rules: &replica::tree::Rules,
    node: Option<Id>,
    kind: &Name,
) -> Option<replica::tree::Sizes> {
    let entry = match node.and_then(|n| view.field(n, F_ENTRY)) {
        Some(Value::Text(t)) => t,
        _ => kind.clone(),
    };
    let sizes = match rules.sizes.get(plain(entry.as_str())) {
        Some(s) => s.clone(),
        None => {
            let own = replica::kinds::defined::defined_named(view.tree, kind.as_str())?;
            replica::tree::Sizes::of(&own.entry)
        }
    };
    Some(match node.and_then(|n| view.field(n, F_SCALE)) {
        Some(Value::Uint(ppm)) => sizes.scaled(ppm),
        _ => sizes,
    })
}

/// Who asks for a put: how many hands its body has, and its Soul (the body, with none).
#[derive(Clone, Copy, Debug)]
pub struct Asks {
    pub hands: usize,
    pub soul: Id,
}

/// Whether the one who asks could pick `thing` up, once its hands are free: it is carried in the hand, in no more hands
/// than the body has, and is neither private to another nor kept from some.
fn can_take(view: &View, rules: &replica::tree::Rules, by: Asks, thing: Id) -> bool {
    let hands = rules.hands_of(view.tree, thing).map(usize::from);
    hands.is_some_and(|n| n <= by.hands)
        && view.audience(thing) == Audience::Everyone
        && replica::who_may::private_to(view.tree, thing, by.soul).is_none()
}

/// A thing on its way into a place and its kind; no thing for one about to be made.
type What<'a> = (Option<Id>, &'a Name);

/// Things that lie loose in one frame, each with its boxes there.
type Lying = Vec<(Id, Boxes<Solid>)>;

/// What lies loose on one thing ([`loose_on`]): for each thing that holds some of it, the nearest first, the way from the
/// frame of what it lies on to that thing's, and those it holds.
type Loose = Vec<(crate::ground::scene::Xform, Lying)>;

/// What lies loose about the places that one thing may go to. A thing with places is looked round once, the first time a
/// place of it is asked of ([`loose_on`]), however many of its places are asked of after that; what goes there is read
/// once too. So a choice among many slots, each with many places, costs one look round each thing that has them. Each
/// place asked of holds each thing there against each of its spots once, and no more than so many pairs of boxes
/// ([`Pairs`]).
///
/// It is asked of the world as it stood when it was made: one act's look, never kept past it.
pub struct Around<'a> {
    view: View<'a>,
    rules: &'a replica::tree::Rules,
    /// What goes there: the thing, none for one about to be made, and its kind.
    thing: Option<Id>,
    kind: Name,
    /// Its boxes ([`shape`]).
    own: OnceCell<BTreeMap<u64, Value>>,
    seen: RefCell<BTreeMap<Id, Rc<Loose>>>,
}

impl<'a> Around<'a> {
    fn of(view: View<'a>, rules: &'a replica::tree::Rules, (thing, kind): What) -> Around<'a> {
        Around {
            view,
            rules,
            thing,
            kind: kind.clone(),
            own: OnceCell::new(),
            seen: RefCell::default(),
        }
    }

    /// For `thing` on `tree` as it stands, for an act before anybody walks (`worldd`'s acts); none for no thing.
    pub fn thing(tree: &'a Tree, rules: &'a replica::tree::Rules, thing: Id) -> Option<Around<'a>> {
        let view = View { tree, out: &[] };
        let kind = view.kind(thing)?;
        Some(Around::of(view, rules, (Some(thing), &kind)))
    }

    /// [`takes_there`]: `None` when slot `slot` of `into` takes the thing.
    pub fn refused(&self, into: Id, slot: u64) -> Option<Refusal> {
        takes_there(&self.view, self.rules, self.thing?, into, slot).err()
    }

    /// Whether slot `slot` of `into` names places and a put finds none of them free: it holds as many things as it has
    /// places, wherever in it they stand, or all that are looked at are taken ([`crate::ground::scene::slot_spots`]).
    pub fn full(&self, into: Id, slot: u64) -> bool {
        use crate::ground::scene;
        let slots = self.view.read(into, scene::F_SLOTS);
        let Some(v) = slots.filter(|v| scene::slot_has_places(v, slot)) else {
            return false;
        };
        let free = self.free(into, slot);
        self.view.taken_in(into, slot).len() >= scene::slot_places(v, slot)
            || free.is_some_and(|(free, _)| free.is_empty())
    }

    /// [`Around::clear`]: `None` when nothing `by` could take away is in the way there now.
    pub fn blocked(&self, by: Asks, into: Id, slot: u64) -> Option<Refusal> {
        self.clear(by, into, slot).err()
    }

    /// The places of slot `slot` of `into` that nothing stands at, as the offsets from the slot's point, with the turn
    /// what goes there is given; the point itself of a slot that names none.
    fn free(&self, into: Id, slot: u64) -> Option<(Vec<Vec3>, Quat)> {
        use crate::ground::scene;
        let slots = self.view.read(into, scene::F_SLOTS)?;
        let taken = self.view.taken_in(into, slot);
        let (mut spots, turn) = scene::slot_spots(slots, slot)?;
        spots.retain(|o| !taken.iter().any(|t| scene::same_spot(*t, *o)));
        Some((spots, turn))
    }

    /// Where in slot `slot` of `into`, a slot of places, the thing goes now, as its own pose there: the first of its free
    /// places where nothing loose on `into` would stand in it, whoever could take that away ([`Around::met`]). Where
    /// something does at each, the first free one, which [`Around::clear`] then judges. None with none free. The one
    /// choice of a put, a make and the walk and the reach before them.
    fn spot(&self, into: Id, slot: u64) -> Option<(Vec3, Quat)> {
        let (spots, turn) = self.free(into, slot)?;
        let first = *spots.first()?;
        // One place alone is no choice.
        let clear = (spots.len() > 1).then(|| {
            let tree = self.view.tree;
            let point = crate::ground::scene::slot_point(tree, tree.handle(into)?, slot)?;
            let pairs = Pairs::default();
            let free = |at: Vec3| self.met(into, (at, turn), &pairs, &|_| true).is_none();
            spots.into_iter().find(|o| point.plus(*o).is_ok_and(free))
        });
        Some((clear.flatten().unwrap_or(first), turn))
    }

    /// Whether the spot of slot `slot` of `into` the thing goes to now is clear of what lies loose on `into`: refused
    /// `place-blocked` when the two would stand in each other ([`Around::in_the_way`]), naming what is there and what to
    /// do. Both the put and the make ask it once the slot is known to have a free place.
    fn clear(&self, by: Asks, into: Id, slot: u64) -> R<()> {
        let Some(there) = self.in_the_way(by, into, slot) else {
            return Ok(());
        };
        refuse(
            "place-blocked",
            format!(
                "{} lies on {} where slot {slot} puts a {}; next: take it away, then ask again",
                show(there),
                show(into),
                plain(self.kind.as_str())
            ),
        )
    }

    /// The thing resting loose on `into` that the thing would stand in at its spot in slot `slot` ([`Around::spot`],
    /// [`Around::met`]). None when the slot gives no point, or has no free place. Nor is one that `by` could not take away
    /// ([`can_take`]): the refusal would ask what cannot be done, and the place would stay shut for good.
    fn in_the_way(&self, by: Asks, into: Id, slot: u64) -> Option<Id> {
        use crate::ground::scene;
        let tree = self.view.tree;
        let point = scene::slot_point(tree, tree.handle(into)?, slot)?;
        let places = scene::slot_has_places(self.view.read(into, scene::F_SLOTS)?, slot);
        let (offset, turn) = match places {
            true => self.spot(into, slot)?,
            false => (Vec3::ZERO, Quat::IDENTITY),
        };
        let at = point.plus(offset).ok()?;
        let could = |id: Id| can_take(&self.view, self.rules, by, id);
        self.met(into, (at, turn), &Pairs::default(), &could)
    }

    /// The first of what lies loose on `into` that `counts` and that the thing would stand in at `at` turned `turn` (in
    /// `into`'s frame): the two's boxes overlap by more than what only touches ([`crate::edit::safety::TOUCH`]).
    fn met(
        &self,
        into: Id,
        (at, turn): (Vec3, Quat),
        pairs: &Pairs,
        counts: &dyn Fn(Id) -> bool,
    ) -> Option<Id> {
        let read = || shape(&self.view, self.rules, self.thing, &self.kind);
        let own = self.own.get_or_init(read);
        self.loose(into).iter().find_map(|(x, things)| {
            let own = stood(own, x.point(at).ok()?, x.rot.then(turn).ok()?);
            let own = Boxes::solids(own)?;
            let through = |a: &Solid, b: &Solid| crate::edit::safety::through(a, b).is_some();
            things
                .iter()
                .find(|(id, theirs)| pairs.meet(&own, theirs, through) && counts(*id))
                .map(|(id, _)| *id)
        })
    }

    /// What lies loose on `into`, looked for the first time it is asked.
    fn loose(&self, into: Id) -> Rc<Loose> {
        let look = || Rc::new(loose_on(&self.view, self.rules, self.thing, into));
        Rc::clone(self.seen.borrow_mut().entry(into).or_insert_with(look))
    }
}

/// [`Around::spot`] on `tree` as it stands, for `thing`: its offset from the slot's point, µm.
pub(crate) fn spot_now(
    tree: &Tree,
    rules: &replica::tree::Rules,
    thing: Id,
    into: Id,
    slot: u64,
) -> Option<Vec3> {
    Around::thing(tree, rules, thing)?
        .spot(into, slot)
        .map(|(o, _)| o)
}

/// What rests loose on `into`, for `thing` to be compared with.
///
/// Only a thing in no slot, resting on `into` itself, is asked of. What the entry gives a place (a lid on its pot, a book
/// in its rest, the things of one shelf) stands where its author put it, and never bars another place. A thing with no
/// boxes and no size stated bars nothing.
fn loose_on(view: &View, rules: &replica::tree::Rules, thing: Option<Id>, into: Id) -> Loose {
    let tree = view.tree;
    let holder = tree.handle(into);
    let mut lies = Vec::new();
    let mut up = holder;
    while let (Some(holder), Some(frame)) = (holder, up) {
        let Some(n) = tree.node(frame) else { break };
        up = n.parent().and_then(|p| tree.handle(p));
        // What rests on it is a child of the nearest thing over it that holds things: itself, its room, the ground.
        let mut things = Vec::new();
        for c in tree.children(frame).unwrap_or(&[]) {
            let Some(other) = tree.node(*c) else { continue };
            let (id, Some(place)) = (other.id(), other.place()) else {
                continue;
            };
            let rests =
                matches!(place.support, Support::Surface { surface, .. } if surface == into);
            let loose = Some(Frame {
                node: n.id(),
                slot: None,
            });
            if !rests || Some(id) == thing || view.at(id) != loose {
                continue;
            }
            let theirs = boxes(
                view,
                rules,
                Some(id),
                other.kind(),
                place.position,
                place.orientation,
            );
            if let Some(theirs) = Boxes::solids(theirs) {
                things.push((id, theirs));
            }
        }
        if !things.is_empty()
            && let Ok(x) = crate::ground::scene::xform_to(tree, holder, frame)
        {
            lies.push((x, things));
        }
    }
    lies
}

/// The boxes of a thing of `kind` (`node`, or one about to be made) standing at `at` turned `turn` ([`shape`]).
pub(crate) fn boxes(
    view: &View,
    rules: &replica::tree::Rules,
    node: Option<Id>,
    kind: &Name,
    at: Vec3,
    turn: Quat,
) -> Vec<Solid> {
    stood(&shape(view, rules, node, kind), at, turn)
}

/// The boxes `shape` states, standing at `at` turned `turn`.
fn stood(shape: &BTreeMap<u64, Value>, at: Vec3, turn: Quat) -> Vec<Solid> {
    replica::kinds::solid::now(shape, at, turn).unwrap_or_default()
}

/// The field with the boxes of a thing of `kind` (`node`, or one about to be made): its own, else one box as large as its
/// entry says it is ([`sizes`]). None for what is no thing (a body), and for one that states neither. More boxes than
/// are compared one by one are the one round them ([`crate::compare::few`]).
fn shape(
    view: &View,
    rules: &replica::tree::Rules,
    node: Option<Id>,
    kind: &Name,
) -> BTreeMap<u64, Value> {
    #[cfg(test)]
    SHAPES.set(SHAPES.get() + 1);
    let of = rules.kinds.get(kind.as_str());
    if of.is_some_and(|k| k.owner != "thing") {
        return BTreeMap::new();
    }
    let own = match node {
        Some(n) => view.field(n, crate::ground::scene::F_SOLIDS),
        None => made_fields(view.tree, kind).remove(&crate::ground::scene::F_SOLIDS),
    };
    let rows = own.or_else(|| {
        let [w, h, d] = sizes(view, rules, node, kind)?.thing?;
        let row = [0, 0, w / 2, d / 2, 0, 0, h].map(|mm| u64::try_from(mm).ok().map(Value::Uint));
        let row = row.into_iter().collect::<Option<Vec<_>>>()?;
        Some(Value::Array(vec![Value::Array(row)]))
    });
    rows.and_then(crate::compare::few)
        .map(|v| (crate::ground::scene::F_SOLIDS, v))
        .into_iter()
        .collect()
}

#[cfg(test)]
thread_local! {
    /// How many things' boxes were read on this thread ([`shape`]).
    pub(crate) static SHAPES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// No kinds: a [`Cx`] given these asks no slot what it takes (a bench without a world's kinds).
#[cfg(test)]
pub(crate) static NO_RULES: replica::tree::Rules = replica::tree::Rules {
    kinds: BTreeMap::new(),
    souls: std::collections::BTreeSet::new(),
    audiences: BTreeMap::new(),
    plain: BTreeMap::new(),
    lends: BTreeMap::new(),
    sizes: BTreeMap::new(),
};

/// [`takes_there`] on `tree` as it stands, for an act before anybody walks (`worldd`'s acts): `None` when the place
/// takes the thing.
pub fn place_takes(
    tree: &Tree,
    rules: &replica::tree::Rules,
    thing: Id,
    into: Id,
    slot: u64,
) -> Option<Refusal> {
    takes_there(&View { tree, out: &[] }, rules, thing, into, slot).err()
}

/// [`Around::blocked`] of one place alone, for the same act.
pub fn place_blocked(
    tree: &Tree,
    rules: &replica::tree::Rules,
    by: Asks,
    thing: Id,
    into: Id,
    slot: u64,
) -> Option<Refusal> {
    Around::thing(tree, rules, thing)?.blocked(by, into, slot)
}

/// The fields a made thing starts with: a creator's kind's solids (N1's field 12, from its record's bounds), as the
/// creator's own place gives it (#3697 review). Such a thing is made only into a hand (into a slot is `kind.effects`
/// at define, since a made thing is not judged for what it would bury), so the set-down that puts it in the world
/// judges it and walkers then go round it; none for a boot kind, whose solids come from its geometry as today.
pub(crate) fn made_fields(tree: &Tree, kind: &Name) -> BTreeMap<u64, Value> {
    replica::kinds::defined::defined_named(tree, kind.as_str())
        .and_then(|d| replica::kinds::defined::solids_of(&d.entry))
        .map(|s| BTreeMap::from([(crate::ground::scene::F_SOLIDS, s)]))
        .unwrap_or_default()
}
