//! The floors of things laid along a line and walked above the ground (#11070, [`sim::decks`]) as a creator's edit makes
//! them: laid with the thing, in the same edit, and laid anew by every later edit that changes the line, the thing's
//! place, the ground or a water under it. So one undo takes a bridge and its floor back together, and no edit leaves a
//! floor where its thing no longer is.
//!
//! - **Whose floor.** The world's own is marked ([`F_LAID`]). A thing that brings solids or a floor of its own, as a
//!   building does ([`crate::buildsafe::with_buildings`]), and one that stood without a floor before, get none.
//! - **Not set by hand.** An edit that moves or reshapes the world's own floor is refused `deck.own-floor`: it follows the
//!   line. It may be taken away; then the thing is drawn and nothing more, as one without the word in its entry.
//! - **Brought by a file.** A marked floor placed into a thing that has one already takes that one's place: a copy's thing
//!   and its floor may come in two edits.
//! - **An edit that has nothing to do with one** is looked at no further than its own operations.
//!
//! The boxes of things that stand up along their line ([`sim::borders`], #11141: a hedge, a fence, a garden wall) are made
//! and kept in the same way, by the same edits. They are the thing's own field, marked on the thing itself, so it is moved
//! and taken away as any other; its boxes are not set by hand (`border.own-boxes`).
//!
//! And a thing that is a doorway by itself, a garden gate, has that doorway from the world, by the same edits
//! ([`gateways`]).

mod gateways;

use crate::engine::Engine;
use replica::apply::Replica;
use replica::edit::{self, Edit, Op, Ref, Refused, Spot, Unsafe, World};
use replica::effects::{Actor, Body, Cause, Change, ChangeRec, Effect, Header, Part, Refusal};
use replica::encode::{Name, Value};
use replica::ids::{Hash, Id, Minter};
use replica::kinds::defined;
use replica::kinds::sizes::Size;
use replica::kinds::ways::{Border, Deck};
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::rules::json::Value as Json;
use replica::time::Micros;
use replica::tree::{Handle, NodeRef, Rules, Tree};
use replica::world_model::{Audience, plain};
use sim::borders::F_OPENINGS;
use sim::decks::{F_LAID, Off, Unlaid, off};
use sim::edit::safety::{self, Guard, Known, Who};
use sim::ground::scene::{
    F_DOORWAYS, F_LINE, F_OPEN_DOOR_LINK, F_PLACE_OF, F_SOLIDS, F_SURFACES, FLOOR, xform_to,
};
use sim::links::Doors;
use sim::walk::town::Town;
use sim::walk::water::WALKER;
use skills::wear::Catalogue;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

/// Where a floor stands in its thing.
const ORIGIN: Spot = Spot {
    slot: None,
    position: Vec3::ZERO,
    orientation: Quat::IDENTITY,
    support: Support::None,
};

fn refused(op: Option<usize>, name: &'static str, detail: String) -> Refused {
    Refused { op, name, detail }
}

/// What an entry says of how its things stand up along their line, none for what is stepped over.
fn stands(entry: &Json) -> Result<Option<Border>, String> {
    Ok(Border::read(entry)?.filter(sim::borders::stops))
}

/// Whether an entry's things open and shut, as a gate does: its state has an `open`.
fn opens(entry: &Json) -> Result<Option<()>, String> {
    Ok(entry.get("state").and_then(|s| s.get("open")).map(|_| ()))
}

/// Whether an entry's things have a slot that admits a body: a place to sit or lie.
fn admits_body(entry: &Json) -> Result<Option<()>, String> {
    let slots = entry.get("slots").and_then(Json::obj).unwrap_or(&[]);
    let body = |s: &Json| s.get("admits").and_then(Json::str) == Some("body");
    Ok(slots.iter().any(|(_, s)| body(s)).then_some(()))
}

