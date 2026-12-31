//! A thing laid along a line that is walked (#11070): a creator's own kind says so with `geometry.deck`, on the test
//! world with flat tiles. Its floor comes with it in one edit, is walked over a water from bank to bank, follows every
//! edit of its line, its place, the ground and the water, and goes back with one undo.

use super::*;
use crate::buildsafe::{MapBasis, PreparedMaps};
use crate::undo::{Ask, Checked, aside, check};
use replica::bodies::{Class, Family, Resource};
use replica::effects::{Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, NodeState, Rest};
use replica::ids::Scope;
use replica::kinds::sizes::Build;
use replica::rules::json::parse;
use replica::tree::Rules;
use sim::controller::{BuildBasis, Controller};
use sim::edit::safety::Stood;
use sim::edit::undo::{Before, Held, History, When};
use sim::ground::scene::{F_LINE_WIDTH, F_OUTLINE, F_TILES, F_WATER_LEVEL};
use sim::links::Doors;
use sim::walk::World as _;
use sim::walk::town::Town;
use std::sync::Arc;

mod borders;
mod first;
mod gateways;
mod locks;
mod on_decks;
mod passing;

const N: i64 = 16;

fn int(v: i64) -> Value {
    match u64::try_from(v) {
        Ok(v) => Value::Uint(v),
        Err(_) => Value::Nint(v.unsigned_abs() - 1),
    }
}

fn whole(v: &Value) -> i64 {
    match v {
        Value::Uint(u) => *u as i64,
        Value::Nint(n) => -1 - *n as i64,
        _ => panic!("a whole number: {v:?}"),
    }
}

fn row(v: &Value) -> &[Value] {
    match v {
        Value::Array(a) => a,
        _ => panic!("a row: {v:?}"),
    }
}

/// Points, mm.
fn line(points: &[[i64; 2]]) -> Value {
    let point = |p: &[i64; 2]| Value::Array(vec![int(p[0]), int(p[1])]);
    Value::Array(points.iter().map(point).collect())
}

