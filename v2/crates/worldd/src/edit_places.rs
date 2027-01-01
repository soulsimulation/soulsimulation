//! G1f: declared places prepared on the edit checker's copy. The clock only remaps minted ids and applies deltas.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use replica::apply::Replica;
use replica::edit::{Op, Ref, Refused};
use replica::effects::{Body, Change};
use replica::ids::{Id, Minter};
use replica::pose::{Quat, Vec3};
use replica::rules::json::Value as Json;
use replica::tree::{Handle, Tree};
use replica::world_model::plain;
use sim::edit::Planned;
use sim::ground::scene::{F_SURFACES, FLOOR};
use sim::ground::stands::{Deck, Floors, deck_among, deck_under};
use sim::slots::{PlaceAt, Slots};

/// #7820 A4: a god edit that places or moves a seat whose stand point lies in a doorway's or a stair's clearance and
/// has no legal walk endpoint within reach of its final installed stand point.
pub const PLACE_IN_PASSAGE: &str = "edit.place-in-passage";

/// #8544: a god edit that covers a free place's stand point, or cuts it off from the open ground, so no Soul could walk
/// there to take the place (a notice on a game table's second player's stand point left that side to nobody).
pub const FREE_PLACE_BLOCKED: &str = "edit.free-place-blocked";

/// The shortest reach of a move that reaches a seat with the body ([`replica::moves::Effector::Body`]) in `library`, µm:
/// the actor-to-stand distance [`Projection::passages`] permits; the largest allowed reach when none does.
pub fn seat_reach(library: &[replica::moves::Move]) -> i64 {
    library
        .iter()
        .filter(|m| m.effector == replica::moves::Effector::Body)
        .map(|m| m.reach)
        .min()
        .unwrap_or(replica::moves::REACH_MOST)
}

/// Micrometres as metres to the centimetre.
pub(crate) fn metres(v: i64) -> String {
    let sign = if v < 0 { "-" } else { "" };
    let a = v.unsigned_abs();
    format!("{sign}{}.{:02}", a / 1_000_000, a % 1_000_000 / 10_000)
}

/// One affected thing: its places, each with its floor and its slot's boarding reach, its own boxes (E11d), the runs of
/// those that move with their cabins (N14), and what its trip's end sets back when it is a ride that flies a loop from
/// its stop (a balloon: its seats do not move, the thing does), and each of its places' line of holds (#7373) and that
/// line's grips (#7525).
type Delta = (
    Ref,
    Vec<(PlaceAt, Ref, i64)>,
    sim::slots::Footprint,
    Vec<sim::courses::rides::SeatRun>,
    Vec<(u64, replica::encode::Value)>,
    Vec<(u64, Vec<Vec3>, Vec<Vec3>)>,
);

/// Each affected thing's places, boxes and runs (N14: a god edit that moves a ride, or what it stands on, registers its
/// runs again and the world writes its courses again), and the refreshed boxes of each thing above an edited one (E11d:
/// a box placed, moved or removed under a seat's thing changes what a climb out of it may pass over).
///
/// And the free places near the edit (#8544): the planned guard, and each thing near the boxes it newly stands that the
/// edit does not itself register again, with its kind's plain name; [`Projection::check`] judges their stand points.
///
/// And, once their stand points are found on the ground the edit leaves ([`Projection::stands_after`]), the places that
/// have to be boarded and have no ground to board them from (#10384), and the things farther from it than a step (#11181).
///
/// And the course of its own that each boat or balloon has where the edit leaves it ([`courses`], #11169).
pub struct Projection(
    Vec<Delta>,
    Vec<(Id, sim::slots::Footprint)>,
    Option<Near>,
    Option<Boarded>,
    Vec<(Ref, Option<sim::courses::Course>)>,
);

/// What was found out about the ground the affected places are boarded from ([`Projection::stands_after`]).
#[derive(Default)]
struct Boarded {
    /// The places that have none in reach (#10384).
    none: BTreeSet<(Ref, u64)>,
    /// The things of which every place lies farther from its floor's edge than a step (#11181).
    apart: BTreeMap<Ref, Apart>,
}

/// A thing farther from the floor it is boarded from than a body steps (#11181), as a receipt says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Apart {
    /// Its kind in words.
    kind: String,
    /// The open gap, µm.
    gap: i64,
    /// Where on its floor it would lie right beside the edge, µm (x and z).
    to: [i64; 2],
}

/// What an edit or an undo tells its asker of the things it leaves in their places ([`Projection::install`]): the places
/// nobody can board ([`nobody_boards`]) and the things farther off than a step ([`far_to_board`]).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Filed {
    pub nobody: BTreeSet<(Id, u64)>,
    pub apart: BTreeMap<Id, Apart>,
}

/// The planned guard, and each thing near the edit with its kind in words (#8544).
type Near = (Arc<sim::edit::safety::Guard>, Vec<(Id, String)>);

/// The fields a thing's places are read by ([`declared`]), beside its pose: the entry it borrows, its own slots, its
/// outline and its size. A creator's edit that changes one has the thing's places read again, as a move of it has (#4932).
const PLACES_BY: [u64; 4] = [
    import_eden::F_ENTRY,
    import_eden::F_SLOTS,
    import_eden::F_OUTLINE,
    import_eden::F_SCALE,
];

fn is_floor(tree: &Tree, h: Handle) -> bool {
    let n = tree.node(h);
    n.is_some_and(|n| plain(n.kind().as_str()) == FLOOR)
}

fn subtree(tree: &Tree, id: Id, out: &mut BTreeSet<Id>) {
    let mut next: Vec<_> = tree.handle(id).into_iter().collect();
    while let Some(h) = next.pop() {
        if let Some(n) = tree.node(h) {
            out.insert(n.id());
        }
        next.extend(tree.children(h).unwrap_or(&[]).iter().copied());
    }
}

/// What the open ground holds and stands on a deck of one of `changed`, a floor or a thing that has one, before or after
/// the change (`trees`), with all it holds: its places are on that deck, though the deck is not above it in the tree
/// ([`sim::ground::stands`], #11484).
pub(crate) fn on_decks_of(
    trees: [&Tree; 2],
    ground: Option<Id>,
    changed: &BTreeSet<Id>,
) -> BTreeSet<Id> {
    let mut out = BTreeSet::new();
    let Some(ground) = ground else { return out };
    for tree in trees {
        let Some(g) = tree.handle(ground) else {
            continue;
        };
        let mut decks = BTreeSet::new();
        for h in changed.iter().filter_map(|id| tree.handle(*id)) {
            let kids = tree.children(h).unwrap_or(&[]).iter();
            let floors = kids.chain([&h]).filter(|f| is_floor(tree, **f));
            decks.extend(floors.filter_map(|f| Some(tree.node(*f)?.id())));
        }
        if decks.is_empty() {
            continue;
        }
        for c in tree.children(g).unwrap_or(&[]) {
            let Some(thing) = tree.node(*c).map(|n| n.id()) else {
                continue;
            };
            // Near one of them at all, before every other floor is asked.
            let near = decks.iter().copied();
            let stands = deck_among(tree, ground, thing, near).is_some()
                && deck_under(tree, ground, thing).is_some_and(|d| decks.contains(&d.floor));
            if stands {
                subtree(tree, thing, &mut out);
            }
        }
    }
    out
}

/// Point `at` of node `node`'s frame carried up `tree` to the floor or the open ground it is over, with the turn there, as
/// [`sim::walk::town::View::on_floor`] reads it from a town: a deck's floor for what the ground holds and stands on it.
pub(crate) fn on_floor(
    tree: &Tree,
    ground: Option<Id>,
    node: Id,
    at: Vec3,
) -> Option<(Id, Vec3, Quat)> {
    on_floor_with(tree, ground, (node, at), |thing| {
        deck_under(tree, ground?, thing)
    })
}

/// [`on_floor`] where `deck` says which deck a thing the ground holds stands on: a town that has read the land already
/// answers for less than the tree does ([`sim::walk::town::View::deck_under`]).
pub(crate) fn on_floor_with(
    tree: &Tree,
    ground: Option<Id>,
    (mut node, mut at): (Id, Vec3),
    deck: impl Fn(Id) -> Option<Deck>,
) -> Option<(Id, Vec3, Quat)> {
    let mut turn = Quat::IDENTITY;
    let mut below = None;
    for _ in 0..64 {
        let n = tree.node(tree.handle(node)?)?;
        if Some(node) == ground || plain(n.kind().as_str()) == FLOOR {
            let on_deck = below
                .and_then(&deck)
                .and_then(|d| d.carry(at, turn).map(|(p, t)| (d.floor, p, t)));
            return on_deck.or(Some((node, at, turn)));
        }
        let p = n.place()?;
        at = p.position.plus(p.orientation.rotate(at).ok()?).ok()?;
        turn = p.orientation.then(turn).ok()?;
        below = Some(node);
        node = n.parent()?;
    }
    None
}

/// A tree, and which deck a thing that its ground holds stands on: for whoever asks [`on_floor`] of many things of it.
pub(crate) struct Decks<'a> {
    tree: &'a Tree,
    ground: Option<Id>,
    deck: Box<dyn Fn(Id) -> Option<Deck> + 'a>,
}

impl<'a> Decks<'a> {
    /// By the tree alone: its floors are read once, by the first that needs them.
    pub(crate) fn of(tree: &'a Tree, ground: Option<Id>) -> Decks<'a> {
        let floors = std::cell::OnceCell::new();
        let deck = move |thing| {
            let read = || Floors::of(tree, ground?);
            floors.get_or_init(read).as_ref()?.under(thing)
        };
        Decks {
            tree,
            ground,
            deck: Box::new(deck),
        }
    }

    /// By the town `view` is of, which has the land and the floors read already: for a tick, where one thing moved.
    fn in_town(tree: &'a Tree, ground: Id, view: sim::walk::town::View<'a>) -> Decks<'a> {
        Decks {
            tree,
            ground: Some(ground),
            deck: Box::new(move |thing| view.deck_under(tree, thing)),
        }
    }

    pub(crate) fn on_floor(&self, node: Id, at: Vec3) -> Option<(Id, Vec3, Quat)> {
        on_floor_with(self.tree, self.ground, (node, at), &self.deck)
    }
}

/// The entry a thing of `kind` with `fields` reads its places from: the one it names in field 27 (a Mars seat borrows
/// `eden:chair`), else its kind's, so a moved seat keeps its places as start-up gave them, at its own slots. A
/// creator's kind (#6877), defined in `tree`, gives its record's, as start-up reads it ([`crate::places::register`]).
pub(crate) fn entry_of<'a>(
    tree: &Tree,
    entries: &'a Json,
    kind: &str,
    fields: &BTreeMap<u64, replica::encode::Value>,
) -> Option<std::borrow::Cow<'a, Json>> {
    use std::borrow::Cow;
    match entries.get(import_eden::entry_name(kind, fields)) {
        Some(entry) => Some(Cow::Borrowed(entry)),
        None => replica::kinds::defined::entry_named(tree, kind).map(Cow::Owned),
    }
}

/// Slot `slot` of `thing` in the thing's own axes, as the entry it reads its places from gives it: the point a body is
/// held at there, whether or not the thing itself lists one (#8827), and the one it gets on and off at. None for a slot
/// that holds no body.
pub fn point_of(tree: &Tree, entries: &Json, thing: Id, slot: u64) -> Option<sim::setdown::Given> {
    let (_, slots) = entry_and_slots(tree, entries, thing)?;
    slots
        .into_iter()
        .find(|s| s.slot == slot)
        .map(|s| sim::setdown::Given {
            at: s.at,
            stand: s.stand,
        })
}

/// What a thing's entry says of one of its slots that holds a body, in the thing's own axes.
pub(crate) struct Held {
    pub given: sim::setdown::Given,
    /// Each place of it: how far that is from the slot's point, and its turn.
    faces: Vec<(Vec3, i64)>,
}

impl Held {
    /// The way out of the place a body is held in, `at` from the slot's point, 1 m long: the slot's front
    /// ([`sim::slots::slot_front`]), or of several places in it that place's own.
    pub(crate) fn front(&self, at: Vec3) -> Option<Vec3> {
        let off = |p: Vec3| (p.x - at.x).abs() + (p.z - at.z).abs();
        let own = self.faces.iter().min_by_key(|(p, _)| off(*p))?;
        sim::slots::slot_front(own.1).ok()
    }
}

/// Slot `slot` of `thing` as its entry gives it ([`point_of`]), with the way out of each place in it.
pub(crate) fn held_of(tree: &Tree, entries: &Json, (thing, slot): (Id, u64)) -> Option<Held> {
    let (_, slots) = entry_and_slots(tree, entries, thing)?;
    let s = slots.into_iter().find(|s| s.slot == slot)?;
    let faces = if s.facings.is_empty() {
        vec![(Vec3::ZERO, s.yaw)]
    } else {
        let places = std::iter::once(Vec3::ZERO).chain(s.more);
        places.zip(s.facings).collect()
    };
    let given = sim::setdown::Given {
        at: s.at,
        stand: s.stand,
    };
    Some(Held { given, faces })
}

/// Whether the form `form` of an entry puts whoever asks for it into the place `slot`, which it names itself.
fn puts_into(form: &Json, slot: &str) -> bool {
    let puts = |e: &Json| {
        let is = |k: &str, v: &str| e.get(k).and_then(Json::str) == Some(v);
        is("change", "reparent") && is("what", "actor") && is("into", slot)
    };
    let effects = form.get("effects").and_then(Json::arr);
    effects.unwrap_or(&[]).iter().any(puts)
}

/// The place of `thing` that its form `form` names itself and puts whoever asks for it into, where the world gives nobody
/// that place unasked: who asks for this form asks for the place.
pub(crate) fn named_by(tree: &Tree, entries: &Json, thing: Id, form: &str) -> Option<u64> {
    let n = tree.node(tree.handle(thing)?)?;
    let entry = entry_of(tree, entries, n.kind().as_str(), n.fields())?;
    let form = entry.get("forms")?.get(form)?;
    let mut own = (1u64..).zip(entry.get("slots")?.obj()?);
    let by_name = |s: &Json| matches!(s.get("by_name"), Some(Json::Bool(true)));
    own.find(|(_, (slot, s))| by_name(s) && puts_into(form, slot))
        .map(|(n, _)| n)
}

/// How the place `slot` of a thing with this entry is asked for, and that it is free, in words: by the first of its forms
/// that puts whoever asks for it there, else by its name.
fn ask_for(entry: &Json, slot: &str) -> String {
    let forms = entry.get("forms").and_then(Json::obj).unwrap_or(&[]);
    let form = forms.iter().find(|(_, f)| puts_into(f, slot));
    match form {
        Some((form, _)) => format!("{slot} is free, and the act {form} takes it"),
        None => format!("{slot} is free, asked for by that name"),
    }
}

/// Place `place` of `thing` as [`ask_for`] says it, by the entry it reads its places from.
pub(crate) fn asked_by(tree: &Tree, entries: &Json, thing: Id, place: u64) -> Option<String> {
    let n = tree.node(tree.handle(thing)?)?;
    let entry = entry_of(tree, entries, n.kind().as_str(), n.fields())?;
    let own = entry.get("slots")?.obj()?;
    let (slot, _) = own.get(usize::try_from(place).ok()?.checked_sub(1)?)?;
    Some(ask_for(&entry, slot))
}

