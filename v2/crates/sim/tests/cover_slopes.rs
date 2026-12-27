//! Ground cover on slopes (#5984): a flat cover is a top to stand on all over it, so on a slope a body at its low end
//! stands on its top, never inside it on the terrain under it, and the ground is cut along its edge where that edge stands
//! more than a step over what lies beyond. The measure on real worlds is `covers_on_exported_worlds_sink_nobody`
//! (ignored: it needs exported facts files, `COVER_FACTS`, comma-separated, as `v2/tools/import-eden/README.md` exports
//! them): from `v2/`, `COVER_FACTS=<eden>.facts.json,<mars>.facts.json cargo test -p sim --release --test cover_slopes --
//! --ignored --nocapture`.

mod common;

use common::{arrived, floater, id, placed, stand, walk};
use replica::ids::Id;
use replica::kinds::sizes::Build;
use replica::pose::{Frame, Quat, Vec3};
use sim::ground::STEP;
use sim::ground::scene::{Scene, Surface, Terrain};
use sim::host::Runner;
use sim::mover::Body;
use sim::walk::town::Town;

/// A body placed on the open ground at (x, z) µm, if the ground there holds one.
fn stood(t: &Town, ground: Id, x: i64, z: i64) -> Option<Body> {
    t.surfaces[&ground]
        .place(
            id(1),
            Frame {
                node: ground,
                slot: None,
            },
            Vec3::new(x, 0, z),
            Quat::IDENTITY,
        )
        .ok()
}

/// Whether (x, z) lies inside the ring `r` (even-odd).
fn inside(r: &[[i64; 2]], [x, z]: [i64; 2]) -> bool {
    let mut odd = false;
    let mut j = r.len() - 1;
    for i in 0..r.len() {
        let ([xi, zi], [xj, zj]) = (r[i], r[j]);
        if (zi > z) != (zj > z)
            && (x as i128) < (xj - xi) as i128 * (z - zi) as i128 / (zj - zi) as i128 + xi as i128
        {
            odd = !odd;
        }
        j = i;
    }
    odd
}

/// The most cover surface `s` stands over the terrain (its own height, 0 off it) anywhere on a 0.5 m grid inside it and
/// at its corners, µm.
fn most_over(t: Option<&Terrain>, s: &Surface) -> i64 {
    let (x0, z0, x1, z1) = s
        .ring
        .iter()
        .fold((i64::MAX, i64::MAX, i64::MIN, i64::MIN), |b, p| {
            (b.0.min(p[0]), b.1.min(p[1]), b.2.max(p[0]), b.3.max(p[1]))
        });
    let mut most = s
        .ring
        .iter()
        .map(|p| s.y - terrain_at(t, p[0], p[1]))
        .max()
        .unwrap_or(0);
    let mut z = z0;
    while z <= z1 {
        let mut x = x0;
        while x <= x1 {
            if inside(&s.ring, [x, z]) {
                most = most.max(s.y - terrain_at(t, x, z));
            }
            x += 500_000;
        }
        z += 500_000;
    }
    most
}

/// The terrain's height at (x, z), µm, 0 off it.
fn terrain_at(t: Option<&Terrain>, x: i64, z: i64) -> i64 {
    t.and_then(|t| t.height_at(x, z)).unwrap_or(0)
}

/// What the sweep found on a world: its covers, those more than a step over the terrain somewhere, the bodies stood
/// on a 2 m grid over every cover, and those sunk, the first few as (the cover's top, the body's feet, the terrain
/// there, how far sunk), mm.
#[derive(Debug, Default)]
struct Found {
    covers: usize,
    high: usize,
    bodies: usize,
    sunk: usize,
    first: Vec<[i64; 4]>,
}

fn sweep(t: &Town, ground: Id) -> Found {
    let scene = Scene::of(&t.tree, ground).expect("the open ground's scene");
    let terrain = scene.terrain.as_ref();
    let mut f = Found::default();
    for c in &scene.covers {
        f.covers += 1;
        if most_over(terrain, c) > STEP * 1000 {
            f.high += 1;
        }
        let (x0, z0, x1, z1) = c
            .ring
            .iter()
            .fold((i64::MAX, i64::MAX, i64::MIN, i64::MIN), |b, p| {
                (b.0.min(p[0]), b.1.min(p[1]), b.2.max(p[0]), b.3.max(p[1]))
            });
        let mut z = z0 + 1_000_000;
        while z < z1 {
            let mut x = x0 + 1_000_000;
            while x < x1 {
                if inside(&c.ring, [x, z])
                    && let Some(b) = stood(t, ground, x, z)
                {
                    f.bodies += 1;
                    if let Some(below) = t.sunk(&b) {
                        f.sunk += 1;
                        if f.first.len() < 12 {
                            let y = b.pose.position.y;
                            f.first
                                .push([c.y, y, terrain_at(terrain, x, z), below].map(|v| v / 1000));
                        }
                    }
                }
                x += 2_000_000;
            }
            z += 2_000_000;
        }
    }
    f
}

