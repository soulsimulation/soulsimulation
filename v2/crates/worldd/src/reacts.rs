//! Things that begin something by themselves (#2853): a kind's `reactions` (`replica::kinds::reactions`), watched here.
//!
//! After each tick's commits [`Reacts::due`] looks at what they changed: a field of the thing itself, of one tied to it or
//! of one near it, the world's light and weather; and at who walked: somebody came near, the last one left. Where a
//! reaction begins and its needs hold, the timer of its act is set, due in the next tick, and the forms do the act as
//! any other of the world's (`Acts::timer_fired`). So one begun is in the log and is still to come after a restart.
//!
//! - **It costs where it happens.** A world without such things looks at nothing. Else only the fields that something
//!   looks at and the bodies that moved are read, each against the things round it (`cells`).
//! - **No storm.** [`A_TICK`] begin in one tick, those past them in the next ones. A change a reaction made may begin
//!   others, [`CHAIN_MOST`] after each other and no more: the last one says so on its thing. As a kind is defined, a ring
//!   of reactions is refused (`reactions::ring`).
//! - **What would change nothing** isn't begun: a lamp that is lit is not lit again.
//! - **An hour of the day** is a timer of its own, set as the thing is there and again as it was.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use replica::effects::{
    Actor, Body as Rec, Cause, Change, Effect, Envelope, Event, Rest, TimerRec, TransferRec,
};
use replica::encode::{Name, Value};
use replica::ids::{Id, Minter};
use replica::kinds::reactions::{self, On, Reaction};
use replica::pose::Vec3;
use replica::rules::json::Value as Json;
use replica::sky::{self, Calendar, DAY_US};
use replica::time::Micros;
use replica::tree::{NodeRef, Tree};
use replica::world_model::plain;
use sim::ground::scene::xform_to;

use crate::bodies::Bodies;
use crate::roam::floor_of;

/// How many begin in one tick, and how much later those past them do, µs.
const A_TICK: usize = 64;
const TICK: Micros = 50_000;
/// How many reactions may begin one after the other.
const CHAIN_MOST: u8 = 8;
/// How many times one that counts may be still to come on one thing.
const PENDING_MOST: usize = 16;
/// How many things of a world look at who is near; one past them looks at nobody.
const NEAR_MOST: usize = 1_000;
/// The side of a cell of the plan, µm.
const CELL: i64 = 10_000_000;
/// How far somebody who walks goes before they are looked at again, µm; whoever stops is at once.
const STEP: i64 = 250_000;
/// How much farther than it came near somebody goes before they have left, µm.
const OUT: i64 = 500_000;
/// How much higher or lower somebody may be, µm: on the same floor, and on another.
const LEVELS: [i64; 2] = [10_000_000, 2_000_000];
/// The local day's hours, and one, µs.
const HOURS: i64 = 24;
const HOUR: i64 = DAY_US / HOURS;
/// What of the world's own node a reaction may look at.
const SKY: [(u64, &str); 2] = [(sky::F_LIGHT, "light"), (sky::F_WEATHER, "weather")];

/// One reaction of a kind.
struct Rule {
    of: Reaction,
    /// The timer of its act.
    timer: Name,
    /// Whether twice is another thing than once.
    counts: bool,
}

/// What a kind's entry says that matters here.
struct Known {
    entry: Json,
    rules: Vec<Rule>,
}

fn text<'a>(v: &'a Json, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Json::str)
}

fn whole(v: Option<&Json>) -> Option<i64> {
    match v {
        Some(Json::Int(n)) => i64::try_from(*n).ok(),
        _ => None,
    }
}

impl Known {
    fn of(entry: Json) -> Known {
        let ns = text(&entry, "kind")
            .and_then(|k| k.split_once(':'))
            .map_or("souls", |(ns, _)| ns);
        let rules = reactions::of(&entry).into_iter().filter_map(|of| {
            let known = replica::kinds::newer::of_act(&entry, &of.name).is_none();
            let timer = Name::new(&format!("{ns}:{}", of.name)).filter(|_| known)?;
            let counts = effects(&entry, &of.name)
                .iter()
                .any(|e| text(e, "change") != Some("set"));
            Some(Rule { of, timer, counts })
        });
        let rules = rules.collect();
        Known { entry, rules }
    }

