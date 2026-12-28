//! Things the world itself moves, in a served world (#10179): a kind whose entry says it `roams` wanders round where a
//! creator put it. It is a thing: no account, no mind, no body of the controller's, so nothing that counts, finds or winds
//! down Souls meets it, and no walker's way is planned round it.
//!
//! - **What is written.** The thing's walk ([`replica::roam::F_ROAM`]) once, when it is placed, and again only when its
//!   ground changes or somebody stands in its ways; a change ([`replica::roam::F_ROAM_NOW`]) when somebody comes along its
//!   way or comes to it. Everybody reads where it is from these and the world's time; nothing is written as it goes.
//! - **What is chosen** is [`sim::roam`]'s: here is its ground (the walkers' own, less what is near a passage or a place
//!   somebody stands at to use a thing) and who is near (the walkers, and the loads being carried).
//! - **It keeps to the floor it was put on**: the nearest at or above its parent that is walkers' ground of its own (a
//!   building's, a deck), else the open ground. It makes way for who is on that floor. Its walk is kept in its parent's
//!   frame, so where the building goes, it goes. A floor of a thing under way (a punt) is none to live on. One whose floor
//!   is gone, is turned against its parent or sets out stops where it is, and its node says why, until it has one again.
//! - **When its ground changes** its walk is checked on it, and until all of it is, the thing goes on only where the next
//!   moment of its way is open. What no longer is, it does not walk: it stops there in that tick, until it has a new walk.
//! - **What it costs.** A world where no kind roams only looks, each tick, whether one was defined. A thing nobody is near
//!   looks once in eight seconds and writes nothing. The ground asked in one tick, over all things, is bounded ([`STEPS`]):
//!   checks, choices and looks go on in the next. It is no due time of the world's: a world falls asleep over it, and as its
//!   walk is read from the time, it has gone on when the world wakes.
//! - **Whose word it is.** A library kind's entry, or a creator's own definition, each revision by itself: the engine's
//!   entries hold only those of a creator's kinds that carry or join something (`engine/physical.rs`).
//! - **A start** reads the walks as the nodes hold them and checks each on the ground as it is. When a thing looks and what
//!   it chooses follow from its id and the world's time, not from this run's memory. What a start does not know is since
//!   when somebody stood, who stood about as a walk was chosen, and a choice under way ("Replay" in
//!   `docs/architecture/engine-contract.md`; the test named `i10179_known_limit_`).
//!
//! Its home is where the tree has it, which never changes as it walks: a creator who moves the thing moves its home.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use replica::effects::{Actor, Body as Rec, Cause, Change, Effect, TransferRec};
use replica::encode::{Name, Value};
use replica::ids::Id;
use replica::kinds::defined;
use replica::kinds::roams::Roams;
use replica::pose::{ControllerInput, Frame, Mode, Quat, Vec3};
use replica::roam::{
    self, Doing, F_ROAM, F_ROAM_NOW, GLIDE, Moved, NO_GROUND, ONE, Reading, WHY, between, mix, unit,
};
use replica::rules::json::Value as Json;
use replica::schedule::F_COURSE;
use replica::time::Micros;
use replica::tree::{NodeRef, Tree};
use replica::world_model::show;
use sim::controller::Controller;
use sim::ground::Versions;
use sim::ground::scene::{F_SOLIDS, Xform, xform_to};
use sim::host::Carried;
use sim::mover::{Body, Surface};
use sim::roam::choose::{Check, Choice, in_the_way};
use sim::roam::keep::{
    Look, Mover, OFTEN, change_holds, goes_on, heeds, look, next_look, onto, stands,
};
use sim::roam::{Ground, Still, Wants, off_line, within};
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
/// How near a walk of the ground must end to where it was sent, and how near the straight line there it must keep, µm.
const THERE: i64 = 3_000;
/// How far from the ground there it may have been placed, µm: one on a roof or a table stays.
const LEVEL: i64 = 250_000;
/// Steps of the ground asked in one tick, over all things, before what is left of it waits for the next. The last thing
/// asked may go over it by one look, whose own ways are bounded ([`look`]).
const STEPS: usize = 800;
/// How many places compared with somebody's take as long as one of those steps.
const COMPARED: usize = 100;
/// How many such places a look takes for each of those it passes over.
const PASSED_OVER: usize = 4;
/// How far ahead a thing whose walk is being checked must have open ground, µs: its glide to a stand, and two ticks.
const OPEN: Micros = GLIDE + 100_000;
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
/// How near to it somebody who stands may set out right at it, µm.
const SETS_OUT: i64 = 3_000_000;
/// How much more room it leaves on its walk to who stands than to who walks, µm: they may set out as it passes.
const STILL_MORE: i64 = 300_000;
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

/// Whether each of `were` is among `are`, both in the order everybody is read in ([`Roaming::about`]): in one pass.
fn all_there(were: &[Still], are: &[Still]) -> bool {
    let mut are = are.iter();
    were.iter().all(|s| are.any(|t| t == s))
}

/// The walkers' ground of a floor, or the open ground, as a thing that wanders may use it, seen from a frame that stands at
/// `off` on it.
struct Yard<'a> {
    town: &'a Town,
    floor: Id,
    /// `None` when nobody walks there any more.
    surface: Option<&'a Surface>,
    off: Vec3,
    /// Where somebody stands to use a thing, near its home, on the floor's plan.
    stands: &'a [[i64; 2]],
    steps: &'a Cell<usize>,
}

