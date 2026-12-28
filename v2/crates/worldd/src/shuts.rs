//! What an edit shuts off (#11342): a thing whose own point a body could stand at before it (a window, a shelf, a board)
//! and cannot after it, a place nobody can walk to any more, a doorway, stair or ladder nobody passes any more, and a
//! floor no walk reaches any more. The edit goes through as it would; its answer says so, and so does a check's.
//!
//! - **Open before and shut after.** Each is judged on the checker's town and on the ground the edit leaves, by the rules
//!   a start judges by ([`crate::no_reach`], [`crate::places`], the walk map's links), so what an answer names is what
//!   the next start would list. What the edit puts down new was never open, and is not named.
//! - **Only what it can have shut** is judged: the things near a box it newly stands, those on ground it shut
//!   ([`sim::routes::shut`]) and those it moves or changes itself.
//! - No kind is named here; what a kind's forms walk to, its entry says.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use replica::ids::Id;
use replica::intents::NextStep;
use replica::kinds::solid::Solid;
use replica::pose::Vec3;
use replica::rules::json::Value as Json;
use replica::tree::Tree;
#[cfg(doc)]
use sim::edit::Planned;
use sim::edit::safety::Guard;
use sim::ground::{BODY_HIGH, HUMAN_RADIUS, STEP};
use sim::links::Kind;
use sim::routes::shut::Shut;
use sim::slots::PlaceAt;
use sim::walk::town::{Town, View};

use crate::edit_places::{Decks, places_of};

/// How far from a point ground may lie that says whether a body stands near it, µm: the reach a walk to it may end within,
/// and a body's width.
const ABOUT: i64 = skills::form_runner::REACH + 1_000_000;

/// The points the forms of each kind walk to ([`crate::no_reach::walk_points`]), read once for an entry the world
/// serves and once for the record of a kind its creator defined.
#[derive(Default)]
pub struct Points {
    by: BTreeMap<String, Arc<Used>>,
    /// Those of the creator's kinds the world defines, by full name: it holds the hash of the record, so what was read
    /// of one stays true.
    own: BTreeMap<String, Arc<Used>>,
}

/// Where bodies stand to use a thing of a kind.
#[derive(Debug, Default)]
struct Used {
    points: Vec<Point>,
    /// No point or place of its lies farther than this from its origin, µm, with the reach a place is boarded from.
    far: i64,
}

/// A point of a kind: the forms that walk to it, its name and where it is in the kind's axes.
type Point = (Vec<String>, String, Vec3);

impl Points {
    pub fn of(entries: &Json) -> Points {
        let mut out = Points::default();
        for (kind, entry) in entries.obj().unwrap_or(&[]) {
            out.by.insert(kind.clone(), Arc::new(used(entry)));
        }
        out
    }

    /// Reads the kinds `tree` defines that were not read yet and lets go of those it defines no more: one look over
    /// the root's children for an edit, however many things there are of them.
    pub fn defined_in(&mut self, tree: &Tree) {
        use replica::encode::Value;
        use replica::kinds::defined;
        let mut was = std::mem::take(&mut self.own);
        let root = tree.children(tree.root()).unwrap_or(&[]);
        let nodes = root.iter().filter_map(|h| tree.node(*h));
        for n in nodes.filter(|n| defined::is_definition(n.kind().as_str())) {
            let (Some(full), Some(Value::Bytes(bytes))) =
                (defined::named(n.fields()), n.fields().get(&defined::ENTRY))
            else {
                continue;
            };
            let read = || defined::stored(full, bytes).map(|d| Arc::new(used(&d.entry)));
            if let Some(used) = was.remove(full).or_else(read) {
                self.own.insert(full.to_owned(), used);
            }
        }
    }

    /// Those of a thing of `kind` with `fields`: of the entry it is served by, else of its creator's kind's.
    fn on(&self, kind: &str, fields: &BTreeMap<u64, replica::encode::Value>) -> Arc<Used> {
        let served = self.by.get(import_eden::entry_name(kind, fields));
        served
            .or_else(|| self.own.get(kind))
            .cloned()
            .unwrap_or_default()
    }
}

/// From a length along one axis, mm, to one no point made of such lengths lies beyond, µm: along all three, and from a
/// place's point to where one stands for it.
fn beyond(most: i64) -> i64 {
    most.saturating_mul(6 * 1_000)
}

