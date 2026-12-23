//! A rack's own ways up under the whole-body room check (#9128): the ladder on each face of its frames and the edge of
//! the deck it lands on, on a bay and a row of two built at run time, part by part, from the entries a world serves.

mod common;

use common::id;
use common::yard::{anew, crossings, edit, moved, set_solids, told};
use import_eden::F_SOLIDS;
use replica::effects::{Change, Part};
use replica::ids::Id;
use replica::kinds::sizes::Size;
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::rules::json::{Value as Json, parse};
use sim::ground::scene::{Solid, solids_for_entry, solids_under};
use sim::links::{Building, Kind, swept};
use sim::walk::town::Town;
use std::collections::BTreeMap;

const PARTS: [(&str, &str); 5] = [
    ("rack_upright_12ft", include_str!("../../../../content/kinds/construction/rack_upright_12ft.json")),
    ("deck_beam", include_str!("../../../../content/kinds/construction/deck_beam.json")),
    ("two_by_four", include_str!("../../../../content/kinds/construction/two_by_four.json")),
    ("plywood_sheet", include_str!("../../../../content/kinds/construction/plywood_sheet.json")),
    ("stair_flight", include_str!("../../../../content/kinds/construction/stair_flight.json")),
];
const SINGLE: &str = include_str!("../../../../content/kinds/construction/deck_single.json");
const ROW: &str = include_str!("../../../../content/kinds/construction/deck_row_2.json");

/// A place of an assembly: its name, the part it holds and where it is, mm.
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
    let mut out: Vec<Place> = (slots.iter())
        .map(|(name, s)| {
            let kind = s.get("kinds").and_then(Json::arr).unwrap()[0].str().unwrap();
            let part = PARTS.iter().find(|(p, _)| kind.ends_with(p)).unwrap().0;
            let at = s.get("at_mm").and_then(Json::arr).unwrap();
            let n = |k: usize| match &at[k] {
                Json::Int(n) => *n as i64,
                _ => panic!("whole mm"),
            };
            Place { name: name.clone(), part, at: [n(0), n(1), n(2)] }
        })
        .collect();
    // Frames, beams, joists, sheets, then the stair: as they are built.
    out.sort_by_key(|p| PARTS.iter().position(|(q, _)| *q == p.part));
    out
}

/// The parts of the assembly `entry` lying by its site, as a running town read with room.
struct Site {
    town: Town,
    nodes: BTreeMap<String, Id>,
    places: Vec<Place>,
    moves: u64,
}