impl Yard<'_> {
    /// All `n` of those about are passed over once.
    fn passes(&self, n: usize) {
        self.steps.set(self.steps.get() + 1);
        self.compared(n * PASSED_OVER);
    }

    /// The ground at `p`, on the floor's own plan.
    fn on(&self, p: [i64; 2]) -> Option<Body> {
        let node = self.floor;
        let frame = Frame { node, slot: None };
        let at = Vec3::new(p[0], 0, p[1]);
        self.surface?.place(node, frame, at, Quat::IDENTITY).ok()
    }

    /// Where `body` is, seen from the frame, when that is clear of passages and of standing places.
    fn seen(&self, body: &Body) -> Option<Vec3> {
        let at = body.pose.position;
        let clear = self.stands.iter().all(|s| dist(*s, flat(at)) >= KEEP)
            && !self.town.in_passage_by(body, self.floor, at, PASSAGE);
        clear.then(|| at.minus(self.off).ok()).flatten()
    }

    fn there(&self, p: [i64; 2]) -> [i64; 2] {
        [p[0] + self.off.x, p[1] + self.off.z]
    }
}

impl Ground for Yard<'_> {
    fn compared(&self, n: usize) {
        self.steps.set(self.steps.get() + n / COMPARED);
    }

    fn rest(&self, p: [i64; 2]) -> Option<Vec3> {
        self.steps.set(self.steps.get() + 1);
        self.seen(&self.on(self.there(p))?)
    }

    fn way(&self, from: Vec3, to: [i64; 2]) -> Option<Vec3> {
        let (from, to) = (self.there(flat(from)), self.there(to));
        let mut body = self.on(from)?;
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
            body = Controller::probe(self.surface?, &body, input, ONE, 0).ok()?;
            let on = flat(body.pose.position);
            // Held by a wall, or slid along it.
            if dist(at, on) * 10 < step * 7 || off_line(on, from, to) > THERE {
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

/// Where a thing is placed: its place in its parent's frame, the floor it lives on, the parent's own place there, µm, and its
/// facing.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Placed {
    at: Vec3,
    floor: Id,
    off: Vec3,
    facing: [i64; 2],
}

struct Thing {
    wants: Wants,
    placed: Placed,
    moved: Option<Moved>,
    /// When it looks round again.
    look: Micros,
    /// Who stood near as it last looked: as one of them sets out, it looks at once.
    beside: Vec<Id>,
    /// Its node says why it has nowhere to go.
    said: bool,
    /// Its walk is to be chosen, from `not_before` on.
    must: bool,
    not_before: Micros,
    choosing: Option<Choosing>,
    /// Its walk is being checked on the ground as it now is.
    check: Option<Check>,
    /// Where somebody stands to use a thing, as near as matters to it, on its floor's plan.
    spots: Vec<[i64; 2]>,
    chosen: Micros,
    /// Who stood about as its walk was chosen.
    around: Vec<Still>,
    /// The ground round its home, as its walk was last checked on it.
    stamp: Option<u64>,
}

/// A floor, and a point of its plan where somebody stands to use a thing.
type Spot = (Id, [i64; 2]);

/// Who is on a floor, or on the open ground: everybody, and of them those who stand.
#[derive(Default)]
struct About {
    movers: Vec<Mover>,
    stills: Vec<Still>,
    /// Who does not move now, and where.
    stand: Vec<(Id, [i64; 2])>,
    /// How many bodies that is.
    bodies: usize,
}

/// Who is about.
struct Everybody {
    /// By floor, for each that a thing lives on.
    on: BTreeMap<Id, About>,
    /// Each body with the floor it is on, as it stands on the world's plan: who is on another floor may come over.
    all: Vec<(Id, Mover)>,
    /// How each floor a thing lives on lies on that plan.
    plans: BTreeMap<Id, Xform>,
}

impl Everybody {
    /// When a thing at `at` of `floor` may first meet somebody who is not on it now, µs from now.
    fn comes(&self, floor: Id, at: [i64; 2], wants: &Wants) -> Micros {
        let Some(on) = self.plans.get(&floor).and_then(|x| plan(x, at)) else {
            return OFTEN;
        };
        let others = self.all.iter().filter(|(on, _)| *on != floor);
        next_look(on, others.map(|(_, m)| m), wants, FASTEST)
    }
}

/// `at` of a floor's plan, on the plan of what `x` carries it to.
fn plan(x: &Xform, at: [i64; 2]) -> Option<[i64; 2]> {
    x.point(Vec3::new(at[0], 0, at[1])).ok().map(flat)
}

/// What a kind's entry says that matters here.
#[derive(Clone, PartialEq, Eq)]
struct Known {
    /// What it is to do, for one that roams.
    wants: Option<Wants>,
    /// Where somebody stands to use such a thing, µm in its frame.
    points: Vec<Vec3>,
}

/// What a tick writes: one record a thing, each field as it was last set.
#[derive(Default)]
struct Out(BTreeMap<Id, BTreeMap<u64, Value>>);

impl Out {
    fn set(&mut self, id: Id, field: u64, to: Value) {
        self.0.entry(id).or_default().insert(field, to);
    }

    /// It has no walk: it is where the tree has it. `why` it has none, when it should.
    fn none(&mut self, id: Id, why: Option<&str>) {
        self.set(id, F_ROAM, Value::Map(BTreeMap::new()));
        self.now(id, BTreeMap::new(), why);
    }

    /// Its walk, with the change that is on; `why` it only stands, when it should go.
    fn walk(&mut self, id: Id, m: &Moved, why: Option<&str>) {
        self.set(id, F_ROAM, m.roam.walk().to_value());
        let change = match m.change.as_ref().map(|c| c.to_value()) {
            Some(Value::Map(change)) => change,
            _ => BTreeMap::new(),
        };
        self.now(id, change, why);
    }

    fn now(&mut self, id: Id, mut change: BTreeMap<u64, Value>, why: Option<&str>) {
        change.extend(why.and_then(Name::new).map(|w| (WHY, Value::Text(w))));
        self.set(id, F_ROAM_NOW, Value::Map(change));
    }

    /// The tick's records, each thing's by itself, or why it can have none.
    fn records(
        self,
        tree: &Tree,
        now: Micros,
    ) -> impl Iterator<Item = (Id, Result<Effect, String>)> {
        self.0.into_iter().map(move |(id, set)| {
            let set = set.into_iter();
            let set = set.map(|(f, v)| crate::carrier::set(id, f, v)).collect();
            let entry = crate::carrier::entry(tree, id, set, now, Cause::World, Actor::World);
            (id, entry.map_err(|r| r.to_string()))
        })
    }
}

/// The things of a world that roam.
#[derive(Default)]
pub struct Roaming {
    entries: Option<Arc<Json>>,
    /// By [`Roaming::name_of`], the kinds that roam or that somebody stands somewhere to use.
    kinds: BTreeMap<String, Known>,
    /// The kinds a creator defined in this world, by full name: each revision is read by itself, once.
    defined: BTreeSet<String>,
    /// Whether any kind roams.
    any: bool,
    /// Every place where somebody stands to use a thing, by that thing, with the floor it is on.
    spots: BTreeMap<Id, Vec<Spot>>,
    things: BTreeMap<Id, Thing>,
    /// Where each of them was put, its parent and the place there, and where each that stands for want of a floor was.
    homes: BTreeMap<Id, (Id, Vec3)>,
    /// Each body near, where it was last seen to come to and when.
    seen: BTreeMap<Id, (Spot, Micros)>,
    versions: Versions,
    /// The open ground and the floors to live on, as `versions` has them: walkers' ground of their own.
    floors: BTreeSet<Id>,
    /// Things whose last record was refused, and until when each is left alone: it goes on as its node says, and is then
    /// taken up again from the tree.
    refused: BTreeMap<Id, Micros>,
    now: Micros,
}

impl Roaming {
    /// How many things roam here.
    pub fn len(&self) -> usize {
        self.things.len()
    }

    pub fn is_empty(&self) -> bool {
        self.things.is_empty()
    }

    /// Writes `out`, what a tick gave, with `own`, in one part. That refused, each thing's record by itself: one refused
    /// does not lose the others'. What a refused one says is not so: its thing is taken up again as the tree has it, a
    /// while later.
    pub fn write<E: std::fmt::Display>(
        &mut self,
        out: Vec<Effect>,
        mut own: impl FnMut(Vec<Effect>) -> Result<(), E>,
    ) {
        let all = own(out.clone()).is_ok();
        for e in out {
            let id = e.envelope.node;
            match if all { Ok(()) } else { own(vec![e]) } {
                Ok(()) => {
                    self.refused.remove(&id);
                }
                Err(r) => self.refuse(id, &r),
            }
        }
    }

    /// `id`'s record was refused: said once, until one of it is taken.
    fn refuse(&mut self, id: Id, why: &impl std::fmt::Display) {
        self.things.remove(&id);
        if self.refused.insert(id, self.now + CHOOSE_AGAIN).is_none() {
            eprintln!("worldd: where {} roams was not written: {why}", show(id));
        }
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
        let mut out = Out::default();
        self.now = now;
        self.follow(tree, b, entries, effects, &mut out, now);
        if self.any || !self.things.is_empty() {
            self.ground_changed(b, now);
        }
        if !self.things.is_empty() {
            self.go_on(tree, b, loads, now, &mut out);
        }
        let mut records = Vec::new();
        for (id, record) in out.records(tree, now) {
            match record {
                Ok(e) => records.push(e),
                Err(r) => self.refuse(id, &r),
            }
        }
        records
    }

    /// The things whose moment it is look round, are checked, and choose.
    fn go_on(
        &mut self,
        tree: &Tree,
        b: &Bodies,
        loads: impl FnOnce(&Bodies) -> Vec<Carried>,
        now: Micros,
        out: &mut Out,
    ) {
        let c = &b.runner.controller;
        for t in self.things.values_mut().filter(|t| !t.beside.is_empty()) {
            let sets_out = |id: &Id| c.body(*id).is_some_and(|m| m.linear != Vec3::ZERO);
            if t.beside.iter().any(sets_out) {
                (t.look, t.beside) = (now, Vec::new());
            }
        }
        if !self.things.values().any(|t| t.due(now)) {
            return;
        }
        let about = self.about(tree, b, &loads(b), now);
        let steps = Cell::new(0);
        // Whose turn it is goes round, so none waits for the others.
        let ids: Vec<Id> = self.things.keys().copied().collect();
        let turn = usize::try_from(now / 50_000).unwrap_or(0) % ids.len();
        let ids = || ids[turn..].iter().chain(&ids[..turn]);
        // Whoever is near comes before a check or a choice.
        for id in ids() {
            if steps.get() >= STEPS / 2 {
                break;
            }
            if let Some(thing) = self.things.get_mut(id).filter(|t| t.look <= now) {
                thing.on(&b.town, &steps, |thing, yard| {
                    thing.looks(*id, yard, &about, now, out)
                });
            }
        }
        // However many looked: half of a tick's steps is for checks and choices.
        steps.set(steps.get().min(STEPS / 2));
        for id in ids() {
            let begins = |t: &Thing| t.begins(now) && steps.get() < STEPS;
            let begins = self.things.get(id).is_some_and(begins);
            let taken = begins.then(|| self.taken(*id));
            if let Some(thing) = self.things.get_mut(id).filter(|t| t.due(now)) {
                thing.on(&b.town, &steps, |thing, yard| {
                    // In every tick: none goes on where its ground is gone.
                    thing.checks(*id, yard, now, out);
                    let about = &about.on[&thing.placed.floor];
                    if let Some(taken) = taken {
                        thing.begin(*id, yard, &about.stills, taken, now, out);
                    }
                    thing.choose(*id, yard, &about.movers, now, out);
                });
            }
        }
    }

    /// The resting places of the other things near, on its floor's plan.
    fn taken(&self, but: Id) -> Vec<[i64; 2]> {
        let Some((home, floor)) = self.things.get(&but).map(|t| (t.home(), t.placed.floor)) else {
            return Vec::new();
        };
        self.things
            .iter()
            .filter(|(id, t)| **id != but && t.placed.floor == floor)
            .filter_map(|(_, t)| Some((t.placed.off, t.moved.as_ref()?.roam.walk())))
            .flat_map(|(off, w)| w.places.iter().map(move |p| [p.x + off.x, p.z + off.z]))
            .filter(|p| dist(*p, home) <= NEAR)
            .collect()
    }

    /// Takes up the things that began or ceased to roam and what somebody stands at to use: all of it at a start, when the
    /// first kind that roams is defined and when the entries say something else of a kind, else what `effects` touched.
    fn follow(
        &mut self,
        tree: &Tree,
        b: &Bodies,
        entries: &Arc<Json>,
        effects: &[Effect],
        out: &mut Out,
        now: Micros,
    ) {
        let same = |e: &Arc<Json>| Arc::ptr_eq(e, entries);
        let mut all = false;
        if !self.entries.as_ref().is_some_and(same) || defines(effects) {
            all = self.entries.replace(Arc::clone(entries)).is_none();
            all |= self.read(tree, entries);
        }
        if !self.any && self.homes.is_empty() && !all {
            return;
        }
        let mut touched = BTreeSet::new();
        for (id, until) in &self.refused {
            if *until <= now && !self.things.contains_key(id) {
                touched.insert(*id);
            }
        }
        // The places somebody stands at that were or are now where something changed.
        let mut changed = Vec::new();
        let mut look_at = |s: &mut Roaming, h| {
            each(tree, h, |h, n| {
                if s.finds(n) {
                    touched.insert(n.id());
                }
                if s.any {
                    changed.append(&mut s.spots_now(tree, &b.town, h, n));
                }
            });
        };
        // What stands on a floor that came or went, or on what set out or ended its course, has another floor now, or none.
        let mut cut = on_courses(effects);
        if all || self.versions != b.town.versions {
            let floors: BTreeSet<Id> = b.town.surfaces.keys().copied().collect();
            cut.extend(self.floors.symmetric_difference(&floors));
            self.floors = floors;
        }
        if all {
            self.spots.clear();
            look_at(self, tree.root());
            touched.extend(self.homes.keys().copied());
        } else {
            // A body that walked is no thing: only it moved.
            let walked = |id: &Id| b.runner.controller.body(*id).is_some();
            let (placed, gone) = placed_by(effects);
            for id in placed.iter().chain(&cut).filter(|id| !walked(id)) {
                if let Some(h) = tree.handle(*id) {
                    look_at(self, h);
                }
            }
            if gone {
                let there = |id: &Id| tree.handle(*id).is_some();
                touched.extend(self.homes.keys().filter(|id| !there(id)));
                self.spots.retain(|id, at| {
                    let stays = there(id);
                    if !stays {
                        changed.append(at);
                    }
                    stays
                });
            }
        }
        for id in touched {
            self.take_up(tree, b, id, effects, out, now);
            // No longer one that roams, and nothing to say of it.
            if !self.things.contains_key(&id) && !out.0.contains_key(&id) {
                self.refused.remove(&id);
            }
        }
        let spots = &self.spots;
        for t in self.things.values_mut() {
            if all || changed.iter().any(|s| t.minds(s)) {
                t.spots = near_spots(spots, t);
                t.ground_is_new(now);
            }
        }
    }

    /// Whether `n` roams, did, or its node says so.
    fn finds(&self, n: &NodeRef<'_>) -> bool {
        let known = self.kinds.get(self.name_of(n));
        known.is_some_and(|k| k.wants.is_some())
            || self.homes.contains_key(&n.id())
            || !empty(n.fields().get(&F_ROAM))
    }

    /// Keeps where somebody stands to use the thing `n`, at `h`: what it was and what it is, when that is another.
    fn spots_now(
        &mut self,
        tree: &Tree,
        town: &Town,
        h: replica::tree::Handle,
        n: &NodeRef<'_>,
    ) -> Vec<Spot> {
        let known = self.kinds.get(self.name_of(n));
        let is = known.map_or(Vec::new(), |k| spots_of(tree, town, h, &k.points));
        let was = if is.is_empty() {
            self.spots.remove(&n.id())
        } else {
            self.spots.insert(n.id(), is.clone())
        };
        let was = was.unwrap_or_default();
        if was == is {
            return Vec::new();
        }
        was.into_iter().chain(is).collect()
    }

    /// What the world's `entries` and the kinds a creator defined in `tree` say of things that roam and of where somebody
    /// stands to use a thing. Whether the whole world must be looked through for it: a kind a creator defines now is of no
    /// thing that was there before.
    fn read(&mut self, tree: &Tree, entries: &Arc<Json>) -> bool {
        let known = |e: &Json| {
            let points = sim::slots::hand_places::work_points(e);
            let known = Known {
                wants: wants_of(e),
                points: points.into_iter().map(|(_, p)| p).collect(),
            };
            (known.wants.is_some() || !known.points.is_empty()).then_some(known)
        };
        let boot = entries.obj().unwrap_or(&[]).iter();
        let mut kinds: BTreeMap<String, Known> = boot
            .filter_map(|(name, e)| Some((name.clone(), known(e)?)))
            .collect();
        let mut defined = BTreeSet::new();
        for (_, full, bytes) in defined::nodes(tree) {
            let had = self.defined.contains(&full);
            let is = if had {
                self.kinds.get(&full).cloned()
            } else {
                defined::stored(&full, &bytes).and_then(|d| known(&d.entry))
            };
            kinds.extend(is.map(|k| (full.clone(), k)));
            defined.insert(full);
        }
        let (had, was) = (
            std::mem::replace(&mut self.any, kinds.values().any(|k| k.wants.is_some())),
            std::mem::replace(&mut self.kinds, kinds),
        );
        self.defined = defined;
        let other = was.iter().any(|(name, k)| self.kinds.get(name) != Some(k));
        let new = |name: &String| !was.contains_key(name) && !self.defined.contains(name);
        self.any != had || (self.any && (other || self.kinds.keys().any(new)))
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

    /// Takes up `id` as the tree has it, or lets it go.
    fn take_up(
        &mut self,
        tree: &Tree,
        b: &Bodies,
        id: Id,
        effects: &[Effect],
        out: &mut Out,
        now: Micros,
    ) {
        let (was, had) = (self.things.remove(&id), self.homes.remove(&id));
        let Some(node) = tree.handle(id).and_then(|h| tree.node(h)) else {
            return;
        };
        let fields = node.fields();
        let walks = [F_ROAM, F_ROAM_NOW].iter().any(|f| !empty(fields.get(f)));
        let Some((wants, home, placed)) = self.fits(tree, b, id) else {
            // One that no longer roams (its kind changed, somebody took it) is where the tree has it again.
            if walks {
                out.none(id, None);
            }
            return;
        };
        // A creator put it elsewhere: it begins there. In the first tick after a start only that tick itself says so.
        let elsewhere = had.map_or_else(|| puts(effects, id), |had| had != home);
        self.homes.insert(id, home);
        let was = match was {
            _ if elsewhere => None,
            Some(t) if t.wants == wants && Some(t.placed) == placed => {
                self.things.insert(id, t);
                return;
            }
            Some(t) => t.moved,
            None => Moved::of(fields),
        };
        // Somebody put it elsewhere while the world was away: it begins there too. One that stands may have made way out of
        // its circle.
        let was = was.filter(|m| {
            let places = &m.roam.walk().places;
            let past = if places.len() == 1 {
                ROUND_IT
            } else {
                BESIDE[3]
            };
            let round = |p: &Vec3| dist(flat(*p), flat(home.1)) <= wants.within + past;
            places.iter().all(round)
        });
        // Whether its node says why it has nowhere to go, from here.
        let why = |v: &Value| matches!(v, Value::Map(m) if m.contains_key(&WHY));
        let said = fields.get(&F_ROAM_NOW).is_some_and(why)
            && (was.is_some() || empty(fields.get(&F_ROAM)));
        let Some(placed) = placed else {
            // What it stood on is gone, turned or under way: it stays where that leaves it.
            let none = Cell::new(0);
            let yard = Yard {
                town: &b.town,
                floor: b.town.ground,
                surface: None,
                off: Vec3::ZERO,
                stands: &[],
                steps: &none,
            };
            let stood = match was {
                Some(m) if stays(&m, now) => Some(m),
                Some(m) => stands(&m.at(now), now, &wants, seed_at(id, now, 1), &yard),
                None => None,
            };
            match stood {
                _ if said => {}
                Some(m) => out.walk(id, &m, Some(NO_GROUND)),
                None => out.none(id, Some(NO_GROUND)),
            }
            return;
        };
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
        // Whatever its node still says of a walk round another place is not so from this tick on.
        if was.is_none() && walks && !said {
            out.none(id, None);
        }
        // One that stopped and was to choose anew has one place, as one that has nowhere to go.
        let stood = was
            .as_ref()
            .is_some_and(|m| m.roam.walk().places.len() == 1);
        let mut thing = Thing {
            wants,
            placed,
            // The ground may be another than when it was written.
            check: was.is_some().then(Check::default),
            moved: was,
            look: looks_at(id, now, OFTEN),
            beside: Vec::new(),
            said,
            must: !fits || stood,
            not_before: now,
            choosing: None,
            spots: Vec::new(),
            chosen: now,
            around: Vec::new(),
            stamp: None,
        };
        thing.spots = near_spots(&self.spots, &thing);
        self.things.insert(id, thing);
    }

    /// What thing `id` is to do, for one whose kind roams, in no slot and with no box of its own in the ground; its home, its
    /// parent and the place there; and how that lies on the floor it lives on, when it has one.
    fn fits(&self, tree: &Tree, b: &Bodies, id: Id) -> Option<(Wants, (Id, Vec3), Option<Placed>)> {
        let n = tree.node(tree.handle(id)?)?;
        let wants = self.kinds.get(self.name_of(&n))?.wants?;
        if n.slot().is_some() || !empty(n.fields().get(&F_SOLIDS)) {
            return None;
        }
        let place = n.place()?;
        let ahead = place.orientation.rotate(Vec3::new(0, 0, ONE)).ok()?;
        let on = n.parent()?;
        let placed = self.lives_on(tree, b, on).map(|(floor, off)| Placed {
            at: place.position,
            floor,
            off,
            facing: unit([i128::from(ahead.x), i128::from(ahead.z)]),
        });
        Some((wants, (on, place.position), placed))
    }

    /// The floor what stands on node `on` lives on, the open ground or one of what stays where it is, and where the frame of
    /// `on` lies on it; none when it lies there turned, or `on` is under way.
    fn lives_on(&self, tree: &Tree, b: &Bodies, on: Id) -> Option<(Id, Vec3)> {
        let floor = floor_of(tree, &b.town, on);
        if !self.floors.contains(&floor) || under_way(tree, on) {
            return None;
        }
        let (g, p) = (tree.handle(floor)?, tree.handle(on)?);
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
        (to.rot == Quat::IDENTITY).then_some((floor, to.pos))
    }

    /// Which things' ground was cut again since the last tick.
    fn ground_changed(&mut self, b: &mut Bodies, now: Micros) {
        let changed = self.versions != b.town.versions;
        if !changed && self.things.values().all(|t| t.stamp.is_some()) {
            return;
        }
        if changed {
            self.versions = b.town.versions.clone();
        }
        let view = b.town.view();
        for t in self.things.values_mut() {
            let ([x, z], floor) = (t.home(), t.placed.floor);
            let stamp = view.map_stamp(floor, Vec3::new(x, 0, z), t.wants.within + ROUND_IT);
            if t.stamp.replace(stamp).is_some_and(|was| was != stamp) {
                t.ground_is_new(now);
            }
        }
    }

    /// Everybody on the floors things live on, whoever sits or lies in a place there too, and of them those who stay where
    /// they are; and where everybody else is.
    fn about(&mut self, tree: &Tree, b: &Bodies, loads: &[Carried], now: Micros) -> Everybody {
        let floors = self.things.values().map(|t| t.placed.floor);
        let mut on: BTreeMap<Id, About> = floors.map(|f| (f, About::default())).collect();
        let lies = |node: Id| xform_to(tree, tree.handle(node)?, tree.root()).ok();
        let mut plans: BTreeMap<Id, Option<Xform>> = on.keys().map(|f| (*f, lies(*f))).collect();
        let (mut all, mut seen) = (Vec::new(), BTreeMap::new());
        let c = &b.runner.controller;
        for m in c.bodies().chain(c.resting()) {
            let Some((floor, mut met)) = sim::host::met(c, m) else {
                continue;
            };
            let Some(at) = met.next().map(flat) else {
                continue;
            };
            let speed = dist([0, 0], flat(m.linear));
            let lies = plans.entry(floor).or_insert_with(|| lies(floor)).as_ref();
            all.extend(lies.and_then(|x| plan(x, at)).map(|at| {
                let ahead = Vec::new();
                (
                    floor,
                    Mover {
                        at,
                        ahead,
                        speed,
                        room: ROOM,
                    },
                )
            }));
            let Some(on) = on.get_mut(&floor) else {
                continue;
            };
            let ahead = match b.town.corners_left(m.id) {
                _ if speed == 0 => Vec::new(),
                Some((node, corners)) if node == floor => corners,
                _ => vec![onward(at, m.linear)],
            };
            let since = match self.seen.get(&m.id) {
                Some((was, since)) if *was == (floor, at) => *since,
                _ => now,
            };
            seen.insert(m.id, ((floor, at), since));
            on.bodies += 1;
            if speed == 0 {
                on.stand.push((m.id, at));
            }
            let stays = speed == 0 && now - since >= STANDS;
            let still = |at| Still {
                at,
                room: ROOM + STILL_MORE,
            };
            on.stills.extend(stays.then(|| still(at)));
            // The head and the feet of one who lies.
            for end in met.map(flat) {
                on.stills.extend(stays.then(|| still(end)));
                on.movers.push(Mover {
                    at: end,
                    ahead: Vec::new(),
                    speed: 0,
                    room: ROOM,
                });
            }
            on.movers.push(Mover {
                at,
                ahead,
                speed,
                room: ROOM,
            });
        }
        for load in loads {
            let Some(on) = on.get_mut(&load.node) else {
                continue;
            };
            let speed = dist([0, 0], flat(load.velocity));
            on.movers.extend(load.points.iter().map(|p| Mover {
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
        let plans = plans.into_iter().filter_map(|(f, x)| Some((f, x?)));
        Everybody {
            on,
            all,
            plans: plans.collect(),
        }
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

/// `f` for the node `from` of `tree` and every node under it, itself first.
fn each(
    tree: &Tree,
    from: replica::tree::Handle,
    mut f: impl FnMut(replica::tree::Handle, &NodeRef<'_>),
) {
    let mut next = vec![from];
    while let Some(h) = next.pop() {
        next.extend(tree.children(h).unwrap_or(&[]).iter().copied());
        if let Some(n) = tree.node(h) {
            f(h, &n);
        }
    }
}

/// The floor of what stands on node `on`: the nearest at or above it that is walkers' ground of its own, else the open ground.
pub(crate) fn floor_of(tree: &Tree, town: &Town, on: Id) -> Id {
    let mut up = Some(on);
    while let Some(id) = up {
        if town.surfaces.contains_key(&id) {
            return id;
        }
        let node = tree.handle(id).and_then(|h| tree.node(h));
        up = node.and_then(|n| n.parent());
    }
    town.ground
}

/// Whether `node`, or what it is of, is on a course (a punt rowed out). One that has ended is an empty map.
fn under_way(tree: &Tree, node: Id) -> bool {
    let mut up = Some(node);
    while let Some(n) = up.and_then(|id| tree.node(tree.handle(id)?)) {
        if !empty(n.fields().get(&F_COURSE)) {
            return true;
        }
        up = n.parent();
    }
    false
}

/// Whether `m` has a thing stand where it is at `now`, for good.
fn stays(m: &Moved, now: Micros) -> bool {
    let reads = m.at(now);
    let here = |p: &Vec3| flat(*p) == flat(reads.at);
    let ahead = m.change.as_ref().map(|c| c.ahead(now));
    m.roam.walk().places.len() == 1
        && reads.speed == 0
        && ahead.unwrap_or_default().iter().all(here)
}

/// The places `points` of the thing at `h`, each with the floor it stands on and on that floor's plan.
fn spots_of(tree: &Tree, town: &Town, h: replica::tree::Handle, points: &[Vec3]) -> Vec<Spot> {
    if points.is_empty() {
        return Vec::new();
    }
    let parent = tree.node(h).and_then(|n| n.parent());
    let floor = parent.map_or(town.ground, |p| floor_of(tree, town, p));
    let on = tree.handle(floor).and_then(|f| xform_to(tree, h, f).ok());
    let at = |p: &Vec3| Some((floor, on.as_ref()?.point(*p).ok().map(flat)?));
    points.iter().filter_map(at).collect()
}

fn near_spots(all: &BTreeMap<Id, Vec<Spot>>, t: &Thing) -> Vec<[i64; 2]> {
    let near = all.values().flatten().filter(|s| t.minds(s));
    near.map(|(_, p)| *p).collect()
}

/// The last moment, from `now` to `next` on, that is thing `id`'s to look round: its moments, every [`OFTEN`] while
/// somebody is near and farther apart the longer it may wait, are its id's and the world's time's alone, so a start looks
/// when the run before it would have, and many things do not look in one tick.
fn looks_at(id: Id, now: Micros, next: Micros) -> Micros {
    let mut every = OFTEN;
    while every * 2 <= next {
        every *= 2;
    }
    let mine = between(mix(first_seed(id), 0, 0, TAG_LOOK), 0, every - 1);
    let last = now + next.max(OFTEN);
    last - (last - mine).rem_euclid(every)
}

/// The seed of what thing `id` chooses at world time `now`; `what` tells choices of one moment apart.
fn seed_at(id: Id, now: Micros, what: i64) -> u64 {
    roam::seed(mix(first_seed(id), now, what, TAG_SEED))
}

/// Whether `effects` define a kind.
fn defines(effects: &[Effect]) -> bool {
    let new = |c: &Change| matches!(c, Change::Create { kind, .. } if defined::is_definition(kind.as_str()));
    effects.iter().any(|e| match &e.body {
        Rec::Changes(cs) => cs.iter().any(|c| new(&c.change)),
        _ => false,
    })
}

/// The things `effects` give a course, or take it from.
fn on_courses(effects: &[Effect]) -> Vec<Id> {
    let course = |c: &Change| match c {
        Change::Set { node, field, .. } if *field == F_COURSE => Some(*node),
        _ => None,
    };
    let of = |e: &Effect| match &e.body {
        Rec::Changes(cs) => cs.iter().filter_map(|c| course(&c.change)).collect(),
        _ => Vec::new(),
    };
    effects.iter().flat_map(of).collect()
}

/// Whether `effects` put `id`, which was there, to a place: this one or another.
fn puts(effects: &[Effect], id: Id) -> bool {
    let puts = |c: &Change| match c {
        Change::Reparent { node, .. } => *node == id,
        Change::Motion(m) => m.node == id,
        _ => false,
    };
    effects.iter().any(|e| match &e.body {
        Rec::Changes(cs) => cs.iter().any(|c| puts(&c.change)),
        Rec::Transfer(TransferRec::Leave { node, .. }) => *node == id,
        _ => false,
    })
}

/// The nodes `effects` made or moved, and whether they took any away.
fn placed_by(effects: &[Effect]) -> (BTreeSet<Id>, bool) {
    let mut out = BTreeSet::new();
    let mut gone = false;
    let mut change = |c: &Change, out: &mut BTreeSet<Id>| match c {
        Change::Create { node, .. } | Change::Reparent { node, .. } => {
            out.insert(*node);
        }
        Change::Remove { .. } => gone = true,
        Change::Motion(m) => {
            out.insert(m.node);
        }
        Change::Set { .. } | Change::Rows { .. } | Change::Link { .. } | Change::Unlink { .. } => {}
    };
    let mut left = false;
    for e in effects {
        match &e.body {
            Rec::Changes(cs) => cs.iter().for_each(|c| change(&c.change, &mut out)),
            // Into a hand, out of it, or to another floor: it may be here still.
            Rec::Transfer(TransferRec::Leave { node, .. }) => {
                out.insert(*node);
                left = true;
            }
            Rec::Transfer(TransferRec::Arrive { carried, .. }) => {
                carried.iter().for_each(|c| change(&c.change, &mut out))
            }
            _ => {}
        }
    }
    (out, gone || left)
}

/// A thing's own number, from its id.
fn first_seed(id: Id) -> u64 {
    let bytes = replica::encode::encode(&id.to_value()).unwrap_or_default();
    let h = bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h: u64, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    });
    mix(h, 0, 0, TAG_SEED)
}

impl Thing {
    /// Its home on its floor's plan.
    fn home(&self) -> [i64; 2] {
        [
            self.placed.at.x + self.placed.off.x,
            self.placed.at.z + self.placed.off.z,
        ]
    }

    /// `f` with it on its floor of `town`.
    fn on(&mut self, town: &Town, steps: &Cell<usize>, f: impl FnOnce(&mut Thing, &Yard)) {
        let spots = std::mem::take(&mut self.spots);
        let yard = Yard {
            town,
            floor: self.placed.floor,
            surface: town.surfaces.get(&self.placed.floor),
            off: self.placed.off,
            stands: &spots,
            steps,
        };
        f(self, &yard);
        self.spots = spots;
    }

    /// Whether a place somebody stands at matters to its ways.
    fn minds(&self, (floor, spot): &Spot) -> bool {
        let (home, far) = (self.home(), self.wants.within + ROUND_IT);
        // Most of a large world's are far off: told by the plain numbers.
        *floor == self.placed.floor
            && [0, 1].iter().all(|k| (spot[*k] - home[*k]).abs() <= far)
            && dist(*spot, home) <= far
    }

    /// Whether there is anything for it to do.
    fn due(&self, now: Micros) -> bool {
        self.check.is_some() || self.choosing.is_some() || self.look <= now || self.begins(now)
    }

    /// The ground round it, or who stands where on it, is another: its walk is to be checked, and what it was choosing
    /// begins anew; one that had nowhere to go looks again.
    fn ground_is_new(&mut self, now: Micros) {
        self.choosing = None;
        self.check = self.moved.is_some().then(Check::default);
        let goes = |m: &Moved| m.roam.walk().places.len() > 1;
        if !self.moved.as_ref().is_some_and(goes) {
            (self.must, self.not_before) = (true, now);
        }
    }

    fn begins(&self, now: Micros) -> bool {
        self.must && self.choosing.is_none() && now >= self.not_before
    }

    /// `p` of its floor's plan, seen from its parent's frame.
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
                heads: self.placed.facing,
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
            .filter(|s| within(s.at, home, self.wants.within + ROUND_IT))
            .map(|s| Still {
                at: self.here(s.at),
                room: s.room,
            })
            .collect()
    }

    /// `at` of its parent's frame, on its floor's plan.
    fn there(&self, at: Vec3) -> [i64; 2] {
        [at.x + self.placed.off.x, at.z + self.placed.off.z]
    }

    /// Everybody near `at` (its parent's frame), as they are on its floor.
    fn near<'a>(&self, all: &'a [Mover], at: Vec3) -> Vec<&'a Mover> {
        let on = self.there(at);
        all.iter().filter(|m| within(m.at, on, NEAR)).collect()
    }

    /// Everybody of `near` in its parent's frame.
    fn here_of(&self, near: &[&Mover]) -> Vec<Mover> {
        near.iter()
            .map(|m| Mover {
                at: self.here(m.at),
                ahead: m.ahead.iter().map(|p| self.here(*p)).collect(),
                ..**m
            })
            .collect()
    }

    /// Its walk, looked at a little further on ground that was cut again. Until all of it is known to hold, the thing goes on
    /// only where the next moment of its way is open.
    fn checks(&mut self, id: Id, yard: &Yard, now: Micros, out: &mut Out) {
        let (Some(check), Some(moved)) = (&mut self.check, &self.moved) else {
            return;
        };
        let mut holds = None;
        while holds.is_none() && yard.steps.get() < STEPS {
            holds = check.step(moved.roam.walk(), yard);
        }
        let open = match holds {
            Some(all) => all && change_holds(moved, now, yard),
            None => goes_on(moved, now, OPEN, yard),
        };
        if !open {
            self.stops(id, yard, now, out);
            (self.must, self.not_before, self.choosing) = (true, now, None);
        }
        if holds.is_some() || !open {
            self.check = None;
        }
    }

    /// It stops where it is until it has a new walk; whether that was written: one that stands there for good already does
    /// not say so again.
    fn stops(&mut self, id: Id, yard: &Yard, now: Micros, out: &mut Out) -> bool {
        if self.moved.as_ref().is_none_or(|m| stays(m, now)) {
            return false;
        }
        let reads = self.reads(now);
        let Some(m) = stands(&reads, now, &self.wants, seed_at(id, now, 1), yard) else {
            return false;
        };
        self.goes(id, m, out);
        true
    }

    /// Begins a choice of its places from where it is.
    fn begin(
        &mut self,
        id: Id,
        yard: &Yard,
        stills: &[Still],
        taken: Vec<[i64; 2]>,
        now: Micros,
        out: &mut Out,
    ) {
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
            if self.moved.as_ref().is_none_or(|m| stays(m, now))
                && !std::mem::replace(&mut self.said, true)
            {
                match &self.moved {
                    Some(m) => out.walk(id, m, Some(NO_GROUND)),
                    None => out.none(id, Some(NO_GROUND)),
                }
            }
            return;
        };
        self.around = self.stills(stills);
        let taken = taken.into_iter().map(|p| self.here(p)).collect();
        let home = flat(self.placed.at);
        let around = self.around.clone();
        self.choosing = Some(Choosing {
            choice: Choice::new(seed_at(id, now, 0), home, from, self.wants, around, taken),
            first,
        });
    }

    /// Looks at the next candidates of a choice under way, and writes the walk when it is chosen.
    fn choose(&mut self, id: Id, yard: &Yard, movers: &[Mover], now: Micros, out: &mut Out) {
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
            let as_it_is = |m: &Moved| match (&m.roam.walk().places[..], &walk.places[..]) {
                ([was], [is]) => dist(flat(*was), flat(*is)) <= THERE,
                _ => false,
            };
            if self.moved.as_ref().is_some_and(as_it_is) {
                self.not_before = now + CROWD_LEFT;
                return;
            }
            // With one place it looks for more after a while, as one that has none.
            let alone = walk.places.len() == 1;
            if alone {
                self.not_before = now + CROWD_LEFT;
            }
            let reads = self.reads(now);
            yard.passes(movers.len());
            let near = self.here_of(&self.near(movers, reads.at));
            let begun = walk
                .load()
                .map(|roam| onto(&reads, now, first, roam, &self.wants, &near, yard));
            match begun {
                Ok(Some(moved)) => {
                    self.must = alone;
                    self.goes(id, moved, out);
                }
                Ok(None) => {}
                Err(r) => eprintln!("worldd: {} does not roam: {r}", show(id)),
            }
            return;
        }
    }

    /// Takes and writes a new walk, all of it on the ground as it is, with the way onto it.
    fn goes(&mut self, id: Id, moved: Moved, out: &mut Out) {
        out.walk(id, &moved, None);
        self.said = false;
        self.moved = Some(moved);
        self.check = None;
    }

    /// Looks for somebody in its way.
    fn looks(&mut self, id: Id, yard: &Yard, all: &Everybody, now: Micros, out: &mut Out) {
        let reads = self.reads(now);
        let about = &all.on[&self.placed.floor];
        yard.passes(about.movers.len() + all.all.len() - about.bodies);
        let near = self.near(&about.movers, reads.at);
        let on = self.there(reads.at);
        let next = next_look(on, near.iter().copied(), &self.wants, FASTEST);
        // Who is on another floor, or out of doors, may be here by then.
        let next = next.min(all.comes(self.placed.floor, on, &self.wants));
        self.look = looks_at(id, now, next);
        let beside = about.stand.iter().filter(|(_, p)| within(*p, on, SETS_OUT));
        self.beside = beside.take(8).map(|(id, _)| *id).collect();
        let heeds = heeds(on, reads.speed, &self.wants, near.iter().copied());
        let Some(moved) = &self.moved else { return };
        let stood = self.stills(&about.stills);
        let walk = moved.roam.walk();
        let few = walk.places.len();
        // Who stood about has gone, or it found few places: it looks again for more.
        let left = few < ENOUGH && !all_there(&self.around, &stood);
        let again = if left { CROWD_LEFT } else { CHOOSE_AGAIN };
        if !self.must && (left || in_the_way(walk, &stood, self.wants.half)) {
            (self.must, self.not_before) = (true, self.chosen + again);
        }
        let looked = match heeds {
            true => look(moved, now, &self.wants, &self.here_of(&near), yard),
            false => Look::On,
        };
        match looked {
            Look::On => {}
            Look::Change(c) => {
                out.set(id, F_ROAM_NOW, c.to_value());
                self.said = false;
                if let Some(m) = &mut self.moved {
                    m.change = Some(c);
                }
            }
            Look::Lost => {
                // It stops here until its walk is chosen again from here.
                if self.stops(id, yard, now, out) {
                    (self.choosing, self.not_before) = (None, now);
                }
                self.must = true;
            }
        }
    }
}
