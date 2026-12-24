//! Things the world itself moves, in a served world (#10179): a kind whose entry says it `roams` wanders round where a
//! creator put it. It is a thing: no account, no mind, no body of the controller's, so nothing that counts, finds or winds
//! down Souls meets it, and no walker's way is planned round it.
//!
//! - **What is written.** The thing's walk ([`replica::roam::F_ROAM`]) once, when it is placed, and again only when its
//!   ground changes or somebody stands in its ways; a change ([`replica::roam::F_ROAM_NOW`]) when somebody comes along its
//!   way or comes to it. Everybody reads where it is from these and the world's time; nothing is written as it goes.
//! - **What is chosen** is [`sim::roam`]'s: here is its ground (the walkers' own, less what is near a passage or a place
//!   somebody stands at to use a thing) and who is near (the walkers, and the loads being carried).
//! - **What it costs.** A world where no kind roams only looks, each tick, whether one was defined. A thing nobody is near
//!   looks once in ten seconds and writes nothing. It is no due time of the world's: a world falls asleep over it, and as
//!   its walk is read from the time, it has gone on when the world wakes.
//! - **Whose word it is.** A library kind's entry, or a creator's own definition, each revision by itself: the engine's
//!   entries hold only those of a creator's kinds that carry or join something (`engine/physical.rs`).
//! - **A start** reads the walks as the nodes hold them.
//!
//! Its home is where the tree has it, which never changes as it walks: a creator who moves the thing moves its home.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use replica::effects::{Actor, Body as Rec, Cause, Change, Effect, TransferRec};
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::defined;
use replica::kinds::roams::Roams;
use replica::pose::{ControllerInput, Frame, Mode, Quat, Vec3};
use replica::roam::{Doing, F_ROAM, F_ROAM_NOW, Moved, ONE, Reading, between, mix, unit};
use replica::rules::json::Value as Json;
use replica::time::Micros;
use replica::tree::{NodeRef, Tree};
use replica::world_model::show;
use sim::controller::Controller;
use sim::ground::Versions;
use sim::ground::scene::{F_SOLIDS, Xform, xform_to};
use sim::host::Carried;
use sim::mover::{Body, Surface};
use sim::roam::choose::{Choice, holds, in_the_way};
use sim::roam::keep::{Look, Mover, look, next_look, onto, stands};
use sim::roam::{Ground, Still, Wants};
use sim::walk::town::Town;

use crate::bodies::Bodies;

/// The room a walker takes, µm from its middle: what its ground is cut back by.
const ROOM: i64 = 340_000;
/// How far from a place somebody stands at to use a thing it keeps, µm.
const KEEP: i64 = 1_000_000;
/// How much farther from a passage than a walker's stop it keeps, µm.
const PASSAGE: i64 = 400_000;
/// How finely a way is asked for passages and standing places, µm.
const ASKED: i64 = 250_000;
/// How near a walk of the ground must end to where it was sent, µm.
const THERE: i64 = 3_000;
/// How far from the ground there it may have been placed, µm: one on a roof or a table stays.
const LEVEL: i64 = 250_000;
/// Steps of the ground asked in one tick, over all things, before a choice waits for the next: a choice is spread.
const STEPS: usize = 800;
/// Somebody who has not moved for this long stands, µs.
const STANDS: Micros = 4_000_000;
/// The least time between two choices of one thing, µs; and before one that lacks places, or a crowded one, is chosen
/// again as somebody has left.
const CHOOSE_AGAIN: Micros = 20_000_000;
const CROWD_LEFT: Micros = 60_000_000;
/// With this many places it is not crowded.
const ENOUGH: usize = 5;
/// The fastest anybody walks or runs, µm a second: how soon somebody far off could be here.
const FASTEST: i64 = 4_000_000;
/// How far round it somebody matters to its next seconds, µm.
const NEAR: i64 = 25_000_000;
/// How far past its ways the ground and who stands there matter, µm.
const ROUND_IT: i64 = 2_500_000;
/// How far aside of a home that is no walkers' ground its first step goes, µm, the nearest first: against a wall that is
/// always the wall's own side.
const BESIDE: [i64; 4] = [150_000, 300_000, 450_000, 600_000];
/// Eight ways round, thousandths.
const EIGHT: [[i64; 2]; 8] = [
    [0, 1000],
    [707, 707],
    [1000, 0],
    [707, -707],
    [0, -1000],
    [-707, -707],
    [-1000, 0],
    [-707, 707],
];
/// Things first looked at in the same tick look round within this time of it, µs: a start with many of them is no long tick.
const SPREAD: Micros = 1_000_000;
/// What the seeds of a thing's walks, and when it looks, are drawn for.
const TAG_SEED: u64 = 31;
const TAG_LOOK: u64 = 32;

