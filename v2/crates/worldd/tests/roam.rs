//! #10179: things the world itself moves, on N2's test world (`testworld::generate`: a square, a hall, a ring, a building
//! with a stair and doors) and among bodies its own controller walks. Two kinds a creator defines, a small slow one and a
//! large faster one, are placed all over the open ground, and [`worldd::roam::Roaming`] is asked tick by tick as the clock
//! asks it, what it gives applied to the world's tree as the clock applies it.
//!
//! - **Alone** they wander, each in its own circle, always on ground a body may stand on and clear of every doorway, never a
//!   jump, and nothing is written while nobody is near. A start on the same tree goes on where they are and writes nothing.
//! - **Beside water**, some to wade and some to swim in, they keep to the shore.
//! - **Among walkers**: how often somebody who walks meets one, and what is written, counted and printed. Nobody's walk
//!   ends other than it would.
//! - **On ground that changes**: a wall across its way, a house over it, a load set down on it: it stops before it, on the
//!   tick, and has another walk soon; so does one a start finds a walk of on ground that changed while the world was away.
//! - **As one is placed**: alone, with a hundred others, there as the world begins, moved by its creator or let out of a pen,
//!   it takes its first step within seconds, and a hundred do not take theirs together.
//! - **The world's own**: nobody else writes a walk; a thing taken away or put elsewhere is followed; nothing of it keeps a
//!   world awake.
//! - **On a building's floor** (`roam/floors.rs`): in a room, upstairs and on a roof as on the open ground.
//!
//! `ROAM_MINUTES` sets how long the walkers walk (default 20 minutes of world time).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use replica::apply::Replica;
use replica::bodies::{Class, Family, Resource};
use replica::edit::{Edit, Op, Ref, Spot, World, check};
use replica::effects::{Actor, Body as Rec, Change, Effect, Part};
use replica::encode::{Name, Value, encode};
use replica::ids::{Id, Minter, Scope};
use replica::kinds::defined;
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::roam::{
    Doing, F_ROAM, F_ROAM_NOW, Moved, NO_GROUND, WHY, WORLD_ONLY, between, has_walk, mix, place_at,
};
use replica::rules::json::Value as Json;
use replica::world_model::{Audience, plain};
use sim::edit::{Committed, commit, plan};
use sim::ground::scene::F_SOLIDS;
use sim::host::Carried;
use sim::roam::keep::Mover;
use sim::walk::town::Town;
use skills::wind_down;
use worldd::bodies::{Ask, Asked, Bodies};
use worldd::roam::Roaming;

#[path = "roam/floors.rs"]
mod floors;

const M: i64 = 1_000_000;
const TICK: i64 = 50_000;
/// A walker's room, half of what two bodies keep between their middles, and the half sides of the two kinds, µm.
const ROOM: i64 = 340_000;
const BODY: i64 = 280_000;
const SMALL: i64 = 215_000;
const LARGE: i64 = 450_000;

