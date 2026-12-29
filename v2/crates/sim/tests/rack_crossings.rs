//! The ways up a rack under the whole-body room check (#9128): the ladder on each face of its frames, the edge of the
//! deck it lands on and the steps between the deck's sheets, on a bay of 13 places and a row of two, each built part by
//! part while the world runs, from the entries a world serves.
//!
//! What was feared of the check (#8412) and what it says:
//! - **A deck's thin edge** is in nobody's way: a face's rungs are climbed to the height of the floor they land on
//!   before the step across (`sim::links::floor_joins`).
//! - **The ladder on a frame's outer face** is offered. The check does not hold it against its own frame's boxes: a
//!   frame holds no floor to stand on, and a thing's own boxes are read with its floors. It would meet them: the frame
//!   goes on up beside the deck, and the step across leads through it ([`THROUGH`]).
//! - **A ladder inside a bay** leads up through the sheet over it, and is refused. No deck is reached by it alone. A
//!   large body has no ground to stand on at its foot, under the deck: a crossing that joins nothing stays marked as
//!   kept (#9126), and nobody can take it.
//!
//! The case that is no rack is the ladder up to a loft beside a wall.

mod common;

use common::yard::{
    POST_A, POST_UP, Thing, Way, anew, change, crossings, edit, house_and_roof, loft, moved,
    part_of, reached, read, read_in, right, seated, standing, told, ways, yard,
};
use import_eden::F_SOLIDS;
use replica::effects::Change;
use replica::ids::Id;
use replica::kinds::sizes::Size;
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::rules::json::{Value as Json, parse};
use sim::ground::scene::{solids_for_entry, solids_under};
use sim::host::Runner;
use sim::links::last_way::{UNHELD, kept_ways, own_ways};
use sim::links::{Building, Kind, Link, swept};
use sim::walk::town::Town;
use std::collections::{BTreeMap, BTreeSet};

macro_rules! entry {
    ($name:literal) => {
        (
            $name,
            include_str!(concat!(
                "../../../../content/kinds/construction/",
                $name,
                ".json"
            )),
        )
    };
}

/// The parts, in the order they are built: frames, beams, joists, sheets, then the stair.
const PARTS: [(&str, &str); 6] = [
    entry!("rack_upright_12ft"),
    entry!("rack_upright_6m"),
    entry!("deck_beam"),
    entry!("two_by_four"),
    entry!("plywood_sheet"),
    entry!("stair_flight"),
];
const BAY: (&str, &str) = entry!("deck_single");
const ROW: (&str, &str) = entry!("deck_row_2");
const STOREYS: (&str, &str) = entry!("deck_row_2_storey_2");

/// The deck's top, mm.
const DECK: i64 = 2010;
/// How far a standard body reaches past the frame's middle plane on the step from its ladder onto the deck, mm, with
/// the 60 mm of clearance and without: it goes through it.
const THROUGH: [i64; 2] = [357, 297];

/// A place of an assembly: its name, the part it holds and where it is, mm.
#[derive(Clone)]
struct Place {
    name: String,
    part: &'static str,
    at: [i64; 3],
}

fn places(entry: &str) -> Vec<Place> {
    let e = parse(entry).expect("the entry reads");
    let Some(Json::Obj(slots)) = e.get("slots") else {
        panic!("an assembly's places")
    };
    let place = |(name, s): &(String, Json)| {
        let kind = s.get("kinds").and_then(Json::arr).unwrap()[0]
            .str()
            .unwrap();
        let part = PARTS.iter().find(|(p, _)| kind.ends_with(p)).unwrap().0;
        let at = s.get("at_mm").and_then(Json::arr).unwrap();
        let mm = |k: usize| match &at[k] {
            Json::Int(n) => *n as i64,
            _ => panic!("whole mm"),
        };
        Place {
            name: name.clone(),
            part,
            at: [mm(0), mm(1), mm(2)],
        }
    };
    let mut out: Vec<Place> = slots.iter().map(place).collect();
    out.sort_by_key(|p| PARTS.iter().position(|(q, _)| *q == p.part));
    out
}

/// An assembly's site with its parts lying beside it, and one joist more, as a running town read with room.
struct Site {
    town: Town,
    nodes: BTreeMap<String, Id>,
    places: Vec<Place>,
}

