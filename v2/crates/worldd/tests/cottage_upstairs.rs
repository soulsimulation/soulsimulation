//! #8950: a large Soul in an Eden cottage asks to walk upstairs. Each flight of a cottage's stair is 950 mm wide and a
//! large body needs 1,120 mm with its clearance (#8883), so no way there fits it. Its own walk's answer, as the world
//! gives it, says so plainly: the flight's width and the body's, and a next step. Before, it was refused
//! `spot-none-free` with "no place to stand within 7 m of it can be reached on foot", which never named the stair.
//! A standard body asked the same walk
//! from the same place arrives upstairs (the control: the way is there, only too narrow for a large body).
//!
//! In process, on Eden's real facts through the world's bodies ([`worldd::bodies::Bodies`], what `worldd serve`
//! answers the gateway's walk from). Needs the generated Eden 2026 facts file, exported with Eden's map (see
//! `tests/eden.rs`): `cargo test --release -p worldd --test cottage_upstairs -- --ignored --nocapture` from `v2/`
//! (`EDEN_FACTS` names another file).

use std::collections::BTreeMap;

use import_eden::{F_DEF, F_LEVEL, FLOOR};
use replica::bodies::{Class, Family, Resource};
use replica::effects::Actor;
use replica::encode::{Name, Value};
use replica::ids::{Id, Scope};
use replica::kinds::sizes::{Build, Size};
use replica::pose::{Frame, Quat, Vec3};
use replica::tree::Handle;
use replica::world_model::plain;
use sim::links::Doors;
use sim::walk::town::Town;
use worldd::bodies::{Ask, Asked, Bodies};

const TICK: i64 = 50_000;

fn id(n: u64) -> Id {
    Id::new(Scope([0x95; 16]), n).unwrap()
}

fn humanoid() -> Family {
    Family {
        name: Name::new("souls:humanoid").unwrap(),
        resources: ["souls:leg-left", "souls:leg-right"]
            .into_iter()
            .map(|s| Resource {
                name: Name::new(s).unwrap(),
                class: Class::Locomotion,
                slot: None,
            })
            .collect(),
    }
}