    fn field(&self, name: &str) -> Option<&Json> {
        self.entry.get("state")?.get(name)
    }

    /// What `n`, of this kind, holds in its field `name`.
    fn value(&self, n: &NodeRef<'_>, name: &str) -> Option<Json> {
        let def = self.field(name)?;
        let number = u64::try_from(whole(def.get("n"))?).ok()?;
        Some(reactions::held(n.fields().get(&number), def.get("default")))
    }

    /// Whether act `form` would leave `n` as it is.
    fn changes_nothing(&self, n: &NodeRef<'_>, form: &str) -> bool {
        effects(&self.entry, form).iter().all(|e| {
            let Some(field) = text(e, "field") else {
                return false;
            };
            let now = self.value(n, field);
            let bound = |k: &str| whole(self.field(field).and_then(|d| d.get(k)));
            match (text(e, "change"), whole(e.get("by"))) {
                (Some("set"), None) if e.get("rate").is_none() => {
                    now == Some(reactions::held(None, e.get("to")))
                }
                (Some("add"), Some(by)) => match whole(now.as_ref()) {
                    Some(n) if by < 0 => n <= bound("min").unwrap_or(0),
                    Some(n) => bound("max").is_some_and(|m| n >= m),
                    None => false,
                },
                _ => false,
            }
        })
    }

    /// How near its rules look for somebody, µm, each once.
    fn rings(&self) -> BTreeSet<i64> {
        let near = self.rules.iter().filter_map(|r| match r.of.on {
            On::Comes(mm, _) | On::Leaves(mm) => Some(mm * 1_000),
            _ => None,
        });
        near.collect()
    }

    fn at_hours(&self) -> impl Iterator<Item = &Rule> {
        (self.rules.iter())
            .filter(|r| r.of.on == On::World && r.of.field.as_deref() == Some("hour"))
    }
}

/// The effects of act `form` of `entry`.
fn effects<'a>(entry: &'a Json, form: &str) -> &'a [Json] {
    let form = entry.get("forms").and_then(|f| f.get(form));
    form.and_then(|f| f.get("effects")?.arr()).unwrap_or(&[])
}

/// Where a thing that looks at what is near stands: its floor, and where in the world, µm.
#[derive(Clone, Copy, PartialEq)]
struct Spot {
    floor: Id,
    at: Vec3,
}

/// A thing whose kind has reactions.
struct Thing {
    known: Arc<Known>,
    spot: Option<Spot>,
    /// Who is near, by how near, µm.
    here: BTreeMap<i64, BTreeSet<Id>>,
}

/// A body as it was last looked at.
struct Stood {
    floor: Id,
    on: Vec3,
    at: Vec3,
    /// The things it is near.
    near: BTreeSet<Id>,
    turn: u64,
}

/// One reaction that is to begin: rule `rule` of `thing`, for `cause`, with `chain` before it.
struct Begun {
    thing: Id,
    rule: usize,
    cause: Cause,
    chain: u8,
}

/// The world as it stands after a tick's commits, as [`Reacts::due`] reads it.
pub struct Now<'a> {
    pub tree: &'a Tree,
    pub bodies: Option<&'a Bodies>,
    /// A thing's entry.
    pub entry: &'a dyn Fn(&NodeRef<'_>) -> Option<Json>,
    /// Whether the needs of an act of a thing hold, done by the world: the thing, its entry, the act.
    pub ready: &'a dyn Fn(Id, &Json, &str) -> bool,
    pub at: Micros,
}