#[test]
#[ignore = "needs exported facts files (COVER_FACTS)"]
fn covers_on_exported_worlds_sink_nobody() {
    let paths = std::env::var("COVER_FACTS").expect("COVER_FACTS names the facts files");
    let mut sunk = 0;
    for path in paths.split(',') {
        let text = std::fs::read_to_string(path).expect("the facts");
        let im = import_eden::load(&text).expect("the world loads");
        let (t, nodes) = common::town_of(im, b"souls/cover-slopes-test/1");
        let f = sweep(&t, nodes["ground"]);
        let name = std::path::Path::new(path)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        println!("{name}: {f:?}");
        sunk += f.sunk;
    }
    assert_eq!(sunk, 0, "bodies sunk in ground cover");
}

/// The bodies of #5993's F2 stand: one stood at each point of [`sweep`]'s 2 m grid over every cover of `t`'s open
/// ground, as (the cover's index, where it stands), µm.
fn stand_grid(t: &Town, ground: Id) -> Vec<(usize, Vec3)> {
    let scene = Scene::of(&t.tree, ground).expect("the open ground's scene");
    let mut out = Vec::new();
    for (k, c) in scene.covers.iter().enumerate() {
        let (x0, z0, x1, z1) = c
            .ring
            .iter()
            .fold((i64::MAX, i64::MAX, i64::MIN, i64::MIN), |b, p| {
                (b.0.min(p[0]), b.1.min(p[1]), b.2.max(p[0]), b.3.max(p[1]))
            });
        let mut z = z0 + 1_000_000;
        while z < z1 {
            let mut x = x0 + 1_000_000;
            while x < x1 {
                if inside(&c.ring, [x, z])
                    && let Some(b) = stood(t, ground, x, z)
                {
                    out.push((k, b.pose.position));
                }
                x += 2_000_000;
            }
            z += 2_000_000;
        }
    }
    out
}

/// #5993 F2, its first half, run on the build before #5984: a synthetic stand of bodies on a 2 m grid over every
/// cover of an exported world (`COVER_FACTS`, one file), written to `STAND_OUT` a line a body: the cover's index and
/// where it stands, µm. Not a log of real Souls: where a log written by that build would have had them stand.
#[test]
#[ignore = "a measure: needs an exported facts file (COVER_FACTS) and STAND_OUT"]
fn stand_on_covers_write() {
    let path = std::env::var("COVER_FACTS").expect("COVER_FACTS names the facts file");
    let out = std::env::var("STAND_OUT").expect("STAND_OUT names the file written");
    let im = import_eden::load(&std::fs::read_to_string(path).expect("the facts"))
        .expect("the world loads");
    let (t, nodes) = common::town_of(im, b"souls/cover-slopes-test/1");
    let mut text = String::new();
    for (k, p) in stand_grid(&t, nodes["ground"]) {
        text.push_str(&format!("{k} {} {} {}\n", p.x, p.y, p.z));
    }
    std::fs::write(out, text).expect("the stand written");
}