/// What the entry of a node's kind says, as `read` reads it ([`Deck::read`], [`stands`]): one of the world's own
/// `entries`, or a creator's, by its definition in `tree`.
pub fn of_kinds<'a, T: Copy + 'a>(
    entries: &'a Json,
    tree: &'a Tree,
    read: fn(&Json) -> Result<Option<T>, String>,
) -> impl Fn(&NodeRef<'_>) -> Option<T> + 'a {
    let creators: RefCell<BTreeMap<String, Option<T>>> = RefCell::default();
    move |n| {
        let kind = n.kind().as_str();
        if let Some(entry) = entries.get(import_eden::entry_name(kind, n.fields())) {
            return read(entry).ok().flatten();
        }
        let own = || {
            read(&defined::defined_named(tree, kind)?.entry)
                .ok()
                .flatten()
        };
        *(creators.borrow_mut().entry(kind.to_owned())).or_insert_with(own)
    }
}

/// The name a refusal gives the thing `id`: what its kind is called, and its id.
pub(crate) fn called(tree: &Tree, id: Id) -> String {
    let kind = tree.handle(id).and_then(|h| tree.node(h));
    let kind = kind.map(|n| plain(n.kind().as_str()).to_owned());
    let words = kind.as_deref().and_then(|k| k.split(':').next_back());
    format!(
        "the {} {}",
        words.unwrap_or("thing").replace('_', " "),
        replica::world_model::show(id)
    )
}

/// The world's own floors of the thing `id` in `tree`.
fn own_floors(tree: &Tree, id: Id) -> Vec<Id> {
    let kids = tree
        .handle(id)
        .and_then(|h| tree.children(h))
        .unwrap_or(&[]);
    let kids = kids.iter().filter_map(|h| tree.node(*h));
    kids.filter(own_floor).map(|n| n.id()).collect()
}

/// Whether a node is a floor of the world's own.
fn own_floor(n: &NodeRef<'_>) -> bool {
    plain(n.kind().as_str()) == FLOOR && n.fields().contains_key(&F_LAID)
}

/// What `op` sets boxes of the world's own of by hand, or marks as one that has them, if it does.
fn own_boxes(tree: &Tree, op: &Op) -> Option<String> {
    let (Op::Set { node, field, .. }
    | Op::Rows { node, field, .. }
    | Op::RowsOut { node, field, .. }) = op
    else {
        return None;
    };
    let Ref::Node(id) = node else {
        return (*field == F_LAID).then(|| "the thing laid here".to_owned());
    };
    let n = tree.handle(*id).and_then(|h| tree.node(h))?;
    let by_hand = match *field {
        F_SOLIDS => sim::borders::laid(&n),
        F_LAID => !own_floor(&n),
        _ => false,
    };
    by_hand.then(|| called(tree, *id))
}

/// Whether `batch` lays a thing that is walked along its line, or stands up along it, or changes where such a floor or
/// such boxes lie: the thing, the ground or a water. Read from its operations and from the nodes they name alone.
fn touches(batch: &Edit, entries: &Json, tree: &Tree, ground: Id) -> bool {
    let states = |entry: &Json| {
        matches!(Deck::read(entry), Ok(Some(_))) || matches!(stands(entry), Ok(Some(_)))
    };
    let has_word = |kind: &str, fields: &BTreeMap<u64, Value>| {
        if let Some(entry) = entries.get(import_eden::entry_name(kind, fields)) {
            return states(entry);
        }
        // One that this batch defines is read once the batch stands.
        let defines = |op: &Op| {
            matches!(op, Op::Place { kind: k, fields, .. }
                if defined::is_definition(k.as_str()) && defined::named(fields) == Some(kind))
        };
        batch.ops.iter().any(defines)
            || defined::defined_named(tree, kind).is_some_and(|d| states(&d.entry))
    };
    let lays = |op: &Op| match op {
        Op::Place { kind, fields, .. } => {
            fields.contains_key(&F_LAID)
                || (fields.contains_key(&F_LINE) && has_word(kind.as_str(), fields))
        }
        Op::Set {
            node: Ref::New(_),
            field,
            ..
        } => *field == F_LINE,
        _ => own_boxes(tree, op).is_some(),
    };
    // A water, a floor of the world's own or a thing that has one, or a thing with boxes of the world's own.
    let under_one = |r: &Ref| {
        let Ref::Node(id) = r else { return false };
        let n = tree.handle(*id).and_then(|h| tree.node(h));
        n.is_some_and(|n| {
            [F_PLACE_OF, F_LAID]
                .iter()
                .any(|f| n.fields().contains_key(f))
                || !own_floors(tree, *id).is_empty()
        })
    };
    let changes = |op: &Op| match op {
        Op::Place { fields, .. } => fields.contains_key(&F_PLACE_OF),
        Op::Set { node, field, .. }
        | Op::Rows { node, field, .. }
        | Op::RowsOut { node, field, .. } => {
            (sim::ground::shapes(*field) || *field == F_OPENINGS)
                && (*node == Ref::Node(ground) || under_one(node))
        }
        Op::Move { node, .. } | Op::Remove { node } => under_one(node),
        _ => false,
    };
    batch.ops.iter().any(lays) || (tree.ever_held(F_LAID) && batch.ops.iter().any(changes))
}

/// `batch` with the floors that the world lays along the lines of its things, and those it lays anew (the module's notes).
/// One with nothing of the kind is left as it is; one that the world's check refuses is left for that check.
pub fn with_decks(
    batch: &mut Edit,
    copy: &Replica,
    world: &World,
    (entries, ground): (&Json, Option<Id>),
) -> Result<(), Refused> {
    let tree = copy.tree();
    // A copy of one that a start left without boxes (#12015) is put down here for the first time: it has its own, and no
    // mark.
    for op in &mut batch.ops {
        if let Op::Place { kind, fields, .. } = op
            && !fields.contains_key(&F_LINE)
            && plain(kind.as_str()) != FLOOR
        {
            fields.remove(&F_LAID);
        }
    }
    if let Some(ground) = ground {
        gateways::with_gateways(batch, entries, tree, ground);
    }
    let Some(ground) = ground.filter(|g| touches(batch, entries, tree, *g)) else {
        return Ok(());
    };
    let pinned = |k: &&String| plain(k) == FLOOR;
    let Some(floor) = world.kinds.keys().find(pinned).and_then(|k| Name::new(k)) else {
        return Ok(());
    };
    // A floor of the world's own is no creator's to shape; one that a file brings takes the place of the one there.
    let mut out = BTreeSet::new();
    for (i, op) in batch.ops.iter().enumerate() {
        if let Some(what) = own_boxes(tree, op) {
            let why = format!(
                "the boxes of {what} are laid by the world along its line, and follow it; next: change the line, or take \
                 it away and lay it again"
            );
            return Err(refused(Some(i), "border.own-boxes", why));
        }
        match op {
            Op::Move {
                node: Ref::Node(id),
                ..
            }
            | Op::Set {
                node: Ref::Node(id),
                field: F_SURFACES | F_LAID,
                ..
            }
            | Op::Rows {
                node: Ref::Node(id),
                field: F_SURFACES,
                ..
            }
            | Op::RowsOut {
                node: Ref::Node(id),
                field: F_SURFACES,
                ..
            } => {
                let n = tree.handle(*id).and_then(|h| tree.node(h));
                if let Some(of) = n.filter(own_floor).and_then(|n| n.parent()) {
                    let why = format!(
                        "this floor is laid by the world along {}, and follows its line; next: change the line or the \
                         width of that, or take it away and lay it again",
                        called(tree, of)
                    );
                    return Err(refused(Some(i), "deck.own-floor", why));
                }
            }
            Op::Place {
                parent: Ref::Node(id),
                fields,
                ..
            } if fields.contains_key(&F_LAID) && !fields.contains_key(&F_LINE) => {
                out.extend(own_floors(tree, *id));
            }
            _ => {}
        }
    }
    let gone = |op: &Op| matches!(op, Op::Remove { node: Ref::Node(id) } if out.contains(id));
    if !batch.ops.iter().any(gone) {
        batch.ops.extend(out.iter().map(|id| Op::Remove {
            node: Ref::Node(*id),
        }));
    }
    // The batch as it would stand, on a copy.
    let Ok(planned) =
        edit::check(batch.clone(), copy, world).and_then(|c| sim::edit::plan(c, copy, None))
    else {
        return Ok(());
    };
    let planned = planned.only_where();
    let mut preview = copy.frozen();
    let mut minter = Minter::new(sim::edit::PROVISIONAL);
    let Ok(done) = sim::edit::commit(&mut preview, &mut minter, &planned, &[], 0) else {
        return Ok(());
    };
    let after = preview.tree();
    let names: BTreeMap<Id, u64> = done.names.iter().map(|(name, id)| (*id, *name)).collect();
    let placed = |name: u64| {
        let at = |op: &Op| matches!(op, Op::Place { name: n, .. } if *n == name);
        batch.ops.iter().position(at)
    };
    let own = |id: Id| names.get(&id).and_then(|name| placed(*name));
    // The operation that names the thing, if one does.
    let named = |id: Id| {
        let names_it = |op: &Op| match op {
            Op::Set { node, .. } | Op::Move { node, .. } => *node == Ref::Node(id),
            _ => false,
        };
        own(id).or_else(|| batch.ops.iter().position(names_it))
    };
    let brings = |thing: Id| {
        let n = after.handle(thing).and_then(|h| after.node(h));
        n.is_some_and(|n| n.fields().contains_key(&F_SOLIDS))
    };
    let mut next = batch
        .ops
        .iter()
        .filter_map(|op| match op {
            Op::Place { name, .. } | Op::Doorway { name, .. } | Op::Link { name, .. } => {
                Some(*name)
            }
            _ => None,
        })
        .max()
        .unwrap_or(0);
    let (mut adds, mut lies, mut boxed) = (Vec::new(), Vec::new(), Vec::new());
    for o in off(tree, after, ground, &of_kinds(entries, after, Deck::read)) {
        if o.floor.is_none() && brings(o.thing) {
            continue;
        }
        let laid = match o.laid {
            Ok(laid) => laid,
            Err(why) => return Err(unlaid(after, (o.thing, own(o.thing), named(o.thing)), &why)),
        };
        match o.floor.map(|id| (id, own(id))) {
            // One the batch brings: it is placed as it should lie.
            Some((_, Some(i))) => lies.push((i, laid)),
            Some((id, None)) => adds.push(Op::Set {
                node: Ref::Node(id),
                field: F_SURFACES,
                to: laid,
            }),
            None => {
                next += 1;
                adds.push(Op::Place {
                    name: next,
                    kind: floor.clone(),
                    parent: names
                        .get(&o.thing)
                        .map_or(Ref::Node(o.thing), |n| Ref::New(*n)),
                    at: ORIGIN,
                    audience: Audience::Everyone,
                    fields: BTreeMap::from([
                        (import_eden::F_LEVEL, Value::Uint(0)),
                        (F_SURFACES, laid),
                        (F_LAID, Value::Uint(1)),
                    ]),
                });
            }
        }
    }
    let stand = of_kinds(entries, after, stands);
    // The mark is the world's: a thing placed with it, of a kind that does not stand along its line, has none.
    let unmarked = |id: &&Id| {
        let n = after.handle(**id).and_then(|h| after.node(h));
        n.is_some_and(|n| {
            let has = |f| n.fields().contains_key(&f);
            has(F_LAID) && has(F_LINE) && stand(&n).is_none()
        })
    };
    let marked: Vec<usize> = names
        .keys()
        .filter(unmarked)
        .filter_map(|id| own(*id))
        .collect();
    for o in sim::borders::off(tree, after, ground, &stand) {
        let at = own(o.thing);
        let why = |why| unlaid(after, (o.thing, at, named(o.thing)), &why);
        let boxes = o.laid.map_err(why)?;
        match at {
            Some(i) => boxed.push((i, boxes)),
            None => adds.push(Op::Set {
                node: Ref::Node(o.thing),
                field: F_SOLIDS,
                to: boxes,
            }),
        }
    }
    for i in marked {
        if let Some(Op::Place { fields, .. }) = batch.ops.get_mut(i) {
            fields.remove(&F_LAID);
        }
    }
    for (i, boxes) in boxed {
        if let Some(Op::Place { fields, .. }) = batch.ops.get_mut(i) {
            fields.extend([(F_SOLIDS, boxes), (F_LAID, Value::Uint(1))]);
        }
    }
    for (i, surfaces) in lies {
        if let Some(Op::Place { at, fields, .. }) = batch.ops.get_mut(i) {
            *at = ORIGIN;
            fields.insert(F_SURFACES, surfaces);
        }
    }
    batch.ops.extend(adds);
    Ok(())
}

/// The refusal of an edit whose thing `thing` cannot be laid: by the operation that lays it, or that names it, or, where
/// none does, as what changes the ground under it.
fn unlaid(
    after: &Tree,
    (thing, laid, named): (Id, Option<usize>, Option<usize>),
    why: &Unlaid,
) -> Refused {
    let what = match laid {
        Some(_) => "the thing laid here".to_owned(),
        None => called(after, thing),
    };
    let (name, mut detail) = why.refusal(&what);
    if named.is_none() {
        detail =
            format!("this changes the ground or the water that {what} was laid over: {detail}");
    }
    refused(named, name, detail)
}

/// The floors of the world's own that `after` has off their lines and `before` had not, each with its thing, and the things
/// whose own boxes are off so, each twice: what an undo or a redo would leave so.
pub fn left_off(before: &Tree, after: &Tree, ground: Id, entries: &Json) -> Vec<[Id; 2]> {
    if !after.ever_held(F_LAID) {
        return Vec::new();
    }
    let decks = off(before, after, ground, &of_kinds(entries, after, Deck::read));
    let own = |o: Off| Some([o.thing, o.floor?]);
    let stand = of_kinds(entries, after, stands);
    let borders = sim::borders::off(before, after, ground, &stand);
    let laid = |o: &sim::borders::Off| {
        let n = after.handle(o.thing).and_then(|h| after.node(h));
        n.is_some_and(|n| sim::borders::laid(&n))
    };
    let borders = borders.into_iter().filter(laid);
    let all = decks.into_iter().filter_map(own);
    all.chain(borders.map(|o| [o.thing, o.thing])).collect()
}

/// What a world records at its start, before its clock runs: the geometry its things lack ([`Engine::starting_geometry`]),
/// what [`gateways::stand_in`] gives, and what [`stand_up`] does. The maps and the log both ask this, so they agree. Each
/// body is as wide as what its record says it wears, by the world's `catalogue` of bodies; one that says nothing known
/// counts as the widest. What the first of them finds is kept in `once` for the other.
pub fn at_start(
    engine: &Engine,
    (tree, header, now): (&Tree, &Header, Micros),
    catalogue: Option<&Catalogue>,
    once: &Once,
) -> Result<Vec<Effect>, Refusal> {
    let mut effects = engine.starting_geometry(tree, now)?;
    let first = first_boxes(tree, &effects);
    let bodies = crate::buildsafe::souls_in(tree, &engine.hand_rules().kinds);
    let size = |body: Id| {
        let n = tree.handle(body).and_then(|h| tree.node(h))?;
        Some(skills::wear::built(catalogue, n.fields()).ok()?.size)
    };
    let sizes: BTreeMap<Id, Size> = bodies
        .iter()
        .map(|w| (w.body, size(w.body).unwrap_or(Size::Giant)))
        .collect();
    let (entries, bodies) = (engine.place_entries(), (&bodies[..], &sizes));
    // The gates first: what stands in an opening is a way through it by the time the rest is judged.
    let (gates, after) = gateways::stand_in((tree, header, now), &entries, bodies);
    let tree = after.as_ref().unwrap_or(tree);
    let (laid, open) = stand_up((tree, header, now), &entries, bodies, first, once);
    without_boxes(&mut effects, &open);
    effects.extend(gates);
    effects.extend(laid);
    Ok(effects)
}

/// The things without boxes that `effects`, what a start writes, gives boxes, each with those (#12015).
fn first_boxes(tree: &Tree, effects: &[Effect]) -> Vec<(Id, Value)> {
    let changes = effects.iter().filter_map(|e| match &e.body {
        Body::Changes(changes) => Some(changes),
        _ => None,
    });
    let one = |c: &ChangeRec| match &c.change {
        Change::Set {
            node, field, to, ..
        } if *field == F_SOLIDS => {
            let n = tree.handle(*node).and_then(|h| tree.node(h))?;
            let bare = !n.fields().contains_key(&F_SOLIDS);
            let some = matches!(to, Value::Array(rows) if !rows.is_empty());
            (bare && some).then(|| (*node, to.clone()))
        }
        _ => None,
    };
    changes.flatten().filter_map(one).collect()
}

/// Takes the boxes of the things `open` out of `effects`.
fn without_boxes(effects: &mut Vec<Effect>, open: &BTreeSet<Id>) {
    if open.is_empty() {
        return;
    }
    effects.retain_mut(|e| {
        let Body::Changes(changes) = &mut e.body else {
            return true;
        };
        changes.retain(|c| {
            !matches!(&c.change, Change::Set { node, field, .. }
                if *field == F_SOLIDS && open.contains(node))
        });
        !changes.is_empty()
    });
}

/// What [`given_boxes`] found at a start, and the lines it says: looking costs seconds in a large world, and a start asks
/// twice, for its maps and for its log (#12015).
#[derive(Clone, Debug)]
pub struct Judged {
    /// The world it was found for: its header and how far its tree was; and what was asked.
    of: (Hash, u64, Vec<(Id, Value)>),
    given: Result<Given, String>,
    said: Vec<String>,
}

/// One start's [`Judged`], empty until it is asked for.
pub type Once = OnceLock<Judged>;

/// The Souls of a world as a start finds them, and the size of each body that is not of the usual one.
type Bodies<'a> = (&'a [Who], &'a BTreeMap<Id, Size>);

/// What tells the service manager that a start goes on (the binary's `progress`, #4013), which ends one that says nothing for
/// half a minute. Unset, as in a test, nobody is told.
pub static GOES_ON: OnceLock<fn()> = OnceLock::new();

fn goes_on() {
    if let Some(say) = GOES_ON.get() {
        say();
    }
}

/// The ground of a world as a start judges what it gives it: cut whole once, as the start itself cuts it, for each size of
/// body there is, and at each look only where that look changes it. A look that cuts both sides whole takes seconds in a
/// large world, for each size, and a start takes several.
struct Looks<'a> {
    of: (&'a Tree, &'a Header),
    town: Town,
    sizes: BTreeSet<Size>,
}

