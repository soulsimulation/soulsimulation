//! A floor's last way stays open (#9126, `sim::links::last_way`): read with the whole-body room check, a building keeps
//! offering a crossing with no room when, without it, floors its crossings' ends join would come apart. The one a body
//! reaches least far into what stands on it is kept, then the least id; it is marked and listed.
//!
//! - **By case.** A loft, a tower, a floor in two parts, a ladder, a way too narrow to count, a floor reached only from
//!   a neighbour's, by hand-made things on open ground.
//! - **Nothing is ever cut off.** On the test world, and on Eden and the Mars campus as exported, every piece of every
//!   floor and of the open ground is in the same part of the route map read with room as read by its crossings' ends,
//!   for a small, a standard and a medium body, one that swims and one that only walks. What is kept is printed and held to a list.
//! - **The refusal itself is unchanged.** Read strictly (`Building::read_strictly`) every one of these crossings is
//!   `link-no-room`, as it was before.
//!
//! The two worlds need their exported facts: `cargo test -p sim --release --test last_way -- --ignored --nocapture`.

mod common;

use common::yard::{
    POST_A, POST_B, Thing, Way, anew, crossings, edit, house_and_roof, loft, moved, reached, read,
    right, set_solids, stairs, standing, told, ways, yard,
};
use import_eden::{F_DEF, F_LEVEL, FLOOR, Import};
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::sizes::Size;
use replica::tree::Tree;
use replica::world_model::{plain, show};
use sim::edit::safety::{Known, Who, guard_on};
use sim::ground::HUMAN_RADIUS;
use sim::links::last_way::{KEPT, KeptWay, kept_ways};
use sim::links::{Building, Kind, Link, Open};
use sim::routes::{ALL, HANDS, Map};
use sim::walk::water::WALKER;
use std::collections::BTreeMap;

const SIZES: [Size; 3] = [Size::Small, Size::Standard, Size::Medium];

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
    // 198 mm from the line: in a small body's way too.
    t.solids = vec!["[-2000, 248, 50, 50, 0, 0, 3500]"];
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
            "[2000, -572, 50, 50, 0, 3000, 6500]",
            "[2000, 572, 50, 50, 0, 6000, 9500]",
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
    t.solids = vec!["[-500, 328, 50, 50, 0, 0, 2500]"];
    assert_eq!(
        ways(std::slice::from_ref(&t), Size::Standard)["ladder"],
        "kept"
    );
    t.ways.push(right());
    assert_eq!(ways(&[t], Size::Standard)["ladder"], "link-no-room");
}

#[test]
fn a_floor_reached_only_over_a_neighbours_is_never_cut_off() {
    let [house, roof] = house_and_roof();
    for things in [[house.clone(), roof.clone()], [roof.clone(), house.clone()]] {
        assert_eq!(
            ways(&things, Size::Standard),
            BTreeMap::from([("a", "kept"), ("up", "kept")])
        );
    }
    // The roof has a flight of its own: seen where `up` is joined to it (#8498), so `up` is refused.
    let mut own = roof;
    let b = stairs("b", [0, 1], [[12000, 0], [4000, 0]], [0, 6000]);
    own.ways.push(b);
    for things in [[house.clone(), own.clone()], [own, house]] {
        assert_eq!(
            ways(&things, Size::Standard),
            BTreeMap::from([("a", "kept"), ("b", "open"), ("up", "link-no-room")])
        );
    }
}

/// The rule's stated price: a house does not see that its floor has a way over its neighbour's, and keeps its own
/// flight with no room. It is one too many: the control of the count the exported worlds are held to below.
#[test]
fn a_floor_whose_other_way_leads_over_a_neighbours_keeps_its_own() {
    let [mut house, mut roof] = house_and_roof();
    house.solids = vec![POST_A];
    let b = stairs("b", [0, 1], [[12000, 0], [4000, 0]], [0, 6000]);
    roof.ways.push(b);
    let both = [house, roof];
    assert_eq!(
        ways(&both, Size::Standard),
        BTreeMap::from([("a", "kept"), ("b", "open"), ("up", "open")])
    );
    let (room, bs) = read(&yard(&both), Size::Standard, true);
    let kept = kept_ways(&bs);
    let [afar, nowhere] = seen_from_afar(room, &bs, &kept);
    assert_eq!((kept.len(), afar.len(), nowhere.len()), (1, 1, 0));
}