impl<'a> Now<'a> {
    fn node(&self, id: Id) -> Option<NodeRef<'a>> {
        self.tree.node(self.tree.handle(id)?)
    }

    /// Where `p` of node `on` is in the world.
    fn place(&self, on: Id, p: Vec3) -> Option<Vec3> {
        let x = xform_to(self.tree, self.tree.handle(on)?, self.tree.root()).ok()?;
        x.point(p).ok()
    }

    /// Where thing `id` stands, for one that nobody holds.
    fn spot(&self, id: Id) -> Option<Spot> {
        let mut up = self.node(id)?.parent();
        let floor = match self.bodies {
            Some(b) => floor_of(self.tree, &b.town, up?),
            None => up?,
        };
        while let Some(on) = up {
            if (self.bodies).is_some_and(|b| b.runner.controller.body(on).is_some()) {
                return None;
            }
            up = self.node(on)?.parent();
        }
        let at = self.place(id, Vec3::ZERO)?;
        Some(Spot { floor, at })
    }

    /// When the hour that `r` begins at comes next, by the world's own clock.
    fn hour(&self, r: &Reaction) -> Option<Micros> {
        let root = self.tree.node(self.tree.root())?;
        let c = Calendar::read(root.fields())?;
        let local = c.local(self.at).ok()?;
        let offset = c.segment(self.at).0;
        let line = c.line().ok()?;
        (1..=HOURS).find_map(|n| {
            let hour = local.div_euclid(HOUR) + n;
            let of_day = Json::Int(i128::from(hour.rem_euclid(HOURS)));
            let due = || line.x_of(hour * HOUR - offset).ok();
            r.takes(&of_day).then(due)?
        })
    }
}

fn cell(at: i64) -> i64 {
    at.div_euclid(CELL)
}

/// The cells a ring of `r` round `at` touches.
fn cells(at: Vec3, r: i64) -> impl Iterator<Item = [i64; 2]> {
    let of = move |at: i64| cell(at - r - OUT)..=cell(at + r + OUT);
    of(at.x).flat_map(move |x| of(at.z).map(move |z| [x, z]))
}

/// Whether `a` and `b` are within `r` of each other on the plan.
fn within(a: Vec3, b: Vec3, r: i64) -> bool {
    let d = |a: i64, b: i64| i128::from(a) - i128::from(b);
    let (x, z) = (d(a.x, b.x), d(a.z, b.z));
    x * x + z * z <= i128::from(r) * i128::from(r)
}

/// The things a world's kinds give reactions to, and what each last saw.
#[derive(Default)]
pub struct Reacts {
    begun: bool,
    /// Each kind's, by the entry a thing is read by and its own kind.
    kinds: BTreeMap<String, Arc<Known>>,
    things: BTreeMap<Id, Thing>,
    /// Who looks at the things of a kind near them.
    lookers: BTreeMap<String, BTreeSet<Id>>,
    /// Who looks at what is tied to them, and who at the world.
    tied: BTreeSet<Id>,
    world: BTreeSet<Id>,
    /// What each field somebody looks at last held.
    seen: BTreeMap<(Id, String), Json>,
    /// Who looks at who is near, by the cells they look at; how many; and those that came to stand where they do.
    cells: BTreeMap<[i64; 2], BTreeSet<Id>>,
    watching: usize,
    fresh: BTreeSet<Id>,
    bodies: BTreeMap<Id, Stood>,
    turn: u64,
    /// The timers of reactions still to come, by how many came before each.
    chains: BTreeMap<Id, u8>,
}

impl Reacts {
    /// After a tick's commits, `effects`: the timer entry of each reaction they begin, on its thing.
    pub fn due(&mut self, w: &Now<'_>, effects: &[Effect], mint: &mut Minter) -> Vec<Effect> {
        let first = !std::mem::replace(&mut self.begun, true);
        let mut begun = Vec::new();
        let mut hours = BTreeSet::new();
        if first {
            self.start(w, effects, &mut hours);
        }
        for e in effects {
            self.follow(w, e, &mut begun, &mut hours);
        }
        self.look(w, first, &mut begun);
        if first {
            // Who was near when the world stopped may be gone.
            for (id, t) in self.things.iter().filter(|(_, t)| t.spot.is_some()) {
                for (r, _) in t.here.iter().filter(|(_, here)| here.is_empty()) {
                    begun.extend(leaves(*id, &t.known, *r));
                }
            }
        }
        let mut out = self.set(w, begun, mint);
        self.set_hours(w, hours, mint, &mut out);
        out
    }

