//! #11408: a building is entered, and walked under, by the room there is over the ground it stands on: in a hollow, on a
//! terrace and on a slope as on level ground. Before, each of its boxes and upper floors asked by itself whether the
//! terrain or 0 lies nearer: in a house a metre down, the wall over the front door lay nearer 0 than its own ground,
//! counted as 1.1 m over it instead of 2.2 m, and the door was too narrow for everybody.
mod common;
use common::{id, stand, walk};
use import_eden::FLOOR;
use replica::ids::Id;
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

/// A thing at (0, 0, 0) of these boxes `[cx, cz, hx, hz, yaw, y0, y1]` and level decks `[x0, z0, x1, z1, y]`, mm, alone
/// on `land`; how a walk over the open ground `from` one spot `to` another is answered.
fn crossed(
    boxes: &[[i64; 7]],
    decks: &[[i64; 5]],
    land: &Land,
    [from, to]: [[i64; 2]; 2],
) -> Result<(), String> {
    let deck = |[x0, z0, x1, z1, y]: &[i64; 5]| {
        format!(
            r#"{{"level":0,"y":{y},"polygon":[[{x0},{z0}],[{x1},{z0}],[{x1},{z1}],[{x0},{z1}]]}}"#
        )
    };
    let decks: Vec<String> = decks.iter().map(deck).collect();
    let text = format!(
        r#"{{"format":"souls/import-eden/1","kinds":[{{"ref":"core-rail@1","hash":"{}","name":"core:rail","form":"point"}}],
        "things":[{{"id":"rail","def":"core-rail@1","ref":"core-rail@1","parent":null,"pose":[0,0,0,0],
        "world":[0,0,0,0],"scale_ppm":1000000,"name":"rail","solids":{boxes:?},"floors":[{}],"rooms":[],"openings":[]}}],
        "doors":[],"places":[{{"id":"p","name":"yard","kind":"zone","of":"area",
        "polygon":[[-30000,-30000],[30000,-30000],[30000,30000],[-30000,30000]]}}],"bake":{{}},"byRef":{{}},"ground":{}}}"#,
        "ab".repeat(32),
        decks.join(","),
        ground(land)
    );
    let im = import_eden::load(&text).expect("the rail loads");
    let (mut t, nodes) = common::town_of(im, b"souls/sunken-rails/1");
    let on = nodes["ground"];
    let me = stand(
        &t,
        id(1),
        on,
        Vec3::new(from[0] * 1_000, 0, from[1] * 1_000),
    );
    let at = Vec3::new(to[0] * 1_000, 0, to[1] * 1_000);
    let went = walk(&mut Runner::new(50_000), &mut t, me, 1_400_000, on, at);
    went.map(|_| ())
        .map_err(|e| format!("{}: {}", e.name, e.detail))
}

/// Four rails `thick` round the middle, 3 m from it, their undersides at `y`, mm.
fn pen(y: i64, thick: i64) -> [[i64; 7]; 4] {
    let top = y + thick;
    [
        [0, 3_000, 3_100, 50, 0, y, top],
        [0, -3_000, 3_100, 50, 0, y, top],
        [3_000, 0, 50, 3_100, 0, y, top],
        [-3_000, 0, 50, 3_100, 0, y, top],
    ]
}

/// A rail at the hip stops a body in a dry hollow of any depth, and one overhead lets it by, as on level ground.
#[test]
fn i11437_a_single_rail_stops_a_body_in_a_hollow_as_on_level_ground() {
    let mut wrong = Vec::new();
    for foot in [
        0, -200, -250, -300, -500, -700, -1_000, -1_500, -2_000, -3_000, -4_300,
    ] {
        let land = level_to(foot as i32);
        // Lying on the ground one is stepped over up to 110 mm, and thicker or raised it is not.
        for (over, thick, open) in [
            (0, 100, true),
            (0, 120, false),
            (130, 50, false),
            (100, 100, false),
            (900, 100, false),
            (1_700, 100, false),
            (1_900, 100, true),
        ] {
            let went = crossed(&pen(foot + over, thick), &[], &land, [YARD, [0, 0]]);
            if went.is_ok() != open {
                wrong.push(format!(
                    "a rail {thick} mm thick, {over} mm over ground at {foot} mm: {went:?}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A beam across a hollow with its ends in the banks takes nothing from the ground over them.
#[test]
fn i11437_the_ends_of_a_beam_in_the_banks_are_walked_over() {
    for foot in [-1_000, -2_000, -3_000] {
        let beam = [0, 0, 20_000, 100, 0, -400, -200];
        let over = [[15_000, 3_000], [15_000, -3_000]];
        assert_eq!(
            crossed(&[beam], &[], &level_to(foot), over),
            Ok(()),
            "{foot}"
        );
    }
}

/// A footbridge over a dry ravine is crossed whatever bears it: beams under its deck, out past its sides and into the
/// banks; and a rail across it stops a body.
#[test]
fn i11437_a_bridge_over_a_dry_ravine_is_crossed_over_its_beams() {
    for deep in [-600, -1_000, -2_000, -4_000] {
        // 8 m wide with upright sides, from edge to edge of the land.
        let ravine = move |x: i32, _: i32| if x.abs() <= 4 { deep } else { 0 };
        let deck = [-6_000, -900, 6_000, 900, 100];
        let mut bearers = vec![
            [0, -900, 6_500, 100, 0, -300, 50],
            [0, 900, 6_500, 100, 0, -300, 50],
            [0, 0, 100, 1_400, 0, -250, -50],
        ];
        let ends = [[-9_000, 0], [9_000, 0]];
        assert_eq!(
            crossed(&bearers, &[deck], &ravine, ends),
            Ok(()),
            "over {deep}"
        );
        bearers.push([0, 0, 50, 1_000, 0, 1_000, 1_100]);
        assert!(
            crossed(&bearers, &[deck], &ravine, ends).is_err(),
            "over {deep}"
        );
    }
}