/// What `entry` says of a kind that roams (`roams`, entry section 12), or `None` for one that does not.
pub fn wants_of(entry: &Json) -> Option<Wants> {
    let r = Roams::read(entry).ok()??;
    Some(Wants {
        within: r.within_mm * 1_000,
        speed: r.speed_mm_s * 1_000,
        hurry: r.hurry_mm_s * 1_000,
        rest: r.rest_us,
        half: r.side_mm * 500,
    })
}

fn dist(a: [i64; 2], b: [i64; 2]) -> i64 {
    let d = [0, 1].map(|k| i128::from(b[k]) - i128::from(a[k]));
    (d[0] * d[0] + d[1] * d[1]).isqrt() as i64
}

fn flat(p: Vec3) -> [i64; 2] {
    [p.x, p.z]
}

/// The walkers' open ground as a thing that wanders may use it, seen from a frame that stands at `off` on it.
struct Yard<'a> {
    town: &'a Town,
    surface: &'a Surface,
    off: Vec3,
    /// Where somebody stands to use a thing, near its home, on the ground's plan.
    stands: &'a [[i64; 2]],
    steps: &'a Cell<usize>,
}

impl Yard<'_> {
    /// The ground at `p`, on the ground's own plan.
    fn on(&self, p: [i64; 2]) -> Option<Body> {
        let node = self.town.ground;
        let frame = Frame { node, slot: None };
        let at = Vec3::new(p[0], 0, p[1]);
        self.surface.place(node, frame, at, Quat::IDENTITY).ok()
    }

    /// Where `body` is, seen from the frame, when that is clear of passages and of standing places.
    fn seen(&self, body: &Body) -> Option<Vec3> {
        let at = body.pose.position;
        let clear = self.stands.iter().all(|s| dist(*s, flat(at)) >= KEEP)
            && !self.town.in_passage_by(body, self.town.ground, at, PASSAGE);
        clear.then(|| at.minus(self.off).ok()).flatten()
    }

    fn there(&self, p: [i64; 2]) -> [i64; 2] {
        [p[0] + self.off.x, p[1] + self.off.z]
    }
}

impl Ground for Yard<'_> {
    fn rest(&self, p: [i64; 2]) -> Option<Vec3> {
        self.steps.set(self.steps.get() + 1);
        self.seen(&self.on(self.there(p))?)
    }

    fn way(&self, from: Vec3, to: [i64; 2]) -> Option<Vec3> {
        let to = self.there(to);
        let mut body = self.on(self.there(flat(from)))?;
        // A walk up a slope falls short of where it was sent on the plan, a little less each time.
        for _ in 0..256 {
            let at = flat(body.pose.position);
            let left = dist(at, to);
            if left <= THERE {
                return self.seen(&body);
            }
            self.steps.set(self.steps.get() + 1);
            let step = left.min(ASKED);
            let v = [0, 1].map(|k| (to[k] - at[k]) * step / left);
            let input = ControllerInput {
                velocity: Vec3::new(v[0], 0, v[1]),
                mode: Mode::Surface,
            };
            body = Controller::probe(self.surface, &body, input, ONE, 0).ok()?;
            let on = flat(body.pose.position);
            // Held by a wall, or slid along it.
            let gone = dist(at, on);
            if gone * 10 < step * 7 || dist(on, to) + gone - left > THERE {
                return None;
            }
            self.seen(&body)?;
        }
        None
    }
}

/// A choice under way.
struct Choosing {
    choice: Choice,
    /// The ground beside it, when it does not stand on any.
    first: Option<Vec3>,
}

