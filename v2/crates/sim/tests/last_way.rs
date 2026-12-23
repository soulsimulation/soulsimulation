//! A floor's last way stays open (#9126, `sim::links::last_way`): read with the whole-body room check, a building keeps
//! offering a crossing with no room when, without it, floors its crossings' ends join would come apart. The one a body
//! reaches least far into what stands on it is kept, then the least id; it is marked and listed.
//!
//! - **By case.** A loft, a tower, a floor in two parts, a ladder, a way too narrow to count, a floor reached only from
//!   a neighbour's, by hand-made things on open ground.
//! - **Nothing is ever cut off.** On the test world, and on Eden and the Mars campus as exported, every piece of every
//!   floor and of the open ground is in the same part of the route map read with room as read by its crossings' ends,
//!   for a small, a standard and a medium body. What is kept is printed and held to a list.
//! - **The refusal itself is unchanged.** Read strictly (`Building::read_strictly`) every one of these crossings is
//!   `link-no-room`, as it was before.
//!
//! The two worlds need their exported facts: `cargo test -p sim --release --test last_way -- --ignored --nocapture`.

mod common;

use common::id;
use import_eden::{F_DEF, F_LEVEL, F_SOLIDS, FLOOR, Import};
use replica::effects::{
    Actor, Body as EffectBody, Cause, Change, ChangeRec, Effect, Envelope, Part, Rest,
};
use replica::encode::{Value, encode};
use replica::ids::Id;
use replica::kinds::sizes::Size;
use replica::pose::Vec3;
use replica::tree::Tree;
use replica::world_model::{Audience, plain};
use sim::ground::scene::Scene;
use sim::ground::{HUMAN_RADIUS, OpenGround};
use sim::links::last_way::{KEPT, KeptWay, kept_ways};
use sim::links::{Building, Doors, Kind, Link, Open};
use sim::routes::{ALL, Map};
use sim::walk::town::Town;
use std::collections::BTreeMap;

const SIZES: [Size; 3] = [Size::Small, Size::Standard, Size::Medium];

/// A flight of a [`Thing`]: its name here, its kind, the levels it joins, its path and width, and its two heights, mm.
#[derive(Clone)]
struct Way {
    name: &'static str,
    kind: &'static str,
    levels: [i64; 2],
    path: Vec<[i64; 2]>,
    width: i64,
    y: [i64; 2],
}

fn stairs(name: &'static str, levels: [i64; 2], path: [[i64; 2]; 2], y: [i64; 2]) -> Way {
    Way {
        name,
        kind: "stairs",
        levels,
        path: path.to_vec(),
        width: 1100,
        y,
    }
}

/// A thing on the yard: where it stands (x, z), its floors (level, height, x and z spans), its ways and its solids
/// (`[x, z, half x, half z, yaw, y0, y1]`), mm.
#[derive(Clone, Default)]
struct Thing {
    name: &'static str,
    at: [i64; 2],
    floors: Vec<(i64, i64, [i64; 2], [i64; 2])>,
    ways: Vec<Way>,
    solids: Vec<&'static str>,
}

