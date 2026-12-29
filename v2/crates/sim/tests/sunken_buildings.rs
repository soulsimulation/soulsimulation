//! #11408: a building is entered, and walked under, by the room there is over the ground it stands on: in a hollow, on a
//! terrace and on a slope as on level ground. Before, each of its boxes and upper floors asked by itself whether the
//! terrain or 0 lies nearer: in a house a metre down, the wall over the front door lay nearer 0 than its own ground,
//! counted as 1.1 m over it instead of 2.2 m, and the door was too narrow for everybody.
mod common;
use common::{floater, id, placed, stand, walk};
use import_eden::FLOOR;
use replica::ids::Id;
use replica::kinds::sizes::Build;
use replica::pose::Vec3;
use replica::world_model::plain;
use sim::host::Runner;

fn b64(b: &[u8]) -> String {
    const OF: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::new();
    for c in b.chunks(3) {
        let at = |k: usize| u32::from(c.get(k).copied().unwrap_or(0));
        let n = at(0) << 16 | at(1) << 8 | at(2);
        for k in 0..4 {
            o.push(match k <= c.len() {
                true => char::from(OF[(n >> (18 - 6 * k)) as usize & 63]),
                false => '=',
            });
        }
    }
    o
}

/// The terrain's height at (x, z), m to mm.
type Land = dyn Fn(i32, i32) -> i32;