fn used(entry: &Json) -> Used {
    /// The greatest number of `v`, which holds lengths in mm.
    fn most(v: &Json) -> i64 {
        match v {
            Json::Int(n) => i64::try_from(n.unsigned_abs()).unwrap_or(i64::MAX),
            Json::Arr(all) => all.iter().map(most).max().unwrap_or(0),
            Json::Obj(all) => {
                let mm = all.iter().filter(|(k, _)| k.ends_with("_mm"));
                let deep = |v: &&Json| matches!(v, Json::Obj(_));
                let more = all.iter().map(|(_, v)| v).filter(deep);
                mm.map(|(_, v)| v).chain(more).map(most).max().unwrap_or(0)
            }
            _ => 0,
        }
    }
    let of = ["points", "slots", "geometry"].map(|k| entry.get(k).map_or(0, most));
    let far = beyond(of.into_iter().max().unwrap_or(0));
    let points = points_of(entry);
    Used { points, far }
}

/// [`Used::far`] for the places a thing lists itself.
fn own_far(fields: &BTreeMap<u64, replica::encode::Value>) -> i64 {
    use replica::encode::Value;
    let mm = |v: &Value| match v {
        Value::Uint(n) | Value::Nint(n) => i64::try_from(*n).unwrap_or(i64::MAX),
        _ => 0,
    };
    // Its number, and then where it is.
    let row = |r: &Value| match r {
        Value::Array(r) => r.iter().skip(1).take(3).map(mm).max().unwrap_or(0),
        _ => 0,
    };
    match fields.get(&import_eden::F_SLOTS) {
        Some(Value::Array(rows)) => beyond(rows.iter().map(row).max().unwrap_or(0)),
        _ => 0,
    }
}

fn points_of(entry: &Json) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::new();
    let mut seen = BTreeSet::new();
    for (form, point, at) in crate::no_reach::walk_points(entry) {
        // A form's first own point is the one it is judged by.
        if !seen.insert(form.clone()) {
            continue;
        }
        match out.iter_mut().find(|(_, p, q)| *p == point && *q == at) {
            Some((forms, ..)) => forms.push(form),
            None => out.push((vec![form], point, at)),
        }
    }
    out
}

/// A thing's form that walked to a point of it before the edit and finds no way there after it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Form {
    pub thing: Id,
    pub form: String,
    pub why: &'static str,
}

/// What an edit shuts.
#[derive(Debug, Default)]
pub struct Shuts {
    /// The forms of things whose point no body reaches any more, in thing and form order.
    pub forms: Vec<Form>,
    /// The places of things (thing and slot) nobody can walk to any more.
    pub places: BTreeSet<(Id, u64)>,
    /// The doorways, stairs, ramps and ladders nobody passes any more.
    pub links: BTreeSet<Id>,
    /// The floors no walk reaches any more.
    pub floors: BTreeSet<Id>,
}

impl Shuts {
    pub fn is_empty(&self) -> bool {
        self.forms.is_empty()
            && self.places.is_empty()
            && self.links.is_empty()
            && self.floors.is_empty()
    }
}