fn record(name: &str, size: [i64; 3], roams: &str) -> Vec<u8> {
    let head = format!(r#""format":"souls-entry/1","kind":"yard:{name}","owner":"thing""#);
    let bounds = format!(r#""geometry":{{"bounds_mm":{size:?}}}"#);
    let rest = r#""motion":{"how":"fixed"},"loose":{"ever":true}"#;
    let text = format!(r#"{{{head},{bounds},{rest},"roams":{roams}}}"#);
    defined::read(text.as_bytes(), &|_| false)
        .expect("a creator's record")
        .bytes
}

fn small() -> Vec<u8> {
    record(
        "small",
        [430, 330, 370],
        r#"{"within_mm":4000,"speed_mm_s":250,"hurry_mm_s":600,"rest_us":[3000000,9000000]}"#,
    )
}

fn large() -> Vec<u8> {
    record(
        "large",
        [400, 600, 900],
        r#"{"within_mm":6000,"speed_mm_s":700,"hurry_mm_s":1500,"rest_us":[3000000,20000000],"body":"dog"}"#,
    )
}

fn some(n: i64, tag: i64, a: i64, b: i64) -> i64 {
    between(mix(0x5eed, n, tag, 0), a, b)
}

fn flat(p: Vec3) -> [i64; 2] {
    [p.x, p.z]
}

fn dist(a: [i64; 2], b: [i64; 2]) -> i64 {
    let d = [0, 1].map(|k| i128::from(b[k] - a[k]));
    (d[0] * d[0] + d[1] * d[1]).isqrt() as i64
}

/// The walks that ended in a tick, and how.
type Ended = Vec<(Id, Result<(), String>)>;

struct W {
    live: Replica,
    root: Id,
    ground: Id,
    /// The world's nodes by name (`building/floor-1`, ...).
    nodes: BTreeMap<String, Id>,
    world: World,
    minter: Minter,
    intents: Minter,
    entries: Arc<Json>,
    bodies: Bodies,
    roaming: Roaming,
    now: i64,
    /// Each thing and its half side.
    things: BTreeMap<Id, i64>,
    /// Nothing of the world's own moves in it.
    still: bool,
    /// What crews carry in it.
    loads: Vec<Carried>,
    /// Things whose records the world refuses, and how often it did.
    refuses: BTreeSet<Id>,
    refused: u32,
    /// It is started again once in this time, µs.
    starts: Option<i64>,
    /// The kind of a thing with boxes of its own.
    solid: Name,
    cost: Cost,
}

/// What the things took of the ticks, and what they wrote.
#[derive(Clone, Copy, Default)]
struct Cost {
    ticks: u32,
    ns: u64,
    most: u64,
    records: u64,
    bytes: u64,
}

impl W {
    /// The test world with `n` small and `m` large ones placed on its open ground, and nobody in it.
    fn new(n: i64, m: i64) -> W {
        let text = testworld::generate(1, 0).expect("the test world").text;
        W::of(&text, [[-90, 110], [-40, 100]], n, m)
    }

    /// The world `text` with `n` small and `m` large ones placed on its open ground in `spread`, m along x and z.
    fn of(text: &str, spread: [[i64; 2]; 2], n: i64, m: i64) -> W {
        let im = import_eden::load(text).expect("the world loads");
        let (root, ground) = (im.nodes["world"], im.nodes["ground"]);
        let h = import_eden::header(root, &im.rules).expect("a header");
        let next = im.tree.to_state().next;
        let solid = {
            let on = im
                .tree
                .children(im.tree.handle(ground).expect("the ground"));
            let of = |h: &replica::tree::Handle| im.tree.node(*h);
            let boxes = |n: &replica::tree::NodeRef<'_>| n.fields().contains_key(&F_SOLIDS);
            let n = on.unwrap_or(&[]).iter().filter_map(of).find(boxes);
            n.map_or(Name::new("eden:none").expect("a name"), |n| {
                n.kind().clone()
            })
        };
        let doors = sim::links::Doors::new(h.clone(), im.rules.clone(), next);
        let town = Town::new(im.tree.frozen(), ground, doors).expect("the world's walking");
        let mut w = W {
            live: Replica::restored(h, im.tree, next),
            root,
            ground,
            nodes: im.nodes,
            world: World {
                creator: Id::new(Scope([0xc0; 16]), 1).expect("an id"),
                kinds: im.rules.kinds.clone(),
            },
            minter: Minter::new(Scope([0x77; 16])),
            intents: Minter::new(Scope([0x11; 16])),
            // As a served world's: a creator's kind that carries nothing and holds no parts is not among them.
            entries: Arc::new(Json::Obj(Vec::new())),
            bodies: Bodies::new(town, TICK).expect("bodies"),
            roaming: Roaming::default(),
            now: 1_000 * M,
            things: BTreeMap::new(),
            still: false,
            loads: Vec::new(),
            refuses: BTreeSet::new(),
            refused: 0,
            starts: None,
            solid,
            cost: Cost::default(),
        };
        w.bodies.begin(w.now);
        let (a, small_kind) = w.define(1, &small());
        let (b, large_kind) = w.define(2, &large());
        w.edit(vec![a, b]).expect("defined");
        let mut k = 0;
        for i in 0..n + m {
            let at = loop {
                k += 1;
                let on = |i: usize| some(k, i as i64 + 1, spread[i][0] * M, spread[i][1] * M);
                let p = [on(0), on(1)];
                if let Some(y) = w.stands(p) {
                    break Vec3::new(p[0], y, p[1]);
                }
            };
            let (kind, half) = if i < n {
                (&small_kind, SMALL)
            } else {
                (&large_kind, LARGE)
            };
            let op = w.place(1, kind, at);
            let names = w.edit(vec![op]).expect("placed");
            w.things.insert(names[&1], half);
        }
        w
    }

    /// The height of the open ground at `p`, where a body may stand there.
    fn stands(&self, p: [i64; 2]) -> Option<i64> {
        self.stands_on(self.ground, p)
    }

    /// The height of `floor` at `p` of its frame, where a body may stand there.
    fn stands_on(&self, floor: Id, p: [i64; 2]) -> Option<i64> {
        let frame = Frame {
            node: floor,
            slot: None,
        };
        self.bodies.town.surfaces[&floor]
            .place(floor, frame, Vec3::new(p[0], 0, p[1]), Quat::IDENTITY)
            .ok()
            .map(|b| b.pose.position.y)
    }

    /// The floor thing `id` stands on, or the open ground, and where its parent's frame stands there.
    fn floor(&self, id: Id) -> (Id, Vec3) {
        let tree = self.live.tree();
        let up = |id: Id| tree.node(tree.handle(id)?)?.parent();
        let parent = up(id).expect("a parent");
        let mut on = Some(parent);
        while let Some(f) = on.filter(|f| !self.bodies.town.surfaces.contains_key(f)) {
            on = up(f);
        }
        let Some(floor) = on else {
            return (self.ground, Vec3::ZERO);
        };
        let of = |id: Id| tree.handle(id).expect("a node");
        let to = sim::ground::scene::xform_to(tree, of(parent), of(floor)).expect("above it");
        assert_eq!(to.rot, Quat::IDENTITY);
        (floor, to.pos)
    }

    fn define(&self, name: u64, bytes: &[u8]) -> (Op, String) {
        let full = defined::read(bytes, &|_| false).expect("a record").full;
        let mut op = self.place(name, &defined::kind().0, Vec3::ZERO);
        if let Op::Place { parent, fields, .. } = &mut op {
            *parent = Ref::Node(self.root);
            fields.insert(
                defined::NAME,
                Value::Text(Name::new(&full).expect("a name")),
            );
            fields.insert(defined::ENTRY, Value::Bytes(bytes.to_vec()));
        }
        (op, full)
    }

    fn place(&self, name: u64, kind: &str, position: Vec3) -> Op {
        Op::Place {
            name,
            kind: Name::new(kind).expect("a name"),
            parent: Ref::Node(self.ground),
            at: Spot {
                slot: None,
                position,
                orientation: Quat::IDENTITY,
                support: Support::None,
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        }
    }

    /// The creator's edit, checked, planned and committed as the world's: the ids its names were given.
    fn edit(&mut self, ops: Vec<Op>) -> Result<BTreeMap<u64, Id>, &'static str> {
        self.commits(ops).map(|done| done.names)
    }

    fn commits(&mut self, ops: Vec<Op>) -> Result<Committed, &'static str> {
        let e = Edit {
            claim: None,
            intent: self.intents.mint().expect("an id"),
            actor: Actor::Creator(self.world.creator),
            planned: self.live.version(),
            ops,
        };
        let copy = self.live.frozen();
        let checked = check(e, &copy, &self.world).map_err(|r| r.name)?;
        let planned = plan(checked, &copy, None).map_err(|r| r.name)?;
        commit(&mut self.live, &mut self.minter, &planned, &[], self.now).map_err(|r| r.name)
    }

    /// The creator's edit, and the ground cut again after it as the world cuts it: the new things' ids, and the effects its
    /// tick has of it.
    fn build(&mut self, ops: Vec<Op>) -> (BTreeMap<u64, Id>, Vec<Effect>) {
        let base = self.live.tree().frozen();
        let done = self.commits(ops).expect("built");
        let town = &mut self.bodies.town;
        let r = Town::rebuild(
            base,
            self.live.header(),
            town.ground,
            &town.versions,
            &town.basis(),
            &done.part,
        );
        town.install(r.expect("the ground is cut again"), &done.part)
            .expect("installed");
        (done.names, done.part.effects.clone())
    }

    /// A thing with one box, `half` µm to each side along x and z and `high` µm high, standing `up` µm above the ground at
    /// `at`.
    fn boxed(&self, name: u64, at: Vec3, half: [i64; 2], [up, high]: [i64; 2]) -> Op {
        let int = |v: i64| match u64::try_from(v) {
            Ok(u) => Value::Uint(u),
            Err(_) => Value::Nint(u64::try_from(-1 - v).expect("a whole number")),
        };
        let mut op = self.place(name, self.solid.as_str(), at);
        if let Op::Place { fields, .. } = &mut op {
            // In mm, as every thing's boxes are kept.
            let mm = |v: i64| v / 1_000;
            let [wide, deep, low, top] = [half[0], half[1], up, up + high].map(mm);
            let row = [0, 0, wide, deep, 0, low, top, 5, 0].map(int);
            fields.insert(F_SOLIDS, Value::Array(vec![Value::Array(row.to_vec())]));
        }
        op
    }

    /// The `n`th person, somewhere on the open ground.
    fn person(&mut self, n: u64) -> Id {
        let at = (0..)
            .find_map(|k| {
                let k = 10_000 * (n as i64 + 1) + k;
                let p = [some(k, 1, -25 * M, 25 * M), some(k, 2, -25 * M, 25 * M)];
                self.stands(p).map(|_| Vec3::new(p[0], 0, p[1]))
            })
            .expect("a place");
        self.person_at(n, at)
    }

    /// The `n`th person, at `at`.
    fn person_at(&mut self, n: u64, at: Vec3) -> Id {
        let id = Id::new(Scope([0x5e; 16]), n + 1).expect("an id");
        let frame = Frame {
            node: self.ground,
            slot: None,
        };
        let body = self.bodies.town.surfaces[&self.ground]
            .place(id, frame, at, Quat::IDENTITY)
            .expect("on the ground");
        self.bodies.add_body(humanoid(), body).expect("a body");
        id
    }

    /// The `n`th person, asked to lie down on a mat right there: its middle at `at`, along z, or for a `quarter` of 1 along x.
    fn lies_down(&mut self, n: u64, at: [i64; 2], quarter: i64) -> Id {
        let y = self.stands(at).expect("ground");
        let body = self.person_at(n, Vec3::new(at[0], y, at[1]));
        let mat = Id::new(Scope([0x3a; 16]), n + 1).expect("an id");
        let place = sim::slots::PlaceAt {
            thing: mat,
            place: replica::moves::Place {
                slot: 1,
                height: 80_000,
                stand: [0, 0],
            },
            point: Vec3::new(at[0], y + 80_000, at[1]),
            facing: Quat::IDENTITY,
            floor: self.ground,
            more: Vec::new(),
            turns: Vec::new(),
            yaw: quarter * 90_000,
        };
        self.bodies.add_place(place).expect("a place");
        let asked = Asked {
            body,
            actor: Actor::Soul(body),
            ask: Ask::Lie { thing: mat },
            fallbacks: Vec::new(),
        };
        let intent = Id::new(Scope([0x3b; 16]), n + 1).expect("an id");
        self.bodies.agent_acted(body, self.now);
        let started = self.bodies.start(vec![(intent, asked)]);
        assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
        body
    }

    /// Fifteen seconds, in which whoever was asked to lies down: how many did.
    fn until_they_lie(&mut self) -> usize {
        let mut down = 0;
        for _ in 0..15 * M / TICK {
            let (_, ended) = self.tick(&[]);
            down += ended.iter().filter(|(_, r)| r.is_ok()).count();
            // Whether a place is in reach is answered off the clock: it lies down once answered.
            let started = self.bodies.start(Vec::new());
            assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
        }
        down
    }

    /// One tick of the world's: the bodies' step, then the things it moves itself, `effects` the tick's own so far. How
    /// many effects were written, and the walks that ended.
    // Reads a clock to say what a tick takes; nothing of the world is decided by it.
    #[allow(clippy::disallowed_methods)]
    fn tick(&mut self, effects: &[Effect]) -> (usize, Ended) {
        self.now += TICK;
        let ended = self.bodies.step(self.now);
        if self.still {
            return (0, ended);
        }
        if self.starts.is_some_and(|every| self.now % every == 0) {
            self.roaming = Roaming::default();
        }
        let entries = Arc::clone(&self.entries);
        let loads = self.loads.clone();
        let began = std::time::Instant::now();
        let out = self.roaming.tick(
            self.live.tree(),
            &mut self.bodies,
            &entries,
            |_| loads,
            effects,
            self.now,
        );
        let took = u64::try_from(began.elapsed().as_nanos()).unwrap_or(u64::MAX);
        let n = out.len();
        let c = &mut self.cost;
        c.ticks += 1;
        c.ns += took;
        c.most = c.most.max(took);
        c.records += n as u64;
        for e in &out {
            c.bytes += encode(&e.to_value()).map_or(0, |b| b.len() as u64);
        }
        if n > 0 {
            let mut roaming = std::mem::take(&mut self.roaming);
            roaming.write(out, |effects| self.write(effects));
            self.roaming = roaming;
        }
        (n, ended)
    }

    fn write(&mut self, effects: Vec<Effect>) -> Result<(), &'static str> {
        if effects
            .iter()
            .any(|e| self.refuses.contains(&e.envelope.node))
        {
            self.refused += 1;
            return Err("refused by the test");
        }
        let first = self.live.version();
        let rows = effects.into_iter().zip(first..).map(|(mut e, sequence)| {
            e.envelope.sequence = sequence;
            e.to_value()
        });
        let v = Value::Map(BTreeMap::from([
            (1, Value::Bytes(self.live.header().hash().to_bytes())),
            (2, Value::Array(rows.collect())),
        ]));
        let part = Part::read(&encode(&v).expect("bytes")).expect("a part");
        self.live.apply(&part).expect("the world takes it");
        Ok(())
    }

    /// Where `id` is now, as whoever reads its node has it.
    fn at(&self, id: Id) -> Vec3 {
        let tree = self.live.tree();
        let node = tree.node(tree.handle(id).expect("a thing"));
        place_at(node.expect("a thing").fields(), self.home(id), self.now)
    }

    fn field(&self, id: Id, field: u64) -> Option<Value> {
        let tree = self.live.tree();
        tree.node(tree.handle(id)?)?.fields().get(&field).cloned()
    }

    /// Whether a thing at `p` of floor `node` is as far from every doorway as it keeps.
    fn off_ways(&self, node: Id, p: Vec3) -> bool {
        let town = &self.bodies.town;
        let frame = Frame { node, slot: None };
        let body = town.surfaces[&node].place(node, frame, p, Quat::IDENTITY);
        body.is_ok_and(|b| !town.in_passage_by(&b, node, b.pose.position, 300_000))
    }

    /// How many of the things have somewhere to go.
    fn moves(&self) -> usize {
        let goes = |m: Moved| m.roam.walk().places.len() > 1;
        let of = |id: &&Id| self.walk(**id).is_some_and(goes);
        self.things.keys().filter(of).count()
    }

    fn walk(&self, id: Id) -> Option<Moved> {
        let tree = self.live.tree();
        Moved::of(tree.node(tree.handle(id)?)?.fields())
    }

    fn home(&self, id: Id) -> Vec3 {
        let tree = self.live.tree();
        let node = tree
            .node(tree.handle(id).expect("a thing"))
            .expect("a thing");
        node.place().expect("placed").position
    }

    /// Lets each choose its first walk; how many have one with somewhere to go.
    fn settle(&mut self) -> usize {
        for _ in 0..120 * M / TICK {
            self.tick(&[]);
        }
        self.moves()
    }
}

/// `m` read tick by tick: on ground a body may stand on, at its height, in its circle, and never a jump.
fn walks_well(w: &W, id: Id, m: &Moved, from: i64, for_s: i64) {
    let (home, half) = (w.home(id), w.things[&id]);
    let (floor, off) = w.floor(id);
    let within = if half == SMALL { 4 * M } else { 6 * M };
    let mut last: Option<Vec3> = None;
    for r in m.window(from, 200_000, usize::try_from(for_s * 5).unwrap()) {
        let on = r.at.plus(off).expect("near");
        let y = w.stands_on(floor, flat(on));
        assert!(
            y.is_some_and(|y| (y - on.y).abs() <= 260_000),
            "{id:?}: {r:?} on {y:?}"
        );
        assert!(w.off_ways(floor, on), "{id:?} in a doorway: {r:?}");
        let far = dist(flat(r.at), flat(home));
        assert!(far <= within + 700_000, "{id:?} is {far} um from home");
        if let Some(was) = last {
            let gone = dist(flat(was), flat(r.at));
            assert!(
                gone <= 400_000,
                "{id:?} went {gone} um in a fifth of a second"
            );
        }
        last = Some(r.at);
    }
}

#[test]
fn alone_they_wander_on_the_open_ground_and_nothing_is_written() {
    let mut w = W::new(20, 2);
    let walking = w.settle();
    println!("{walking} of 22 have somewhere to go");
    assert!(walking >= 18, "{walking}");
    let mut written = 0;
    let begun = w.now;
    for _ in 0..3_600 * M / TICK {
        written += w.tick(&[]).0;
    }
    assert_eq!(written, 0, "an hour with nobody near");
    let ids: Vec<Id> = w.things.keys().copied().collect();
    for id in &ids {
        if let Some(m) = w.walk(*id) {
            walks_well(&w, *id, &m, begun, 3_600);
        }
    }
    // Nothing of them is due: a world sleeps over them.
    assert_eq!(w.bodies.next_due(), None);
    // Started again on the same tree they are where they were, and nothing is written.
    let was: Vec<_> = ids
        .iter()
        .map(|id| w.walk(*id).map(|m| m.at(w.now)))
        .collect();
    w.roaming = Roaming::default();
    let mut again = 0;
    for _ in 0..30 * M / TICK {
        again += w.tick(&[]).0;
    }
    assert_eq!(w.roaming.len(), 22);
    assert_eq!(again, 0, "a start writes nothing");
    let is: Vec<_> = ids
        .iter()
        .map(|id| w.walk(*id).map(|m| m.at(w.now - 30 * M)))
        .collect();
    assert_eq!(was, is);
}

/// Two waters on flat ground, one to wade and one to swim in, each 6 m square in the middle of its 16 m of shore.
const WATERS: [[i64; 2]; 2] = [[5, 5], [21, 5]];
const WIDE: i64 = 6;

fn shore() -> String {
    let water = |i: usize, level: i64| {
        let [x, z] = WATERS[i].map(|v| v * 1_000);
        let (far, side) = (x + WIDE * 1_000, z + WIDE * 1_000);
        format!(
            r#"{{"id":"w{i}.water","of":"water","kind":"pond","name":"w{i}","level":{level},
            "polygon":[[{x},{z}],[{far},{z}],[{far},{side}],[{x},{side}]]}}"#
        )
    };
    // 17 x 17 heights of four bytes and 16 x 16 classes of one, all 0.
    let (heights, classes) = ("A".repeat(1_542) + "==", "A".repeat(342) + "==");
    let tile =
        |x: i64| format!(r#"{{"tx":{x},"tz":0,"heights":"{heights}","classes":"{classes}"}}"#);
    format!(
        r#"{{"format":"souls/import-eden/1","kinds":[],"things":[],"doors":[],"places":[{},{}],"bake":{{}},
        "byRef":{{}},"ground":{{"tileM":16,"tiles":[{},{}]}}}}"#,
        water(0, 300),
        water(1, 1_500),
        tile(0),
        tile(1)
    )
}