/// An edited town reads every crossing as one started from the same tree does (a restart), whichever of two joined
/// buildings is edited, in either order; and the roof is reached from the ground throughout.
#[test]
fn an_edited_town_keeps_what_one_started_anew_keeps() {
    let [mut house, roof] = house_and_roof();
    house.solids.clear();
    // Each edit: whose solids, what they become, and how many crossings are kept then. The house's post beside `up`,
    // a chest on the roof, the post gone, both back, the chest gone.
    let post = [2500, 328, 50, 50, 0, 3000, 6500];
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
            let anew = anew(&t);
            assert_eq!(crossings(&t), crossings(&anew), "after edit {n}");
            for t in [&t, &anew] {
                assert!(reached(t, roof, [3000, 6000, 0]), "after edit {n}");
            }
        }
    }
}

/// An edit may not count on a way that stays offered only because it is the last (#9127). A sheet stood across a loft's
/// one flight cuts off a Soul up there and buries one on the flight, though the crossing is offered after it; so does
/// one across the second of two flights when a post stands beside the first already. With the first clear, only the
/// Soul on the second is in the way. An edit elsewhere is judged as before, though the last way was kept already.
#[test]
fn an_edit_that_shuts_a_floors_last_way_is_refused_for_a_soul_up_there() {
    let sheet = Thing {
        name: "sheet",
        at: [20_000, 0],
        solids: vec!["[0, 0, 100, 600, 0, 0, 3500]"],
        ..Thing::default()
    };
    let lofts = |ways: Vec<Way>, solids: Vec<&'static str>| Thing {
        ways,
        solids,
        ..loft()
    };
    let left = || loft().ways.remove(0);
    let (cut, bury) = (Some("edit.would-cut-off"), Some("edit.would-bury"));
    let across = [6000, 0, 0];
    for (what, loft, to, want) in [
        (
            "the one flight",
            lofts(vec![right()], vec![]),
            across,
            [cut, bury],
        ),
        (
            "the second, a post by the first",
            lofts(vec![left(), right()], vec![POST_A]),
            across,
            [cut, bury],
        ),
        (
            "the second, the first clear",
            lofts(vec![left(), right()], vec![]),
            across,
            [None, bury],
        ),
        (
            "elsewhere, the last way kept already",
            lofts(vec![left()], vec![POST_A]),
            [20_000, 0, 10_000],
            [None, None],
        ),
    ] {
        let im = yard(&[loft, sheet.clone()]);
        let (loft, sheet) = (im.nodes["loft"], im.nodes["sheet"]);
        let (t, _) = common::town_reading(im, b"souls/last-way/2", true);
        let b = t.buildings.iter().find(|b| b.thing == loft).unwrap();
        let floor = *b.floors.keys().next().unwrap();
        // The flight furthest right: the second, or the only one.
        let flights = b
            .links
            .iter()
            .filter(|l| l.kind == Kind::Stairs && !l.line.is_empty());
        let on = flights.max_by_key(|l| l.line[0].x).unwrap();
        let who = |pose, crossing| Who {
            soul: loft,
            body: loft,
            pose,
            has: ALL,
            crossing,
            rise: None,
            held_at: None,
        };
        let above = who(standing(floor, [2000, 0, -1000]), None);
        let climbing = who(standing(t.ground, [6000, 1500, 0]), Some(on.id));
        let below = who(standing(t.ground, [0, 0, 20_000]), None);
        let part = moved(&t, sheet, standing(t.ground, to));
        let (tree, known) = (t.tree.frozen(), Known::of(&t));
        let guard = guard_on(&tree, &t.doors.header, &part, &known).expect("judged");
        // One cut off is told what stands in its way.
        if let [u] = guard.judge(std::slice::from_ref(&above)).as_slice() {
            assert_eq!(u.in_way, Some(sheet), "{what}");
            let said = format!("{} would stand in the only way out for Soul", show(sheet));
            assert!(u.text().starts_with(&said), "{what}: {}", u.text());
        }
        let judged = |w: Who| {
            let u = guard.judge(&[w]).pop()?;
            assert_eq!(u.in_way.is_some(), Some(u.name) == cut, "{what}: {u:?}");
            Some(u.name)
        };
        assert_eq!([above, climbing].map(judged), want, "{what}");
        assert_eq!(judged(below), None, "{what}: a Soul on the ground");
    }
}