/// #5993 F2, its second half, run on this build: each body of `STAND_IN` ([`stand_on_covers_write`]) restarted by the
/// restart's own rule (`sim::slots::Slots::resume`), counted by what it does, the lifts by how far, and the covers with
/// the most lifted, (index, centre m, top mm, lifted, most lift mm).
#[test]
#[ignore = "a measure: needs an exported facts file (COVER_FACTS) and STAND_IN"]
fn stand_on_covers_resume() {
    use replica::kinds::sizes::Build;
    use std::collections::BTreeMap;
    let path = std::env::var("COVER_FACTS").expect("COVER_FACTS names the facts file");
    let stand =
        std::fs::read_to_string(std::env::var("STAND_IN").expect("STAND_IN names the stand"))
            .expect("the stand");
    let im = import_eden::load(&std::fs::read_to_string(path).expect("the facts"))
        .expect("the world loads");
    let (t, nodes) = common::town_of(im, b"souls/cover-slopes-test/1");
    let ground = nodes["ground"];
    let scene = Scene::of(&t.tree, ground).expect("the open ground's scene");
    let floor = &t
        .surfaces_for(Build::STANDARD.size)
        .expect("standard bodies")[&ground];
    let slots = sim::slots::Slots::new();
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let mut how: BTreeMap<&str, usize> = BTreeMap::new();
    let mut by = [0usize; 4];
    let mut covers: BTreeMap<usize, (usize, i64)> = BTreeMap::new();
    for line in stand.lines() {
        let v: Vec<i64> = line
            .split(' ')
            .map(|w| w.parse().expect("a number"))
            .collect();
        let (k, at) = (v[0] as usize, Vec3::new(v[1], v[2], v[3]));
        let r = slots.resume(
            &t,
            floor,
            id(1),
            frame,
            at,
            Quat::IDENTITY,
            Build::STANDARD,
            &|_| false,
        );
        *how.entry(r.name()).or_default() += 1;
        if r.name() != "resume-lifted" {
            continue;
        }
        let to = floor
            .place_built(id(1), frame, at, Quat::IDENTITY, Build::STANDARD)
            .expect("placed on its floor")
            .pose
            .position;
        let lift = to.y - at.y;
        by[match lift {
            ..500_000 => 0,
            500_000..2_000_000 => 1,
            2_000_000..10_000_000 => 2,
            _ => 3,
        }] += 1;
        let e = covers.entry(k).or_default();
        e.0 += 1;
        e.1 = e.1.max(lift);
    }
    println!("bodies {}: {how:?}", stand.lines().count());
    println!(
        "lifted by: <0.5 m {}, 0.5-2 m {}, 2-10 m {}, >10 m {}",
        by[0], by[1], by[2], by[3]
    );
    let mut most: Vec<_> = covers.into_iter().collect();
    most.sort_by_key(|&(k, (n, l))| (std::cmp::Reverse(n), std::cmp::Reverse(l), k));
    for (k, (n, l)) in most.into_iter().take(8) {
        let c = &scene.covers[k];
        let n_ring = c.ring.len() as i64;
        let (x, z) = c
            .ring
            .iter()
            .fold((0, 0), |(x, z), p| (x + p[0] / n_ring, z + p[1] / n_ring));
        println!(
            "cover {k} at ({}, {}) m, top {} mm: {n} lifted, most {} mm",
            x / 1_000_000,
            z / 1_000_000,
            c.y / 1000,
            l / 1000
        );
    }
}

/// A deck 10 m by 2 m, its floor flat at 0, on terrain rising 100 mm a metre to the east: its middle lies on the
/// terrain, so it is ground cover, and its west end stands 500 mm over the terrain there, more than two steps.
const SLOPE: &str = r#"{
  "format": "souls/import-eden/1",
  "kinds": [{"ref": "core-deck@1", "hash": "aa", "name": "core:deck", "form": "point"}],
  "things": [
    {"id": "e_deck", "def": "core-deck@1", "ref": "core-deck@1", "parent": null, "pose": [0, 0, 0, 0],
     "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "test-deck",
     "floors": [{"level": 1, "y": 0, "polygon": [[-5000, -1000], [5000, -1000], [5000, 1000], [-5000, 1000]]}]}
  ],
  "doors": [],
  "places": [{"id": "p_yard", "name": "yard", "kind": "zone", "of": "area",
              "polygon": [[-18000, -18000], [18000, -18000], [18000, 18000], [-18000, 18000]]}],
  "ground": {"tileM": 20, "tiles": [
    {"tx":-1,"tz":-1,"heights":"MPj//xj8//8AAAAAMPj//xj8//8AAAAAMPj//xj8//8AAAAA","classes":"AAAAAA=="},
    {"tx":-1,"tz":0,"heights":"MPj//xj8//8AAAAAMPj//xj8//8AAAAAMPj//xj8//8AAAAA","classes":"AAAAAA=="},
    {"tx":0,"tz":-1,"heights":"AAAAAOgDAADQBwAAAAAAAOgDAADQBwAAAAAAAOgDAADQBwAA","classes":"AAAAAA=="},
    {"tx":0,"tz":0,"heights":"AAAAAOgDAADQBwAAAAAAAOgDAADQBwAAAAAAAOgDAADQBwAA","classes":"AAAAAA=="}]},
  "bake": {"things": 1, "doors": 0, "rooms": 0, "floors": 1, "floor surfaces": 1, "solids": 0, "slots": 0, "windows": 0, "doorways": 0, "stairs:stairs": 0},
  "byRef": {"core-deck@1": 1}
}"#;