#[test]
fn beside_water_they_keep_to_the_shore() {
    let mut w = W::of(&shore(), [[1, 31], [1, 15]], 10, 2);
    for [x, z] in WATERS {
        let middle = [(x + WIDE / 2) * M, (z + WIDE / 2) * M];
        assert_eq!(
            w.stands(middle),
            None,
            "the middle of a water is no dry ground"
        );
    }
    let walking = w.settle();
    let (mut nearest, mut round) = (i64::MAX, 0);
    let ids: Vec<Id> = w.things.keys().copied().collect();
    for id in ids {
        let Some(m) = w.walk(id) else { continue };
        walks_well(&w, id, &m, w.now, 3_600);
        for [x, z] in WATERS {
            let mut sides = [false; 4];
            for r in m.window(w.now, 200_000, 18_000) {
                let p = flat(r.at);
                // How far outside each side of the water it is; inside all four it is in the water.
                let off = [
                    x * M - p[0],
                    p[0] - (x + WIDE) * M,
                    z * M - p[1],
                    p[1] - (z + WIDE) * M,
                ];
                let out = off.into_iter().max().expect("four");
                assert!(out >= 0, "{id:?} is {} um into the water at {p:?}", -out);
                nearest = nearest.min(out);
                sides = [0, 1, 2, 3].map(|k| sides[k] || off[k] == out);
            }
            round += usize::from(sides.iter().filter(|s| **s).count() > 1);
        }
    }
    println!(
        "{walking} of 12 walk beside water, {round} times past a corner of it, {nearest} um from it at the nearest"
    );
    assert!(walking >= 8 && round > 0, "{walking}, {round}");
}

/// Boxes put where the things walk, one for each: across the way it is on, over the place it is at, or low and right on it,
/// `turn` saying which. Their ops, and each box, µm on the plan: least x and z, most x and z.
fn put_in_the_way(w: &W, turn: usize) -> (Vec<Op>, Vec<[i64; 4]>) {
    let (mut ops, mut boxes) = (Vec::new(), Vec::new());
    for (k, id) in w.things.keys().enumerate() {
        let Some(m) = w.walk(*id) else { continue };
        let here = m.at(w.now);
        let on = |t: i64| m.at(w.now + t).at;
        // The first place at least 0.7 m on, within a minute: the wall stands right before it, across its way.
        let next = (1..600)
            .map(|t| on(t * M / 10))
            .find(|p| dist(flat(*p), flat(here.at)) > 700_000);
        let (at, half, tall) = match ((k + turn) % 3, next) {
            (0, Some(p)) => {
                let along = (p.x - here.at.x).abs() > (p.z - here.at.z).abs();
                let half = if along {
                    [60_000, 2 * M]
                } else {
                    [2 * M, 60_000]
                };
                (p, half, [0, 2 * M])
            }
            (1, _) => (here.at, [M, M], [0, 3 * M]),
            _ => (here.at, [300_000, 200_000], [0, 400_000]),
        };
        ops.push(w.boxed(k as u64 + 1, at, half, tall));
        boxes.push([
            at.x - half[0],
            at.z - half[1],
            at.x + half[0],
            at.z + half[1],
        ]);
    }
    (ops, boxes)
}

/// How far `p` is inside `b`, µm; zero or less outside.
fn inside(p: Vec3, b: &[i64; 4]) -> i64 {
    [p.x - b[0], p.z - b[1], b[2] - p.x, b[3] - p.z]
        .into_iter()
        .min()
        .expect("four sides")
}

/// Walls, houses and loads put in every thing's way, and taken away after three minutes, three times over; with `starts`, the
/// world starts again on the ground they changed. No thing goes into any: one that was under it gets out by its first step,
/// or stays where it is until it is taken away.
fn ground_changes(starts: bool) {
    let mut w = W::new(12, 3);
    w.settle();
    let ids: Vec<Id> = w.things.keys().copied().collect();
    let mut soon = Vec::new();
    for turn in 0..3 {
        for _ in 0..7 * M / TICK {
            w.tick(&[]);
        }
        let (ops, boxes) = put_in_the_way(&w, turn);
        let (put, effects) = w.build(ops);
        if starts {
            w.roaming = Roaming::default();
        }
        let mut last: BTreeMap<Id, Vec3> = ids.iter().map(|id| (*id, w.at(*id))).collect();
        // The boxes each is under, and how far it went under them.
        let mut under: BTreeMap<Id, i64> = BTreeMap::new();
        let begun = w.now;
        let mut stands: BTreeMap<Id, i64> = BTreeMap::new();
        for k in 0..180 * M / TICK {
            w.tick(if k == 0 && !starts { &effects } else { &[] });
            for id in &ids {
                let (was, at) = (last[id], w.at(*id));
                let gone = dist(flat(was), flat(at));
                assert!(gone <= 2 * TICK + 10, "{id:?} jumped {gone} um");
                for b in &boxes {
                    let (i, o) = (inside(at, b), inside(was, b));
                    assert!(
                        i <= 0 || o > 0,
                        "{id:?} went into {b:?} at {at:?}, {} ms after it was put there",
                        (w.now - begun) / 1_000
                    );
                }
                if boxes.iter().any(|b| inside(at, b) > 0) {
                    *under.entry(*id).or_default() += gone;
                }
                let goes = |m: Moved| m.roam.walk().places.len() > 1;
                if w.walk(*id).is_some_and(goes) {
                    let off = stands.remove(id);
                    soon.extend(off.map(|t| w.now - t));
                } else {
                    stands.entry(*id).or_insert(w.now);
                }
                last.insert(*id, at);
            }
        }
        for (id, far) in &under {
            assert!(
                *far <= 900_000,
                "{id:?} went {far} um under what was put on it"
            );
        }
        println!(
            "starts {starts}, round {turn}: {} boxes, {} things under one at first, {} have somewhere to go",
            boxes.len(),
            under.len(),
            w.moves()
        );
        // What it does then it does on the ground as it now is.
        for id in &ids {
            let m = w.walk(*id).filter(|m| m.roam.walk().places.len() > 1);
            if let Some(m) = m {
                walks_well(&w, *id, &m, w.now, 900);
            }
        }
        assert!(w.moves() >= 8, "{} have somewhere to go", w.moves());
        let away = |id: &Id| Op::Remove {
            node: Ref::Node(*id),
        };
        let (_, effects) = w.build(put.values().map(away).collect());
        w.tick(&effects);
        // This world has ground only in the squares that hold things: one whose square went with the boxes stands there. One
        // that finds no second place at once looks again a minute later.
        let begun = w.now;
        let stay = |w: &W| {
            let goes = |id: &Id| w.walk(*id).is_some_and(|m| m.roam.walk().places.len() > 1);
            let on = |id: &&Id| w.stands(flat(w.at(**id))).is_some();
            ids.iter().filter(on).filter(|id| !goes(id)).count()
        };
        while stay(&w) > 0 {
            w.tick(&[]);
            let gone = (w.now - begun) / M;
            assert!(gone < 200, "{} stay {gone} s after", stay(&w));
        }
        assert!(w.moves() >= 13, "{} go on", w.moves());
    }
    soon.sort_unstable();
    println!(
        "a new walk after {:?} ms",
        soon.iter().map(|t| t / 1_000).collect::<Vec<_>>()
    );
    let written: usize = (0..600 * M / TICK).map(|_| w.tick(&[]).0).sum();
    assert_eq!(written, 0, "and nothing more is written");
}