/// Tiles of 16 m, 64 m across, a height each metre.
fn ground(land: &Land) -> String {
    let mut tiles = Vec::new();
    for tz in -2..2 {
        for tx in -2..2 {
            let mut b = Vec::new();
            for (j, i) in (0..17).flat_map(|j| (0..17).map(move |i| (j, i))) {
                b.extend(land(tx * 16 + i, tz * 16 + j).to_le_bytes());
            }
            let (heights, classes) = (b64(&b), b64(&[0u8; 256]));
            tiles.push(format!(
                r#"{{"tx":{tx},"tz":{tz},"heights":"{heights}","classes":"{classes}"}}"#
            ));
        }
    }
    format!(r#"{{"tileM":16,"tiles":[{}]}}"#, tiles.join(","))
}

/// `foot` mm high round the house, 0.4 a metre up or down to level ground at 0.
fn level_to(foot: i32) -> impl Fn(i32, i32) -> i32 {
    move |x, z| {
        let out = 400 * (x.abs() - 6).max(z.abs() - 6).max(0);
        foot.signum() * (foot.abs() - out).max(0)
    }
}

/// What a house of two floors has besides its walls and its front door (1.2 m wide, at x 0, z 2.89, onto z).
#[derive(Clone, Copy, Debug)]
struct House {
    /// The upper floor over the foot, mm.
    up: i64,
    /// Where the wall over the front door begins over the foot, mm, and how far it reaches along x: none where it
    /// would begin no lower than the storey above.
    head: (i64, [i64; 2]),
    /// How far a porch reaches before the front door, mm from the middle: 0 for none.
    porch: i64,
    /// The upper floor goes on over the front door as a balcony.
    balcony: bool,
    /// With rails.
    rails: bool,
}

const PLAIN: House = House {
    up: 2_900,
    head: (2_200, [-600, 600]),
    porch: 0,
    balcony: false,
    rails: false,
};

/// The world of one house `h` with its foot at `foot` mm, on `land`.
fn world(foot: i64, h: House, land: &Land) -> String {
    let (up, wall) = (h.up, h.up - 100);
    let (head, [x0, x1]) = h.head;
    let mut solids = vec![
        format!("[-2550,2890,1950,110,0,0,{wall}]"),
        format!("[2550,2890,1950,110,0,0,{wall}]"),
        format!("[0,-2890,4500,110,0,0,{}]", 2 * wall),
        format!("[-4390,0,110,2780,0,0,{wall}]"),
        format!("[4390,0,110,2780,0,0,{wall}]"),
        format!("[1415,2890,3085,110,0,{wall},{}]", 2 * wall),
        format!("[-3585,2890,915,110,0,{wall},{}]", 2 * wall),
        format!("[-2170,2890,500,110,0,{},{}]", wall + 2_200, 2 * wall),
    ];
    if head < wall {
        let (middle, half) = ((x0 + x1) / 2, (x1 - x0) / 2);
        solids.push(format!("[{middle},2890,{half},110,0,{head},{wall}]"));
    }
    let floor = |l: i64, y: i64, [z0, z1]: [i64; 2], x: i64| {
        format!(
            r#"{{"level":{l},"y":{y},"polygon":[[-{x},{z0}],[{x},{z0}],[{x},{z1}],[-{x},{z1}]]}}"#
        )
    };
    let inside = [-2_780, 2_780];
    let mut floors = vec![floor(0, 100, inside, 4_280), floor(1, up, inside, 4_280)];
    if h.porch > 0 {
        floors.push(floor(0, 100, [3_000, h.porch], 4_400));
    }
    if h.balcony {
        floors.push(floor(1, up, [3_000, 4_600], 4_400));
    }
    if h.rails {
        let hi = up + 1_000;
        solids.push(format!("[0,4600,4400,30,0,{up},{hi}]"));
        solids.push(format!("[-4400,3800,30,800,0,{up},{hi}]"));
        solids.push(format!("[4400,3800,30,800,0,{up},{hi}]"));
    }
    let room = |n: &str, l: i64, y: i64| {
        format!(
            r#"{{"id":"{n}","name":"{n}","floor":{l},"pose":[0,{y},0,0],"height":2600,
            "polygon":[[-4280,-2780],[4280,-2780],[4280,2780],[-4280,2780]]}}"#
        )
    };
    let open = |n: &str, x: i64, l: i64, from: &str, wide: i64| {
        format!(
            r#"{{"id":"{n}","kind":"arch","at":[{x},2890],"yaw":0,"width":{wide},"height":2100,"level":{l},
            "from":"{from}","to":"outside"}}"#
        )
    };
    let mut openings = vec![open("front", 0, 0, "r0", 1_200)];
    if h.balcony {
        openings.push(open("balcony", -2_170, 1, "r1", 1_000));
    }
    format!(
        r#"{{"format":"souls/import-eden/1","kinds":[{{"ref":"core-house@1","hash":"{}","name":"core:house","form":"point"}}],
        "things":[{{"id":"house","def":"core-house@1","ref":"core-house@1","parent":null,"pose":[0,{foot},0,0],
        "world":[0,{foot},0,0],"scale_ppm":1000000,"name":"house","solids":[{}],"floors":[{}],"rooms":[{},{}],"openings":[{}]}}],
        "doors":[],"places":[{{"id":"p","name":"yard","kind":"zone","of":"area",
        "polygon":[[-30000,-30000],[30000,-30000],[30000,30000],[-30000,30000]]}}],"bake":{{}},"byRef":{{}},"ground":{}}}"#,
        "ab".repeat(32),
        solids.join(","),
        floors.join(","),
        room("r0", 0, 100),
        room("r1", 1, up),
        openings.join(","),
        ground(land)
    )
}

/// Where a walk goes: into the lower room, or to a spot on the open ground, mm.
#[derive(Clone, Copy)]
enum To {
    Inside,
    Outside([i64; 2]),
}

