#![allow(dead_code)]
mod common;
use import_eden::{F_DEF, Import};
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::sizes::Size;
use sim::ground::OpenGround;
use sim::ground::scene::Scene;
use sim::links::Building;
use sim::links::last_way::{kept_ways, own_ways};
use sim::routes::Map;

const WORLDS: [(&str, &str); 2] = [("Eden", "eden-2026.facts.json"), ("Mars", "mars-two.facts.json")];
fn exported(file: &str) -> Import {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.local/import-eden").join(file);
    import_eden::load(&std::fs::read_to_string(path).expect("export the world's facts first")).expect("loads")
}
fn read(im: &Import, size: Size, room: bool) -> Vec<Building> {
    let ground = im.nodes["ground"];
    let scene = Scene::of(&im.tree, ground).expect("the open ground");
    let tops = (scene.terrain.as_ref()).map(|t| t.with_tops(&[&scene.covers[..], &scene.tops[..]].concat()));
    let mut open = OpenGround::prepare(&scene, size.radius_mm()).expect("prepared");
    if let Some(t) = scene.terrain { open = open.on(t); }
    let cuts = open.cut_all(4);
    let (_, mut bs, joins) = Map::build_cut(&im.tree, ground, size, &|_| 0, &open, tops.as_ref(), &cuts, 4, room).expect("the map");
    for (i, l) in joins { bs[i].join(l); }
    bs
}
fn def(im: &Import, id: Id) -> String {
    match im.tree.handle(id).and_then(|h| im.tree.node(h)).and_then(|n| n.fields().get(&F_DEF)) {
        Some(Value::Bytes(d)) => String::from_utf8_lossy(d).into_owned(),
        _ => "?".into(),
    }
}
#[test]
#[ignore]
fn own() {
    for (world, file) in WORLDS {
        let im = exported(file);
        for size in Size::ALL {
            let bs = read(&im, size, true);
            let bare = bs.iter().filter(|b| b.floors.is_empty()).count();
            let (kept, own) = (kept_ways(&bs), own_ways(&im.tree, &bs).unwrap());
            println!("COUNT {world} {size:?}: {} things with crossings, {bare} with no floor; {} kept, {} through their own thing", bs.len(), kept.len(), own.len());
            for w in own {
                println!("OWN {world} {size:?} {}: {w}", def(&im, w.thing));
            }
            assert!(own_ways(&im.tree, &read(&im, size, false)).unwrap().is_empty());
        }
    }
}
