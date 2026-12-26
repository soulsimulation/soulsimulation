//! The whole-body room check sees what stands about a crossing that is not its own thing's (#8498,
//! `sim::links::about`): a part beside a flight on the open ground, on another thing's floor or hung over it, at its
//! true height; and it sees it come, go, move and be replaced while the world runs.
//!
//! None of these is a rack: a loft with two flights, a house whose flight lands on the roof of the thing beside it, a
//! stage. The seated deck, its flights and a joist are in `tests/deck_floor.rs`.
//!
//! After every edit each crossing reads as in a town started anew from the same tree ([`Yard::edit`]).

mod common;

use common::yard::{
    POST_A, Thing, Yard, anew, crossings, edit, house_and_roof, loft, moved, moved_all, reached,
    rebuilt, replaced, right, seated, set_solids, stairs, standing, ways, yard,
};
use replica::effects::Part;
use replica::ids::Id;
use replica::kinds::sizes::Size;
use replica::pose::{Pose, Quat};
use sim::walk::town::Town;
use std::collections::BTreeMap;

/// A post's box: beside a flight's line at 328 mm its near face is 278 mm off, 2 mm inside a standard body's 280.
const POST: &str = "[0, 0, 50, 50, 0, 0, 3500]";
/// Out of every way.
const FAR: [i64; 3] = [-2000, 0, 9000];
/// Beside the middle of the loft's `a`.
const BY_A: [i64; 3] = [-2000, 0, 328];

/// A plank's box, 2 m long, and where it lies along the loft's `a`, clear of it: turned a quarter it lies across.
const PLANK: &str = "[0, 0, 1000, 50, 0, 0, 3500]";
const ALONG_A: [i64; 3] = [-2000, 0, 700];

/// `pose` turned by `yaw` degrees.
fn turned(pose: Pose, yaw: i64) -> Pose {
    Pose {
        orientation: Quat::from_yaw_mdeg(yaw * 1000).expect("a turn"),
        ..pose
    }
}

/// A thing with no floor of its own, holding one box.
fn part(name: &'static str, [x, _, z]: [i64; 3], solid: &'static str) -> Thing {
    Thing {
        name,
        at: [x, z],
        solids: vec![solid],
        ..Thing::default()
    }
}

/// The loft with a flight up each side.
fn two_ways() -> Thing {
    let mut t = loft();
    t.ways.push(right());
    t
}

/// `things` in each order that starts with another of them.
fn orders(things: &[Thing]) -> Vec<Vec<Thing>> {
    let turned = |k| {
        let mut t = things.to_vec();
        t.rotate_left(k);
        t
    };
    (0..things.len()).map(turned).collect()
}

#[test]
fn a_part_beside_a_flight_is_in_its_way_whatever_was_set_down_first() {
    let post = part("post", BY_A, POST);
    for things in orders(&[two_ways(), post.clone()]) {
        assert_eq!(
            ways(&things, Size::Standard),
            BTreeMap::from([("a", "link-no-room"), ("b", "open")])
        );
        // A small body has room beside it.
        assert_eq!(ways(&things, Size::Small)["a"], "open");
    }
    // The loft's only flight stays, as its last way (#9126).
    for things in orders(&[loft(), post]) {
        assert_eq!(ways(&things, Size::Standard)["a"], "kept");
    }
}

#[test]
fn a_part_is_met_at_its_true_height() {
    // Across the flight's middle, where its line is 1.5 m up: over a body's head, at its chest, under its feet.
    for (solid, told) in [
        ("[0, 0, 50, 1000, 0, 3700, 3800]", "open"),
        ("[0, 0, 50, 1000, 0, 2600, 2700]", "link-no-room"),
        ("[0, 0, 50, 1000, 0, 0, 1200]", "open"),
    ] {
        let things = [two_ways(), part("beam", [-2000, 0, 0], solid)];
        assert_eq!(ways(&things, Size::Standard)["a"], told, "{solid}");
    }
}