/// Tells the slots which places of `things` the world chooses for nobody (#10926): those whose entry says `by_name`, each
/// with how it is asked for.
pub(crate) fn set_by_name(
    slots: &mut Slots,
    tree: &Tree,
    entries: &Json,
    things: impl IntoIterator<Item = Id>,
) {
    for thing in things {
        let entry = (tree.handle(thing).and_then(|h| tree.node(h)))
            .and_then(|n| entry_of(tree, entries, n.kind().as_str(), n.fields()));
        let own = entry
            .as_deref()
            .and_then(|e| Some((e, e.get("slots")?.obj()?)));
        let Some((entry, own)) = own else { continue };
        let named = (1u64..)
            .zip(own)
            .filter(|(_, (_, s))| matches!(s.get("by_name"), Some(Json::Bool(true))));
        let all: Vec<_> = named
            .map(|(place, (slot, _))| (place, ask_for(entry, slot)))
            .collect();
        slots.set_by_name(thing, all);
    }
}

/// The entry `thing` reads its places from, and the slots of its that hold a body, in the thing's own axes.
pub(crate) fn entry_and_slots(
    tree: &Tree,
    entries: &Json,
    thing: Id,
) -> Option<(Json, Vec<import_eden::BodySlot>)> {
    let n = tree.node(tree.handle(thing)?)?;
    let (kind, fields) = (n.kind().as_str(), n.fields());
    let entry = entry_of(tree, entries, kind, fields)?.into_owned();
    let named = [(import_eden::entry_name(kind, fields).to_owned(), entry)];
    let slots = import_eden::body_slots_of(thing, kind, fields, &named);
    let [(_, entry)] = named;
    Some((entry, slots))
}

/// #9283: supply only a missing holds field. A saved list, even an empty one, can be an
/// intentional edit. Its origin cannot be inferred from the ladder's position.
pub fn holds_of(tree: &Tree, entries: &Json, link: Id) -> Option<Vec<Vec3>> {
    use replica::encode::Value;
    let (ty, ends, owner, _) = tree.link(link)?;
    if ty.as_str() != "eden:ladder" || owner != replica::world_model::End::First {
        return None;
    }
    let floor = tree.node(tree.handle(ends[0])?)?;
    let Value::Array(rows) = floor.fields().get(&sim::links::F_STAIRS)? else {
        return None;
    };
    let id = link.to_value();
    let mut rows = rows.iter().filter_map(|r| match r {
        Value::Array(row) if row.first() == Some(&id) => Some(row),
        _ => None,
    });
    let row = rows.next()?;
    if row.len() != 7 || rows.next().is_some() || row[1] != Value::Text(ty.clone()) {
        return None;
    }
    // The kind's links go from its level zero to another of its own levels.
    let upper = tree.node(tree.handle(ends[1])?)?;
    if floor.parent() != upper.parent()
        || floor.fields().get(&import_eden::F_LEVEL)? != &Value::Uint(0)
        || upper.fields().get(&import_eden::F_LEVEL)? != &row[2]
    {
        return None;
    }
    let thing = tree.node(tree.handle(floor.parent()?)?)?;
    let entry = entry_of(tree, entries, thing.kind().as_str(), thing.fields())?;
    missing_rungs(&entry, row)
}

fn missing_rungs(entry: &Json, row: &[replica::encode::Value]) -> Option<Vec<Vec3>> {
    use replica::encode::Value;
    let int = |v: &Value| match v {
        Value::Uint(n) => i64::try_from(*n).ok(),
        Value::Nint(n) => i64::try_from(*n).ok().map(|n| -1 - n),
        _ => None,
    };
    let [_, _, to, width, bottom, top, Value::Array(path)] = row else {
        return None;
    };
    let (width, bottom, top) = (int(width)?, int(bottom)?, int(top)?);
    let point = |v: &Value| {
        let Value::Array(p) = v else { return None };
        let [x, z] = p.as_slice() else { return None };
        Some([int(x)?, int(z)?])
    };
    let [a, b, c] = path.as_slice() else {
        return None;
    };
    let path = [point(a)?, point(b)?, point(c)?];
    let (_, ways, half) = import_eden::entry_ways(entry).ok()??;
    let mut matched = ways.ladders.iter().enumerate().filter(|(_, l)| {
        let [foot, face] = l.path(half);
        (l.width, l.bottom, l.top, [foot, foot, face]) == (width, bottom, top, path)
    });
    let (i, ladder) = matched.next()?;
    if matched.next().is_some() || ladder.holds.is_empty() {
        return None;
    }
    // The import assigns the upper level from all floors and ways together.
    let (_, stairs) = import_eden::way_rows(&ways, half, "thing");
    if stairs.get(ways.stairs.len() + i)?.get("to")? != &Json::Int(i128::from(int(to)?)) {
        return None;
    }
    let um = |[x, y, z]: [i64; 3]| Vec3::new(x * 1000, y * 1000, z * 1000);
    Some(ladder.holds.iter().copied().map(um).collect())
}

/// Each place's slot with its line of holds and its grips ([`declared`]).
type Lines = Vec<(u64, Vec<Vec3>, Vec<Vec3>)>;

/// The places `thing` (of `kind`, with `fields`) declares by `entry`, each where it is now on the floor above the
/// thing in `tree` (its point, its facing and that floor), with the thing's own boxes on that floor (E11d) and each
/// place's line of holds and grips. A place under no floor is left out. The one reading of a thing's pose into its
/// places: a creator's edit ([`Projection::prepare`]), their undo ([`Projection::of_undo`]) and an ordinary move
/// ([`follow`]) all ask it.
fn declared(
    on: &Decks<'_>,
    thing: Id,
    kind: &str,
    fields: &BTreeMap<u64, replica::encode::Value>,
    entry: &Json,
) -> (Vec<(PlaceAt, i64)>, sim::slots::Footprint, Lines) {
    let entry_kind = import_eden::entry_name(kind, fields);
    let slots = import_eden::body_slots_of(
        thing,
        kind,
        fields,
        &[(entry_kind.to_owned(), entry.clone())],
    );
    let (mut places, mut own, mut holds) = (Vec::new(), Vec::new(), Vec::new());
    for slot in slots {
        let Some((floor, point, facing)) = on.on_floor(thing, slot.at) else {
            continue;
        };
        if own.is_empty() {
            own = crate::places::footprint(on.tree, thing, floor);
        }
        holds.push((slot.slot, slot.holds.clone(), slot.grips.clone()));
        let place = PlaceAt {
            turns: slot.turns,
            yaw: slot.yaw,
            thing,
            place: replica::moves::Place {
                slot: slot.slot,
                height: slot.at.y.max(0),
                stand: [slot.stand.x - slot.at.x, slot.stand.z - slot.at.z],
            },
            point,
            facing,
            floor,
            more: slot.more,
        };
        places.push((place, slot.board));
    }
    (places, own, holds)
}

/// The places of `thing` as it stands in `tree` ([`declared`]), each with its slot's boarding reach; none for one not
/// there or with none.
pub(crate) fn places_of(on: &Decks<'_>, thing: Id, entries: &Json) -> Vec<(PlaceAt, i64)> {
    let tree = on.tree;
    let Some(n) = tree.handle(thing).and_then(|h| tree.node(h)) else {
        return Vec::new();
    };
    let (kind, fields) = (n.kind().as_str(), n.fields());
    let entry = entry_of(tree, entries, kind, fields);
    entry.map_or_else(Vec::new, |entry| {
        declared(on, thing, kind, fields, entry.as_ref()).0
    })
}

/// Whether `thing` rests under a floor in `tree` (`true`) or is carried (`false`): it, or a node between it and the floor
/// it is over, is in a slot with no point (`sim::ground::scene::carried`: a hand's, a crew's frame's). A thing in a slot
/// that has a point (on a shelf, parked in a stand, seated in an assembly) rests there with what holds it (#8726), as
/// start-up and a creator's edit read it. `None` under no floor.
fn rests(tree: &Tree, ground: Id, mut node: Id) -> Option<bool> {
    for _ in 0..64 {
        let h = tree.handle(node)?;
        let n = tree.node(h)?;
        if node == ground || plain(n.kind().as_str()) == FLOOR {
            return Some(true);
        }
        // #4932: one that is driven has its riders in its places all along.
        if sim::ground::scene::carried(tree, h) && !sim::ground::scene::under_way(n.fields()) {
            return Some(false);
        }
        n.place()?;
        node = n.parent()?;
    }
    None
}

/// #8726: takes back the places of every thing carried in `tree` as the world opens, as the move that took it up did
/// while the world ran, so a world opened again offers the same places.
pub fn withhold_carried(slots: &mut Slots, tree: &Tree, ground: Id) {
    let things: BTreeSet<Id> = slots.every_place().map(|p| p.thing).collect();
    for thing in things {
        slots.withhold(thing, rests(tree, ground, thing) == Some(false));
    }
}

/// The places of things moved by ordinary acts follow them (#8385): each of `moved` that has places registered and
/// now rests under a floor in `tree` (the live tree, after the commit that set it down) has them registered again
/// from its pose there, read and installed as a creator's move of it is ([`Projection::prepare`] and
/// [`Projection::install`]: [`declared`], then each stand point moved where a body can stand,
/// `places::stand_clear`), with its own boxes and its lines of holds. So a sit, a rise, a join and a walk to it use
/// the floor, point and facing it has now, never where it stood before.
///
/// What rests on a moved thing moved with it, so each node under one of `moved` is asked too.
///
/// #8726: a thing carried (in a hand, on a crew's frame) offers no place until it is set down ([`Slots::withhold`]).
/// One a body is on its way into or out of, or climbs down, is left as it is and read again by a later call, moved
/// again or not ([`Slots::read_again`]). Left as they are too: one that moves on a course or whose seats run with
/// their cabin (a creator's edit registers its runs; [`Slots::follow`] passes both over), and one whose entry now
/// places none of its slots under a floor. Returns the things registered again.
///
/// The things in `filed` are those whose places this tick's edit or undo filed: what it moves, and all that rests on
/// it. Each place of theirs that rests where it was filed keeps its stand point: that was found off the clock
/// ([`Projection::stands_after`]), and looking again for each would hold the world (#10384: 200 chairs in one building
/// held it for up to 1.7 s).
pub fn follow(
    slots: &mut Slots,
    town: &mut sim::walk::town::Town,
    c: &sim::controller::Controller,
    tree: &Tree,
    entries: &Json,
    (moved, filed): (&BTreeSet<Id>, &BTreeSet<Id>),
) -> BTreeSet<Id> {
    // What rests on a moved thing moved with it: every node under each, with its own places.
    let mut all: BTreeSet<Id> = slots.read_again(c).into_iter().collect();
    for &node in moved {
        subtree(tree, node, &mut all);
    }
    // And what stands on a deck of one of them, though the ground holds it (#11484). Most have none.
    let of = |floor: Id| tree.node(tree.handle(floor)?)?.parent();
    let on_moved = |p: &&PlaceAt| of(p.floor).is_some_and(|thing| moved.contains(&thing));
    let decked = |id: &Id| {
        let kids = tree.handle(*id).and_then(|h| tree.children(h));
        kids.unwrap_or(&[]).iter().any(|f| is_floor(tree, *f))
    };
    if moved.iter().any(decked) {
        all.extend(slots.every_place().filter(on_moved).map(|p| p.thing));
    }
    let mut boxes = crate::places::Boxes::default();
    let done = read_where_they_rest(slots, town, c, tree, entries, (all, filed), &mut boxes);
    slots.followed(|thing| !on_its_way(tree, thing));
    done
}

/// Whether `thing` is on its way as `tree` has it (#4932): one that is put down is, until that is written.
fn on_its_way(tree: &Tree, thing: Id) -> bool {
    let n = tree.handle(thing).and_then(|h| tree.node(h));
    n.is_some_and(|n| sim::ground::scene::under_way(n.fields()))
}

/// Each of `things` that has places and rests under a floor has them registered again where it rests, those of one in
/// `edited` with the stand points they were filed with ([`follow`]). Returns those registered again.
fn read_where_they_rest(
    slots: &mut Slots,
    town: &mut sim::walk::town::Town,
    c: &sim::controller::Controller,
    tree: &Tree,
    entries: &Json,
    (things, edited): (BTreeSet<Id>, &BTreeSet<Id>),
    boxes: &mut crate::places::Boxes,
) -> BTreeSet<Id> {
    let mut done = BTreeSet::new();
    for thing in things {
        // One that is put down is read where it stands then, once that is written.
        if slots.place(thing).is_none() || slots.is_put_down(thing) && on_its_way(tree, thing) {
            continue;
        }
        let rests = rests(tree, town.ground, thing);
        slots.withhold(thing, rests == Some(false));
        if rests != Some(true) {
            continue;
        }
        if slots.climbing_on(c, thing).is_some() {
            slots.moved_in_use(thing);
            continue;
        }
        let Some(n) = tree.handle(thing).and_then(|h| tree.node(h)) else {
            continue;
        };
        let (kind, fields) = (n.kind().as_str(), n.fields());
        let (mut places, mut own, holds, past) = {
            let on = Decks::in_town(tree, town.ground, town.view());
            let (places, own, holds) = entry_of(tree, entries, kind, fields)
                .map(|e| declared(&on, thing, kind, fields, e.as_ref()))
                .unwrap_or_default();
            let past = given_no_more(slots, &on, (thing, fields), &places);
            (places, own, holds, past)
        };
        places.retain(|(p, _)| past.iter().all(|q| q.place.slot != p.place.slot));
        places.extend(past.iter().map(|p| (p.clone(), 0)));
        let Some(floor) = places.first().map(|(p, _)| p.floor) else {
            // It gives none, and whoever it kept one for has left it.
            if slots.keeping(thing) && slots.replace(thing, Vec::new()).is_ok() {
                done.insert(thing);
            }
            continue;
        };
        if own.is_empty() && !past.is_empty() {
            own = crate::places::footprint(tree, thing, floor);
        }
        let on = town.ground;
        // #11169: a boat just put down lies by ground its places were never taken from: it is looked for as a start does.
        let at = places.first().map(|(p, _)| p.point);
        let mut floors = at
            .filter(|_| floor == on && slots.is_put_down(thing))
            .map(|at| crate::places::floors_near(town, thing, at));
        let view = town.view();
        let mut unboarded = Vec::new();
        for (p, reach) in &mut places {
            // #10384: one with a boarding reach, or of a thing this tick's edit filed, that rests where it was filed keeps
            // the ground it is taken from, or that there is none: that was looked for off the clock
            // ([`Projection::stands_after`]) or at the start.
            let filed = slots.place_in(thing, p.place.slot).filter(|was| {
                (was.floor, was.point, was.facing, was.yaw) == (p.floor, p.point, p.facing, p.yaw)
            });
            if (*reach > 0 || edited.contains(&thing))
                && let Some(was) = filed
            {
                if slots.no_ground(thing, p.place.slot) {
                    unboarded.push(p.place.slot);
                }
                *p = was.clone();
                continue;
            }
            if let Some(floors) = floors.as_mut().filter(|_| *reach > 0) {
                if !crate::places::file(&view, on, p, *reach, (&mut *boxes, Some(floors))) {
                    unboarded.push(p.place.slot);
                }
                continue;
            }
            let floor_y = p.point.y - p.place.height;
            crate::places::stand_clear(&view, on, p, floor_y, boxes);
        }
        if !slots.follow(thing, places.into_iter().map(|(p, _)| p).collect()) {
            continue;
        }
        for slot in unboarded {
            slots.set_ground(thing, slot, false);
        }
        for p in past {
            slots.keeps(thing, p.place.slot);
            eprintln!(
                "worldd: {} gives its place {} no more: it goes with the thing until whoever is in it leaves it",
                replica::world_model::show(thing),
                p.place.slot
            );
        }
        slots.footprint(thing, own);
        for (slot, line, grips) in holds {
            slots.set_holds(thing, slot, line);
            slots.set_grips(thing, slot, grips);
        }
        done.insert(thing);
    }
    done
}