/// Where a thing is placed: its place in its parent's frame, the parent's own place on the ground, µm, and its facing.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Placed {
    at: Vec3,
    off: Vec3,
    facing: [i64; 2],
}

struct Thing {
    wants: Wants,
    placed: Placed,
    moved: Option<Moved>,
    /// When it looks round again.
    look: Micros,
    /// Its walk is to be chosen, from `not_before` on.
    must: bool,
    not_before: Micros,
    choosing: Option<Choosing>,
    /// The seed of its next choice.
    seed: u64,
    chosen: Micros,
    /// Who stood about as its walk was chosen.
    around: Vec<Still>,
    /// The ground round its home, as its walk was last checked on it.
    stamp: Option<u64>,
}

/// Who is about: everybody on the open ground, and of them those who stand.
struct About {
    movers: Vec<Mover>,
    stills: Vec<Still>,
}

/// The things of a world that roam.
#[derive(Default)]
pub struct Roaming {
    entries: Option<Arc<Json>>,
    /// The kinds a creator defined in this world, by full name: each revision is read by itself.
    defined: BTreeSet<String>,
    /// By [`Roaming::name_of`], what a kind that roams is to do.
    wants: BTreeMap<String, Wants>,
    /// By the same name, where somebody stands to use such a thing, µm in its frame.
    points: BTreeMap<String, Vec<Vec3>>,
    /// Every such place on the open ground's plan, and whether the ground or the entries have changed since.
    spots: Vec<[i64; 2]>,
    stale: bool,
    things: BTreeMap<Id, Thing>,
    /// Each body near, where it was last seen to come to and when.
    seen: BTreeMap<Id, ([i64; 2], Micros)>,
    versions: Versions,
    /// Things whose ground is to be checked again.
    recheck: BTreeSet<Id>,
}

impl Roaming {
    /// How many things roam here.
    pub fn len(&self) -> usize {
        self.things.len()
    }

    pub fn is_empty(&self) -> bool {
        self.things.is_empty()
    }

    /// One tick at world time `now`, after its acts: `effects` are the tick's so far, `loads` what crews carry. Gives what
    /// is to be written.
    pub fn tick(
        &mut self,
        tree: &Tree,
        b: &mut Bodies,
        entries: &Arc<Json>,
        loads: impl FnOnce(&Bodies) -> Vec<Carried>,
        effects: &[Effect],
        now: Micros,
    ) -> Vec<Effect> {
        let mut out = Vec::new();
        self.follow(tree, b, entries, effects, &mut out, now);
        if self.things.is_empty() {
            return out;
        }
        self.ground_changed(b);
        let chooses = |t: &Thing| t.choosing.is_some() || t.begins(now);
        let asks = !self.recheck.is_empty() || self.things.values().any(chooses);
        if !asks && !self.things.values().any(|t| t.look <= now) {
            return out;
        }
        let about = self.about(b, &loads(b), now);
        let ground = b.town.ground;
        let Some(surface) = b.town.surfaces.get(&ground) else {
            return out;
        };
        // Read over the whole world, so only when a walk is chosen or checked.
        if asks && std::mem::take(&mut self.stale) {
            self.spots = self.spots(tree, ground);
        }
        let spots = std::mem::take(&mut self.spots);
        let steps = Cell::new(0);
        // Whose turn it is goes round, so none waits for the others' choices.
        let ids: Vec<Id> = self.things.keys().copied().collect();
        let turn = usize::try_from(now / 50_000).unwrap_or(0) % ids.len();
        for id in ids[turn..].iter().chain(&ids[..turn]) {
            let spent = steps.get() >= STEPS;
            let recheck = !spent && self.recheck.remove(id);
            let begins = recheck || self.things.get(id).is_some_and(|t| t.begins(now));
            let taken = if begins { self.taken(*id) } else { Vec::new() };
            let Some(thing) = self.things.get_mut(id) else {
                continue;
            };
            if !begins && thing.choosing.is_none() && thing.look > now {
                continue;
            }
            let home = thing.home();
            let near = |s: &&[i64; 2]| dist(**s, home) <= thing.wants.within + ROUND_IT;
            let stands: Vec<_> = spots.iter().filter(near).copied().collect();
            let yard = Yard {
                town: &b.town,
                surface,
                off: thing.placed.off,
                stands: &stands,
                steps: &steps,
            };
            if recheck
                && !thing
                    .moved
                    .as_ref()
                    .is_some_and(|m| holds(m.roam.walk(), &yard))
            {
                (thing.must, thing.not_before) = (true, now);
                thing.choosing = None;
            }
            if thing.look <= now {
                thing.looks(*id, &yard, &about, now, tree, &mut out);
            }
            if begins && thing.begins(now) {
                thing.begin(&yard, &about.stills, taken, now);
            }
            thing.choose(*id, &yard, &about.movers, now, tree, &mut out);
        }
        self.spots = spots;
        out
    }