/// `things`, in this order, on 80 m of flat open ground.
fn yard(things: &[Thing]) -> Import {
    let square = "[[-40000, -40000], [40000, -40000], [40000, 40000], [-40000, 40000]]";
    let hash = "ab".repeat(32);
    let mut rows = vec![format!(
        r#"{{"id": "yard", "def": "yard@1", "ref": "yard@1", "parent": null, "pose": [0, 0, 0, 0],
            "scale_ppm": 1000000, "name": "yard", "shape": {{"area": {square}}}}}"#
    )];
    for t in things {
        let floors: Vec<String> = (t.floors.iter())
            .map(|(l, y, [x0, x1], [z0, z1])| {
                format!(
                    r#"{{"level": {l}, "y": {y}, "polygon": [[{x0}, {z0}], [{x1}, {z0}], [{x1}, {z1}], [{x0}, {z1}]]}}"#
                )
            })
            .collect();
        let ways: Vec<String> = (t.ways.iter())
            .map(|w| {
                format!(
                    r#"{{"id": "{}", "kind": "{}", "from": {}, "to": {}, "path": {:?}, "width": {}, "y0": {}, "y1": {}}}"#,
                    w.name, w.kind, w.levels[0], w.levels[1], w.path, w.width, w.y[0], w.y[1]
                )
            })
            .collect();
        rows.push(format!(
            r#"{{"id": "{n}", "def": "house@1", "ref": "house@1", "parent": null, "pose": [{}, 0, {}, 0],
                "scale_ppm": 1000000, "name": "{n}", "floors": [{}], "stairs": [{}], "solids": [{}]}}"#,
            t.at[0],
            t.at[1],
            floors.join(", "),
            ways.join(", "),
            t.solids.join(", "),
            n = t.name,
        ));
    }
    let text = format!(
        r#"{{"format": "souls/import-eden/1", "world": "last-way",
            "kinds": [{{"ref": "yard@1", "hash": "{hash}", "name": "test:yard", "form": "area"}},
                      {{"ref": "house@1", "hash": "{hash}", "name": "test:house", "form": "point"}}],
            "things": [{}], "doors": [],
            "places": [{{"id": "yard.area", "of": "area", "kind": "square", "name": "the yard", "polygon": {square}}}],
            "bake": {{}}, "byRef": {{}}}}"#,
        rows.join(", ")
    );
    import_eden::load(&text).expect("the yard loads")
}

/// A world's route map and buildings for a body of `size`, read with the room check (`room`) or by the crossings' ends,
/// the flights that land on a neighbour's floor joined to it.
fn read(im: &Import, size: Size, room: bool) -> (Map, Vec<Building>) {
    let ground = im.nodes["ground"];
    let scene = Scene::of(&im.tree, ground).expect("the open ground");
    let tops = (scene.terrain.as_ref())
        .map(|t| t.with_tops(&[&scene.covers[..], &scene.tops[..]].concat()));
    let mut open = OpenGround::prepare(&scene, size.radius_mm()).expect("prepared");
    if let Some(t) = scene.terrain {
        open = open.on(t);
    }
    let cuts = open.cut_all(4);
    let (map, mut bs, joins) = Map::build_cut(
        &im.tree,
        ground,
        size,
        &|_| 0,
        &open,
        tops.as_ref(),
        &cuts,
        4,
        room,
    )
    .expect("the map");
    for (i, l) in joins {
        bs[i].join(l);
    }
    (map, bs)
}

/// How a crossing is read: `open`, `kept`, or why it is refused.
fn told(l: &Link) -> &'static str {
    match (l.blocked, l.kept) {
        (Some(why), None) => why,
        (None, None) => "open",
        (None, Some(_)) => "kept",
        (Some(_), Some(_)) => panic!("refused and kept: {l:?}"),
    }
}

/// Each way of `things` by name as a body of `size` reads it with room, every one of them offered by its ends. Holds
/// that nothing is cut off: the map's parts are the same, piece for piece, in both readings.
fn ways(things: &[Thing], size: Size) -> BTreeMap<&'static str, &'static str> {
    let im = yard(things);
    let (ends, by_ends) = read(&im, size, false);
    let (room, with_room) = read(&im, size, true);
    assert_eq!(ends.parts(ALL), room.parts(ALL), "nothing is cut off");
    let mut out = BTreeMap::new();
    for t in things {
        let thing = im.nodes[t.name];
        let of = |bs: &[Building]| -> Building {
            bs.iter().find(|b| b.thing == thing).expect("read").clone()
        };
        let (a, b) = (of(&by_ends), of(&with_room));
        for w in &t.ways {
            // By its foot, which the line starts at or was carried out from along the flight.
            let foot = Vec3::new(w.path[0][0] * 1000, w.y[0] * 1000, w.path[0][1] * 1000);
            let far = |l: &&Link| l.line.first().map_or(i64::MAX, |p| common::dist(*p, foot));
            let walked = a
                .links
                .iter()
                .filter(|l| matches!(l.kind, Kind::Stairs | Kind::Ladder) && l.blocked.is_none());
            let l = walked.min_by_key(far).expect("offered by its ends");
            assert!(far(&l) < 1_200_000, "{}: {:?}", w.name, l.line);
            let now = b.link(l.id).expect("the same crossings");
            match told(now) {
                "link-no-room" => assert!(now.line.is_empty(), "nothing walks a refused way"),
                _ => assert_eq!(
                    (&now.line, now.ends),
                    (&l.line, l.ends),
                    "on its whole line"
                ),
            }
            assert!(out.insert(w.name, told(now)).is_none(), "one way a name");
        }
    }
    out
}

