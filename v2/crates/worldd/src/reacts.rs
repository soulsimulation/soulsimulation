//! Things that begin something by themselves (#2853): a kind's `reactions` (`replica::kinds::reactions`), watched here.
//!
//! After each tick's commits [`Reacts::due`] looks at what they changed: a field of the thing itself, of one tied to it or
//! of one near it, the world's light and weather; and at the bodies: somebody came near, made a gesture there, the last
//! one left. Where a reaction begins and its needs hold, the timer of its act is set, due in the next tick, and the forms
//! do the act as any other of the world's (`Acts::timer_fired`). So one begun is in the log and is still to come after a
//! restart.
//!
//! - **It costs where it happens.** A world without such things looks at nothing. Else only the fields that something
//!   looks at and the bodies that moved are read, each against the things round it (`cells`).
//! - **No storm.** [`A_TICK`] begin in one tick, those past them in the next ones. A change a reaction made may begin
//!   others, [`CHAIN_MOST`] after each other and no more: the last one says so on its thing. As a kind is defined, a ring
//!   of reactions is refused (`reactions::ring`).
//! - **What would change nothing** isn't begun: a lamp that is lit is not lit again.
//! - **An hour of the day** is a timer of its own, set as the thing is there and again as it was.
//! - **The world comes to them one after another** (#11677), in an order by their ids: its light, weather and hours come
//!   to a share of them each tick, over [`SHARES`] ticks, and over twice as many as often as a share would be more than
//!   [`A_TICK`]. So however many look at it, a tick has no more to do; and a timer on the world's node says after a
//!   restart which of them still have it before them.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use replica::effects::{
    Actor, Body as Rec, Cause, Change, Effect, Envelope, Event, Rest, TimerRec, TransferRec,
    read_id,
};
use replica::encode::{Name, Value};
use replica::ids::{Id, Minter};
use replica::kinds::reactions::{self, NEAR_MOST, On, Reaction};
use replica::pose::Vec3;
use replica::rules::json::Value as Json;
use replica::sky::{self, Calendar, DAY_US};
use replica::time::Micros;
use replica::tree::{NodeRef, Tree};
use replica::world_model::plain;
use sim::ground::scene::xform_to;

use crate::bodies::Bodies;
use crate::closed::{Closed, field_kept};
use crate::roam::floor_of;