    /// The resting places of the other things near, on the ground's plan.
    fn taken(&self, but: Id) -> Vec<[i64; 2]> {
        let Some(home) = self.things.get(&but).map(Thing::home) else {
            return Vec::new();
        };
        self.things
            .iter()
            .filter(|(id, _)| **id != but)
            .filter_map(|(_, t)| Some((t.placed.off, t.moved.as_ref()?.roam.walk())))
            .flat_map(|(off, w)| w.places.iter().map(move |p| [p.x + off.x, p.z + off.z]))
            .filter(|p| dist(*p, home) <= NEAR)
            .collect()
    }

    /// Where somebody stands to use a thing, everywhere on the open ground's plan.
    fn spots(&self, tree: &Tree, ground: Id) -> Vec<[i64; 2]> {
        let mut out = Vec::new();
        if let Some(g) = tree.handle(ground) {
            each(tree, |h, n| {
                if let Some(points) = self.points.get(self.name_of(n))
                    && let Ok(x) = xform_to(tree, h, g)
                {
                    out.extend(points.iter().filter_map(|p| x.point(*p).ok()).map(flat));
                }
            });
        }
        out
    }

    /// Takes up the things that began or ceased to roam: all of them at a start and after a change of the entries, else
    /// those `effects` touched.
    fn follow(
        &mut self,
        tree: &Tree,
        b: &Bodies,
        entries: &Arc<Json>,
        effects: &[Effect],
        out: &mut Vec<Effect>,
        now: Micros,
    ) {
        let mut touched = BTreeSet::new();
        let same = |e: &Arc<Json>| Arc::ptr_eq(e, entries);
        if !self.entries.as_ref().is_some_and(same) || defines(effects) {
            let first = self.entries.replace(Arc::clone(entries)).is_none();
            self.read(tree, entries);
            if self.wants.is_empty() && self.things.is_empty() && !first {
                return;
            }
            self.stale = true;
            each(tree, |_, n| {
                let held = |f| !empty(n.fields().get(f));
                if self.wants.contains_key(self.name_of(n)) || held(&F_ROAM) {
                    touched.insert(n.id());
                }
            });
            touched.extend(self.things.keys().copied());
        } else if !self.wants.is_empty() {
            touched = placed_by(effects);
        }
        for id in touched {
            self.take_up(tree, b, id, out, now);
        }
    }

    /// What the world's `entries` and the kinds a creator defined in `tree` say of things that roam and, when any does,
    /// of where somebody stands to use a thing.
    fn read(&mut self, tree: &Tree, entries: &Arc<Json>) {
        let own: Vec<_> = defined::nodes(tree)
            .into_iter()
            .filter_map(|(_, full, bytes)| {
                let d = defined::stored(&full, &bytes)?;
                Some((full, d))
            })
            .collect();
        self.defined = own.iter().map(|(full, _)| full.clone()).collect();
        let all = || {
            let theirs = own.iter().map(|(full, d)| (full, &d.entry));
            let boot = entries.obj().unwrap_or(&[]).iter();
            boot.map(|(name, e)| (name, e)).chain(theirs)
        };
        self.wants = all()
            .filter_map(|(name, e)| Some((name.clone(), wants_of(e)?)))
            .collect();
        self.points.clear();
        if self.wants.is_empty() {
            return;
        }
        for (name, e) in all() {
            let points = sim::slots::hand_places::work_points(e);
            if !points.is_empty() {
                let at = points.into_iter().map(|(_, p)| p).collect();
                self.points.insert(name.clone(), at);
            }
        }
    }