    /// The world as it stands at a start. What this very tick wrote is no field's old value.
    fn start(&mut self, w: &Now<'_>, effects: &[Effect], hours: &mut BTreeSet<Id>) {
        let all = crate::refill::all(w.tree);
        for id in &all {
            self.take_up(w, *id, hours);
        }
        if self.things.is_empty() {
            return;
        }
        for id in all {
            self.remember(w, id);
        }
        if let Some(root) = w.tree.node(w.tree.root()) {
            for (field, name) in SKY {
                let now = reactions::held(root.fields().get(&field), None);
                self.seen.insert((root.id(), name.to_owned()), now);
            }
        }
        for c in effects.iter().flat_map(changes) {
            if let Change::Set { node, field, .. } = c {
                for (name, _) in self.looked_at(w, *node, Some(*field)) {
                    self.seen.remove(&(*node, name));
                }
                for (_, name) in SKY.iter().filter(|(f, _)| f == field) {
                    self.seen.remove(&(*node, (*name).to_owned()));
                }
            }
        }
    }

    fn known(&mut self, w: &Now<'_>, n: &NodeRef<'_>) -> Arc<Known> {
        let kind = n.kind().as_str();
        let name = format!("{} {kind}", import_eden::entry_name(kind, n.fields()));
        let read = || Arc::new(Known::of((w.entry)(n).unwrap_or(Json::Null)));
        self.kinds.entry(name).or_insert_with(read).clone()
    }

    /// Takes up thing `id` as the tree has it, or lets it go.
    fn take_up(&mut self, w: &Now<'_>, id: Id, hours: &mut BTreeSet<Id>) {
        let was = self.let_go(id);
        let Some(n) = w.node(id) else {
            return;
        };
        let known = match &was {
            Some(t) => t.known.clone(),
            None => self.known(w, &n),
        };
        if known.rules.is_empty() {
            return;
        }
        for r in &known.rules {
            match &r.of.on {
                On::Near(kind, _) => {
                    self.lookers.entry(kind.clone()).or_default().insert(id);
                }
                On::Linked(_) => {
                    self.tied.insert(id);
                }
                On::World => {
                    self.world.insert(id);
                }
                _ => {}
            }
        }
        if was.is_none() && known.at_hours().next().is_some() {
            hours.insert(id);
        }
        let rings = known.rings();
        let looks = |r: &Rule| matches!(r.of.on, On::Near(..));
        let near = !rings.is_empty() || known.rules.iter().any(looks);
        let spot = near.then(|| w.spot(id)).flatten();
        let mut here: BTreeMap<i64, BTreeSet<Id>> =
            rings.into_iter().map(|r| (r, BTreeSet::new())).collect();
        if let (Some(spot), Some(r)) = (spot, here.keys().next_back().copied()) {
            if self.watching < NEAR_MOST {
                self.watching += 1;
                self.fresh.insert(id);
                let round = cells(spot.at, r);
                round.for_each(|c| {
                    self.cells.entry(c).or_default().insert(id);
                });
                here.extend(was.into_iter().flat_map(|t| t.here));
            } else {
                eprintln!("worldd: over {NEAR_MOST} things look at who is near: one looks at none");
                here.clear();
            }
        }
        self.things.insert(id, Thing { known, spot, here });
    }

    fn let_go(&mut self, id: Id) -> Option<Thing> {
        let t = self.things.remove(&id)?;
        self.tied.remove(&id);
        self.world.remove(&id);
        self.fresh.remove(&id);
        self.lookers.retain(|_, who| {
            who.remove(&id);
            !who.is_empty()
        });
        if let (Some(spot), Some(r)) = (t.spot, t.here.keys().next_back()) {
            self.watching -= 1;
            for c in cells(spot.at, *r) {
                if let Some(who) = self.cells.get_mut(&c) {
                    who.remove(&id);
                    if who.is_empty() {
                        self.cells.remove(&c);
                    }
                }
            }
        }
        Some(t)
    }