#[test]
fn what_is_put_in_its_way_stops_it_until_it_has_another() {
    ground_changes(false);
}

#[test]
fn a_start_checks_each_walk_on_the_ground_as_it_is() {
    ground_changes(true);
}

/// A hundred and twenty people walk among sixty of them, and what each walks toward is walled up: each has another walk soon,
/// however many there are to look at.
#[test]
fn in_a_dense_crowd_those_that_were_stopped_have_another_walk_soon() {
    const SOON: i64 = 4 * M;
    let text = testworld::generate(1, 0).expect("the test world").text;
    let mut w = W::of(&text, [[-22, 22], [-22, 22]], 60, 0);
    let people: Vec<Id> = (0..120).map(|n| w.person(n)).collect();
    w.settle();
    stroll(&mut w, &people, 1);
    let mut stopped = Vec::new();
    let mut ops = Vec::new();
    for id in w.things.keys().copied().collect::<Vec<_>>() {
        let Some(m) = w.walk(id) else { continue };
        // The first place on its way, a little off, where nobody is.
        let on = (1..=60).map(|s| m.at(w.now + s * M).at).find(|on| {
            let far = |p: Vec3| dist(flat(p), flat(*on)) >= 700_000;
            let of = |p: &Id| w.bodies.runner.controller.body(*p).expect("a body");
            far(w.at(id)) && people.iter().all(|p| far(of(p).pose.position))
        });
        if let Some(on) = on {
            ops.push(w.boxed(ops.len() as u64 + 1, on, [200_000; 2], [0, 2 * M]));
            stopped.push((id, w.field(id, F_ROAM), None));
        }
    }
    assert!(stopped.len() >= 30, "{} on their way", stopped.len());
    let (_, effects) = w.build(ops);
    let begun = w.now;
    for k in 0..60 * M / TICK {
        w.tick(if k == 0 { &effects } else { &[] });
        for (id, was, soon) in &mut stopped {
            // One closed in among them may have a walk of one place, where it stands.
            let another = w.field(*id, F_ROAM) != *was && w.walk(*id).is_some();
            if soon.is_none() && another {
                *soon = Some(w.now - begun);
            }
        }
    }
    let soon: Vec<Option<i64>> = stopped.iter().map(|s| s.2.map(|t| t / 1_000)).collect();
    println!("a new walk after {soon:?} ms");
    assert!(
        soon.iter().all(|t| t.is_some_and(|t| t * 1_000 <= SOON)),
        "{soon:?} ms"
    );
}

/// One thing, and a wall put in its way: the run that goes on and a start right then write the same, as what it chooses
/// follows from its id and the world's time.
#[test]
fn a_start_with_nobody_near_chooses_as_the_run_before_it_would_have() {
    let run = |starts: bool| {
        let mut w = W::new(1, 0);
        w.settle();
        let id = *w.things.keys().next().expect("one");
        let mut walks = Vec::new();
        for turn in [0, 2, 0] {
            let (ops, _) = put_in_the_way(&w, turn);
            let (_, effects) = w.build(ops);
            if starts {
                w.roaming = Roaming::default();
            }
            w.tick(&effects);
            for _ in 0..90 * M / TICK {
                w.tick(&[]);
            }
            walks.push((w.field(id, F_ROAM), w.field(id, F_ROAM_NOW)));
        }
        assert!(walks[0] != walks[1] && walks[1] != walks[2]);
        walks
    };
    assert_eq!(run(false), run(true));
}

/// The limit "Replay" of `docs/architecture/engine-contract.md` names: since when somebody has stood is in no checkpoint, so
/// starts among people, here one every ten seconds, go on otherwise than the run without them. Both are walks on open
/// ground, and both make way ([`stroll`] looks at every tick).
#[test]
fn i10179_known_limit_starts_among_people_choose_otherwise_than_a_run_without_them() {
    let run = |starts: bool| {
        let mut w = W::new(10, 2);
        let people: Vec<Id> = (0..8).map(|n| w.person(n)).collect();
        w.settle();
        w.starts = starts.then_some(10 * M);
        stroll(&mut w, &people, 20);
        let ids = w.things.keys();
        let said = ids.map(|id| (w.field(*id, F_ROAM), w.field(*id, F_ROAM_NOW)));
        (w.cost.records, said.collect::<Vec<_>>())
    };
    let on = run(false);
    assert_eq!(on, run(false), "the same run twice");
    assert!(on != run(true), "starts chose the same after all");
}

/// One record refused: the others of its tick are written all the same, and what the refused one said is not so: the thing
/// is taken up again as its node has it, and goes on.
#[test]
fn a_refused_record_loses_nobody_elses() {
    let mut w = W::new(6, 0);
    w.settle();
    let ids: Vec<Id> = w.things.keys().copied().collect();
    let was: Vec<_> = ids.iter().map(|id| w.field(*id, F_ROAM)).collect();
    // Every one of them stops in one tick, and one's record is refused.
    let mut ops = Vec::new();
    for (k, id) in ids.iter().enumerate() {
        ops.push(w.boxed(k as u64 + 1, w.at(*id), [250_000, 250_000], [0, M]));
    }
    let (_, effects) = w.build(ops);
    w.refuses = BTreeSet::from([ids[0]]);
    let mut effects = &effects[..];
    for _ in 0..20 {
        w.tick(effects);
        effects = &[];
    }
    let is: Vec<_> = ids.iter().map(|id| w.field(*id, F_ROAM)).collect();
    assert_eq!(is[0], was[0], "refused");
    let others = (1..6).filter(|k| is[*k] != was[*k]).count();
    assert!(others >= 4, "{others} of 5 others are written");
    // Asked with the others' and by itself, then left alone for a while: neither the log nor the clock has it every tick.
    assert_eq!(w.refused, 2);
    for _ in 0..60 * M / TICK {
        w.tick(&[]);
    }
    assert!((3..=8).contains(&w.refused), "{} times", w.refused);
    w.refuses.clear();
    for _ in 0..60 * M / TICK {
        w.tick(&[]);
    }
    assert_ne!(w.field(ids[0], F_ROAM), was[0], "it goes on");
    // What its node says now is on the ground as it is.
    let m = w.walk(ids[0]).expect("a walk");
    walks_well(&w, ids[0], &m, w.now, 900);
}

fn bench() -> Vec<u8> {
    let text = r#"{"format":"souls-entry/1","kind":"yard:bench","owner":"thing",
        "geometry":{"bounds_mm":[1200,500,450]},"motion":{"how":"fixed"},"loose":{"ever":true},
        "points":{"front":{"role":"stand","at_mm":[0,0,600]}},
        "slots":{"rest":{"admits":"body","posture":"sit","at_mm":[0,450,0],"stand":"front"}}}"#;
    defined::read(text.as_bytes(), &|_| false)
        .expect("a creator's record")
        .bytes
}

fn to_place(node: Id, position: Vec3) -> Op {
    Op::Move {
        node: Ref::Node(node),
        at: Spot {
            slot: None,
            position,
            orientation: Quat::IDENTITY,
            support: Support::None,
        },
    }
}

/// Benches put where they walk: they keep a metre from where somebody stands to use one, also after it was moved.
#[test]
fn they_keep_off_where_somebody_stands_to_use_a_thing() {
    let mut w = W::new(8, 2);
    let (op, kind) = w.define(1, &bench());
    let (_, effects) = w.build(vec![op]);
    w.tick(&effects);
    w.settle();
    let ids: Vec<Id> = w.things.keys().copied().collect();
    // Before each, 1.4 m from where it is, on ground somebody may stand on.
    let before = |w: &W, id: Id, k: i64| {
        let here = w.at(id);
        (0..64)
            .map(|j| {
                [
                    some(j, 40 + k, -2 * M, 2 * M),
                    some(j, 41 + k, -2 * M, 2 * M),
                ]
            })
            .filter(|d| dist([0, 0], *d) >= 1_400_000)
            .map(|d| [here.x + d[0], here.z + d[1]])
            .find_map(|p| w.stands(p).map(|y| Vec3::new(p[0], y, p[1] - 600_000)))
    };
    let places: Vec<Vec3> = ids.iter().filter_map(|id| before(&w, *id, 0)).collect();
    let ops: Vec<Op> = (1..)
        .zip(&places)
        .map(|(k, p)| w.place(k, &kind, *p))
        .collect();
    let (names, effects) = w.build(ops);
    let benches: Vec<Id> = names.values().copied().collect();
    assert!(benches.len() >= 8, "{} benches", benches.len());
    let keeps_off = |w: &mut W, effects: &[Effect]| {
        w.tick(effects);
        for _ in 0..90 * M / TICK {
            w.tick(&[]);
        }
        let mut nearest = i64::MAX;
        for id in &ids {
            let Some(m) = w.walk(*id) else { continue };
            for r in m.window(w.now, 200_000, 9_000) {
                for b in &benches {
                    let front = w.home(*b).z + 600_000;
                    let far = dist([w.home(*b).x, front], flat(r.at));
                    assert!(
                        far >= 960_000,
                        "{id:?} is {far} um from where somebody stands"
                    );
                    nearest = nearest.min(far);
                }
            }
        }
        println!(
            "{nearest} um from a standing place at the nearest, {} walk",
            w.moves()
        );
        assert!(w.moves() >= 7);
    };
    keeps_off(&mut w, &effects);
    let ops: Vec<Op> = (benches.iter().zip(&ids))
        .filter_map(|(b, id)| Some(to_place(*b, before(&w, *id, 7)?)))
        .collect();
    let (_, effects) = w.build(ops);
    keeps_off(&mut w, &effects);
}