/// A loft 3 m up and 4 m long, with a flight up from the ground on its left, `a`.
fn loft() -> Thing {
    Thing {
        name: "loft",
        floors: vec![(1, 3000, [0, 4000], [-1500, 1500])],
        ways: vec![stairs("a", [0, 1], [[-4000, 0], [0, 0]], [0, 3000])],
        ..Thing::default()
    }
}

/// A flight up the loft's right side, `b`.
fn right() -> Way {
    stairs("b", [0, 1], [[8000, 0], [4000, 0]], [0, 3000])
}

/// A post beside `a`'s middle, its near face 338 mm from the line: 2 mm inside a standard body's 340.
const POST_A: &str = "[-2000, 388, 50, 50, 0, 0, 3500]";
/// The same beside `b`'s.
const POST_B: &str = "[6000, 388, 50, 50, 0, 0, 3500]";
/// A wall across `b`'s middle.
const WALL_B: &str = "[6000, 0, 100, 600, 0, 0, 3500]";

#[test]
fn a_floors_only_way_is_kept_though_a_body_has_no_room_on_it() {
    let mut t = loft();
    assert_eq!(ways(std::slice::from_ref(&t), Size::Standard)["a"], "open");
    t.solids = vec![POST_A];
    assert_eq!(ways(std::slice::from_ref(&t), Size::Standard)["a"], "kept");
    // A small body has room beside the post: nothing to keep.
    assert_eq!(ways(&[t], Size::Small)["a"], "open");
}

#[test]
fn a_floor_with_another_way_keeps_no_refused_one() {
    let mut t = loft();
    t.ways.push(right());
    t.solids = vec![POST_A];
    assert_eq!(
        ways(&[t], Size::Standard),
        BTreeMap::from([("a", "link-no-room"), ("b", "open")])
    );
}

#[test]
fn of_two_refused_ways_the_one_reached_least_far_into_is_kept_whichever_comes_first() {
    for first in [false, true] {
        let mut t = loft();
        t.ways.push(right());
        t.solids = vec![POST_A, WALL_B];
        if first {
            t.ways.reverse();
        }
        assert_eq!(
            ways(&[t], Size::Standard),
            BTreeMap::from([("a", "kept"), ("b", "link-no-room")])
        );
    }
}

#[test]
fn of_two_as_far_the_one_of_the_least_id_is_kept() {
    let mut t = loft();
    t.ways.push(right());
    t.solids = vec![POST_A, POST_B];
    let im = yard(std::slice::from_ref(&t));
    let (_, bs) = read(&im, Size::Standard, true);
    let b = bs.iter().find(|b| b.thing == im.nodes["loft"]).unwrap();
    let flights = || b.links.iter().filter(|l| l.kind == Kind::Stairs);
    let kept: Vec<&Link> = flights().filter(|l| l.kept.is_some()).collect();
    assert_eq!(kept.len(), 1, "one of the two");
    assert_eq!(kept[0].id, flights().map(|l| l.id).min().unwrap());
    let listed = kept_ways(&bs);
    assert_eq!(listed.len(), 1);
    assert_eq!((listed[0].link, listed[0].reaches), (kept[0].id, 2_000));
    assert!(listed[0].to_string().starts_with(KEPT), "{}", listed[0]);
    assert_eq!(ways(&[t], Size::Standard).len(), 2);
}