impl<'a> Looks<'a> {
    fn new(of: (&'a Tree, &'a Header), ground: Id, sizes: BTreeSet<Size>) -> Result<Self, String> {
        goes_on();
        // Nobody walks on it, so no door is asked of it.
        let doors = Doors::new(of.1.clone(), Rules::default(), of.0.next());
        let (tree, threads) = (of.0.frozen(), sim::ground::START_THREADS);
        let all = sizes.iter().copied();
        let (town, _) = Town::with_planner_classes_on(tree, ground, doors, threads, all)?;
        goes_on();
        Ok(Looks { of, town, sizes })
    }

    /// The guard of the world with `effects`, for each size of body.
    fn at(&self, effects: Vec<Effect>) -> Result<BTreeMap<Size, Guard>, String> {
        let (tree, header) = self.of;
        let part = part_of(tree, header, effects)?;
        let (known, sizes) = (Known::of(&self.town), self.sizes.iter().copied());
        // A start fans out, as the town's own build does; an edit's look, the same code, never.
        let look = || safety::guard_kept_classes(tree, header, &part, &known, sizes);
        let (one, mut all, _) = sim::pieces::spread(sim::ground::START_THREADS, look)?;
        all.insert(Size::Standard, one);
        goes_on();
        Ok(all)
    }
}

