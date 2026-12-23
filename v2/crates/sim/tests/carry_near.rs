//! #9440: the fixed geometry a carry reads about its load ([`Fixed::near_to`]) is the whole ground's ([`Fixed::of`])
//! there, box for box and in its order, and every answer taken from it is the same: where a load rests, whether it
//! balances, what stops it and where it may go beside. On a village with raised floors, stairs and a thing whose
//! origin is 60 m from its box; and that what it reads from the tree goes by the place, not by the world.
//! With `EDEN_FACTS` (Eden's exported facts file), the same on Eden:
//! `cargo test -p sim --release --test carry_near -- --ignored --nocapture`.

#![allow(clippy::disallowed_methods)] // The times are printed, never judged.

use import_eden::{FLOOR, Import};
use replica::effects::{Header, schema_hash};
use replica::encode::{Value, encode};
use replica::ids::{Hash, Id, Purpose};
use replica::pose::{Quat, Vec3};
use replica::rules::json::parse;
use replica::tree::Handle;
use replica::world_model::{Audience, plain};
use sim::activity::carry::{Carry, Fixed, Load};
use sim::ground::scene::{F_SURFACES, GROUND, solids_under, xform_to};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

const M: i64 = 1_000_000;

/// Added to the village: a platform with treads on its open edges, a stage with a flight of steps, and a thing whose
/// one box stands by the platform while its origin is 60 m off.
const MORE: &str = r#"[
  {"id": "x_low", "def": "x-deck@1", "ref": "x-deck@1", "parent": null, "pose": [90000, 0, 0, 0],
   "world": [90000, 0, 0, 0], "scale_ppm": 1000000, "name": "x-low",
   "floors": [{"level": 1, "y": 400, "polygon": [[-1500, -1000], [1500, -1000], [1500, 1000], [-1500, 1000]]}]},
  {"id": "x_stage", "def": "x-deck@1", "ref": "x-deck@1", "parent": null, "pose": [100000, 0, 0, 0],
   "world": [100000, 0, 0, 0], "scale_ppm": 1000000, "name": "x-stage",
   "solids": [[0, -2400, 4000, 50, 0, 940, 2400, 0, 0]],
   "floors": [{"level": 1, "y": 940, "polygon": [[-4020, -2470], [4020, -2470], [4020, 2470], [-4020, 2470]]}],
   "stairs": [{"id": "steps", "kind": "stairs", "from": 0, "to": 1, "path": [[0, 4300], [0, 2470]], "width": 1200,
               "y0": 0, "y1": 940}]},
  {"id": "x_far", "def": "x-far@1", "ref": "x-far@1", "parent": null, "pose": [90000, 0, 60000, 30000],
   "world": [90000, 0, 60000, 30000], "scale_ppm": 1000000, "name": "x-far",
   "solids": [[0, -60000, 400, 400, 0, 0, 1200, 0, 0]]}
]"#;

/// The village's facts with [`MORE`] and `extra` plain boxes in a far field.
fn village(extra: usize) -> Import {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../worlds/templates/pond-village/facts.json"
    );
    let text = std::fs::read_to_string(path).expect("the village");
    let more = MORE.trim().trim_start_matches('[').trim_end_matches(']');
    let field: String = (0..extra)
        .map(|k| {
            let (x, z) = (-400_000 - 3_000 * (k as i64 % 40), 3_000 * (k as i64 / 40));
            format!(
                r#",{{"id": "x_f{k}", "def": "x-far@1", "ref": "x-far@1", "parent": null, "pose": [{x}, 0, {z}, 0],
                "world": [{x}, 0, {z}, 0], "scale_ppm": 1000000, "name": "x-f{k}",
                "solids": [[0, 0, 400, 400, 0, 0, 1200, 0, 0]]}}"#
            )
        })
        .collect();
    let kinds = r#"{"ref": "x-deck@1", "hash": "aa", "name": "core:platform", "form": "point"},
        {"ref": "x-far@1", "hash": "bb", "name": "core:frame", "form": "point"},"#;
    let put = |text: String, key: &str, what: &str| {
        let at = text.find(key).expect("the key") + key.len();
        let at = at + text[at..].find('[').expect("its list") + 1;
        format!("{}{what}{}", &text[..at], &text[at..])
    };
    let text = put(text, "\"things\"", &format!("{more}{field},"));
    let text = put(text, "\"kinds\"", kinds);
    import_eden::load(&text).expect("the village loads")
}