/// The places of `thing` that bodies are settled in and `given`, what its entry gives now, has no more: each where the
/// thing's own slot of that number is (with none, over the thing's middle), so whoever is in it gets off beside the
/// thing, and is neither kept there nor put where it stood before (#4932). No edit brings this about, since none changes
/// a place somebody is in ([`Projection::check`]).
fn given_no_more(
    slots: &Slots,
    on: &Decks<'_>,
    (thing, fields): (Id, &BTreeMap<u64, replica::encode::Value>),
    given: &[(PlaceAt, i64)],
) -> Vec<PlaceAt> {
    let has = |slot, k| {
        let its = given.iter().find(|(p, _)| p.place.slot == slot);
        its.is_some_and(|(p, _)| k < p.most())
    };
    let past = slots.settled_on(thing).into_iter();
    let past: BTreeSet<u64> = past
        .filter(|&(slot, k)| !has(slot, k))
        .map(|(slot, _)| slot)
        .collect();
    let now = |slot| {
        let was = slots.place_in(thing, slot)?;
        let own = import_eden::slot_point(fields, slot);
        let at = own.unwrap_or(Vec3::new(0, was.place.height, 0));
        let (floor, point, facing) = on.on_floor(thing, at)?;
        Some(PlaceAt {
            point,
            facing,
            floor,
            ..was.clone()
        })
    };
    past.into_iter().filter_map(now).collect()
}

/// #8871: how many walk map lookups ([`crate::places::ground_looked`]) judging places may make in one tick, a place
/// read again whole counting one for each of its places. A place without ground costs one for each body size the world
/// has a walk map for, one with ground most often one. #8852: looking round a place whose step something stands across
/// costs one more for each body size, and so does reading a building's boxes the first time since it changed, so the
/// tick's last place may go past this by twice the sizes and one. A lookup that finds no
/// ground is the dearest: 0.1 ms in a small test world, up to 0.25 ms in Eden 2026 (release build, a shared machine), so
/// this keeps a tick's judging near 4 ms whatever it finds. What is left waits for the next tick, in the order it came ([`GroundDue`]).
pub const GROUND_LOOKS: u32 = 16;

/// #9009: how many walk map lookups judging the places this tick's intents ask for ([`judge_ground`]'s `asked`) may
/// make in one tick, a read again whole counted as there ([`READ_AGAIN_LOOKS`]). What they cost is spent from the
/// tick's lookups too: a tick whose asked places spend [`GROUND_LOOKS`] or more judges only the queue's first place
/// besides (#9046: whatever it costs, so asking every tick never holds the queue still). Each place asked for costs one lookup for each body size at most (5 in Eden), so a burst of intents at a world's start judges a
/// few places a tick, about 8 ms of lookups in Eden at most, never the whole queue; the last judged may go past it by
/// its own looks. A place asked for past it waits its turn and is refused [`sim::slots::PLACE_JUDGING`] by name until
/// judged.
pub const ASKED_LOOKS: u32 = 32;

/// #8871: what reading a thing's places again whole costs against [`GROUND_LOOKS`], beside one lookup for each of its
/// places: the thing's entry is read again, and each stand point stepped clear. Sized from the
/// Eden 2026 measure (`ground_tests::eden_judging_cost_a_tick`). A read again that the tick cannot pay for waits at the
/// front for the next tick, which begins with it.
pub const READ_AGAIN_LOOKS: u32 = 8;

/// #8871: the places still to be judged where somebody can stand at them ([`judge_ground`]), each once, in the order
/// they came. The clock keeps it from tick to tick; it is never stored, as a start puts every place in it again. A place
/// that waits keeps the last answer.
#[derive(Debug, Default)]
pub struct GroundDue {
    /// The places by their turn: the lowest is next.
    order: BTreeMap<i64, (Id, u64)>,
    due: BTreeMap<(Id, u64), (i64, Due)>,
    /// The turn the next at the back, and the last at the front, take.
    back: i64,
    front: i64,
    /// The tick the looks [`GroundDue::left`] are for, and how many it has left.
    tick: Option<i64>,
    looks: u32,
    spent: u32,
    /// #9009: the lookups this tick's asked places made, against [`ASKED_LOOKS`].
    asked: u32,
    /// #9046: whether the tick's turn of the queue has judged a place: its first is judged whatever the places asked
    /// for spent before it (a read again whole included), so the queue moves on every tick that has lookups.
    turned: bool,
    /// #8852: the buildings' boxes places are judged by, each kept until its building changes.
    boxes: crate::places::Boxes,
}

/// Why a place is due.
#[derive(Clone, Copy, Debug)]
struct Due {
    /// Ground changed by it, its thing not moved or edited: where nobody can stand at it, or could not, its thing's
    /// places are read again whole first.
    by_cut: bool,
    /// Put in at the world's first tick: one with a boarding reach is judged as any.
    start: bool,
    /// Put at the front, with the place of its thing whose read again had it read: it is judged next, as it is, and
    /// never read again from there.
    front: bool,
    /// Ground by it was cut again while it waited at the front: once judged, it is due at the back for that.
    cut_after: bool,
}

impl GroundDue {
    /// `key` is due, at the back if it was not, with what it is due for now.
    /// One at the front keeps its turn and what it is due for, and a cut is remembered for after it.
    fn add(&mut self, key: (Id, u64), by_cut: bool, start: bool) {
        if let Some((_, d)) = self.due.get_mut(&key) {
            if d.front {
                d.cut_after |= by_cut;
            } else {
                d.by_cut = by_cut;
            }
            d.start |= start;
            return;
        }
        let turn = self.back;
        self.back += 1;
        self.order.insert(turn, key);
        let why = Due {
            by_cut,
            start,
            front: false,
            cut_after: false,
        };
        self.due.insert(key, (turn, why));
    }

    /// `key` is due next: a place of a thing just read again, judged with the one that had it read.
    fn first(&mut self, key: (Id, u64), start: bool) {
        let start = match self.due.remove(&key) {
            Some((turn, d)) => {
                self.order.remove(&turn);
                start || d.start
            }
            None => start,
        };
        let why = Due {
            by_cut: false,
            start,
            front: true,
            cut_after: false,
        };
        self.put_first(key, why);
    }

    /// `key` is due next, for `why`, and for nothing else.
    fn put_first(&mut self, key: (Id, u64), why: Due) {
        if let Some((turn, _)) = self.due.remove(&key) {
            self.order.remove(&turn);
        }
        self.front -= 1;
        self.order.insert(self.front, key);
        self.due.insert(key, (self.front, why));
    }

    fn next(&mut self) -> Option<((Id, u64), Due)> {
        let (_, key) = self.order.pop_first()?;
        Some((key, self.due.remove(&key)?.1))
    }

    /// #8933: whether a place of `thing` waits its turn.
    pub fn waits(&self, thing: Id) -> bool {
        self.due
            .range((thing, 0)..=(thing, u64::MAX))
            .next()
            .is_some()
    }

    /// #9009: the places of `thing` that wait their turn.
    fn waiting_of(&self, thing: Id) -> Vec<(Id, u64)> {
        let of = self.due.range((thing, 0)..=(thing, u64::MAX));
        of.map(|(k, _)| *k).collect()
    }

    /// #8933: takes out the place of one of `things` that waits and is not in `but` whose turn is first, before the
    /// turns of places not asked for. #9009: by turn, not by thing, so one asked for tick after tick past the tick's
    /// share is judged in its turn among them, never passed over for things that come back.
    fn take_of(
        &mut self,
        things: &BTreeSet<Id>,
        but: &BTreeSet<(Id, u64)>,
    ) -> Option<((Id, u64), Due)> {
        let (_, key) = things
            .iter()
            .flat_map(|t| self.due.range((*t, 0)..=(*t, u64::MAX)))
            .filter(|(k, _)| !but.contains(*k))
            .map(|(k, (turn, _))| (*turn, *k))
            .min()?;
        let (turn, why) = self.due.remove(&key)?;
        self.order.remove(&turn);
        Some((key, why))
    }

    /// Gives `tick` `looks` walk map lookups for judging, the first time it is asked for that tick; later calls of the
    /// same tick share what is left.
    pub fn at_tick(&mut self, tick: i64, looks: u32) {
        if self.tick != Some(tick) {
            (self.tick, self.looks, self.spent, self.asked, self.turned) =
                (Some(tick), looks, 0, 0, false);
        }
    }

    /// How many lookups this tick has left.
    pub fn left(&self) -> u32 {
        self.looks.saturating_sub(self.spent)
    }

    /// How many lookups this tick has made.
    #[cfg(test)]
    pub fn spent(&self) -> u32 {
        self.spent
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }
}

/// #8794: which places somebody can stand at to take them ([`crate::places::ground_at`]), told to `slots`
/// ([`Slots::set_ground`]): of every thing with `every` (the world's first tick), else of `things` (moved or edited
/// since) and of the places by ground the town cut again since the last call (`Town::take_recut`: where an obstacle
/// left and where it came to, whatever moved it), found by that ground ([`Slots::on_ground`]).
///
/// A place by changed ground that nobody can stand at, or could not before, or whose step from there something solid now
/// stands across (#8852), has its thing's places read again first, as a start reads them, so it is taken from wherever it
/// now can be; one that still has its ground costs its lookups alone. Clear ground to board a place from is looked for at
/// a start ([`crate::places::register`]) and where a creator's edit or an undo is checked
/// ([`Projection::stands_after`]), so one with a boarding reach keeps its stand point and is offered or not as it was,
/// until somebody can stand there. Nothing here is stored: a start works the same out from the same ground. Returns the
/// things registered again or no longer offered as they were.
///
/// #8871: the places are put in `due` and judged from it, in the order they came, until the tick's walk map lookups are
/// spent ([`GroundDue::at_tick`], [`GROUND_LOOKS`]); the last judged may go past it by its own looks, and a thing's
/// places read again whole cost [`READ_AGAIN_LOOKS`] more. The rest wait for the next call, keeping the last answer. A
/// place whose thing moves on a course or runs with its cabin is offered as its course offers it, with no look. Every
/// place is judged by the same rule; the bound only spreads the looks over ticks, in an order fixed by the world's own
/// changes, so a run from the same start, fed the same inputs at the same ticks, judges the same places at the same
/// ticks. A world opened again starts a new run: each place is offered, as if somebody could stand at it, until its turn
/// comes.
///
/// #8933: the places of the things in `asked` (those this tick's intents name) do not wait: they are judged first, by
/// the same rule, beyond the tick's lookups if need be, and what they cost is taken from what the tick has left.
///
/// #9009: up to [`ASKED_LOOKS`] a tick, the calls of one tick together. A place asked for past that waits its turn and
/// is marked so ([`Slots::set_judging`]): it is neither offered nor refused on its old answer, but refused
/// [`sim::slots::PLACE_JUDGING`] by name until it is judged, here or when its turn comes.
#[allow(clippy::too_many_arguments)]
pub fn judge_ground(
    slots: &mut Slots,
    town: &mut sim::walk::town::Town,
    c: &sim::controller::Controller,
    tree: &Tree,
    entries: &Json,
    things: &BTreeSet<Id>,
    every: bool,
    asked: &BTreeSet<Id>,
    due: &mut GroundDue,
) -> BTreeSet<Id> {
    let cut = town.take_recut();
    due.boxes.forget(&cut);
    if every {
        for p in slots.every_place() {
            due.add((p.thing, p.place.slot), false, true);
        }
    } else {
        for t in things {
            for p in slots.places_of(*t) {
                due.add((*t, p.place.slot), false, false);
            }
        }
        for key in slots.on_ground(town.ground, &cut) {
            due.add(key, !things.contains(&key.0), false);
        }
    }
    let mut out = BTreeSet::new();
    let mut read = BTreeSet::new();
    let mut spent = due.spent;
    let mut w = Judging {
        slots,
        town,
        c,
        tree,
        entries,
        due,
        read: &mut read,
        out: &mut out,
        spent: &mut spent,
    };
    // #8933: a place of a thing asked for this tick is judged now, by the same rule, whatever its turn and whatever
    // the tick has left: an answer about it never rests on a mark it waits to have judged again. Each once: one a cut
    // would put in again is judged as by that cut here.
    let mut once = BTreeSet::new();
    while !asked.is_empty() && w.due.asked < ASKED_LOOKS {
        let Some((key, why)) = w.due.take_of(asked, &once) else {
            break;
        };
        let before = *w.spent;
        once.insert(key);
        let why = Due {
            by_cut: why.by_cut || why.cut_after,
            front: false,
            cut_after: false,
            ..why
        };
        w.judge(key, why, false);
        w.due.asked = w.due.asked.saturating_add(w.spent.saturating_sub(before));
    }
    // #9009: what is asked for past the tick's share waits its turn, refused by name until judged.
    for t in asked {
        for (thing, slot) in w.due.waiting_of(*t) {
            if w.slots.set_judging(thing, slot, true) {
                w.out.insert(thing);
            }
        }
    }
    // #9046: the queue's first place of the tick is judged whatever was asked for before it, when the tick has
    // lookups at all: one asked for every tick never holds the queue still.
    while *w.spent < w.due.looks || (w.due.looks > 0 && !w.due.turned) {
        let Some((key, why)) = w.due.next() else {
            break;
        };
        // A cut while it waited at the front: due again at the back for that.
        if why.cut_after {
            w.due.add(key, true, false);
        }
        let first = !std::mem::replace(&mut w.due.turned, true);
        if !w.judge(key, why, !first) {
            break;
        }
    }
    due.spent = spent;
    out
}

/// What [`judge_ground`] judges with.
struct Judging<'a> {
    slots: &'a mut Slots,
    town: &'a mut sim::walk::town::Town,
    c: &'a sim::controller::Controller,
    tree: &'a Tree,
    entries: &'a Json,
    due: &'a mut GroundDue,
    /// The things read again whole in this call.
    read: &'a mut BTreeSet<Id>,
    out: &'a mut BTreeSet<Id>,
    spent: &'a mut u32,
}

impl Judging<'_> {
    /// Judges one place, due for `why`. With `bounded` (not the first of the tick's turn of the queue, #9046), a read
    /// again whole that the tick cannot pay for is put back at the front for the next tick, and this is `false`: the
    /// tick judges no more.
    fn judge(&mut self, (thing, slot): (Id, u64), why: Due, bounded: bool) -> bool {
        use crate::places::{Ground, ground_looked};
        let before = *self.spent;
        let Some(at) = self.slots.place_in(thing, slot).cloned() else {
            return true;
        };
        // #9009: judged now, so no longer refused for waiting.
        let marked = self.slots.judging(thing, slot);
        if marked {
            self.slots.set_judging(thing, slot, false);
            self.out.insert(thing);
        }
        // On a course: offered as its course offers it, never looked at.
        if self.slots.moves(thing) {
            if self.slots.set_ground(thing, slot, true) {
                self.out.insert(thing);
            }
            return true;
        }
        let (mut ground, n) = ground_looked(self.town, &at, &mut self.due.boxes);
        *self.spent = self.spent.saturating_add(n);
        if why.by_cut
            && !self.read.contains(&thing)
            && !self.slots.withheld(thing)
            && (self.slots.no_ground(thing, slot)
                || matches!(ground, Ground::Nothing | Ground::Beside))
            && !boards(self.tree, self.entries, thing, None)
        {
            let all: Vec<u64> = self.slots.places_of(thing).map(|p| p.place.slot).collect();
            let places = u32::try_from(all.len()).unwrap_or(u32::MAX);
            let cost = READ_AGAIN_LOOKS.saturating_add(places);
            // What the tick cannot pay for begins the next one, unless it is the first of the tick's turn of the queue
            // (#9046: whatever places asked for spent before it).
            if bounded && before.saturating_add(cost) > self.due.looks {
                let why = Due {
                    cut_after: false,
                    ..why
                };
                self.due.put_first((thing, slot), why);
                if marked {
                    self.slots.set_judging(thing, slot, true);
                }
                return false;
            }
            self.read.insert(thing);
            let again = read_where_they_rest(
                self.slots,
                self.town,
                self.c,
                self.tree,
                self.entries,
                (BTreeSet::from([thing]), &BTreeSet::new()),
                &mut self.due.boxes,
            );
            *self.spent = self.spent.saturating_add(cost);
            if again.contains(&thing) {
                self.out.insert(thing);
                for s in all.into_iter().rev().filter(|s| *s != slot) {
                    self.due.first((thing, s), why.start);
                }
                let Some(now) = self.slots.place_in(thing, slot).cloned() else {
                    return true;
                };
                // #8943: a place the read again left as it was has the ground just looked at for it, as the town is
                // the same; its looks are charged again, so the tick judges what it judged before.
                let (g, n) = if now == at {
                    (ground, n)
                } else {
                    ground_looked(self.town, &now, &mut self.due.boxes)
                };
                (ground, *self.spent) = (g, self.spent.saturating_add(n));
            }
        }
        let some = match ground {
            Ground::Found | Ground::Beside | Ground::Unknown => true,
            // Not looked at for a boarding: it stays as it was.
            Ground::Nothing if !why.start && boards(self.tree, self.entries, thing, Some(slot)) => {
                return true;
            }
            Ground::Nothing => false,
        };
        if self.slots.set_ground(thing, slot, some) {
            self.out.insert(thing);
        }
        true
    }
}