/// How many of the things it gives boxes each look of a start ([`stand_up`]) leaves open for each who is shut in
/// ([`leave_open`]): one, and one more where one ring stands in another. More only where those did not do, since who is
/// shut in may be a bed, which never walks away: it is not to keep every other one in the world open. The most looks,
/// too.
const LEFT_OPEN: [usize; 5] = [1, 1, 8, 64, 512];
/// The most boxes one start gives: they go into one record of the log, with whatever else that start writes.
const GIVEN_MOST: usize = 20_000;

/// What a start gives the things laid along a line before their kind stood up along it (#11141), written at `now`: their
/// boxes and the mark. The Souls `bodies` stand where they were when the world stopped, so the rule of a creator's edit
/// holds here too, for each at its own size ([`sim::edit::safety`]): nobody is left in a box, nor shut in. Where a Soul
/// would be, what it would be in, or shut in by ([`leave_open`]), stays as it was, walked through, until a start that
/// finds nobody there. One a gate stands in ([`gates`]), or that would shut in a house's door or a place to sit or lie
/// ([`homes`]), stays so until it has an opening. Each that does is marked ([`Given`]), which its creator is told by, and
/// said by its name in the world's log, never by a Soul's; and so is what cannot be looked at, which never holds up a
/// start. A start's maps are cut from the same answer before its clock runs, `now` 0: that says nothing.
///
/// `first` are the things laid along no line that this start gives the boxes of their entry for the first time (#12015):
/// a release gave their kind boxes since they were put down. The same rule holds for them, and one more, since nobody put
/// them there as a wall: ground that had a way out keeps it, whoever is there. Each that is to stay as it was, walked
/// through, is marked and said too, and given back beside the entries. Where it cannot be looked at, they all get them.
/// One left so is looked at again with the next others that get their first boxes, not at each start.
pub fn stand_up(
    (tree, header, now): (&Tree, &Header, Micros),
    entries: &Json,
    bodies: Bodies<'_>,
    first: Vec<(Id, Value)>,
    once: &Once,
) -> (Vec<Effect>, BTreeSet<Id>) {
    let mut stay: BTreeSet<Id> = first.iter().map(|f| f.0).collect();
    let of = (header.hash(), tree.next(), first);
    let look = || {
        let mut said = Vec::new();
        let given = given_boxes((tree, header), entries, bodies, of.2.clone(), &mut said);
        let of = of.clone();
        Judged { of, given, said }
    };
    let judged = once.get_or_init(look).clone();
    // The other asked about another world: this one is looked at by itself.
    let Judged {
        given,
        said: mut open,
        ..
    } = match judged.of == of {
        true => judged,
        false => look(),
    };
    let mut written = |([boxes, first], mut left): Given| {
        let mut out = standing(tree, &boxes, now)?;
        for (id, _) in first {
            stay.remove(&id);
            // One that an earlier start left without is marked no more.
            let n = tree.handle(id).and_then(|h| tree.node(h));
            if n.is_some_and(|n| sim::borders::held_back(n.fields())) {
                left.insert(id, 0);
            }
        }
        for (id, mark) in left {
            let was = tree.handle(id).and_then(|h| tree.node(h));
            let mark = Value::Uint(mark);
            if was.is_some_and(|n| n.fields().get(&F_LAID) != Some(&mark)) {
                out.push(set_by_world(tree, id, vec![(F_LAID, mark)], now)?);
            }
        }
        Ok::<_, Refusal>(out)
    };
    let effects = given.and_then(|g| written(g).map_err(|e| e.to_string()));
    let effects = effects.unwrap_or_else(|why| {
        open.push(format!(
            "what was laid along a line gets no boxes at this start, and what else has boxes for the first time gets \
             them unlooked at: {why}"
        ));
        stay.clear();
        Vec::new()
    });
    if now != 0 {
        open.iter().for_each(|l| eprintln!("worldd: {l}"));
    }
    (effects, stay)
}