#[test]
fn a_way_too_narrow_for_the_body_does_not_count_as_another() {
    // 640 mm: a standard body needs 680, a small one 520.
    let mut t = loft();
    t.ways.push(Way {
        width: 640,
        ..right()
    });
    // 238 mm from the line: in a small body's way too.
    t.solids = vec!["[-2000, 288, 50, 50, 0, 0, 3500]"];
    assert_eq!(ways(std::slice::from_ref(&t), Size::Standard)["a"], "kept");
    assert_eq!(ways(&[t], Size::Small)["a"], "link-no-room");
}

#[test]
fn a_part_of_a_floor_shut_off_by_a_wall_keeps_its_own_way() {
    let mut t = loft();
    t.ways.push(right());
    t.solids = vec![POST_A, "[2000, 0, 50, 1500, 0, 3000, 5500]"];
    assert_eq!(
        ways(&[t], Size::Standard),
        BTreeMap::from([("a", "kept"), ("b", "open")])
    );
}

/// Three storeys over the ground, one flight to each, a post beside every one.
fn tower() -> Thing {
    let storey = |l: i64| (l, 3000 * l, [0, 4000], [-1500, 1500]);
    let mut second = stairs("second", [1, 2], [[500, -900], [3500, -900]], [3000, 6000]);
    let mut third = stairs("third", [2, 3], [[3500, 900], [500, 900]], [6000, 9000]);
    (second.width, third.width) = (800, 800);
    Thing {
        name: "tower",
        floors: vec![storey(1), storey(2), storey(3)],
        ways: vec![
            stairs("first", [0, 1], [[-4000, 0], [0, 0]], [0, 3000]),
            second,
            third,
        ],
        solids: vec![
            POST_A,
            "[2000, -512, 50, 50, 0, 3000, 6500]",
            "[2000, 512, 50, 50, 0, 6000, 9500]",
        ],
        ..Thing::default()
    }
}

#[test]
fn a_tower_keeps_one_way_a_floor_and_no_more() {
    assert_eq!(
        ways(&[tower()], Size::Standard),
        BTreeMap::from([("first", "kept"), ("second", "kept"), ("third", "kept")])
    );
    // A clear flight up to the second storey: of the two refused flights to and from the first, one is kept.
    let mut t = tower();
    let out = stairs("outside", [0, 2], [[12000, 0], [4000, 0]], [0, 6000]);
    t.ways.push(out);
    let read = ways(&[t], Size::Standard);
    assert_eq!((read["outside"], read["third"]), ("open", "kept"));
    let mut two = [read["first"], read["second"]];
    two.sort();
    assert_eq!(two, ["kept", "link-no-room"]);
}

#[test]
fn a_loft_whose_only_ladder_has_no_room_keeps_it() {
    let ladder = Way {
        name: "ladder",
        kind: "ladder",
        levels: [0, 1],
        path: vec![[-500, 0], [-500, 0], [0, 0]],
        width: 600,
        y: [0, 3000],
    };
    let mut t = Thing {
        ways: vec![ladder],
        ..loft()
    };
    t.solids = vec!["[-500, 388, 50, 50, 0, 0, 2500]"];
    assert_eq!(
        ways(std::slice::from_ref(&t), Size::Standard)["ladder"],
        "kept"
    );
    t.ways.push(right());
    assert_eq!(ways(&[t], Size::Standard)["ladder"], "link-no-room");
}

/// A house whose flight `up` leads from its floor, 3 m up, to no floor of its own: it lands on the roof of the one
/// beside it, 6 m up. A post stands beside the house's own flight from the ground and one beside `up`.
fn house_and_roof() -> [Thing; 2] {
    let mut house = Thing {
        name: "house",
        ..loft()
    };
    let up = stairs("up", [1, 2], [[1000, 0], [4000, 0]], [3000, 6000]);
    house.ways.push(up);
    house.solids = vec![POST_A, POST_UP];
    let roof = Thing {
        name: "roof",
        at: [4000, 0],
        floors: vec![(1, 6000, [0, 4000], [-1500, 1500])],
        ..Thing::default()
    };
    [house, roof]
}