/// Whether `thing`'s place in `slot` (with none, any place of it) has a boarding reach by its entry (#8794).
fn boards(tree: &Tree, entries: &Json, thing: Id, slot: Option<u64>) -> bool {
    let Some(n) = tree.handle(thing).and_then(|h| tree.node(h)) else {
        return false;
    };
    let (kind, fields) = (n.kind().as_str(), n.fields());
    entry_of(tree, entries, kind, fields).is_some_and(|entry| {
        let named = import_eden::entry_name(kind, fields).to_owned();
        import_eden::body_slots_of(thing, kind, fields, &[(named, entry.into_owned())])
            .iter()
            .any(|s| s.board > 0 && slot.is_none_or(|n| n == s.slot))
    })
}

/// #11169: the places of `thing` (its entry's, [`declared`]) that somebody in them could step ashore from if it lay at
/// `here` on the open ground, turned as it is: by the search for the ground a place is taken from that a start makes
/// ([`crate::places::file`]). None of one that does not lie on the open ground itself.
pub fn ashore(
    town: &mut sim::walk::town::Town,
    tree: &Tree,
    entries: &Json,
    thing: Id,
    here: Vec3,
) -> BTreeSet<u64> {
    let ground = town.ground;
    let node = tree.handle(thing).and_then(|h| tree.node(h));
    let Some(was) = node
        .filter(|n| n.parent() == Some(ground))
        .and_then(|n| n.place())
        .map(|p| p.position)
    else {
        return BTreeSet::new();
    };
    let places = {
        let on = Decks::in_town(tree, ground, town.view());
        places_of(&on, thing, entries)
    };
    let mut floors = crate::places::floors_near(town, thing, here);
    let mut boxes = crate::places::Boxes::default();
    let view = town.view();
    let there = |v: Vec3| {
        Vec3::new(
            v.x + here.x - was.x,
            v.y + here.y - was.y,
            v.z + here.z - was.z,
        )
    };
    (places.into_iter())
        .filter(|(p, _)| p.floor == ground)
        .filter_map(|(mut p, reach)| {
            p.point = there(p.point);
            let with = (&mut boxes, Some(&mut floors));
            let found = crate::places::file(&view, ground, &mut p, reach, with);
            let stand = p.stand().ok().filter(|_| found)?;
            let stands = view.stand_near(ground, stand, 1, None).is_some();
            stands.then_some(p.place.slot)
        })
        .collect()
}

/// The course of its own that each of `things` has where it stands on the open ground `ground` of `tree`
/// ([`crate::courses::own_at`]), `None` for a boat on dry ground, and for one that an edit took off the open ground (into a
/// stand, onto a floor) with the course it had there; things of kinds that have none are left out. The ground's waters and
/// heights are read once, and only for a kind that has one.
fn courses(
    tree: &Tree,
    ground: Id,
    entries: &Json,
    things: impl IntoIterator<Item = Id>,
) -> Vec<(Id, Option<sim::courses::Course>)> {
    let mut waters = None;
    let mut out = Vec::new();
    for thing in things {
        let Some(n) = tree.handle(thing).and_then(|h| tree.node(h)) else {
            continue;
        };
        let (on, had) = (
            n.parent() == Some(ground),
            crate::carrier::home_of(n.fields()),
        );
        let Some(at) = n.place().filter(|_| on || had.is_some()) else {
            continue;
        };
        let Some(entry) = entry_of(tree, entries, n.kind().as_str(), n.fields()) else {
            continue;
        };
        if !crate::courses::has_own(&entry) {
            continue;
        }
        if !on {
            out.push((thing, None));
            continue;
        }
        let read = || sim::courses::punts::waters_of(tree, ground).unwrap_or_default();
        let waters = waters.get_or_insert_with(read);
        let course = crate::courses::own_at(&entry, at.position, waters);
        out.push((thing, course));
    }
    out
}

/// Things and Souls an edit's refusal names, at most of each.
const NAMED_MOST: usize = 3;