/// Somebody lies down in a place on the open ground near each, a place nothing solid is under: from then on they go round
/// the head, the middle and the feet, and still walk.
#[test]
fn i10179_they_go_round_who_lies_in_a_place() {
    const ENDS: i64 = 570_000;
    let mut w = W::new(8, 2);
    w.settle();
    let ids: Vec<Id> = w.things.keys().copied().collect();
    let mut beds: Vec<(Id, [[i64; 2]; 3])> = Vec::new();
    for id in &ids {
        let home = w.home(*id);
        let clear = (0..64).find_map(|j| {
            let d = [some(j, 60, -2 * M, 2 * M), some(j, 61, -2 * M, 2 * M)];
            let [x, z] = [home.x + d[0], home.z + d[1]];
            let along = [[0, 1], [1, 0]][usize::from(j % 2 == 1)];
            let points = [0, ENDS, -ENDS].map(|s| [x + s * along[0], z + s * along[1]]);
            let free = points.iter().all(|p| w.stands(*p).is_some());
            (dist([0, 0], d) >= 1_400_000 && free).then_some((points, j % 2))
        });
        let Some((points, quarter)) = clear else {
            continue;
        };
        let body = w.lies_down(beds.len() as u64, points[0], quarter);
        beds.push((body, points));
    }
    assert!(beds.len() >= 8, "{} lie", beds.len());
    let down = w.until_they_lie();
    assert_eq!(down, beds.len(), "they lie");
    let (mut least, mut ways) = (i64::MAX, BTreeSet::new());
    let (mut near, begun) = (Vec::new(), w.now);
    for _ in 0..240 * M / TICK {
        w.tick(&[]);
        for (id, half) in &w.things {
            let at = flat(w.at(*id));
            if w.walk(*id).is_some_and(|m| m.at(w.now).speed > 0) {
                ways.insert(*id);
            }
            for (body, points) in &beds {
                let gap = points.iter().map(|p| dist(*p, at)).min().expect("three");
                if gap < half + ROOM - 60_000 {
                    let speed = w.walk(*id).map(|m| m.at(w.now).speed);
                    near.push(format!(
                        "{} s: {id:?} at {speed:?} is {gap} um from {body:?}, half {half}",
                        (w.now - begun) / 100_000
                    ));
                }
                least = least.min(gap - half);
            }
        }
    }
    println!(
        "{least} um from who lies at the nearest, {} walk",
        ways.len()
    );
    assert!(
        near.is_empty(),
        "{} times: {:#?} ... {:#?}",
        near.len(),
        &near[..near.len().min(12)],
        near.last()
    );
    assert!(ways.len() >= 7);
}

/// Placed on a roof, or right where somebody stands to use a thing, it has no walk: from that tick on everybody reads it where
/// it was put, and its node says why. Put on open ground again it walks.
#[test]
fn one_put_where_it_cannot_walk_is_there_and_says_why() {
    let mut w = W::new(4, 0);
    let (op, kind) = w.define(1, &bench());
    let (_, effects) = w.build(vec![op]);
    w.tick(&effects);
    w.settle();
    let ids: Vec<Id> = w.things.keys().copied().collect();
    let (first, second) = (w.home(ids[0]), w.home(ids[1]));
    // A bench whose standing place is the third's home.
    let home = w.home(ids[2]);
    let ops = vec![w.place(1, &kind, Vec3::new(home.x, home.y, home.z - 600_000))];
    let (_, effects) = w.build(ops);
    w.tick(&effects);
    let roof = Vec3::new(first.x, first.y + 3 * M, first.z);
    for (id, to) in [(ids[0], roof), (ids[1], home)] {
        let done = w.commits(vec![to_place(id, to)]).expect("moved");
        assert!(w.walk(id).is_some());
        w.tick(&done.part.effects);
        assert!(!has_walk(&BTreeMap::from([(
            F_ROAM,
            w.field(id, F_ROAM).expect("said")
        )])));
        assert_eq!((w.walk(id), w.at(id)), (None, to), "from that tick on");
        let mut written = 0;
        for _ in 0..300 * M / TICK {
            written += w.tick(&[]).0;
            assert_eq!(w.at(id), to);
        }
        let said = Value::Map(BTreeMap::from([(
            WHY,
            Value::Text(Name::new(NO_GROUND).expect("a name")),
        )]));
        assert_eq!(w.field(id, F_ROAM_NOW), Some(said));
        assert!(written <= 2, "{written} records in five minutes");
    }
    // A start leaves them as they are.
    w.roaming = Roaming::default();
    let written: usize = (0..150 * M / TICK).map(|_| w.tick(&[]).0).sum();
    assert_eq!(written, 0);
    let done = w.commits(vec![to_place(ids[0], second)]).expect("moved");
    w.tick(&done.part.effects);
    for _ in 0..60 * M / TICK {
        w.tick(&[]);
    }
    let m = w.walk(ids[0]).expect("it walks again");
    assert!(m.roam.walk().places.len() > 1);
}

/// A load carried straight over where each of them would be then: it makes way for it as for somebody who walks.
#[test]
fn they_make_way_for_a_load_that_is_carried() {
    let mut w = W::new(12, 0);
    w.settle();
    let ids: Vec<Id> = w.things.keys().copied().collect();
    let (mut saw, mut met, mut deepest) = (0, 0, 0);
    for (n, id) in ids.iter().enumerate() {
        let there = w.walk(*id).map_or(w.at(*id), |m| m.at(w.now + 10 * M).at);
        let (from, speed) = ([there.x - 9 * M, there.z], 900_000);
        let changes = w.field(*id, F_ROAM_NOW);
        let mut deep = i64::MIN;
        for k in 0..20 * M / TICK {
            let x = from[0] + speed * k * TICK / M;
            let load = Carried::new(
                Id::new(Scope([0x10; 16]), n as u64 + 1).expect("an id"),
                w.ground,
                ([x + M, from[1]], [x - M, from[1]]),
                300_000,
                there.y,
                Vec3::new(speed, 0, 0),
                Vec::new(),
            );
            let at = w.at(*id);
            let gap = |p: &Vec3| dist(flat(*p), flat(at)) - ROOM - SMALL;
            deep = deep.max(-load.points.iter().map(gap).min().expect("points"));
            w.loads = vec![load];
            w.tick(&[]);
        }
        w.loads.clear();
        saw += usize::from(w.field(*id, F_ROAM_NOW) != changes);
        met += usize::from(deep > 0);
        deepest = deepest.max(deep);
    }
    println!(
        "12 loads carried to where a thing would be: {saw} made way, {met} came too near, by {deepest} um at most"
    );
    assert!(saw >= 10 && met <= 2, "{saw}, {met} of 12");
}

#[test]
fn a_kind_of_the_worlds_own_entries_roams_by_its_entry() {
    let mut w = W::new(0, 0);
    let tree = w.live.tree();
    let ground = tree.handle(w.ground).expect("the ground");
    let fits = |n: &replica::tree::NodeRef<'_>| {
        n.slot().is_none()
            && !n.fields().contains_key(&F_SOLIDS)
            && n.place()
                .is_some_and(|p| w.stands(flat(p.position)).is_some())
    };
    let of = |h: &replica::tree::Handle| tree.node(*h).filter(&fits);
    let (id, kind) = (tree.children(ground).expect("things").iter())
        .find_map(of)
        .map(|n| (n.id(), plain(n.kind().as_str()).to_owned()))
        .expect("a thing on the open ground that is in nobody's way");
    let entry = defined::read(&small(), &|_| false).expect("a record").entry;
    println!("the world's own {kind} is given a walk");
    w.entries = Arc::new(Json::Obj(vec![(kind, entry)]));
    assert_eq!(w.walk(id), None);
    w.settle();
    assert!(w.walk(id).is_some_and(|m| m.roam.walk().places.len() > 1));
    // Its entry says so no more: it is where it was placed.
    w.entries = Arc::new(Json::Obj(Vec::new()));
    w.tick(&[]);
    assert_eq!((w.walk(id), w.roaming.len()), (None, 0));
}

#[test]
fn one_put_elsewhere_begins_there_and_one_taken_away_is_let_go() {
    let mut w = W::new(3, 0);
    w.settle();
    let ids: Vec<Id> = w.things.keys().copied().collect();
    // A creator moves the first, and takes the second away.
    let to = (0..).find_map(|k| {
        let p = [some(k, 9, -25 * M, 25 * M), some(k, 10, -25 * M, 25 * M)];
        w.stands(p).map(|y| Vec3::new(p[0], y, p[1]))
    });
    let to = to.expect("a place on the square");
    let ops = vec![
        Op::Move {
            node: Ref::Node(ids[0]),
            at: Spot {
                slot: None,
                position: to,
                orientation: Quat::IDENTITY,
                support: Support::None,
            },
        },
        Op::Remove {
            node: Ref::Node(ids[1]),
        },
    ];
    let before = w.live.version();
    w.edit(ops).expect("edited");
    assert!(w.live.version() > before);
    // What the tick's own effects say of it, as the clock hands them over.
    let effects = [touching(&w, ids[0]), removing(&w, ids[1])];
    w.tick(&effects);
    assert_eq!(w.roaming.len(), 2);
    for _ in 0..60 * M / TICK {
        w.tick(&[]);
    }
    let m = w.walk(ids[0]).expect("it walks again");
    for p in &m.roam.walk().places {
        assert!(
            dist(flat(*p), flat(to)) <= 4 * M + 700_000,
            "{p:?} round {to:?}"
        );
    }
    walks_well(&w, ids[0], &m, w.now, 600);
}

fn effect(w: &W, node: Id, change: Change) -> Effect {
    use replica::effects::{Cause, ChangeRec, Envelope, Rest};
    Effect {
        envelope: Envelope {
            sequence: 0,
            at: w.now,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node,
        },
        events: None,
        body: Rec::Changes(vec![ChangeRec {
            change,
            rest: Rest::new(),
        }]),
        rest: Rest::new(),
    }
}

fn touching(w: &W, node: Id) -> Effect {
    let tree = w.live.tree();
    let place = tree
        .node(tree.handle(node).unwrap())
        .unwrap()
        .place()
        .unwrap();
    let from = Frame {
        node: w.ground,
        slot: None,
    };
    let pose = Pose {
        frame: from,
        position: place.position,
        orientation: place.orientation,
        support: Support::None,
    };
    effect(w, node, Change::Reparent { node, from, pose })
}