impl Site {
    /// The site with every part in its place, seated one by one.
    fn built(entry: &str) -> Site {
        let mut site = Site::of(entry);
        for k in 0..site.places.len() {
            site.seat(k);
        }
        site
    }

    fn of(entry: &str) -> Site {
        let places = places(entry);
        let hash = "ab".repeat(32);
        let kind = |name: &str, plain: &str| {
            format!(
                r#"{{"ref": "{name}@1", "hash": "{hash}", "name": "{plain}", "form": "point"}}"#
            )
        };
        let mut kinds = vec![kind("site", "test:site")];
        kinds.extend(PARTS.map(|(p, _)| kind(p, &format!("mars:{p}"))));
        let slot = |(k, p): (usize, &Place)| {
            let n = k + 1;
            format!(r#"{{"n": {n}, "at": {:?}, "yaw": 0, "capacity": 1}}"#, p.at)
        };
        let slots: Vec<String> = places.iter().enumerate().map(slot).collect();
        let thing = |name: &str, of: &str, x: i64, z: i64, slots: &str| {
            format!(
                r#"{{"id": "{name}", "def": "{of}@1", "ref": "{of}@1", "parent": null, "pose": [{x}, 0, {z}, 0],
                    "scale_ppm": 1000000, "name": "{name}", "slots": [{slots}]}}"#
            )
        };
        let mut things = vec![thing("site", "site", 0, 0, &slots.join(", "))];
        let spare = Place {
            name: "spare".into(),
            part: "two_by_four",
            at: [0; 3],
        };
        let parts = || places.iter().chain([&spare]);
        for (k, p) in parts().enumerate() {
            let (x, z) = (k as i64 % 6, k as i64 / 6);
            let (x, z) = (12_000 + 4_000 * x, -20_000 + 6_000 * z);
            things.push(thing(&p.name, p.part, x, z, ""));
        }
        let square = "[[-40000, -40000], [40000, -40000], [40000, 40000], [-40000, 40000]]";
        let text = format!(
            r#"{{"format": "souls/import-eden/1", "world": "rack", "kinds": [{}], "things": [{}], "doors": [],
                "places": [{{"id": "yard", "of": "area", "kind": "square", "name": "the yard", "polygon": {square}}}],
                "bake": {{}}, "byRef": {{}}}}"#,
            kinds.join(", "),
            things.join(", ")
        );
        let entries = PARTS.map(|(n, e)| (n.to_owned(), e.to_owned()));
        let im = import_eden::load_with(&text, &entries).expect("the yard loads");
        let (mut town, nodes) = common::town_reading(im, b"souls/rack-crossings/1", true);
        // The boxes a part at rest has from its entry, as a world gives them at its start.
        for p in parts() {
            let (_, entry) = PARTS.iter().find(|(q, _)| *q == p.part).unwrap();
            let entry = parse(entry).unwrap();
            let Some(to) = solids_for_entry(&entry).expect("its boxes") else {
                continue;
            };
            let node = nodes[&p.name];
            let set = Change::Set {
                node,
                field: F_SOLIDS,
                to,
                by: None,
            };
            let part = part_of(&town, vec![change(node, set)]);
            edit(&mut town, &part);
        }
        Site {
            town,
            nodes,
            places,
        }
    }

    fn seat(&mut self, k: usize) {
        let pose = Pose {
            frame: Frame {
                node: self.nodes["site"],
                slot: Some(k as u64 + 1),
            },
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::Slot,
        };
        self.put(&self.places[k].name.clone(), pose);
    }

    /// `part` moved to `pose`: every crossing then reads as in a town started anew.
    fn put(&mut self, part: &str, pose: Pose) {
        let part = moved(&self.town, self.nodes[part], pose);
        edit(&mut self.town, &part);
        assert_eq!(crossings(&self.town), crossings(&anew(&self.town)));
    }

    /// The crossings of `size` as they are read now, each with its thing's name and its line on the open ground.
    fn ways(&mut self, size: Size) -> Vec<(String, Link, Vec<Vec3>)> {
        let t = &mut self.town;
        t.prepare_classes([size]).expect("the size's ground");
        let view = t.view_for_size(size).expect("the size's view");
        let named: BTreeMap<Id, &String> = self.nodes.iter().map(|(n, id)| (*id, n)).collect();
        let of = |b: &Building| {
            let name = (*named.get(&b.thing)?).clone();
            let on = |l: &Link| l.line.iter().map(|p| b.place.point(*p).unwrap()).collect();
            let all = b.links.iter().map(|l| (name.clone(), l.clone(), on(l)));
            Some(all.collect::<Vec<_>>())
        };
        view.buildings().iter().filter_map(of).flatten().collect()
    }

    /// How each frame's ladders are read, by the frame and the side (z) of its plane they are on; `nowhere` for one that
    /// has no end, over which there is no deck.
    fn ladders(&mut self, size: Size) -> BTreeMap<(String, &'static str), &'static str> {
        let all = self.ways(size);
        let rungs = all.iter().filter(|(_, l, _)| l.kind == Kind::Ladder);
        let side = |l: &Link| {
            // An end of it, in the frame's own frame.
            match l.ends.iter().flatten().next().map(|e| e.middle().z) {
                None => "nowhere",
                Some(z) if z < 0 => "back",
                Some(_) => "front",
            }
        };
        let read = rungs.map(|(of, l, _)| ((of.clone(), side(l)), told(l)));
        read.collect()
    }

    /// Whether every sheet of the deck is reached from the yard, by a body that walks and climbs.
    fn decks_reached(&self) -> bool {
        let mut sheets = self.places.iter().filter(|p| p.part == "plywood_sheet");
        sheets.all(|p| reached(&self.town, self.nodes[&p.name], [0, 19, 0]))
    }

    /// The parts but `own` that a body reaching `reach` mm meets on `line`.
    fn meets(&self, own: &str, line: &[Vec3], reach: i64) -> BTreeSet<&str> {
        let parts = self.places.iter().map(|p| p.name.as_str());
        let others = parts.filter(|n| *n != own);
        others
            .filter(|n| self.depth(n, line, reach).is_some())
            .collect()
    }

    /// How far a body reaching `reach` mm gets into `part` on `line`, mm.
    fn depth(&self, part: &str, line: &[Vec3], reach: i64) -> Option<i64> {
        let tree = &self.town.tree;
        let on = tree.handle(self.town.ground).unwrap();
        let boxes = solids_under(tree, tree.handle(self.nodes[part]).unwrap(), on).unwrap();
        let way = swept::in_the_way(line, &boxes, reach * 1000);
        let deep = |s: usize| swept::depth(line, &boxes[s], reach * 1000) / 1000;
        way.iter().map(|m| deep(m.solid)).max()
    }
}