    /// The name `n`'s kind is kept by: the entry it borrows, else its own full name when a creator defined it, else its
    /// plain one.
    fn name_of<'a>(&self, n: &'a NodeRef<'_>) -> &'a str {
        let kind = n.kind().as_str();
        if !n.fields().contains_key(&import_eden::F_ENTRY) && self.defined.contains(kind) {
            return kind;
        }
        import_eden::entry_name(kind, n.fields())
    }

    fn take_up(&mut self, tree: &Tree, b: &Bodies, id: Id, out: &mut Vec<Effect>, now: Micros) {
        let was = self.things.remove(&id);
        let Some(node) = tree.handle(id).and_then(|h| tree.node(h)) else {
            return;
        };
        let Some((wants, placed)) = self.fits(tree, b, id) else {
            // One that no longer roams (its kind changed, somebody took it) is where the tree has it again.
            let none: Vec<Change> = [F_ROAM, F_ROAM_NOW]
                .into_iter()
                .filter(|f| !empty(node.fields().get(f)))
                .map(|f| crate::carrier::set(id, f, Value::Map(BTreeMap::new())))
                .collect();
            if !none.is_empty() {
                write(tree, id, none, now, out);
            }
            return;
        };
        let was = match was {
            Some(t) if t.wants == wants && t.placed == placed => {
                self.things.insert(id, t);
                return;
            }
            // A creator put it elsewhere: it begins there.
            Some(t) if t.placed != placed => None,
            Some(t) => t.moved,
            None => Moved::of(node.fields()),
        };
        // Somebody put it elsewhere while the world was away: it begins there too.
        let round = |p: &Vec3| dist(flat(*p), flat(placed.at)) <= wants.within + BESIDE[3];
        let was = was.filter(|m| m.roam.walk().places.iter().all(round));
        // Its own walk still: at its kind's pace, and no other's of the same seed.
        let fits = was.as_ref().is_some_and(|m| {
            let w = m.roam.walk();
            let same = |t: &Thing| {
                t.moved
                    .as_ref()
                    .is_some_and(|m| m.roam.walk().seed == w.seed)
            };
            w.speed == wants.speed && w.rest == wants.rest && !self.things.values().any(same)
        });
        let seed = match &was {
            Some(m) if fits => mix(m.roam.walk().seed, 0, 0, TAG_SEED),
            _ => first_seed(id),
        };
        self.things.insert(
            id,
            Thing {
                wants,
                placed,
                moved: was,
                look: now + spread(id, now, SPREAD),
                must: !fits,
                not_before: now,
                choosing: None,
                seed,
                chosen: now,
                around: Vec::new(),
                stamp: None,
            },
        );
    }

    /// What thing `id` is to do, and where: its kind roams, and it stands on the open ground, in no slot, on no floor of a
    /// building and with no box of its own in the ground.
    fn fits(&self, tree: &Tree, b: &Bodies, id: Id) -> Option<(Wants, Placed)> {
        let n = tree.node(tree.handle(id)?)?;
        let wants = *self.wants.get(self.name_of(&n))?;
        if n.slot().is_some() || !empty(n.fields().get(&F_SOLIDS)) {
            return None;
        }
        let place = n.place()?;
        let (ground, parent) = (b.town.ground, n.parent()?);
        if parent != ground && b.town.surfaces.contains_key(&parent) {
            return None;
        }
        let (g, p) = (tree.handle(ground)?, tree.handle(parent)?);
        let to = match xform_to(tree, p, g) {
            Ok(x) => x,
            // The ground stands beside it, under one parent.
            Err(_) => {
                let x = xform_to(tree, g, p).ok()?;
                Xform {
                    pos: Vec3::ZERO.minus(x.pos).ok()?,
                    rot: x.rot,
                }
            }
        };
        if to.rot != Quat::IDENTITY {
            return None;
        }
        let ahead = place.orientation.rotate(Vec3::new(0, 0, ONE)).ok()?;
        let placed = Placed {
            at: place.position,
            off: to.pos,
            facing: unit([i128::from(ahead.x), i128::from(ahead.z)]),
        };
        Some((wants, placed))
    }