fn removing(w: &W, node: Id) -> Effect {
    effect(w, node, Change::Remove { node })
}

#[test]
fn nobody_else_writes_a_walk() {
    let mut w = W::new(1, 0);
    w.settle();
    let id = *w.things.keys().next().expect("one");
    for field in [F_ROAM, F_ROAM_NOW] {
        let op = Op::Set {
            node: Ref::Node(id),
            field,
            to: Value::Map(BTreeMap::new()),
        };
        assert_eq!(w.edit(vec![op]), Err(WORLD_ONLY));
    }
}

fn humanoid() -> Family {
    let leg = |n: &str| Resource {
        name: Name::new(n).expect("a name"),
        class: Class::Locomotion,
        slot: None,
    };
    Family {
        name: Name::new("souls:humanoid").expect("a name"),
        resources: vec![leg("souls:leg-left"), leg("souls:leg-right")],
    }
}

/// A Soul whose agent is silent winds down among them as it does with none there, to the tick: they are nobody, so nobody is
/// near. Then the world is as still as without them: nothing is due, and nothing more is written, so it falls asleep.
#[test]
fn a_silent_soul_winds_down_among_them_as_if_alone_and_the_world_may_sleep() {
    let knobs = wind_down::Knobs {
        wander: 10 * M,
        zombie: 20 * M,
        leg_min: 4 * M,
        leg_max: 6 * M,
        bound: 90 * M,
        ..wind_down::KNOBS
    };
    let run = |n: i64, m: i64| {
        let mut w = W::new(n, m);
        let soul = w.person(0);
        w.settle();
        w.bodies.wind.set_knobs(knobs, w.now);
        let mut log = Vec::new();
        for _ in 0..400 * M / TICK {
            w.tick(&[]);
            for e in std::mem::take(&mut w.bodies.wind_log) {
                log.push((e.envelope.at, wind_down::read(&e).expect("a record")));
            }
        }
        assert_eq!(w.bodies.wind.word(soul), Some(wind_down::Word::Asleep));
        let quiet = (0..1_200 * M / TICK).map(|_| w.tick(&[]).0).sum::<usize>();
        (log, quiet, w.bodies.still(), w.bodies.next_due(), w.moves())
    };
    let alone = run(0, 0);
    let among = run(10, 2);
    assert!(alone.0.len() > 3, "{:?}", alone.0);
    assert_eq!(among.0, alone.0, "the same words at the same moments");
    assert_eq!((among.1, among.2, among.3), (0, true, None));
    assert_eq!((alone.2, alone.3), (true, None));
    assert!(among.4 >= 10 && alone.4 == 0, "{} walk", among.4);
}

/// What came of a while among walkers.
#[derive(Default)]
struct Tally {
    trips: i64,
    refused: usize,
    /// The refusals by name, and when the last walk was taken.
    why: BTreeMap<String, usize>,
    taken: i64,
    failed: usize,
    written: usize,
    /// Samples (a tick, a pair) nearer than two metres, and with their rooms overlapping; and the deepest overlap, µm.
    near: i64,
    touching: i64,
    deepest: i64,
    /// Meetings with one who had set out less than 4 s before, who walked, and who stood.
    started: usize,
    others: usize,
    standing: usize,
    met: Vec<Met>,
    /// Two people nearer than two bodies are: samples, and the deepest, µm.
    pairs: i64,
    pair_deepest: i64,
}

/// One meeting: how long the one who met it had walked, µs (or stood: `None`), what the thing was doing as they met, for
/// how long their rooms overlapped, µs, and how deep their bodies did, µm (below zero: they did not).
struct Met {
    set_out: Option<i64>,
    doing: Doing,
    lasted: i64,
    deep: i64,
}

/// `people` walk for `minutes`, from one thing's home to another's, stand there a while and go on.
fn stroll(w: &mut W, people: &[Id], minutes: i64) -> Tally {
    let homes: Vec<Vec3> = w.things.keys().map(|id| w.home(*id)).collect();
    let mut acts = Minter::new(Scope([0x33; 16]));
    // When each person sets out next, and since when they walk or stand.
    let mut plans: Vec<(i64, Option<Id>, i64)> =
        people.iter().map(|_| (w.now, None, w.now)).collect();
    let mut sum = Tally::default();
    let mut meets: BTreeMap<(usize, Id), usize> = BTreeMap::new();
    let mut last: BTreeMap<Id, Vec3> = BTreeMap::new();
    for _ in 0..minutes * 60 * M / TICK {
        for (k, body) in people.iter().enumerate() {
            let (next, walk, _) = plans[k];
            if walk.is_some() || w.now < next {
                continue;
            }
            sum.trips += 1;
            let trips = sum.trips;
            let home = match homes.len() as i64 {
                0 => Vec3::new(
                    some(trips, 5, -40 * M, 40 * M),
                    0,
                    some(trips, 9, -30 * M, 40 * M),
                ),
                n => homes[usize::try_from(some(trips, 5, 0, n - 1)).unwrap()],
            };
            let to = Vec3::new(
                home.x + some(trips, 6, -3 * M, 3 * M),
                home.y,
                home.z + some(trips, 7, -3 * M, 3 * M),
            );
            let id = acts.mint().expect("an id");
            let asked = Asked {
                body: *body,
                actor: Actor::Soul(*body),
                ask: Ask::Walk {
                    node: w.ground,
                    point: Some(to),
                    gait: None,
                },
                fallbacks: Vec::new(),
            };
            // Its controller spoke: it does not wind down.
            w.bodies.agent_acted(*body, w.now);
            let answers = w.bodies.start(vec![(id, asked)]);
            let taken = answers.iter().all(|(_, r)| r.is_ok());
            sum.refused += usize::from(!taken);
            if taken {
                sum.taken = w.now;
            }
            for e in answers.iter().filter_map(|(_, r)| r.as_ref().err()) {
                *sum.why.entry(e.name.to_string()).or_default() += 1;
            }
            plans[k] = match taken {
                true => (w.now, Some(id), w.now),
                false => (w.now + M, None, plans[k].2),
            };
        }
        let (n, ended) = w.tick(&[]);
        sum.written += n;
        for (id, how) in ended {
            if let Some(p) = plans.iter_mut().find(|p| p.1 == Some(id)) {
                sum.failed += usize::from(how.is_err());
                *p = (w.now + some(sum.trips, 8, 0, 40) * M, None, w.now);
            }
        }
        let bodies: BTreeMap<Id, [i64; 2]> = (w.bodies.runner.controller.bodies())
            .filter(|m| m.pose.frame.node == w.ground)
            .map(|m| (m.id, flat(m.pose.position)))
            .collect();
        for (id, half) in &w.things {
            let Some(m) = w.walk(*id) else { continue };
            let reads = m.at(w.now);
            let at = reads.at;
            assert!(w.stands(flat(at)).is_some(), "{id:?} at {at:?}");
            if let Some(was) = last.insert(*id, at) {
                let gone = dist(flat(was), flat(at));
                assert!(gone <= 2 * M * TICK / M + 10, "{id:?} jumped {gone} um");
            }
            for (k, body) in people.iter().enumerate() {
                let Some(p) = bodies.get(body) else { continue };
                let gap = dist(*p, flat(at)) - ROOM - half;
                sum.near += i64::from(gap < 2 * M);
                if gap >= 0 {
                    meets.remove(&(k, *id));
                    continue;
                }
                sum.touching += 1;
                sum.deepest = sum.deepest.min(gap);
                let met = *meets.entry((k, *id)).or_insert_with(|| {
                    let set_out = plans[k].1.map(|_| w.now - plans[k].2);
                    match set_out {
                        None => sum.standing += 1,
                        Some(t) if t < 4 * M => sum.started += 1,
                        Some(_) => sum.others += 1,
                    }
                    sum.met.push(Met {
                        set_out,
                        doing: reads.doing,
                        lasted: 0,
                        deep: i64::MIN,
                    });
                    sum.met.len() - 1
                });
                let met = &mut sum.met[met];
                met.lasted += TICK;
                met.deep = met.deep.max(BODY - ROOM - gap);
            }
        }
        let all: Vec<[i64; 2]> = people
            .iter()
            .filter_map(|b| bodies.get(b))
            .copied()
            .collect();
        for (k, a) in all.iter().enumerate() {
            for b in &all[k + 1..] {
                let gap = dist(*a, *b) - 2 * BODY;
                sum.pairs += i64::from(gap < 0);
                sum.pair_deepest = sum.pair_deepest.min(gap);
            }
        }
    }
    sum
}

fn minutes(or: i64) -> i64 {
    let said = std::env::var("ROAM_MINUTES").ok();
    said.and_then(|v| v.parse().ok()).unwrap_or(or)
}