/// What counts is how much stood on the way to a floor before the change, whichever flight it was (#9127). A flight kept
/// already and made worse cuts off a Soul up there, and so does one that takes over from a better. One that takes over
/// from a worse does not: the edit only helped.
#[test]
fn a_last_way_is_shut_only_where_the_way_to_its_floor_gets_worse() {
    // Beside the left flight a post reaches 100 mm into a body. The post beside the right one is a thing of its own:
    // 200 mm, 50 mm, or in the middle of it.
    let left = "[-2000, 230, 50, 50, 0, 0, 3500]";
    let (deep, slight, middle) = ([6000, 0, 130], [6000, 0, 280], [6000, 0, 0]);
    let cut = Some("edit.would-cut-off");
    for (what, both, from, to, now, want) in [
        (
            "less on it than the other's",
            true,
            deep,
            slight,
            "right",
            None,
        ),
        (
            "back, so the other takes over",
            true,
            slight,
            deep,
            "left",
            cut,
        ),
        (
            "the only one, less on it",
            false,
            deep,
            slight,
            "right",
            None,
        ),
        (
            "the only one, more on it",
            false,
            slight,
            deep,
            "right",
            cut,
        ),
        (
            "the only one, a post in it",
            false,
            slight,
            middle,
            "right",
            cut,
        ),
    ] {
        let post = Thing {
            name: "post",
            at: [from[0], from[2]],
            solids: vec!["[0, 0, 50, 50, 0, 0, 3500]"],
            ..Thing::default()
        };
        let mut l = loft();
        (l.solids, l.ways) = match both {
            true => (vec![left], vec![l.ways.remove(0), right()]),
            false => (vec![], vec![right()]),
        };
        let im = yard(&[l, post]);
        let (loft, post) = (im.nodes["loft"], im.nodes["post"]);
        let (mut t, _) = common::town_reading(im, b"souls/last-way/3", true);
        let b = t.buildings.iter().find(|b| b.thing == loft).unwrap();
        let above = Who {
            soul: loft,
            body: loft,
            pose: standing(*b.floors.keys().next().unwrap(), [2000, 0, -1000]),
            has: ALL,
            crossing: None,
            rise: None,
            held_at: None,
        };
        let part = moved(&t, post, standing(t.ground, to));
        let (tree, known) = (t.tree.frozen(), Known::of(&t));
        let guard = guard_on(&tree, &t.doors.header, &part, &known).expect("judged");
        let judged = guard.judge(&[above]).pop();
        drop(known);
        assert_eq!(judged.as_ref().map(|u| u.name), want, "{what}");
        let by = judged.and_then(|u| u.in_way);
        assert_eq!(by, want.map(|_| post), "{what}: what is in the way");
        // The flight kept once the edit is in is the one the case means.
        edit(&mut t, &part);
        let b = t.buildings.iter().find(|b| b.thing == loft).unwrap();
        let kept: Vec<_> = (b.links.iter().filter(|l| l.kept.is_some()))
            .map(|l| if l.line[0].x > 0 { "right" } else { "left" })
            .collect();
        assert_eq!(kept, [now], "{what}");
    }
}