/// N2's test world on flat terrain, tiles of 16 m from -128 m to 128 m.
fn facts() -> String {
    let (heights, classes) = ("A".repeat(1_540) + "AA==", "A".repeat(340) + "AA==");
    let tiles = (-8..8).flat_map(|tz| (-8..8).map(move |tx| (tx, tz)));
    let tile = |(tx, tz)| {
        format!(r#"{{"tx": {tx}, "tz": {tz}, "heights": "{heights}", "classes": "{classes}"}}"#)
    };
    let tiles: Vec<String> = tiles.map(tile).collect();
    let ground = format!(r#"{{"tileM": {N}, "tiles": [{}]}}"#, tiles.join(", "));
    let mut facts = parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let Json::Obj(top) = &mut facts else {
        panic!("facts")
    };
    top.retain(|(k, _)| k != "ground");
    top.push(("ground".into(), parse(&ground).unwrap()));
    facts.to_json()
}

/// A creator's kind called `name`, with `geometry.deck` or `geometry.border` where one is given (`"deck":{...}`).
fn record(name: &str, word: Option<&str>) -> Vec<u8> {
    let word = word.map_or(String::new(), |w| format!(",{w}"));
    let text = format!(
        r#"{{"format":"souls-entry/1","kind":"way:{name}","owner":"thing","geometry":{{"bounds_mm":[10000,2400,3000]{word}}}}}"#
    );
    let read = defined::read(text.as_bytes(), &|_| false);
    read.expect("a creator's record").bytes
}

struct W {
    live: Replica,
    rules: Rules,
    root: Id,
    ground: Id,
    world: World,
    entries: Arc<Json>,
    /// How often its last start cut the ground to look at what gets boxes (#12015).
    looks: u64,
    history: History,
    ids: Minter,
    intents: Minter,
    /// The kinds defined: one with a hump, one level over water with a platform, one with no deck, and one that stands up
    /// along its line, 0.8 m thick and 1.2 m high.
    humped: String,
    level: String,
    plain: String,
    hedged: String,
}

/// A line over the stream at x = -60 m, bent in its middle, mm.
const OVER: [[i64; 2]; 3] = [[-66_500, 58_000], [-60_000, 60_000], [-53_500, 58_000]];

impl W {
    fn new() -> W {
        let im = import_eden::load(&facts()).expect("the world loads");
        let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
        let next = im.tree.to_state().next;
        let mut w = W {
            root: im.nodes["world"],
            ground: im.nodes["ground"],
            live: Replica::restored(header, im.tree, next),
            world: World {
                creator: Id::new(Scope([0xc0; 16]), 1).unwrap(),
                kinds: im.rules.kinds.clone(),
            },
            rules: im.rules,
            entries: Arc::new(Json::Obj(Vec::new())),
            looks: 0,
            history: History::default(),
            ids: Minter::new(Scope([0x95; 16])),
            intents: Minter::new(Scope([0x11; 16])),
            humped: String::new(),
            level: String::new(),
            plain: String::new(),
            hedged: String::new(),
        };
        let kinds = [
            ("humped", Some(r#""deck":{"width_mm":3000,"rise_mm":1400}"#)),
            (
                "level",
                Some(r#""deck":{"width_mm":2400,"over_water_mm":700,"platform_mm":5000}"#),
            ),
            ("plain", None),
            (
                "hedged",
                Some(r#""border":{"thick_mm":800,"high_mm":1200}"#),
            ),
        ];
        let kinds = kinds.map(|(name, deck)| w.define(name, deck));
        [w.humped, w.level, w.plain, w.hedged] = kinds;
        w
    }

    fn define(&mut self, name: &str, deck: Option<&str>) -> String {
        self.define_as(record(name, deck))
    }

    fn define_as(&mut self, bytes: Vec<u8>) -> String {
        let full = defined::read(&bytes, &|_| false).unwrap().full;
        let fields = BTreeMap::from([
            (defined::NAME, Value::Text(Name::new(&full).unwrap())),
            (defined::ENTRY, Value::Bytes(bytes)),
        ]);
        let op = self.place((1, self.root), &defined::kind().0, fields);
        self.edit(vec![op]).expect("defined");
        full
    }

    fn place(&self, (name, on): (u64, Id), kind: &str, fields: BTreeMap<u64, Value>) -> Op {
        Op::Place {
            name,
            kind: Name::new(kind).unwrap(),
            parent: Ref::Node(on),
            at: Spot {
                slot: None,
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                support: Support::None,
            },
            audience: Audience::Everyone,
            fields,
        }
    }

    /// A thing of `kind` laid along `points`, mm, 3 m wide, as operation 1, with the ribbon round them as a creator's tool
    /// sends it.
    fn lay(&self, kind: &str, points: &[[i64; 2]]) -> Op {
        let back = points.iter().rev().map(|[x, z]| [*x, z - 1_500]);
        let ribbon: Vec<[i64; 2]> = points
            .iter()
            .map(|[x, z]| [*x, z + 1_500])
            .chain(back)
            .collect();
        let fields = BTreeMap::from([
            (F_LINE, line(points)),
            (F_LINE_WIDTH, int(3_000)),
            (F_OUTLINE, line(&ribbon)),
        ]);
        self.place((1, self.ground), kind, fields)
    }

    /// The tiles with every sample in `[x0, z0, x1, z1]` (m) set to `to` mm.
    fn earth(&self, [x0, z0, x1, z1]: [i64; 4], to: i32) -> Op {
        let g = self.live.tree();
        let g = g.node(g.handle(self.ground).unwrap()).unwrap();
        let rows = row(&g.fields()[&F_TILES]).iter().filter_map(|tile| {
            let tile = row(tile);
            let (tx, tz) = (whole(&tile[0]), whole(&tile[1]));
            let Value::Bytes(old) = &tile[2] else {
                panic!("a tile's heights")
            };
            let mut heights = old.clone();
            for (k, s) in heights.chunks_exact_mut(4).enumerate() {
                let (i, j) = (k as i64 % (N + 1), k as i64 / (N + 1));
                let (x, z) = (tx * N + i, tz * N + j);
                if (x0..=x1).contains(&x) && (z0..=z1).contains(&z) {
                    s.copy_from_slice(&to.to_le_bytes());
                }
            }
            let mut new = tile.to_vec();
            new[2] = Value::Bytes(heights.clone());
            (heights != *old).then_some(Value::Array(new))
        });
        Op::Rows {
            node: Ref::Node(self.ground),
            field: F_TILES,
            rows: rows.collect(),
        }
    }

    /// A stream 4 m wide along x = -60 m, 0.3 m under the banks, its bed 1.2 m under them.
    fn stream(&mut self) -> Id {
        let kinds = self.world.kinds.keys();
        let place = kinds.clone().find(|k| k.starts_with("eden:place@"));
        let place = place.expect("a place's kind").clone();
        let ring = [
            [-62_000, 40_000],
            [-58_000, 40_000],
            [-58_000, 80_000],
            [-62_000, 80_000],
        ];
        let fields = BTreeMap::from([
            (F_OUTLINE, line(&ring)),
            (F_PLACE_OF, Value::Text(Name::new("eden:water").unwrap())),
            (F_WATER_LEVEL, int(-300)),
        ]);
        let water = self.place((1, self.ground), &place, fields);
        let bed = self.earth([-62, 40, -58, 80], -1_200);
        self.edit(vec![water, bed]).expect("a stream")[&1]
    }

    /// A creator's edit as the world's checker takes it: the parts and the floors added, checked, planned, committed and
    /// kept in the history.
    fn edit(&mut self, ops: Vec<Op>) -> Result<BTreeMap<u64, Id>, Refused> {
        self.edit_with(ops, true)
    }

    fn edit_with(&mut self, ops: Vec<Op>, decks: bool) -> Result<BTreeMap<u64, Id>, Refused> {
        let planned = self.planned(ops, (self.world.creator, None), decks)?;
        let reads = planned.checked.reads.iter().map(|(_, id)| *id);
        let was = Before::of(self.live.tree(), reads);
        let c = sim::edit::commit(&mut self.live, &mut self.ids, &planned, &[], 7)?;
        let when = When {
            at: 7,
            actor: Actor::Creator(self.world.creator),
        };
        self.history.record(&was, &self.live, &c.part, None, when);
        Ok(c.names)
    }

    /// An edit `by` somebody, under a claim or none, as the world's checker takes it, not committed.
    fn planned(
        &mut self,
        ops: Vec<Op>,
        (by, claim): (Id, Option<Name>),
        decks: bool,
    ) -> Result<sim::edit::Planned, Refused> {
        let mut e = Edit {
            claim,
            intent: self.intents.mint().unwrap(),
            actor: Actor::Creator(by),
            planned: self.live.version(),
            ops,
        };
        let copy = self.live.frozen();
        let parts = crate::buildsafe::parts_ids(&e, &BTreeMap::new(), copy.tree());
        let asked = e.ops.len();
        crate::buildsafe::with_buildings(&mut e, &self.entries, &self.world.kinds, copy.tree())?;
        if decks {
            with_decks(
                &mut e,
                &copy,
                &self.world,
                (&self.entries, Some(self.ground)),
            )?;
        }
        let placed = |op: &Op| matches!(op, Op::Place { .. });
        let more = e.ops[asked..].iter().filter(|op| placed(op)).count();
        assert!(
            more as u64 <= parts,
            "{more} more placed, {parts} ids kept for them"
        );
        let checked = edit::check(e, &copy, &self.world)?;
        sim::edit::plan(checked, &copy, Some(self.ground))
    }

    /// The walkers' ground as the clock hands it to the checker, and a Soul on the middle plank of the thing's one floor.
    fn somebody_on(&self, thing: Id) -> (MapBasis, [BuildBasis; 1]) {
        let floor = self.floors(thing)[0];
        let planks = self.planks(thing);
        self.somebody_at(floor, self.middle(floor, &planks[planks.len() / 2]))
    }

    /// The walkers' ground, and a Soul on the floor or ground `floor`, at `at` in its frame.
    fn somebody_at(&self, floor: Id, at: Vec3) -> (MapBasis, [BuildBasis; 1]) {
        let town = self.town();
        let frame = replica::pose::Frame {
            node: floor,
            slot: None,
        };
        let (soul, build) = (Id::new(Scope([0x5e; 16]), 2).unwrap(), Build::STANDARD);
        let moved = town.surfaces[&floor].place_built(soul, frame, at, Quat::IDENTITY, build);
        let family = Family {
            name: Name::new("souls:humanoid").unwrap(),
            resources: vec![Resource {
                name: Name::new("souls:legs").unwrap(),
                class: Class::Locomotion,
                slot: None,
            }],
        };
        let mut bodies = Controller::new();
        bodies.add_built(family, moved.unwrap(), build).unwrap();
        let source = MapBasis {
            version: self.live.version(),
            ground: self.ground,
            stamp: Arc::new(town.versions.clone()),
            basis: town.basis(),
        };
        (source, [bodies.build_basis(soul).unwrap()])
    }

    /// The middle of a plank, in its floor's frame.
    fn middle(&self, floor: Id, (y, ring): &(i64, Vec<[i64; 2]>)) -> Vec3 {
        let tree = self.live.tree();
        let of = |id| tree.handle(id).unwrap();
        let x = sim::ground::scene::xform_to(tree, of(floor), of(self.ground)).unwrap();
        let mid = [0, 1].map(|k| ring.iter().map(|p| p[k] * 250).sum::<i64>());
        x.back(Vec3::new(mid[0], y * 1000, mid[1])).unwrap()
    }

    /// The newest edit undone, or the newest undo done again: all of it.
    fn undo(&mut self, redo: bool) {
        assert_eq!(self.turn(redo), Held::default(), "all of it is turned");
    }

    /// The newest edit undone, or the newest undo done again, checked as the world does; and what stayed as it was.
    fn turn(&mut self, redo: bool) -> Held {
        let checked = self.looked_back(redo, None, &[]);
        let checked = checked.unwrap_or_else(|r| panic!("{r:?}"));
        let actor = Actor::Creator(self.world.creator);
        let (live, world) = (&mut self.live, &self.world);
        let mut rule = |_: &Replica, _: &[Effect]| Ok(());
        let of = (redo, None);
        (self
            .history
            .turn(of, live, world, actor, 9, &checked.found, &mut rule))
        .expect("turned");
        checked.found.held
    }

    /// The newest edit's undo, or the newest undo's redo, as the world's checker looks at it, with who is there.
    fn looked_back(
        &mut self,
        redo: bool,
        source: Option<&MapBasis>,
        movers: &[BuildBasis],
    ) -> Result<Checked, Refused> {
        let copy = self.live.frozen();
        let actor = Actor::Creator(self.world.creator);
        let (live, world) = (&mut self.live, &self.world);
        let would = self.history.preview(redo, None, live, world, actor, 9);
        let mut town = crate::buildsafe::TownCopy::new(self.rules.kinds.clone());
        let ask = Ask {
            actor,
            creator: Some(world.creator),
            redo,
            would: would.expect("one to turn"),
            copy: &copy,
            kinds: &world.kinds,
            entries: &self.entries,
            moving: &[],
            sizes: &BTreeMap::new(),
            source,
            movers,
            stages: &crate::measures::EditStages::start(),
            awaited: &|| true,
        };
        check(ask, &mut town)
    }

    fn floors(&self, thing: Id) -> Vec<Id> {
        let tree = self.live.tree();
        let kids = tree.children(tree.handle(thing).unwrap()).unwrap();
        let kids = kids.iter().filter_map(|h| tree.node(*h));
        kids.filter(|n| plain(n.kind().as_str()) == FLOOR)
            .map(|n| n.id())
            .collect()
    }

    /// The planks of the thing's one floor, in the ground's frame, mm: each its height and its ring.
    fn planks(&self, thing: Id) -> Vec<(i64, Vec<[i64; 2]>)> {
        let tree = self.live.tree();
        let [floor] = self.floors(thing)[..] else {
            panic!("one floor: {:?}", self.floors(thing))
        };
        let h = tree.handle(floor).unwrap();
        let x = sim::ground::scene::xform_to(tree, h, tree.handle(self.ground).unwrap()).unwrap();
        let mm = |v: i64| (v as f64 / 1000.0).round() as i64;
        let plank = |r: &Value| {
            let (y, ring) = (whole(&row(r)[0]) * 1000, row(&row(r)[1]));
            let at = ring.iter().map(|p| {
                let [px, pz] = [0, 1].map(|k| whole(&row(p)[k]) * 1000);
                x.point(Vec3::new(px, y, pz)).unwrap()
            });
            let at: Vec<Vec3> = at.collect();
            (mm(at[0].y), at.iter().map(|p| [mm(p.x), mm(p.z)]).collect())
        };
        let rows = tree.node(h).unwrap().fields()[&F_SURFACES].clone();
        row(&rows).iter().map(plank).collect()
    }

    fn town(&self) -> Town {
        let tree = self.live.tree();
        let doors = Doors::new(
            self.live.header().clone(),
            self.rules.clone(),
            self.live.version(),
        );
        Town::new(tree.frozen(), self.ground, doors).expect("the world's walking")
    }

    /// The nodes a Soul walks over from `a` to `b` on the open ground, mm.
    fn way(&self, a: [i64; 2], b: [i64; 2]) -> Result<Vec<Id>, String> {
        let mut t = self.town();
        let at = |p: [i64; 2]| Vec3::new(p[0] * 1000, 0, p[1] * 1000);
        let frame = replica::pose::Frame {
            node: self.ground,
            slot: None,
        };
        let soul = Id::new(Scope([0x5e; 16]), 1).unwrap();
        let body = t.surfaces[&self.ground].place(soul, frame, at(a), Quat::IDENTITY);
        let body = body.map_err(|e| format!("{e:?}"))?;
        let legs = t
            .plan(&body, self.ground, at(b))
            .map_err(|e| format!("{e:?}"))?;
        let taken = |id: Id| t.map.links().into_iter().find(|l| l.id == id);
        let links = legs.iter().filter_map(|l| taken(l.link?));
        let ends = links.flat_map(|l| l.pieces).flatten();
        Ok(ends.map(|q| t.map.patch_of(q).node).collect())
    }

    fn set(&mut self, node: Id, field: u64, to: Value) -> Result<BTreeMap<u64, Id>, Refused> {
        let node = Ref::Node(node);
        self.edit(vec![Op::Set { node, field, to }])
    }

    fn state(&self) -> BTreeMap<Id, NodeState> {
        self.live.tree().to_state().nodes
    }
}

/// The least and the most of the planks' heights.
fn heights(planks: &[(i64, Vec<[i64; 2]>)]) -> [i64; 2] {
    let ys = planks.iter().map(|p| p.0);
    [ys.clone().min().unwrap(), ys.max().unwrap()]
}

#[test]
fn a_bent_and_humped_bridge_is_crossed_both_ways() {
    let mut w = W::new();
    w.stream();
    let (a, b) = ([-68_000, 57_500], [-52_000, 57_500]);
    let before = w.way(a, b);
    let bridge = w.edit(vec![w.lay(&w.humped, &OVER)]).unwrap()[&1];
    let floor = w.floors(bridge)[0];
    let planks = w.planks(bridge);
    println!(
        "the way without it: {before:?}; {} planks {:?}",
        planks.len(),
        heights(&planks)
    );
    assert!(planks.len() >= 12 && heights(&planks)[0] == 120 && heights(&planks)[1] > 450);
    // A body stands on every plank.
    let town = w.town();
    let surface = &town.surfaces[&floor];
    let tree = w.live.tree();
    let x = sim::ground::scene::xform_to(
        tree,
        tree.handle(floor).unwrap(),
        tree.handle(w.ground).unwrap(),
    );
    let x = x.unwrap();
    let frame = replica::pose::Frame {
        node: floor,
        slot: None,
    };
    for plank in &planks {
        let (y, at) = (plank.0, w.middle(floor, plank));
        let soul = Id::new(Scope([0x5e; 16]), 2).unwrap();
        let stood = surface.place(soul, frame, at, Quat::IDENTITY);
        let stood = stood.unwrap_or_else(|e| panic!("on {plank:?}: {e:?}"));
        let high = x.point(stood.pose.position).unwrap().y / 1000;
        assert!((high - y).abs() <= 2, "{high} on a plank at {y}");
    }
    for (from, to) in [(a, b), (b, a)] {
        let way = w.way(from, to).expect("a way");
        assert!(way.contains(&floor), "over the bridge: {way:?}");
    }
}

#[test]
fn its_floor_follows_the_line_the_place_and_the_width_and_undo_takes_both_back() {
    let mut w = W::new();
    w.stream();
    let empty = w.state();
    let bridge = w.edit(vec![w.lay(&w.humped, &OVER)]).unwrap()[&1];
    let floor = w.floors(bridge);
    let (first, laid) = (w.planks(bridge), w.state());
    // Another line.
    let other = OVER.map(|[x, z]| [x, z + 6_000]);
    w.set(bridge, F_LINE, line(&other)).unwrap();
    assert_eq!(w.floors(bridge), floor);
    let there = w.planks(bridge);
    let same = |a: &[[i64; 2]], b: &[[i64; 2]], by: i64| {
        a.iter()
            .zip(b)
            .all(|(a, b)| (a[0] - b[0]).abs() <= 2 && (a[1] + by - b[1]).abs() <= 2)
    };
    assert_eq!(first.len(), there.len());
    assert!(
        first
            .iter()
            .zip(&there)
            .all(|(a, b)| a.0 == b.0 && same(&a.1, &b.1, 6_000))
    );
    // Its own width.
    w.set(bridge, F_LINE_WIDTH, int(1_500)).unwrap();
    let wide = |p: &[[i64; 2]]| ((p[0][0] - p[1][0]) as f64).hypot((p[0][1] - p[1][1]) as f64);
    let width = wide(&w.planks(bridge)[0].1);
    assert!((width - 1_500.0).abs() < 3.0, "{width}");
    // The thing turned and set elsewhere: its line is the ground's, and so is where its floor lies.
    let narrow = w.planks(bridge);
    let at = Spot {
        slot: None,
        position: Vec3::new(3_210_000, 0, -1_230_000),
        orientation: import_eden::yaw_turn(33_000).unwrap(),
        support: Support::None,
    };
    let node = Ref::Node(bridge);
    w.edit(vec![Op::Move { node, at }]).unwrap();
    let turned = w.planks(bridge);
    assert!(
        narrow
            .iter()
            .zip(&turned)
            .all(|(a, b)| (a.0 - b.0).abs() <= 2 && same(&a.1, &b.1, 0))
    );
    // Back, one by one, and forth again.
    let last = w.state();
    for _ in 0..3 {
        w.undo(false);
    }
    assert!(w.planks(bridge) == first && w.state() == laid);
    w.undo(false);
    assert!(w.live.tree().handle(bridge).is_none() && w.state() == empty);
    for _ in 0..4 {
        w.undo(true);
    }
    assert!(w.state() == last);
    // Taken away, and back.
    w.edit(vec![Op::Remove { node }]).unwrap();
    assert!(w.live.tree().handle(floor[0]).is_none());
    w.undo(false);
    assert!(w.planks(bridge) == turned);
}

#[test]
fn it_follows_the_ground_and_the_water_or_the_edit_is_refused() {
    let mut w = W::new();
    let water = w.stream();
    let bridge = w.edit(vec![w.lay(&w.humped, &OVER)]).unwrap()[&1];
    let first = w.planks(bridge);
    // The bank under one end 0.4 m higher: that end goes with it.
    let up = w.earth([-55, 50, -48, 66], 400);
    w.edit(vec![up]).unwrap();
    let higher = w.planks(bridge);
    assert_eq!((higher[0].0, higher[higher.len() - 1].0), (120, 520));
    w.undo(false);
    assert!(w.planks(bridge) == first);
    w.undo(true);
    assert!(w.planks(bridge) == higher);
    w.undo(false);
    // A water that rises lifts the planks over it; one that rises too far for the ends is refused.
    w.set(water, F_WATER_LEVEL, int(450)).unwrap();
    let over = w.planks(bridge);
    assert!(
        over.iter().any(|p| p.0 >= 550) && over[0].0 <= 200,
        "{:?}",
        heights(&over)
    );
    let before = w.state();
    let no = w.set(water, F_WATER_LEVEL, int(2_500)).unwrap_err();
    assert_eq!((no.name, no.op), ("deck.end", None));
    assert!(
        no.detail
            .starts_with("this changes the ground or the water that the humped "),
        "{}",
        no.detail
    );
    assert!(w.state() == before);
    // The world's own floor is not set by hand.
    let floor = w.floors(bridge)[0];
    let no = w
        .set(floor, F_SURFACES, Value::Array(Vec::new()))
        .unwrap_err();
    assert_eq!((no.name, no.op), ("deck.own-floor", Some(0)));
    // It may be taken away, and then a change of the line brings none.
    let node = Ref::Node(floor);
    w.edit(vec![Op::Remove { node }]).unwrap();
    w.set(bridge, F_LINE, line(&OVER.map(|[x, z]| [x, z + 3_000])))
        .unwrap();
    assert!(w.floors(bridge).is_empty());
}

/// An edit, or an undo, that brings a floor out at another height under a Soul is refused. The world's creator is told who
/// is on what, also of one who came while the edit was looked at. A claim's helper and an operator of the site, who may
/// not see every body, are told the same with nobody's name.
#[test]
fn who_is_on_one_whose_height_changes_is_named_to_the_creator_alone() {
    let mut w = W::new();
    w.stream();
    let bridge = w.edit(vec![w.lay(&w.humped, &OVER)]).unwrap()[&1];
    // The bank so much higher that the plank they stand on goes up by more than a step: its hump gets flatter as its ends
    // lie at other heights, so this is much less than the bank's own rise.
    let up = w.earth([-55, 50, -48, 66], 1_200);
    let (source, there) = w.somebody_on(bridge);
    let under = |w: &W| {
        let planks = w.planks(bridge);
        planks[planks.len() / 2].0
    };
    let mut rises = |to: i32| {
        let before = under(&w);
        let raised = w.earth([-55, 50, -48, 66], to);
        w.edit(vec![raised]).unwrap();
        let by = under(&w) - before;
        w.undo(false);
        by
    };
    let by = [200, 800, 1_200].map(&mut rises);
    println!("the plank under them, the bank 200, 800 and 1,200 mm higher: {by:?}");
    let step = sim::ground::STEP;
    assert!(by[0] > 0 && by[1] <= step && by[2] > step, "{by:?}");
    let prepared = |w: &mut W, up: &Op, by: Id, claim: Option<Name>, there: &[BuildBasis]| {
        let planned = w.planned(vec![up.clone()], (by, claim), true);
        let planned = planned.expect("nothing else is against it");
        let (ids, sizes) = (w.ids.clone(), BTreeMap::new());
        PreparedMaps::prepare_classes(&w.live, &planned, None, ids, &[], &source, &sizes, there)
    };
    let nobody = "a floor somebody stands on comes out at another height; next: ask again once nobody is on it";
    let show = replica::world_model::show;
    let soul = show(there[0].moved.id);
    let named = format!("Soul {soul} is on the humped {}: {nobody}", show(bridge));
    let is = |r: Refused, detail: &str| {
        assert_eq!((r.name, r.op), ("edit.body-support-changed", None));
        assert_eq!(r.detail, detail);
    };
    let creator = w.world.creator;
    is(
        prepared(&mut w, &up, creator, None, &there).err().unwrap(),
        &named,
    );
    // Within a step they go up with it (#11410).
    let little = w.earth([-55, 50, -48, 66], 200);
    let taken = prepared(&mut w, &little, creator, None, &there);
    assert!(taken.is_ok(), "{:?}", taken.err());
    // One who came meanwhile.
    let mut maps = prepared(&mut w, &up, creator, None, &[]).unwrap_or_else(|r| panic!("{r:?}"));
    is(maps.reprepare(&there).unwrap_err(), &named);
    // An operator of the site.
    let operator = replica::operator::of_principal(creator).unwrap();
    w.world.creator = operator;
    is(
        prepared(&mut w, &up, operator, None, &there).err().unwrap(),
        nobody,
    );
    w.world.creator = creator;
    // An undo, once the bank is higher.
    w.edit(vec![up.clone()]).unwrap();
    let (raised, on) = w.somebody_on(bridge);
    is(
        w.looked_back(false, Some(&raised), &on).err().unwrap(),
        &named,
    );
    w.undo(false);
    // A helper, under its claim of the land there.
    let helper = Id::new(Scope([0x4e; 16]), 1).unwrap();
    let text = |t: &str| Name::new(t).unwrap();
    let claim = text("c:bank");
    let row = [
        Value::Text(claim.clone()),
        Value::Text(text("part:bank")),
        int(-90_000),
        int(-10_000),
        int(20_000),
        int(90_000),
        Value::Text(text(&format!("helper:h{}-1", "4e".repeat(16)))),
    ];
    let claims = Value::Array(vec![Value::Array(row.to_vec())]);
    w.set(w.root, edit::claims::F_CLAIMS, claims).unwrap();
    is(
        prepared(&mut w, &up, helper, Some(claim), &there)
            .err()
            .unwrap(),
        nobody,
    );
}

/// A platform no higher than a step is placed where somebody stands on the open ground (#11410): neither the rule about who
/// an edit buries nor the walkers' ground is against it. A deck is a floor of its own however low it lies ([`F_LAID`]), so
/// who stands on the ground under it would have to change floors: it is refused, as is a platform higher than a step.
#[test]
fn a_low_platform_is_placed_under_who_stands_and_a_deck_is_not() {
    let mut w = W::new();
    let platform = |w: &mut W, high: i64| {
        let text = format!(
            r#"{{"format":"souls-entry/1","kind":"way:stage{high}","owner":"thing","geometry":{{"bounds_mm":[4000,900,4000],"solids_mm":[[1900,1900,50,50,0,0,900]],"floors":[{{"top_mm":{high},"size_mm":[4000,4000]}}]}}}}"#
        );
        let bytes = defined::read(text.as_bytes(), &|_| false).expect("a platform");
        w.define_as(bytes.bytes)
    };
    let kinds = [120, sim::ground::STEP, sim::ground::STEP + 1].map(|high| platform(&mut w, high));
    let deck = w.define("boards", Some(r#""deck":{"width_mm":2000}"#));
    let who = borders::stands_at(&w, [-60_000, 56_000]);
    let (source, there) = w.somebody_at(w.ground, who.pose.position);
    let mut said = Vec::new();
    for kind in kinds.iter().chain([&deck]) {
        let mut put = w.place((1, w.ground), kind, BTreeMap::new());
        if let Op::Place { at, .. } = &mut put {
            at.position = who.pose.position;
        }
        if *kind == deck {
            put = w.lay(kind, &[[-65_000, 56_000], [-55_000, 56_000]]);
        }
        let planned = w.planned(vec![put], (w.world.creator, None), true);
        let planned = planned.expect("nothing else is against it");
        let (mut live, mut ids) = (w.live.frozen(), w.ids.clone());
        let there_now = std::slice::from_ref(&who);
        let buried = sim::edit::commit(&mut live, &mut ids, &planned, there_now, 7);
        let (ids, sizes) = (w.ids.clone(), BTreeMap::new());
        let maps = PreparedMaps::prepare_classes(
            &w.live,
            &planned,
            None,
            ids,
            &[],
            &source,
            &sizes,
            &there,
        );
        said.push([buried.err().map(|r| r.name), maps.err().map(|r| r.name)]);
    }
    assert_eq!(said[..2], [[None, None], [None, None]], "{said:?}");
    for refused in &said[2..] {
        assert!(refused.iter().any(|r| r.is_some()), "{said:?}");
    }
}

/// A kind defined in the same edit that lays one gets its floor there and then.
#[test]
fn one_of_a_kind_defined_in_the_same_edit_has_its_floor() {
    let mut w = W::new();
    w.stream();
    let deck = Some(r#""deck":{"width_mm":2000,"rise_mm":600}"#);
    let bytes = record("plankway", deck);
    let full = defined::read(&bytes, &|_| false).unwrap().full;
    let fields = BTreeMap::from([
        (defined::NAME, Value::Text(Name::new(&full).unwrap())),
        (defined::ENTRY, Value::Bytes(bytes)),
    ]);
    let define = w.place((2, w.root), &defined::kind().0, fields);
    let laid = w.edit(vec![define, w.lay(&full, &OVER)]).unwrap()[&1];
    assert!(heights(&w.planks(laid))[1] > 450);
}

/// Its line is read in the ground's frame, though the thing stands at the ground's origin: what lies there is not asked.
#[test]
fn what_lies_at_the_things_own_place_does_not_lift_it() {
    let mut w = W::new();
    w.stream();
    let bridge = w.edit(vec![w.lay(&w.humped, &OVER)]).unwrap()[&1];
    let first = w.planks(bridge);
    // What rests there goes up with the ground, as a creator's tool sends it: the bridge's own place too.
    let hill = w.earth([-4, -4, 4, 4], 3_000);
    let tree = w.live.tree();
    let on = tree.children(tree.handle(w.ground).unwrap()).unwrap();
    let up = on.iter().filter_map(|h| {
        let (n, p) = (tree.node(*h)?, tree.node(*h)?.place()?);
        let near = [p.position.x, p.position.z]
            .iter()
            .all(|v| v.abs() <= 4_000_000);
        let at = Spot {
            slot: n.slot(),
            position: Vec3::new(p.position.x, p.position.y + 3_000_000, p.position.z),
            orientation: p.orientation,
            support: p.support,
        };
        let node = Ref::Node(n.id());
        (near && plain(n.kind().as_str()) != "eden:place").then_some(Op::Move { node, at })
    });
    let ops = [hill].into_iter().chain(up).collect();
    w.edit(ops).unwrap();
    let high = w
        .live
        .tree()
        .handle(bridge)
        .and_then(|h| w.live.tree().node(h));
    assert_eq!(high.unwrap().place().unwrap().position.y, 3_000_000);
    assert!(w.planks(bridge) == first);
    let again = w.edit(vec![w.lay(&w.humped, &OVER)]).unwrap()[&1];
    assert!(w.planks(again) == first);
}

/// A level one on dry ground is a path on it; the ground dug away under it, it is a bridge, and people walk under it.
#[test]
fn ground_dug_away_under_one_and_brought_back_leaves_it_walked() {
    let mut w = W::new();
    let points = [[-68_000, 60_000], [-52_000, 60_000]];
    let path = w.edit(vec![w.lay(&w.level, &points)]).unwrap()[&1];
    let floor = w.floors(path)[0];
    let (a, b) = ([-72_000, 60_000], [-46_000, 60_000]);
    let dry = w.planks(path);
    assert!(w.way(a, b).is_ok());
    let dug = w.earth([-62, 40, -58, 80], -3_000);
    w.edit(vec![dug]).unwrap();
    for (from, to) in [(a, b), (b, a)] {
        assert!(w.way(from, to).expect("over it").contains(&floor));
    }
    let under = w.way([-60_000, 46_000], [-60_000, 74_000]);
    assert_eq!(under, Ok(Vec::new()), "along the bottom");
    w.undo(false);
    assert!(w.planks(path) == dry && w.way(a, b).is_ok());
    w.undo(true);
    assert!(w.way(a, b).expect("over it").contains(&floor));
}

/// Along the bottom under one that is high enough the way is free, and is the ground's; under a low one there is none.
#[test]
fn the_way_under_one_stays_the_grounds() {
    for (bed, free) in [(-3_000, true), (-900, false)] {
        let mut w = W::new();
        let dug = w.earth([-62, 40, -58, 80], bed);
        w.edit(vec![dug]).unwrap();
        let (a, b) = ([-60_000, 46_000], [-60_000, 74_000]);
        assert_eq!(w.way(a, b), Ok(Vec::new()), "along the bottom, {bed}");
        w.edit(vec![w.lay(&w.humped, &OVER)]).unwrap();
        let under = w.way(a, b);
        assert_eq!(under.as_deref() == Ok(&[][..]), free, "{bed}: {under:?}");
    }
}

#[test]
fn a_pier_is_walked_to_its_platform_over_a_stream() {
    let mut w = W::new();
    w.stream();
    let pier = w.edit(vec![
        w.lay(&w.level, &[[-68_000, 60_000], [-61_000, 60_000]]),
    ]);
    let pier = pier.unwrap()[&1];
    let planks = w.planks(pier);
    let ys: Vec<i64> = planks.iter().map(|p| p.0).collect();
    // From the bank up to 0.7 m over the water, and its platform as high as its last plank.
    assert_eq!(
        (ys[0], ys[ys.len() - 2], ys[ys.len() - 1]),
        (120, 400, 400),
        "{ys:?}"
    );
    let floor = w.floors(pier)[0];
    let mut t = w.town();
    let last = &planks[planks.len() - 1].1;
    let mid = [0, 1].map(|k| last.iter().map(|p| p[k] * 250).sum::<i64>());
    let frame = replica::pose::Frame {
        node: w.ground,
        slot: None,
    };
    let from = Vec3::new(-72_000_000, 0, 60_000_000);
    let soul = Id::new(Scope([0x5e; 16]), 1).unwrap();
    let body = t.surfaces[&w.ground]
        .place(soul, frame, from, Quat::IDENTITY)
        .unwrap();
    let tree = w.live.tree();
    let [f, g] = [floor, w.ground].map(|id| tree.handle(id).unwrap());
    let x = sim::ground::scene::xform_to(tree, f, g).unwrap();
    let goal = x.back(Vec3::new(mid[0], 400_000, mid[1])).unwrap();
    let legs = t.plan(&body, floor, goal).expect("a way out on it");
    assert!(legs.iter().any(|l| l.link.is_some()), "{legs:?}");
}

#[test]
fn one_without_the_word_and_one_that_stood_before_get_no_floor() {
    let mut w = W::new();
    w.stream();
    let plain = w.edit(vec![w.lay(&w.plain, &OVER)]).unwrap()[&1];
    assert!(w.floors(plain).is_empty());
    // An older world's, laid with no floor: its line changes, and it still has none.
    let old = w.edit_with(vec![w.lay(&w.humped, &OVER)], false).unwrap()[&1];
    w.set(old, F_LINE, line(&OVER.map(|[x, z]| [x, z + 4_000])))
        .unwrap();
    assert!(w.floors(old).is_empty());
    // An edit that has nothing to do with a deck is left as it is.
    let copy = w.live.frozen();
    let nodes = [w.lay(&w.plain, &OVER), w.earth([0, 90, 4, 94], 200)];
    for op in nodes {
        assert!(!touches(
            &Edit {
                claim: None,
                intent: w.intents.mint().unwrap(),
                actor: Actor::Creator(w.world.creator),
                planned: w.live.version(),
                ops: vec![op],
            },
            &w.entries,
            copy.tree(),
            w.ground
        ));
    }
}

#[test]
fn what_cannot_be_walked_is_refused_by_the_operation_that_lays_it() {
    let mut w = W::new();
    w.stream();
    let before = w.state();
    let back = [[-68_000, 60_000], [-52_000, 60_000], [-68_000, 61_000]];
    let wet = [[-60_000, 60_000], [-52_000, 60_000]];
    for (points, name) in [(&back[..], "deck.bend"), (&wet[..], "deck.end")] {
        let hill = w.earth([0, 90, 4, 94], 200);
        let no = w.edit(vec![hill, w.lay(&w.humped, points)]).unwrap_err();
        assert_eq!((no.name, no.op), (name, Some(1)), "{}", no.detail);
        assert!(no.detail.contains("; next: "), "{}", no.detail);
    }
    assert!(w.state() == before);
}

#[test]
fn a_file_that_brings_thing_and_floor_in_two_edits_leaves_one_floor() {
    let mut w = W::new();
    w.stream();
    let bridge = w.edit(vec![w.lay(&w.humped, &OVER)]).unwrap()[&1];
    let first = w.planks(bridge);
    let old = w.floors(bridge)[0];
    // As it lay in another world, on another ground.
    let kinds = w.world.kinds.keys();
    let floor = kinds.clone().find(|k| plain(k) == FLOOR).unwrap().clone();
    let brought_fields = || {
        let ring = line(&[[0, 0], [1_000, 0], [1_000, 1_000], [0, 1_000]]);
        BTreeMap::from([
            (import_eden::F_LEVEL, int(0)),
            (
                F_SURFACES,
                Value::Array(vec![Value::Array(vec![int(900), ring])]),
            ),
            (F_LAID, int(1)),
        ])
    };
    let brought = w
        .edit(vec![w.place((1, bridge), &floor, brought_fields())])
        .unwrap()[&1];
    assert_ne!(brought, old);
    assert_eq!(w.floors(bridge), [brought]);
    let same = |a: &(i64, Vec<[i64; 2]>), b: &(i64, Vec<[i64; 2]>)| {
        let near = |a: &[i64; 2], b: &[i64; 2]| (0..2).all(|k| (a[k] - b[k]).abs() <= 2);
        (a.0 - b.0).abs() <= 2 && a.1.iter().zip(&b.1).all(|(a, b)| near(a, b))
    };
    let now = w.planks(bridge);
    assert!(now.len() == first.len() && first.iter().zip(&now).all(|(a, b)| same(a, b)));
    // Both in one edit: the floor that is brought is the one, and lies along the line here.
    let Op::Place { kind, fields, .. } = w.place((2, bridge), &floor, brought_fields()) else {
        unreachable!()
    };
    let lay = w.lay(&w.humped, &OVER.map(|[x, z]| [x, z + 8_000]));
    let there = Op::Place {
        name: 2,
        kind,
        parent: Ref::New(1),
        at: Spot {
            slot: None,
            position: Vec3::new(5_000_000, 0, 0),
            orientation: Quat::IDENTITY,
            support: Support::None,
        },
        audience: Audience::Everyone,
        fields,
    };
    let names = w.edit(vec![lay, there]).unwrap();
    assert_eq!(w.floors(names[&1]), [names[&2]]);
    let by = |a: &(i64, Vec<[i64; 2]>)| (a.0, a.1.iter().map(|p| [p[0], p[1] + 8_000]).collect());
    let there = w.planks(names[&1]);
    assert!(there.len() == first.len() && first.iter().zip(&there).all(|(a, b)| same(&by(a), b)));
}

/// An undo that would take the line back and not the floor leaves both, and names it.
#[test]
fn an_undo_never_leaves_a_floor_off_its_line() {
    let mut w = W::new();
    w.stream();
    let bridge = w.edit(vec![w.lay(&w.humped, &OVER)]).unwrap()[&1];
    let effect = |node: Id, field: u64, to: Value| Effect {
        envelope: Envelope {
            sequence: 0,
            at: 1,
            cause: Cause::Effect(1),
            actor: Actor::Creator(w.world.creator),
            audience: Audience::Everyone,
            node,
        },
        body: Body::Changes(vec![ChangeRec {
            change: Change::Set {
                node,
                field,
                to,
                by: None,
            },
            rest: Rest::new(),
        }]),
        events: None,
        rest: Rest::new(),
    };
    let copy = w.live.frozen();
    let on = aside::World {
        copy: &copy,
        ground: w.ground,
        entries: &w.entries,
        bodies: &[],
    };
    let moved = effect(bridge, F_LINE, line(&OVER.map(|[x, z]| [x, z + 5_000])));
    let named = effect(w.root, replica::sky::F_SEED, int(4));
    let writes = (vec![moved, named.clone()], BTreeSet::new());
    let without = |held: &Held| {
        assert!(held.shapes.contains_key(&bridge), "{held:?}");
        Ok((vec![named.clone()], BTreeSet::new()))
    };
    let s = aside::settle(&on, writes, &Stood::default(), without).unwrap();
    assert_eq!(s.held.shapes, BTreeMap::from([(bridge, None)]));
    assert_eq!(s.effects.len(), 1);
    // A field that was not there before stays, as no undo takes one away; so its floor stays with it.
    let ends = [[-68_000, 70_000], [-52_000, 70_000]];
    let Op::Place { mut fields, .. } = w.lay(&w.humped, &ends) else {
        unreachable!()
    };
    fields.remove(&F_LINE_WIDTH);
    let lay = w.place((1, w.ground), &w.humped, fields);
    let other = w.edit(vec![lay]).unwrap()[&1];
    w.set(other, F_LINE_WIDTH, int(1_500)).unwrap();
    let narrow = w.planks(other);
    let floor = w.floors(other)[0];
    assert_eq!(w.turn(false).shapes, BTreeMap::from([(floor, Some(other))]));
    assert!(w.planks(other) == narrow);
}