const FITS: [Size; 4] = [Size::Small, Size::Standard, Size::Medium, Size::Large];

fn told_as<const N: usize>(
    rows: [(&str, &'static str, &'static str); N],
) -> BTreeMap<(String, &'static str), &'static str> {
    let row = |(of, side, told): (&str, _, _)| ((of.to_owned(), side), told);
    rows.into_iter().map(row).collect()
}

#[test]
fn both_ladders_onto_a_bays_deck_are_offered_and_its_edges_are_in_nobodys_way() {
    let mut site = Site::built(BAY.1);
    assert_eq!(site.places.len(), 13);
    assert!(site.decks_reached());
    for size in FITS {
        // The two inner faces look out over the frame, where there is no floor.
        let off = "link-end-off-ground";
        let want = told_as([
            ("frame_1", "back", "open"),
            ("frame_1", "nowhere", off),
            ("frame_2", "nowhere", off),
            ("frame_2", "front", "open"),
        ]);
        assert_eq!(site.ladders(size), want, "{size:?}");
        let all = site.ways(size);
        for (of, l, line) in all.iter().filter(|(_, l, _)| told(l) == "open") {
            if l.kind == Kind::Ladder {
                assert_eq!(line.last().unwrap().y, DECK * 1000, "{of} lands on it");
            }
            // Nothing about it is in the way but the ladder's own frame.
            assert_eq!(site.meets(of, line, size.radius_mm() + 60), BTreeSet::new());
        }
        let steps = all.iter().filter(|(_, l, _)| l.kind == Kind::Step);
        assert_eq!(
            steps.map(|(_, l, _)| told(l)).collect::<Vec<_>>(),
            ["open"; 2]
        );
    }
}

/// #11952: a medium body, 780 mm wide, that may go nearer to a wall than the others climbs the frames of a row of two
/// storeys as they do: each ladder is read for it as for a standard body.
#[test]
fn i11952_a_medium_body_goes_up_the_ladders_of_a_row_of_two_storeys() {
    let mut site = Site::built(STOREYS.1);
    let mut read = |size: Size| {
        let mut ladders = Vec::new();
        for (of, l, line) in site.ways(size) {
            if l.kind == Kind::Ladder {
                let up = [line.first(), line.last()].map(|p| p.map(|p| [p.y / 1000, p.z / 1000]));
                println!("#11952 | {size:?} | {of} | {up:?} | {}", told(&l));
                ladders.push((of, l.id, told(&l)));
            }
        }
        ladders.sort();
        ladders
    };
    let standard = read(Size::Standard);
    let open = |l: &&(String, Id, &'static str)| l.2 == "open";
    assert!(standard.iter().filter(open).count() >= 2, "{standard:?}");
    assert_eq!(read(Size::Medium), standard);
}

/// The limit, measured: the step from an outer ladder onto the deck leads through the frame, which goes on up beside
/// it. The check does not hold a ladder against the frame it is on.
#[test]
fn the_step_onto_the_deck_leads_through_the_ladders_own_frame() {
    let mut site = Site::built(BAY.1);
    let all = site.ways(Size::Standard);
    let open = |l: &Link| l.kind == Kind::Ladder && told(l) == "open";
    for (of, _, line) in all.iter().filter(|(_, l, _)| open(l)) {
        let through = [340, 280].map(|reach| site.depth(of, line, reach).unwrap());
        assert_eq!(through, THROUGH, "{of}");
        // Up the rungs there is room: 349 mm from them to the frame's middle panel.
        assert_eq!(site.depth(of, &line[..2], 340), None);
    }
}

/// Nothing holds a crossing against its own thing's boxes where the thing has no floor to stand on, nor on the piece
/// that joins a flight to another thing's floor: each that leads through them there is listed by name (#9127), so what
/// the check lets by is known. A bay's two outer ladders; and, on no rack, a flight that stands alone and lands on a loft
/// beside it, with a post of its own beside its line, and a house's flight onto the roof next door.
#[test]
fn a_crossing_through_its_own_thing_that_nothing_holds_it_against_is_listed() {
    let site = Site::built(BAY.1);
    let tree = &site.town.tree;
    let (_, bs) = read_in(tree, site.town.ground, Size::Standard, true);
    let listed = own_ways(tree, &bs).unwrap();
    assert_eq!(listed.len(), 2, "{listed:?}");
    for w in &listed {
        assert_eq!((w.kind, w.reaches / 1000), (Kind::Ladder, THROUGH[1]));
        let of = site.nodes.iter().find(|(_, n)| **n == w.thing).unwrap().0;
        assert!(of.starts_with("frame_"), "{of}");
        assert!(w.to_string().starts_with(UNHELD), "{w}");
    }

    let mut floor = loft();
    let flight = Thing {
        name: "flight",
        ways: std::mem::take(&mut floor.ways),
        solids: vec![POST_A],
        ..Thing::default()
    };
    let through = |things: &[Thing]| {
        let im = yard(things);
        let (_, bs) = read(&im, Size::Standard, true);
        let open = bs.iter().flat_map(|b| &b.links);
        let open = open.filter(|l| told(l) == "open").count();
        let listed = own_ways(&im.tree, &bs).unwrap();
        (open, listed.iter().map(|w| w.reaches).collect::<Vec<_>>())
    };
    // The post's near face is 278 mm from the line, 2 mm inside a standard body.
    assert_eq!(through(&[floor.clone(), flight.clone()]), (1, vec![2_000]));
    let clear = Thing {
        solids: Vec::new(),
        ..flight
    };
    assert_eq!(through(&[floor, clear]), (1, vec![]));
    // The loft's own flight past the same post is held against it: kept as its last way, and not listed twice.
    let own = Thing {
        solids: vec![POST_A],
        ..loft()
    };
    assert_eq!(through(&[own]), (0, vec![]));

    // A house with a floor, whose flight goes on from its top, 4 m along, to the roof beside it: 341 mm on, where that
    // floor's patch begins (the body's 280, the margin's 60 and the cut's 1). A post of the house's own 109 mm past
    // there, 171 mm inside the body, is on no line the house is held against.
    let [mut house, roof] = house_and_roof();
    house.solids = vec!["[4500, 0, 50, 50, 0, 6000, 8000]"];
    let past = through(&[house.clone(), roof.clone()]);
    assert_eq!(past, (2, vec![171_000]));
    // One beside the flight itself is: the flight is kept as the roof's last way, and not listed here too.
    house.solids = vec![POST_UP];
    assert_eq!(through(&[house, roof]), (1, vec![]));
}

#[test]
fn a_rows_ladders_up_through_its_sheets_are_refused_or_for_a_large_body_have_no_foot_to_stand_at() {
    let mut site = Site::built(ROW.1);
    assert!(site.decks_reached());
    let ground = site.town.ground;
    let stands = |site: &Site, size: Size, at: Vec3| {
        let (map, _) = read_in(&site.town.tree, ground, size, true);
        map.spot(ground, at).is_some()
    };
    for size in FITS {
        // At the foot of the inner ladders, under the deck, a large body has no ground: they join nothing for it, and
        // are kept though nobody can take them (#9126).
        let no = if size == Size::Large {
            for (of, l, line) in site.ways(size) {
                if of == "frame_2" && l.kind == Kind::Ladder {
                    assert!(!stands(&site, size, line[0]), "no ground at its foot");
                }
            }
            "kept"
        } else {
            "link-no-room"
        };
        let off = "link-end-off-ground";
        let want = told_as([
            ("frame_1", "back", "open"),
            ("frame_1", "nowhere", off),
            ("frame_2", "back", no),
            ("frame_2", "front", no),
            ("frame_3", "nowhere", off),
            ("frame_3", "front", "open"),
        ]);
        assert_eq!(site.ladders(size), want, "{size:?}");
    }
    // By their ends the two would be offered: each rises 136 mm and more inside the edge of the sheet over it.
    let doors = &site.town.doors;
    let doors = sim::links::Doors::new(doors.header.clone(), doors.rules.clone(), doors.next);
    let tree = site.town.tree.frozen();
    let ends = Town::new_reading(tree, site.town.ground, doors, false).expect("by its ends");
    let mut by_ends = Site {
        town: ends,
        nodes: site.nodes.clone(),
        places: site.places.clone(),
    };
    let all = by_ends.ways(Size::Standard);
    let inner = all
        .iter()
        .filter(|(of, l, _)| of == "frame_2" && l.kind == Kind::Ladder);
    let mut through = Vec::new();
    for (_, l, line) in inner {
        assert_eq!(told(l), "open");
        assert!(stands(&site, Size::Standard, line[0]), "ground at its foot");
        let sheets = site.meets("frame_2", line, 280);
        through.extend(
            sheets
                .iter()
                .map(|s| site.depth(s, line, 280).unwrap() - 280),
        );
    }
    through.sort();
    assert_eq!(
        through,
        [136, 141],
        "the middle of the body is under the sheet"
    );
}

/// What really stands across a ladder's top is in its way: a joist laid over it at a body's chest.
#[test]
fn a_joist_across_a_ladders_top_shuts_it_until_it_is_moved() {
    let mut site = Site::built(BAY.1);
    let ground = site.town.ground;
    let first = ("frame_1".to_owned(), "back");
    let other = ("frame_2".to_owned(), "front");
    let over = |z: i64| standing(ground, [0, DECK + 1000, z]);
    site.put("spare", over(-1600));
    let read = site.ladders(Size::Standard);
    assert_eq!((read[&first], read[&other]), ("link-no-room", "open"));
    // Off beside the bay, out of the way.
    site.put("spare", over(-3000));
    let read = site.ladders(Size::Standard);
    assert_eq!((read[&first], read[&other]), ("open", "open"));
    site.put("spare", over(1600));
    let read = site.ladders(Size::Standard);
    assert_eq!((read[&first], read[&other]), ("open", "link-no-room"));
    assert!(site.decks_reached());
    site.put("spare", standing(ground, [12_000, 0, 30_000]));
    assert_eq!(site.ladders(Size::Standard)[&other], "open");
}

/// A loft with a 19 mm floor and a ladder up to it, its rungs 300 mm from the loft's edge, and `wall`.
fn loft_and_wall(wall: &'static str) -> Thing {
    let ladder = Way {
        name: "ladder",
        kind: "ladder",
        levels: [0, 1],
        path: vec![[-300, 0], [-300, 0], [0, 0]],
        width: 600,
        y: [0, 3000],
    };
    Thing {
        ways: vec![ladder],
        solids: vec!["[2000, 0, 2000, 1500, 0, 2981, 3000]", wall],
        ..loft()
    }
}

/// The wall the loft's edge rests on, 300 mm behind the rungs: the ladder climbs onto it, and is offered.
const UNDER: &str = "[50, 0, 50, 1500, 0, 0, 2981]";
/// A wall 300 mm off at the climber's back, from 2 m up.
const BEHIND: &str = "[-650, 0, 50, 1500, 0, 2000, 5500]";

#[test]
fn a_ladder_300_mm_from_a_wall_up_to_a_19_mm_loft_floor_is_offered() {
    for size in [Size::Small, Size::Standard, Size::Medium, Size::Large] {
        assert_eq!(ways(&[loft_and_wall(UNDER)], size)["ladder"], "open");
    }
    // At its back a standard body, 280 mm, has 20 mm to spare: the 60 mm it keeps from things where it stands and
    // turns are not asked of it on the ladder (#9127). A medium one, 390 mm, reaches 90 mm into the wall: the loft's
    // only way, the ladder stays offered to it; beside another it is refused.
    let mut t = loft_and_wall(BEHIND);
    for size in [Size::Small, Size::Standard] {
        assert_eq!(ways(std::slice::from_ref(&t), size)["ladder"], "open");
    }
    let (_, bs) = read(&yard(std::slice::from_ref(&t)), Size::Medium, true);
    let kept = kept_ways(&bs);
    assert_eq!(kept.iter().map(|w| w.reaches).collect::<Vec<_>>(), [90_000]);
    t.ways.push(right());
    assert_eq!(ways(&[t], Size::Medium)["ladder"], "link-no-room");
}

/// #11082: two sheets that lie beside one another for a part of their length only, to either side, and one who stays in
/// the middle of the step between them: it is crossed beside them, over the floor of both, never onto them.
#[test]
fn i11082_a_step_between_sheets_that_lie_apart_is_crossed_beside_one_who_stays() {
    let (walker, stays) = (common::id(1), common::id(2));
    for aside in [-700_000, 700_000] {
        let mut site = Site::built(BAY.1);
        let second = site.places.iter().position(|p| p.name == "sheet_1_2");
        let mut along = seated(site.nodes["site"], second.expect("a sheet") as u64 + 1);
        along.position.x += aside;
        site.put("sheet_1_2", along);
        let ways = site.ways(Size::Standard);
        let (_, step, _) = (ways.iter())
            .find(|(of, l, _)| of == "sheet_1_1" && l.kind == Kind::Step)
            .expect("a step from the one sheet to the other");
        let [Some(here), Some(there)] = step.ends else {
            panic!("both its ends: {step:?}")
        };
        let (from, over) = (here.middle(), there.middle());
        for off in [-200_000, 0, 200_000] {
            let mut t = anew(&site.town);
            let mut c = Runner::new(50_000);
            let at = Vec3::new(over.x, over.y, over.z + 5_000);
            let body = common::stand(&t, stays, there.floor, at);
            c.add_body(common::humanoid(), body).expect("a body");
            c.stay(stays);
            let at = Vec3::new(from.x + off, from.y, from.z - 300_000);
            let body = common::stand(&t, walker, here.floor, at);
            let to = Vec3::new(over.x, over.y, over.z + 400_000);
            common::walk(&mut c, &mut t, body, 1_400_000, there.floor, to).expect("a plan");
            let mut lands = None;
            for _ in 0..200 {
                c.tick(&mut t).expect("a tick");
                if c.controller.carrying(walker) == Some(step.id) {
                    lands = c.controller.lands_at(walker);
                    break;
                }
            }
            let (_, p) = lands.expect("it crosses");
            let beside = (p.x - over.x).abs();
            assert!(
                beside >= sim::controller::LANDING_ROOM,
                "{aside}, {off}: {beside} um"
            );
        }
    }
}