    /// The fields of thing `id` that somebody looks at (`only` the one of this number), each with who does and by which
    /// rule.
    fn looked_at(
        &mut self,
        w: &Now<'_>,
        id: Id,
        only: Option<u64>,
    ) -> BTreeMap<String, Vec<(Id, usize)>> {
        let mut out: BTreeMap<String, Vec<(Id, usize)>> = BTreeMap::new();
        if self.things.is_empty() {
            return out;
        }
        let Some(n) = w.node(id) else {
            return out;
        };
        let near = self.lookers.get(plain(n.kind().as_str()));
        let ties = match self.tied.is_empty() {
            true => &[][..],
            false => w.tree.links_at(id),
        };
        if near.is_none() && ties.is_empty() && !self.things.contains_key(&id) {
            return out;
        }
        let mut found: Vec<(String, Id, usize)> = Vec::new();
        let mut rules = |who: Id, takes: &dyn Fn(&Thing, &On) -> bool| {
            let Some(t) = self.things.get(&who) else {
                return;
            };
            for (i, r) in t.known.rules.iter().enumerate() {
                if let Some(f) = r.of.field.as_ref().filter(|_| takes(t, &r.of.on)) {
                    found.push((f.clone(), who, i));
                }
            }
        };
        rules(id, &|_, on| *on == On::Changed);
        let at = near.and_then(|_| w.place(id, Vec3::ZERO));
        for who in near.into_iter().flatten().filter(|who| **who != id) {
            rules(*who, &|t, on| match (on, t.spot, at) {
                (On::Near(kind, mm), Some(s), Some(at)) => {
                    kind == plain(n.kind().as_str())
                        && within(s.at, at, mm * 1_000)
                        && (s.at.y - at.y).abs() <= LEVELS[0]
                }
                _ => false,
            });
        }
        for tie in ties {
            let ty = w.tree.ty(tie).as_str();
            rules(tie.other, &|t, on| match on {
                On::Linked(link) => {
                    let kind = text(&t.known.entry, "kind").unwrap_or("");
                    replica::audience::link_type(kind, link) == ty
                }
                _ => false,
            });
        }
        if found.is_empty() {
            return out;
        }
        let known = self.known(w, &n);
        for (field, who, rule) in found {
            let number = known.field(&field).and_then(|d| whole(d.get("n")));
            let number = number.and_then(|n| u64::try_from(n).ok());
            if number.is_some() && (only.is_none() || only == number) {
                out.entry(field).or_default().push((who, rule));
            }
        }
        out
    }

    /// Keeps what the fields of `id` that somebody looks at hold.
    fn remember(&mut self, w: &Now<'_>, id: Id) {
        for (field, _) in self.looked_at(w, id, None) {
            self.see(w, id, &field);
        }
    }

    /// What field `field` of `id` has come to hold, when it is another than it last held.
    fn see(&mut self, w: &Now<'_>, id: Id, field: &str) -> Option<Json> {
        let n = w.node(id)?;
        let now = self.known(w, &n).value(&n, field)?;
        let was = self.seen.insert((id, field.to_owned()), now.clone());
        (was.as_ref() != Some(&now)).then_some(now)
    }