/// Where a walker will be four seconds on, by every corner left of its way: one who walks alone is there. By the next corner
/// and the end alone it is somewhere else as soon as there are more.
#[test]
fn a_walkers_whole_way_ahead_is_known() {
    const ON: i64 = 4 * M;
    let mut w = W::new(0, 0);
    let one = w.person(1);
    let mut acts = Minter::new(Scope([0x34; 16]));
    // What was said of the time to come: for when, by all corners, and by the next one and the end.
    let mut said: Vec<(i64, [i64; 2], [i64; 2])> = Vec::new();
    let (mut asked, mut off) = (0, [0; 2]);
    // How many ticks were walked with so many points left.
    let mut points: BTreeMap<usize, u32> = BTreeMap::new();
    // From one side of the houses to the other, so that the way has corners.
    for trip in 0..160 {
        let to = Vec3::new(
            some(trip, 15, -90 * M, 110 * M),
            0,
            some(trip, 19, -40 * M, 100 * M),
        );
        let id = acts.mint().expect("an id");
        let ask = Ask::Walk {
            node: w.ground,
            point: Some(to),
            gait: None,
        };
        let asks = Asked {
            body: one,
            actor: Actor::Soul(one),
            ask,
            fallbacks: Vec::new(),
        };
        w.bodies.agent_acted(one, w.now);
        if w.bodies
            .start(vec![(id, asks)])
            .iter()
            .any(|(_, r)| r.is_err())
        {
            continue;
        }
        said.clear();
        for _ in 0..180 * M / TICK {
            if !w.tick(&[]).1.is_empty() {
                break;
            }
            let body = w.bodies.runner.controller.body(one).expect("a body");
            let (at, speed) = (flat(body.pose.position), dist([0; 2], flat(body.linear)));
            if let Some((_, all, short)) = said.iter().find(|s| s.0 == w.now) {
                asked += 1;
                off[0] += i64::from(dist(at, *all) > 300_000);
                off[1] += i64::from(dist(at, *short) > 300_000);
            }
            let Some((node, corners)) = w.bodies.town.corners_left(one) else {
                continue;
            };
            *points.entry(corners.len()).or_default() += 1;
            // While it still speeds up it is not told apart from one who goes slowly.
            if node != w.ground || corners.len() < 3 || speed < 1_200_000 {
                continue;
            }
            let goes = |ahead: Vec<[i64; 2]>| {
                let m = Mover {
                    at,
                    ahead,
                    speed,
                    room: ROOM,
                };
                m.after(ON)
            };
            let short = vec![corners[0], corners[corners.len() - 1]];
            said.push((w.now + ON, goes(corners), goes(short)));
        }
    }
    println!(
        "{asked} times foreseen: {} more than 0.3 m off by all corners, {} by the next and the end; ticks with so many \
         points left: {points:?}",
        off[0], off[1]
    );
    assert!(asked > 500, "{asked}");
    // Measured: one in 18 by all corners (a walk rounds them), one in four by the next and the end.
    assert!(off[0] * 10 <= asked, "{} of {asked} off", off[0]);
    assert!(off[1] > 4 * off[0], "{} and {} off", off[1], off[0]);
}

/// Twelve of them and eight walkers who go from one's home to another's, stand there a while and go on.
#[test]
fn among_walkers_they_make_way() {
    let mut w = W::new(10, 2);
    let people: Vec<Id> = (0..8).map(|n| w.person(n)).collect();
    w.settle();
    let for_min = minutes(20);
    let begun = w.now;
    let s = stroll(&mut w, &people, for_min);
    // The same people on the same walks where the things stand still.
    let mut other = W::new(10, 2);
    other.still = true;
    let same: Vec<Id> = (0..8).map(|n| other.person(n)).collect();
    other.settle();
    let o = stroll(&mut other, &same, for_min);
    let taken = s.trips - i64::try_from(s.refused).unwrap();
    println!(
        "refused: {:?}, the last walk taken after {} s; where they stand still: {:?}, {} s",
        s.why,
        (s.taken - begun) / M,
        o.why,
        (o.taken - begun) / M
    );
    println!(
        "{for_min} min, 12 things, 8 people, {} walks taken ({} more refused, {} ended otherwise): within 2 m for {} s \
         in all; overlapped by {} who had set out less than 4 s before, {} others walking, {} standing, for {} ms in all, at \
         most {} mm deep; {} effects written",
        taken,
        s.refused,
        s.failed,
        s.near * 50 / 1_000,
        s.started,
        s.others,
        s.standing,
        s.touching * 50,
        -s.deepest / 1_000,
        s.written
    );
    for m in &s.met {
        println!(
            "  met by one who had walked {:?} ms, as it did this: {:?}; rooms overlapped {} ms, bodies {} mm at most",
            m.set_out.map(|t| t / 1_000),
            m.doing,
            m.lasted / 1_000,
            m.deep / 1_000
        );
    }
    println!(
        "two people nearer than two bodies are: {} ms, at most {} mm deep",
        s.pairs * 50,
        -s.pair_deepest / 1_000
    );
    // Nobody's way is another for them.
    let walks = |s: &Tally| {
        (
            s.trips,
            s.refused,
            s.failed,
            s.taken,
            s.pairs,
            s.pair_deepest,
        )
    };
    assert_eq!(walks(&s), walks(&o));
    for id in &people {
        let at = |w: &W| {
            w.bodies
                .runner
                .controller
                .body(*id)
                .map(|b| b.pose.position)
        };
        assert_eq!(at(&w), at(&other), "{id:?}");
    }
    let none: Vec<Id> = (w.things.keys().copied())
        .filter(|id| w.walk(*id).is_none_or(|m| m.roam.walk().places.len() < 2))
        .collect();
    println!(
        "at the end {} of {} have no walk with somewhere to go: {none:?}",
        none.len(),
        w.things.len()
    );
    println!(
        "their part of a tick: {:.1} us on average, {:.1} us at most, over {} ticks",
        w.cost.ns as f64 / 1_000.0 / f64::from(w.cost.ticks),
        w.cost.most as f64 / 1_000.0,
        w.cost.ticks
    );
    assert!(w.moves() >= 10);
    let last = (w.now - s.taken) / M;
    assert!(last < 120, "nobody walked for the last {last} s");
    assert!(s.trips > for_min, "{} walks", s.trips);
    // They overlap now and then, for a moment: measured over a day, 0.7 in 100 walks, the longest for 2.0 s (somebody
    // slowed by another behind it).
    let met = i64::try_from(s.met.len()).unwrap();
    assert!(
        met * 75 <= taken && s.standing == 0,
        "{met} overlaps in {taken} walks, {} of them standing",
        s.standing
    );
    let longest = s.met.iter().map(|m| m.lasted).max().unwrap_or(0);
    assert!(longest <= 2_250_000, "one overlap for {longest} us");
    let others = i64::try_from(s.others).unwrap();
    assert!(
        others * 200 <= taken.max(200),
        "{others} of {taken} walks met one"
    );
    // How many go somewhere in the ten minutes after it.
    let was: BTreeMap<Id, [i64; 2]> = (w.things.keys())
        .map(|id| (*id, flat(w.at(*id))))
        .collect();
    let mut went = BTreeSet::new();
    for _ in 0..600 * M / TICK {
        w.tick(&[]);
        let far = |(id, at): (&Id, &[i64; 2])| (dist(flat(w.at(*id)), *at) > 100_000).then_some(*id);
        went.extend(was.iter().filter_map(far));
    }
    println!(
        "in the ten minutes after it {} of {} go somewhere",
        went.len(),
        was.len()
    );
}

/// What they cost a tick and the log: none, 12, 100 and 200 of them, with nobody there, among eight who walk, and for five
/// minutes among 200 who go to and fro between them. Read it on a machine with nothing else to do, from
/// `cargo test --release -p worldd --test roam -- --ignored --nocapture what_they_cost`.
#[test]
#[ignore = "a measurement"]
fn what_they_cost() {
    println!("things people   mean us  most us a tick   records an hour  bytes an hour");
    for n in [0, 12, 100, 200, 1_000] {
        for (crowd, for_min) in [(0u64, minutes(60)), (8, minutes(60)), (200, 5)] {
            let mut w = W::new(n, 0);
            let people: Vec<Id> = (0..crowd).map(|k| w.person(k)).collect();
            w.settle();
            w.cost = Cost::default();
            stroll(&mut w, &people, for_min);
            let Cost {
                ticks,
                ns,
                most,
                records,
                bytes,
            } = w.cost;
            println!(
                "{n:6} {crowd:6} {:9.2} {:8.1} {:18} {:14}",
                ns as f64 / 1_000.0 / f64::from(ticks),
                most as f64 / 1_000.0,
                records * 60 / u64::try_from(for_min).unwrap(),
                bytes * 60 / u64::try_from(for_min).unwrap()
            );
        }
    }
}

/// The same for a crowd at rest: 200 people lie side by side, or stand there, and 200 of them live among the people, so
/// most find few places or none. Five minutes, after the two in which each finds what it can.
#[test]
#[ignore = "a measurement"]
fn what_they_cost_in_a_crowd_at_rest() {
    println!("things people      lie   have a walk    mean us  most us a tick   records an hour");
    for (n, crowd, lie) in [
        (200, 0, false),
        (200, 200, false),
        (12, 200, true),
        (200, 200, true),
    ] {
        let text = testworld::generate(1, 0).expect("the test world").text;
        let mut w = W::of(&text, [[-5, 5]; 2], n, 0);
        // Their mats 0.75 m by 1.9 m, in ten rows of twenty.
        let mats = (0..crowd).map(|k| {
            [
                (k % 20) * 750_000 - 7_125_000,
                (k / 20) * 1_900_000 - 8_550_000,
            ]
        });
        let mut down = 0;
        for (k, at) in (0..).zip(mats) {
            if lie {
                w.lies_down(k, at, 0);
            } else {
                let y = w.stands(at).expect("ground");
                w.person_at(k, Vec3::new(at[0], y, at[1]));
            }
        }
        if lie {
            down = w.until_they_lie();
        }
        for _ in 0..120 * M / TICK {
            w.tick(&[]);
        }
        w.cost = Cost::default();
        for _ in 0..300 * M / TICK {
            w.tick(&[]);
        }
        let c = w.cost;
        println!(
            "{n:6} {crowd:6} {down:8} {:13} {:10.2} {:15.1} {:17}",
            w.moves(),
            c.ns as f64 / 1_000.0 / f64::from(c.ticks),
            c.most as f64 / 1_000.0,
            c.records * 12
        );
    }
}

/// Every entry under `dir`, by its kind.
fn read_entries(dir: &std::path::Path, out: &mut Vec<(String, Json)>) {
    let files = std::fs::read_dir(dir).expect("the entries' folder");
    let mut paths: Vec<_> = files.map(|e| e.expect("a file").path()).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            read_entries(&p, out);
        } else if p.extension().is_some_and(|x| x == "json") {
            let text = std::fs::read_to_string(&p).expect("a file");
            let said = replica::rules::json::parse(&text).ok();
            let of = |v: Json| Some((v.get("kind").and_then(Json::str)?.to_owned(), v));
            out.extend(said.and_then(of));
        }
    }
}