/// The things a start gives boxes, with those, and the ones left open, each with its mark: somebody is in it
/// ([`sim::borders::OPEN`]), or a gate ([`sim::borders::GATED`]), or somebody's home ([`sim::borders::HOME`]), or ground
/// that nobody could come to or leave any more ([`sim::borders::SHUTS`]). Those given are two lists: what is laid along a
/// line, and what has boxes for the first time along none.
type Given = ([Vec<(Id, Value)>; 2], BTreeMap<Id, u64>);

/// How many looks of a start may find ground shut off: each leaves open whatever stands in the ways that it found.
const GROUND_LOOKS: usize = 6;

/// How far from a thing's line the middle of a gate still stands in it, mm, however thin the thing is; in a thicker one, as
/// far as its side. A chest beside a fence, or a gate between the ends of two, is further off.
const IN_IT: i64 = 200;

/// The things on the open ground itself that open and shut, and where each stands on the plan, mm.
fn gates(tree: &Tree, ground: Id, entries: &Json) -> Vec<(Id, [i64; 2])> {
    let kids = tree.handle(ground).and_then(|h| tree.children(h));
    let opens = of_kinds(entries, tree, opens);
    let one = |h: &Handle| {
        let n = tree.node(*h)?;
        let at = n.place()?.position;
        opens(&n).map(|()| (n.id(), [at.x / 1000, at.z / 1000]))
    };
    kids.unwrap_or(&[]).iter().filter_map(one).collect()
}