/// How a walk from `from` (mm) on the open ground is answered.
fn walked(foot: i64, h: House, land: &Land, from: [i64; 2], to: To) -> Result<(), String> {
    let im = import_eden::load(&world(foot, h, land)).expect("the house loads");
    let (mut t, nodes) = common::town_of(im, b"souls/sunken-buildings/1");
    let lower: Id = {
        let kids = t
            .tree
            .children(t.tree.handle(nodes["house"]).unwrap())
            .unwrap();
        let mut floors = kids.iter().filter_map(|&c| t.tree.node(c));
        let floor = floors.find(|n| plain(n.kind().as_str()) == FLOOR);
        floor.expect("a floor").id()
    };
    let me = stand(
        &t,
        id(1),
        nodes["ground"],
        Vec3::new(from[0] * 1_000, 0, from[1] * 1_000),
    );
    let (node, at) = match to {
        To::Inside => (lower, Vec3::new(1_000_000, 100_000, 0)),
        To::Outside([x, z]) => (nodes["ground"], Vec3::new(x * 1_000, 0, z * 1_000)),
    };
    let went = walk(&mut Runner::new(50_000), &mut t, me, 1_400_000, node, at);
    went.map(|_| ())
        .map_err(|e| format!("{}: {}", e.name, e.detail))
}

const YARD: [i64; 2] = [0, 14_000];

/// Every house here is entered, at each height of its foot.
fn enter(houses: &[(&str, House)], feet: &[i64]) {
    let mut shut = Vec::new();
    for &foot in feet {
        for (what, h) in houses {
            for up in [2_900, 3_100] {
                let h = House { up, ..*h };
                if let Err(e) = walked(foot, h, &level_to(foot as i32), YARD, To::Inside) {
                    shut.push(format!(
                        "{what}, its foot at {foot} mm, its upper floor {up} mm over it: {e}"
                    ));
                }
            }
        }
    }
    assert!(shut.is_empty(), "nobody gets in:\n{}", shut.join("\n"));
}