/// The same in a world of a facts file, `ROAM_FACTS` (`v2/tools/import-eden/README.md`), with the library's entries:
/// placed within 110 m of its middle, and, with `ROAM_WIDE=<m>`, as far as that to each side with nobody there. What the
/// first tick takes, which reads the whole tree; what the two minutes do in which each finds its first walk; the walking
/// itself; and the second after a wall was put across one's way.
#[test]
#[ignore = "a measurement"]
fn what_they_cost_in_a_world_of_facts() {
    let text = std::env::var("ROAM_FACTS").expect("ROAM_FACTS: a facts file");
    let text = std::fs::read_to_string(text).expect("the facts");
    let mut library = Vec::new();
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds");
    read_entries(std::path::Path::new(dir), &mut library);
    let library = Arc::new(Json::Obj(library));
    let wide = std::env::var("ROAM_WIDE").ok().and_then(|v| v.parse().ok());
    let for_min = minutes(10);
    let us = |ns: u64| ns as f64 / 1_000.0;
    let mean = |c: &Cost| us(c.ns) / f64::from(c.ticks);
    let mut arms = Vec::new();
    for n in [0, 12, 100, 200] {
        arms.extend([(n, 0, 110), (n, 8, 110)]);
        arms.extend(wide.filter(|_| n > 0).map(|wide| (n, 0, wide)));
    }
    println!(
        "things people within m   have a walk   first tick us   choosing: mean most   walking: mean most   \
         a wall: most of the second after it   bytes an hour"
    );
    for (n, crowd, far) in arms {
        let mut w = W::of(&text, [[-far, far]; 2], n, 0);
        w.entries = Arc::clone(&library);
        let people: Vec<Id> = (0..crowd).map(|k| w.person(k)).collect();
        w.tick(&[]);
        let first = std::mem::take(&mut w.cost);
        let walking = w.settle();
        let choosing = std::mem::take(&mut w.cost);
        stroll(&mut w, &people, for_min);
        let goes = std::mem::take(&mut w.cost);
        let one = w.things.keys().next().map(|id| w.at(*id));
        let at = one.unwrap_or(Vec3::ZERO);
        let wall = w.boxed(
            1,
            Vec3::new(at.x + 2 * M, at.y, at.z),
            [60_000, M],
            [0, 2 * M],
        );
        let (_, effects) = w.build(vec![wall]);
        w.tick(&effects);
        for _ in 1..M / TICK {
            w.tick(&[]);
        }
        println!(
            "{n:6} {crowd:6} {far:8}   {walking:11}   {:13.0}   {:14.1} {:7.0}   {:13.1} {:7.0}   {:35.0}   {:13}",
            us(first.most),
            mean(&choosing),
            us(choosing.most),
            mean(&goes),
            us(goes.most),
            us(w.cost.most),
            goes.bytes * 60 / u64::try_from(for_min).unwrap()
        );
    }
}

/// How long after now each of `ids` has a walk with somewhere to go, and takes its first step, ms; `effects` are the first
/// tick's.
fn first_steps(w: &mut W, ids: &[Id], effects: &[Effect]) -> BTreeMap<Id, [i64; 2]> {
    let begun = w.now;
    let mut effects = effects;
    let mut was: BTreeMap<Id, [i64; 2]> = ids.iter().map(|id| (*id, flat(w.home(*id)))).collect();
    let (mut walks, mut out) = (BTreeMap::new(), BTreeMap::new());
    while out.len() < ids.len() && w.now - begun < 120 * M {
        w.tick(effects);
        effects = &[];
        let ms = (w.now - begun) / 1_000;
        for id in ids {
            if !walks.contains_key(id)
                && w.walk(*id).is_some_and(|m| m.roam.walk().places.len() > 1)
            {
                walks.insert(*id, ms);
            }
            let at = flat(w.at(*id));
            if was.insert(*id, at) != Some(at) && !out.contains_key(id) {
                out.insert(*id, [walks.get(id).copied().unwrap_or(-1), ms]);
            }
        }
    }
    out
}

/// Says and checks what [`first_steps`] gave for `of` things: each goes within 4.1 s of its walk, and few in one tick.
fn set_out(what: &str, of: usize, steps: &BTreeMap<Id, [i64; 2]>) {
    let mut ticks = BTreeMap::new();
    for [_, step] in steps.values() {
        *ticks.entry(*step).or_insert(0) += 1;
    }
    let most = |f: fn(&[i64; 2]) -> i64| steps.values().map(f).max().unwrap_or(0);
    let together: usize = ticks.values().copied().max().unwrap_or(0);
    let (written, first) = (most(|s| s[0]), most(|s| s[1]));
    let from = most(|s| s[1] - s[0]);
    println!(
        "{what}: {} of {of} set out; the last walk is written after {written} ms, the last first step taken after {first} ms, \
         {from} ms after its walk at most; {together} in one tick at most",
        steps.len()
    );
    assert!(
        steps.values().all(|s| s[0] >= 0),
        "{what}: one goes with no walk"
    );
    assert!(from <= 4_100, "{what}: one stood {from} ms on its walk");
    assert!(
        together * 8 <= of.max(8),
        "{what}: {together} of {of} in one tick"
    );
}

#[test]
fn what_is_placed_sets_out_within_seconds() {
    // There as the world begins, as a template's are.
    let mut w = W::new(80, 20);
    let ids: Vec<Id> = w.things.keys().copied().collect();
    let steps = first_steps(&mut w, &ids, &[]);
    set_out("a hundred as the world begins", 100, &steps);
    assert!(steps.len() >= 85, "{} set out", steps.len());

    // A hundred by one edit in a world that runs, where nothing roamed.
    let mut w = W::new(0, 0);
    w.tick(&[]);
    let kind = defined::read(&small(), &|_| false).expect("a record").full;
    let spots = (0..).filter_map(|k| {
        let p = [some(k, 1, -90 * M, 110 * M), some(k, 2, -40 * M, 100 * M)];
        w.stands(p).map(|y| Vec3::new(p[0], y, p[1]))
    });
    let ops = spots
        .take(100)
        .zip(1..)
        .map(|(at, name)| w.place(name, &kind, at))
        .collect();
    let done = w.commits(ops).expect("placed");
    let ids: Vec<Id> = done.names.values().copied().collect();
    let steps = first_steps(&mut w, &ids, &done.part.effects);
    set_out("a hundred placed at once", 100, &steps);
    assert!(steps.len() >= 85, "{} set out", steps.len());

    // One by itself, and then put elsewhere, twenty times over.
    let mut w = W::new(1, 0);
    let id = *w.things.keys().next().expect("one");
    let mut late = Vec::new();
    let mut k = 0;
    for turn in 0..20 {
        let steps = if turn == 0 {
            first_steps(&mut w, &[id], &[])
        } else {
            let to = loop {
                k += 1;
                let p = [some(k, 9, -25 * M, 25 * M), some(k, 10, -25 * M, 25 * M)];
                if let Some(y) = w.stands(p) {
                    break Vec3::new(p[0], y, p[1]);
                }
            };
            let done = w.commits(vec![to_place(id, to)]).expect("moved");
            first_steps(&mut w, &[id], &done.part.effects)
        };
        let Some([_, step]) = steps.get(&id) else {
            println!("round {turn}: it has nowhere to go there");
            continue;
        };
        late.push(*step);
        for _ in 0..some(turn, 11, 5, 60) * M / TICK {
            w.tick(&[]);
        }
    }
    late.sort_unstable();
    println!("one placed or moved: its first step after {late:?} ms");
    assert!(late.len() >= 17, "{} of 20", late.len());
    assert!(late.iter().all(|ms| *ms <= 5_000), "{late:?}");
}

/// A start between a thing's new walk and its first step changes nothing: it sets out when it would have.
#[test]
fn a_start_before_its_first_step_does_not_hold_it() {
    for n in 0..6 {
        let runs = [false, true].map(|starts| {
            let mut w = W::new(n + 1, 0);
            let id = *w.things.keys().last().expect("one");
            let goes = |m: Moved| m.roam.walk().places.len() > 1;
            for _ in 0..60 * M / TICK {
                w.tick(&[]);
                if w.walk(id).is_some_and(goes) {
                    break;
                }
            }
            assert_eq!(flat(w.at(id)), flat(w.home(id)), "case {n}: not yet");
            let says = [F_ROAM, F_ROAM_NOW].map(|f| w.field(id, f));
            if starts {
                w.roaming = Roaming::default();
            }
            let went: Vec<Vec3> = (0..10 * M / TICK)
                .map(|_| {
                    w.tick(&[]);
                    w.at(id)
                })
                .collect();
            let as_said = says == [F_ROAM, F_ROAM_NOW].map(|f| w.field(id, f));
            (went, as_said)
        });
        let [(alone, _), (started, as_said)] = runs;
        assert!(as_said, "case {n}: the start wrote another walk");
        assert_eq!(alone, started, "case {n}");
        assert!(
            started.iter().any(|p| p != &started[0]),
            "case {n}: it goes"
        );
    }
}

/// Placed in a pen too small to walk in it stands; the pen taken away, it goes.
#[test]
fn one_let_out_of_a_pen_sets_out_within_seconds() {
    let mut out = 0;
    for n in 0..6 {
        let mut w = W::new(n + 1, 0);
        let ids: Vec<Id> = w.things.keys().copied().collect();
        let id = ids[usize::try_from(n).unwrap()];
        let home = w.home(id);
        let wall = |name, x: i64, z: i64| {
            let half = if x == 0 {
                [900_000, 100_000]
            } else {
                [100_000, 900_000]
            };
            w.boxed(
                name,
                Vec3::new(home.x + x, home.y, home.z + z),
                half,
                [0, 2 * M],
            )
        };
        let side = 750_000;
        let ops = vec![
            wall(1, side, 0),
            wall(2, -side, 0),
            wall(3, 0, side),
            wall(4, 0, -side),
        ];
        let (put, effects) = w.build(ops);
        let mut effects = &effects[..];
        for _ in 0..30 * M / TICK {
            w.tick(effects);
            effects = &[];
            assert_eq!(flat(w.at(id)), flat(home), "case {n}: it stands in its pen");
        }
        let away = |id: &Id| Op::Remove {
            node: Ref::Node(*id),
        };
        let (_, effects) = w.build(put.values().map(away).collect());
        let steps = first_steps(&mut w, &[id], &effects);
        println!("case {n}, let out: {:?} ms", steps.get(&id));
        if let Some([_, step]) = steps.get(&id) {
            assert!(*step <= 5_000, "case {n}: {step} ms");
            out += 1;
        }
    }
    assert!(out >= 4, "{out} of 6 set out");
}
