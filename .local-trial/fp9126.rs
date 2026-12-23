#![allow(dead_code)]
mod common;
use import_eden::Import;
use replica::kinds::sizes::Size;
use sim::ground::OpenGround;
use sim::ground::scene::Scene;
use sim::links::{Building, Link};
use sim::routes::{ALL, Map};
use std::hash::{Hash, Hasher};
const SIZES: [Size; 3] = [Size::Small, Size::Standard, Size::Medium];
#[derive(Clone)]
struct Way {
    name: &'static str,
    kind: &'static str,
    levels: [i64; 2],
    path: Vec<[i64; 2]>,
    width: i64,
    y: [i64; 2],
}

fn stairs(name: &'static str, levels: [i64; 2], path: [[i64; 2]; 2], y: [i64; 2]) -> Way {
    Way {
        name,
        kind: "stairs",
        levels,
        path: path.to_vec(),
        width: 1100,
        y,
    }
}

#[derive(Clone, Default)]
struct Thing {
    name: &'static str,
    at: [i64; 2],
    floors: Vec<(i64, i64, [i64; 2], [i64; 2])>,
    ways: Vec<Way>,
    solids: Vec<&'static str>,
}

fn yard(things: &[Thing]) -> Import {
    let square = "[[-40000, -40000], [40000, -40000], [40000, 40000], [-40000, 40000]]";
    let hash = "ab".repeat(32);
    let mut rows = vec![format!(
        r#"{{"id": "yard", "def": "yard@1", "ref": "yard@1", "parent": null, "pose": [0, 0, 0, 0],
            "scale_ppm": 1000000, "name": "yard", "shape": {{"area": {square}}}}}"#
    )];
    for t in things {
        let floors: Vec<String> = (t.floors.iter())
            .map(|(l, y, [x0, x1], [z0, z1])| {
                format!(
                    r#"{{"level": {l}, "y": {y}, "polygon": [[{x0}, {z0}], [{x1}, {z0}], [{x1}, {z1}], [{x0}, {z1}]]}}"#
                )
            })
            .collect();
        let ways: Vec<String> = (t.ways.iter())
            .map(|w| {
                format!(
                    r#"{{"id": "{}", "kind": "{}", "from": {}, "to": {}, "path": {:?}, "width": {}, "y0": {}, "y1": {}}}"#,
                    w.name, w.kind, w.levels[0], w.levels[1], w.path, w.width, w.y[0], w.y[1]
                )
            })
            .collect();
        rows.push(format!(
            r#"{{"id": "{n}", "def": "house@1", "ref": "house@1", "parent": null, "pose": [{}, 0, {}, 0],
                "scale_ppm": 1000000, "name": "{n}", "floors": [{}], "stairs": [{}], "solids": [{}]}}"#,
            t.at[0],
            t.at[1],
            floors.join(", "),
            ways.join(", "),
            t.solids.join(", "),
            n = t.name,
        ));
    }
    let text = format!(
        r#"{{"format": "souls/import-eden/1", "world": "last-way",
            "kinds": [{{"ref": "yard@1", "hash": "{hash}", "name": "test:yard", "form": "area"}},
                      {{"ref": "house@1", "hash": "{hash}", "name": "test:house", "form": "point"}}],
            "things": [{}], "doors": [],
            "places": [{{"id": "yard.area", "of": "area", "kind": "square", "name": "the yard", "polygon": {square}}}],
            "bake": {{}}, "byRef": {{}}}}"#,
        rows.join(", ")
    );
    import_eden::load(&text).expect("the yard loads")
}