fn houses() -> [(&'static str, House); 6] {
    let porch = House {
        porch: 4_600,
        ..PLAIN
    };
    let balcony = House {
        balcony: true,
        ..porch
    };
    let open = House {
        head: (i64::MAX, [0, 0]),
        ..PLAIN
    };
    [
        ("a plain house", PLAIN),
        ("only the storey above over the door", open),
        ("a porch", porch),
        ("a balcony over the porch", balcony),
        (
            "a balcony with rails over the porch",
            House {
                rails: true,
                ..balcony
            },
        ),
        (
            "a balcony with rails and no porch",
            House {
                rails: true,
                balcony: true,
                ..PLAIN
            },
        ),
    ]
}

#[test]
fn i11408_a_house_in_a_hollow_is_entered() {
    let feet = [
        0, -200, -290, -310, -500, -1_000, -1_081, -1_099, -1_114, -1_190, -1_210, -2_000, -4_300,
    ];
    enter(&houses(), &feet);
}

#[test]
fn i11408_a_house_on_a_terrace_is_entered() {
    enter(&houses(), &[200, 500, 1_100, 2_000, 4_300]);
}

/// The wall over the front door is one long beam, whose middle hangs over other ground than the door's.
#[test]
fn i11408_a_beam_over_a_door_on_a_slope_leaves_the_room_there_is_at_the_door() {
    // From 5 m on along x the land lies so much higher or lower than the house's foot.
    let bank = |foot: i32, by: i32| {
        move |x: i32, z: i32| match x >= 6 && z.abs() < 10 {
            true => foot + by,
            false => foot,
        }
    };
    let mut wrong = Vec::new();
    for foot in [-1_100, 0, 2_000] {
        for by in [-1_000, 1_000] {
            let land = bank(foot as i32, by);
            for (head, open) in [(2_200, true), (1_600, false)] {
                let beam = House {
                    head: (head, [-600, 15_000]),
                    ..PLAIN
                };
                if walked(foot, beam, &land, YARD, To::Inside).is_ok() != open {
                    let said = if open { "shut" } else { "open" };
                    wrong.push(format!(
                        "{head} mm of room is {said}: foot {foot}, the bank {by}"
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Under a balcony there is a way where a body fits, and none where it does not.
#[test]
fn i11408_the_way_under_a_balcony_is_as_open_in_a_hollow_as_on_level_ground() {
    for foot in [-2_000, -1_200, -1_100, -500, 0, 1_100] {
        let under = |up: i64| {
            let h = House {
                up,
                balcony: true,
                ..PLAIN
            };
            walked(
                foot,
                h,
                &level_to(foot as i32),
                YARD,
                To::Outside([3_000, 3_900]),
            )
        };
        assert_eq!(
            under(2_900),
            Ok(()),
            "under a balcony 2.9 m up, foot {foot}"
        );
        assert!(
            under(1_700).is_err(),
            "under a balcony 1.7 m up, foot {foot}"
        );
    }
}

/// What stands at 0 over a deep bed stays measured from 0 (#3227): the house on a pier, its deck the porch, is entered
/// from the shore, and its balcony is over the deck, not over the bed.
#[test]
fn i11408_a_house_on_a_pier_over_a_deep_bed_is_read_as_before() {
    let bed = |x: i32, z: i32| {
        if x.abs() < 12 && z.abs() < 12 {
            -3_000
        } else {
            0
        }
    };
    let pier = House {
        porch: 14_000,
        balcony: true,
        rails: true,
        ..PLAIN
    };
    assert_eq!(walked(0, pier, &bed, [0, 20_000], To::Inside), Ok(()));
    let low = House {
        up: 1_700,
        head: (1_600, [-600, 600]),
        ..pier
    };
    assert!(walked(0, low, &bed, [0, 20_000], To::Inside).is_err());
}

/// #11470: sand is spread before a front door over land that falls away from the house. Everybody goes out of the door,
/// down on the land, and in again: with legs, and hovering as high over the land as over the floor.
#[test]
fn i11470_a_door_onto_what_is_spread_over_lower_land_is_gone_through_both_ways() {
    let land = |_: i32, z: i32| -(400 * (z - 6)).clamp(0, 2_200);
    let ring = "[[-20000,3000],[20000,3000],[20000,28000],[-20000,28000]]";
    let sand = format!(
        r#""things":[{{"id":"sand","def":"core-house@1","ref":"core-house@1","parent":null,"pose":[0,0,0,0],
        "world":[0,0,0,0],"scale_ppm":1000000,"name":"sand","shape":{{"area":{ring}}},
        "floors":[{{"level":0,"y":15,"polygon":{ring}}}]}},"#
    );
    let text = world(0, PLAIN, &land).replacen(r#""things":["#, &sand, 1);
    for build in [Build::STANDARD, floater()] {
        let im = import_eden::load(&text).expect("the house loads");
        let (mut t, nodes) = common::town_of(im, b"souls/sunken-buildings/2");
        let (ground, over) = (nodes["ground"], build.hover_mm * 1_000);
        let floor: Id = {
            let kids = t.tree.children(t.tree.handle(nodes["house"]).unwrap());
            let mut kids = kids.unwrap().iter().filter_map(|&c| t.tree.node(c));
            let floor = kids.find(|n| plain(n.kind().as_str()) == FLOOR);
            floor.expect("a floor").id()
        };
        let mut r = Runner::new(50_000);
        let hall = Vec3::new(1_000_000, 100_000, 0);
        placed(&mut r, &mut t, floor, hall, build);
        for (node, to, high) in [
            (ground, Vec3::new(0, 0, 20_000_000), -2_200_000),
            (floor, hall, 100_000),
        ] {
            let me = *r.controller.body(id(1)).unwrap();
            walk(&mut r, &mut t, me, 1_400_000, node, to)
                .unwrap_or_else(|e| panic!("no way, hovering {over}: {}: {}", e.name, e.detail));
            for _ in 0..2_000 {
                if r.runs.is_empty() {
                    break;
                }
                r.tick(&mut t)
                    .unwrap_or_else(|e| panic!("refused: {}: {}", e.name, e.detail));
            }
            let me = r.controller.body(id(1)).unwrap().pose;
            let got = (me.frame.node, me.position.y);
            assert_eq!(got, (node, high + over), "hovering {over} µm");
        }
    }
}