    /// What one effect of the tick changed that somebody looks at.
    fn follow(
        &mut self,
        w: &Now<'_>,
        e: &Effect,
        begun: &mut Vec<Begun>,
        hours: &mut BTreeSet<Id>,
    ) {
        let chain = match e.envelope.cause {
            Cause::Intent(id) => self.chains.get(&id).copied().unwrap_or(0),
            _ => 0,
        };
        if let Rec::Timers(timers) = &e.body {
            for t in timers {
                match t {
                    // One an act of a chain sets for right after it goes on with it.
                    TimerRec::Set { timer, due, .. } if chain > 0 && *due <= w.at + TICK => {
                        self.chains.insert(*timer, chain);
                    }
                    TimerRec::Clear { .. } if self.things.contains_key(&e.envelope.node) => {
                        hours.insert(e.envelope.node);
                    }
                    _ => {}
                }
            }
            return;
        }
        let cause = Cause::Effect(e.envelope.sequence);
        if let Rec::Transfer(TransferRec::Leave { node, .. }) = &e.body
            && self.things.contains_key(node)
        {
            self.take_up(w, *node, hours);
        }
        let root = w.tree.node(w.tree.root()).map(|n| n.id());
        for c in changes(e) {
            match c {
                Change::Create { node, .. } => {
                    self.take_up(w, *node, hours);
                    self.remember(w, *node);
                }
                Change::Remove { .. } => {
                    let gone = |id: &&Id| w.tree.handle(**id).is_none();
                    let gone: Vec<Id> = self.things.keys().filter(gone).copied().collect();
                    for id in gone {
                        self.let_go(id);
                    }
                    (self.seen).retain(|(id, _), _| w.tree.handle(*id).is_some());
                }
                Change::Set { node, field, .. } if Some(*node) == root => {
                    self.sky(w, *field, (cause, chain), begun, hours);
                }
                Change::Set { node, field, .. } => {
                    for (name, who) in self.looked_at(w, *node, Some(*field)) {
                        let Some(now) = self.see(w, *node, &name) else {
                            continue;
                        };
                        let takes = |(thing, rule): &(Id, usize)| {
                            let t = self.things.get(thing);
                            t.is_some_and(|t| t.known.rules[*rule].of.takes(&now))
                        };
                        let who = who.into_iter().filter(takes);
                        begun.extend(who.map(|(thing, rule)| Begun {
                            thing,
                            rule,
                            cause,
                            chain,
                        }));
                    }
                }
                Change::Link { ends, .. } if !self.tied.is_empty() => {
                    for id in ends {
                        self.remember(w, *id);
                    }
                }
                Change::Reparent { node, .. } if self.things.contains_key(node) => {
                    self.take_up(w, *node, hours);
                }
                Change::Motion(m) if self.things.contains_key(&m.node) => {
                    self.take_up(w, m.node, hours);
                }
                _ => {}
            }
        }
    }

    /// What field `field` of the world's own node, which this tick wrote, begins.
    fn sky(
        &mut self,
        w: &Now<'_>,
        field: u64,
        (cause, chain): (Cause, u8),
        begun: &mut Vec<Begun>,
        hours: &mut BTreeSet<Id>,
    ) {
        if self.world.is_empty() {
            return;
        }
        // The hours come at other times from now on.
        if [sky::F_DAY_S, sky::F_CIVIL_ORIGIN, sky::F_OFFSETS].contains(&field) {
            hours.extend(&self.world);
        }
        let Some((_, name)) = SKY.iter().find(|(f, _)| *f == field) else {
            return;
        };
        let Some(root) = w.tree.node(w.tree.root()) else {
            return;
        };
        let now = reactions::held(root.fields().get(&field), None);
        let key = (root.id(), (*name).to_owned());
        if self.seen.insert(key, now.clone()).as_ref() == Some(&now) {
            return;
        }
        let who = self.world.iter();
        for (thing, t) in who.filter_map(|id| Some((*id, self.things.get(id)?))) {
            for (rule, r) in t.known.rules.iter().enumerate() {
                let looks = r.of.on == On::World && r.of.field.as_deref() == Some(*name);
                if looks && r.of.takes(&now) {
                    begun.push(Begun {
                        thing,
                        rule,
                        cause,
                        chain,
                    });
                }
            }
        }
    }