/// A post beside the middle of [`house_and_roof`]'s `up`.
const POST_UP: &str = "[2500, 388, 50, 50, 0, 3000, 6500]";

#[test]
fn a_floor_reached_only_over_a_neighbours_is_never_cut_off() {
    let [house, roof] = house_and_roof();
    for things in [[house.clone(), roof.clone()], [roof.clone(), house.clone()]] {
        assert_eq!(
            ways(&things, Size::Standard),
            BTreeMap::from([("a", "kept"), ("up", "kept")])
        );
    }
    // The rule's stated price: the house does not see that the roof has a flight of its own, and keeps `up`.
    let mut own = roof;
    let b = stairs("b", [0, 1], [[12000, 0], [4000, 0]], [0, 6000]);
    own.ways.push(b);
    let both = [house, own];
    assert_eq!(
        ways(&both, Size::Standard),
        BTreeMap::from([("a", "kept"), ("b", "open"), ("up", "kept")])
    );
    // One of the two is one too many: the control of the count the exported worlds are held to below.
    let (room, bs) = read(&yard(&both), Size::Standard, true);
    let kept = kept_ways(&bs);
    let afar = seen_from_afar(room, &bs, &kept);
    assert_eq!((kept.len(), afar.len()), (2, 1));
}

/// A god's edit as it commits: `node`'s solids set to `rows` (`[x, z, half x, half z, yaw, y0, y1]`, none negative).
fn set_solids(t: &Town, node: Id, rows: &[[u64; 7]]) -> Part {
    let row = |r: &[u64; 7]| {
        let own = r.iter().chain(&[5, 0]);
        Value::Array(own.map(|&v| Value::Uint(v)).collect())
    };
    let e = Effect {
        envelope: Envelope {
            sequence: t.doors.next,
            at: 0,
            cause: Cause::Intent(id(9_000)),
            actor: Actor::Creator(id(9_001)),
            audience: Audience::Everyone,
            node,
        },
        body: EffectBody::Changes(vec![ChangeRec {
            change: Change::Set {
                node,
                field: F_SOLIDS,
                to: Value::Array(rows.iter().map(row).collect()),
                by: None,
            },
            rest: Rest::new(),
        }]),
        events: None,
        rest: Rest::new(),
    };
    let bytes = encode(&Value::Map(BTreeMap::from([
        (1, Value::Bytes(t.doors.header.hash().to_bytes())),
        (2, Value::Array(vec![e.to_value()])),
    ])))
    .unwrap();
    Part::read(&bytes).unwrap()
}

/// Commits `part` as an edit of a running world does: rebuilt off the clock, then installed.
fn edit(t: &mut Town, part: &Part) {
    let (base, header) = (t.tree.frozen(), t.doors.header.clone());
    let (versions, basis, ground) = (t.versions.clone(), t.basis(), t.ground);
    let rebuilt =
        Town::rebuild(base, &header, ground, &versions, &basis, part).expect("the rebuild");
    t.install(rebuilt, part)
        .unwrap_or_else(|e| panic!("install refused: {}: {}", e.name, e.detail));
}

/// Every crossing of a town as it stands: whose, how it is read, its ends and its line.
fn crossings(t: &Town) -> BTreeMap<(Id, Id), String> {
    let of = |b: &Building| {
        let told = |l: &Link| format!("{} {:?} {:?} {:?}", told(l), l.kept, l.ends, l.line);
        let each = b.links.iter().map(|l| ((b.thing, l.id), told(l)));
        each.collect::<Vec<_>>()
    };
    t.buildings.iter().flat_map(of).collect()
}