/// What the edit shuts whose guard is `guard`: `before` the ground it is made on, `after` the ground it leaves, each with
/// the world's entry as a start on it takes it ([`Town::enter_anew`]); `points` those of the kinds of `entries`.
pub fn of(
    before: &mut Town,
    after: &mut Town,
    guard: &Guard,
    entries: &Json,
    points: &mut Points,
) -> Shuts {
    points.defined_in(&before.tree);
    let mut out = Shuts::default();
    let cut = match (before.entry(), after.entry()) {
        (Some(was), Some(is)) => after.map.shut_since(&before.map, was, is),
        _ => Shut::default(),
    };
    out.links = links_shut(before, after);
    let tree = before.tree.frozen();
    let (ground, now) = (before.ground, after.tree.frozen());
    let near = Near::of(guard, &cut);
    let (mut walks, mut near_places, mut places) = (Vec::new(), Vec::new(), Vec::new());
    {
        let view = after.view();
        let mut frames = Frames::new(&tree, ground);
        let decks = Decks::of(&now, Some(ground));
        let everything = guard.stands().map(|(_, stood)| stood.iter());
        let touched = guard.touched();
        for (&thing, &(on, origin)) in everything.into_iter().flatten() {
            // One the edit takes away is not shut off by it.
            let (Some(n), Some(_)) = (still(&tree, thing), now.handle(thing)) else {
                continue;
            };
            let moved = touched.contains(&thing);
            let mut by = |floor: Id, at: Vec3, reach: i64| {
                moved || near.holds(&mut frames, floor, at, reach)
            };
            let used = points.on(n.kind().as_str(), n.fields());
            if !by(on, origin, used.far.max(own_far(n.fields()))) {
                continue;
            }
            for p in &used.points {
                let at = view.on_floor(thing, p.2);
                if at.is_some_and(|(floor, at, _)| !by(floor, at, 0)) {
                    continue;
                }
                if let Some(why) = why(&view, thing, p.2, &cut) {
                    walks.push((thing, p.clone(), why));
                }
            }
            for (place, reach) in places_of(&decks, thing, entries) {
                // That nobody boards a boat the edit itself moved is said where it is put down
                // ([`crate::edit_places::nobody_boards`]).
                if moved && reach > 0 {
                    continue;
                }
                let ends = place.walk_end();
                if !by(place.floor, ends.unwrap_or(place.point), reach) {
                    continue;
                }
                near_places.push((place, reach));
            }
        }
    }
    let mut filed = Filed::default();
    for (place, reach) in near_places {
        let at = (place.thing, place.place.slot);
        if cut.floors.contains(&place.floor) || !filed.reached(after, place, reach) {
            places.push(at);
        }
    }
    {
        let view = before.view();
        for (thing, (forms, _, at), why) in walks {
            if crate::no_reach::why(&view, thing, at).is_none() {
                let shut = |form| Form { thing, form, why };
                out.forms.extend(forms.into_iter().map(shut));
            }
        }
    }
    out.forms.sort();
    let mut filed = Filed::default();
    let decks = Decks::of(&tree, Some(ground));
    for (thing, slot) in places {
        let was = places_of(&decks, thing, entries);
        let was = was.into_iter().find(|(p, _)| p.place.slot == slot);
        if was.is_some_and(|(p, reach)| filed.reached(before, p, reach)) {
            out.places.insert((thing, slot));
        }
    }
    out.floors = cut.floors;
    out
}

/// A thing as it stands in `tree`; none for one on a course that reads, which a start judges
/// nowhere (one ended is a thing standing where it was put).
fn still(tree: &Tree, thing: Id) -> Option<replica::tree::NodeRef<'_>> {
    let n = tree.handle(thing).and_then(|h| tree.node(h))?;
    let course = n.fields().get(&replica::schedule::F_COURSE);
    let runs = course.and_then(replica::schedule::course::Course::read);
    runs.is_none().then_some(n)
}

/// What a body needs to come and go at both ends of the ways that `shuts` names, boxes on the open ground of `before`, the
/// world with them open: each as wide as the way, a body's width beyond its end and up to its middle.
pub fn ways(shuts: &Shuts, before: &Town) -> Vec<Solid> {
    /// How far beyond its end a body stands clear of what is there, µm.
    const BEYOND: i64 = 2 * HUMAN_RADIUS * 1_000 + 100_000;
    let mut frames = Frames::new(&before.tree, before.ground);
    let links = before.buildings.iter().flat_map(|b| &b.links);
    let mut out = Vec::new();
    for l in links.filter(|l| shuts.links.contains(&l.id)) {
        let mut end = |k: usize| {
            let e = l.ends[k].as_ref()?;
            frames.on_ground(e.floor, e.middle())
        };
        let (Some(a), Some(b)) = (end(0), end(1)) else {
            continue;
        };
        for (from, to) in [(a, b), (b, a)] {
            let d = [to.x - from.x, to.z - from.z];
            let long = (d[0] * d[0] + d[1] * d[1]).isqrt().max(1);
            // `by` along the way and `side` across it.
            let at = |by: i64, side: i64| {
                [
                    to.x + (d[0] * by - d[1] * side) / long,
                    to.z + (d[1] * by + d[0] * side) / long,
                ]
            };
            // To its middle: the two ends' boxes are the whole way, a flight of stairs too.
            let (back, half) = (-long / 2, l.width / 2);
            out.push(Solid {
                ring: [
                    at(back, -half),
                    at(BEYOND, -half),
                    at(BEYOND, half),
                    at(back, half),
                ],
                y0: to.y + STEP * 1_000,
                y1: to.y + BODY_HIGH * 1_000,
            });
        }
    }
    out
}

/// What a receipt or a check names beside its words when the edit shuts something off.
pub const SHUTS_OFF: &str = "souls:shuts-off";
/// The most that the words name; the rest is counted.
const NAMED: usize = 3;