    /// Who came near what looks, and who left. At a start (`first`) whoever is there was there before.
    fn look(&mut self, w: &Now<'_>, first: bool, begun: &mut Vec<Begun>) {
        let fresh = std::mem::take(&mut self.fresh);
        if self.cells.is_empty() {
            self.bodies.clear();
            return;
        }
        let Some(b) = w.bodies else {
            return;
        };
        for thing in fresh {
            let Some(t) = self.things.get_mut(&thing) else {
                continue;
            };
            for (id, s) in &mut self.bodies {
                match t.passes(thing, *id, Some((s.floor, s.at)), first, begun) {
                    true => s.near.insert(thing),
                    false => s.near.remove(&thing),
                };
            }
        }
        self.turn += 1;
        let turn = self.turn;
        let c = &b.runner.controller;
        let mut moved = Vec::new();
        for m in c.bodies().chain(c.resting()) {
            let met = sim::host::met(c, m).and_then(|(floor, mut p)| Some((floor, p.next()?)));
            let Some((floor, on)) = met else {
                continue;
            };
            if let Some(s) = self.bodies.get_mut(&m.id) {
                s.turn = turn;
                let step = if m.linear == Vec3::ZERO { 0 } else { STEP };
                if s.floor == floor && within(s.on, on, step) && (s.on.y - on.y).abs() <= step {
                    continue;
                }
            }
            moved.push((m.id, floor, on));
        }
        for (id, floor, on) in moved {
            let Some(at) = w.place(floor, on) else {
                continue;
            };
            let was = self.bodies.remove(&id);
            let mut near = was.map_or_else(BTreeSet::new, |s| s.near);
            let round = self.cells.get(&[cell(at.x), cell(at.z)]);
            near.extend(round.into_iter().flatten());
            near.retain(|thing| match self.things.get_mut(thing) {
                Some(t) => t.passes(*thing, id, Some((floor, at)), first, begun),
                None => false,
            });
            let stood = Stood {
                floor,
                on,
                at,
                near,
                turn,
            };
            self.bodies.insert(id, stood);
        }
        let things = &mut self.things;
        self.bodies.retain(|id, s| {
            if s.turn != turn {
                for thing in &s.near {
                    if let Some(t) = things.get_mut(thing) {
                        t.passes(*thing, *id, None, first, begun);
                    }
                }
            }
            s.turn == turn
        });
    }

    /// The timer of each of `begun` that is to come.
    fn set(&mut self, w: &Now<'_>, begun: Vec<Begun>, mint: &mut Minter) -> Vec<Effect> {
        self.chains.retain(|t, _| w.tree.timers().contains_key(t));
        let (mut out, mut set) = (Vec::new(), BTreeMap::<(Id, usize), usize>::new());
        for b in begun {
            let Some((t, n)) = self.things.get(&b.thing).zip(w.node(b.thing)) else {
                continue;
            };
            let rule = &t.known.rules[b.rule];
            let pending = w.tree.timers_on(b.thing);
            let pending = pending.filter(|(_, t)| t.name == rule.timer).count();
            let here = set.entry((b.thing, b.rule)).or_default();
            let most = if rule.counts { PENDING_MOST } else { 1 };
            if pending + *here >= most
                || t.known.changes_nothing(&n, &rule.of.name)
                || !(w.ready)(b.thing, &t.known.entry, &rule.of.name)
            {
                continue;
            }
            let Ok(timer) = mint.mint() else { continue };
            *here += 1;
            let entry = |body, events| Effect {
                envelope: Envelope {
                    sequence: 0,
                    at: w.at,
                    cause: b.cause,
                    actor: Actor::World,
                    audience: n.audience(),
                    node: b.thing,
                },
                body,
                events,
                rest: Rest::new(),
            };
            if b.chain >= CHAIN_MOST {
                let said = refused(timer, &rule.of.name);
                out.push(entry(Rec::Changes(Vec::new()), Some(vec![said])));
                continue;
            }
            self.chains.insert(timer, b.chain + 1);
            let later = i64::try_from(out.len() / A_TICK).unwrap_or(0) * TICK;
            let set = TimerRec::Set {
                timer,
                due: w.at + later,
                name: rule.timer.clone(),
            };
            out.push(entry(Rec::Timers(vec![set]), None));
        }
        out
    }