#[test]
fn a_part_taken_away_moved_or_replaced_is_read_afresh() {
    let refused = [("a", "link-no-room"), ("b", "open")];
    let clear = [("a", "open"), ("b", "open")];
    for things in orders(&[two_ways(), part("post", FAR, POST)]) {
        let mut y = Yard::of(&things, b"souls/about/1");
        let (ground, post) = (y.town.ground, y.nodes["post"]);
        let p = moved(&y.town, post, standing(ground, BY_A));
        y.edit(&p, &refused, "moved beside the flight");
        let p = set_solids(&y.town, post, &[[0, 0, 40, 40, 0, 0, 3500]]);
        y.edit(&p, &clear, "a thinner one");
        let p = set_solids(&y.town, post, &[[0, 0, 50, 50, 0, 0, 3500]]);
        y.edit(&p, &refused, "the first again");
        let p = moved(&y.town, post, standing(ground, [-2000, 0, 400]));
        y.edit(&p, &clear, "moved 12 mm off");
        let p = moved(&y.town, post, standing(ground, BY_A));
        y.edit(&p, &refused, "and back");
        // Another in its place in the same commit, and one there no longer.
        let new = |k: u64| Id::new(ground.scope(), 9_000_000 + k).expect("an id");
        let there = standing(ground, BY_A);
        let by: &[[u64; 7]] = &[[0, 0, 60, 60, 0, 0, 3500]];
        let p = replaced(&y.town, post, Some((new(1), there, by)));
        y.edit(&p, &refused, "replaced by a thicker one");
        let by: &[[u64; 7]] = &[[0, 0, 40, 40, 0, 0, 3500]];
        let p = replaced(&y.town, new(1), Some((new(2), there, by)));
        y.edit(&p, &clear, "replaced by a thinner one");
        let p = set_solids(&y.town, new(2), &[[0, 0, 50, 50, 0, 0, 3500]]);
        y.edit(&p, &refused, "which grows");
        let p = replaced(&y.town, new(2), None);
        y.edit(&p, &clear, "taken away");
    }
}

/// A house whose flight `up` lands on the roof beside it, which has a flight of its own, `b`; a beam that hangs in the
/// air and a post, both far off.
fn house_roof_and_parts() -> [Thing; 4] {
    let [mut house, mut roof] = house_and_roof();
    house.solids.clear();
    let b = stairs("b", [0, 1], [[12000, 0], [4000, 0]], [0, 6000]);
    roof.ways.push(b);
    let beam = part("beam", FAR, "[0, 0, 50, 50, 0, 4000, 6500]");
    [house, roof, beam, part("post", [4000, 0, 9000], POST)]
}

/// The way onto a neighbour's floor is decided with everything that leads there: refused while the neighbour has a way
/// of its own, kept with room or not where it is the last.
#[test]
fn a_neighbours_floor_keeps_its_last_way_whichever_is_shut_first() {
    // Beside the middle of `up`, and beside `b` where its line is 1.5 m up.
    let (by_up, by_b) = ([2500, 0, 328], [14000, 0, 328]);
    let mut ends = Vec::new();
    for things in orders(&house_roof_and_parts()) {
        for first in ["beam", "post"] {
            let mut y = Yard::of(&things, b"souls/about/2");
            let ground = y.town.ground;
            let (beam, post, roof) = (y.nodes["beam"], y.nodes["post"], y.nodes["roof"]);
            let up_shut = [("a", "open"), ("b", "open"), ("up", "link-no-room")];
            // The roof's own flight is its last way as the roof is read alone, and so stays.
            let b_kept = [("a", "open"), ("b", "kept"), ("up", "open")];
            let both = [("a", "open"), ("b", "kept"), ("up", "link-no-room")];
            let steps = match first {
                "beam" => [(beam, by_up, &up_shut), (post, by_b, &both)],
                _ => [(post, by_b, &b_kept), (beam, by_up, &both)],
            };
            for (node, at, want) in steps {
                let p = moved(&y.town, node, standing(ground, at));
                y.edit(&p, want, &format!("{first} first"));
                assert!(reached(&y.town, roof, [3000, 6000, 0]), "never cut off");
            }
            ends.push((things[0].name, crossings(&y.town)));
            let p = replaced(&y.town, beam, None);
            y.edit(&p, &b_kept, "the beam gone");
        }
    }
    // Whichever part came first, the same crossings, each with the same line and ends.
    for of in ends.chunks(2) {
        assert_eq!(of[0], of[1]);
    }
}

/// With no flight of its own the roof is reached by `up` alone: kept, though the house and the roof have room and only
/// a third thing is in the way.
#[test]
fn a_flight_onto_a_neighbour_that_is_its_last_way_is_kept() {
    let [house, mut roof, mut beam, _] = house_roof_and_parts();
    roof.ways.clear();
    beam.at = [2500, 328];
    for things in orders(&[house, roof, beam]) {
        let told = ways(&things, Size::Standard);
        assert_eq!(told, BTreeMap::from([("a", "open"), ("up", "kept")]));
    }
}

