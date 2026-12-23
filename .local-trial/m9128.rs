#![allow(dead_code)]
mod common;
use import_eden::{F_DEF, Import};
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::sizes::Size;
use replica::pose::Vec3;
use sim::ground::OpenGround;
use sim::ground::scene::{About, Scene, solids_under};
use sim::links::{Building, Kind, swept};
use sim::routes::Map;
use std::time::Instant;

fn exported(file: &str) -> Import {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.local/import-eden").join(file);
    import_eden::load(&std::fs::read_to_string(path).expect("export the world's facts first")).expect("loads")
}
const WORLDS: [(&str, &str); 2] = [("Eden", "eden-2026.facts.json"), ("Mars", "mars-two.facts.json")];

type Bb = [i64; 4];
fn bb(ps: impl Iterator<Item = [i64; 2]>, by: i64) -> Option<Bb> {
    ps.fold(None, |b: Option<Bb>, [x, z]| Some(b.map_or([x, z, x, z], |b| [b[0].min(x), b[1].min(z), b[2].max(x), b[3].max(z)])))
        .map(|b| [b[0] - by, b[1] - by, b[2] + by, b[3] + by])
}
fn read(im: &Import, size: Size, room: bool) -> (Map, Vec<Building>, u128) {
    let ground = im.nodes["ground"];
    let scene = Scene::of(&im.tree, ground).expect("the open ground");
    let tops = (scene.terrain.as_ref()).map(|t| t.with_tops(&[&scene.covers[..], &scene.tops[..]].concat()));
    let mut open = OpenGround::prepare(&scene, size.radius_mm()).expect("prepared");
    if let Some(t) = scene.terrain {
        open = open.on(t);
    }
    let cuts = open.cut_all(4);
    let mut best = u128::MAX;
    let mut out = None;
    for _ in 0..3 {
        let t0 = Instant::now();
        let (map, mut bs, joins) =
            Map::build_cut(&im.tree, ground, size, &|_| 0, &open, tops.as_ref(), &cuts, 1, room).expect("the map");
        for (i, l) in joins {
            bs[i].join(l);
        }
        best = best.min(t0.elapsed().as_micros());
        out = Some((map, bs));
    }
    let (m, b) = out.unwrap();
    (m, b, best)
}
fn def(im: &Import, id: Id) -> String {
    match im.tree.handle(id).and_then(|h| im.tree.node(h)).and_then(|n| n.fields().get(&F_DEF)) {
        Some(Value::Bytes(d)) => String::from_utf8_lossy(d).into_owned(),
        _ => "?".into(),
    }
}
#[test]
#[ignore]
fn both_ways() {
    for (world, file) in WORLDS {
        let im = exported(file);
        let gh = im.tree.handle(im.nodes["ground"]).unwrap();
        let about = About::of(&im.tree, gh);
        for size in Size::ALL {
            let (_, bs, _) = read(&im, size, false);
            let (mut walked, mut with, mut alone, mut mixed) = (0, 0, 0, 0);
            let r = size.radius_mm();
            for b in &bs {
                let Some(h) = im.tree.handle(b.thing).filter(|h| *h != gh) else { continue };
                let own = solids_under(&im.tree, h, gh).unwrap();
                for l in &b.links {
                    if l.kind == Kind::Doorway || l.blocked.is_some() || l.line.is_empty() || b.loose.iter().any(|k| k.link == l.id && k.stair.is_none()) { continue; }
                    walked += 1;
                    let line: Vec<Vec3> = l.line.iter().map(|p| b.place.point(*p).unwrap()).collect();
                    let near = bb(line.iter().map(|p| [p.x, p.z]), (r + 60) * 1000).unwrap();
                    let mut all = own.clone();
                    about.boxes(h, near, &mut all).unwrap();
                    let wide = swept::worst(&line, &all, (r + 60) * 1000);
                    let bare = swept::worst(&line, &all, r * 1000);
                    // The body alone, with what carries it still told by the wider reach.
                    let way = swept::in_the_way(&line, &all, r * 1000);
                    let third = way.iter().filter(|m| !swept::carries(&line, &all[m.solid], (r + 60) * 1000)).count();
                    mixed += usize::from(third > 0);
                    with += usize::from(wide.is_some());
                    alone += usize::from(bare.is_some());
                    if wide.is_none() && bare.is_none() { continue; }
                    let left = wide.map_or("-".into(), |d| format!("{}", 60 - d / 1000));
                    println!("BOTH {world} {size:?} {:?} of {} at {}: with 60 mm {:?}, body alone {:?}, room left {left} mm, width {}", l.kind, def(&im, b.thing),
                        b.place.position_of(l.line[0]), wide.map(|d| d / 1000), bare.map(|d| d / 1000), l.width);
                }
            }
            println!("BOTH-COUNT {world} {size:?}: {walked} crossings walked or climbed; no room with 60 mm {with}, for the body alone {alone}, for the body alone carried as with 60 mm {mixed}");
        }
    }
}
trait At { fn position_of(&self, p: replica::pose::Vec3) -> String; }
impl At for sim::ground::scene::Xform {
    fn position_of(&self, p: replica::pose::Vec3) -> String {
        let q = self.point(p).unwrap();
        format!("({}, {}, {})", q.x / 1000, q.y / 1000, q.z / 1000)
    }
}