/// What an edit is told that touches things somebody is in: each thing, who is in it and how, and what to do instead.
/// `rest`: the edit touches others too, that nobody is in.
fn in_use_text(
    used: &[Id],
    rest: bool,
    slots: &Slots,
    c: &sim::controller::Controller,
    tree: &Tree,
) -> String {
    let settled = slots.seated();
    // By its body's id, as every refusal says it: who may not know who is there is told "somebody" (`closed::unsaid`).
    let soul = |b: Id| format!("Soul {}", replica::world_model::show(b));
    let more = |n: usize| match n.saturating_sub(NAMED_MOST) {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    let one = |id: &Id| {
        let thing = crate::decks::called(tree, *id);
        let bodies = slots.holders(*id);
        let who = |b: &Id| {
            let how = match (settled.iter().any(|(s, ..)| s == b), slots.stance(*b)) {
                (false, _) => "is getting into or out of",
                (_, Some(sim::controller::Stance::Sit)) => "sits in",
                (_, Some(sim::controller::Stance::Lie)) => "lies in",
                _ => "stands in",
            };
            format!("{} {how} {thing}", soul(*b))
        };
        if bodies.is_empty() {
            let on = slots.climbing_on(c, *id).map(soul);
            let on = on.unwrap_or_else(|| "somebody".to_owned());
            return format!("{on} climbs on {thing}");
        }
        let said: Vec<String> = bodies.iter().take(NAMED_MOST).map(who).collect();
        format!("{}{}", said.join(", "), more(bodies.len()))
    };
    let said: Vec<String> = used.iter().take(NAMED_MOST).map(one).collect();
    let things = match used.len().saturating_sub(NAMED_MOST) {
        0 => String::new(),
        n => format!("; {n} more of its things are in use too"),
    };
    let (it, they) = match used {
        [_] => ("it", "it is"),
        _ => ("them", "they are"),
    };
    let now = if rest {
        format!("or send the edit without {it} now")
    } else {
        "or edit something else meanwhile".to_owned()
    };
    format!(
        "{}{things}; fix: wait until {they} free, then send the edit again, {now}",
        said.join("; ")
    )
}

impl Projection {
    /// Only changed subtrees are visited. Canonical slot parsing sees one affected thing, never the whole world.
    pub fn prepare(
        copy: &Replica,
        plan: &Planned,
        entries: &Json,
        mut minter: Minter,
    ) -> Result<(Self, Arc<replica::effects::Part>), Refused> {
        sim::commit::off_clock();
        let mut preview = copy.frozen();
        let committed = sim::edit::commit(&mut preview, &mut minter, plan, &[], 0)?;
        let named = |id| {
            committed
                .names
                .iter()
                .find(|(_, v)| **v == id)
                .map_or(Ref::Node(id), |(n, _)| Ref::New(*n))
        };
        let (mut edited, mut set) = (Vec::new(), BTreeSet::new());
        let id = |r: &Ref| match r {
            Ref::Node(id) => *id,
            Ref::New(n) => committed.names[n],
        };
        for op in &plan.checked.edit.ops {
            match op {
                Op::Place { name, .. } => edited.push(committed.names[name]),
                Op::Move { node, .. } | Op::Remove { node } => edited.push(id(node)),
                Op::Set { node, field, .. }
                | Op::Rows { node, field, .. }
                | Op::RowsOut { node, field, .. } => {
                    if PLACES_BY.contains(field) || *field == F_SURFACES {
                        set.insert(id(node));
                    }
                }
                // These change neither a thing's places nor a pose above them.
                Op::Doorway { .. } | Op::Link { .. } | Op::LinkOut { .. } => {}
            }
        }
        let guard = Some(plan.guard());
        let read = Self::between(copy, &preview, (edited, set), guard, &named, entries);
        Ok((read, committed.part))
    }

    /// The same for an undo or a redo that writes `part` on `copy` (#10360): the places of what it brings back, takes
    /// away or puts back where it was, and of a thing whose places it changes by a field ([`PLACES_BY`]). All of it has
    /// its id already: an undo mints none. The free places near it are not judged: it stands again what stood there.
    pub fn of_undo(
        copy: &Replica,
        part: &replica::effects::Part,
        entries: &Json,
    ) -> Result<Self, Refused> {
        sim::commit::off_clock();
        let mut preview = copy.frozen();
        preview.apply(part).map_err(|r| Refused {
            op: None,
            name: r.name,
            detail: r.detail,
        })?;
        let changes = part.effects.iter().flat_map(|e| match &e.body {
            Body::Changes(cs) => cs.as_slice(),
            _ => &[],
        });
        let (mut edited, mut set) = (Vec::new(), BTreeSet::new());
        for c in changes {
            match &c.change {
                Change::Create { node, .. }
                | Change::Remove { node }
                | Change::Reparent { node, .. } => edited.push(*node),
                Change::Set { node, field, .. } | Change::Rows { node, field, .. }
                    if PLACES_BY.contains(field) || *field == F_SURFACES =>
                {
                    set.insert(*node);
                }
                _ => {}
            }
        }
        let touched = (edited, set);
        Ok(Self::between(
            copy,
            &preview,
            touched,
            None,
            &Ref::Node,
            entries,
        ))
    }

    /// The places of the things `edited`, and of what is in them, as `preview` has them, which is `copy` with the batch
    /// written; none for one that is not there any more. Of each of `set`, whose fields alone changed, its own places,
    /// when they are others than before or another entry's (#4932). `named`: how the batch names one, `guard`: its guard
    /// when the free places near it are to be judged (#8544).
    fn between(
        copy: &Replica,
        preview: &Replica,
        (edited, set): (Vec<Id>, BTreeSet<Id>),
        guard: Option<Arc<sim::edit::safety::Guard>>,
        named: &dyn Fn(Id) -> Ref,
        entries: &Json,
    ) -> Self {
        let mut affected = BTreeSet::new();
        for &id in &edited {
            subtree(copy.tree(), id, &mut affected);
            subtree(preview.tree(), id, &mut affected);
        }
        let ground = crate::buildsafe::open_ground(preview);
        let [was, is] = [copy, preview].map(|r| Decks::of(r.tree(), ground));
        let gives = |on: &Decks<'_>, thing: Id| {
            let tree = on.tree;
            let n = tree.node(tree.handle(thing)?)?;
            let (kind, fields) = (n.kind().as_str(), n.fields());
            let entry = entry_of(tree, entries, kind, fields)?;
            let found = declared(on, thing, kind, fields, entry.as_ref());
            let by = import_eden::entry_name(kind, fields).to_owned();
            (!found.0.is_empty()).then_some((by, found))
        };
        let others = |id: &Id| gives(&was, *id) != gives(&is, *id);
        let changed = edited.iter().chain(&set).copied().collect();
        let on_them = on_decks_of([copy.tree(), preview.tree()], ground, &changed);
        affected.extend(on_them.into_iter().filter(others));
        affected.extend(set.into_iter().filter(others));
        // #11169: with a water laid, moved or taken away, every boat on the ground is looked at.
        let tree = preview.tree();
        let water = |id: &Id| {
            [copy.tree(), tree].into_iter().any(|t| {
                let n = t.handle(*id).and_then(|h| t.node(h));
                n.is_some_and(|n| sim::courses::punts::is_water(n.fields()))
            })
        };
        let mut lie = affected.clone();
        if edited.iter().any(water) {
            let on = ground.and_then(|g| tree.children(tree.handle(g)?));
            let ids = on.unwrap_or(&[]).iter();
            lie.extend(ids.filter_map(|&h| tree.node(h).map(|n| n.id())));
        }
        let given = ground.map_or_else(Vec::new, |g| courses(tree, g, entries, lie));
        let mut above = BTreeSet::new();
        for id in edited {
            for tree in [copy.tree(), preview.tree()] {
                let mut at = tree
                    .handle(id)
                    .and_then(|h| tree.node(h))
                    .and_then(|n| n.parent());
                while let Some(a) = at.filter(|a| Some(*a) != ground) {
                    above.insert(a);
                    at = tree
                        .handle(a)
                        .and_then(|h| tree.node(h))
                        .and_then(|n| n.parent());
                }
            }
        }
        let refresh = above
            .into_iter()
            .filter(|a| !affected.contains(a))
            .filter_map(|a| {
                let (floor, ..) = is.on_floor(a, Vec3::ZERO)?;
                (floor != a).then(|| (a, crate::places::footprint(preview.tree(), a, floor)))
            })
            .collect();
        // #8544: the things near what the edit newly stands, whose free places' stand points the commit tick judges.
        let near = guard.and_then(|guard| {
            let near: Vec<(Id, String)> = guard
                .near()
                .filter(|t| !affected.contains(t))
                .filter_map(|t| {
                    let n = copy.tree().handle(t).and_then(|h| copy.tree().node(h))?;
                    Some((t, kind_in_words(n.kind().as_str())))
                })
                .collect();
            (!near.is_empty()).then_some((guard, near))
        });
        // The open ground's heights, read once and only for an edit that touches a ride (N14).
        let mut terrain: Option<Option<sim::ground::Terrain>> = None;
        let mut deltas = Vec::new();
        for thing in affected {
            let mut places = Vec::new();
            let mut own = Vec::new();
            let mut runs = Vec::new();
            let mut trips = Vec::new();
            let mut holds = Vec::new();
            if let Some(n) = preview
                .tree()
                .handle(thing)
                .and_then(|h| preview.tree().node(h))
            {
                let (kind, fields) = (n.kind().as_str(), n.fields());
                if let Some(entry) = entry_of(preview.tree(), entries, kind, fields) {
                    let entry = entry.as_ref();
                    let found = declared(&is, thing, kind, fields, entry);
                    own = found.1;
                    holds = found.2;
                    places = found
                        .0
                        .into_iter()
                        .map(|(p, reach)| {
                            let floor = named(p.floor);
                            (p, floor, reach)
                        })
                        .collect();
                    // A balloon on its course ends its trips at home again (`places::ride_trips`, as at start-up), and
                    // so does one that is given its course here.
                    let flies = n.fields().contains_key(&replica::schedule::F_COURSE)
                        || given.iter().any(|(id, c)| *id == thing && c.is_some());
                    if !places.is_empty()
                        && flies
                        && sim::courses::rides::Ride::of(entry).is_some_and(|r| r.loops_aloft())
                    {
                        trips = sim::courses::rides::trip_ends(entry);
                    }
                    // A ride's slots run again from where it now stands, over the ground's heights there.
                    if entry.get("ride").is_some() && !places.is_empty() {
                        let tree = preview.tree();
                        let heights = terrain.get_or_insert_with(|| {
                            ground
                                .and_then(|g| sim::ground::Terrain::of(tree, g).ok())
                                .flatten()
                        });
                        let floor = places[0].0.floor;
                        let registered = places
                            .iter()
                            .map(|(p, ..)| (p.place.slot, p.clone()))
                            .collect();
                        let to_floor = |p: Vec3| {
                            is.on_floor(thing, p)
                                .filter(|(f, ..)| *f == floor)
                                .map(|(_, p, _)| p)
                        };
                        let on_ground = Some(floor) == ground;
                        let height = |x: i64, z: i64| {
                            heights.as_ref().filter(|_| on_ground)?.height_at(x, z)
                        };
                        runs = sim::courses::rides::seat_runs(
                            entry,
                            &registered,
                            &to_floor,
                            &height,
                            0,
                        );
                    }
                }
            }
            deltas.push((named(thing), places, own, runs, trips, holds));
        }
        let given = given.into_iter().map(|(id, c)| (named(id), c)).collect();
        Self(deltas, refresh, near, None, given)
    }

    /// Rechecked on the commit tick, before any replica or slot mutation. A thing a body is in, or climbs down the
    /// line of holds of (#7373: `c`'s carry not yet landed), is in use.
    pub fn check(
        &self,
        slots: &Slots,
        c: &sim::controller::Controller,
        tree: &Tree,
    ) -> Result<(), Refused> {
        let ids = self.0.iter().filter_map(|(thing, ..)| match thing {
            Ref::Node(id) => Some(*id),
            Ref::New(_) => None,
        });
        let ids: Vec<Id> = ids.collect();
        let used = |id: &&Id| slots.holder(**id).is_some() || slots.climbing_on(c, **id).is_some();
        let used: Vec<Id> = ids.iter().filter(used).copied().collect();
        if used.is_empty() {
            return self.free_places(slots);
        }
        Err(Refused {
            op: None,
            name: replica::edit::IN_USE,
            detail: in_use_text(&used, ids.len() > used.len(), slots, c, tree),
        })
    }

    /// #8544: each free place of a thing near the edit, its stand point judged as a body standing there: refused
    /// [`FREE_PLACE_BLOCKED`] when the edit covers it or cuts it off from the open ground. A place a body holds is its
    /// body's to judge (`sim::edit::safety`). Lookups only, on the guard's ground, for the few things near the edit.
    fn free_places(&self, slots: &Slots) -> Result<(), Refused> {
        let Some((guard, near)) = &self.2 else {
            return Ok(());
        };
        for (thing, kind) in near {
            for p in slots.places_of(*thing) {
                if slots.free_places(*thing, p.place.slot).is_empty() {
                    continue;
                }
                let Ok(at) = p.walk_end() else { continue };
                let Some(why) = guard.stand_blocked(p.floor, at, sim::walk::water::WALKER) else {
                    continue;
                };
                let (done, off, fix) = if why == replica::edit::BURIES {
                    ("cover", "", "clear of that stand point by a body's width")
                } else {
                    (
                        "cut",
                        " off from the open ground",
                        "leave a way open to that stand point",
                    )
                };
                return Err(Refused {
                    op: None,
                    name: FREE_PLACE_BLOCKED,
                    detail: format!(
                        "slot {} of the {kind} {} is free, and this edit would {done} its stand point ({}, {}) m on \
                         {}{off}: a Soul of the standard size could not walk there to take that place; fix: place it \
                         elsewhere, {fix}",
                        p.place.slot,
                        replica::world_model::show(*thing),
                        metres(at.x),
                        metres(at.z),
                        replica::world_model::show(p.floor),
                    ),
                });
            }
        }
        Ok(())
    }

    /// The ground the edit's commit installs, off the clock: a private town that shares the prepared geometry and never
    /// advances the checker's committed one, `before`. With no map worker, it is built here.
    pub fn ground_after(
        before: &sim::walk::town::Town,
        part: &replica::effects::Part,
        maps: Option<&sim::walk::town::Rebuilt>,
    ) -> Result<sim::walk::town::Town, Refused> {
        let bad = |detail| Refused {
            op: None,
            name: "edit.map-unchecked",
            detail,
        };
        let maps = match maps {
            Some(m) => m.copy(),
            None => sim::walk::town::Town::rebuild(
                before.tree.frozen(),
                &before.doors.header,
                before.ground,
                &before.versions,
                &before.basis(),
                part,
            )
            .map_err(bad)?,
        };
        let mut after = before.duplicate();
        after.install(maps, part).map_err(|r| bad(r.detail))?;
        Ok(after)
    }

    /// Finds each place's stand point on the very ground the edit's commit installs ([`Projection::ground_after`]), off
    /// the clock ([`Projection::stands_on`]).
    pub fn stands_after(
        &mut self,
        before: &sim::walk::town::Town,
        part: &replica::effects::Part,
        maps: Option<&sim::walk::town::Rebuilt>,
        entry: Option<(Id, Vec3)>,
        reach: Option<i64>,
        awaited: &dyn Fn() -> bool,
    ) -> Result<(), Refused> {
        if self.no_places() {
            return Ok(());
        }
        let mut after = Self::ground_after(before, part, maps)?;
        self.stands_on(&mut after, entry, reach, awaited)
    }

    /// [`Projection::stands_after`] on `after`, that ground made already ([`Projection::stand`]); with the actor's
    /// `reach`, places by a passage are judged first ([`Projection::passages`]): an undo's are not, since what it brings
    /// back stood there. `entry`: the world's ([`sim::walk::town::Town::entry`]), which the checker's town does not know.
    /// `awaited`: whether its asker still waits for it, asked place by place ([`ended`]).
    pub fn stands_on(
        &mut self,
        after: &mut sim::walk::town::Town,
        entry: Option<(Id, Vec3)>,
        reach: Option<i64>,
        awaited: &dyn Fn() -> bool,
    ) -> Result<(), Refused> {
        if self.no_places() {
            return Ok(());
        }
        if let Some(reach) = reach {
            self.passages(&after.view(), reach)?;
        }
        after.enter(entry);
        self.stand(&after.view(), true, awaited)
    }

    /// Whether the edit registers no place again: then none has a stand point to find.
    pub fn no_places(&self) -> bool {
        self.0.iter().all(|d| d.1.is_empty())
    }

    /// Each place taken from where a start has it taken from on the ground of `view` ([`crate::places::file`]): its stand
    /// point moved where a body can stand on it, or to the ground it is boarded from; and the stops of its run that stand
    /// a rider there. So a god-placed table's place whose stand point lies in its own box is walked to and risen from as
    /// the same table's is in a world seeded with it. Ground to board from is searched for only with `boards`: never on
    /// the clock.
    fn stand(
        &mut self,
        view: &sim::walk::town::View<'_>,
        boards: bool,
        awaited: &dyn Fn() -> bool,
    ) -> Result<(), Refused> {
        let ground = view.ground();
        let mut boxes = crate::places::Boxes::default();
        let mut floors = boards.then(crate::places::Floors::default);
        let mut found = Boarded::default();
        for (thing, places, own, runs, ..) in &mut self.0 {
            // The nearest of its places that lies too far off, while none lies near enough. A ride's is where it stops.
            let mut far: Option<(Id, sim::slots::Apart)> = None;
            let mut near = !boards || !runs.is_empty();
            for (p, _, reach) in places {
                if !awaited() {
                    return Err(ended());
                }
                if !crate::places::file(view, ground, p, *reach, (&mut boxes, floors.as_mut())) {
                    found.none.insert((*thing, p.place.slot));
                } else if *reach > 0 && !near {
                    match sim::slots::apart(view, p, own) {
                        Some(a) if far.is_none_or(|(_, f)| a.gap < f.gap) => {
                            far = Some((p.thing, a))
                        }
                        Some(_) => {}
                        None => near = true,
                    }
                }
                for r in runs.iter_mut().filter(|r| r.slot == p.place.slot) {
                    r.stands_at(p);
                }
            }
            if let Some((id, a)) = far.filter(|_| !near)
                && let Some(n) = view.tree.handle(id).and_then(|h| view.tree.node(h))
                && let Some((_, at, _)) = on_floor(view.tree, Some(ground), id, Vec3::ZERO)
            {
                let apart = Apart {
                    kind: kind_in_words(n.kind().as_str()),
                    gap: a.gap,
                    to: [at.x + a.by[0], at.z + a.by[1]],
                };
                found.apart.insert(*thing, apart);
            }
        }
        self.3 = Some(found);
        Ok(())
    }

    /// A passage may displace a declared stand point. First apply the same adjustment as installation, then ask
    /// the movement rule for a legal endpoint within reach of that final stand. Seat admission measures actor to
    /// stand across x/z, never actor to seat center; long declared stand offsets have no special exemption. The
    /// buildings and their passages are read through `view`, never copied (#9024, as `places::stand_clear`).
    pub fn passages(
        &mut self,
        view: &sim::walk::town::View<'_>,
        reach: i64,
    ) -> Result<(), Refused> {
        let ground = view.ground();
        let mut boxes = crate::places::Boxes::default();
        for (thing, places, ..) in &mut self.0 {
            for (p, ..) in places {
                let Ok(s) = p.stand() else { continue };
                let floor_y = p.point.y - p.place.height;
                let at = Vec3::new(s.x, floor_y, s.z);
                if !view.in_passage(p.floor, at) {
                    continue;
                }
                let mut installed = p.clone();
                crate::places::stand_clear(view, ground, &mut installed, floor_y, &mut boxes);
                let stand = installed.stand().ok().map(|s| Vec3::new(s.x, floor_y, s.z));
                let endpoint = stand.and_then(|s| {
                    view.stand_near_shape(p.floor, s, None, reach, None, None, false)
                });
                if endpoint.is_some_and(|to| !view.sealed(p.floor, to)) {
                    *p = installed;
                    continue;
                }
                let thing = match thing {
                    Ref::Node(id) => replica::world_model::show(*id),
                    Ref::New(n) => format!("the thing this edit places as {n}"),
                };
                return Err(Refused {
                    op: None,
                    name: PLACE_IN_PASSAGE,
                    detail: format!(
                        "slot {} of {thing}: its stand point ({}, {}) m on {} lies in a doorway's or a stair's \
                         clearance, and no legal walk endpoint lies within {} m of its installed stand point; \
                         fix: place it farther from the doorway",
                        p.place.slot,
                        metres(at.x),
                        metres(at.z),
                        replica::world_model::show(p.floor),
                        metres(reach),
                    ),
                });
            }
        }
        Ok(())
    }

    /// The things whose places this edit registers again (made, moved or removed), as the commit names them (#7688).
    pub fn things(&self, names: &BTreeMap<u64, Id>) -> BTreeSet<Id> {
        self.0
            .iter()
            .filter_map(|d| match d.0 {
                Ref::Node(id) => Some(id),
                Ref::New(n) => names.get(&n).copied(),
            })
            .collect()
    }

    /// Files the places as they were read, their stand points as they were found off the clock
    /// ([`Projection::stands_after`]). `town`: the walkers' town with this edit installed, on which they are found here
    /// when they were not, all but ground to board one from.
    ///
    /// Returns the places that have a boarding reach and no ground to board them from (#10384), and the things farther
    /// from it than a step (#11181), for the receipt's words.
    pub fn install(
        mut self,
        slots: &mut Slots,
        names: &BTreeMap<u64, Id>,
        town: Option<&mut sim::walk::town::Town>,
    ) -> Result<Filed, replica::effects::Refusal> {
        // Canonical slots have unique numbers, names come from this exact commit, and check() just confirmed
        // occupancy on this tick. No body step interleaves commit and install, so legal prepared input cannot
        // fail replacement after the replica has committed.
        let id = |r| match r {
            Ref::Node(id) => id,
            Ref::New(n) => names[&n],
        };
        for (thing, places, ..) in &mut self.0 {
            for (p, floor, _) in places {
                p.thing = id(*thing);
                p.floor = id(*floor);
            }
        }
        if let (None, Some(t)) = (&self.3, town) {
            let _ = self.stand(&t.view(), false, &|| true);
        }
        for (thing, own) in self.1 {
            if slots.place(thing).is_some() {
                slots.footprint(thing, own);
            }
        }
        let found = self.3.unwrap_or_default();
        let unboarded = found.none;
        let filed = Filed {
            nobody: unboarded.iter().map(|&(r, slot)| (id(r), slot)).collect(),
            apart: found.apart.into_iter().map(|(r, a)| (id(r), a)).collect(),
        };
        for (named, places, own, runs, trips, holds) in self.0 {
            let thing = id(named);
            slots.footprint(thing, own);
            let floor = places.first().map(|(p, ..)| p.floor);
            let boarded = places.iter().filter(|(.., reach)| *reach > 0);
            let boarded: Vec<u64> = boarded.map(|(p, ..)| p.place.slot).collect();
            slots.replace(thing, places.into_iter().map(|(p, ..)| p).collect())?;
            for slot in boarded {
                slots.set_ground(thing, slot, !unboarded.contains(&(named, slot)));
            }
            for (slot, line, grips) in holds {
                slots.set_holds(thing, slot, line);
                slots.set_grips(thing, slot, grips);
            }
            if !trips.is_empty() {
                slots.trip_ends(thing, trips);
            }
            // N14: its runs again (`replace` retired them), and its trips' ends; the world writes its courses again.
            for r in runs {
                slots.trip_ends(thing, r.ends.clone());
                let stops = r
                    .stops
                    .into_iter()
                    .map(|(i, mut p)| {
                        p.thing = thing;
                        if let Some(f) = floor {
                            p.floor = f;
                        }
                        (i, p)
                    })
                    .collect();
                slots.run(thing, r.slot, &r.course, stops)?;
            }
        }
        for (named, course) in self.4 {
            slots.give_course(id(named), course);
        }
        Ok(filed)
    }

    /// What a check-only edit answers of the things farther off than a step (#11181), as its commit would: one it would
    /// place has no id to go by yet. `hidden`: what its asker is not told of.
    pub fn far_to_board(&self, hidden: &dyn Fn(Id) -> bool) -> Option<(&'static str, String)> {
        let found = self.3.as_ref()?;
        far_words(found.apart.iter().filter_map(|(r, a)| match r {
            Ref::Node(id) => (!hidden(*id)).then_some((Some(*id), a)),
            Ref::New(_) => Some((None, a)),
        }))
    }
}

/// #10418: an edit or an undo that is looked at no further: its asker was answered meanwhile, so nobody reads this.
pub fn ended() -> Refused {
    Refused {
        op: None,
        name: crate::answers::TIMED_OUT,
        detail: "its time was up while it was looked at".into(),
    }
}

/// What a receipt names beside its words when nobody can board what the edit or undo put down where it lies.
pub const NO_GROUND: &str = "souls:no-ground";
/// The most things that a receipt's words name so; the rest are counted.
const NO_GROUND_SAID: usize = 3;