/// `shuts` in words for whoever asked for the edit or for its check, and the name they go by ([`SHUTS_OFF`]): each floor,
/// link and thing in turn, with what the edit puts, moves or takes away nearest to it. `hidden` ones are counted and not
/// named. `clear`: where the edit can put its thing instead ([`Planned::clear_of`]). None for none.
pub fn said(
    shuts: &Shuts,
    (before, after): (&Town, &Town),
    guard: &Guard,
    hidden: &dyn Fn(Id) -> bool,
    clear: Option<&NextStep>,
) -> Option<(&'static str, String)> {
    let mut frames = Frames::new(&before.tree, before.ground);
    let stood = guard.stands().map(|(_, stood)| stood);
    let place = |thing: &Id| stood.and_then(|s| s.get(thing)).copied();
    let things: BTreeSet<Id> = (shuts.forms.iter().map(|f| f.thing))
        .chain(shuts.places.iter().map(|(t, _)| *t))
        .collect();
    let mut on: BTreeMap<Id, usize> = BTreeMap::new();
    let mut apart = Vec::new();
    for t in &things {
        match place(t).filter(|(node, _)| shuts.floors.contains(node)) {
            Some((floor, _)) => *on.entry(floor).or_default() += 1,
            None => apart.push(*t),
        }
    }
    // Each with the node it is named by, and where it is on the open ground.
    let mut all: Vec<(Id, String, Option<Vec3>)> = Vec::new();
    let of = |thing: Id| called(&before.tree, thing);
    let links = || {
        let all = before.buildings.iter();
        all.flat_map(|b| b.links.iter().filter(|l| shuts.links.contains(&l.id)))
    };
    for floor in &shuts.floors {
        let mut b = before.buildings.iter();
        let b = b.find(|b| b.floors.contains_key(floor)).map(|b| b.thing);
        let what = match on.get(floor) {
            None => String::new(),
            Some(1) => " with 1 thing on it".to_owned(),
            Some(n) => format!(" with {n} things on it"),
        };
        let end = links().flat_map(|l| l.ends.iter().flatten());
        let end = end.filter(|e| e.floor == *floor).map(|e| e.middle()).next();
        let at = frames.on_ground(*floor, end.unwrap_or(Vec3::ZERO));
        let thing = b.unwrap_or(*floor);
        all.push((thing, format!("a floor of {}{what}", of(thing)), at));
    }
    for l in links() {
        let end = l.ends.iter().flatten().next();
        let at = end.and_then(|e| frames.on_ground(e.floor, e.middle()));
        let words = format!("the {} of {}", l.kind.called(), of(l.owner));
        all.push((l.owner, words, at));
    }
    for t in apart {
        let at = place(&t).and_then(|(node, at)| frames.on_ground(node, at));
        all.push((t, of(t), at));
    }
    let count = all.len();
    all.retain(|(thing, ..)| !hidden(*thing));
    all.truncate(NAMED);
    let made = Made::of(before, after, guard, &mut frames, hidden);
    let by: Vec<Option<String>> = all.iter().map(|(.., at)| made.nearest((*at)?)).collect();
    let one = by.iter().all(|b| *b == by[0]);
    let mut words: Vec<String> = (all.iter().zip(&by))
        .map(|((_, what, _), by)| match by {
            Some(by) if !one => format!("{what} (nearest change: {by})"),
            _ => what.clone(),
        })
        .collect();
    let more = count - words.len();
    match (more, words.is_empty()) {
        (0, _) => {}
        (n, false) => words.push(format!("{n} more")),
        (1, true) => words.push("a thing not everyone may see".to_owned()),
        (n, true) => words.push(format!("{n} things not everyone may see")),
    }
    let last = words.pop()?;
    let words = match words.is_empty() {
        true => last,
        false => format!("{} and {last}", words.join(", ")),
    };
    let by = by.first().cloned().flatten().filter(|_| one);
    let by = by.map(|by| format!("; nearest change: {by}"));
    let to = match clear {
        Some(NextStep::Put { at, .. }) => {
            let [x, y, z] = at.map(crate::edit_places::metres);
            format!("put it at ({x}, {y}, {z}) m")
        }
        _ => "put that elsewhere".to_owned(),
    };
    let words = format!(
        "it shuts off, open until now: {words}{}; next: {to}, or leave it",
        by.unwrap_or_default()
    );
    let words = replica::intents::answer_detail(&words)?;
    Some((SHUTS_OFF, words))
}