/// A rack part, a sheet, and two loads that are no rack part.
fn loads() -> Vec<Load> {
    [
        "construction/two_by_four.json",
        "construction/plywood_sheet.json",
        "furniture/picnic_table.json",
        "music/guitar.json",
    ]
    .iter()
    .map(|k| {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds/");
        let text = std::fs::read_to_string(format!("{path}{k}")).expect("its entry");
        Load::of(&parse(&text).unwrap()).unwrap_or_else(|e| panic!("{k}: {e}"))
    })
    .collect()
}

fn header(root: Id) -> Header {
    let v = Value::Map(BTreeMap::from([
        (
            1,
            Value::Bytes(Hash::of(Purpose::Fixture, b"near").to_bytes()),
        ),
        (2, Value::Bytes(schema_hash().to_bytes())),
        (3, Value::Bytes(root.scope().0.to_vec())),
        (4, root.to_value()),
        (5, Value::Uint(0)),
        (6, Value::Array(Vec::new())),
        (7, Value::Array(Vec::new())),
    ]));
    Header::read(&encode(&v).unwrap()).unwrap()
}

/// Where loads are tried: about every box's corners and middle and every floor's edges and middle (on a tread, at an
/// edge, under it), each on the open ground's plan; one in every `step`.
fn places(im: &Import, step: usize) -> Vec<Vec3> {
    let t = &im.tree;
    let gh = t.handle(im.nodes["ground"]).unwrap();
    let mut out = Vec::new();
    let mut stack: Vec<Handle> = t.children(gh).unwrap().to_vec();
    while let Some(h) = stack.pop() {
        for s in solids_under(t, h, gh).unwrap_or_default() {
            let r = s.ring;
            let mid = [0, 1].map(|k| r[0][k].midpoint(r[2][k]));
            out.extend([mid, r[0], r[2]].map(|p| Vec3::new(p[0], s.y0.max(0), p[1])));
        }
        let mut floors = vec![h];
        while let Some(f) = floors.pop() {
            floors.extend(t.children(f).unwrap());
            let n = t.node(f).unwrap();
            if plain(n.kind().as_str()) != FLOOR {
                continue;
            }
            let x = xform_to(t, t.handle(n.parent().unwrap()).unwrap(), gh).unwrap();
            let Some(Value::Array(rows)) = n.fields().get(&F_SURFACES) else {
                continue;
            };
            for r in rows {
                let Value::Array(r) = r else { continue };
                let int = |v: &Value| match v {
                    Value::Uint(n) => *n as i64 * 1000,
                    Value::Nint(n) => (-1 - *n as i64) * 1000,
                    _ => 0,
                };
                let Value::Array(ring) = &r[1] else { continue };
                let ps: Vec<[i64; 2]> = ring
                    .iter()
                    .filter_map(|p| match p {
                        Value::Array(p) => Some([int(&p[0]), int(&p[1])]),
                        _ => None,
                    })
                    .collect();
                for k in 0..ps.len() {
                    let (a, b) = (ps[k], ps[(k + 1) % ps.len()]);
                    let mid = [a[0].midpoint(b[0]), a[1].midpoint(b[1])];
                    for p in [a, mid] {
                        out.push(x.point(Vec3::new(p[0], int(&r[0]), p[1])).unwrap());
                    }
                }
            }
        }
    }
    out.into_iter().step_by(step).collect()
}