#[test]
fn a_flat_cover_on_a_slope_sinks_nobody_stood_on_it() {
    let im = import_eden::load(SLOPE).expect("the slope loads");
    let (t, nodes) = common::town_of(im, b"souls/cover-slopes-test/2");
    let f = sweep(&t, nodes["ground"]);
    println!("{f:?}");
    assert_eq!(
        (f.covers, f.high),
        (1, 1),
        "one cover, more than a step over the terrain at its low end"
    );
    assert!(f.bodies >= 4, "bodies stood all over the cover: {f:?}");
    assert_eq!(f.sunk, 0, "nobody sunk in the cover: {f:?}");
}

/// Standard base64, for terrain written in a test.
fn b64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for k in 0..4 {
            if k <= c.len() {
                s.push(A[(n >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

/// A world of one 32 m terrain tile sampled every metre (`h`, mm, at sample (i, j)), a lake (`lake`: x0, z0, x1, z1,
/// mm) at `level` mm, and a deck's floor flat at `y` mm over `deck` (x0, z0, x1, z1, mm), ground cover.
fn lakeside(
    h: impl Fn(i32, i32) -> i32,
    lake: [i32; 4],
    level: i32,
    deck: [i32; 4],
    y: i32,
) -> String {
    let mut heights = Vec::new();
    for j in 0..=32 {
        for i in 0..=32 {
            heights.extend_from_slice(&h(i, j).to_le_bytes());
        }
    }
    let ring = |[x0, z0, x1, z1]: [i32; 4]| {
        format!("[[{x0}, {z0}], [{x1}, {z0}], [{x1}, {z1}], [{x0}, {z1}]]")
    };
    format!(
        r#"{{"format": "souls/import-eden/1",
  "kinds": [{{"ref": "core-deck@1", "hash": "aa", "name": "core:deck", "form": "point"}}],
  "things": [
    {{"id": "e_deck", "def": "core-deck@1", "ref": "core-deck@1", "parent": null, "pose": [0, 0, 0, 0],
     "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "test-deck",
     "floors": [{{"level": 1, "y": {y}, "polygon": {}}}]}}
  ],
  "doors": [],
  "places": [{{"id": "lake.water", "of": "water", "kind": "pond", "name": "lake", "polygon": {}, "level": {level}}}],
  "ground": {{"tileM": 32, "tiles": [{{"tx": 0, "tz": 0, "heights": "{}", "classes": "{}"}}]}},
  "bake": {{"things": 1, "doors": 0, "rooms": 0, "floors": 1, "floor surfaces": 1, "solids": 0, "slots": 0, "windows": 0, "doorways": 0, "stairs:stairs": 0}},
  "byRef": {{"core-deck@1": 1}}
}}"#,
        ring(deck),
        ring(lake),
        b64(&heights),
        b64(&vec![0u8; 32 * 32])
    )
}

/// #5993 F1: a shore cover beside a lake on a slope. A deck 20 mm up reaches from 4 m out over a lake (x 2 m to 10 m,
/// its bed 0.8 m under its level) to 8 m up a hill rising 500 mm a metre east of it, 4 m over its top end. Dry ground
/// over the lake is ground cover: before #5984 a triangle with a corner in the lake kept the plan's 0 all over, up the
/// hill too, under the terrain; now every dry triangle reads the terrain with the covers' tops.
#[test]
fn a_shore_cover_beside_a_lake_on_a_slope_sinks_nobody() {
    let text = lakeside(
        |i, j| match (i, j) {
            (2..=9, 2..=30) => -1000,
            (10.., _) => 500 * (i - 10),
            _ => 0,
        },
        [2000, 2000, 10000, 30000],
        -200,
        [6000, 14000, 18000, 18000],
        20,
    );
    let im = import_eden::load(&text).expect("the lakeside loads");
    let (t, nodes) = common::town_of(im, b"souls/cover-slopes-test/4");
    let ground = nodes["ground"];
    let f = sweep(&t, ground);
    println!("{f:?}");
    assert_eq!(f.covers, 1, "the deck is ground cover: {f:?}");
    assert!(f.bodies >= 8, "bodies stood all over the cover: {f:?}");
    assert_eq!(f.sunk, 0, "nobody sunk in the cover or the hill: {f:?}");
    let over =
        stood(&t, ground, 8_000_000, 16_000_000).expect("a body stands on the deck over the lake");
    assert_eq!(
        over.pose.position.y, 20_000,
        "over the lake, on the deck's top"
    );
    let up = stood(&t, ground, 16_000_000, 16_000_000).expect("a body stands up the hill");
    assert_eq!(
        up.pose.position.y, 3_000_000,
        "up the hill, on the terrain over the deck"
    );
}

/// #5993 F1: a cover whose low edge meets water. A deck 300 mm up, 10 m by 6 m, on terrain rising 100 mm a metre east,
/// its middle on the terrain: its west end, 500 mm over the terrain, meets a lake. That edge is not cut (a water lies
/// beyond it, `high_edges`), so a body stands right by it, on the deck's top; nobody on the deck is sunk.
#[test]
fn a_covers_low_edge_at_water_sinks_nobody() {
    let text = lakeside(
        |i, j| match (i, j) {
            (2..=9, 10..=22) => -1500,
            _ => 100 * (i - 12),
        },
        [2000, 10000, 10000, 22000],
        -400,
        [10000, 13000, 20000, 19000],
        300,
    );
    let im = import_eden::load(&text).expect("the lakeside loads");
    let (t, nodes) = common::town_of(im, b"souls/cover-slopes-test/5");
    let ground = nodes["ground"];
    let f = sweep(&t, ground);
    println!("{f:?}");
    assert_eq!(
        (f.covers, f.high),
        (1, 1),
        "the deck is ground cover, high at its west end: {f:?}"
    );
    assert!(f.bodies >= 4, "bodies stood all over the cover: {f:?}");
    assert_eq!(f.sunk, 0, "nobody sunk in the cover: {f:?}");
    let by = stood(&t, ground, 10_300_000, 16_000_000)
        .expect("a body stands by the edge at the water: not cut");
    assert_eq!(
        by.pose.position.y, 300_000,
        "by the water, on the deck's top"
    );
    assert_eq!(t.sunk(&by), None);
}

#[test]
fn a_walk_past_a_covers_low_end_never_sinks_or_rises_more_than_a_step_in_a_tick() {
    const SPEED: i64 = 1_400_000;
    let im = import_eden::load(SLOPE).expect("the slope loads");
    let (mut t, nodes) = common::town_of(im, b"souls/cover-slopes-test/3");
    let ground = nodes["ground"];
    for (k, x) in [(1, -4_800_000), (2, -3_000_000), (3, 0)] {
        let me = stand(&t, id(k), ground, Vec3::new(x, 0, -4_000_000));
        let mut c = Runner::new(50_000);
        walk(
            &mut c,
            &mut t,
            me,
            SPEED,
            ground,
            Vec3::new(x, 0, 4_000_000),
        )
        .unwrap_or_else(|e| panic!("no way across at x {x}: {}: {}", e.name, e.detail));
        let (mut last, mut jump) = (None::<i64>, 0);
        for _ in 0..12_000 {
            if c.runs.is_empty() {
                break;
            }
            c.tick(&mut t)
                .unwrap_or_else(|e| panic!("refused: {}: {}", e.name, e.detail));
            let b = *c.controller.body(id(k)).unwrap();
            assert_eq!(t.sunk(&b), None, "sunk at x {x}: {:?}", b.pose.position);
            let y = b.pose.position.y;
            jump = jump.max(last.map_or(0, |l| (y - l).abs()));
            last = Some(y);
        }
        assert!(arrived(&c, id(k)).is_some(), "the walk at x {x} arrives");
        println!("across at x {x}: the largest change of height in a tick {jump} µm");
        assert!(
            jump <= STEP * 1000,
            "no change of height over a step in a tick at x {x}: {jump} µm"
        );
    }
}

/// #9252: a walker who goes round somebody on ground cover never leaves it over an edge more than a step high. From the
/// low end of [`SLOPE`]'s deck, 230 to 500 mm over the slope beside it, and from the end of a pier 300 mm over a lake:
/// past one who stands in the way it goes on the deck, and where a row of them shuts the deck from edge to edge it
/// stays there, though the ground beside is free. Red on the slope where that edge is not cut (`high_edges`): it
/// drops 353 mm in a step. The pier has no such version: with water beyond, its edge is never cut, so that half only
/// says what happens.
#[test]
fn i9252_a_way_round_somebody_never_leaves_over_a_covers_high_edge() {
    let pier = lakeside(
        |i, j| match (i, j) {
            (2..=16, 2..=30) => -1000,
            _ => 0,
        },
        [2000, 2000, 16000, 30000],
        -200,
        [6000, 14000, 22000, 16000],
        100,
    );
    // From, to, the row across the way, its middle first; the deck's sides (z) and where its edge is no longer high (x).
    let slope = (
        "a slope",
        [[-4600, 0], [3000, 0]],
        [0, -450, 450].map(|z| [-3500, z]).to_vec(),
        [-1000, 1000],
        -2300,
    );
    let water = (
        "a pier",
        [[7000, 15_000], [20_000, 15_000]],
        [0, -400, 400, -800, 800]
            .map(|z| [11_000, 15_000 + z])
            .to_vec(),
        [14_000, 16_000],
        15_500,
    );
    for (text, (what, [from, to], row, sides, low)) in [(SLOPE, slope), (&pier, water)] {
        for many in [1, row.len()] {
            let im = import_eden::load(text).expect("the world loads");
            let (mut t, nodes) = common::town_of(im, b"souls/cover-slopes-test/6");
            let ground = nodes["ground"];
            let mut r = Runner::new(50_000);
            for (k, [x, z]) in (100..).zip(&row[..many]) {
                let still = stand(&t, id(k), ground, Vec3::new(x * 1000, 0, z * 1000));
                r.add_body(common::humanoid(), still).unwrap();
            }
            let me = stand(
                &t,
                id(1),
                ground,
                Vec3::new(from[0] * 1000, 0, from[1] * 1000),
            );
            let goal = Vec3::new(to[0] * 1000, 0, to[1] * 1000);
            walk(&mut r, &mut t, me, 1_400_000, ground, goal).expect("a plan");
            let (mut last, mut ticks) = (me.pose.position, 0);
            while r.running(id(1)) && ticks < 1000 {
                r.tick(&mut t)
                    .unwrap_or_else(|e| panic!("{}: {}", e.name, e.detail));
                let p = r.controller.body(id(1)).unwrap().pose.position;
                assert!(
                    (p.y - last.y).abs() <= STEP * 1000,
                    "{what}, {many} in the way: from {last:?} to {p:?}"
                );
                assert!(
                    p.x > low * 1000 || (sides[0] * 1000..=sides[1] * 1000).contains(&p.z),
                    "{what}, {many} in the way: beside the deck at {p:?}"
                );
                (last, ticks) = (p, ticks + 1);
            }
            println!("I9252 {what}, {many} in the way: {ticks} ticks, ends at {last:?}");
            // Past the one it reaches its goal; before the row it ends on its own side of it.
            let past = last.x > row[0][0] * 1000;
            assert_eq!(past, many == 1, "{what}, {many} in the way: at {last:?}");
            assert!(
                !past || (last.x - goal.x).abs() < 500_000,
                "{what}: at {last:?}"
            );
        }
    }
}

/// What is laid out in a [`meadow`]: a thing and its floor `y` mm over the plan's level.
struct Sheet {
    y: i32,
    /// The outline its thing says, if it says one: its own ring, as what is spread over the land does, or another (a
    /// shore says its water's).
    outline: Option<&'static str>,
}

/// The ring of the floor of a [`Sheet`].
const RING: &str = "[[4000, 4000], [60000, 4000], [60000, 60000], [4000, 60000]]";

/// How deep the hollow in the middle of a [`meadow`] is, mm.
const HOLLOW: i32 = 2_200;

/// A world of one 64 m terrain tile sampled every metre, level but for a hollow in its middle (`deep` mm deep, 24 m
/// across its floor, its sides rising 2 m in 5): a sheet lies over all of it but its rim, from 4 m to 60 m, and what
/// `more` says is there too (things and places, each a JSON row that ends in a comma, or none).
fn meadow(deep: i32, sheet: Sheet, [things, places]: [&str; 2]) -> String {
    let rim = |p: i32| (p - 15).min(49 - p).clamp(0, 5);
    let mut heights = Vec::new();
    for j in 0..=64 {
        for i in 0..=64 {
            heights.extend_from_slice(&(-deep / 5 * rim(i).min(rim(j))).to_le_bytes());
        }
    }
    let shape = (sheet.outline).map_or(String::new(), |area| {
        format!(r#""shape": {{"area": {area}}}, "#)
    });
    format!(
        r#"{{"format": "souls/import-eden/1",
  "kinds": [{{"ref": "core-sheet@1", "hash": "aa", "name": "core:sheet", "form": "point"}}],
  "things": [{things}
    {{"id": "e_sheet", "def": "core-sheet@1", "ref": "core-sheet@1", "parent": null, "pose": [0, 0, 0, 0],
     "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "test-sheet", {shape}
     "floors": [{{"level": 0, "y": {}, "polygon": {RING}}}]}}
  ],
  "doors": [],
  "places": [{places}{{"id": "p_yard", "name": "yard", "kind": "zone", "of": "area",
              "polygon": [[2000, 2000], [62000, 2000], [62000, 62000], [2000, 62000]]}}],
  "ground": {{"tileM": 64, "tiles": [{{"tx": 0, "tz": 0, "heights": "{}", "classes": "{}"}}]}},
  "bake": {{}},
  "byRef": {{"core-sheet@1": 1}}
}}"#,
        sheet.y,
        b64(&heights),
        b64(&vec![0u8; 64 * 64])
    )
}

/// A water over the hollow's floor of a [`meadow`], its level `level` mm.
fn pond(level: i32) -> String {
    format!(
        r#"{{"id": "pond.water", "of": "water", "kind": "pond", "name": "pond", "level": {level},
            "polygon": [[24000, 24000], [40000, 24000], [40000, 40000], [24000, 40000]]}}, "#
    )
}