    /// Which things' ground was cut again since the last tick.
    fn ground_changed(&mut self, b: &mut Bodies) {
        let changed = self.versions != b.town.versions;
        if !changed && self.things.values().all(|t| t.stamp.is_some()) {
            return;
        }
        if changed {
            self.versions = b.town.versions.clone();
            self.stale = true;
        }
        let ground = b.town.ground;
        let view = b.town.view();
        for (id, t) in &mut self.things {
            let [x, z] = t.home();
            let stamp = view.map_stamp(ground, Vec3::new(x, 0, z), t.wants.within + ROUND_IT);
            if t.stamp.replace(stamp).is_some_and(|was| was != stamp) {
                self.recheck.insert(*id);
            }
        }
    }

    /// Everybody on the open ground, and of them those who stand.
    fn about(&mut self, b: &Bodies, loads: &[Carried], now: Micros) -> About {
        let ground = b.town.ground;
        let (mut movers, mut stills) = (Vec::new(), Vec::new());
        let mut seen = BTreeMap::new();
        for m in b.runner.controller.bodies() {
            if m.pose.frame.node != ground || m.pose.frame.slot.is_some() {
                continue;
            }
            let at = flat(m.pose.position);
            let speed = dist([0, 0], flat(m.linear));
            let ahead = match b.town.next_corner_toward(m.id) {
                _ if speed == 0 => Vec::new(),
                Some((node, corner, end)) if node == ground => {
                    std::iter::once(corner).chain(end).collect()
                }
                _ => vec![onward(at, m.linear)],
            };
            let since = match self.seen.get(&m.id) {
                Some((was, since)) if *was == at => *since,
                _ => now,
            };
            seen.insert(m.id, (at, since));
            if speed == 0 && now - since >= STANDS {
                stills.push(Still { at, room: ROOM });
            }
            movers.push(Mover {
                at,
                ahead,
                speed,
                room: ROOM,
            });
        }
        for load in loads.iter().filter(|l| l.node == ground) {
            let speed = dist([0, 0], flat(load.velocity));
            movers.extend(load.points.iter().map(|p| Mover {
                at: flat(*p),
                ahead: match speed {
                    0 => Vec::new(),
                    _ => vec![onward(flat(*p), load.velocity)],
                },
                speed,
                room: ROOM,
            }));
        }
        self.seen = seen;
        About { movers, stills }
    }
}

/// Eight seconds on at `v`.
fn onward(at: [i64; 2], v: Vec3) -> [i64; 2] {
    [at[0] + 8 * v.x, at[1] + 8 * v.z]
}

fn empty(v: Option<&Value>) -> bool {
    match v {
        None => true,
        Some(Value::Array(a)) => a.is_empty(),
        Some(Value::Map(m)) => m.is_empty(),
        Some(_) => false,
    }
}