/// Every answer a carry broken off at each of `places` takes from the near reading, against the whole one.
fn same_answers(im: &Import, step: usize) -> usize {
    let (tree, ground, world) = (&im.tree, im.nodes["ground"], im.nodes["world"]);
    assert_eq!(
        plain(
            tree.node(tree.handle(ground).unwrap())
                .unwrap()
                .kind()
                .as_str()
        ),
        GROUND
    );
    let at = Instant::now();
    let whole = Fixed::of(tree, ground).unwrap();
    println!(
        "the whole ground: {} boxes in {:?}",
        whole.quads.len(),
        at.elapsed()
    );
    let turns = [0, 37_000, 90_000].map(|y| Quat::from_yaw_mdeg(y).unwrap());
    let (loads, places) = (loads(), places(im, step));
    let (mut asked, mut borne, mut found, mut most) = (0, 0, 0, std::time::Duration::ZERO);
    for (k, p) in places.iter().enumerate() {
        let (load, q) = (loads[k % loads.len()], turns[k % 3]);
        let mut carry = Carry::new(
            world,
            Id::new(world.scope(), 999_999).unwrap(),
            ground,
            Audience::Everyone,
            header(world),
            im.rules.clone(),
        );
        carry.load = load;
        let c = Vec3::new(p.x, p.y + load.carried, p.z);
        carry.track.push((0, c, q));
        let at = Instant::now();
        let near = carry.fixed_about(tree, ground, None).unwrap();
        most = most.max(at.elapsed());
        let area = load.about(&[c], 0);
        assert_eq!(near.meeting(area), whole.meeting(area), "{p:?}");
        let answers = |f: &Fixed| {
            let every = |_: &_| BTreeSet::new();
            (
                carry.release_borne(f, None),
                carry.clear_asides(None, f, every, |_, _| true, 40),
                carry.near_asides(f, every, |_, _| true, 40),
                sim::activity::carry::rest_top(f, &load, (c, q), &[]),
            )
        };
        let (a, b) = (answers(&near), answers(&whole));
        assert_eq!(format!("{a:?}"), format!("{b:?}"), "{p:?}");
        asked += 1;
        borne += usize::from(a.0);
        found += a.1.map_or(0, |v| v.len());
    }
    println!(
        "{asked} loads: {borne} balance, {found} places beside; the longest near reading {most:?}"
    );
    assert!(borne > 0 && borne < asked && found > 0, "both answers met");
    asked
}

#[test]
fn a_load_meets_the_same_boxes_near_as_in_the_whole_ground() {
    let im = village(0);
    assert!(same_answers(&im, 7) > 300);
    // The thing whose origin is 60 m from its box is read where its box is.
    let f = Fixed::near_to(&im.tree, im.nodes["ground"], [59 * M, -M, 121 * M, 9 * M]).unwrap();
    assert!(f.quads.len() > 1);
}

/// On a floor the whole of its building is read, from either of its storeys.
#[test]
fn a_floors_building_is_read_whole() {
    let im = village(0);
    let t = &im.tree;
    let mut floors = 0;
    for (key, &id) in &im.nodes {
        let Some(h) = t.handle(id) else { continue };
        if plain(t.node(h).unwrap().kind().as_str()) != FLOOR {
            continue;
        }
        let (Ok(whole), Ok(near)) = (Fixed::of(t, id), Fixed::near_to(t, id, [0, 0, M, M])) else {
            continue;
        };
        assert_eq!(near, whole, "{key}");
        floors += 1;
    }
    assert!(floors > 10, "{floors}");
}

/// What a reading about a load reads of the tree does not grow with what stands far from it, but for the look at each
/// far thing's own numbers: a few nodes a thing. The whole ground's grows with all of it.
#[test]
fn a_reading_about_a_load_costs_what_stands_there() {
    let count = |extra: usize, near: bool| {
        let im = village(extra);
        let (t, g) = (&im.tree, im.nodes["ground"]);
        t.reset_reads();
        let f = match near {
            true => Fixed::near_to(t, g, [88 * M, -2 * M, 92 * M, 2 * M]),
            false => Fixed::of(t, g),
        };
        assert!(!f.unwrap().quads.is_empty());
        t.reads().0
    };
    let (few, many, whole) = (count(0, true), count(2_000, true), count(2_000, false));
    println!("nodes read: {few} near, {many} near with 2,000 more things, {whole} whole");
    assert!(many - few <= 2_000 * 6, "{few} to {many}");
    assert!(many * 2 < whole, "{many} against {whole}");
}

#[test]
#[ignore = "needs Eden's exported facts file (EDEN_FACTS)"]
fn a_load_meets_the_same_boxes_near_as_in_the_whole_of_eden() {
    let path = std::env::var("EDEN_FACTS").expect("EDEN_FACTS");
    let im = import_eden::load(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert!(same_answers(&im, 41) > 300);
}