/// Somebody in each doorway with a door and in each thing with a place to sit or lie, by the door's and the thing's own
/// id: whom a start asks for besides the Souls there, since who lives there may be out. What is laid close before a door
/// is in its way as it is in a body's, by its own thickness and a body's room, however far its line is.
fn homes(tree: &Tree, entries: &Json) -> Vec<Who> {
    let admits_body = of_kinds(entries, tree, admits_body);
    let mut out = Vec::new();
    let mut left = vec![tree.root()];
    while let Some(h) = left.pop() {
        left.extend(tree.children(h).unwrap_or(&[]));
        let Some(n) = tree.node(h) else { continue };
        // A gate that is a doorway by itself is nobody's front door.
        let own = n.fields().contains_key(&F_DOORWAYS);
        let doorway = n.fields().get(&F_OPEN_DOOR_LINK).filter(|_| !own);
        let crossing = doorway.and_then(|v| replica::effects::read_id(v).ok());
        if crossing.is_none() && admits_body(&n).is_none() {
            continue;
        }
        let frame = Frame {
            node: n.id(),
            slot: crossing.is_none().then_some(0),
        };
        out.push(Who {
            soul: n.id(),
            body: n.id(),
            pose: Pose {
                frame,
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                support: Support::None,
            },
            has: WALKER,
            crossing,
            rise: None,
            held_at: None,
        });
    }
    out
}