fn read(im: &Import, size: Size, room: bool) -> (Map, Vec<Building>) {
    let ground = im.nodes["ground"];
    let scene = Scene::of(&im.tree, ground).expect("the open ground");
    let tops = (scene.terrain.as_ref())
        .map(|t| t.with_tops(&[&scene.covers[..], &scene.tops[..]].concat()));
    let mut open = OpenGround::prepare(&scene, size.radius_mm()).expect("prepared");
    if let Some(t) = scene.terrain {
        open = open.on(t);
    }
    let cuts = open.cut_all(4);
    let (map, mut bs, joins) = Map::build_cut(
        &im.tree,
        ground,
        size,
        &|_| 0,
        &open,
        tops.as_ref(),
        &cuts,
        4,
        room,
    )
    .expect("the map");
    for (i, l) in joins {
        bs[i].join(l);
    }
    (map, bs)
}

fn loft() -> Thing {
    Thing {
        name: "loft",
        floors: vec![(1, 3000, [0, 4000], [-1500, 1500])],
        ways: vec![stairs("a", [0, 1], [[-4000, 0], [0, 0]], [0, 3000])],
        ..Thing::default()
    }
}

fn right() -> Way {
    stairs("b", [0, 1], [[8000, 0], [4000, 0]], [0, 3000])
}

const POST_A: &str = "[-2000, 388, 50, 50, 0, 0, 3500]";
const POST_UP: &str = "[2500, 388, 50, 50, 0, 3000, 6500]";
fn tower() -> Thing {
    let storey = |l: i64| (l, 3000 * l, [0, 4000], [-1500, 1500]);
    let mut second = stairs("second", [1, 2], [[500, -900], [3500, -900]], [3000, 6000]);
    let mut third = stairs("third", [2, 3], [[3500, 900], [500, 900]], [6000, 9000]);
    (second.width, third.width) = (800, 800);
    Thing {
        name: "tower",
        floors: vec![storey(1), storey(2), storey(3)],
        ways: vec![
            stairs("first", [0, 1], [[-4000, 0], [0, 0]], [0, 3000]),
            second,
            third,
        ],
        solids: vec![
            POST_A,
            "[2000, -512, 50, 50, 0, 3000, 6500]",
            "[2000, 512, 50, 50, 0, 6000, 9500]",
        ],
        ..Thing::default()
    }
}

fn house_and_roof() -> [Thing; 2] {
    let mut house = Thing {
        name: "house",
        ..loft()
    };
    let up = stairs("up", [1, 2], [[1000, 0], [4000, 0]], [3000, 6000]);
    house.ways.push(up);
    house.solids = vec![POST_A, POST_UP];
    let roof = Thing {
        name: "roof",
        at: [4000, 0],
        floors: vec![(1, 6000, [0, 4000], [-1500, 1500])],
        ..Thing::default()
    };
    [house, roof]
}

fn exported(file: &str) -> Import {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../.local/import-eden")
        .join(file);
    let text = std::fs::read_to_string(path).expect("export the world's facts first");
    import_eden::load(&text).expect("the world loads")
}

fn mars_with_the_old_table() -> Import {
    use import_eden::json::{Json, parse};
    let mut all = parse(&text("mars-two.facts.json")).expect("the campus's facts");
    let Json::Obj(top) = &mut all else {
        panic!("the facts are an object")
    };
    let things = top.iter_mut().find(|(k, _)| k == "things").expect("things");
    let Json::Arr(things) = &mut things.1 else {
        panic!("the things are a list")
    };
    let table = |t: &&mut Json| {
        let def = t.get("def").and_then(Json::str);
        def.is_some_and(|d| d.starts_with("core-mars-projector-table@"))
    };
    let Some(Json::Obj(table)) = things.iter_mut().find(table) else {
        panic!("the projector table")
    };
    for (_, at) in (table.iter_mut()).filter(|(k, _)| k == "pose" || k == "world") {
        let old = [-13_445, 373, -18_459, 278_010];
        *at = Json::Arr(old.map(Json::Int).to_vec());
    }
    let mut out = String::new();
    testworld::write(&all, &mut out);
    import_eden::load(&out).expect("the campus with its old table loads")
}