/// `f` for every node of `tree`, its root first.
fn each(tree: &Tree, mut f: impl FnMut(replica::tree::Handle, &NodeRef<'_>)) {
    let mut next = vec![tree.root()];
    while let Some(h) = next.pop() {
        next.extend(tree.children(h).unwrap_or(&[]).iter().copied());
        if let Some(n) = tree.node(h) {
            f(h, &n);
        }
    }
}

/// Some of `most` µs, another for each thing and moment: those that look round at one time do not go on doing so together.
fn spread(id: Id, now: Micros, most: Micros) -> Micros {
    between(mix(first_seed(id), now, 0, TAG_LOOK), 0, most)
}

/// Whether `effects` define a kind.
fn defines(effects: &[Effect]) -> bool {
    let new = |c: &Change| matches!(c, Change::Create { kind, .. } if defined::is_definition(kind.as_str()));
    effects.iter().any(|e| match &e.body {
        Rec::Changes(cs) => cs.iter().any(|c| new(&c.change)),
        _ => false,
    })
}

/// The nodes `effects` made, moved or took away.
fn placed_by(effects: &[Effect]) -> BTreeSet<Id> {
    let mut out = BTreeSet::new();
    let change = |c: &Change, out: &mut BTreeSet<Id>| match c {
        Change::Create { node, .. } | Change::Remove { node } | Change::Reparent { node, .. } => {
            out.insert(*node);
        }
        Change::Motion(m) => {
            out.insert(m.node);
        }
        Change::Set { .. } | Change::Rows { .. } | Change::Link { .. } | Change::Unlink { .. } => {}
    };
    for e in effects {
        match &e.body {
            Rec::Changes(cs) => cs.iter().for_each(|c| change(&c.change, &mut out)),
            Rec::Transfer(TransferRec::Leave { node, .. }) => {
                out.insert(*node);
            }
            Rec::Transfer(TransferRec::Arrive { carried, .. }) => {
                carried.iter().for_each(|c| change(&c.change, &mut out))
            }
            _ => {}
        }
    }
    out
}

fn write(tree: &Tree, id: Id, set: Vec<Change>, now: Micros, out: &mut Vec<Effect>) {
    match crate::carrier::entry(tree, id, set, now, Cause::World, Actor::World) {
        Ok(e) => out.push(e),
        Err(r) => eprintln!("worldd: where {} roams was not written: {r}", show(id)),
    }
}

/// A thing's first seed, from its id.
fn first_seed(id: Id) -> u64 {
    let bytes = replica::encode::encode(&id.to_value()).unwrap_or_default();
    let h = bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h: u64, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    });
    mix(h, 0, 0, TAG_SEED)
}

impl Thing {
    /// Its home on the ground's plan.
    fn home(&self) -> [i64; 2] {
        [
            self.placed.at.x + self.placed.off.x,
            self.placed.at.z + self.placed.off.z,
        ]
    }

    fn begins(&self, now: Micros) -> bool {
        self.must && self.choosing.is_none() && now >= self.not_before
    }

    /// `p` of the ground's plan, seen from its parent's frame.
    fn here(&self, p: [i64; 2]) -> [i64; 2] {
        [p[0] - self.placed.off.x, p[1] - self.placed.off.z]
    }

    /// How it is at `t`, in its parent's frame.
    fn reads(&self, t: Micros) -> Reading {
        match &self.moved {
            Some(m) => m.at(t),
            None => Reading {
                at: self.placed.at,
                facing: self.placed.facing,
                speed: 0,
                went: 0,
                doing: Doing::Stands,
                sees: None,
            },
        }
    }

    /// Those who stand near its home, in its parent's frame.
    fn stills(&self, all: &[Still]) -> Vec<Still> {
        let home = self.home();
        all.iter()
            .filter(|s| dist(s.at, home) <= self.wants.within + ROUND_IT)
            .map(|s| Still {
                at: self.here(s.at),
                room: s.room,
            })
            .collect()
    }

    /// Everybody near `at` (its parent's frame), in that frame.
    fn movers(&self, all: &[Mover], at: Vec3) -> Vec<Mover> {
        let on = [at.x + self.placed.off.x, at.z + self.placed.off.z];
        all.iter()
            .filter(|m| dist(m.at, on) <= NEAR)
            .map(|m| Mover {
                at: self.here(m.at),
                ahead: m.ahead.iter().map(|p| self.here(*p)).collect(),
                ..*m
            })
            .collect()
    }

    /// Begins a choice of its places from where it is.
    fn begin(&mut self, yard: &Yard, stills: &[Still], taken: Vec<[i64; 2]>, now: Micros) {
        let here = self.reads(now).at;
        let level = |p: &Vec3| (p.y - here.y).abs() <= LEVEL;
        let beside = || {
            let aside = |far: i64, [x, z]: [i64; 2]| {
                [here.x + x * (far / 1_000), here.z + z * (far / 1_000)]
            };
            let mut all = BESIDE
                .iter()
                .flat_map(|far| EIGHT.map(|way| aside(*far, way)));
            all.find_map(|p| yard.rest(p).filter(level))
        };
        let on = yard.rest(flat(here)).filter(level);
        let first = if on.is_none() { beside() } else { None };
        let Some(from) = on.or(first) else {
            // Nowhere to go from here: until its ground changes, or a while from now.
            self.not_before = now + CROWD_LEFT;
            return;
        };
        self.around = self.stills(stills);
        let taken = taken.into_iter().map(|p| self.here(p)).collect();
        let home = flat(self.placed.at);
        let around = self.around.clone();
        self.choosing = Some(Choosing {
            choice: Choice::new(self.seed, home, from, self.wants, around, taken),
            first,
        });
        self.seed = mix(self.seed, 0, 0, TAG_SEED);
    }