/// What a start gives; in `open` a line for each thing that stays as it was.
fn given_boxes(
    (tree, header): (&Tree, &Header),
    entries: &Json,
    (bodies, sizes): Bodies<'_>,
    mut first: Vec<(Id, Value)>,
    open: &mut Vec<String>,
) -> Result<Given, String> {
    let mut left = BTreeMap::new();
    let Some(ground) = crate::buildsafe::ground_in(tree) else {
        return Ok(([Vec::new(), first], left));
    };
    let mut given = sim::borders::bare(tree, ground, &of_kinds(entries, tree, stands));
    let gates = match given.is_empty() {
        true => Vec::new(),
        false => gates(tree, ground, entries),
    };
    given.retain(|(id, boxes)| {
        let in_it = IN_IT.max(sim::borders::half_thick(boxes));
        let far = |p| sim::borders::how_far(tree, *id, p).unwrap_or(i64::MAX);
        let within = |g: &&(Id, [i64; 2])| far(g.1) <= in_it && !sim::borders::opened(tree, *id);
        let Some((gate, _)) = gates.iter().find(within) else {
            return true;
        };
        open.push(format!(
            "{} was laid before its kind stood in the way, and {} stands in it: it stays open until a start that finds \
             an opening made in it, or that one gone",
            called(tree, *id),
            called(tree, *gate)
        ));
        left.insert(*id, sim::borders::GATED);
        false
    });
    let more = |n: usize| format!("{n} more stay open until the next start");
    let wait = |n: usize| {
        format!(
            "{n} more stay as they were until a start that gives something else its kind's boxes for the first time"
        )
    };
    let mut boxes = 0;
    let fits = given.iter().take_while(|(_, rows)| {
        boxes += match rows {
            Value::Array(rows) => rows.len(),
            _ => 0,
        };
        boxes <= GIVEN_MOST
    });
    let rest = given.split_off(fits.count());
    if !rest.is_empty() {
        open.push(more(rest.len()));
    }
    // What an earlier start left without its boxes stays so while nothing else here gets any: nothing is looked at.
    let stays = |id: Id| {
        let n = tree.handle(id).and_then(|h| tree.node(h));
        n.is_some_and(|n| n.fields().get(&F_LAID) == Some(&Value::Uint(sim::borders::SHUTS)))
    };
    if given.is_empty() && first.iter().all(|f| stays(f.0)) {
        return Ok(([given, Vec::new()], left));
    }
    // Those at home are asked for as a body of the usual size: whether they are shut in, not what fills their place.
    // A bed that has its boxes for the first time is not asked: the ground beside it is another by its own boxes.
    let mut homes = homes(tree, entries);
    let new: BTreeSet<Id> = first.iter().map(|f| f.0).collect();
    homes.retain(|w| !new.contains(&w.soul));
    let home: BTreeSet<Id> = homes.iter().map(|w| w.soul).collect();
    let mut by_size: BTreeMap<Size, Vec<Who>> = BTreeMap::from([(Size::Standard, homes)]);
    for w in bodies {
        let size = sizes.get(&w.body).copied().unwrap_or(Size::Standard);
        by_size.entry(size).or_default().push(w.clone());
    }
    let sizes = by_size.keys().copied().collect();
    let looks = Looks::new((tree, header), ground, sizes)?;
    let mut ground_looks = GROUND_LOOKS;
    for most in LEFT_OPEN {
        let guards = loop {
            if given.is_empty() && first.is_empty() {
                return Ok(([given, first], left));
            }
            let mut effects = standing(tree, &given, 0).map_err(|e| e.to_string())?;
            for (id, boxes) in &first {
                let set = set_by_world(tree, *id, vec![(F_SOLIDS, boxes.clone())], 0);
                effects.push(set.map_err(|e| e.to_string())?);
            }
            let guards = looks.at(effects)?;
            let shut = match guards.get(&Size::Standard) {
                Some(guard) if !first.is_empty() => guard.shut_off(tree, ground, WALKER),
                _ => Vec::new(),
            };
            let mut out: BTreeMap<Id, Vec3> = BTreeMap::new();
            for s in &shut {
                let by = first.iter().filter(|f| s.by.contains(&f.0));
                by.for_each(|f| {
                    out.entry(f.0).or_insert(s.at);
                });
            }
            if out.is_empty() {
                // Said once, however often it is looked at from here on.
                for s in shut.iter().filter(|s| s.by.is_empty()) {
                    let why = format!(
                        "what has its kind's boxes for the first time shuts off the ground at {}, and none of it was \
                         found in the way there: they all get them",
                        shown(s.at)
                    );
                    if !open.contains(&why) {
                        open.push(why);
                    }
                }
                break guards;
            }
            if ground_looks == 0 {
                open.push(wait(first.len()));
                left.extend(first.drain(..).map(|f| (f.0, sim::borders::SHUTS)));
                continue;
            }
            ground_looks -= 1;
            first.retain(|f| !out.contains_key(&f.0));
            for (id, at) in out {
                open.push(format!(
                    "{} would have its kind's boxes for the first time, and would shut off the ground at {}: it stays \
                     as it was, walked through, until a Soul has taken it away from there",
                    called(tree, id),
                    shown(at)
                ));
                left.insert(id, sim::borders::SHUTS);
            }
        };
        let all: Vec<(Id, Value)> = given.iter().chain(&first).cloned().collect();
        // Each that stays open, with why: one with somebody's home in it and a Soul does for the home.
        let mut out: BTreeMap<Id, Option<Id>> = BTreeMap::new();
        for (size, guard) in &guards {
            let mut shut = guard.judge(by_size.get(size).map_or(&[][..], |b| b));
            // Whoever sits or lies in a thing, or holds it, is in no box's way for being there when that very thing has its
            // boxes for the first time.
            let its_own = |s: &Unsafe| s.thing.is_some_and(|u| first.iter().any(|f| f.0 == u.0));
            shut.retain(|s| s.name != edit::IN_USE || !(home.contains(&s.soul) || its_own(s)));
            for (id, soul) in leave_open((tree, ground), &all, (guard, *size), &shut, most) {
                let why = out.entry(id).or_default();
                *why = why.or(home.contains(&soul).then_some(soul));
            }
        }
        if out.is_empty() {
            return Ok(([given, first], left));
        }
        let along: BTreeSet<Id> = given.iter().map(|g| g.0).collect();
        given.retain(|(id, _)| !out.contains_key(id));
        first.retain(|(id, _)| !out.contains_key(id));
        for (id, at_home) in out {
            let (was, home, free) = match along.contains(&id) {
                true => (
                    "was laid before its kind stood in the way",
                    sim::borders::HOME,
                    "a start that finds an opening made in it",
                ),
                false => (
                    "would have its kind's boxes for the first time",
                    sim::borders::SHUTS,
                    "a Soul has taken it away from there",
                ),
            };
            let (mark, why) = match at_home {
                Some(what) => (
                    home,
                    format!(
                        "{} would be shut in: it stays open until {free}",
                        called(tree, what)
                    ),
                ),
                None => (
                    sim::borders::OPEN,
                    "somebody is in it: it stays open until a start that finds nobody there".into(),
                ),
            };
            open.push(format!("{} {was}, and {why}", called(tree, id)));
            left.insert(id, mark);
        }
    }
    if !given.is_empty() {
        open.push(more(given.len()));
    }
    if !first.is_empty() {
        open.push(wait(first.len()));
    }
    left.extend(first.iter().map(|f| (f.0, sim::borders::SHUTS)));
    Ok(([Vec::new(), Vec::new()], left))
}