/// A house keeps its own flight, a post beside it, though a clear way leads to its floor over its neighbour's roof
/// (`a_floor_whose_other_way_leads_over_a_neighbours_keeps_its_own`). An edit that touches neither shuts nobody off and
/// buries nobody on that flight (#9127). One across the flight is in the way of who is on it. One that takes the
/// neighbour's way, or leaves less than room on it, cuts off who is upstairs, and not who is on the flight, whose foot
/// still leads out. One that stands something beside the flight, no deeper in a body's way than the post, leaves it
/// open, and buries who is just there. Where the neighbour's way is a ladder, the flight is all there is for one who does not climb.
#[test]
fn a_last_way_nothing_touched_stays_open_where_a_neighbours_floor_leads_too() {
    let (cut, bury) = (Some("edit.would-cut-off"), Some("edit.would-bury"));
    let sheet = "[0, 0, 100, 600, 0, 0, 5000]";
    // 1 mm in a body's way beside the neighbour's flight: less than the 2 mm beside the house's own.
    let post = "[0, 329, 50, 50, 0, 0, 5000]";
    let as_deep = "[0, -328, 50, 50, 0, 0, 5000]";
    let elsewhere = [20_000, 0, 14_000];
    let flight = || stairs("b", [0, 1], [[12000, 0], [4000, 0]], [0, 6000]);
    let ladder = || Way {
        name: "b",
        kind: "ladder",
        levels: [0, 1],
        path: vec![[4500, 0], [4500, 0], [4000, 0]],
        width: 600,
        y: [0, 6000],
    };
    for (what, b, has, solid, to, kept, want) in [
        (
            "elsewhere",
            flight(),
            ALL,
            sheet,
            elsewhere,
            1,
            [None, None],
        ),
        (
            "elsewhere, the neighbour's way a ladder",
            ladder(),
            HANDS,
            sheet,
            elsewhere,
            1,
            [None, None],
        ),
        (
            "across the flight itself",
            flight(),
            ALL,
            sheet,
            [-2000, 0, 0],
            1,
            [None, bury],
        ),
        // As deep in a body's way as the post that is there, on the other side: beside who is on the flight, and past.
        (
            "beside who is on the flight, no deeper than what is there",
            flight(),
            ALL,
            as_deep,
            [-2000, 0, 0],
            1,
            [None, bury],
        ),
        (
            "further down the flight, no deeper than what is there",
            flight(),
            ALL,
            as_deep,
            [-3500, 0, 0],
            1,
            [None, None],
        ),
        (
            "across the neighbour's flight",
            flight(),
            ALL,
            sheet,
            [12_000, 0, 0],
            2,
            [cut, None],
        ),
        (
            "beside the neighbour's flight",
            flight(),
            ALL,
            post,
            [12_000, 0, 0],
            2,
            [cut, None],
        ),
    ] {
        let [mut house, mut roof] = house_and_roof();
        house.solids = vec![POST_A];
        roof.ways.push(b);
        let thing = Thing {
            name: "thing",
            at: [20_000, 10_000],
            solids: vec![solid],
            ..Thing::default()
        };
        let im = yard(&[house, roof, thing]);
        let (house, thing) = (im.nodes["house"], im.nodes["thing"]);
        let (mut t, _) = common::town_reading(im, b"souls/last-way/4", true);
        assert_eq!(kept_ways(&t.buildings).len(), 1, "{what}: the house's own");
        let b = t.buildings.iter().find(|b| b.thing == house).unwrap();
        let floor = *b.floors.keys().next().unwrap();
        let flights = (b.links.iter()).filter(|l| l.kind == Kind::Stairs && !l.line.is_empty());
        let on = flights.min_by_key(|l| l.line[0].x).unwrap();
        assert!(on.kept.is_some(), "{what}: the house's own flight");
        let who = |pose, crossing| Who {
            soul: house,
            body: house,
            pose,
            has,
            crossing,
            rise: None,
            held_at: None,
        };
        let above = who(standing(floor, [2000, 0, -1000]), None);
        let climbing = who(standing(t.ground, [-2000, 1500, 0]), Some(on.id));
        let part = moved(&t, thing, standing(t.ground, to));
        let (tree, known) = (t.tree.frozen(), Known::of(&t));
        let guard = guard_on(&tree, &t.doors.header, &part, &known).expect("judged");
        let judged = |w: Who| {
            let u = guard.judge(&[w]).pop()?;
            let by = (Some(u.name) == cut).then_some(thing);
            assert_eq!(u.in_way, by, "{what}: what is in the way");
            Some(u.name)
        };
        assert_eq!([above, climbing].map(judged), want, "{what}");
        drop(known);
        edit(&mut t, &part);
        assert_eq!(kept_ways(&t.buildings).len(), kept, "{what}: kept after it");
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
/// they were chosen in. And those with an end on no piece of the map: nobody takes them, kept or not.
fn seen_from_afar(mut map: Map, bs: &[Building], kept: &[KeptWay]) -> [Vec<KeptWay>; 2] {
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
    let [mut out, mut nowhere] = [Vec::new(), Vec::new()];
    for w in order {
        let [Some(a), Some(b)] = ends[&w.link] else {
            nowhere.push(w.clone());
            continue;
        };
        let (a, b) = (parts[a as usize], parts[b as usize]);
        if a == b {
            out.push(w.clone());
        }
        parts.iter_mut().filter(|p| **p == a).for_each(|p| *p = b);
    }
    [out, nowhere]
}

/// `world` read both ways for each size: nothing is cut off, and what is kept, printed; the counts of it, of those kept
/// though a neighbour's floor leads there too, and of those that join nothing on the map.
fn kept_in(world: &str, im: &Import) -> Vec<[usize; 3]> {
    let of = |size: Size| {
        let (ends, _) = read(im, size, false);
        let (room, bs) = read(im, size, true);
        let kept = kept_ways(&bs);
        for has in [ALL, WALKER] {
            let (a, b) = (ends.parts(has), room.parts(has));
            let apart = (a.iter().zip(&b)).filter(|(a, b)| a != b).count();
            assert_eq!((a.len(), apart), (b.len(), 0), "{world}, {size:?}: cut off");
        }
        let [afar, nowhere] = seen_from_afar(room, &bs, &kept);
        println!(
            "{world}, {size:?}: {} kept, {} of them with another way over a neighbour, {} that join nothing",
            kept.len(),
            afar.len(),
            nowhere.len()
        );
        for w in &kept {
            let more = match (afar.contains(w), nowhere.contains(w)) {
                (true, _) => " (NEIGHBOUR)",
                (_, true) => " (NOWHERE)",
                _ => "",
            };
            println!("  KEPT {world}, {size:?}: {}{more}", row(im, w));
        }
        [kept.len(), afar.len(), nowhere.len()]
    };
    SIZES.map(of).to_vec()
}

#[test]
fn the_test_world_keeps_every_floor_of_every_size() {
    let w = testworld::generate(1, 0).expect("the test world");
    let im = import_eden::load(&w.text).expect("the test world loads");
    assert_eq!(kept_in("the test world", &im), [[0; 3]; 3]);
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
    // One bridge meets its neighbour at a step with no room beside it: kept for all three sizes, a medium one too
    // since the bridges' ends let it on (#9447).
    assert_eq!(
        kept_in("Eden", &exported("eden-2026.facts.json")),
        [[1, 1, 0], [1, 1, 0], [5, 1, 0]]
    );
}

#[test]
#[ignore = "needs the Mars campus's exported facts file"]
fn the_campus_keeps_every_floor_of_every_size() {
    let im = exported("mars-two.facts.json");
    assert_eq!(
        kept_in("the Mars campus", &im),
        [[1, 0, 0], [2, 0, 1], [2, 0, 1]]
    );
}
