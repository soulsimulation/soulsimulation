//! Trial only (#9127): every crossing of Eden and Mars as exported, for a body of every size, read by its ends and with
//! the whole-body check: is it the same to the last digit with the new rule for a step within a floor as without it?
#![allow(clippy::all, clippy::disallowed_methods, dead_code)]
mod common;

use common::yard::read;
use import_eden::{F_DEF, Import};
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::sizes::Size;
use sim::links::Link;
use sim::routes::ALL;
use std::collections::BTreeMap;
use std::sync::atomic::Ordering::SeqCst;

fn def(im: &Import, id: Id) -> String {
    match (im.tree.handle(id).and_then(|h| im.tree.node(h))).and_then(|n| n.fields().get(&F_DEF)) {
        Some(Value::Bytes(d)) => String::from_utf8_lossy(d).into_owned(),
        _ => "?".into(),
    }
}

#[test]
#[ignore = "trial only"]
fn as_before() {
    let mut differ = 0;
    for world in ["mars-two", "eden-2026"] {
        let path = format!("{}/../../../.local/import-eden/{world}.facts.json", env!("CARGO_MANIFEST_DIR"));
        let im = import_eden::load(&std::fs::read_to_string(path).unwrap()).unwrap();
        for size in [Size::Small, Size::Standard, Size::Medium, Size::Large, Size::Giant] {
            for room in [false, true] {
                let of = |old: bool| {
                    sim::links::OLD.store(old, SeqCst);
                    let (map, bs) = read(&im, size, room);
                    let links: BTreeMap<(Id, Id), Link> =
                        bs.iter().flat_map(|b| b.links.iter().map(|l| ((b.thing, l.id), l.clone()))).collect();
                    (map.counts(), map.parts(ALL), links)
                };
                let (a, b) = (of(true), of(false));
                let mut n = 0;
                for k in a.2.keys().chain(b.2.keys().filter(|k| !a.2.contains_key(k))) {
                    let (x, y) = (a.2.get(k).map(|l| format!("{l:?}")), b.2.get(k).map(|l| format!("{l:?}")));
                    if x != y {
                        n += 1;
                        let of = |l: Option<&Link>| l.map(|l| (l.kind, l.blocked, l.kept, l.line.clone()));
                        println!("DIFFERS {world} {size:?} room {room} {}: {:?} -> {:?}", def(&im, k.0), of(a.2.get(k)), of(b.2.get(k)));
                    }
                }
                differ += n;
                println!(
                    "SAME {world} {size:?} room {room}: {} crossings, {n} differ; the map's pieces, portals and links {:?} {:?}; its parts {}",
                    a.2.len(), a.0, b.0, if a.1 == b.1 { "the same" } else { "DIFFER" }
                );
            }
        }
    }
    println!("SAME in all: {differ} differ");
}