/// A stage with a flight up each side, and a prop set on it, away from both and then by the top of one.
#[test]
fn a_prop_set_on_a_stage_is_in_the_way_of_the_flight_it_stands_by() {
    let prop = "[0, 0, 50, 50, 0, 0, 500]";
    for things in orders(&[two_ways(), part("prop", FAR, prop)]) {
        let mut y = Yard::of(&things, b"souls/about/3");
        let (stage, prop) = (y.floor("loft"), y.nodes["prop"]);
        let clear = [("a", "open"), ("b", "open")];
        let p = moved(&y.town, prop, standing(stage, [2000, 3000, 1000]));
        y.edit(&p, &clear, "set on the stage");
        let p = moved(&y.town, prop, standing(stage, [100, 3000, 328]));
        let refused = [("a", "link-no-room"), ("b", "open")];
        y.edit(&p, &refused, "by the top of the flight");
        let p = moved(&y.town, prop, standing(stage, [2000, 3000, 1000]));
        y.edit(&p, &clear, "and back");
    }
}

/// What stands on another thing's floor: a low stage beside the loft's flight, joined to nothing, with a prop on it;
/// and a prop on the roof, where the house's flight lands.
#[test]
fn a_prop_on_a_neighbours_floor_is_in_the_way_of_a_flight_past_it() {
    // The prop leans out over the stage's edge.
    let prop = "[0, -572, 50, 50, 0, 0, 1000]";
    let stage = Thing {
        name: "stage",
        at: [-2000, 0],
        floors: vec![(1, 1000, [-1000, 1000], [800, 2400])],
        ..Thing::default()
    };
    let clear = [("a", "open"), ("b", "open")];
    let refused = [("a", "link-no-room"), ("b", "open")];
    for things in orders(&[two_ways(), stage, part("prop", FAR, prop)]) {
        let mut y = Yard::of(&things, b"souls/about/4");
        let (stage, prop) = (y.floor("stage"), y.nodes["prop"]);
        let steps = [
            ([0, 1000, 1900], &clear, "set on the stage"),
            ([0, 1000, 900], &refused, "by the flight"),
            ([0, 1000, 1900], &clear, "and back"),
            ([0, 1000, 900], &refused, "again"),
        ];
        for (at, want, what) in steps {
            let p = moved(&y.town, prop, standing(stage, at));
            y.edit(&p, want, what);
        }
        let p = replaced(&y.town, prop, None);
        y.edit(&p, &clear, "taken off it");
    }
    let prop = "[0, 0, 50, 50, 0, 0, 1000]";
    let [house, roof, ..] = house_roof_and_parts();
    for things in orders(&[house, roof, part("prop", FAR, prop)]) {
        let mut y = Yard::of(&things, b"souls/about/5");
        let (roof, prop) = (y.floor("roof"), y.nodes["prop"]);
        let steps = [
            ([2000, 6000, 1000], "open", "set on the roof"),
            ([100, 6000, 328], "link-no-room", "by the flight's top"),
            ([2000, 6000, 1000], "open", "and back"),
        ];
        for (at, up, what) in steps {
            let p = moved(&y.town, prop, standing(roof, at));
            y.edit(&p, &[("a", "open"), ("b", "open"), ("up", up)], what);
        }
    }
}

/// One part by the flights of more buildings than are read again as one group ([`Yard::edit`] holds that the ground is
/// not built whole for it), a row of posts: all of them read it, as at a start.
#[test]
fn a_part_by_very_many_flights_is_seen_by_all_of_them() {
    let named = |s: String| -> &'static str { s.leak() };
    let at = |k: i64| [-34_000 + 10_000 * (k % 8), -20_000 + 5_000 * (k / 8)];
    let lofts = (0..72).map(|k| Thing {
        name: named(format!("loft-{k}")),
        at: at(k),
        ways: vec![stairs(
            named(format!("a-{k}")),
            [0, 1],
            [[-4000, 0], [0, 0]],
            [0, 3000],
        )],
        ..loft()
    });
    let mut things: Vec<Thing> = lofts.collect();
    // Half a metre off, each post is clear of its flight.
    let posts = (0..72).map(|k| {
        let [x, z] = at(k);
        named(format!("[{}, {}, 50, 50, 0, 0, 3500]", x - 2000, z + 328))
    });
    things.push(Thing {
        name: "posts",
        at: [0, 500],
        solids: posts.collect(),
        ..Thing::default()
    });
    let mut y = Yard::of(&things, b"souls/about/6");
    let (ground, posts) = (y.town.ground, y.nodes["posts"]);
    let names: Vec<&str> = y.ways().into_keys().collect();
    let all = |told| -> Vec<(&str, &str)> { names.iter().map(|n| (*n, told)).collect() };
    let p = moved(&y.town, posts, standing(ground, [0, 0, 0]));
    y.edit(&p, &all("kept"), "moved beside them");
    let p = moved(&y.town, posts, standing(ground, [0, 0, 500]));
    y.edit(&p, &all("open"), "and back");
}