/// #10384: `places`, by thing and slot, that nobody can board where they lie ([`Projection::install`]), in words for whoever
/// asked for the edit or undo, and the name they go by ([`NO_GROUND`]): it is done as asked, and nobody gets in until the
/// thing is moved. None for none.
pub fn nobody_boards(tree: &Tree, places: &BTreeSet<(Id, u64)>) -> Option<(&'static str, String)> {
    let mut by: BTreeMap<Id, usize> = BTreeMap::new();
    for (thing, _) in places {
        *by.entry(*thing).or_default() += 1;
    }
    let named = |(thing, n): (&Id, &usize)| {
        let kind = tree.handle(*thing).and_then(|h| tree.node(h));
        let kind = kind.map_or("thing".to_owned(), |n| kind_in_words(n.kind().as_str()));
        let id = replica::world_model::show(*thing);
        let s = if *n == 1 { "" } else { "s" };
        format!("the {kind} {id} ({n} place{s})")
    };
    let mut said: Vec<String> = by.iter().take(NO_GROUND_SAID).map(named).collect();
    if by.len() > NO_GROUND_SAID {
        said.push(format!("{} more", by.len() - NO_GROUND_SAID));
    }
    (!said.is_empty()).then(|| {
        let words = format!(
            "it is done, but with no clear ground near enough nobody can board: {}; next: move each nearer to a place \
             to stand on",
            said.join(", ")
        );
        (NO_GROUND, words)
    })
}

/// What a receipt names beside its words when a thing lies farther from the floor it is boarded from than a step.
pub const FAR_TO_BOARD: &str = "souls:far-to-board";

/// #11181: `apart`, the things of an edit or an undo that lie farther from the floor they are boarded from than a body steps
/// ([`Projection::install`]), in words for whoever asked for it, each with the place where it would lie right, and the
/// name they go by ([`FAR_TO_BOARD`]). They are boarded all the same. None for none.
pub fn far_to_board(apart: &BTreeMap<Id, Apart>) -> Option<(&'static str, String)> {
    far_words(apart.iter().map(|(id, a)| (Some(*id), a)))
}

fn far_words<'a>(
    apart: impl Iterator<Item = (Option<Id>, &'a Apart)>,
) -> Option<(&'static str, String)> {
    let mut said: Vec<String> = apart
        .map(|(id, a)| {
            let id = id.map_or_else(String::new, |id| {
                format!(" {}", replica::world_model::show(id))
            });
            format!(
                "the {}{id}, {} m from the edge one boards it from (right beside it: x {}, z {})",
                a.kind,
                metres(a.gap),
                metres(a.to[0]),
                metres(a.to[1])
            )
        })
        .collect();
    let more = said.len().saturating_sub(NO_GROUND_SAID);
    if more > 0 {
        said.truncate(NO_GROUND_SAID);
        said.push(format!("{more} more"));
    }
    (!said.is_empty()).then(|| {
        let words = format!(
            "farther off than a step of {} m, so whoever gets in or out crosses the gap on nothing: {}; next: move each \
             right beside its edge",
            metres(sim::slots::STEP_ACROSS),
            said.join(", ")
        );
        (FAR_TO_BOARD, words)
    })
}

/// A kind's name in words: `eden:chess_table@3` as `chess table`.
pub(crate) fn kind_in_words(kind: &str) -> String {
    let kind = plain(kind);
    kind.rsplit(':').next().unwrap_or(kind).replace('_', " ")
}