/// How high (mm) a body stands in a [`meadow`]: on its level rim, half way down the hollow's side and on its floor.
fn stands(text: &str) -> [Option<i64>; 3] {
    let im = import_eden::load(text).expect("the meadow loads");
    let (t, nodes) = common::town_of(im, b"souls/cover-slopes-test/6");
    let ground = nodes["ground"];
    let f = sweep(&t, ground);
    assert_eq!(f.sunk, 0, "nobody is sunk: {f:?}");
    [[10_000, 32_000], [17_500, 32_000], [32_000, 32_000]].map(|[x, z]| {
        let b = stood(&t, ground, x * 1000, z * 1000)?;
        assert_eq!(t.sunk(&b), None);
        Some(b.pose.position.y / 1000)
    })
}

const SPREAD: Sheet = Sheet {
    y: 15,
    outline: Some(RING),
};

/// #11470: what is spread over the land (sand, turf) lies on it, down in a hollow too: one stands on the land there. It
/// was a plate at the height it was laid at, and everybody walked 2.2 m over the sand they saw.
#[test]
fn i11470_what_is_spread_over_a_hollow_is_stood_on_down_in_it() {
    let deep = i64::from(HOLLOW);
    assert_eq!(
        stands(&meadow(HOLLOW, SPREAD, ["", ""])),
        [Some(0), Some(-deep / 2), Some(-deep)]
    );
    // A hollow knee deep as well, and a hill under the sheet as before.
    assert_eq!(
        stands(&meadow(400, SPREAD, ["", ""])),
        [Some(0), Some(-200), Some(-400)]
    );
    assert_eq!(stands(&meadow(-1000, SPREAD, ["", ""]))[2], Some(1000));
    // A pond far down on the hollow's floor makes no landing of it: its bank is the land.
    let far = meadow(HOLLOW, SPREAD, ["", &pond(-2_000)]);
    assert_eq!(stands(&far)[..2], [Some(0), Some(-deep / 2)]);
}