impl Site {
    fn of(entry: &str) -> Site {
        let places = places(entry);
        let slots: Vec<String> = (places.iter().enumerate())
            .map(|(k, p)| format!(r#"{{"n": {}, "at": {:?}, "yaw": 0, "capacity": 1}}"#, k + 1, p.at))
            .collect();
        let hash = "ab".repeat(32);
        let mut kinds = vec![format!(r#"{{"ref": "site@1", "hash": "{hash}", "name": "test:site", "form": "point"}}"#)];
        kinds.extend(PARTS.map(|(p, _)| {
            format!(r#"{{"ref": "{p}@1", "hash": "{hash}", "name": "mars:{p}", "form": "point"}}"#)
        }));
        let square = "[[-40000, -40000], [40000, -40000], [40000, 40000], [-40000, 40000]]";
        let mut things = vec![format!(
            r#"{{"id": "site", "def": "site@1", "ref": "site@1", "parent": null, "pose": [0, 0, 0, 0],
                "scale_ppm": 1000000, "name": "site", "slots": [{}]}}"#,
            slots.join(", ")
        )];
        for (k, p) in places.iter().enumerate() {
            let k = k as i64;
            things.push(format!(
                r#"{{"id": "{}", "def": "{q}@1", "ref": "{q}@1", "parent": null, "pose": [{}, 0, {}, 0],
                    "scale_ppm": 1000000, "name": "{}"}}"#,
                p.name, 12_000 + 4_000 * (k % 6), -20_000 + 6_000 * (k / 6), p.name, q = p.part
            ));
        }
        let text = format!(
            r#"{{"format": "souls/import-eden/1", "world": "rack", "kinds": [{}], "things": [{}], "doors": [],
                "places": [{{"id": "yard", "of": "area", "kind": "square", "name": "the yard", "polygon": {square}}}],
                "bake": {{}}, "byRef": {{}}}}"#,
            kinds.join(", "),
            things.join(", ")
        );
        let entries: Vec<(String, String)> = PARTS.map(|(n, e)| (n.to_owned(), e.to_owned())).to_vec();
        let im = import_eden::load_with(&text, &entries).expect("the yard loads");
        let (mut town, nodes) = common::town_reading(im, b"souls/rack-crossings/1", true);
        // The boxes a part at rest has from its entry, as a world gives them at its start.
        for p in &places {
            let entry = parse(PARTS.iter().find(|(q, _)| *q == p.part).unwrap().1).unwrap();
            let Some(to) = solids_for_entry(&entry).expect("its boxes") else { continue };
            let node = nodes[&p.name];
            let part = common::yard::part_of(&town, vec![common::yard::change(node, Change::Set { node, field: F_SOLIDS, to, by: None })]);
            edit(&mut town, &part);
        }
        Site { town, nodes, places, moves: 0 }
    }

    fn seat(&mut self, k: usize) {
        self.moves += 1;
        let node = self.nodes[&self.places[k].name];
        let pose = Pose {
            frame: Frame { node: self.nodes["site"], slot: Some(k as u64 + 1) },
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::Slot,
        };
        let part: Part = moved(&self.town, node, pose);
        edit(&mut self.town, &part);
    }

    /// Every crossing of the assembly's parts for a body of `size`: whose, its kind, how it is read, its line and what
    /// stands in it.
    fn say(&mut self, what: &str, size: Size) {
        let t = &mut self.town;
        t.prepare_classes([size]).unwrap();
        let names: BTreeMap<Id, String> = self.nodes.iter().map(|(n, i)| (*i, n.clone())).collect();
        let tree = t.tree.frozen();
        let gh = tree.handle(t.ground).unwrap();
        let bs: Vec<Building> = t.view_for_size(size).unwrap().buildings().to_vec();
        let ends = Town::new_reading(tree.frozen(), t.ground, sim::links::Doors::new(t.doors.header.clone(), t.doors.rules.clone(), t.doors.next), false).unwrap();
        let mut ends = ends;
        ends.prepare_classes([size]).unwrap();
        let by_ends: Vec<Building> = ends.view_for_size(size).unwrap().buildings().to_vec();
        for (b, e) in bs.iter().zip(&by_ends) {
            assert_eq!(b.thing, e.thing);
            for l in &e.links {
                if l.kind == Kind::Doorway { continue; }
                let m = b.link(l.id).unwrap();
                let line: Vec<Vec3> = l.line.iter().map(|p| e.place.point(*p).unwrap()).collect();
                let mut met = Vec::new();
                for (name, node) in &self.nodes {
                    let Some(h) = tree.handle(*node) else { continue };
                    if tree.node(h).unwrap().parent() == Some(t.ground) && names[node] != "site" && !name.contains('/') { /* loose parts too */ }
                    if !self.places.iter().any(|p| p.name == *name) { continue; }
                    let sol: Vec<Solid> = solids_under(&tree, h, gh).unwrap();
                    for reach in [size.radius_mm() + 60, size.radius_mm()] {
                        for w in swept::in_the_way(&line, &sol, reach * 1000) {
                            let d = swept::worst(&line, &sol[w.solid..w.solid + 1], reach * 1000).unwrap_or(0) / 1000;
                            met.push(format!("{name}#{} at reach {reach} by {d}", w.solid));
                        }
                    }
                }
                let mm: Vec<[i64; 3]> = line.iter().map(|p| [p.x / 1000, p.y / 1000, p.z / 1000]).collect();
                println!("RACK {what} {size:?}: {:?} of {} ends {:?} now {}: {mm:?} meets {met:?}", l.kind, names.get(&b.thing).cloned().unwrap_or_default(), l.blocked.unwrap_or("open"), told(m));
            }
        }
    }
}

#[test]
#[ignore]
fn say_racks() {
    for (what, entry) in [("deck_single", SINGLE), ("deck_row_2", ROW)] {
        let mut s = Site::of(entry);
        for k in 0..s.places.len() {
            if s.places[k].part == "stair_flight" {
                s.say(&format!("{what} with no stair"), Size::Standard);
            }
            s.seat(k);
        }
        for size in Size::ALL {
            s.say(what, size);
        }
        assert_eq!(crossings(&s.town), crossings(&anew(&s.town)));
    }
}
#[allow(dead_code)]
fn unused(t: &Town) { let _ = (id(1), set_solids(t, id(1), &[])); }