#[cfg(test)]
mod ground_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn i9283_only_an_absent_rung_field_with_one_matching_ladder_takes_holds() {
        use replica::encode::Value;
        let ladder = r#"{"face":"front","bottom_mm":0,"top_mm":1200,"width_mm":800,"run_mm":600,"holds_mm":[[0,400,500],[0,800,500]]}"#;
        let shape = |ladders: &str| {
            replica::rules::json::parse(&format!(
                r#"{{"kind":"test:loft","geometry":{{"bounds_mm":[2000,2000,1000],"ladders":[{ladders}]}}}}"#
            )).unwrap()
        };
        let entry = shape(ladder);
        let mut next = 2;
        let mut row = import_eden::placed::way_ops(&entry, Ref::New(1), FLOOR, &mut next)
            .unwrap()
            .into_iter()
            .find_map(|op| match op {
                Op::Link { row, .. } => Some(row),
                _ => None,
            })
            .unwrap();
        row.insert(0, Value::Uint(1));
        assert!(missing_rungs(&entry, &row).is_none(), "a recorded copy");
        row[7] = Value::Array(vec![]);
        assert!(missing_rungs(&entry, &row).is_none(), "explicitly empty");
        row.pop();
        assert_eq!(
            missing_rungs(&entry, &row),
            Some(vec![
                Vec3::new(0, 400_000, 500_000),
                Vec3::new(0, 800_000, 500_000)
            ])
        );
        let twice = shape(&format!("{ladder},{ladder}"));
        assert_eq!(
            import_eden::entry_ways(&twice)
                .unwrap()
                .unwrap()
                .1
                .ladders
                .len(),
            2
        );
        assert!(missing_rungs(&twice, &row).is_none(), "ambiguous");
        for k in 2..=5 {
            let mut other = row.clone();
            other[k] = Value::Uint(900);
            assert!(missing_rungs(&entry, &other).is_none(), "field {k}");
        }
        let Value::Array(path) = &mut row[6] else {
            panic!("a path")
        };
        path.reverse();
        assert!(missing_rungs(&entry, &row).is_none(), "other direction");
    }

    /// #3826: a seat in a room is placed on the room's floor. Rooms are not map patches: a seat placed on the room
    /// had no standing place round it, and an ordinary walk to it was refused `spot-none-near`.
    #[test]
    fn a_seat_in_a_room_stands_on_the_rooms_floor() {
        let im = import_eden::load(&testworld::generate(1, 0).unwrap().text).unwrap();
        let (room, floor) = (im.nodes["building/r0a"], im.nodes["building/floor-0"]);
        let kind = |id| {
            plain(
                im.tree
                    .node(im.tree.handle(id).unwrap())
                    .unwrap()
                    .kind()
                    .as_str(),
            )
            .to_owned()
        };
        assert_eq!(
            (kind(room).as_str(), kind(floor).as_str()),
            (sim::ground::scene::ROOM, FLOOR)
        );
        let (on, ..) = on_floor(&im.tree, Some(im.nodes["ground"]), room, Vec3::ZERO)
            .expect("a floor under the room");
        assert_eq!(on, floor);
    }

    /// #6266 (S10): a god-placed seat whose stand point no body can stand on (a party table's host place inside its
    /// own table) is moved to clear ground within a form's reach when its places are installed on the walkers' town,
    /// as start-up's `places::register` moves it; before, it stayed blocked and every walk to it ended `souls:no-way`.
    #[test]
    fn s10_a_placed_seats_blocked_stand_point_is_moved_clear_as_at_start_up() {
        let im = import_eden::load(&testworld::generate(1, 0).unwrap().text).unwrap();
        let (ground, root) = (im.nodes["ground"], im.nodes["world"]);
        // The test world's building, on the open ground: by its walls the ground is blocked, clear a step out.
        let house = im.tree.node(im.tree.handle(im.nodes["building"]).unwrap());
        let house = house.and_then(|n| n.place()).unwrap().position;
        let header = import_eden::header(root, &im.rules).unwrap();
        let next = im.tree.to_state().next;
        let doors = sim::links::Doors::new(header, im.rules, next);
        let mut town = sim::walk::town::Town::new(im.tree, ground, doors).unwrap();
        let reach = skills::form_runner::REACH;
        // A point of the open ground no body stands on, with clear ground within a form's reach (by a wall).
        let blocked = {
            let view = town.view();
            (-300..300)
                .flat_map(|i| {
                    (-300..300)
                        .map(move |j| Vec3::new(house.x + i * 50_000, 0, house.z + j * 50_000))
                })
                .find(|&p| {
                    view.stand_near(ground, p, 1, None).is_none()
                        && view
                            .stand_near(ground, p, reach, None)
                            .is_some_and(|q| !view.sealed(ground, q))
                })
                .expect("a blocked point beside clear ground")
        };
        let thing = Id::new(replica::ids::Scope([0x66; 16]), 1).unwrap();
        let place = PlaceAt {
            thing,
            place: replica::moves::Place {
                slot: 1,
                height: 0,
                stand: [0, 0],
            },
            point: blocked,
            facing: Quat::IDENTITY,
            floor: ground,
            more: Vec::new(),
            turns: Vec::new(),
            yaw: 0,
        };
        let projected = || {
            Projection(
                vec![(
                    Ref::Node(thing),
                    vec![(place.clone(), Ref::Node(ground), 0)],
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                )],
                Vec::new(),
                None,
                None,
                Vec::new(),
            )
        };
        // With no town (a world without walkers) the stand point is kept as the entry gives it.
        let mut slots = Slots::new();
        projected()
            .install(&mut slots, &BTreeMap::new(), None)
            .unwrap();
        assert_eq!(slots.places_of(thing).next().unwrap().place.stand, [0, 0]);
        // On the walkers' town it is moved where a body stands and a walk from the main ground reaches.
        let mut slots = Slots::new();
        projected()
            .install(&mut slots, &BTreeMap::new(), Some(&mut town))
            .unwrap();
        let at = slots.places_of(thing).next().unwrap().stand().unwrap();
        let at = Vec3::new(at.x, blocked.y, at.z);
        assert_ne!(at, blocked, "the stand point moved");
        let view = town.view();
        assert!(
            view.stand_near(ground, at, 1, None).is_some(),
            "a body stands at {at:?}"
        );
        assert!(!view.sealed(ground, at), "reached from the main ground");
        assert!(
            sim::spots::flat(at, blocked) <= reach,
            "within a form's reach"
        );
    }

    /// Admission uses the final stand rather than the seat center, for ordinary and long authored offsets.
    #[test]
    fn i7820_a_displaced_stand_is_judged_from_the_stand_not_the_seat_center() {
        let im = import_eden::load(&testworld::generate(1, 0).unwrap().text).unwrap();
        let (ground, root) = (im.nodes["ground"], im.nodes["world"]);
        let house = im.tree.node(im.tree.handle(im.nodes["building"]).unwrap());
        let house = house.and_then(|n| n.place()).unwrap().position;
        let header = import_eden::header(root, &im.rules).unwrap();
        let next = im.tree.to_state().next;
        let doors = sim::links::Doors::new(header, im.rules, next);
        let mut town = sim::walk::town::Town::new(im.tree, ground, doors).unwrap();
        let buildings = town.buildings.clone();
        let view = town.view();
        let passage = |p: Vec3| sim::walk::town::in_passage(&buildings, &[], ground, ground, p);
        let near: Vec<Vec3> = (-200..200)
            .flat_map(|i| {
                (-200..200).map(move |j| Vec3::new(house.x + i * 50_000, 0, house.z + j * 50_000))
            })
            .collect();
        // A point a body stands on in a doorway's clearance, and one clear of every doorway.
        let inside = *near
            .iter()
            .find(|&&p| {
                passage(p)
                    && view.stand_near(ground, p, 1, None).is_some()
                    && !view.sealed(ground, p)
            })
            .expect("a standing point in a doorway's clearance");
        let clear = *near
            .iter()
            .find(|&&p| !passage(p))
            .expect("a point clear of every doorway");
        let thing = Id::new(replica::ids::Scope([0x67; 16]), 1).unwrap();
        // A seat whose stand point is its own point (stand [0, 0]).
        let placed = |at: Vec3| {
            Projection(
                vec![(
                    Ref::Node(thing),
                    vec![(
                        PlaceAt {
                            thing,
                            place: replica::moves::Place {
                                slot: 3,
                                height: 0,
                                stand: [0, 0],
                            },
                            point: at,
                            facing: Quat::IDENTITY,
                            floor: ground,
                            more: Vec::new(),
                            turns: Vec::new(),
                            yaw: 0,
                        },
                        Ref::Node(ground),
                        0,
                    )],
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                )],
                Vec::new(),
                None,
                None,
                Vec::new(),
            )
        };
        let reach = seat_reach(&crate::moves::library().unwrap());
        assert!(
            reach > 0 && reach <= replica::moves::REACH_MOST,
            "a place's reach: {reach}"
        );
        // A valid shifted stand is admitted even when its center is beyond this tiny reach.
        let mut near = placed(inside);
        near.passages(&view, 1).unwrap();
        let installed = near.0[0].1[0].0.stand().unwrap();
        assert_ne!(installed, inside);
        assert!(!passage(installed));
        assert!(sim::spots::flat(installed, inside) > 1);
        // An authored long offset is judged by the same rule, without a distance exemption.
        let mut far = placed(inside);
        far.0[0].1[0].0.point.x -= 5_000_000;
        far.0[0].1[0].0.place.stand[0] += 5_000_000;
        far.passages(&view, reach).unwrap();
        assert!(!passage(far.0[0].1[0].0.stand().unwrap()));
        placed(clear)
            .passages(&view, 1)
            .expect("a place clear of every doorway is kept");
    }

    /// A doorway and a place arrive in one part. Checking the old town sees no passage; checking the prepared
    /// part moves the stand clear, and installation preserves that exact checked point. Removing the doorway in
    /// the same part instead keeps the authored stand. Both the prepared-map and no-worker paths agree.
    #[test]
    fn i7820_same_batch_doorway_and_place_use_the_post_edit_map() {
        use replica::effects::{Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Rest};
        use replica::encode::Value;
        use replica::ids::Scope;
        use replica::pose::{Frame, Pose, Support};
        use replica::world_model::{Audience, End};
        use sim::ground::scene::{F_DOORWAYS, F_OPEN_DOOR_LINK};
        use sim::links::Doors;
        use sim::walk::town::Town;

        let im = import_eden::load(&testworld::generate(1, 0).unwrap().text).unwrap();
        let ground = im.nodes["ground"];
        let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
        let next = im.tree.to_state().next;
        let mut copy = Replica::restored(header.clone(), im.tree.frozen(), next);
        let mut original = Town::new(
            im.tree,
            ground,
            Doors::new(header.clone(), im.rules.clone(), next),
        )
        .unwrap();
        let id = |n| Id::new(Scope([0x78; 16]), n).unwrap();
        let (thing, new_link) = (id(1), id(2));
        let building = original
            .buildings
            .iter()
            .find(|b| b.thing == im.nodes["building"])
            .unwrap()
            .clone();
        let link = building
            .links
            .iter()
            .find(|l| l.kind == sim::links::Kind::Doorway && l.nodes.contains(&ground))
            .unwrap();
        let door = link.door.unwrap();
        let leaf = copy.tree().node(copy.tree().handle(door).unwrap()).unwrap();
        let kind = leaf.kind().clone();
        let (ty, ends, _, audience) = copy.tree().link(link.id).unwrap();
        let (ty, ends, audience) = (ty.clone(), ends, audience);
        let owner = ends[0];
        let fields = copy
            .tree()
            .node(copy.tree().handle(owner).unwrap())
            .unwrap()
            .fields();
        let Value::Array(rows) = fields[&F_DOORWAYS].clone() else {
            panic!("door rows")
        };
        let (row, rest): (Vec<_>, Vec<_>) = rows
            .into_iter()
            .partition(|r| matches!(r, Value::Array(r) if r.first() == Some(&link.id.to_value())));
        assert_eq!(row.len(), 1);
        let Value::Array(mut row) = row[0].clone() else {
            unreachable!()
        };
        row[0] = new_link.to_value();
        let mut restored = rest.clone();
        restored.push(Value::Array(row));
        let at = {
            let view = original.view();
            let end = link
                .ends
                .iter()
                .flatten()
                .find(|e| e.floor == ground)
                .unwrap()
                .middle();
            (-30..=30)
                .flat_map(|x| {
                    (-30..=30)
                        .map(move |z| Vec3::new(end.x + x * 50_000, end.y, end.z + z * 50_000))
                })
                .find(|&p| {
                    sim::walk::town::in_passage(
                        std::slice::from_ref(&building),
                        &[],
                        ground,
                        ground,
                        p,
                    ) && view.stand_near(ground, p, 1, None).is_some()
                        && !view.sealed(ground, p)
                })
                .expect("a clear map point inside the doorway clearance")
        };
        let apply = |copy: &mut Replica, changes: Vec<Change>| {
            let effects: Vec<_> = changes
                .into_iter()
                .enumerate()
                .map(|(index, change)| {
                    let writer = match &change {
                        Change::Create { pose, .. } => pose.frame.node,
                        Change::Set { node, .. } | Change::Rows { node, .. } => *node,
                        Change::Link { ends, owner, .. } => {
                            ends[usize::from(*owner == End::Second)]
                        }
                        Change::Unlink { link } => {
                            let (_, ends, owner, _) = copy.tree().link(*link).unwrap();
                            ends[usize::from(owner == End::Second)]
                        }
                        _ => unreachable!("fixture changes"),
                    };
                    Effect {
                        envelope: Envelope {
                            sequence: copy.version() + index as u64,
                            at: 0,
                            cause: Cause::Intent(id(3)),
                            actor: Actor::Creator(id(4)),
                            audience: Audience::Everyone,
                            node: writer,
                        },
                        body: Body::Changes(vec![ChangeRec {
                            change,
                            rest: Rest::new(),
                        }]),
                        events: None,
                        rest: Rest::new(),
                    }
                })
                .collect();
            sim::commit::write(copy, &effects).unwrap()
        };
        let set = |node, field, to| Change::Set {
            node,
            field,
            to,
            by: None,
        };
        apply(
            &mut copy,
            vec![
                Change::Unlink { link: link.id },
                set(owner, F_DOORWAYS, Value::Array(rest.clone())),
            ],
        );
        let mut before = Town::new(
            copy.tree().frozen(),
            ground,
            Doors::new(header, im.rules, copy.version()),
        )
        .unwrap();
        assert!(!sim::walk::town::in_passage(
            &before.buildings,
            &[],
            ground,
            ground,
            at
        ));
        let make_place = || {
            Projection(
                vec![(
                    Ref::New(1),
                    vec![(
                        PlaceAt {
                            thing,
                            place: replica::moves::Place {
                                slot: 1,
                                height: 0,
                                stand: [0, 0],
                            },
                            point: at,
                            facing: Quat::IDENTITY,
                            floor: ground,
                            more: Vec::new(),
                            turns: Vec::new(),
                            yaw: 0,
                        },
                        Ref::Node(ground),
                        0,
                    )],
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                )],
                Vec::new(),
                None,
                None,
                Vec::new(),
            )
        };
        let part = apply(
            &mut copy,
            vec![
                Change::Create {
                    node: thing,
                    kind,
                    pose: Pose {
                        frame: Frame {
                            node: ground,
                            slot: None,
                        },
                        position: at,
                        orientation: Quat::IDENTITY,
                        support: Support::Surface {
                            surface: ground,
                            height: at.y,
                        },
                    },
                    audience: Audience::Everyone,
                    fields: BTreeMap::new(),
                },
                Change::Link {
                    link: new_link,
                    ty,
                    ends,
                    owner: End::First,
                    audience,
                },
                set(owner, F_DOORWAYS, Value::Array(restored)),
                set(door, F_OPEN_DOOR_LINK, new_link.to_value()),
            ],
        );
        let rebuilt = Town::rebuild(
            before.tree.frozen(),
            &before.doors.header,
            ground,
            &before.versions,
            &before.basis(),
            &part,
        )
        .unwrap();
        let reach = seat_reach(&crate::moves::library().unwrap());
        for maps in [None, Some(&rebuilt)] {
            let mut projected = make_place();
            projected
                .stands_after(&before, &part, maps, None, Some(reach), &|| true)
                .unwrap();
            let checked = projected.0[0].1[0].0.stand().unwrap();
            assert_ne!(checked, at, "new doorway changed the stand before commit");
            let mut after = before.duplicate();
            after.install(rebuilt.copy(), &part).unwrap();
            assert!(!sim::walk::town::in_passage(
                &after.buildings,
                &[],
                ground,
                ground,
                checked
            ));
            let mut slots = Slots::new();
            projected
                .install(&mut slots, &BTreeMap::from([(1, thing)]), Some(&mut after))
                .unwrap();
            assert_eq!(
                slots.places_of(thing).next().unwrap().stand().unwrap(),
                checked,
                "installation keeps the checked stand"
            );
        }
        before.install(rebuilt, &part).unwrap();
        let removed = apply(
            &mut copy,
            vec![
                Change::Unlink { link: new_link },
                set(owner, F_DOORWAYS, Value::Array(rest)),
            ],
        );
        let mut projected = make_place();
        projected
            .stands_after(&before, &removed, None, None, Some(reach), &|| true)
            .unwrap();
        assert_eq!(
            projected.0[0].1[0].0.stand().unwrap(),
            at,
            "removed doorway keeps the authored stand"
        );
        // A wide passage with no nearby legal endpoint must still refuse a place whose authored stand is many
        // metres from its seat center. Such an offset is not evidence of a ladder or any alternative admission.
        let cut = Town::rebuild(
            before.tree.frozen(),
            &before.doors.header,
            ground,
            &before.versions,
            &before.basis(),
            &removed,
        )
        .unwrap();
        before.install(cut, &removed).unwrap();
        let stairs = before
            .buildings
            .iter()
            .flat_map(|b| &b.links)
            .find(|l| l.kind == sim::links::Kind::Stairs)
            .unwrap()
            .clone();
        let stair_owner = stairs.owner;
        let Value::Array(mut rows) = copy
            .tree()
            .node(copy.tree().handle(stair_owner).unwrap())
            .unwrap()
            .fields()[&sim::links::F_STAIRS]
            .clone()
        else {
            panic!("stair rows")
        };
        for row in &mut rows {
            if let Value::Array(r) = row {
                r[3] = Value::Uint(100_000);
            }
        }
        let wide = apply(
            &mut copy,
            vec![set(stair_owner, sim::links::F_STAIRS, Value::Array(rows))],
        );
        let cut = Town::rebuild(
            before.tree.frozen(),
            &before.doors.header,
            ground,
            &before.versions,
            &before.basis(),
            &wide,
        )
        .unwrap();
        before.install(cut, &wide).unwrap();
        let floor = stairs
            .ends
            .iter()
            .flatten()
            .find(|e| e.floor != ground)
            .unwrap()
            .floor;
        let floor_y = stairs
            .ends
            .iter()
            .flatten()
            .find(|e| e.floor == floor)
            .unwrap()
            .middle()
            .y;
        let buildings = before.buildings.clone();
        let view = before.view();
        let mut refused = None;
        'scan: for x in -24..=24 {
            for z in -24..=24 {
                let at = Vec3::new(x * 250_000, floor_y, z * 250_000);
                if !sim::walk::town::in_passage(&buildings, &[], ground, floor, at) {
                    continue;
                }
                let mut p = make_place();
                p.0[0].1[0].0.floor = floor;
                p.0[0].1[0].0.point = Vec3::new(at.x - 10_000_000, at.y, at.z);
                p.0[0].1[0].0.place.stand = [10_000_000, 0];
                if let Err(r) = p.passages(&view, reach) {
                    refused = Some(r);
                    break 'scan;
                }
            }
        }
        let r = refused.expect("a passage with no reachable standing endpoint");
        assert_eq!(r.name, PLACE_IN_PASSAGE);
        assert!(r.detail.contains("slot 1") && r.detail.contains("installed stand point"));
    }

    /// N14 review: a god edit that moves a ride registers its places again (`replace` retires its runs) and with them
    /// its runs and its trips' ends, from where it now stands; the world is told to write its courses again.
    #[test]
    fn n14_a_moved_ride_runs_again_from_where_it_now_stands() {
        use replica::rules::json::parse;
        // The cable car's own entry (content, read as data).
        let entry = parse(include_str!(
            "../../../../content/kinds/rides/cable_car.json"
        ))
        .unwrap();
        let im = import_eden::load(&testworld::generate(1, 0).unwrap().text).unwrap();
        let ground = im.nodes["ground"];
        let lift = Id::new(replica::ids::Scope([0x14; 16]), 1).unwrap();
        // The lift as a god edit leaves it, standing at `at` on the open ground: its place and its run, as prepared.
        let projected = |at: Vec3| {
            let place = PlaceAt {
                thing: lift,
                place: replica::moves::Place {
                    slot: 1,
                    height: 450_000,
                    stand: [1_793_000, 1_300_000],
                },
                point: Vec3::new(at.x - 1_293_000, 450_000, at.z - 5_500_000),
                facing: Quat::IDENTITY,
                floor: ground,
                more: Vec::new(),
                turns: Vec::new(),
                yaw: 0,
            };
            let registered = BTreeMap::from([(1, place.clone())]);
            let runs = sim::courses::rides::seat_runs(
                &entry,
                &registered,
                &|p: Vec3| p.plus(at).ok(),
                &|_, _| Some(0),
                0,
            );
            let runs: Vec<_> = runs.into_iter().filter(|r| r.slot == 1).collect();
            assert_eq!(runs.len(), 1);
            Projection(
                vec![(
                    Ref::Node(lift),
                    vec![(place, Ref::Node(ground), 0)],
                    Vec::new(),
                    runs,
                    Vec::new(),
                    Vec::new(),
                )],
                Vec::new(),
                None,
                None,
                Vec::new(),
            )
        };
        let mut slots = Slots::new();
        projected(Vec3::ZERO)
            .install(&mut slots, &BTreeMap::new(), None)
            .unwrap();
        assert_eq!(slots.runs_changed(), BTreeSet::from([lift]));
        assert!(slots.runs(lift, 1));
        // Moved 10 m east: the run is registered again from there, its trip's end with it; the world is told.
        projected(Vec3::new(10_000_000, 0, 0))
            .install(&mut slots, &BTreeMap::new(), None)
            .unwrap();
        assert_eq!(slots.runs_changed(), BTreeSet::from([lift]));
        assert!(slots.runs(lift, 1), "it still moves after the move");
        assert!(slots.at_stop(lift, 1, None, 0), "boarded at its stop");
        let away = sim::courses::rides::SEAT_STOP + 1_000_000;
        assert!(!slots.at_stop(lift, 1, None, away), "not between stops");
        assert!(slots.boardable_seat(lift, None, away).is_err());
        // Its trip still ends at the next stop: never stuck under way.
        assert!(slots.trip_ended(away).is_empty());
        let far = sim::courses::rides::SEAT_STOP + 40_000_000;
        assert_eq!(
            slots.trip_ended(far).len(),
            1,
            "the trip ends at the far stop"
        );
    }

    /// #10360: an undo that brings a ride back files its places and their runs, as a creator's placing of it does, and one
    /// that takes it away leaves none.
    #[test]
    fn i10360_a_ride_an_undo_brings_back_runs_again() {
        use replica::effects::{Actor, Cause, ChangeRec, Effect, Envelope, Rest};
        use replica::encode::Name;
        use replica::ids::Scope;
        use replica::pose::{Frame, Pose, Support};
        use replica::rules::json;
        use replica::world_model::Audience;
        // The cable car's own entry (content, read as data).
        let entry = json::parse(include_str!(
            "../../../../content/kinds/rides/cable_car.json"
        ));
        let entries = Json::Obj(vec![("eden:cable_car".into(), entry.unwrap())]);
        let mut f = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
        let Json::Obj(top) = &mut f else {
            panic!("facts")
        };
        let row = format!(
            r#"{{"ref":"core-cable-car@1","hash":"{}","name":"core:cable_car","form":"point"}}"#,
            "14".repeat(32)
        );
        let kinds = top.iter_mut().find(|(k, _)| k == "kinds");
        let Some((_, Json::Arr(kinds))) = kinds else {
            panic!("kinds")
        };
        kinds.push(json::parse(&row).unwrap());
        let im = import_eden::load(&f.to_json()).expect("the world loads");
        let ground = im.nodes["ground"];
        let kind = im.rules.kinds.keys().find(|k| plain(k) == "eden:cable_car");
        let kind = Name::new(kind.expect("its kind")).unwrap();
        let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
        let next = im.tree.to_state().next;
        let mut copy = Replica::restored(header, im.tree.frozen(), next);
        let id = |n| Id::new(Scope([0x10; 16]), n).unwrap();
        let lift = id(1);
        let place = || Change::Create {
            node: lift,
            kind: kind.clone(),
            pose: Pose {
                frame: Frame {
                    node: ground,
                    slot: None,
                },
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: ground,
                    height: 0,
                },
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        };
        let mut slots = Slots::new();
        // One undo that writes `change` by `node`, and how many places the ride has after it, each of which runs.
        let mut undo = |node: Id, change: Change| {
            let effect = Effect {
                envelope: Envelope {
                    sequence: 0,
                    at: 0,
                    cause: Cause::Intent(id(3)),
                    actor: Actor::Creator(id(4)),
                    audience: Audience::Everyone,
                    node,
                },
                body: Body::Changes(vec![ChangeRec {
                    change,
                    rest: Rest::new(),
                }]),
                events: None,
                rest: Rest::new(),
            };
            let part = crate::undo::part_on(&copy, vec![effect]).unwrap();
            let read = Projection::of_undo(&copy, &part, &entries).unwrap();
            copy.apply(&part).unwrap();
            assert_eq!(read.things(&BTreeMap::new()), BTreeSet::from([lift]));
            read.install(&mut slots, &BTreeMap::new(), None).unwrap();
            assert_eq!(slots.runs_changed(), BTreeSet::from([lift]));
            let own: Vec<u64> = slots.places_of(lift).map(|p| p.place.slot).collect();
            assert!(own.iter().all(|&slot| slots.runs(lift, slot)));
            own.len()
        };
        assert_eq!(undo(ground, place()), 2, "its two cabins");
        assert_eq!(undo(lift, Change::Remove { node: lift }), 0);
        assert_eq!(undo(ground, place()), 2, "both again");
    }

    /// #8544: a crate a god places on a free place's stand point (the rehearsal's notice on a game table's second
    /// player's side) is refused by name, the slot and its thing named, with a way out; the same crate placed beside
    /// the stand point, judged the same way, is accepted.
    #[test]
    fn i8544_a_crate_on_a_free_places_stand_point_is_refused_and_beside_it_accepted() {
        use replica::edit::{Edit, Spot, World};
        use replica::effects::Actor;
        use replica::encode::Value;
        use replica::ids::Scope;
        use replica::pose::Support;
        use replica::world_model::Audience;
        use sim::links::Doors;
        use sim::walk::town::Town;

        let im = import_eden::load(&testworld::generate(1, 0).unwrap().text).unwrap();
        let (ground, root) = (im.nodes["ground"], im.nodes["world"]);
        let header = import_eden::header(root, &im.rules).unwrap();
        let next = im.tree.to_state().next;
        let copy = Replica::restored(header.clone(), im.tree.frozen(), next);
        let kinds = im.rules.kinds.clone();
        let mut town = Town::new(im.tree, ground, Doors::new(header, im.rules, next)).unwrap();
        let tree = &town.tree;
        let gh = tree.handle(ground).unwrap();
        let things: Vec<_> = tree
            .children(gh)
            .unwrap_or_default()
            .iter()
            .filter_map(|&c| tree.node(c))
            .filter(|n| n.fields().contains_key(&import_eden::F_SOLIDS))
            .filter_map(|n| Some((n.id(), n.kind().clone(), n.place()?.position)))
            .collect();
        let crate_kind = things[0].1.clone();
        // A thing on the open ground with clear ground a metre from it: its free place's stand point, and clear ground
        // 1.2 m on, where the crate goes beside it.
        const BESIDE: i64 = 1_200_000;
        let (thing, stand) = {
            let view = town.view();
            let clear =
                |p: Vec3| view.stand_near(ground, p, 1, None).is_some() && !view.sealed(ground, p);
            things
                .iter()
                .find_map(|(t, _, o)| {
                    (-6..=6)
                        .flat_map(|i| (-6..=6).map(move |j| (i, j)))
                        .map(|(i, j)| Vec3::new(o.x + i * 200_000, 0, o.z + j * 200_000))
                        .find(|&p| clear(p) && clear(Vec3::new(p.x + BESIDE, 0, p.z)))
                        .map(|p| (*t, p))
                })
                .expect("a thing with clear ground beside it")
        };
        let mut slots = Slots::new();
        slots
            .add(PlaceAt {
                thing,
                place: replica::moves::Place {
                    slot: 2,
                    height: 0,
                    stand: [0, 0],
                },
                point: stand,
                facing: Quat::IDENTITY,
                floor: ground,
                more: Vec::new(),
                turns: Vec::new(),
                yaw: 0,
            })
            .unwrap();
        let creator = Id::new(Scope([0x85; 16]), 1).unwrap();
        // A 0.4 m crate, 1 m tall, at `x` m east of the stand point.
        let judge = |x: i64| {
            let int = |n: i64| {
                u64::try_from(n).map_or_else(|_| Value::Nint(n.unsigned_abs() - 1), Value::Uint)
            };
            let solid = Value::Array([0, 0, 200, 200, 0, 0, 1_000, 5, 0].map(int).to_vec());
            let op = Op::Place {
                name: 1,
                kind: crate_kind.clone(),
                parent: Ref::Node(ground),
                at: Spot {
                    slot: None,
                    position: Vec3::new(stand.x + x, 0, stand.z),
                    orientation: Quat::IDENTITY,
                    support: Support::Surface {
                        surface: ground,
                        height: 0,
                    },
                },
                audience: Audience::Everyone,
                fields: BTreeMap::from([(import_eden::F_SOLIDS, Value::Array(vec![solid]))]),
            };
            let checked = replica::edit::check(
                Edit {
                    claim: None,
                    intent: Id::new(Scope([0x85; 16]), 2).unwrap(),
                    actor: Actor::Creator(creator),
                    planned: copy.version(),
                    ops: vec![op],
                },
                &copy,
                &World {
                    creator,
                    kinds: kinds.clone(),
                },
            )
            .expect("checked");
            let known = sim::edit::safety::Known::of(&town);
            let planned = sim::edit::plan_on(checked, &copy, &known).expect("planned");
            let near = planned.guard().near().any(|t| t == thing);
            let (places, _) = Projection::prepare(
                &copy,
                &planned,
                &Json::Obj(Vec::new()),
                Minter::new(Scope([0x86; 16])),
            )
            .expect("prepared");
            (
                near,
                places.check(&slots, &sim::controller::Controller::new(), copy.tree()),
            )
        };
        let (near, on) = judge(0);
        assert!(near, "the place's thing is near the crate");
        let why = on.expect_err("a crate on the free place's stand point is refused");
        assert_eq!(why.name, FREE_PLACE_BLOCKED, "{}", why.detail);
        assert!(
            why.detail.contains("slot 2 of the ")
                && why.detail.contains("is free")
                && why.detail.contains("would cover")
                && why
                    .detail
                    .contains("fix: place it elsewhere, clear of that stand point"),
            "{}",
            why.detail
        );
        let (near, beside) = judge(BESIDE);
        assert!(
            near,
            "the place's thing is near the crate beside it, so it was judged"
        );
        assert_eq!(beside, Ok(()), "a crate beside the stand point is accepted");
    }

    /// #8385: a thing moved by ordinary acts has its places where it rests now. A chair that stands in the hall while
    /// its place is still registered on the open ground (where it stood before it was carried in) is registered again
    /// on the hall's floor, at its point and facing there, exactly as a start registers it (`places::register`, so a
    /// world opened again agrees). A chair still in a slot of another thing (held, not yet set down) keeps the places
    /// it had, and so does a chair nobody moved.
    #[test]
    fn i8385_a_moved_things_places_are_where_it_rests_now_and_a_held_things_stay() {
        use replica::rules::json;
        let mut f = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
        let Json::Obj(top) = &mut f else {
            panic!("facts")
        };
        let kind = |name: &str, n: u8| {
            json::parse(&format!(
                r#"{{"ref":"core-{name}@1","hash":"{}","name":"core:{name}","form":"point"}}"#,
                format!("{n:02x}").repeat(32)
            ))
            .unwrap()
        };
        let on_ground = |id: &str, kind: &str, [x, z]: [i64; 2], more: &str| {
            json::parse(&format!(
                r#"{{"id":"{id}","def":"core-{kind}@1","ref":"core-{kind}@1","parent":null,"pose":[{x},0,{z},0],
                    "world":[{x},0,{z},0],"scale_ppm":1000000,"name":"{id}"{more}}}"#
            ))
            .unwrap()
        };
        for (k, v) in top.iter_mut() {
            match (k.as_str(), v) {
                ("kinds", Json::Arr(a)) => {
                    a.push(kind("chair", 0x85));
                    a.push(kind("table", 0x86));
                }
                ("things", Json::Arr(a)) => {
                    // In the hall's foyer, turned a quarter: where it was carried and set down.
                    a.push(
                        json::parse(
                            r#"{"id":"chair-moved","def":"core-chair@1","ref":"core-chair@1","parent":"hall",
                                "slot":{"room":"hall"},"pose":[5000,0,-14000,90000],"scale_ppm":1000000,
                                "name":"chair-moved"}"#,
                        )
                        .unwrap(),
                    );
                    a.push(on_ground("chair-still", "chair", [-10_000, 10_000], ""));
                    // Its kind admits a thing in the slot (the other table's row says so), and it gives the slot no
                    // point, as a hand and a crew's frame give none.
                    a.push(on_ground("table", "table", [10_000, 10_000], ""));
                    a.push(on_ground(
                        "table-other",
                        "table",
                        [14_000, 10_000],
                        r#","slots":[{"n":1,"id":"top","kind":"surface","at":[0,750,0],"yaw":0,"capacity":4}]"#,
                    ));
                    a.push(
                        json::parse(
                            r#"{"id":"chair-held","def":"core-chair@1","ref":"core-chair@1","parent":"table",
                                "slot":{"n":1,"id":"top"},"pose":[0,750,0,0],"world":[10000,750,10000,0],
                                "scale_ppm":1000000,"name":"chair-held"}"#,
                        )
                        .unwrap(),
                    );
                }
                _ => {}
            }
        }
        let im = import_eden::load(&f.to_json()).expect("the world loads");
        let (ground, hall) = (im.nodes["ground"], im.nodes["hall/floor-0"]);
        let (moved, still, held) = (
            im.nodes["chair-moved"],
            im.nodes["chair-still"],
            im.nodes["chair-held"],
        );
        let live = im.tree.frozen();
        assert_eq!(rests(&live, ground, moved), Some(true));
        assert_eq!(rests(&live, ground, still), Some(true));
        assert_eq!(rests(&live, ground, held), Some(false), "no point: carried");
        let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
        let next = im.tree.to_state().next;
        let doors = sim::links::Doors::new(header, im.rules, next);
        let mut town = sim::walk::town::Town::new(im.tree, ground, doors).unwrap();
        let entry =
            json::parse(include_str!("../../../../content/kinds/seating/chair.json")).unwrap();
        let kinds = [("eden:chair".to_owned(), entry.clone())];
        // What a start registers: each chair where it stands in the tree.
        let (fresh, ..) = crate::places::register(&mut town, &kinds);
        let fresh = |thing: Id| {
            fresh
                .iter()
                .find(|p| p.thing == thing)
                .unwrap_or_else(|| panic!("a start registers a place"))
                .clone()
        };
        assert_eq!(fresh(moved).floor, hall, "the hall's floor");
        assert_eq!(fresh(still).floor, ground);
        // The table as it was before the carry: the moved chair and the held one each still registered on the open
        // ground, 30 m and 40 m from the chair nobody moved.
        let stale = |thing: Id, east: i64| {
            let was = fresh(still);
            PlaceAt {
                thing,
                point: Vec3::new(was.point.x + east, was.point.y, was.point.z),
                ..was
            }
        };
        let (moved_was, held_was) = (stale(moved, 30_000_000), stale(held, 40_000_000));
        let mut slots = Slots::new();
        for p in [fresh(still), moved_was.clone(), held_was.clone()] {
            slots.add(p).expect("a place");
        }
        let c = sim::controller::Controller::new();
        let entries = Json::Obj(kinds.to_vec());
        let (asked, none) = (BTreeSet::from([moved, held]), BTreeSet::new());
        let again = follow(&mut slots, &mut town, &c, &live, &entries, (&asked, &none));
        assert_eq!(again, BTreeSet::from([moved]), "the one set down");
        let now = slots.place(moved).expect("its place").clone();
        assert_eq!(now.floor, hall, "on the floor it rests on now");
        assert_ne!(now.point, moved_was.point);
        assert_eq!(now, fresh(moved), "as a start registers it where it stands");
        assert_eq!(slots.place(held), Some(&held_was), "held: as it was");
        assert!(
            slots.withheld(held) && !slots.withheld(moved),
            "#8726: a held thing's places are not offered"
        );
        // Moved while in use, then taken up: read once, not again each tick; setting it down asks again.
        slots.moved_in_use(held);
        follow(&mut slots, &mut town, &c, &live, &entries, (&none, &none));
        assert!(slots.to_read_again(&c).is_empty() && slots.withheld(held));
        // Opened again with the chair still held, the world offers the same places.
        let mut opened = Slots::new();
        for thing in [moved, still] {
            opened.add(fresh(thing)).expect("a place");
        }
        opened.add(held_was.clone()).expect("a place");
        withhold_carried(&mut opened, &live, ground);
        assert!(opened.withheld(held) && !opened.withheld(moved) && !opened.withheld(still));
        assert_eq!(slots.place(still), Some(&fresh(still)), "not moved");
        assert_eq!(slots.places(), 3);
        // Asked again, nothing changes: the places already follow the tree.
        let again = follow(&mut slots, &mut town, &c, &live, &entries, (&asked, &none));
        assert_eq!(again, BTreeSet::from([moved]));
        assert_eq!(slots.place(moved), Some(&now));
    }

    /// #8726 case 4: a chair put into a slot that has a point, of a thing at rest, has its place there, as a start
    /// registers it.
    #[test]
    fn i8726_places_follow_into_a_resting_slot() {
        follows_as_a_start_reads(false);
    }

    /// #8726 case 5: a chair moved while a body was in it has its place where it now rests once the body has left, though
    /// nothing moves it again.
    #[test]
    fn i8726_a_place_that_could_not_follow_is_read_again_once_free() {
        follows_as_a_start_reads(true);
    }

    /// Two chairs, each registered 20 m from where it now rests: one in a resting thing's slot, one on the ground with a
    /// body in it. Both are moved; the body leaves; a tick passes in which nothing moves. Asserts the place of the one in
    /// use (`used`), or of the one in the slot, is the one a start registers.
    fn follows_as_a_start_reads(used: bool) {
        use replica::ids::Scope;
        use replica::rules::json;
        let leg = |n: &str| replica::bodies::Resource {
            name: replica::encode::Name::new(n).expect("a fixed name"),
            class: replica::bodies::Class::Locomotion,
            slot: None,
        };
        let family = replica::bodies::Family {
            name: replica::encode::Name::new("souls:humanoid").expect("a fixed name"),
            resources: vec![leg("souls:leg-left"), leg("souls:leg-right")],
        };
        let mut f = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
        let Json::Obj(top) = &mut f else {
            panic!("facts")
        };
        for (k, v) in top.iter_mut() {
            let (name, Json::Arr(a)) = (k.as_str(), v) else {
                continue;
            };
            let rows: &[&str] = match name {
                "kinds" => &[
                    r#"{"ref":"core-chair@1","hash":"8787878787878787878787878787878787878787878787878787878787878787","name":"core:chair","form":"point"}"#,
                    r#"{"ref":"core-table@1","hash":"8888888888888888888888888888888888888888888888888888888888888888","name":"core:table","form":"point"}"#,
                ],
                "things" => &[
                    r#"{"id":"stand","def":"core-table@1","ref":"core-table@1","parent":null,"pose":[10000,0,10000,0],"world":[10000,0,10000,0],"scale_ppm":1000000,"name":"stand","slots":[{"n":1,"id":"top","kind":"surface","at":[0,100,0],"yaw":0,"capacity":4}]}"#,
                    r#"{"id":"put","def":"core-chair@1","ref":"core-chair@1","parent":"stand","slot":{"n":1,"id":"top"},"pose":[0,100,0,0],"world":[10000,100,10000,0],"scale_ppm":1000000,"name":"put"}"#,
                    r#"{"id":"sat","def":"core-chair@1","ref":"core-chair@1","parent":null,"pose":[-10000,0,10000,0],"world":[-10000,0,10000,0],"scale_ppm":1000000,"name":"sat"}"#,
                ],
                _ => &[],
            };
            a.extend(rows.iter().map(|r| json::parse(r).unwrap()));
        }
        let im = import_eden::load(&f.to_json()).expect("the world loads");
        let (ground, put, sat) = (im.nodes["ground"], im.nodes["put"], im.nodes["sat"]);
        let live = im.tree.frozen();
        let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
        let next = im.tree.to_state().next;
        let doors = sim::links::Doors::new(header, im.rules, next);
        let mut town = sim::walk::town::Town::new(im.tree, ground, doors).unwrap();
        let entry =
            json::parse(include_str!("../../../../content/kinds/seating/chair.json")).unwrap();
        let kinds = [("eden:chair".to_owned(), entry)];
        let (fresh, ..) = crate::places::register(&mut town, &kinds);
        let entries = Json::Obj(kinds.to_vec());
        // Each was registered 20 m east of where it now rests.
        let mut slots = Slots::new();
        for p in &fresh {
            let mut was = p.clone();
            was.point.x += 20_000_000;
            slots.add(was).expect("a place");
        }
        let now = |thing: Id| fresh.iter().find(|p| p.thing == thing).expect("a start's");

        // A body in the chair as it was moved.
        let body = Id::new(Scope([0x87; 16]), 1).unwrap();
        let mut c = sim::controller::Controller::new();
        let at = now(sat).stand().expect("a stand point");
        let on = town
            .view()
            .surfaces()
            .get(&ground)
            .expect("the ground")
            .place(
                body,
                replica::pose::Frame {
                    node: ground,
                    slot: None,
                },
                at,
                Quat::IDENTITY,
            )
            .expect("placed");
        c.add(family, on).expect("added");
        slots
            .restore(
                &mut c,
                body,
                (sat, None),
                None,
                None,
                sim::controller::Stance::Sit,
                0,
            )
            .expect("seated");

        follow(
            &mut slots,
            &mut town,
            &c,
            &live,
            &entries,
            (&BTreeSet::from([put, sat]), &BTreeSet::new()),
        );
        if !used {
            assert_eq!(
                slots.place(put),
                Some(now(put)),
                "in a resting slot: as a start reads it"
            );
            return;
        }
        assert_eq!(slots.holder(sat), Some(body), "still in it");
        // An edit that touches it is told who is in what, and what to do instead.
        let show = replica::world_model::show;
        let who = format!("Soul {} sits in the chair {}", show(body), show(sat));
        let told = |rest| in_use_text(&[sat], rest, &slots, &c, &live);
        assert_eq!(
            told(false),
            format!(
                "{who}; fix: wait until it is free, then send the edit again, or edit something else meanwhile"
            )
        );
        assert!(told(true).ends_with(", or send the edit without it now"));
        slots.release_body(body);
        // The next tick: nothing moved.
        let none = BTreeSet::new();
        follow(&mut slots, &mut town, &c, &live, &entries, (&none, &none));
        assert_eq!(
            slots.place(sat),
            Some(now(sat)),
            "the sitter left: as a start reads it"
        );
    }
}