fn facts() -> String {
    let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
    let path = std::env::var("EDEN_FACTS")
        .unwrap_or_else(|_| format!("{root}/.local/import-eden/eden-2026.facts.json"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("the Eden facts file: {e}"))
}

/// Each cottage's floors by level: `(cottage, level 0's floor, level 1's floor)`.
fn cottages(town: &Town) -> Vec<(Id, Id, Id)> {
    let tree = &town.tree;
    let mut out = Vec::new();
    let mut stack: Vec<Handle> = vec![tree.root()];
    while let Some(h) = stack.pop() {
        let n = tree.node(h).unwrap();
        stack.extend(tree.children(h).unwrap().iter().copied());
        if !matches!(n.fields().get(&F_DEF), Some(Value::Bytes(d)) if d.starts_with(b"core-cottage@"))
        {
            continue;
        }
        let mut by_level = BTreeMap::new();
        for &c in tree.children(h).unwrap() {
            let f = tree.node(c).unwrap();
            if plain(f.kind().as_str()) == FLOOR
                && let Some(Value::Uint(l)) = f.fields().get(&F_LEVEL)
            {
                by_level.insert(*l, f.id());
            }
        }
        if let (Some(&down), Some(&up)) = (by_level.get(&0), by_level.get(&1)) {
            out.push((n.id(), down, up));
        }
    }
    out
}

/// A point on floor `f` a body of `size` stands on, nearest the floor's middle (100 mm lattice, µm in its frame).
fn stand_on(town: &Town, size: Size, f: Id) -> Option<Vec3> {
    let surface = &town.surfaces_for(size).unwrap()[&f];
    (-80..=80i64)
        .flat_map(|i| (-80..=80i64).map(move |j| (i * 100_000, j * 100_000)))
        .filter(|(x, z)| x.abs() + z.abs() <= 8_000_000)
        .filter(|&(x, z)| {
            surface
                .place(
                    id(999),
                    Frame {
                        node: f,
                        slot: None,
                    },
                    Vec3::new(x, 0, z),
                    Quat::IDENTITY,
                )
                .is_ok()
        })
        .min_by_key(|(x, z)| x * x + z * z)
        .map(|(x, z)| Vec3::new(x, 0, z))
}

/// A body of `size` on `down` at `from` asks to walk to `to` on `up`: its walk's answer (`Ok`: it arrived), within 60 s.
fn walk_up(text: &str, size: Size, down: Id, from: Vec3, up: Id, to: Vec3) -> Result<(), String> {
    let im = import_eden::load(text).unwrap();
    let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
    let next = im.tree.to_state().next;
    let mut town = Town::new(
        im.tree,
        im.nodes["ground"],
        Doors::new(header, im.rules, next),
    )
    .unwrap();
    town.prepare_classes([Size::Standard, size]).unwrap();
    let body = town.surfaces_for(size).unwrap()[&down]
        .place(
            id(1),
            Frame {
                node: down,
                slot: None,
            },
            from,
            Quat::IDENTITY,
        )
        .unwrap();
    let mut b = Bodies::new(town, TICK).unwrap();
    b.add_body_built(
        humanoid(),
        body,
        Build {
            size,
            ..Build::STANDARD
        },
    )
    .unwrap();
    let walk = id(100);
    let started = b.start(vec![(
        walk,
        Asked {
            body: id(1),
            actor: Actor::Soul(id(1)),
            ask: Ask::Walk {
                node: up,
                point: Some(to),
                gait: None,
            },
            fallbacks: vec![],
        },
    )]);
    if let Some((_, r)) = started.into_iter().find(|(i, _)| *i == walk) {
        r.map_err(|e| format!("{}: {}", e.name, e.detail))?;
    }
    let mut now = 0;
    while now < 60_000_000 {
        now += TICK;
        let _ = b.start(Vec::new());
        if let Some((_, r)) = b.step(now).into_iter().find(|(i, _)| *i == walk) {
            // The answer's words, as the world's answer reads them for a walk refused a place (`Bodies::no_spot`).
            return r.map_err(|name| match b.no_spot.get(&walk) {
                Some(said) => format!("{}: {}", said.name, said.detail),
                None => name,
            });
        }
    }
    Err("no answer within 60 s".to_owned())
}

#[test]
#[ignore = "needs the generated Eden 2026 facts file (see the module doc)"]
fn i8950_a_large_soul_asking_to_go_upstairs_in_a_cottage_is_told_why_and_what_next() {
    let text = facts();
    let im = import_eden::load(&text).unwrap();
    let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
    let next = im.tree.to_state().next;
    let mut town = Town::new(
        im.tree,
        im.nodes["ground"],
        Doors::new(header, im.rules, next),
    )
    .unwrap();
    town.prepare_classes([Size::Standard, Size::Large]).unwrap();
    // The first cottage where a large body stands on both floors: only the stair keeps it below.
    let (cottage, down, up, from, to) = cottages(&town)
        .into_iter()
        .find_map(|(c, down, up)| {
            Some((
                c,
                down,
                up,
                stand_on(&town, Size::Large, down)?,
                stand_on(&town, Size::Large, up)?,
            ))
        })
        .expect("a cottage whose two floors each hold a large body");
    drop(town);
    println!(
        "cottage {} (floors {} and {}): from {from:?} to {to:?}",
        replica::world_model::show(cottage),
        replica::world_model::show(down),
        replica::world_model::show(up)
    );
    let large = walk_up(&text, Size::Large, down, from, up, to);
    println!("LARGE: {large:?}");
    let standard = walk_up(&text, Size::Standard, down, from, up, to);
    println!("STANDARD: {standard:?}");
    standard.expect("a standard body walks up the same stair");
    let e = large.expect_err("a large body is told it cannot go up");
    for words in [
        "spot-none-free: it cannot be reached by this body",
        "link-too-narrow",
        "the flight of stairs is 950 mm wide",
        "a large body is 1000 mm wide, 1120 mm with its clearance",
        "next: no way there fits a large body, so walk somewhere else, or wear a smaller body: act life:wear <preset>, a smaller one",
    ] {
        assert!(e.contains(words), "the answer says \"{words}\": {e}");
    }
    assert!(!e.contains("the stairs is"), "{e}");
}