/// An edited town reads every crossing as one started from the same tree does (a restart), whichever of two joined
/// buildings is edited, in either order; and the roof is reached from the ground throughout.
#[test]
fn an_edited_town_keeps_what_one_started_anew_keeps() {
    let [mut house, roof] = house_and_roof();
    house.solids.clear();
    // Each edit: whose solids, what they become, and how many crossings are kept then. The house's post beside `up`,
    // a chest on the roof, the post gone, both back, the chest gone.
    let post = [2500, 388, 50, 50, 0, 3000, 6500];
    let chest = [2000, 1000, 200, 200, 0, 6000, 6800];
    let edits: [(&str, &[[u64; 7]], usize); 5] = [
        ("house", &[post], 1),
        ("roof", &[chest], 1),
        ("house", &[], 0),
        ("house", &[post], 1),
        ("roof", &[], 1),
    ];
    for things in [[house.clone(), roof.clone()], [roof.clone(), house.clone()]] {
        let im = yard(&things);
        let named = |n: &str| im.nodes[n];
        let (house, roof) = (named("house"), named("roof"));
        let (mut t, _) = common::town_reading(im, b"souls/last-way/1", true);
        assert_eq!(kept_ways(&t.buildings), Vec::new(), "nothing in the way");
        for (n, (whose, rows, kept)) in edits.iter().enumerate() {
            let node = if *whose == "house" { house } else { roof };
            let part = set_solids(&t, node, rows);
            edit(&mut t, &part);
            assert_eq!(kept_ways(&t.buildings).len(), *kept, "after edit {n}");
            let d = &t.doors;
            let doors = Doors::new(d.header.clone(), d.rules.clone(), d.next);
            let anew = Town::new_reading(t.tree.frozen(), t.ground, doors, true).expect("anew");
            assert_eq!(crossings(&t), crossings(&anew), "after edit {n}");
            for t in [&t, &anew] {
                let top = (t.buildings.iter().find(|b| b.thing == roof))
                    .and_then(|b| b.floors.keys().next().copied())
                    .expect("the roof's floor");
                let at = |node: Id, x: i64, y: i64| {
                    let p = Vec3::new(x * 1000, y * 1000, 0);
                    t.map.spot(node, p).expect("a place to stand").piece
                };
                let parts = t.map.parts(ALL);
                let (up, down) = (at(top, 3000, 6000), at(t.ground, -20_000, 0));
                assert_eq!(parts[up as usize], parts[down as usize], "after edit {n}");
            }
        }
    }
}

/// A reading of one building.
type Reader = fn(&Tree, Id, Option<Open>, i64) -> Result<Building, String>;

#[test]
fn read_strictly_every_kept_way_is_refused() {
    // Read alone, with no open ground, a flight up from it has no foot: the flights between a thing's own floors are
    // what is left, and the one that lands on a neighbour's floor waits among the loose ones.
    let [house, _] = house_and_roof();
    for (t, between, loose) in [(tower(), 2, 0), (house, 0, 1)] {
        let im = yard(std::slice::from_ref(&t));
        let read = |f: Reader| {
            let b = f(&im.tree, im.nodes[t.name], None, HUMAN_RADIUS).expect("reads");
            let of = |what: &str| b.links.iter().filter(|l| told(l) == what).count();
            let marked = b.loose.iter().filter(|l| l.kept.is_some()).count();
            [of("kept"), of("link-no-room"), marked]
        };
        assert_eq!(read(Building::read_with_room), [between, 0, loose]);
        assert_eq!(read(Building::read_strictly), [0, between, 0]);
        assert_eq!(read(Building::read_by_ends), [0, 0, 0]);
    }
}

/// Where a kept crossing is, for a reader: its thing's definition and place, the levels it joins, and how far a body
/// reaches into what stands there.
fn row(im: &Import, w: &KeptWay) -> String {
    let node = |id: Id| im.tree.handle(id).and_then(|h| im.tree.node(h));
    let level = |id: Id| match node(id) {
        Some(n) if plain(n.kind().as_str()) == FLOOR => match n.fields().get(&F_LEVEL) {
            Some(Value::Uint(l)) => format!("level {l}"),
            _ => "a floor".into(),
        },
        _ => "the ground".into(),
    };
    let def = match node(w.thing).and_then(|n| n.fields().get(&F_DEF)) {
        Some(Value::Bytes(d)) => String::from_utf8_lossy(d).into_owned(),
        _ => "a thing".into(),
    };
    let ends = w.nodes.map(level);
    format!(
        "{def} at ({}, {}): {:?} {} to {}, {} mm",
        w.at.x / 1000,
        w.at.z / 1000,
        w.kind,
        ends[0],
        ends[1],
        w.reaches / 1000
    )
}