/// #11470: what lies as it was built stays as it was, each at its height over the same hollow.
#[test]
fn i11470_what_is_built_over_a_hollow_stays_as_high_as_it_was_built() {
    let flat = |y: i64| [Some(y), Some(y), Some(y)];
    let at = |y, outline| Sheet { y, outline };
    // A bridge's deck over a dry hollow, that says no outline of its own; a deck that says one, higher than what is
    // spread.
    assert_eq!(stands(&meadow(HOLLOW, at(15, None), ["", ""])), flat(15));
    let deck = meadow(HOLLOW, at(200, Some(RING)), ["", ""]);
    assert_eq!(stands(&deck), flat(200));
    // A shore, whose outline is its water's, with that water run dry; and a step cut into the land.
    let shore = Some("[[24000, 24000], [40000, 24000], [40000, 40000], [24000, 40000]]");
    let dry = meadow(HOLLOW, at(20, shore), ["", ""]);
    assert_eq!(stands(&dry), flat(20));
    let [cut, said] = [None, Some(RING)].map(|o| stands(&meadow(HOLLOW, at(-80, o), ["", ""])));
    assert_eq!(said, cut);
    assert_eq!(said[2], Some(-80));
    // A landing over a pond that fills the hollow.
    let over = meadow(HOLLOW, at(20, Some(RING)), ["", &pond(-100)]);
    assert_eq!(stands(&over), flat(20));
    // On level land a sheet is a top as it was, and over a dip of less than a step.
    assert_eq!(stands(&meadow(0, SPREAD, ["", ""])), flat(15));
    assert_eq!(stands(&meadow(200, SPREAD, ["", ""])), flat(15));
}