/// A thing spread out on both sides of a flight, far from it (an orchard round a house): moving it reads nothing
/// again, as with the check off.
#[test]
fn a_part_spread_round_a_flight_but_by_none_of_it_reads_it_not_again() {
    let mut round = part("round", [-2000, 0, 0], "[0, -30000, 50, 50, 0, 0, 3500]");
    round.solids.push("[0, 30000, 50, 50, 0, 0, 3500]");
    let read = [false, true].map(|room| {
        let im = yard(&[two_ways(), round.clone()]);
        let (mut t, nodes) = common::town_reading(im, b"souls/about/7", room);
        let p = moved(&t, nodes["round"], standing(t.ground, [-1900, 0, 0]));
        edit(&mut t, &p)
    });
    assert_eq!(read, [Some(0); 2]);
}

/// A thing that is only turned where it lies: a plank along the loft's flight, then across it.
#[test]
fn a_part_turned_where_it_lies_is_read_afresh() {
    for things in orders(&[two_ways(), part("plank", ALONG_A, PLANK)]) {
        let mut y = Yard::of(&things, b"souls/about/8");
        let (ground, plank) = (y.town.ground, y.nodes["plank"]);
        for (yaw, a) in [(90, "link-no-room"), (180, "open"), (270, "link-no-room")] {
            let p = moved(&y.town, plank, turned(standing(ground, ALONG_A), yaw));
            y.edit(&p, &[("a", a), ("b", "open")], &format!("turned to {yaw}"));
        }
    }
}

/// Things that have nothing to do with each other in one commit: a post set by one loft's flight, one taken away from
/// another's, a plank turned across a third's, and a thing far from all.
#[test]
fn unrelated_parts_in_one_batch_are_each_read_afresh() {
    let lofts = [("a-0", -20_000), ("a-1", 0), ("a-2", 20_000)].map(|(way, z)| {
        let mut t = Thing {
            name: ["loft-0", "loft-1", "loft-2"][(z / 20_000 + 1) as usize],
            at: [0, z],
            ..loft()
        };
        t.ways[0].name = way;
        t
    });
    let by = |[x, y, z]: [i64; 3], dz: i64| [x, y, z + dz];
    let mut things = lofts.to_vec();
    things.push(part("set", FAR, POST));
    things.push(part("taken", BY_A, POST));
    things.push(part("plank", by(ALONG_A, 20_000), PLANK));
    things.push(part("far", [30_000, 0, -30_000], POST));
    for things in orders(&things) {
        let mut y = Yard::of(&things, b"souls/about/9");
        let ground = y.town.ground;
        let at =
            |name: &str, at: [i64; 3], yaw: i64| (y.nodes[name], turned(standing(ground, at), yaw));
        let there = [
            at("set", by(BY_A, -20_000), 0),
            at("taken", by(FAR, 3_000), 0),
            at("plank", by(ALONG_A, 20_000), 90),
            at("far", [31_000, 0, -30_000], 0),
        ];
        let back = [
            at("far", [30_000, 0, -30_000], 0),
            at("plank", by(ALONG_A, 20_000), 0),
            at("taken", BY_A, 0),
            at("set", FAR, 0),
        ];
        let p = moved_all(&y.town, &there);
        y.edit(
            &p,
            &[("a-0", "kept"), ("a-1", "open"), ("a-2", "kept")],
            "all at once",
        );
        let p = moved_all(&y.town, &back);
        y.edit(
            &p,
            &[("a-0", "open"), ("a-1", "kept"), ("a-2", "open")],
            "and back",
        );
    }
}

