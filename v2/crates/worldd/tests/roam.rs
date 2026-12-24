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
//! - **The world's own**: nobody else writes a walk; a thing taken away or put elsewhere is followed; nothing of it keeps a
//!   world awake.
//!
//! `ROAM_MINUTES` sets how long the walkers walk (default 20 minutes of world time).

use std::collections::BTreeMap;
use std::sync::Arc;

use replica::apply::Replica;
use replica::bodies::{Class, Family, Resource};
use replica::edit::{Edit, Op, Ref, Spot, World, check};
use replica::effects::{Actor, Body as Rec, Change, Effect, Part};
use replica::encode::{Name, Value, encode};
use replica::ids::{Id, Minter, Scope};
use replica::kinds::defined;
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::roam::{Doing, F_ROAM, F_ROAM_NOW, Moved, WORLD_ONLY, between, mix};
use replica::rules::json::Value as Json;
use replica::world_model::{Audience, plain};
use sim::edit::{commit, plan};
use sim::ground::scene::F_SOLIDS;
use sim::walk::town::Town;
use skills::wind_down;
use worldd::bodies::{Ask, Asked, Bodies};
use worldd::roam::Roaming;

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
        let doors = sim::links::Doors::new(h.clone(), im.rules.clone(), next);
        let town = Town::new(im.tree.frozen(), ground, doors).expect("the world's walking");
        let mut w = W {
            live: Replica::restored(h, im.tree, next),
            root,
            ground,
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
        let frame = Frame {
            node: self.ground,
            slot: None,
        };
        self.bodies.town.surfaces[&self.ground]
            .place(self.ground, frame, Vec3::new(p[0], 0, p[1]), Quat::IDENTITY)
            .ok()
            .map(|b| b.pose.position.y)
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
        let done = commit(&mut self.live, &mut self.minter, &planned, &[], self.now)
            .map_err(|r| r.name)?;
        Ok(done.names)
    }

    /// The `n`th person, somewhere on the open ground.
    fn person(&mut self, n: u64) -> Id {
        let id = Id::new(Scope([0x5e; 16]), n + 1).expect("an id");
        let at = (0..)
            .find_map(|k| {
                let k = 10_000 * (n as i64 + 1) + k;
                let p = [some(k, 1, -25 * M, 25 * M), some(k, 2, -25 * M, 25 * M)];
                self.stands(p).map(|_| Vec3::new(p[0], 0, p[1]))
            })
            .expect("a place");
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
        let entries = Arc::clone(&self.entries);
        let began = std::time::Instant::now();
        let out = self.roaming.tick(
            self.live.tree(),
            &mut self.bodies,
            &entries,
            |_| Vec::new(),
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
        self.write(out);
        (n, ended)
    }

    fn write(&mut self, effects: Vec<Effect>) {
        if effects.is_empty() {
            return;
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
    let within = if half == SMALL { 4 * M } else { 6 * M };
    let mut last: Option<Vec3> = None;
    for r in m.window(from, 200_000, usize::try_from(for_s * 5).unwrap()) {
        let y = w.stands(flat(r.at));
        assert!(
            y.is_some_and(|y| (y - r.at.y).abs() <= 260_000),
            "{id:?}: {r:?} on {y:?}"
        );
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

/// A kind of the world's own entries roams by its entry, as a creator's does by its definition.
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
    println!(
        "refused: {:?}, the last walk taken after {} s; where they stand still: {:?}, {} s",
        s.why,
        (s.taken - begun) / M,
        o.why,
        (o.taken - begun) / M
    );
    println!(
        "{for_min} min, 12 things, 8 people, {} walks ({} refused, {} ended otherwise): within 2 m for {} s in all; \
         overlapped by {} who had set out less than 4 s before, {} others walking, {} standing, for {} ms in all, at \
         most {} mm deep; {} effects written",
        s.trips,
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
    assert!(w.moves() >= 10);
    let last = (w.now - s.taken) / M;
    assert!(last < 120, "nobody walked for the last {last} s");
    assert!(s.trips > for_min, "{} walks", s.trips);
    let others = i64::try_from(s.others).unwrap();
    assert!(
        others * 50 <= s.trips,
        "{others} of {} walks met one",
        s.trips
    );
}

/// What they cost a tick and the log: none, 12, 100 and 200 of them, with nobody there and among eight who walk. Read
/// it on a machine with nothing else to do, from
/// `cargo test --release -p worldd --test roam -- --ignored --nocapture what_they_cost`.
#[test]
#[ignore = "a measurement"]
fn what_they_cost() {
    let for_min = minutes(60);
    println!("things people   mean us  most us a tick   records an hour  bytes an hour");
    for n in [0, 12, 100, 200] {
        for crowd in [0u64, 8] {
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