/// Which of `given` are to stay open for each of `shut`, at most `most` for each, and whom each is for. For one who would
/// be left no way out: first one with a way out on one side of it and none on the other, since that is what shuts in, then
/// one that says no opening. For all, the nearest.
fn leave_open(
    (tree, ground): (&Tree, Id),
    given: &[(Id, Value)],
    (guard, size): (&Guard, Size),
    shut: &[Unsafe],
    most: usize,
) -> Vec<(Id, Id)> {
    if shut.is_empty() {
        return Vec::new();
    }
    let out = |[x, z]: [i64; 2]| guard.out_after(ground, Vec3::new(x * 1000, 0, z * 1000), WALKER);
    let parts = |(id, boxes): &&(Id, Value)| {
        let off = sim::borders::half_thick(boxes) + size.radius_mm() + sim::ground::CUT_ROOM;
        let differ = |two: [[i64; 2]; 2]| {
            let [a, b] = two.map(out);
            a.zip(b).is_some_and(|(a, b)| a != b)
        };
        let by = sim::borders::beside(tree, *id, off);
        by.into_iter().any(differ)
    };
    let parts: BTreeSet<Id> = given.iter().filter(parts).map(|g| g.0).collect();
    // How far one laid along no line is from a point: the nearest side of its boxes.
    let off = |id: Id, at: [i64; 2]| {
        let boxes = guard.stands()?.0.filter(|b| b.0 == id);
        boxes.map(|(_, b)| from_box(&b.ring, at)).min()
    };
    let mut stay = Vec::new();
    for s in shut {
        let at = stood(tree, ground, s);
        let cut = s.name == edit::CUTS_OFF;
        let mut near: Vec<Id> = given.iter().map(|g| g.0).collect();
        near.sort_by_cached_key(|id| {
            let far = sim::borders::how_far(tree, *id, at).or_else(|| off(*id, at));
            let far = far.unwrap_or(i64::MAX);
            let not_it = cut && !parts.contains(id);
            (not_it, cut && sim::borders::opened(tree, *id), far, *id)
        });
        stay.extend(near.into_iter().take(most).map(|id| (id, s.soul)));
    }
    stay
}

/// Where `at`, µm, is on the plan, as a world's log says it.
fn shown(at: Vec3) -> String {
    let [x, z] = [at.x, at.z].map(|v| v as f64 / 1e6);
    format!("({x:.1}, {z:.1}) m")
}

/// How far the point `at`, mm, is from the box whose corners are `ring`, µm: in mm, 0 within it.
fn from_box(ring: &[[i64; 2]; 4], at: [i64; 2]) -> i64 {
    let at = at.map(|v| v * 1000);
    if sim::ground::scene::within(ring, at, 0) {
        return 0;
    }
    let on = |[x, z]: [i64; 2]| Vec3::new(x, 0, z);
    let side = |k: usize| sim::spots::to_segment(on(at), on(ring[k]), on(ring[(k + 1) % 4]));
    (0..4).map(side).min().unwrap_or(i64::MAX) / 1000
}

/// Where on the plan of `ground` the one that `s` is about stands, mm.
fn stood(tree: &Tree, ground: Id, s: &Unsafe) -> [i64; 2] {
    let of = tree.handle(ground).zip(tree.handle(s.node));
    let at = of.and_then(|(g, n)| xform_to(tree, n, g).ok()?.point(s.at).ok());
    at.map_or([0, 0], |p| [p.x / 1000, p.z / 1000])
}

/// `effects` as the next part of the log of `tree`.
fn part_of(tree: &Tree, header: &Header, mut effects: Vec<Effect>) -> Result<Part, String> {
    for (k, e) in effects.iter_mut().enumerate() {
        e.envelope.sequence = tree.next() + k as u64;
    }
    Part::of_effects(header.hash().to_bytes(), effects).map_err(|e| e.to_string())
}

/// The world's own entries that give the things of `tree` their boxes, at `now`.
fn standing(tree: &Tree, given: &[(Id, Value)], now: Micros) -> Result<Vec<Effect>, Refusal> {
    let one = |(id, boxes): &(Id, Value)| {
        let to = vec![(F_SOLIDS, boxes.clone()), (F_LAID, Value::Uint(1))];
        set_by_world(tree, *id, to, now)
    };
    given.iter().map(one).collect()
}

/// The world's own entry that sets `fields` of node `id`, at `now`.
fn set_by_world(
    tree: &Tree,
    id: Id,
    fields: Vec<(u64, Value)>,
    now: Micros,
) -> Result<Effect, Refusal> {
    let set = |(field, to)| Change::Set {
        node: id,
        field,
        to,
        by: None,
    };
    let sets = fields.into_iter().map(set).collect();
    crate::carrier::entry(tree, id, sets, now, Cause::World, Actor::World)
}

#[cfg(test)]
mod tests;