/// #11470: a hall's floor in a cellar under the sheet is a floor of its own, at its own height, whatever lies above it.
#[test]
fn i11470_a_cellar_under_what_is_spread_keeps_its_floor() {
    let hall = r#"
    {"id": "e_hall", "def": "core-sheet@1", "ref": "core-sheet@1", "parent": null, "pose": [32000, -2200, 32000, 0],
     "world": [32000, -2200, 32000, 0], "scale_ppm": 1000000, "name": "test-hall",
     "floors": [{"level": 0, "y": 0, "polygon": [[-6000, -6000], [6000, -6000], [6000, 6000], [-6000, 6000]]}],
     "rooms": [{"id": "cellar", "name": "Cellar", "floor": 0, "pose": [0, 0, 0, 0], "height": 2000,
                "polygon": [[-5900, -5900], [5900, -5900], [5900, 5900], [-5900, 5900]]}]},"#;
    for deep in [0, HOLLOW] {
        let im = import_eden::load(&meadow(deep, SPREAD, [hall, ""])).expect("the hall loads");
        let (t, nodes) = common::town_of(im, b"souls/cover-slopes-test/7");
        let floor = nodes["e_hall/floor-0"];
        let b = stand(&t, id(1), floor, Vec3::new(0, 0, 0));
        assert_eq!(
            (b.pose.frame.node, b.pose.position.y),
            (floor, 0),
            "on the cellar's floor, the land over it {deep} mm down"
        );
    }
}