/// What rests on something carried (a cup on a saucer in a hand) is in nobody's way, though the hand is beside the
/// flight: put in, changed there, taken away there. Where its holder is set down it is.
#[test]
fn a_part_on_something_carried_is_in_nobodys_way() {
    let [x, _, z] = FAR;
    let saucer = Thing {
        name: "saucer",
        at: [x, z],
        slots: vec![[0, 0, 0]],
        ..Thing::default()
    };
    let hand = Thing {
        name: "hand",
        at: [BY_A[0], BY_A[2]],
        ..Thing::default()
    };
    let cup = part("cup", [x, 0, z + 3_000], POST);
    for things in orders(&[two_ways(), cup, saucer, hand]) {
        let mut y = Yard::of(&things, b"souls/about/10");
        let ground = y.town.ground;
        let (cup, saucer, hand) = (y.nodes["cup"], y.nodes["saucer"], y.nodes["hand"]);
        // A hand gives no point for what it holds; the saucer has one for the cup.
        let (in_hand, on_saucer) = (seated(hand, 1), seated(saucer, 1));
        let by = standing(ground, BY_A);
        let mut go = |p: &dyn Fn(&Town) -> Part, a: &'static str, what: &str| {
            let p = p(&y.town);
            edit(&mut y.town, &p);
            assert_eq!(
                y.ways(),
                BTreeMap::from([("a", a), ("b", "open")]),
                "{what}"
            );
            assert_eq!(crossings(&y.town), crossings(&anew(&y.town)), "{what}");
        };
        go(
            &|t| moved(t, saucer, in_hand),
            "open",
            "the saucer taken up",
        );
        go(&|t| moved(t, cup, on_saucer), "open", "the cup put on it");
        let thick = [[0, 0, 60, 60, 0, 0, 3500]];
        go(&|t| set_solids(t, cup, &thick), "open", "which grows there");
        go(
            &|t| moved(t, cup, by),
            "link-no-room",
            "taken off and set down",
        );
        go(&|t| moved(t, cup, on_saucer), "open", "and put on it again");
        go(
            &|t| moved(t, saucer, by),
            "link-no-room",
            "set down with it",
        );
        go(&|t| moved(t, saucer, in_hand), "open", "taken up with it");
        go(&|t| replaced(t, cup, None), "open", "gone from it");
    }
}

/// A deck that more things' flights land on than are read again as one: the whole ground is built for a thing set on
/// it and moved there, and the rebuild says why. With a few flights it is not.
#[test]
fn a_whole_build_for_a_deck_very_many_flights_land_on_says_why() {
    // Each flight's thing stands beside the deck, half on either side, with a floor of its own out of the way.
    let flight = |k: i64| {
        let (side, z) = (k % 2, -26_000 + 1500 * (k / 2));
        let (foot, top, own) = match side {
            0 => (-4000, 0, [-9000, -8000]),
            _ => (12_000, 8000, [16_000, 17_000]),
        };
        let name: &'static str = format!("up-{k}").leak();
        Thing {
            name,
            at: [0, z],
            floors: vec![(1, 1000, own, [-500, 500])],
            ways: vec![stairs(name, [0, 2], [[foot, 0], [top, 0]], [0, 3000])],
            ..Thing::default()
        }
    };
    let deck = Thing {
        name: "deck",
        floors: vec![(1, 3000, [0, 8000], [-28_000, 28_000])],
        ..Thing::default()
    };
    let many = Some("buildings that share steps with more than 64 others");
    for (flights, why) in [(70, many), (10, None)] {
        let mut things: Vec<Thing> = (0..flights).map(flight).collect();
        things.push(deck.clone());
        let block = "[0, 0, 200, 200, 0, 0, 500]";
        things.push(part("box", [30_000, 0, 30_000], block));
        for room in [false, true] {
            let im = yard(&things);
            let (mut t, nodes) = common::town_reading(im, b"souls/about/11", room);
            let of = t.buildings.iter().find(|b| b.thing == nodes["deck"]);
            let floor = *of.expect("read").floors.keys().next().expect("a floor");
            for at in [[4000, 3000, 0], [3900, 3000, 0]] {
                let p = moved(&t, nodes["box"], standing(floor, at));
                let r = rebuilt(&t, &p);
                assert_eq!((r.whole(), r.why), (why.is_some(), why), "{flights} {room}");
                t.install(r, &p)
                    .unwrap_or_else(|e| panic!("install refused: {}: {}", e.name, e.detail));
            }
        }
    }
}

/// The control of [`POST`]: the same post as the loft's own box is refused the same (`tests/last_way.rs`).
#[test]
fn a_part_reads_as_the_things_own_box_does() {
    let mut own = two_ways();
    own.solids = vec![POST_A];
    let beside = [two_ways(), part("post", BY_A, POST)];
    for size in [Size::Small, Size::Standard, Size::Medium] {
        assert_eq!(ways(std::slice::from_ref(&own), size), ways(&beside, size));
    }
}