/// What an edit puts, moves or takes away, each with where it is on the open ground (its extent, and from what height to
/// what height, µm).
struct Made(Vec<([i64; 4], [i64; 2], String)>);

impl Made {
    /// The boxes it newly stands; with none, what it moves, changes or takes away, where that stood.
    fn of(
        before: &Town,
        after: &Town,
        guard: &Guard,
        frames: &mut Frames<'_>,
        hidden: &dyn Fn(Id) -> bool,
    ) -> Made {
        let mut out = Vec::new();
        let Some((new, stood)) = guard.stands() else {
            return Made(out);
        };
        for (thing, s) in new {
            let e = around(&s.ring);
            let known = before.tree.handle(thing).is_some();
            let words = match known {
                true if hidden(thing) => continue,
                true => called(&before.tree, thing),
                // Its id is minted as the edit is written, and a check writes none: by where the edit puts it.
                false => {
                    let kind = kind_of(&after.tree, thing);
                    let n = after.tree.handle(thing).and_then(|h| after.tree.node(h));
                    let at = n.and_then(|n| match n.fields().contains_key(&import_eden::F_LINE) {
                        // Laid along a line, its own place says nothing: by the box.
                        true => Some([e[0] + (e[2] - e[0]) / 2, e[1] + (e[3] - e[1]) / 2]),
                        false => n.place().map(|p| [p.position.x, p.position.z]),
                    });
                    let m = crate::edit_places::metres;
                    let at = at.map(|[x, z]| format!(" at ({}, {}) m", m(x), m(z)));
                    format!("the new {kind}{}", at.unwrap_or_default())
                }
            };
            out.push((e, [s.y0, s.y1], words));
        }
        if out.is_empty() {
            for thing in guard.touched().iter().filter(|t| !hidden(**t)) {
                let at = stood
                    .get(thing)
                    .and_then(|&(n, at)| frames.on_ground(n, at));
                if let Some(p) = at {
                    let words = called(&before.tree, *thing);
                    out.push(([p.x, p.z, p.x, p.z], [p.y, p.y], words));
                }
            }
        }
        Made(out)
    }

    fn nearest(&self, p: Vec3) -> Option<String> {
        let to = |v: i64, [least, most]: [i64; 2]| i128::from((least - v).max(v - most).max(0));
        let off = |([x0, z0, x1, z1], tall, _): &&([i64; 4], [i64; 2], String)| {
            let by = [to(p.x, [*x0, *x1]), to(p.z, [*z0, *z1]), to(p.y, *tall)];
            by.map(|d| d * d).iter().sum::<i128>()
        };
        let near = self.0.iter().min_by_key(off);
        near.map(|(.., words)| words.clone())
    }
}

/// A thing's kind in words and its id.
fn called(tree: &Tree, thing: Id) -> String {
    let id = replica::world_model::show(thing);
    format!("the {} {id}", kind_of(tree, thing))
}

fn kind_of(tree: &Tree, thing: Id) -> String {
    let n = tree.handle(thing).and_then(|h| tree.node(h));
    let words = |k: &str| crate::edit_places::kind_in_words(k);
    n.map_or_else(|| "thing".to_owned(), |n| words(n.kind().as_str()))
}

/// Where an edit can have shut something: near a box it newly stands, and on ground it shut.
struct Near {
    /// Each box's extent on the open ground, and theirs together, µm.
    boxes: Vec<[i64; 4]>,
    joint: Option<[i64; 4]>,
    /// The extents of the ground shut, by the node it is on.
    shut: BTreeMap<Id, Vec<[i64; 4]>>,
}

impl Near {
    fn of(guard: &Guard, cut: &Shut) -> Near {
        let new = guard.stands().map(|(new, _)| new);
        let boxes: Vec<_> = (new.into_iter().flatten())
            .map(|(_, s)| around(&s.ring))
            .collect();
        let joint = boxes.iter().copied().reduce(|a, b| {
            [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ]
        });
        let mut shut: BTreeMap<Id, Vec<[i64; 4]>> = BTreeMap::new();
        for (node, e) in &cut.pieces {
            shut.entry(*node).or_default().push(*e);
        }
        Near { boxes, joint, shut }
    }