    /// Looks at the next candidates of a choice under way, and writes the walk when it is chosen.
    fn choose(
        &mut self,
        id: Id,
        yard: &Yard,
        movers: &[Mover],
        now: Micros,
        tree: &Tree,
        out: &mut Vec<Effect>,
    ) {
        while yard.steps.get() < STEPS {
            let Some(c) = self.choosing.as_mut() else {
                return;
            };
            let Some(walk) = c.choice.step(yard) else {
                continue;
            };
            let first = c.first;
            self.choosing = None;
            (self.chosen, self.not_before) = (now, now + CHOOSE_AGAIN);
            // It rests where it is already, and there is still no other place.
            let as_it_is = |m: &Moved| {
                let p = &m.roam.walk().places;
                p.len() == 1 && walk.places.len() == 1
            };
            if self.moved.as_ref().is_some_and(as_it_is) {
                return;
            }
            let reads = self.reads(now);
            let near = self.movers(movers, reads.at);
            let begun = walk.load().map(|roam| {
                let change = onto(&reads, now, first, &roam, &self.wants, &near, yard)?;
                Some(Moved {
                    roam,
                    change: Some(change),
                })
            });
            match begun {
                Ok(Some(moved)) => {
                    self.must = false;
                    self.goes(id, moved, now, tree, out);
                }
                Ok(None) => {}
                Err(r) => eprintln!("worldd: {} does not roam: {r}", show(id)),
            }
            return;
        }
    }

    /// Takes and writes a new walk with the way onto it.
    fn goes(&mut self, id: Id, moved: Moved, now: Micros, tree: &Tree, out: &mut Vec<Effect>) {
        let mut set = vec![crate::carrier::set(
            id,
            F_ROAM,
            moved.roam.walk().to_value(),
        )];
        set.extend(
            moved
                .change
                .iter()
                .map(|c| crate::carrier::set(id, F_ROAM_NOW, c.to_value())),
        );
        write(tree, id, set, now, out);
        self.moved = Some(moved);
    }

    /// Looks for somebody in its way.
    fn looks(
        &mut self,
        id: Id,
        yard: &Yard,
        about: &About,
        now: Micros,
        tree: &Tree,
        out: &mut Vec<Effect>,
    ) {
        let reads = self.reads(now);
        let near = self.movers(&about.movers, reads.at);
        let next = next_look(flat(reads.at), &near, &self.wants, FASTEST);
        self.look = now + next - spread(id, now, next / 4);
        let Some(moved) = &self.moved else { return };
        let stood = self.stills(&about.stills);
        let walk = moved.roam.walk();
        let few = walk.places.len();
        // Who stood about has gone, or it found few places: it looks again for more.
        let left = few < ENOUGH && self.around.iter().any(|s| !stood.contains(s));
        let again = if left { CROWD_LEFT } else { CHOOSE_AGAIN };
        if !self.must && (left || in_the_way(walk, &stood, self.wants.half)) {
            (self.must, self.not_before) = (true, self.chosen + again);
        }
        match look(moved, now, &self.wants, &near, yard) {
            Look::On => {}
            Look::Change(c) => {
                let set = vec![crate::carrier::set(id, F_ROAM_NOW, c.to_value())];
                write(tree, id, set, now, out);
                if let Some(m) = &mut self.moved {
                    m.change = Some(c);
                }
            }
            Look::Lost => {
                // It stops here until its walk is chosen again from here.
                if (few > 1 || reads.speed > 0)
                    && let Some(m) = stands(&reads, now, &self.wants, self.seed)
                {
                    self.goes(id, m, now, tree, out);
                    self.choosing = None;
                    self.not_before = now;
                }
                self.must = true;
            }
        }
    }
}
