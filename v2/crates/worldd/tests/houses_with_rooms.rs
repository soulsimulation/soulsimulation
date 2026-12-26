//! A house placed by a creator has its floors, rooms and doors in every world, whatever stood there when the world began:
//! the parts its kind's plan gives (`buildsafe::with_buildings`) are not left out because no house of the kind was among
//! the first things. Checked on the template with nothing in it, for every kind of the library with a plan, together
//! with a floor in a thing that is no building, as a file from another world brings one.

use std::collections::BTreeMap;

use replica::apply::Replica;
use replica::edit::{Edit, OPS_MOST, Op, Ref, Spot, World, check};
use replica::effects::Actor;
use replica::encode::Name;
use replica::ids::{Id, Scope};
use replica::pose::{Quat, Support, Vec3};
use replica::rules::json::{self, Value as Json};
use replica::world_model::{Audience, plain};

fn root() -> String {
    format!("{}/../../..", env!("CARGO_MANIFEST_DIR"))
}

/// Every `souls-entry/1` under `content/kinds`, as (kind, entry).
fn entries(dir: &std::path::Path, out: &mut Vec<(String, Json)>) {
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| Some(e.ok()?.path()))
        .collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            entries(&p, out);
        } else if p.extension().is_some_and(|x| x == "json") {
            let Ok(v) = json::parse(&std::fs::read_to_string(&p).unwrap()) else {
                continue;
            };
            if v.get("format").and_then(Json::str) == Some("souls-entry/1")
                && let Some(kind) = v.get("kind").and_then(Json::str).map(str::to_owned)
            {
                out.push((kind, v));
            }
        }
    }
}

#[test]
fn a_house_placed_in_an_empty_world_has_its_floors_rooms_and_doors() {
    let mut library = Vec::new();
    entries(
        &std::path::Path::new(&root()).join("content/kinds"),
        &mut library,
    );
    let texts: Vec<_> = library
        .iter()
        .map(|(k, e)| (k.clone(), e.to_json()))
        .collect();
    let facts = std::fs::read_to_string(format!("{}/worlds/templates/empty/facts.json", root()))
        .expect("the empty template");
    let facts = worldd::courses::facts(&facts, &library, |_| {}).expect("its facts");
    let im = import_eden::load_with(&facts, &texts).expect("it loads");
    let ground = im.nodes["ground"];
    let header = import_eden::header(im.nodes["world"], &im.rules).expect("a header");
    let kinds = im.rules.kinds.clone();
    let next = im.tree.to_state().next;
    let live = Replica::restored(header, im.tree, next);
    let world = World {
        creator: Id::new(Scope([0xc0; 16]), 1).expect("an id"),
        kinds: kinds.clone(),
    };
    let pin = |name: &str| {
        let full = kinds.keys().find(|k| plain(k) == name).expect(name);
        Name::new(full).expect("a name")
    };
    let place = |name: u64, kind: &str, parent: Ref| Op::Place {
        name,
        kind: pin(kind),
        parent,
        at: Spot {
            slot: None,
            position: Vec3::new(0, 0, 0),
            orientation: Quat::IDENTITY,
            support: Support::None,
        },
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let boot = Json::Obj(library.clone());
    // The edit as the world's checker takes it, its buildings' parts added.
    let placed = |ops: Vec<Op>| {
        let mut e = Edit {
            claim: None,
            intent: Id::new(Scope([0x11; 16]), 1).expect("an id"),
            actor: Actor::Creator(world.creator),
            planned: live.version(),
            ops,
        };
        worldd::buildsafe::with_buildings(&mut e, &boot, &kinds, live.tree()).expect("its plan");
        check(e.clone(), &live.frozen(), &world)
            .unwrap_or_else(|r| panic!("{}: {}", r.name, r.detail));
        let count = |kind: &str| {
            e.ops
                .iter()
                .filter(|op| matches!(op, Op::Place { kind: k, .. } if plain(k.as_str()) == kind))
                .count()
        };
        let ways = e
            .ops
            .iter()
            .filter(|op| matches!(op, Op::Doorway { .. } | Op::Link { .. }));
        (count("eden:floor"), count("eden:room"), ways.count())
    };
    let houses: Vec<&str> = library
        .iter()
        .filter(|(_, e)| e.get("building").is_some())
        .map(|(k, _)| k.as_str())
        .collect();
    assert!(houses.len() >= 15, "{houses:?}");
    for house in houses {
        let (floors, rooms, ways) = placed(vec![place(1, house, Ref::Node(ground))]);
        assert!(
            floors > 0 && rooms > 0 && ways > 0,
            "{house}: {floors} floors, {rooms} rooms, {ways} ways in"
        );
    }
    // What an edit asks for is counted, not the rooms the world adds: 24 cottages are one edit.
    let row = |n: u64| {
        (1..=n)
            .map(|name| place(name, "eden:cottage", Ref::Node(ground)))
            .collect::<Vec<_>>()
    };
    assert!(placed(row(24)).1 >= 24, "each has its rooms");
    // With its rooms an edit has a bound too, and the refusal says how much of it fits; that much does.
    let mut e = Edit {
        claim: None,
        intent: Id::new(Scope([0x11; 16]), 2).expect("an id"),
        actor: Actor::Creator(world.creator),
        planned: live.version(),
        ops: row(OPS_MOST as u64),
    };
    let r = worldd::buildsafe::with_buildings(&mut e, &boot, &kinds, live.tree())
        .expect_err("more rooms than an edit holds");
    assert_eq!(r.name, "edit.too-many-operations");
    let fit = r.op.expect("the first that is too many") as u64;
    assert!(
        r.detail
            .ends_with(&format!("its first {fit} operations fit in one")),
        "{}",
        r.detail
    );
    placed(row(fit));
    // A floor in a kind whose entry declares none: a garden path's own, out of another world's file.
    let own = library
        .iter()
        .find(|(_, e)| e.get("building").is_none() && e.get("geometry").is_some())
        .map(|(k, _)| k.as_str())
        .expect("a kind with no plan");
    let (floors, ..) = placed(vec![
        place(1, own, Ref::Node(ground)),
        place(2, "eden:floor", Ref::New(1)),
    ]);
    assert_eq!(floors, 1, "{own} holds the floor it came with");
}
