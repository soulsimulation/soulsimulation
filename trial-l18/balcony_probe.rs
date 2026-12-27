//! Probe (not for main): a made-up house in a hollow, with and without a balcony over its front door.
mod common;
use common::{id, stand, walk};
use import_eden::FLOOR;
use replica::ids::Id;
use replica::pose::Vec3;
use replica::world_model::plain;
use sim::host::Runner;

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
fn b64(b: &[u8]) -> String {
    let mut o = String::new();
    for c in b.chunks(3) {
        let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        for k in 0..4 {
            o.push(if k <= c.len() { char::from(B64[(n >> (18 - 6 * k)) as usize & 63]) } else { '=' });
        }
    }
    o
}

/// Tiles of 16 m, a height each metre: `depth` mm down round the house, 0.4 a metre up to level ground.
fn ground(depth: i64) -> String {
    let h = |x: i64, z: i64| {
        let out = (x.abs() - 6).max(z.abs() - 6).max(0);
        -((depth - 400 * out).max(0)) as i32
    };
    let mut tiles = Vec::new();
    for tz in -2..2 {
        for tx in -2..2 {
            let mut b = Vec::new();
            for j in 0..17 {
                for i in 0..17 {
                    b.extend(h(tx * 16 + i, tz * 16 + j).to_le_bytes());
                }
            }
            tiles.push(format!(r#"{{"tx":{tx},"tz":{tz},"heights":"{}","classes":"{}"}}"#, b64(&b), b64(&[0u8; 256])));
        }
    }
    format!(r#"{{"tileM":16,"tiles":[{}]}}"#, tiles.join(","))
}

/// What the house has besides its two floors, its walls and its front door.
#[derive(Clone, Copy, Debug, Default)]
struct With {
    porch: bool,
    top: bool,
    rails: bool,
    door: bool,
    /// No wall over the front door.
    no_head: bool,
}

/// `up`: the upper floor's height over the house's foot, mm.
fn house(depth: i64, up: i64, w: With) -> String {
    let wall = up - 100;
    let mut solids = vec![
        format!("[-2550,2890,1950,110,0,0,{wall}]"),
        format!("[2550,2890,1950,110,0,0,{wall}]"),
        format!("[0,2890,600,110,0,2200,{wall}]"),
        format!("[0,-2890,4500,110,0,0,{wall}]"),
        format!("[-4390,0,110,2780,0,0,{wall}]"),
        format!("[4390,0,110,2780,0,0,{wall}]"),
        format!("[0,-2890,4500,110,0,{wall},{}]", 2 * wall),
        format!("[1415,2890,3085,110,0,{wall},{}]", 2 * wall),
        format!("[-3585,2890,915,110,0,{wall},{}]", 2 * wall),
        format!("[-2170,2890,500,110,0,{},{}]", wall + 2200, 2 * wall),
    ];
    if w.no_head {
        solids.remove(2);
    }
    let floor = |l: i64, y: i64, z: [i64; 2], x: i64| {
        format!(r#"{{"level":{l},"y":{y},"polygon":[[-{x},{}],[{x},{}],[{x},{}],[-{x},{}]]}}"#, z[0], z[0], z[1], z[1])
    };
    let mut floors = vec![floor(0, 100, [-2780, 2780], 4280), floor(1, up, [-2780, 2780], 4280)];
    if w.porch {
        floors.push(floor(0, 100, [3000, 4600], 4400));
    }
    if w.top {
        floors.push(floor(1, up, [3000, 4600], 4400));
    }
    if w.rails {
        let hi = up + 1000;
        solids.push(format!("[0,4600,4400,30,0,{up},{hi}]"));
        solids.push(format!("[-4400,3800,30,800,0,{up},{hi}]"));
        solids.push(format!("[4400,3800,30,800,0,{up},{hi}]"));
    }
    let room = |n: &str, l: i64, y: i64| {
        format!(r#"{{"id":"{n}","name":"{n}","floor":{l},"pose":[0,{y},0,0],"height":2600,"polygon":[[-4280,-2780],[4280,-2780],[4280,2780],[-4280,2780]]}}"#)
    };
    let open = |n: &str, x: i64, l: i64, from: &str, wide: i64| {
        format!(r#"{{"id":"{n}","kind":"arch","at":[{x},2890],"yaw":0,"width":{wide},"height":2100,"level":{l},"from":"{from}","to":"outside"}}"#)
    };
    let mut openings = vec![open("front", 0, 0, "r0", 1200)];
    if w.door {
        openings.push(open("balcony", -2170, 1, "r1", 1000));
    }
    let square = "[[-30000,-30000],[30000,-30000],[30000,30000],[-30000,30000]]";
    format!(
        r#"{{"format":"souls/import-eden/1","kinds":[{{"ref":"core-house@1","hash":"{}","name":"core:house","form":"point"}}],
        "things":[{{"id":"house","def":"core-house@1","ref":"core-house@1","parent":null,"pose":[0,-{depth},0,0],
        "world":[0,-{depth},0,0],"scale_ppm":1000000,"name":"house","solids":[{}],"floors":[{}],"rooms":[{},{}],"openings":[{}]}}],
        "doors":[],"places":[{{"id":"p","name":"yard","kind":"zone","of":"area","polygon":{square}}}],"bake":{{}},"byRef":{{}},"ground":{}}}"#,
        "ab".repeat(32),
        solids.join(","),
        floors.join(","),
        room("r0", 0, 100),
        room("r1", 1, up),
        openings.join(","),
        ground(depth)
    )
}

/// How a walk from the level ground into the lower room is answered.
fn walked(depth: i64, up: i64, w: With) -> String {
    let im = import_eden::load(&house(depth, up, w)).expect("the house loads");
    let (mut t, nodes) = common::town_of(im, b"souls/balcony-probe/1");
    let floor: Id = {
        let tree = &t.tree;
        let kids = tree.children(tree.handle(nodes["house"]).unwrap()).unwrap();
        let floors = kids.iter().filter_map(|&c| tree.node(c));
        let mut floors = floors.filter(|n| plain(n.kind().as_str()) == FLOOR);
        floors.next().expect("a floor").id()
    };
    let me = stand(&t, id(1), nodes["ground"], Vec3::new(0, 0, 14_000_000));
    let mut c = Runner::new(50_000);
    match walk(&mut c, &mut t, me, 1_400_000, floor, Vec3::new(1_000_000, 100_000, 0)) {
        Ok(_) => "goes in".to_owned(),
        Err(e) => format!("{}: {}", e.name, e.detail.chars().take(110).collect::<String>()),
    }
}

#[test]
fn balcony_probe() {
    let all = |porch, top, rails, no_head| With { porch, top, rails, door: top, no_head };
    let cases = [
        ("no porch, no balcony", all(false, false, false, false)),
        ("no porch, no balcony, no wall over the door", all(false, false, false, true)),
        ("no porch, balcony, no wall over the door", all(false, true, true, true)),
        ("porch, balcony with rails", all(true, true, true, false)),
        ("porch, balcony without rails", all(true, true, false, false)),
    ];
    for up in [2_900, 3_100] {
        for depth in [0, 200, 290, 310, 500, 1_000, 1_081, 1_099, 1_114, 1_190, 1_210, 2_000, 4_300, 4_500] {
            for (what, w) in cases {
                println!("BALCONY up {up} depth {depth} | {what} | {}", walked(depth, up, w));
            }
        }
    }
}