/// #11470: a walk over the sheet down into the hollow, over its floor and up again keeps to the land, with no jump; and
/// who hovers keeps as high over the land all the way.
#[test]
fn i11470_a_walk_through_the_hollow_keeps_to_the_land() {
    for build in [Build::STANDARD, floater()] {
        let im = import_eden::load(&meadow(HOLLOW, SPREAD, ["", ""])).expect("the meadow loads");
        let (mut t, nodes) = common::town_of(im, b"souls/cover-slopes-test/8");
        let ground = nodes["ground"];
        let scene = Scene::of(&t.tree, ground).expect("the open ground's scene");
        let (land, over) = (scene.terrain.as_ref(), build.hover_mm * 1000);
        let mut c = Runner::new(50_000);
        let from = Vec3::new(8_000_000, 0, 32_000_000);
        let me = placed(&mut c, &mut t, ground, from, build);
        let to = Vec3::new(56_000_000, 0, 32_000_000);
        walk(&mut c, &mut t, me, 1_400_000, ground, to)
            .unwrap_or_else(|e| panic!("no way across: {}: {}", e.name, e.detail));
        let (mut last, mut low, mut jump, mut off) = (me.pose.position.y, 0, 0, 0);
        for _ in 0..12_000 {
            if c.runs.is_empty() {
                break;
            }
            c.tick(&mut t)
                .unwrap_or_else(|e| panic!("refused: {}: {}", e.name, e.detail));
            let p = c.controller.body(id(1)).unwrap().pose.position;
            off = off.max((p.y - over - terrain_at(land, p.x, p.z)).abs());
            (low, jump, last) = (low.min(p.y - over), jump.max((p.y - last).abs()), p.y);
        }
        assert!(arrived(&c, id(1)).is_some(), "the walk arrives");
        println!(
            "hovering {over} µm: lowest {low} µm, most in a tick {jump} µm, off the land {off} µm"
        );
        assert_eq!(low, -i64::from(HOLLOW) * 1000, "over the hollow's floor");
        assert!(off <= 50_000, "on the land all the way: {off} µm off it");
        assert!(jump <= 50_000, "no jump: {jump} µm in a tick");
    }
}

/// #11470: who stood too high over the hollow, as a world kept them, stands on the land once found again on the ground:
/// with legs, and hovering.
#[test]
fn i11470_who_stood_over_the_hollow_comes_down_when_found_again() {
    let at = Vec3::new(32_000_000, 0, 32_000_000);
    let load = |outline| {
        let sheet = Sheet { y: 15, outline };
        let im = import_eden::load(&meadow(HOLLOW, sheet, ["", ""])).expect("the meadow loads");
        common::town_of(im, b"souls/cover-slopes-test/9")
    };
    for build in [Build::STANDARD, floater()] {
        let over = build.hover_mm * 1000;
        let (mut plate, nodes) = load(None);
        let mut r = Runner::new(50_000);
        let high = placed(&mut r, &mut plate, nodes["ground"], at, build);
        assert_eq!(high.pose.position.y, 15_000 + over, "on the plate");
        let (mut t, nodes) = load(Some(RING));
        t.prepare_classes([build.size]).unwrap();
        t.set_class(id(1), build.size);
        let mut b = high;
        b.pose.frame.node = nodes["ground"];
        let now = t.relocate(&b).expect("found again");
        assert_eq!(now.pose.position.y, over - i64::from(HOLLOW) * 1000);
    }
}
