#![allow(dead_code)]
mod common;
use import_eden::{F_DEF, Import};
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::sizes::Size;
use replica::pose::Vec3;
use sim::ground::OpenGround;
use sim::ground::scene::{Scene, Solid, solids_under};
use sim::links::swept::{carries, depth, in_the_way, met, no_room};
use sim::links::{Building, Kind};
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
/// Feet's height over the box's top and under its underside at the point of the line nearest its middle, mm.
fn heights(line: &[Vec3], s: &Solid) -> String {
    let c = [s.ring.iter().map(|p| p[0]).sum::<i64>() / 4, s.ring.iter().map(|p| p[1]).sum::<i64>() / 4];
    let mut best = (i128::MAX, 0);
    for w in line.windows(2) {
        for k in 0..=100 {
            let f = |a: i64, b: i64| a + (b - a) * k / 100;
            let (x, y, z) = (f(w[0].x, w[1].x), f(w[0].y, w[1].y), f(w[0].z, w[1].z));
            let d = i128::from(x - c[0]).pow(2) + i128::from(z - c[1]).pow(2);
            if d < best.0 { best = (d, y); }
        }
    }
    format!("box {} mm high, from {} to {} mm over the feet beside its middle", (s.y1 - s.y0) / 1000, (s.y0 - best.1) / 1000, (s.y1 - best.1) / 1000)
}
#[test]
#[ignore]
fn freed() {
    for (world, file) in WORLDS {
        let im = exported(file);
        let gh = im.tree.handle(im.nodes["ground"]).unwrap();
        let things: Vec<(Id, Vec<Solid>)> = im.tree.children(gh).unwrap().iter()
            .map(|&c| (im.tree.node(c).unwrap().id(), solids_under(&im.tree, c, gh).unwrap_or_default())).collect();
        for size in Size::ALL {
            let r = size.radius_mm();
            let (own, wide) = (r * 1000, (r + 60) * 1000);
            let (a, b) = (read(&im, size, false), read(&im, size, true));
            let (mut nw, mut no, mut freed, mut lines, mut shut, mut kept) = (0, 0, 0, 0, 0, 0);
            for (x, y) in a.iter().zip(&b) {
                for l in &x.links {
                    if !matches!(l.kind, Kind::Stairs | Kind::Ramp | Kind::Ladder | Kind::Step) || l.blocked.is_some() || l.line.is_empty() { continue; }
                    lines += 1;
                    if let Some(m) = y.link(l.id) { shut += usize::from(m.blocked.is_some()); kept += usize::from(m.kept.is_some()); }
                    let line: Vec<Vec3> = l.line.iter().map(|p| x.place.point(*p).unwrap()).collect();
                    let (x0, x1) = (line.iter().map(|p| p.x).min().unwrap() - wide, line.iter().map(|p| p.x).max().unwrap() + wide);
                    let (z0, z1) = (line.iter().map(|p| p.z).min().unwrap() - wide, line.iter().map(|p| p.z).max().unwrap() + wide);
                    let near: Vec<(Id, Solid)> = things.iter().flat_map(|(id, ss)| ss.iter().map(|s| (*id, s.clone()))).filter(|(_, s)| {
                        s.ring.iter().any(|p| p[0] >= x0) && s.ring.iter().any(|p| p[0] <= x1) && s.ring.iter().any(|p| p[1] >= z0) && s.ring.iter().any(|p| p[1] <= z1)
                    }).collect();
                    let boxes: Vec<Solid> = near.iter().map(|(_, s)| s.clone()).collect();
                    let way: Vec<usize> = in_the_way(&line, &boxes, wide).iter().map(|m| m.solid).collect();
                    let stays = no_room(&line, &boxes, r).is_some();
                    assert!(!stays || !way.is_empty(), "refused now, and not before");
                    let at = format!("{:?} of {} at {:?}", l.kind, def(&im, x.thing), [line[0].x / 1000, line[0].y / 1000, line[0].z / 1000]);
                    for m in met(&line, &boxes, own) {
                        let s = &boxes[m.solid];
                        let (co, cw) = (carries(&line, s, own), carries(&line, s, wide));
                        if co != cw {
                            println!("CARRY {world} {size:?} {at}: a box of {}: carried by the body alone {co}, with the 60 mm {cw}; {}; the body {} mm into it", def(&im, near[m.solid].0), heights(&line, s), depth(&line, s, own) / 1000);
                        }
                    }
                    nw += usize::from(!way.is_empty());
                    no += usize::from(stays);
                    if !way.is_empty() && !stays {
                        freed += 1;
                        for k in &way {
                            let s = &boxes[*k];
                            println!("FREED {world} {size:?} {at}: {} mm to spare beside a box of {}; {}; met by the body alone {}", 60 - depth(&line, s, wide) / 1000, def(&im, near[*k].0), heights(&line, s), !met(&line, std::slice::from_ref(s), own).is_empty());
                        }
                    }
                }
            }
            println!("COUNT {world} {size:?}: {lines} crossings; with the 60 mm {nw} without room, with the body alone {no}, freed {freed}; as read: {shut} refused, {kept} kept");
        }
    }
}