/// The crossings of `kept` that join nothing the rest of the map does not already join: those kept because their
/// building does not see its neighbours. On `map` with every kept crossing taken out, they are put back in the order
/// they were chosen in.
fn seen_from_afar(mut map: Map, bs: &[Building], kept: &[KeptWay]) -> Vec<KeptWay> {
    let mut shut = bs.to_vec();
    for l in shut.iter_mut().flat_map(|b| &mut b.links) {
        if l.kept.take().is_some() {
            l.blocked = Some("link-no-room");
        }
    }
    map.replace_all(&shut, &|_| 0);
    let mut parts = map.parts(ALL);
    let ends: BTreeMap<Id, [Option<u32>; 2]> = (map.links().into_iter())
        .map(|l| (l.id, l.pieces))
        .collect();
    let mut order: Vec<&KeptWay> = kept.iter().collect();
    order.sort_by_key(|w| (w.reaches, w.link));
    let mut out = Vec::new();
    for w in order {
        let [Some(a), Some(b)] = ends[&w.link] else {
            panic!("a kept crossing with no end on the map: {w}");
        };
        let (a, b) = (parts[a as usize], parts[b as usize]);
        if a == b {
            out.push(w.clone());
        }
        parts.iter_mut().filter(|p| **p == a).for_each(|p| *p = b);
    }
    out
}

/// `world` read both ways for each size: nothing is cut off, and what is kept, printed; the counts of it, and of those
/// kept though a neighbour's floor leads there too.
fn kept_in(world: &str, im: &Import) -> Vec<[usize; 2]> {
    let of = |size: Size| {
        let (ends, _) = read(im, size, false);
        let (room, bs) = read(im, size, true);
        let kept = kept_ways(&bs);
        let (a, b) = (ends.parts(ALL), room.parts(ALL));
        let apart = (a.iter().zip(&b)).filter(|(a, b)| a != b).count();
        assert_eq!((a.len(), apart), (b.len(), 0), "{world}, {size:?}: cut off");
        let afar = seen_from_afar(room, &bs, &kept);
        println!(
            "{world}, {size:?}: {} kept, {} of them with another way over a neighbour",
            kept.len(),
            afar.len()
        );
        for w in &kept {
            let more = if afar.contains(w) { " (NEIGHBOUR)" } else { "" };
            println!("  KEPT {world}, {size:?}: {}{more}", row(im, w));
        }
        [kept.len(), afar.len()]
    };
    SIZES.map(of).to_vec()
}

#[test]
fn the_test_world_keeps_every_floor_of_every_size() {
    let w = testworld::generate(1, 0).expect("the test world");
    let im = import_eden::load(&w.text).expect("the test world loads");
    // The medium body reaches 4 mm into what stands by the one ladder.
    assert_eq!(kept_in("the test world", &im), [[0, 0], [0, 0], [1, 0]]);
}

fn exported(file: &str) -> Import {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../.local/import-eden")
        .join(file);
    let text = std::fs::read_to_string(path).expect("export the world's facts first");
    import_eden::load(&text).expect("the world loads")
}

#[test]
#[ignore = "needs Eden's exported facts file"]
fn eden_keeps_every_floor_of_every_size() {
    assert_eq!(
        kept_in("Eden", &exported("eden-2026.facts.json")),
        [[0, 0], [0, 0], [68, 0]]
    );
}

#[test]
#[ignore = "needs the Mars campus's exported facts file"]
fn the_campus_keeps_every_floor_of_every_size() {
    let im = exported("mars-two.facts.json");
    assert_eq!(kept_in("the Mars campus", &im), [[0, 0]; 3]);
}