fn text(file: &str) -> String {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.local/import-eden").join(file);
    std::fs::read_to_string(p).unwrap()
}
fn link(l: &Link) -> String {
    format!("{:?} {:?} {:?} {:?} {} {:?} {:?} {:?} {:?} {:?}", l.id, l.kind, l.nodes, l.owner, l.width, l.ends, l.line, l.door, l.blocked, l.holds)
}
fn building(b: &Building) -> String {
    let links: Vec<String> = b.links.iter().map(link).collect();
    let floors: Vec<String> = b.floors.iter().map(|(f, (y, p))| format!("{f:?} {y} {:?} {:?}", p.pieces, p.meets)).collect();
    let loose: Vec<String> = b.loose.iter().map(|l| {
        let st = l.stair.as_ref().map(|s| format!("{:?} {:?} {:?} {:?} {} {:?}", s.kind, s.from, s.line, s.top, s.half, s.holds));
        format!("{:?} {:?} {:?} {} {} {st:?}", l.link, l.end, l.across, l.width, l.radius)
    }).collect();
    format!("{:?} {links:?} {floors:?} {:?} {loose:?} {:?}", b.thing, b.place, b.feet)
}
fn print(what: &str, im: &Import) {
    for size in Size::ALL {
        let (map, bs) = read(im, size, false);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let mut n = 0;
        for b in &bs { let t = building(b); n += t.len(); t.hash(&mut h); }
        let (pieces, portals, links) = map.counts();
        for q in 0..pieces as u32 { let t = format!("{:?} {:?}", map.patch_of(q), map.piece(q)); n += t.len(); t.hash(&mut h); }
        let t = format!("{:?} {:?}", map.links(), map.parts(ALL)); n += t.len(); t.hash(&mut h);
        println!("FINGERPRINT {what} {size:?}: {} buildings, {pieces} pieces, {portals} portals, {links} links, {n} bytes: {:016x}", bs.len(), h.finish());
    }
}
#[test]
#[ignore]
fn print_off() {
    println!("WHOLE_BODY {}", sim::links::WHOLE_BODY);
    let w = testworld::generate(1, 0).unwrap();
    print("the test world", &import_eden::load(&w.text).unwrap());
    print("Eden", &exported("eden-2026.facts.json"));
    print("the Mars campus", &exported("mars-two.facts.json"));
}
fn cut(what: &str, im: &Import, sizes: &[Size]) -> usize {
    let mut all = 0;
    for &size in sizes {
        let (a, b) = (read(im, size, false).0.parts(ALL), read(im, size, true).0.parts(ALL));
        assert_eq!(a.len(), b.len());
        let n = a.iter().zip(&b).filter(|(a, b)| a != b).count();
        println!("CUT-OFF {what}, {size:?}: {n} of {} pieces of ground cut off by the room check", a.len());
        all += n;
    }
    all
}
#[test]
fn made_things_are_not_cut_off() {
    let std = [Size::Standard];
    let mut n = cut("CONTROL an open loft", &yard(&[loft()]), &std);
    let mut both = loft();
    both.ways.push(right());
    both.solids = vec![POST_A];
    n += cut("CONTROL a loft with a second way", &yard(&[both]), &std);
    assert_eq!(n, 0, "the controls");
    let mut one = loft();
    one.solids = vec![POST_A];
    n += cut("a loft with one way", &yard(&[one]), &std);
    n += cut("a tower", &yard(&[tower()]), &std);
    n += cut("a house and the roof beside it", &yard(&house_and_roof()), &std);
    assert_eq!(n, 0);
}
#[test]
#[ignore]
fn chibas_old_table_is_not_cut_off() {
    assert_eq!(cut("CONTROL Chiba today", &exported("mars-two.facts.json"), &[Size::Standard]), 0, "the control");
    assert_eq!(cut("Chiba's old table", &mars_with_the_old_table(), &[Size::Standard]), 0);
}
#[test]
#[ignore]
fn eden_is_not_cut_off() {
    assert_eq!(cut("Eden", &exported("eden-2026.facts.json"), &SIZES), 0);
}