/// How many begin in one tick, and how much later those past them do, µs.
const A_TICK: usize = 64;
const TICK: Micros = 50_000;
/// The ticks over which a change of the world comes to all that look at it, 2 s, where they are not too many for it
/// ([`Reacts::shares`]).
const SHARES: i64 = 40;
/// What the name of the timer that says so begins with; then in how many shares, what changed, and to what.
const COMES: &str = "souls:comes-";
/// How many reactions may begin one after the other.
const CHAIN_MOST: u8 = 8;
/// How many times one that counts may be still to come on one thing.
const PENDING_MOST: usize = 16;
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
/// What a move of somebody's writes as it begins and as it ends (`sim::forms`, `sim::activity`).
const MOVED: &str = "souls:form-move";
/// What of the world's own node a reaction may look at.
const SKY: [(u64, &str); 2] = [(sky::F_LIGHT, "light"), (sky::F_WEATHER, "weather")];
/// What comes to those that look at the world where its hours come at other times from now on.
const HOURS_MOVE: &str = "hours";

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

    /// Whether effect `e` sets a field of `n` to a value that it does not hold yet; none for any other effect.
    fn to_set(&self, n: &NodeRef<'_>, e: &Json) -> Option<bool> {
        let plain = text(e, "change") == Some("set");
        let plain = plain && e.get("by").is_none() && e.get("rate").is_none();
        let field = text(e, "field").filter(|_| plain)?;
        Some(self.value(n, field) != Some(reactions::held(None, e.get("to"))))
    }

    /// Whether act `form` sets a field of `n` to a value that it does not hold yet.
    fn sets(&self, n: &NodeRef<'_>, form: &str) -> bool {
        let does = effects(&self.entry, form);
        does.iter().any(|e| self.to_set(n, e) == Some(true))
    }

    /// Whether act `form` would leave `n` as it is.
    fn changes_nothing(&self, n: &NodeRef<'_>, form: &str) -> bool {
        effects(&self.entry, form).iter().all(|e| {
            if let Some(to_set) = self.to_set(n, e) {
                return !to_set;
            }
            let Some(field) = text(e, "field").filter(|_| text(e, "change") == Some("add")) else {
                return false;
            };
            let bound = |k: &str| whole(self.field(field).and_then(|d| d.get(k)));
            match (whole(self.value(n, field).as_ref()), whole(e.get("by"))) {
                (Some(n), Some(by)) if by < 0 => n <= bound("min").unwrap_or(0),
                (Some(n), Some(_)) => bound("max").is_some_and(|m| n >= m),
                _ => false,
            }
        })
    }

    /// How near its rules look for who comes and goes, µm, each once.
    fn rings(&self) -> impl Iterator<Item = i64> {
        self.rules.iter().filter_map(|r| match r.of.on {
            On::Comes(mm, _) | On::Leaves(mm) => Some(mm * 1_000),
            _ => None,
        })
    }

    /// How far round it its rules look at anything, µm; none for one that looks at nothing near it.
    fn reach(&self) -> Option<i64> {
        let mm = self.rules.iter().filter_map(|r| r.of.on.near_mm());
        mm.max().map(|mm| mm * 1_000)
    }

    /// Whether `on` looks at what is tied to its thing by a link of the type `ty`.
    fn ties(&self, on: &On, ty: &str) -> bool {
        let On::Linked(link) = on else {
            return false;
        };
        replica::audience::link_type(text(&self.entry, "kind").unwrap_or(""), link) == ty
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

/// Where a thing that looks at what is near it stands: its floor, where in the world, and how far it looks, µm.
#[derive(Clone, Copy)]
struct Spot {
    floor: Id,
    at: Vec3,
    reach: i64,
}

impl Spot {
    /// Whether one at `at`, on `floor` when it stands on one, is within `r` of it.
    fn near(&self, floor: Option<Id>, at: Vec3, r: i64) -> bool {
        let level = LEVELS[usize::from(floor.is_some_and(|f| f != self.floor))];
        within(self.at, at, r) && (self.at.y - at.y).abs() <= level
    }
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
    /// Whether it is kept from anybody there.
    hides: bool,
    /// The things it is near.
    near: BTreeSet<Id>,
    /// When it was last there; and whether what it stands on was moved since.
    turn: u64,
    moved: bool,
}

/// A change of the world that is on its way to those that look at it.
struct Coming {
    /// What changed, by its name in [`SKY`], or [`HOURS_MOVE`]; and what it came to be.
    what: String,
    now: Json,
    cause: Cause,
    since: Micros,
    /// The shares it comes in, one a tick, and the next of them.
    shares: i64,
    next: i64,
    /// Its timer on the world's node, due when it has come to all; none before it is written.
    timer: Option<Id>,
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
    /// The kinds that are closed: what is in one of them is told to nobody outside.
    pub closed: &'a Closed,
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

    /// Where body `id` is met: its floor, where on it, and where in the world.
    fn met(&self, id: Id) -> Option<(Id, Vec3, Vec3)> {
        let c = &self.bodies?.runner.controller;
        let (floor, mut on) = sim::host::met(c, c.body(id)?)?;
        let on = on.next()?;
        Some((floor, on, self.place(floor, on)?))
    }

    /// Whether `id` is `node` or stands in or on it.
    fn within(&self, id: Id, node: Id) -> bool {
        let up = |at: &Id| self.node(*at)?.parent();
        std::iter::successors(Some(id), up).any(|at| at == node)
    }

    /// Where thing `id`, which looks `reach` far, stands, for one that nobody holds.
    fn spot(&self, id: Id, reach: i64) -> Option<Spot> {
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
        Some(Spot { floor, at, reach })
    }

    /// When the hour that `r` begins at comes next to one that sees it `late` µs late, by the world's own clock.
    fn hour(&self, r: &Reaction, late: Micros) -> Option<Micros> {
        let root = self.tree.node(self.tree.root())?;
        let c = Calendar::read(root.fields())?;
        let at = (self.at - late).max(0);
        let local = c.local(at).ok()?;
        let offset = c.segment(at).0;
        let line = c.line().ok()?;
        (1..=HOURS).find_map(|n| {
            let hour = local.div_euclid(HOUR) + n;
            let of_day = Json::Int(i128::from(hour.rem_euclid(HOURS)));
            let due = || Some(line.x_of(hour * HOUR - offset).ok()? + late);
            r.takes(&of_day).then(due)?
        })
    }

    /// Whether `at` is no more than `late` µs after an hour that `r` begins at.
    fn at_hour(&self, r: &Reaction, at: Micros, late: Micros) -> Option<bool> {
        let root = self.tree.node(self.tree.root())?;
        let c = Calendar::read(root.fields())?;
        let hour = c.local(at).ok()?.div_euclid(HOUR);
        let began = c.line().ok()?.x_of(hour * HOUR - c.segment(at).0).ok()?;
        let of_day = Json::Int(i128::from(hour.rem_euclid(HOURS)));
        Some(r.takes(&of_day) && at - began <= late)
    }
}

fn cell(at: i64) -> i64 {
    at.div_euclid(CELL)
}

/// The cells that one who stands at `s` looks at.
fn cells(s: Spot) -> impl Iterator<Item = [i64; 2]> {
    let of = move |at: i64| cell(at - s.reach - OUT)..=cell(at + s.reach + OUT);
    of(s.at.x).flat_map(move |x| of(s.at.z).map(move |z| [x, z]))
}

/// Whether `a` and `b` are within `r` of each other on the plan.
fn within(a: Vec3, b: Vec3, r: i64) -> bool {
    let d = |a: i64, b: i64| i128::from(a) - i128::from(b);
    let (x, z) = (d(a.x, b.x), d(a.z, b.z));
    x * x + z * z <= i128::from(r) * i128::from(r)
}

/// Where thing `id` is in the order in which the world comes to them, of [`ORDERS`]. Ids made one after another come
/// apart by it.
fn order(id: Id) -> i64 {
    let mut b = id.scope().0.to_vec();
    b.extend(id.counter().to_be_bytes());
    let h = replica::ids::sha256(&b);
    i64::from(u16::from_be_bytes([h[0], h[1]]))
}

const ORDERS: i64 = 1 << 16;

/// How many ticks late what is at `order` sees a change of the world that comes in `shares`.
fn late(order: i64, shares: i64) -> i64 {
    order * shares / ORDERS
}

/// Whether a timer of this name is [`Reacts`]' own, to be fired by nobody: it ends with its change ([`COMES`]).
pub fn keeps(timer: &Name) -> bool {
    timer.as_str().starts_with(COMES)
}

/// The things a world's kinds give reactions to, and what each last saw.
#[derive(Default)]
pub struct Reacts {
    begun: bool,
    /// Each kind's, by the entry a thing is read by and its own kind.
    kinds: BTreeMap<String, Arc<Known>>,
    things: BTreeMap<Id, Thing>,
    /// Who looks at the things of a kind near them, and who at gestures.
    lookers: BTreeMap<String, BTreeSet<Id>>,
    gestures: BTreeSet<Id>,
    /// Who looks at what is tied to them.
    tied: BTreeSet<Id>,
    /// Who looks at the world, by the order in which it comes to them ([`order`]), and how many; and the changes of it
    /// that are on their way to them.
    world: BTreeMap<i64, BTreeSet<Id>>,
    worldly: usize,
    coming: Vec<Coming>,
    /// What each field somebody looks at last held.
    seen: BTreeMap<(Id, String), Json>,
    /// Who looks at what is near, by the cells they look at; how many; and those that came to stand where they do.
    cells: BTreeMap<[i64; 2], BTreeSet<Id>>,
    watching: usize,
    /// Whether it was said that more would.
    too_many: bool,
    fresh: BTreeSet<Id>,
    bodies: BTreeMap<Id, Stood>,
    turn: u64,
    /// The timers of reactions still to come, by how many came before each, and when each is due.
    chains: BTreeMap<Id, (u8, Micros)>,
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
        let gone = |c: &Change| matches!(c, Change::Remove { .. });
        if !self.things.is_empty() && effects.iter().flat_map(changes).any(gone) {
            self.clear(w);
        }
        for e in effects {
            self.follow(w, e, &mut begun, &mut hours);
        }
        self.come(w, &mut begun, &mut hours);
        self.look(w, first, &mut begun);
        if first {
            // Who was near when the world stopped may be gone: a field that is still to be set as nobody is there says
            // that somebody was. Without one nothing tells it, and nothing begins.
            for (id, t) in self.things.iter().filter(|(_, t)| t.spot.is_some()) {
                let Some(n) = w.node(*id) else { continue };
                let was = |b: &Begun| t.known.sets(&n, &t.known.rules[b.rule].of.name);
                for (r, _) in t.here.iter().filter(|(_, here)| here.is_empty()) {
                    begun.extend(leaves(*id, &t.known, *r).filter(was));
                }
            }
        }
        let mut out = self.set(w, begun, mint);
        self.set_hours(w, hours, mint, &mut out);
        self.keep_coming(w, mint, &mut out);
        out
    }

    /// The world as it stands at a start. What this very tick wrote is no field's old value.
    fn start(&mut self, w: &Now<'_>, effects: &[Effect], hours: &mut BTreeSet<Id>) {
        let all = crate::refill::all(w.tree);
        for id in &all {
            self.take_up(w, *id, hours);
        }
        self.still_coming(w);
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
                    let new = self.world.entry(order(id)).or_default().insert(id);
                    self.worldly += usize::from(new);
                }
                On::Gesture(..) => {
                    self.gestures.insert(id);
                }
                _ => {}
            }
        }
        if was.is_none() && known.at_hours().next().is_some() {
            hours.insert(id);
        }
        let mut here: BTreeMap<_, _> = known.rings().map(|r| (r, BTreeSet::new())).collect();
        let mut spot = known.reach().and_then(|r| w.spot(id, r));
        if spot.is_some() && self.watching >= NEAR_MOST {
            if !std::mem::replace(&mut self.too_many, true) {
                eprintln!(
                    "worldd: over {NEAR_MOST} things look at what is near: the others see nothing"
                );
            }
            spot = None;
        }
        if let Some(s) = spot {
            self.watching += 1;
            self.fresh.insert(id);
            for c in cells(s) {
                self.cells.entry(c).or_default().insert(id);
            }
            here.extend(was.into_iter().flat_map(|t| t.here));
        }
        self.things.insert(id, Thing { known, spot, here });
    }

    /// Lets go of every thing that is gone from the world.
    fn clear(&mut self, w: &Now<'_>) {
        let gone = |id: &&Id| w.tree.handle(**id).is_none();
        let gone: Vec<Id> = self.things.keys().filter(gone).copied().collect();
        for id in gone {
            self.let_go(id);
        }
        (self.seen).retain(|(id, _), _| w.tree.handle(*id).is_some());
    }

    fn let_go(&mut self, id: Id) -> Option<Thing> {
        let t = self.things.remove(&id)?;
        self.tied.remove(&id);
        let order = order(id);
        if let Some(who) = self.world.get_mut(&order) {
            self.worldly -= usize::from(who.remove(&id));
            if who.is_empty() {
                self.world.remove(&order);
            }
        }
        self.gestures.remove(&id);
        self.fresh.remove(&id);
        self.lookers.retain(|_, who| {
            who.remove(&id);
            !who.is_empty()
        });
        if let Some(spot) = t.spot {
            self.watching -= 1;
            for c in cells(spot) {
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
    /// rule. What everybody may not see of it nothing else looks at: a reaction would tell it to all.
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
        let kind = plain(n.kind().as_str());
        let near = self.lookers.get(kind);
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
        if let Some((all, at)) = near.zip(near.and_then(|_| w.place(id, Vec3::ZERO))) {
            let round = self.cells.get(&[cell(at.x), cell(at.z)]).into_iter();
            for who in round
                .flatten()
                .filter(|who| **who != id && all.contains(who))
            {
                rules(*who, &|t, on| match (on, t.spot) {
                    (On::Near(of, mm), Some(s)) => of == kind && s.near(None, at, mm * 1_000),
                    _ => false,
                });
            }
        }
        for tie in ties {
            let ty = w.tree.ty(tie).as_str();
            rules(tie.other, &|t, on| t.known.ties(on, ty));
        }
        if found.is_empty() {
            return out;
        }
        if w.closed.hidden_from_all(w.tree, id) {
            found.retain(|(_, by, _)| *by == id || !w.closed.hidden_beside(w.tree, id, *by));
        }
        let known = self.known(w, &n);
        let name = plain(import_eden::entry_name(n.kind().as_str(), n.fields()));
        let kept = |field: &str| field_kept(w.tree, (name, &known.entry), field, id, None);
        found.retain(|(field, by, _)| *by == id || !kept(field));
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
        let (chain, since) = match e.envelope.cause {
            Cause::Intent(id) => self.chains.get(&id).copied().unwrap_or_default(),
            _ => (0, 0),
        };
        if let Rec::Timers(timers) = &e.body {
            for t in timers {
                match t {
                    // One an act of a chain sets for right after it goes on with it. The act was done at the time its
                    // own timer was due, a tick before this one.
                    TimerRec::Set { timer, due, .. } if chain > 0 && due - since < TICK => {
                        self.chains.insert(*timer, (chain, *due));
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
        if !self.gestures.is_empty() {
            for g in e.events.iter().flatten().filter_map(Gesture::of) {
                self.gesture(w, &g, cause, begun);
            }
        }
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
                Change::Set { node, field, .. } if Some(*node) == root => {
                    self.sky(w, *field, cause);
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
                // (a tie that nothing looks through, as an act's hold of what it is done to, is none here)
                Change::Link { ty, ends, .. } if !self.tied.is_empty() => {
                    for (id, by) in [(ends[0], ends[1]), (ends[1], ends[0])] {
                        let looks = |t: &Thing| {
                            let mut rules = t.known.rules.iter();
                            rules.any(|r| t.known.ties(&r.of.on, ty.as_str()))
                        };
                        if self.things.get(&by).is_some_and(looks) {
                            self.remember(w, id);
                        }
                    }
                }
                Change::Reparent { node, .. } => {
                    // (one that goes into a place or out of it may stand where it stood, and be hidden there or not)
                    if let Some(s) = self.bodies.get_mut(node) {
                        s.moved = true;
                    }
                    self.moved(w, *node, hours);
                }
                Change::Motion(m) => self.moved(w, m.node, hours),
                _ => {}
            }
        }
    }

    /// `node` stands or moves elsewhere from now on, and with it all that is in it or on it.
    fn moved(&mut self, w: &Now<'_>, node: Id, hours: &mut BTreeSet<Id>) {
        if self.things.is_empty() {
            return;
        }
        // (nobody stands on a body)
        if (w.bodies).is_none_or(|b| b.runner.controller.body(node).is_none()) {
            for s in self.bodies.values_mut() {
                s.moved |= w.within(s.floor, node);
            }
        }
        let mut open: Vec<_> = w.tree.handle(node).into_iter().collect();
        while let Some(h) = open.pop() {
            open.extend(w.tree.children(h).unwrap_or(&[]));
            let id = w.tree.node(h).map(|n| n.id());
            let looks = |id: &Id| (self.things.get(id)).is_some_and(|t| t.known.reach().is_some());
            if let Some(id) = id.filter(looks) {
                self.take_up(w, id, hours);
            }
        }
    }

    /// Gesture `g`, which begins now, for `cause`: what looks at it near the one who makes it.
    fn gesture(&self, w: &Now<'_>, g: &Gesture, cause: Cause, begun: &mut Vec<Begun>) {
        let Some((floor, _, at)) = w.met(g.body) else {
            return;
        };
        let hides = w.closed.hidden_from_all(w.tree, g.body);
        let round = self.cells.get(&[cell(at.x), cell(at.z)]).into_iter();
        for thing in round.flatten().filter(|id| self.gestures.contains(id)) {
            // One made at somebody or something else is not for this thing.
            let Some(t) = self
                .things
                .get(thing)
                .filter(|_| g.at.is_none_or(|at| at == *thing))
            else {
                continue;
            };
            if hides && w.closed.hidden_beside(w.tree, g.body, *thing) {
                continue;
            }
            let sees = |on: &On| match (on, t.spot) {
                (On::Gesture(name, mm), Some(s)) => {
                    *name == g.name && s.near(Some(floor), at, mm * 1_000)
                }
                _ => false,
            };
            let rules = t.known.rules.iter().enumerate();
            let rules = rules.filter(|(_, rule)| sees(&rule.of.on));
            begun.extend(rules.map(|(rule, _)| Begun {
                thing: *thing,
                rule,
                cause,
                chain: 0,
            }));
        }
    }

    /// In how many shares, one a tick, a change of the world comes to those that look at it now.
    fn shares(&self) -> i64 {
        let mut shares = SHARES;
        while i64::try_from(self.worldly / A_TICK).is_ok_and(|n| n >= shares) {
            shares *= 2;
        }
        shares
    }

    /// Field `field` of the world's own node, which this tick wrote: from now on it comes to those that look at it.
    fn sky(&mut self, w: &Now<'_>, field: u64, cause: Cause) {
        if self.world.is_empty() {
            return;
        }
        // The hours come at other times from now on.
        let (what, now) = if [sky::F_DAY_S, sky::F_CIVIL_ORIGIN, sky::F_OFFSETS].contains(&field) {
            (HOURS_MOVE, Json::Null)
        } else {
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
            (*name, now)
        };
        // (nothing overtakes what is on its way: a lamp sees the night after the dusk)
        let before = self.coming.iter().map(|c| c.shares).max();
        self.coming.push(Coming {
            what: what.to_owned(),
            now,
            cause,
            since: w.at,
            shares: self.shares().max(before.unwrap_or_default()),
            next: 0,
            timer: None,
        });
    }

    /// The changes that were on their way as the world stopped, by their timers: the ticks before this one are done.
    fn still_coming(&mut self, w: &Now<'_>) {
        let Some(root) = w.tree.node(w.tree.root()) else {
            return;
        };
        for (timer, t) in w.tree.timers_on(root.id()) {
            let Some(name) = t.name.as_str().strip_prefix(COMES) else {
                continue;
            };
            let mut name = name.splitn(3, '-');
            let shares = name.next().and_then(|n| n.parse::<i64>().ok());
            let (Some(shares), Some(what)) = (shares.filter(|n| *n > 0), name.next()) else {
                continue;
            };
            let since = t.due - shares * TICK;
            self.coming.push(Coming {
                what: what.to_owned(),
                now: Json::s(name.next().unwrap_or_default()),
                cause: Cause::World,
                since,
                shares,
                next: ((w.at - since) / TICK).clamp(0, shares),
                timer: Some(timer),
            });
        }
        self.coming.sort_by_key(|c| (c.since, c.timer));
    }

    /// The share of those that look at the world to which each change of it comes in this tick, in the order it changed.
    fn come(&mut self, w: &Now<'_>, begun: &mut Vec<Begun>, hours: &mut BTreeSet<Id>) {
        for c in &mut self.coming {
            let to = ((w.at - c.since) / TICK + 1).clamp(c.next, c.shares);
            let first = |share: i64| (share * ORDERS + c.shares - 1) / c.shares;
            let who = self.world.range(first(c.next)..first(to));
            let who = who.flat_map(|(_, who)| who);
            c.next = to;
            if c.what == HOURS_MOVE {
                hours.extend(who);
                continue;
            }
            for (thing, t) in who.filter_map(|id| Some((*id, self.things.get(id)?))) {
                let looks = |r: &Rule| {
                    r.of.on == On::World
                        && r.of.field.as_ref() == Some(&c.what)
                        && r.of.takes(&c.now)
                };
                let rules = t.known.rules.iter().enumerate();
                begun.extend(rules.filter(|(_, r)| looks(r)).map(|(rule, _)| Begun {
                    thing,
                    rule,
                    cause: c.cause,
                    chain: 0,
                }));
            }
        }
    }

    /// The timers on the world's node that say what is still on its way: set as it begins, cleared as it has come to all.
    fn keep_coming(&mut self, w: &Now<'_>, mint: &mut Minter, out: &mut Vec<Effect>) {
        let mut timers = Vec::new();
        for c in &mut self.coming {
            if c.next >= c.shares {
                timers.extend(c.timer.map(|timer| TimerRec::Clear { timer }));
            } else if c.timer.is_none() {
                // (one whose value makes no name goes on, and ends with a restart)
                let (what, shares) = (&c.what, c.shares);
                let name = match &c.now {
                    Json::Str(now) => format!("{COMES}{shares}-{what}-{now}"),
                    _ => format!("{COMES}{shares}-{what}"),
                };
                let set = Name::new(&name).zip(mint.mint().ok());
                timers.extend(set.map(|(name, timer)| {
                    c.timer = Some(timer);
                    let due = c.since + c.shares * TICK;
                    TimerRec::Set { timer, due, name }
                }));
            }
        }
        self.coming.retain(|c| c.next < c.shares);
        if let Some(root) = w.tree.node(w.tree.root()).filter(|_| !timers.is_empty()) {
            out.push(timers_of(w, &root, timers));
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
        self.turn += 1;
        let turn = self.turn;
        let c = &b.runner.controller;
        let mut moved = Vec::new();
        for m in c.bodies().chain(c.resting()) {
            let known = self.bodies.get_mut(&m.id);
            let met = sim::host::met(c, m).and_then(|(floor, mut p)| Some((floor, p.next()?)));
            // (one that sits down or rises is where it was)
            let Some((floor, on)) = met else {
                known.into_iter().for_each(|s| s.turn = turn);
                continue;
            };
            if let Some(s) = known {
                s.turn = turn;
                let step = if m.linear == Vec3::ZERO { 0 } else { STEP };
                let there = within(s.on, on, step) && (s.on.y - on.y).abs() <= step;
                if s.floor == floor && there && !s.moved {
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
            let hides = w.closed.hidden_from_all(w.tree, id);
            near.retain(|thing| match self.things.get_mut(thing) {
                Some(t) => {
                    let seen = !(hides && w.closed.hidden_beside(w.tree, id, *thing));
                    let body = seen.then_some((floor, at));
                    t.passes(*thing, id, body, first, begun)
                }
                None => false,
            });
            let stood = Stood {
                floor,
                on,
                at,
                hides,
                near,
                turn,
                moved: false,
            };
            self.bodies.insert(id, stood);
        }
        // (a thing that came to stand where it does has those near it who stand still)
        for thing in fresh {
            let Some(t) = self.things.get_mut(&thing) else {
                continue;
            };
            for (id, s) in &mut self.bodies {
                let seen = !(s.hides && w.closed.hidden_beside(w.tree, *id, thing));
                let body = seen.then_some((s.floor, s.at));
                match t.passes(thing, *id, body, first, begun) {
                    true => s.near.insert(thing),
                    false => s.near.remove(&thing),
                };
            }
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
            let later = i64::try_from(out.len() / A_TICK).unwrap_or(0) * TICK;
            let due = w.at + later;
            self.chains.insert(timer, (b.chain + 1, due));
            let set = TimerRec::Set {
                timer,
                due,
                name: rule.timer.clone(),
            };
            out.push(entry(Rec::Timers(vec![set]), None));
        }
        out
    }

    /// The timers of the hours that the things `who` wait for: each at the next of them.
    fn set_hours(&self, w: &Now<'_>, who: BTreeSet<Id>, mint: &mut Minter, out: &mut Vec<Effect>) {
        let shares = self.shares();
        for id in who {
            let Some((t, n)) = self.things.get(&id).zip(w.node(id)) else {
                continue;
            };
            let mut timers = Vec::new();
            for rule in t.known.at_hours() {
                let due = w.hour(&rule.of, late(order(id), shares) * TICK);
                let pending = w.tree.timers_on(id).filter(|(_, t)| t.name == rule.timer);
                let pending: Vec<(Id, Micros)> = pending.map(|(timer, t)| (timer, t.due)).collect();
                // (one that is set for its hour stays, though the world comes in more shares by now, or in half as many)
                let its = |at| w.at_hour(&rule.of, at, 2 * shares * TICK) == Some(true);
                let stays = |at| Some(at) == due || (at > w.at && its(at));
                if matches!(pending[..], [(_, at)] if stays(at)) {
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
            out.push(timers_of(w, &n, timers));
        }
    }
}

/// The world's own entry of `timers` on `n`.
fn timers_of(w: &Now<'_>, n: &NodeRef<'_>, timers: Vec<TimerRec>) -> Effect {
    Effect {
        envelope: Envelope {
            sequence: 0,
            at: w.at,
            cause: Cause::World,
            actor: Actor::World,
            audience: n.audience(),
            node: n.id(),
        },
        body: Rec::Timers(timers),
        events: None,
        rest: Rest::new(),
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
            let is = self.spot.zip(body);
            let is = is.is_some_and(|(s, (floor, at))| s.near(Some(floor), at, far));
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

/// A gesture somebody began: who, which one, and at what, when at something.
struct Gesture {
    body: Id,
    name: String,
    at: Option<Id>,
}

impl Gesture {
    /// Reads one from the event a move writes as it begins (`souls:form-move`); it is written again as the move ends.
    fn of(e: &Event) -> Option<Gesture> {
        let Some(Value::Map(m)) = e.fields.get(&3).filter(|_| e.name.as_str() == MOVED) else {
            return None;
        };
        let Some(Value::Bytes(name)) = m.get(&2).filter(|_| !m.contains_key(&9)) else {
            return None;
        };
        let id = |n: u64| read_id(m.get(&n)?).ok();
        let body = id(1)?;
        Some(Gesture {
            body,
            name: reactions::gesture(std::str::from_utf8(name).ok()?),
            at: id(5).filter(|at| *at != body),
        })
    }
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