    /// Whether `at` of `node` (µm) is within [`ABOUT`] and `more` of any of it. `more` may be as far as a number goes
    /// ([`beyond`]).
    fn holds(&self, frames: &mut Frames<'_>, node: Id, at: Vec3, more: i64) -> bool {
        let by = ABOUT.saturating_add(more);
        let on = |all: &[[i64; 4]], p: Vec3| all.iter().any(|e| holds(&wider(*e, by), p));
        if self.shut.get(&node).is_some_and(|all| on(all, at)) {
            return true;
        }
        let Some(joint) = self.joint else {
            return false;
        };
        let p = frames.on_ground(node, at);
        p.is_some_and(|p| holds(&wider(joint, by), p) && on(&self.boxes, p))
    }
}

/// Points of nodes in the open ground's frame, each node's frame read once.
struct Frames<'a> {
    tree: &'a Tree,
    ground: Id,
    of: BTreeMap<Id, Option<sim::ground::scene::Xform>>,
}

impl<'a> Frames<'a> {
    fn new(tree: &'a Tree, ground: Id) -> Self {
        let of = BTreeMap::new();
        Frames { tree, ground, of }
    }

    fn on_ground(&mut self, node: Id, at: Vec3) -> Option<Vec3> {
        if node == self.ground {
            return Some(at);
        }
        let (t, ground) = (self.tree, self.ground);
        let read = || {
            let (h, g) = (t.handle(node)?, t.handle(ground)?);
            sim::ground::scene::xform_to(t, h, g).ok()
        };
        let x = self.of.entry(node).or_insert_with(read);
        x.as_ref().and_then(|x| x.point(at).ok())
    }
}

/// [`crate::no_reach::why`] after the edit: on a floor it shut, no ground is looked for that a walk reaches.
fn why(view: &View<'_>, thing: Id, at: Vec3, cut: &Shut) -> Option<&'static str> {
    if let Some((floor, p, _)) = view.on_floor(thing, at)
        && cut.floors.contains(&floor)
    {
        let some = view.stand_near(floor, p, skills::form_runner::REACH, None);
        return Some(some.map_or(crate::no_reach::NO_PLACE, |_| crate::no_reach::NOT_REACHED));
    }
    crate::no_reach::why(view, thing, at)
}

/// Places filed as a start files them, with what that reads of a building or a floor kept for the next.
#[derive(Default)]
struct Filed {
    boxes: crate::places::Boxes,
    floors: crate::places::Floors,
}

impl Filed {
    /// Whether a walk on `town` reaches the stand point a start gives `place`, and a body is taken from there onto it
    /// ([`crate::places::ground_looked`]: nothing solid between them).
    fn reached(&mut self, town: &mut Town, mut place: PlaceAt, reach: i64) -> bool {
        let ground = town.ground;
        let kept = (&mut self.boxes, Some(&mut self.floors));
        let view = town.view();
        let walked = crate::places::file(&view, ground, &mut place, reach, kept)
            && place.walk_end().is_ok_and(|at| {
                view.stand_near(place.floor, at, 1, None).is_some() && !view.sealed(place.floor, at)
            });
        let nothing = crate::places::Ground::Nothing;
        walked && crate::places::ground_looked(town, &place, &mut self.boxes).0 != nothing
    }
}

/// The doorways, stairs, ramps and ladders a body could pass before the edit and none can after it; one the edit takes
/// away is not shut by it.
fn links_shut(before: &Town, after: &Town) -> BTreeSet<Id> {
    let links = |t: &Town| -> BTreeMap<Id, bool> {
        let links = t.buildings.iter().flat_map(|b| &b.links);
        let links = links.filter(|l| !matches!(l.kind, Kind::Step | Kind::Wade | Kind::Swim));
        links.map(|l| (l.id, l.blocked.is_some())).collect()
    };
    let was = links(before);
    let shut = |(id, b): (Id, bool)| (b && was.get(&id) == Some(&false)).then_some(id);
    links(after).into_iter().filter_map(shut).collect()
}

/// The extent of a box's corners, µm.
fn around(ring: &[[i64; 2]; 4]) -> [i64; 4] {
    let none = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
    ring.iter().fold(none, |e, p| {
        [
            e[0].min(p[0]),
            e[1].min(p[1]),
            e[2].max(p[0]),
            e[3].max(p[1]),
        ]
    })
}

fn wider(e: [i64; 4], by: i64) -> [i64; 4] {
    [
        e[0].saturating_sub(by),
        e[1].saturating_sub(by),
        e[2].saturating_add(by),
        e[3].saturating_add(by),
    ]
}

fn holds(e: &[i64; 4], p: Vec3) -> bool {
    p.x >= e[0] && p.x <= e[2] && p.z >= e[1] && p.z <= e[3]
}