    /// The timers of the hours that the things `who` wait for: each at the next of them.
    fn set_hours(
        &self,
        w: &Now<'_>,
        who: BTreeSet<Id>,
        mint: &mut Minter,
        out: &mut Vec<Effect>,
    ) {
        for id in who {
            let Some((t, n)) = self.things.get(&id).zip(w.node(id)) else {
                continue;
            };
            let mut timers = Vec::new();
            for rule in t.known.at_hours() {
                let due = w.hour(&rule.of);
                let pending = w.tree.timers_on(id).filter(|(_, t)| t.name == rule.timer);
                let pending: Vec<(Id, Micros)> = pending.map(|(timer, t)| (timer, t.due)).collect();
                if matches!(pending[..], [(_, at)] if Some(at) == due) {
                    continue;
                }
                // (one that is due is done first)
                let old = pending.iter().filter(|(_, at)| *at > w.at);
                timers.extend(old.map(|(timer, _)| TimerRec::Clear { timer: *timer }));
                if let Some((due, timer)) = due.zip(mint.mint().ok()) {
                    let name = rule.timer.clone();
                    timers.push(TimerRec::Set { timer, due, name });
                }
            }
            if timers.is_empty() {
                continue;
            }
            out.push(Effect {
                envelope: Envelope {
                    sequence: 0,
                    at: w.at,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience: n.audience(),
                    node: id,
                },
                body: Rec::Timers(timers),
                events: None,
                rest: Rest::new(),
            });
        }
    }
}

impl Thing {
    /// Takes in where body `id` is now (none: it is gone from the world). Whether it is near this thing, `me`.
    fn passes(
        &mut self,
        me: Id,
        id: Id,
        body: Option<(Id, Vec3)>,
        first: bool,
        begun: &mut Vec<Begun>,
    ) -> bool {
        let mut near = false;
        for (r, here) in &mut self.here {
            let was = here.contains(&id);
            let far = if was { *r + OUT } else { *r };
            let is = self.spot.zip(body).is_some_and(|(s, (floor, at))| {
                let level = LEVELS[usize::from(s.floor != floor)];
                within(s.at, at, far) && (s.at.y - at.y).abs() <= level
            });
            near |= is;
            if is && !was {
                here.insert(id);
                let comes = |on: &On| match on {
                    On::Comes(mm, least) => {
                        mm * 1_000 == *r && least.is_none_or(|least| here.len() == least)
                    }
                    _ => false,
                };
                let rules = self.known.rules.iter().enumerate();
                let rules = rules.filter(|(_, rule)| !first && comes(&rule.of.on));
                begun.extend(rules.map(|(rule, _)| Begun {
                    thing: me,
                    rule,
                    cause: Cause::World,
                    chain: 0,
                }));
            } else if was && !is {
                here.remove(&id);
                if here.is_empty() {
                    begun.extend(leaves(me, &self.known, *r));
                }
            }
        }
        near
    }
}

/// What begins on `thing` as nobody is within `r` of it any more.
fn leaves(thing: Id, known: &Known, r: i64) -> impl Iterator<Item = Begun> {
    let left = move |on: &On| matches!(on, On::Leaves(mm) if mm * 1_000 == r);
    let rules = known.rules.iter().enumerate();
    let rules = rules.filter(move |(_, rule)| left(&rule.of.on));
    rules.map(move |(rule, _)| Begun {
        thing,
        rule,
        cause: Cause::World,
        chain: 0,
    })
}

/// The changes effect `e` made.
fn changes(e: &Effect) -> impl Iterator<Item = &Change> {
    let all = match &e.body {
        Rec::Changes(changes) => &changes[..],
        Rec::Transfer(TransferRec::Arrive { carried, .. }) => &carried[..],
        _ => &[],
    };
    all.iter().map(|c| &c.change)
}

/// The event that says on a thing that act `form`, by timer `timer`, was one too many after each other.
fn refused(timer: Id, form: &str) -> Event {
    let text = |s: &str| Value::Bytes(s.as_bytes().to_vec());
    let why = format!(
        "{CHAIN_MOST} reactions began one after the other, each by what the one before it changed: this one is left out"
    );
    Event {
        name: Name::new(crate::acts::TIMER_REFUSED).unwrap_or_else(|| unreachable!("a name")),
        fields: BTreeMap::from([
            (1, timer.to_value()),
            (2, text("too-many-steps")),
            (3, text(form)),
            (4, text(&why)),
        ]),
        changes: Vec::new(),
        rest: Rest::new(),
    }
}
