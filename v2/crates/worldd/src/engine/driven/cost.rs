//! TRIAL, never merged: what a step costs with many who sit, in the small town. `TOWN_FACTS` names the facts.
#![allow(clippy::disallowed_methods)]
use super::*;
use replica::ids::{Minter, Scope};
use replica::pose::{Frame, Pose as At, Quat, Support};
use std::time::Instant;

#[test]
#[ignore = "a measure"]
fn what_those_who_sit_cost_a_step() {
    let text = std::fs::read_to_string(std::env::var("TOWN_FACTS").unwrap()).unwrap();
    let im = import_eden::load(&text).unwrap();
    let (tree, ground) = (im.tree, im.nodes["ground"]);
    let kinds = format!("{}/../../../content/kinds", env!("CARGO_MANIFEST_DIR"));
    let mut found = Vec::new();
    let mut dirs = vec![std::path::PathBuf::from(kinds)];
    while let Some(dir) = dirs.pop() {
        for p in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().is_some_and(|x| x == "json")
                && let Ok(v) = replica::rules::json::parse(&std::fs::read_to_string(&p).unwrap())
                && let Some(kind) = v.get("kind").and_then(Json::str).map(str::to_owned)
            {
                found.push((kind, v));
            }
        }
    }
    let entries = Arc::new(Json::Obj(found));
    let (mut e, _, _, _) = super::super::turning::support_tests::fixture(None, 400_000);
    e.update_loads(&entries, super::super::Stated::read(&entries));
    let points = e.slot_points();
    let mut places = Vec::new();
    for id in im.nodes.values() {
        places.extend((1..=4).filter(|s| points(&tree, *id, *s).is_some()).map(|s| (*id, s)));
    }
    println!("COST {} nodes, {} places to be in", im.nodes.len(), places.len());
    for _ in 0..3 {
        let t = Instant::now();
        let copy = tree.frozen();
        let us = t.elapsed().as_micros();
        drop(copy);
        println!("COST the world copied: {us} us, and {} us with letting it go", t.elapsed().as_micros());
    }
    let mut mint = Minter::new(Scope([0x49; 16]));
    for n in [100, 300, 1000] {
        let mut c = Controller::new();
        for &(node, slot) in places.iter().cycle().take(n) {
            let moved = sim::mover::Body {
                height_mm: 1750,
                id: mint.mint().unwrap(),
                pose: At {
                    frame: Frame { node, slot: Some(slot) },
                    position: Vec3::ZERO,
                    orientation: Quat::IDENTITY,
                    support: Support::Surface { surface: ground, height: 0 },
                },
                linear: Vec3::ZERO,
                piece: 0,
                tri: 0,
            };
            c.add(super::super::turning::support_tests::humanoid(), moved).unwrap();
        }
        e.road.points = None;
        let t = Instant::now();
        let before = e.on_things(&tree, &c, (ground, None), 0);
        let read = t.elapsed().as_micros();
        e.road.ground = Some((ground, 0, Surface::new(ground, Vec::new()), None));
        let t = Instant::now();
        e.look_upon(&tree, &c, 0);
        let first = t.elapsed().as_micros();
        let t = Instant::now();
        for _ in 0..20 {
            e.look_upon(&tree, &c, 0);
        }
        assert_eq!(e.road.upon, before);
        println!(
            "COST {n} who sit, {} of them on things on the ground: {read} us each step as it was, now {first} us once and {} us each step after",
            before.len(),
            t.elapsed().as_micros() / 20
        );
    }
}
