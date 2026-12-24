//! A Soul always stands on top (#5916): every thing placed on the open ground, from the library or a god's kit, gets
//! its walk box from its own entry (`replica::kinds::defined::solids_of`), and the ground reads every box by one rule.
//! A low box (its top above 10 mm and within a step of the ground all over it: on a slope, at its downhill side) wide
//! enough for a body's footprint, of a thing that can't be carried, is stood on; a narrower one or a load is walked
//! round, or stepped over when no higher than a stride (110 mm); a higher one blocks. No body's feet are ever below
//! what it stands on (`walk.body-sunk`, [`Town::sunk`]): the sweep stands bodies on and about every library kind and each kit shape, walks
//! them across the low ones, and finds none. `cargo test -p sim --test walkable_tops -- --nocapture` prints the counts.

mod common;

use common::{arrived, id, walk};
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::defined::{carried_kind, solids_of};
use replica::pose::{ControllerInput, Frame, Mode, Quat, Vec3};
use replica::rules::json::{Value as Json, parse};
use sim::host::Runner;
use sim::mover::Body;
use sim::unstick::{Ladder, Rung};
use sim::walk::town::{Spent, Town};
use std::path::Path;

const SPEED: i64 = 1_400_000; // µm a second
const TICK: i64 = 50_000; // µs

/// A thing to place: its name, its entry, and where its middle stands, mm.
struct Placed {
    name: String,
    entry: Json,
    at: [i64; 2],
}

/// A box's rows as the facts file writes them.
fn rows(v: &Value) -> String {
    let n = |x: &Value| match x {
        Value::Uint(u) => u.to_string(),
        Value::Nint(n) => format!("-{}", n + 1),
        other => panic!("a solid's number: {other:?}"),
    };
    let Value::Array(rs) = v else {
        panic!("solids rows")
    };
    let rs: Vec<String> = rs
        .iter()
        .map(|r| {
            let Value::Array(ns) = r else { panic!("a row") };
            format!("[{}]", ns.iter().map(n).collect::<Vec<_>>().join(", "))
        })
        .collect();
    format!("[{}]", rs.join(", "))
}

/// The open ground over `[x0, z0, x1, z1]` mm with each of `things` standing on it, as its entry gives its boxes.
fn yard(things: &[Placed], area: [i64; 4]) -> (Town, Id, Vec<Id>) {
    yard_on(things, area, 0, Entries::AtImport)
}

/// A load's entry (#5916): a kind with a grip point, so it can be carried (`carried_kind`). Whether a thing of it is
/// carried is read from this entry at each cut (#5983, `replica::kinds::defined::carried_of`), never stored on it.
const LOAD: &str = r#"{"format": "souls-entry/1", "kind": "eden:load", "owner": "thing",
    "points": {"grip": {"role": "grip", "at_mm": [0, 0, 0]}}}"#;

/// When the yard's world reads its entries (#5983): at its import, as a seeded world does; after it, as worldd's start
/// gives a stored world's tree the entries of its folder; or never.
#[derive(Clone, Copy, PartialEq)]
enum Entries {
    AtImport,
    AfterImport,
    Never,
}

/// Standard base64, as the facts file writes a tile's heights.
fn base64(b: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in b.chunks(3) {
        let n = c
            .iter()
            .enumerate()
            .fold(0u32, |n, (k, &v)| n | u32::from(v) << (16 - 8 * k));
        for k in 0..4 {
            out.push(if k <= c.len() {
                A[(n >> (18 - 6 * k) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    out
}

/// [`yard`] on terrain rising `slope` mm a metre eastward (0 at x = 0), each thing standing at the terrain under its
/// middle. A thing whose entry can be carried is a thing of [`LOAD`]'s kind.
fn yard_on(things: &[Placed], area: [i64; 4], slope: i64, given: Entries) -> (Town, Id, Vec<Id>) {
    let mut ts = Vec::new();
    let mut solids = 0;
    for (k, p) in things.iter().enumerate() {
        let s = solids_of(&p.entry);
        let extra = match &s {
            Some(v) => {
                if let Value::Array(r) = v {
                    solids += r.len();
                }
                format!(r#", "solids": {}"#, rows(v))
            }
            None => String::new(),
        };
        let [x, z] = p.at;
        let y = x * slope / 1000;
        let def = if carried_kind(&p.entry) {
            "core-load@1"
        } else {
            "core-thing@1"
        };
        ts.push(format!(
            r#"{{"id": "e_{k}", "def": "{def}", "ref": "{def}", "parent": null, "pose": [{x}, {y}, {z}, 0],
                "world": [{x}, {y}, {z}, 0], "scale_ppm": 1000000, "name": "{}"{extra}}}"#,
            p.name
        ));
    }
    let [x0, z0, x1, z1] = area;
    // Terrain under the whole area, in 64 m tiles of 2 by 2 cells, each height a row of x for each z: a world's ground
    // always has terrain, and a low box's top is carried by it.
    let tile = |v: i64| v.div_euclid(64_000);
    let mut tiles = Vec::new();
    for tz in tile(z0)..=tile(z1) {
        for tx in tile(x0)..=tile(x1) {
            let heights: Vec<u8> = (0..9)
                .flat_map(|k| {
                    (((tx * 64_000 + k % 3 * 32_000) * slope / 1000) as i32).to_le_bytes()
                })
                .collect();
            tiles.push(format!(
                r#"{{"tx": {tx}, "tz": {tz}, "heights": "{}", "classes": "AAAAAA=="}}"#,
                base64(&heights)
            ));
        }
    }
    let loads = things.iter().filter(|p| carried_kind(&p.entry)).count();
    let text = format!(
        r#"{{"format": "souls/import-eden/1",
  "kinds": [{{"ref": "core-thing@1", "hash": "cc", "name": "core:thing", "form": "point"}},
            {{"ref": "core-load@1", "hash": "cd", "name": "core:load", "form": "point"}}],
  "things": [{}],
  "doors": [],
  "places": [{{"id": "p_yard", "name": "yard", "kind": "zone", "of": "area",
              "polygon": [[{x0}, {z0}], [{x1}, {z0}], [{x1}, {z1}], [{x0}, {z1}]]}}],
  "ground": {{"tileM": 64, "tiles": [{}]}},
  "bake":{{"things": {}, "doors": 0, "rooms": 0, "floors": 0, "floor surfaces": 0, "solids": {solids}, "slots": 0,
           "windows": 0, "doorways": 0}},
  "byRef": {{"core-thing@1": {}, "core-load@1": {loads}}}
}}"#,
        ts.join(",\n"),
        tiles.join(", "),
        things.len(),
        things.len() - loads
    );
    let entries: Vec<(String, String)> = match given {
        Entries::AtImport => vec![("load".into(), LOAD.into())],
        Entries::AfterImport | Entries::Never => Vec::new(),
    };
    let mut im = import_eden::load_with(&text, &entries).expect("the yard loads");
    if given == Entries::AfterImport {
        let load = parse(LOAD).unwrap();
        im.tree
            .set_carried_kinds(replica::kinds::defined::carried_kinds([&load]));
    }
    let ids = (0..things.len())
        .map(|k| im.nodes[&format!("e_{k}")])
        .collect();
    let (t, nodes) = common::town_of(im, b"souls/walkable-tops-test/1");
    (t, nodes["ground"], ids)
}

/// Width, height and depth, mm, from an entry's `geometry.bounds_mm`.
fn bounds(entry: &Json) -> Option<[i64; 3]> {
    let b: Vec<i64> = entry
        .get("geometry")?
        .get("bounds_mm")?
        .arr()?
        .iter()
        .map(|v| match v {
            Json::Int(n) => i64::try_from(*n).ok(),
            _ => None,
        })
        .collect::<Option<_>>()?;
    <[i64; 3]>::try_from(b).ok()
}

/// A body placed on the open ground at (x, z) mm, if the ground there holds one.
fn stood(t: &Town, ground: Id, who: Id, x: i64, z: i64) -> Option<Body> {
    t.surfaces[&ground]
        .place(
            who,
            Frame {
                node: ground,
                slot: None,
            },
            Vec3::new(x * 1000, 0, z * 1000),
            Quat::IDENTITY,
        )
        .ok()
}

/// What the sweep found of a thing at its sample spots: bodies stood on its top, kept off it, and stood at the ground.
#[derive(Default, Debug)]
struct Seen {
    on_top: usize,
    kept_off: usize,
    at_ground: usize,
}

/// Bodies stood at the middle of each of `things` (placed in `t`), at four spots between its middle and its corners,
/// and just beyond each of its sides: none sunk. Returns what each spot found.
fn sweep(t: &Town, ground: Id, things: &[Placed]) -> Seen {
    let mut seen = Seen::default();
    for p in things {
        let [w, _, d] = bounds(&p.entry).unwrap_or([0, 0, 0]);
        let (hw, hd) = (w / 2, d / 2);
        let spots = [
            (0, 0),
            (-hw / 2, -hd / 2),
            (hw / 2, -hd / 2),
            (-hw / 2, hd / 2),
            (hw / 2, hd / 2),
            (-hw - 400, 0),
            (hw + 400, 0),
            (0, -hd - 400),
            (0, hd + 400),
        ];
        for (dx, dz) in spots {
            let Some(b) = stood(t, ground, id(1), p.at[0] + dx, p.at[1] + dz) else {
                seen.kept_off += 1;
                continue;
            };
            assert_eq!(
                t.sunk(&b),
                None,
                "{} at ({dx}, {dz}) mm from its middle: a body stands {} µm up, below what it stands on",
                p.name,
                b.pose.position.y
            );
            if b.pose.position.y > 0 {
                seen.on_top += 1;
            } else {
                seen.at_ground += 1;
            }
        }
    }
    seen
}

/// A body walked from 2 m west of `p` to 2 m east of it, through its middle's line: never sunk on the way. Returns
/// the heights its feet were at, µm, each once in order, or `None` when there is no way across (it walks round).
fn across(t: &mut Town, ground: Id, p: &Placed) -> Option<Vec<i64>> {
    let [w, _, _] = bounds(&p.entry).unwrap_or([0, 0, 0]);
    let from = stood(t, ground, id(2), p.at[0] - w / 2 - 2_000, p.at[1])?;
    let mut c = Runner::new(TICK);
    let to = Vec3::new((p.at[0] + w / 2 + 2_000) * 1000, 0, p.at[1] * 1000);
    walk(&mut c, t, from, SPEED, ground, to).ok()?;
    let mut ys = Vec::new();
    for _ in 0..4_000 {
        if c.runs.is_empty() {
            break;
        }
        c.tick(t)
            .unwrap_or_else(|e| panic!("refused: {}: {}", e.name, e.detail));
        let b = c.controller.body(id(2)).unwrap();
        assert_eq!(
            t.sunk(b),
            None,
            "{}: a body walking across stands {} µm up at ({}, {}) µm, below what it stands on",
            p.name,
            b.pose.position.y,
            b.pose.position.x,
            b.pose.position.z
        );
        if ys.last() != Some(&b.pose.position.y) {
            ys.push(b.pose.position.y);
        }
    }
    assert!(
        arrived(&c, id(2)).is_some(),
        "{}: the walk across arrives",
        p.name
    );
    Some(ys)
}

/// A kit shape as a god defines it (soul's `src/creator/kit.mjs`): its bounds and its parts.
fn kit(name: &str, bounds: [i64; 3], parts: &str) -> Json {
    let [w, h, d] = bounds;
    parse(&format!(
        r#"{{"format": "souls-entry/1", "kind": "kit:{name}", "owner": "thing",
            "geometry": {{"bounds_mm": [{w}, {h}, {d}], "parts": [{parts}]}}, "text": {{"name": "{name}"}}}}"#
    ))
    .unwrap()
}

fn kit_box(name: &str, [w, h, d]: [i64; 3]) -> Json {
    kit(
        name,
        [w, h, d],
        &format!(
            r#"{{"kind": "box", "at": [0, {}, 0], "size": [{w}, {h}, {d}]}}"#,
            h / 2
        ),
    )
}

/// The kit's shapes, each with its own spot along a row 8 m apart.
fn kit_things() -> Vec<Placed> {
    let cases = [
        ("bucket_box", kit_box("bucket_box", [300, 200, 300])),
        ("low_wide_box", kit_box("low_wide_box", [2_000, 150, 2_000])),
        ("step_box", kit_box("step_box", [1_500, 220, 1_500])),
        ("sheet", kit_box("sheet", [2_000, 5, 2_000])),
        ("plank", kit_box("plank", [50, 200, 3_000])),
        ("beam", kit_box("beam", [51, 102, 2_743])),
        ("tall_box", kit_box("tall_box", [1_000, 1_000, 1_000])),
        (
            "low_drum",
            kit(
                "low_drum",
                [1_600, 180, 1_600],
                r#"{"kind": "cyl", "at": [0, 0, 0], "r": 800, "h": 180}"#,
            ),
        ),
    ];
    cases
        .into_iter()
        .enumerate()
        .map(|(k, (name, entry))| Placed {
            name: name.to_owned(),
            entry,
            at: [k as i64 * 8_000 - 24_000, 0],
        })
        .collect()
}

/// #5916, the owner's guard: a bucket-sized box is walked round and no body is sunk; a low wide box is stood on.
/// Every kit shape is swept and walked across.
#[test]
fn kit_shapes_are_stood_on_when_wide_walked_round_when_narrow_and_never_sunk_into() {
    let things = kit_things();
    let (mut t, ground, _) = yard(&things, [-40_000, -20_000, 40_000, 20_000]);
    let seen = sweep(&t, ground, &things);
    println!("kit: {seen:?}");
    let by = |n: &str| things.iter().find(|p| p.name == n).unwrap();
    // The bucket-sized box: no body on or in it, and a walk across goes round it at the ground.
    let bucket = by("bucket_box");
    assert!(
        stood(&t, ground, id(1), bucket.at[0], bucket.at[1]).is_none(),
        "nobody stands in the bucket-sized box"
    );
    let ys = across(&mut t, ground, bucket).expect("a way round the bucket-sized box");
    assert_eq!(ys, vec![0], "walked round at the ground");
    // The low wide box: stood on, at its top, and walked over.
    let low = by("low_wide_box");
    let on =
        stood(&t, ground, id(1), low.at[0], low.at[1]).expect("a body stands on the low wide box");
    assert_eq!(on.pose.position.y, 150_000, "on its top");
    let ys = across(&mut t, ground, low).expect("a way across the low wide box");
    assert!(ys.contains(&150_000), "walked over its top: {ys:?}");
    // A box a step high is stood on; a 5 mm sheet is walked as the ground; a plank on edge is walked round; a beam
    // lying on the ground, no higher than a stride, is stepped over at the ground; a low drum's bounds are stood on; a
    // tall box blocks.
    let step = by("step_box");
    assert_eq!(
        stood(&t, ground, id(1), step.at[0], step.at[1]).map(|b| b.pose.position.y),
        Some(220_000)
    );
    let sheet = by("sheet");
    assert_eq!(
        stood(&t, ground, id(1), sheet.at[0], sheet.at[1]).map(|b| b.pose.position.y),
        Some(0)
    );
    let plank = by("plank");
    assert!(
        stood(&t, ground, id(1), plank.at[0], plank.at[1]).is_none(),
        "nobody stands on a plank on edge"
    );
    let beam = by("beam");
    assert_eq!(
        stood(&t, ground, id(1), beam.at[0], beam.at[1]).map(|b| b.pose.position.y),
        Some(0),
        "a beam lying on the ground is stepped over"
    );
    let ys = across(&mut t, ground, beam).expect("a way across the beam");
    assert_eq!(ys, vec![0], "stepped over at the ground");
    let drum = by("low_drum");
    assert_eq!(
        stood(&t, ground, id(1), drum.at[0], drum.at[1]).map(|b| b.pose.position.y),
        Some(180_000)
    );
    let tall = by("tall_box");
    assert!(
        stood(&t, ground, id(1), tall.at[0], tall.at[1]).is_none(),
        "nobody stands in a tall box"
    );
    for p in &things {
        across(&mut t, ground, p);
    }
}

/// #5916: god edits about a standing Soul. A body stands where a low wide box is then placed under it, beside it, and
/// where a bucket-sized box is placed under it: found again on the ground each edit leaves, it is on the wide box's
/// top, at the ground beside one, and off the ground in the bucket-sized one (the never-stuck ladder walks it out),
/// and never sunk.
#[test]
fn god_edits_about_a_standing_soul_never_leave_it_sunk() {
    let (empty, ground, _) = yard(&[], [-20_000, -20_000, 20_000, 20_000]);
    let me = stood(&empty, ground, id(1), 0, 0).expect("a body stands on the empty yard");
    assert_eq!(me.pose.position.y, 0);
    let edits = [
        (
            "a low wide box under it",
            kit_box("low_wide_box", [2_000, 150, 2_000]),
            [0, 0],
            Some(150_000),
        ),
        (
            "a low wide box beside it",
            kit_box("low_wide_box", [2_000, 150, 2_000]),
            [1_500, 0],
            Some(0),
        ),
        (
            "a tall box beside it",
            kit_box("tall_box", [1_000, 1_000, 1_000]),
            [1_000, 0],
            Some(0),
        ),
        (
            "a bucket-sized box under it",
            kit_box("bucket_box", [300, 200, 300]),
            [0, 0],
            None,
        ),
    ];
    for (what, entry, at, y) in edits {
        let p = Placed {
            name: what.to_owned(),
            entry,
            at,
        };
        let (t, _, _) = yard(&[p], [-20_000, -20_000, 20_000, 20_000]);
        let again = t.relocate(&me).ok();
        assert_eq!(
            again.map(|b| b.pose.position.y),
            y,
            "after {what}, found again at"
        );
        if let Some(b) = again {
            assert_eq!(t.sunk(&b), None, "after {what}, not sunk");
        }
        // Where it stood before the edit, not found again: below the wide box's top, which the invariant names.
        let below = t.sunk(&me);
        assert_eq!(
            below.is_some(),
            y.is_some_and(|y| y > 0),
            "after {what}, the old pose is sunk: {below:?}"
        );
    }
}

/// #5916: the sweep over every library kind a thing can be (`content/kinds/*/*.json`, owner `thing`), each placed on
/// the open ground with the box its entry gives: bodies stood on and about each are never sunk, and a walk across each
/// low one never is either. Kinds that declare ways (floors, stairs, ladders) are walked by them (#5906's tests).
#[test]
fn every_library_kind_is_stood_on_or_walked_round_and_never_sunk_into() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let mut entries: Vec<(String, Json)> = Vec::new();
    for family in std::fs::read_dir(&dir).unwrap() {
        let family = family.unwrap().path();
        if !family.is_dir() {
            continue;
        }
        for f in std::fs::read_dir(&family).unwrap() {
            let f = f.unwrap().path();
            if f.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let e = parse(&std::fs::read_to_string(&f).unwrap()).unwrap();
            let g = e.get("geometry");
            let ways = ["floors", "stairs", "ladders"]
                .iter()
                .any(|k| g.and_then(|g| g.get(k)).is_some());
            if e.get("owner").and_then(Json::str) != Some("thing") || ways || bounds(&e).is_none() {
                continue;
            }
            let name = f.strip_prefix(&dir).unwrap().display().to_string();
            entries.push((name, e));
        }
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    assert!(
        entries.len() > 300,
        "the library's kinds: {}",
        entries.len()
    );
    let (mut total, mut low) = (Seen::default(), 0);
    // In yards of twenty, each kind in its own cell along a row, its widest side and 8 m apart.
    for batch in entries.chunks(20) {
        let mut x = 0;
        let mut things = Vec::new();
        for (name, e) in batch {
            let [w, _, d] = bounds(e).unwrap();
            let cell = w.max(d).min(60_000) + 8_000;
            things.push(Placed {
                name: name.clone(),
                entry: e.clone(),
                at: [x + cell / 2, 0],
            });
            x += cell;
        }
        let half = things
            .iter()
            .map(|p| bounds(&p.entry).unwrap()[2])
            .max()
            .unwrap_or(0)
            .min(60_000)
            / 2
            + 6_000;
        let (mut t, ground, _) = yard(&things, [-4_000, -half, x + 4_000, half]);
        let s = sweep(&t, ground, &things);
        total.on_top += s.on_top;
        total.kept_off += s.kept_off;
        total.at_ground += s.at_ground;
        for p in &things {
            let top = solids_of(&p.entry).map(|v| rows(&v));
            let [_, h, _] = bounds(&p.entry).unwrap();
            if top.is_some() && h <= 220 {
                low += 1;
                across(&mut t, ground, p);
            }
        }
    }
    println!(
        "{} kinds swept, {low} low walked across: {total:?}",
        entries.len()
    );
}

/// #5916, the stride: five beams lying on the ground 300 mm apart (a rack's parts laid out) are stepped over one
/// after another at the ground, and a narrow box a stride high (110 mm) is stepped over where one a millimetre higher
/// is walked round.
#[test]
fn beams_laid_out_side_by_side_are_stepped_over_and_a_stride_is_110_mm() {
    let beams: Vec<Placed> = (0..5)
        .map(|k| Placed {
            name: format!("beam {k}"),
            entry: kit_box("beam", [51, 102, 2_743]),
            at: [k * 300 - 600, 0],
        })
        .collect();
    let (mut t, ground, _) = yard(&beams, [-20_000, -20_000, 20_000, 20_000]);
    println!("beams: {:?}", sweep(&t, ground, &beams));
    for x in [-600, -450, 0, 150, 600] {
        assert_eq!(
            stood(&t, ground, id(1), x, 0).map(|b| b.pose.position.y),
            Some(0),
            "at the ground among the beams, x = {x} mm"
        );
    }
    let row = Placed {
        name: "the row of beams".into(),
        entry: kit_box("row", [1_251, 102, 2_743]),
        at: [0, 0],
    };
    assert_eq!(
        across(&mut t, ground, &row),
        Some(vec![0]),
        "stepped over, all five, at the ground"
    );
    let post = |name: &str, h: i64, x: i64| Placed {
        name: name.into(),
        entry: kit(
            name,
            [300, h, 300],
            &format!(r#"{{"kind": "cyl", "at": [0, 0, 0], "r": 150, "h": {h}}}"#),
        ),
        at: [x, 0],
    };
    let things = [post("stride", 110, -4_000), post("over_stride", 111, 4_000)];
    let (mut t, ground, _) = yard(&things, [-20_000, -20_000, 20_000, 20_000]);
    println!("stride: {:?}", sweep(&t, ground, &things));
    assert_eq!(
        stood(&t, ground, id(1), -4_000, 0).map(|b| b.pose.position.y),
        Some(0),
        "110 mm is stepped over"
    );
    assert!(
        stood(&t, ground, id(1), 4_000, 0).is_none(),
        "111 mm is walked round"
    );
    for p in &things {
        assert_eq!(
            across(&mut t, ground, p),
            Some(vec![0]),
            "{}: at the ground",
            p.name
        );
    }
}

/// Walks a body from `from` to `to` (mm) and gives how many ticks its middle was over a box of `things` (each on its
/// own middle, unturned), and how many the walk took.
fn over_on_the_way(things: &[Placed], from: [i64; 2], to: [i64; 2]) -> (usize, usize) {
    over_past(things, from, to, &[], 0)
}

/// As [`over_on_the_way`], with others standing at `by`, on ground that rises `slope` mm a metre.
fn over_past(
    things: &[Placed],
    from: [i64; 2],
    to: [i64; 2],
    by: &[[i64; 2]],
    slope: i64,
) -> (usize, usize) {
    let area = [-20_000, -20_000, 20_000, 20_000];
    let (mut t, ground, _) = yard_on(things, area, slope, Entries::AtImport);
    let me = stood(&t, ground, id(2), from[0], from[1]).expect("a body at the start");
    let mut c = Runner::new(TICK);
    let goal = Vec3::new(to[0] * 1000, to[0] * slope, to[1] * 1000);
    walk(&mut c, &mut t, me, SPEED, ground, goal).expect("the walk starts");
    for (k, [x, z]) in by.iter().enumerate() {
        let other = stood(&t, ground, id(3 + k as u64), *x, *z).expect("room for the other");
        c.add_body(common::humanoid(), other).unwrap();
    }
    let (mut over, mut ticks) = (0, 0);
    while !c.runs.is_empty() && ticks < 4_000 {
        c.tick(&mut t)
            .unwrap_or_else(|e| panic!("refused: {}: {}", e.name, e.detail));
        ticks += 1;
        let p = c.controller.body(id(2)).unwrap().pose.position;
        over += usize::from(things.iter().any(|b| {
            let [w, _, d] = bounds(&b.entry).unwrap();
            (p.x - b.at[0] * 1000).abs() <= w * 500 && (p.z - b.at[1] * 1000).abs() <= d * 500
        }));
    }
    let there = arrived(&c, id(2)).is_some();
    assert!(there, "{from:?} to {to:?} past {by:?} arrives");
    (over, ticks)
}

/// #8555: a body steps across a thing lying low and loose, and goes round it rather than walk along it or over a broad
/// one. A thing that is not loose, and one it can only be reached over, are walked on as before.
#[test]
fn a_loose_low_thing_is_crossed_but_not_walked_along() {
    let at = |entry: Json, at: [i64; 2]| Placed {
        name: "lying".into(),
        entry,
        at,
    };
    let stud = || load_box("stud", [89, 38, 1_830]);
    let sheet = || load_box("sheet", [1_220, 18, 2_440]);
    // Across it: straight over, a few ticks.
    let (over, ticks) = over_on_the_way(&[at(stud(), [0, 0])], [-3_000, 0], [3_000, 0]);
    let (_, bare) = over_on_the_way(&[], [-3_000, 0], [3_000, 0]);
    assert!((1..=3).contains(&over), "crossed in a stride: {over}");
    assert_eq!(ticks, bare, "and no further than with nothing there");
    // Along it, over a sheet, and along the middle one of five laid out: beside it, at most a tenth longer (the sheet:
    // a fifth).
    let row: Vec<Placed> = (-2..=2).map(|k| at(stud(), [560 * k, 0])).collect();
    for (things, most) in [
        (vec![at(stud(), [0, 0])], 110),
        (vec![at(sheet(), [0, 0])], 120),
        (row, 110),
    ] {
        for (a, b) in [([0, -3_000], [0, 3_000]), ([0, 3_000], [20, -3_000])] {
            let (over, ticks) = over_on_the_way(&things, a, b);
            assert_eq!(over, 0, "{} things, {a:?} to {b:?}", things.len());
            assert!(ticks * 100 <= bare * most, "{ticks} ticks, {bare} bare");
        }
    }
    // One stands where the way beside the thing begins: the walker goes on by it, and is not held up for that point.
    for x in [-345, 345] {
        let by = [[x, -1_215]];
        let (over, ticks) = over_past(&[at(stud(), [0, 0])], [0, -3_000], [0, 3_000], &by, 0);
        assert_eq!(over, 0, "past the one at {x}");
        assert!(ticks * 100 <= bare * 115, "{ticks} ticks, {bare} bare");
    }
    // Sent onto a sheet, and off it: it goes there.
    let (over, _) = over_on_the_way(&[at(sheet(), [0, 0])], [0, -3_000], [0, 0]);
    assert!(over > 0, "it stands on the sheet");
    over_on_the_way(&[at(sheet(), [0, 0])], [0, 0], [0, 3_000]);
    // Among sheets on every side, where no way round is known, and from beside or on a stud: it goes, and arrives.
    let field: Vec<Placed> = (-2..=2)
        .flat_map(|i| (-1..=1).map(move |j| (i, j)))
        .map(|(i, j)| at(sheet(), [1_230 * i, 2_450 * j]))
        .collect();
    let (over, ticks) = over_on_the_way(&field, [0, 0], [0, 6_000]);
    assert!(over > 0 && ticks * 100 <= bare * 115, "{ticks} ticks");
    for x in [0, 60, 250] {
        let (_, ticks) = over_on_the_way(&[at(stud(), [0, 0])], [x, 0], [0, 3_000]);
        assert!(ticks * 100 <= bare * 65, "from {x}: {ticks} ticks");
    }
    // Near a thing that stands it is walked along, as if it did not lie there; farther off it is gone round.
    let post = |x: i64| at(kit_box("post", [100, 2_000, 100]), [x, 0]);
    let (over, ticks) =
        over_on_the_way(&[at(stud(), [0, 0]), post(1_200)], [0, -3_000], [0, 3_000]);
    assert!(over > 3 && ticks == bare, "by a post: {over}, {ticks}");
    let (over, _) = over_on_the_way(&[at(stud(), [0, 0]), post(3_000)], [0, -3_000], [0, 3_000]);
    assert_eq!(over, 0, "a post 3 m off");
    // On ground that rises, across the way and along it, as on the level.
    for slope in [20, 50, 100] {
        for x in [-6_000, 6_000] {
            for (thing, most) in [(stud(), 110), (sheet(), 120)] {
                let (over, ticks) =
                    over_past(&[at(thing, [x, 0])], [x, -3_000], [x, 3_000], &[], slope);
                assert_eq!(over, 0, "at {x}, {slope} mm a metre");
                assert!(ticks * 100 <= bare * most, "{ticks} ticks, {bare} bare");
            }
        }
    }
    // A thing nobody can carry is ground cover or a top, and is walked on as before.
    let fixed = kit_box("board", [89, 38, 1_830]);
    let (over, _) = over_on_the_way(&[at(fixed, [0, 0])], [0, -3_000], [0, 3_000]);
    assert!(over > 0, "a fixed board is walked along");
}

/// #8555: somebody stands in a way with low things lying along both sides of it. The walker goes past and arrives, in at
/// most half as long again as past the same bodies with nothing lying there: it is not led back again and again to
/// where it was pushed aside from, and a step aside onto what lies there is open to it.
#[test]
fn a_walker_gets_past_somebody_between_loose_low_things() {
    let sheet = |z: i64| Placed {
        name: "sheet".into(),
        entry: load_box("sheet", [2_440, 18, 1_220]),
        at: [0, z],
    };
    let stud = |z: i64| Placed {
        name: "stud".into(),
        entry: load_box("stud", [1_830, 38, 89]),
        at: [0, z],
    };
    let mut yards = Vec::new();
    for z in [650, 800, 1_000] {
        yards.push(vec![sheet(z), sheet(-z)]);
    }
    for z in [250, 400, 600] {
        yards.push(
            (0..4)
                .flat_map(|k| [stud(z + 200 * k), stud(-z - 200 * k)])
                .collect(),
        );
    }
    for things in &yards {
        let mut said = Vec::new();
        for by in [
            &[[0, 0]][..],
            &[[0, 20]],
            &[[-600, 0]],
            &[[0, -300], [0, 300]],
            &[[-500, 0], [500, 0]],
        ] {
            for z in [0, 150] {
                let (from, to) = ([-4_000, z], [4_000, 0]);
                let (_, bare) = over_past(&[], from, to, by, 0);
                let (_, ticks) = over_past(things, from, to, by, 0);
                said.push((ticks, bare));
            }
        }
        let first = things.first().map(|t| (&t.name, t.at));
        println!("{} things, the first {first:?}: {said:?}", things.len());
        for (ticks, bare) in said {
            assert!(ticks * 2 <= bare * 3, "{ticks} ticks, {bare} bare");
        }
    }
}

/// #5916, slopes: on terrain rising 100 mm a metre, a box is stood on only where it is low all over. A wide box
/// 150 mm over the ground at its middle stands 250 mm over it at its downhill side: no top, it is cut, and no body
/// stands in it. One 100 mm over at its middle (200 mm at its downhill side) is stood on, its downhill side too. No
/// body about either is sunk, measured against the top however high over the terrain it stands.
#[test]
fn on_a_slope_a_box_is_stood_on_only_where_it_is_low_all_over() {
    let things = [
        Placed {
            name: "steep_box".into(),
            entry: kit_box("steep_box", [2_000, 150, 2_000]),
            at: [-4_000, 0],
        },
        Placed {
            name: "low_all_over".into(),
            entry: kit_box("low_all_over", [2_000, 100, 2_000]),
            at: [4_000, 0],
        },
    ];
    let (mut t, ground, _) = yard_on(
        &things,
        [-20_000, -20_000, 20_000, 20_000],
        100,
        Entries::AtImport,
    );
    println!("slope: {:?}", sweep(&t, ground, &things));
    for (dx, dz) in [(0, 0), (-900, 0), (-900, 900), (900, 0)] {
        assert!(
            stood(&t, ground, id(1), -4_000 + dx, dz).is_none(),
            "nobody stands in the box 250 mm over its downhill side, at ({dx}, {dz}) mm from its middle"
        );
    }
    for x in [4_000, 3_100, 4_900] {
        assert_eq!(
            stood(&t, ground, id(1), x, 0).map(|b| b.pose.position.y),
            Some(500_000),
            "on the low box's top at x = {x} mm"
        );
    }
    for p in &things {
        assert!(across(&mut t, ground, p).is_some(), "{}: a way", p.name);
    }
}

/// A kit box that can be carried: it has a grip point ([`carried_kind`]). It lists its own low box
/// (`geometry.solids_mm`, as a rack's beams and decks do): a load lower than a step gets none from its bounds.
fn load_box(name: &str, [w, h, d]: [i64; 3]) -> Json {
    parse(&format!(
        r#"{{"format": "souls-entry/1", "kind": "kit:{name}", "owner": "thing",
            "geometry": {{"bounds_mm": [{w}, {h}, {d}],
                          "solids_mm": [[0, 0, {}, {}, 0, 0, {h}]],
                          "parts": [{{"kind": "box", "at": [0, {}, 0], "size": [{w}, {h}, {d}]}}]}},
            "points": {{"grip": {{"role": "grip", "at_mm": [0, {h}, 0]}}}}, "text": {{"name": "{name}"}}}}"#,
        w / 2,
        d / 2,
        h / 2
    ))
    .unwrap()
}

/// #5916, loads, the sim's half of a carry (worldd's resting geometry gives a load set down its box): a thing whose
/// kind can be carried is never a top. A wide load 100 mm high set down under a
/// standing body, or beside it, leaves it at the ground and not sunk, where a fixed box the same size is stood on and
/// sinks the old pose; a higher load set down under it is walked round, and still sinks nobody. Lifted (no box), it
/// leaves the body at the ground.
#[test]
fn a_load_set_down_or_lifted_about_a_standing_soul_never_leaves_it_sunk() {
    let area = [-20_000, -20_000, 20_000, 20_000];
    let (empty, ground, _) = yard(&[], area);
    let me = stood(&empty, ground, id(1), 0, 0).expect("a body stands on the empty yard");
    let edits = [
        (
            "a wide load under it",
            load_box("sheets", [1_200, 100, 2_400]),
            [0, 0],
            Some(0),
            false,
        ),
        (
            "a wide load beside it",
            load_box("sheets", [1_200, 100, 2_400]),
            [700, 0],
            Some(0),
            false,
        ),
        (
            "a higher load under it",
            load_box("crate", [1_200, 200, 1_200]),
            [0, 0],
            None,
            false,
        ),
        (
            "a fixed box under it",
            kit_box("sheets", [1_200, 100, 2_400]),
            [0, 0],
            Some(100_000),
            true,
        ),
    ];
    for (what, entry, at, y, sinks) in edits {
        let p = Placed {
            name: what.to_owned(),
            entry,
            at,
        };
        let (mut t, g, _) = yard(std::slice::from_ref(&p), area);
        println!("{what}: {:?}", sweep(&t, g, std::slice::from_ref(&p)));
        let again = t.relocate(&me).ok();
        assert_eq!(
            again.map(|b| b.pose.position.y),
            y,
            "after {what}, found again at"
        );
        if let Some(b) = again {
            assert_eq!(t.sunk(&b), None, "after {what}, not sunk");
        }
        assert_eq!(
            t.sunk(&me).is_some(),
            sinks,
            "after {what}, the old pose sunk: {:?}",
            t.sunk(&me)
        );
        if y == Some(0) {
            assert_eq!(
                across(&mut t, g, &p),
                Some(vec![0]),
                "{what}: stepped over at the ground"
            );
        }
    }
    // Lifted: the load is carried, and a carried thing gives no box.
    assert_eq!(empty.relocate(&me).ok().map(|b| b.pose.position.y), Some(0));
    assert_eq!(empty.sunk(&me), None);
}

/// #5983, a stored world: the load's box is in the tree with nothing on the thing to say it can be carried, as in a
/// world stored before #5916. Given its entries after the import, as worldd's start gives a stored world's tree the
/// entries of its folder, the load is never a top, as at an import with them. Without them it is read as a fixed box
/// (stood on, the old pose sunk): the decision is the entry's, not the thing's.
#[test]
fn a_stored_worlds_load_is_read_from_its_entries_at_each_cut() {
    let area = [-20_000, -20_000, 20_000, 20_000];
    let (empty, _, _) = yard(&[], area);
    let me = stood(&empty, empty.ground, id(1), 0, 0).expect("a body stands on the empty yard");
    let load = Placed {
        name: "a wide load under it".into(),
        entry: load_box("sheets", [1_200, 100, 2_400]),
        at: [0, 0],
    };
    for (given, y) in [
        (Entries::AtImport, Some(0)),
        (Entries::AfterImport, Some(0)),
        (Entries::Never, Some(100_000)),
    ] {
        let (t, g, _) = yard_on(std::slice::from_ref(&load), area, 0, given);
        let again = t.relocate(&me).ok().map(|b| b.pose.position.y);
        assert_eq!(
            again,
            y,
            "found again at, entries given {}",
            match given {
                Entries::AtImport => "at the import",
                Entries::AfterImport => "after it",
                Entries::Never => "never",
            }
        );
        assert_eq!(t.sunk(&me).is_some(), y != Some(0), "the old pose sunk");
        println!(
            "stored, {}: {:?}",
            y == Some(0),
            sweep(&t, g, std::slice::from_ref(&load))
        );
    }
}

/// One `entry` placed at the yard's middle, then turned by `turn` and raised `lift` µm: the town, its ground and the
/// thing.
fn posed(label: &str, entry: Json, turn: Quat, lift: i64) -> (Town, Id, Id) {
    use replica::effects::{
        Actor, Body as EffectBody, Cause, Change, ChangeRec, Effect, Envelope, Part, Rest,
    };
    use replica::pose::Pose;
    use replica::world_model::Audience;
    let p = Placed {
        name: label.into(),
        entry,
        at: [0, 0],
    };
    let (t, ground, ids) = yard(&[p], [-8000, -8000, 8000, 8000]);
    let mut tree = t.tree.frozen();
    let n = tree.node(tree.handle(ids[0]).unwrap()).unwrap();
    let old = n.place().unwrap();
    let frame = Frame {
        node: n.parent().unwrap(),
        slot: n.slot(),
    };
    let part = Part::of_effects(
        t.doors.header.hash().to_bytes(),
        vec![Effect {
            envelope: Envelope {
                sequence: tree.next(),
                at: 1,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: ids[0],
            },
            body: EffectBody::Changes(vec![ChangeRec {
                change: Change::Reparent {
                    node: ids[0],
                    from: frame,
                    pose: Pose {
                        frame,
                        position: Vec3::new(0, lift, 0),
                        orientation: turn,
                        support: old.support,
                    },
                },
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        }],
    )
    .unwrap();
    tree.apply(&t.doors.header, &part).unwrap();
    (Town::new(tree, ground, t.doors).unwrap(), ground, ids[0])
}

#[test]
fn posed_low_boxes_keep_collision_and_only_actual_horizontal_walking_tops() {
    let roll = |angle| {
        let [w, _, y, _] = Quat::from_yaw_mdeg(angle).unwrap().parts();
        Quat::new(w, 0, 0, y).unwrap()
    };
    for (label, entry, turn, lift, expected) in [
        (
            "oblique",
            kit_box("fixed", [2000, 150, 2000]),
            roll(2000),
            0,
            None,
        ),
        (
            "level",
            kit_box("fixed", [2000, 150, 2000]),
            Quat::IDENTITY,
            0,
            Some(150_000),
        ),
        (
            "carryable",
            load_box("load", [2000, 200, 2000]),
            Quat::IDENTITY,
            0,
            None,
        ),
        (
            "quarter",
            kit_box("fixed", [150, 2000, 2000]),
            roll(90_000),
            75_000,
            Some(150_000),
        ),
    ] {
        let (town, ground, thing) = posed(label, entry, turn, lift);
        let scene = sim::ground::scene::Scene::of(&town.tree, ground).unwrap();
        assert_eq!(scene.solids.len(), 1, "{label}: collision row retained");
        let projected = replica::kinds::solid::now(
            town.tree
                .node(town.tree.handle(thing).unwrap())
                .unwrap()
                .fields(),
            Vec3::new(0, lift, 0),
            turn,
        )
        .unwrap();
        assert_eq!(
            scene.solids[0].ring, projected[0].ring,
            "{label}: exact collision ring"
        );
        assert_eq!(
            (scene.solids[0].y0, scene.solids[0].y1),
            (projected[0].y0, projected[0].y1),
            "{label}: exact collision band"
        );
        assert_eq!(
            scene.tops.first().map(|s| s.y),
            expected,
            "{label}: only real admitted faces"
        );
        let x = if label == "quarter" { -1000 } else { 0 };
        assert_eq!(
            stood(&town, ground, id(3), x, 0).map(|b| b.pose.position.y),
            expected,
            "{label}: cut and standing height agree"
        );
    }
}

/// #6493: a low, wide, fixed box turned to any yaw, or tilted by less than 1/1024, is stood on at its top: its top
/// is its collision box's own ring, so the walk cut and the terrain's tops agree whatever the rounding. At 15°, 37°
/// and 45° most box sizes round a corner added from two turned half-axes 1 µm off one turned whole.
#[test]
fn a_low_box_turned_to_any_yaw_or_barely_tilted_is_stood_on() {
    let tiny = {
        let [w, _, y, _] = Quat::from_yaw_mdeg(1).unwrap().parts();
        Quat::new(w, 0, 0, y).unwrap()
    };
    let mut turns: Vec<(String, Quat)> = [15_000, 37_000, 45_000, 123_456]
        .map(|y| (format!("yaw {y}"), Quat::from_yaw_mdeg(y).unwrap()))
        .to_vec();
    turns.push((
        "yaw 37000, tilt 1".into(),
        Quat::from_yaw_mdeg(37_000).unwrap().then(tiny).unwrap(),
    ));
    for size in [
        [2000, 150, 2000],
        [2400, 150, 1500],
        [3000, 120, 1300],
        [1800, 150, 1600],
    ] {
        for (turn_label, turn) in &turns {
            let label = format!("{size:?} {turn_label}");
            let (town, ground, thing) = posed(&label, kit_box("fixed", size), *turn, 0);
            let scene = sim::ground::scene::Scene::of(&town.tree, ground).unwrap();
            let fields = town
                .tree
                .node(town.tree.handle(thing).unwrap())
                .unwrap()
                .fields();
            let collision = replica::kinds::solid::now(fields, Vec3::ZERO, *turn).unwrap();
            let top = collision[0].y1;
            assert!(
                (size[1] * 1000..size[1] * 1000 + 100).contains(&top),
                "{label}: top {top}"
            );
            assert_eq!(
                scene.tops.iter().map(|s| s.y).collect::<Vec<_>>(),
                vec![top],
                "{label}: its top is a terrain top"
            );
            assert_eq!(
                stood(&town, ground, id(3), 0, 0).map(|b| b.pose.position.y),
                Some(top),
                "{label}: stood on, not kept off"
            );
        }
    }
}

fn overhead(underside: i64) -> Placed {
    let top = underside + 100;
    Placed {
        name: "overhead".into(),
        entry: parse(&format!(
            r#"{{"format":"souls-entry/1","kind":"kit:overhead","owner":"thing",
            "geometry":{{"bounds_mm":[2400,{top},2400],
            "solids_mm":[[0,0,1200,1200,0,{underside},{top}]]}}}}"#
        ))
        .unwrap(),
        at: [0, 0],
    }
}

fn raised() -> Placed {
    Placed {
        name: "raised".into(),
        entry: kit_box("fixed", [2400, 200, 2400]),
        at: [0, 0],
    }
}

#[test]
fn headroom_follows_support_and_stature_in_both_directions() {
    use replica::kinds::sizes::{Build, Size};
    use replica::pose::{ControllerInput, Mode};
    let medium = Build {
        size: Size::Medium,
        ..Build::STANDARD
    };
    let tall = Build {
        height_mm: 1950,
        ..medium
    };
    let hover = Build {
        hover_mm: 200,
        ..medium
    };
    for (height, top, build, detour, blocked) in [
        (1900, true, Build::STANDARD, true, false),
        (1900, false, Build::STANDARD, false, false),
        (2050, true, medium, false, false),
        (2050, true, tall, false, true),
        (2050, false, tall, false, false),
        (2050, true, hover, false, true),
    ] {
        let mut things = vec![overhead(height)];
        if top {
            things.push(raised());
        }
        for side in [1, -1] {
            let (mut town, g, _) = yard(&things, [-7000, -6000, 7000, 6000]);
            town.prepare_classes([build.size]).unwrap();
            let who = id(2);
            town.set_class(who, build.size);
            let surface = &town.surfaces_for(build.size).unwrap()[&g];
            let frame = Frame {
                node: g,
                slot: None,
            };
            let from = Vec3::new(-side * 3_000_000, 0, 0);
            let to = Vec3::new(-from.x, 0, 0);
            let body = surface
                .place_built(who, frame, from, Quat::IDENTITY, build)
                .unwrap();
            assert_eq!(town.relocate(&body).unwrap(), body);
            let mut runner = Runner::new(TICK);
            runner
                .controller
                .add_built(common::humanoid(), body, build)
                .unwrap();
            if blocked {
                assert!(
                    surface
                        .place_built(who, frame, Vec3::ZERO, Quat::IDENTITY, build)
                        .is_err()
                );
                let mut probe = body;
                let input = ControllerInput {
                    velocity: Vec3::new(to.x - from.x, 0, 0),
                    mode: Mode::Surface,
                };
                let step = surface.step(&mut probe, input, 1_000_000, 0);
                assert_eq!(step.unwrap_err().name, "no-route");
                assert_eq!(probe, body);
                // A goal under it is refused. One past it is not, whatever hangs over the straight line (#9691): the
                // body goes round it (#8145; it was held before it).
                let path = walk(&mut runner, &mut town, body, SPEED, g, Vec3::ZERO);
                assert_eq!(path.unwrap_err().name, "no-route");
                walk(&mut runner, &mut town, body, SPEED, g, to).unwrap();
                for _ in 0..250 {
                    if runner.runs.is_empty() {
                        break;
                    }
                    runner.tick(&mut town).unwrap();
                    let p = runner.controller.body(who).unwrap().pose.position;
                    assert!(p.x.abs() > 1_200_000 || p.z.abs() > 1_200_000, "{p:?}");
                }
                assert!(
                    arrived(&runner, who).is_some(),
                    "{height}, {side}, {build:?}"
                );
                continue;
            }
            walk(&mut runner, &mut town, body, SPEED, g, to).unwrap();
            let mut deviation = 0;
            for _ in 0..250 {
                if runner.runs.is_empty() {
                    break;
                }
                runner.tick(&mut town).unwrap();
                let p = runner.controller.body(who).unwrap().pose.position;
                let dx = (p.x.abs() - 1_200_000).max(0);
                let dz = (p.z.abs() - 1_200_000).max(0);
                if dx * dx + dz * dz < (build.size.radius_mm() * 1000).pow(2) {
                    assert!(p.y + build.height_mm * 1000 <= height * 1000, "{p:?}");
                }
                deviation = deviation.max(p.z.abs());
            }
            assert!(
                arrived(&runner, who).is_some(),
                "{height}, {side}, {build:?}"
            );
            assert_eq!(deviation >= 1_200_000, detour);
        }
    }
}

#[test]
fn headroom_keeps_the_clear_side_of_a_partial_cover_and_a_slope() {
    for (y, open) in [
        (1949, false),
        (1950, false),
        (1999, false),
        (2000, true),
        (2001, true),
    ] {
        let (t, g, _) = yard(&[overhead(y), raised()], [-8000, -8000, 8000, 8000]);
        assert_eq!(stood(&t, g, id(2), 0, 0).is_some(), open, "underside {y}");
        assert!(stood(&t, g, id(2), 1220, 0).is_some());
    }
    let turned = parse(
        r#"{"format":"souls-entry/1","kind":"kit:turned","owner":"thing",
        "geometry":{"bounds_mm":[2400,2000,2400],"solids_mm":[
        [0,0,1200,1200,0,0,200],[0,0,1200,1200,0,1900,2000]]}}"#,
    )
    .unwrap();
    let yaw = Quat::from_yaw_mdeg(45_000).unwrap();
    let (t, g, _) = posed("turned", turned, yaw, 0);
    assert!(stood(&t, g, id(2), 1400, 0).is_none());
    assert!(stood(&t, g, id(2), 1000, 1000).is_some());
    let mut roof = overhead(1900);
    roof.at = [1500, 0];
    let (t, g, _) = yard(&[roof, raised()], [-8000, -8000, 8000, 8000]);
    assert!(stood(&t, g, id(2), -500, 0).is_some());
    assert!(stood(&t, g, id(2), 1000, 0).is_none());
    assert!(stood(&t, g, id(2), 1500, 0).is_some());
    let (t, g, _) = yard_on(
        &[overhead(1850)],
        [-8000, -8000, 8000, 8000],
        100,
        Entries::AtImport,
    );
    assert!(stood(&t, g, id(2), -1000, 0).is_some());
    assert!(stood(&t, g, id(2), 1000, 0).is_none());
}

#[test]
fn headroom_after_a_local_edit_matches_a_cold_cut_across_four_squares() {
    use replica::effects::{
        Actor, Body as EffectBody, Cause, Change, ChangeRec, Effect, Envelope, Part, Rest,
    };
    use replica::kinds::sizes::Build;
    use replica::world_model::Audience;
    use sim::ground::scene::{F_SOLIDS, F_TILES};
    use sim::links::Doors;
    let (mut t, g, ids) = yard(&[overhead(2100)], [-8000, -8000, 8000, 8000]);
    let frame = Frame {
        node: g,
        slot: None,
    };
    let tall = Build {
        height_mm: 1950,
        ..Build::STANDARD
    };
    // Only the middle sample changes, on each of the four tiles meeting at the origin.
    let hill = |height: i32| {
        let mut tiles = t.tree.node(t.tree.handle(g).unwrap()).unwrap().fields()[&F_TILES].clone();
        let Value::Array(rows) = &mut tiles else {
            panic!()
        };
        for row in rows {
            let Value::Array(r) = row else { panic!() };
            let index = |k: usize| if r[k] == Value::Uint(0) { 0 } else { 2 };
            let at = 4 * (index(0) + 3 * index(1));
            let Value::Bytes(h) = &mut r[2] else { panic!() };
            h[at..at + 4].copy_from_slice(&height.to_le_bytes());
        }
        tiles
    };
    let roof = |y| solids_of(&overhead(y).entry).unwrap();
    for (node, field, to, fits) in [
        (ids[0], F_SOLIDS, roof(1900), [true, false]),
        (g, F_TILES, hill(150), [false, false]),
        (g, F_TILES, hill(0), [true, false]),
        (ids[0], F_SOLIDS, roof(2100), [true, true]),
    ] {
        let part = Part::of_effects(
            t.doors.header.hash().to_bytes(),
            vec![Effect {
                envelope: Envelope {
                    sequence: t.tree.next(),
                    at: 1,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience: Audience::Everyone,
                    node,
                },
                body: EffectBody::Changes(vec![ChangeRec {
                    change: Change::Set {
                        node,
                        field,
                        to,
                        by: None,
                    },
                    rest: Rest::new(),
                }]),
                events: None,
                rest: Rest::new(),
            }],
        )
        .unwrap();
        let (tree, header) = (t.tree.frozen(), &t.doors.header);
        let r = Town::rebuild(tree, header, g, &t.versions, &t.basis(), &part).unwrap();
        assert!(!r.whole());
        t.install(r, &part).unwrap();
        let d = &t.doors;
        let cold = Town::new(
            t.tree.frozen(),
            g,
            Doors::new(d.header.clone(), d.rules.clone(), d.next),
        )
        .unwrap();
        for surface in [
            &t.surfaces[&g],
            &cold.surfaces[&g],
            &t.basis().surface(tall.size, g, g).unwrap(),
        ] {
            for (build, ok) in [Build::STANDARD, tall].into_iter().zip(fits) {
                for x in [-1000, 1000] {
                    for z in [-1000, 1000] {
                        let p = Vec3::new(x, 0, z);
                        let placed = surface.place_built(id(2), frame, p, Quat::IDENTITY, build);
                        assert_eq!(placed.is_ok(), ok, "{field} {fits:?} {build:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn headroom_can_close_the_only_entrance() {
    let walls = Placed {
        name: "walls".into(),
        entry: parse(
            r#"{"format":"souls-entry/1","kind":"kit:walls","owner":"thing",
        "geometry":{"bounds_mm":[3200,2400,2200],"solids_mm":[
          [0,-1000,1600,100,0,0,2400],[0,1000,1600,100,0,0,2400],
          [1500,0,100,1000,0,0,2400]]}}"#,
        )
        .unwrap(),
        at: [2200, 0],
    };
    let (mut t, g, _) = yard(
        &[walls, overhead(1900), raised()],
        [-8000, -8000, 8000, 8000],
    );
    for x in [-2500, 2500] {
        let body = stood(&t, g, id(2), x, 0).unwrap();
        let goal = Vec3::new(-x * 1000, 0, 0);
        let mut runner = Runner::new(TICK);
        let result = walk(&mut runner, &mut t, body, SPEED, g, goal);
        assert_eq!(result.unwrap_err().name, "no-route");
    }
}

/// A thing at `at` (mm) of the boxes `solids`, all within `half` (x and z) of its middle and below `top`.
fn boxes(name: &str, at: [i64; 2], half: [i64; 2], top: i64, solids: &str) -> Placed {
    let [w, d] = half.map(|h| 2 * h);
    Placed {
        name: name.into(),
        entry: parse(&format!(
            r#"{{"format":"souls-entry/1","kind":"kit:{name}","owner":"thing",
            "geometry":{{"bounds_mm":[{w},{top},{d}],"solids_mm":[{solids}]}}}}"#
        ))
        .unwrap(),
        at,
    }
}

/// How one body's walk went: its places, whether it arrived, the name the never-stuck ladder ended it by, how the
/// skill ended, and the route searches it took.
struct Went {
    places: Vec<Vec3>,
    arrived: bool,
    ended: Option<&'static str>,
    skill: String,
    searches: u64,
}

/// A body `height` mm tall walks from `from` to `to` (mm) among `things`, with the never-stuck ladder, for at most 60 s.
fn went(things: &[Placed], height: i64, from: [i64; 2], to: [i64; 2]) -> Went {
    went_past(things, height, from, to, &[])
}

/// [`went`] with usual bodies who stand at `standing` (mm) all the while.
fn went_past(
    things: &[Placed],
    height: i64,
    from: [i64; 2],
    to: [i64; 2],
    standing: &[[i64; 2]],
) -> Went {
    let build = replica::kinds::sizes::Build {
        height_mm: height,
        ..replica::kinds::sizes::Build::STANDARD
    };
    let (mut t, g, _) = yard(things, [-7000, -7000, 7000, 7000]);
    let frame = Frame {
        node: g,
        slot: None,
    };
    let at = |p: [i64; 2]| Vec3::new(p[0] * 1000, 0, p[1] * 1000);
    let who = id(2);
    let body = t.surfaces_for(build.size).unwrap()[&g]
        .place_built(who, frame, at(from), Quat::IDENTITY, build)
        .unwrap();
    let (mut r, mut l) = (Runner::new(TICK), Ladder::new());
    r.controller
        .add_built(common::humanoid(), body, build)
        .unwrap();
    for (k, p) in (100..).zip(standing) {
        let still = t.surfaces_for(build.size).unwrap()[&g]
            .place(id(k), frame, at(*p), Quat::IDENTITY)
            .unwrap();
        r.controller.add(common::humanoid(), still).unwrap();
    }
    t.spent.set(Spent::default());
    let legs = walk(&mut r, &mut t, body, SPEED, g, at(to)).expect("a plan");
    l.add(who, id(10_001), SPEED, g, at(to), legs);
    let mut places = vec![body.pose.position];
    while !r.runs.is_empty() && places.len() <= 1200 {
        l.step(&mut r, &mut t).unwrap();
        places.push(r.controller.body(who).unwrap().pose.position);
    }
    let ended = l.log.iter().find_map(|rec| match &rec.rung {
        Rung::Ended { name, .. } => Some(*name),
        _ => None,
    });
    let w = Went {
        arrived: arrived(&r, who).is_some(),
        ended,
        skill: format!("{:?}", r.ended.get(&who)),
        searches: t.spent.get().searches,
        places,
    };
    println!(
        "{height} mm: arrived {}, ended {:?}, {}, {} searches, {:.1} s, at {:?}",
        w.arrived,
        w.ended,
        w.skill,
        w.searches,
        (w.places.len() - 1) as f64 / 20.0,
        w.places[w.places.len() - 1]
    );
    w
}

/// #8061: a wall stands across the straight way, and the look ahead, which slides along it, passes under something
/// 1.88 m up; the way round the wall does not. A body 1.9 m tall goes round, as one of 1.75 m does. Before, its walk
/// ended there with `souls:no-way`.
#[test]
fn headroom_over_the_look_ahead_leaves_the_way_round_open() {
    let things = [
        boxes("wall", [0, 0], [100, 5000], 2400, "[0,0,100,5000,0,0,2400]"),
        boxes(
            "low",
            [-1000, 2200],
            [200, 200],
            1980,
            "[0,0,200,200,0,1880,1980]",
        ),
    ];
    for height in [1750, 1900] {
        let w = went(&things, height, [-3000, 0], [3000, 3000]);
        assert!(w.arrived, "{height} mm: {:?} {}", w.ended, w.skill);
    }
}

/// #9691: something 1.88 m up hangs over the straight line to a goal, not over the goal and not over the way there, which
/// goes round a wall. A body 1.9 m tall gets there, as one of 1.75 m does. Before, it was refused before it set out.
#[test]
fn headroom_over_the_straight_line_alone_refuses_no_walk() {
    let things = [
        boxes("wall", [0, 0], [100, 5000], 2400, "[0,0,100,5000,0,0,2400]"),
        boxes(
            "low",
            [-1000, 0],
            [200, 200],
            1980,
            "[0,0,200,200,0,1880,1980]",
        ),
    ];
    for height in [1750, 1900] {
        let w = went(&things, height, [-3000, 0], [3000, 0]);
        assert!(w.arrived, "{height} mm: {:?} {}", w.ended, w.skill);
    }
}

/// #8061: the only way through a wall is 1.88 m high. A body of 1.75 m walks through it; one of 1.9 m is refused by
/// name and is never under it.
#[test]
fn headroom_on_the_only_way_ends_the_walk_by_name() {
    let things = [
        boxes(
            "wall",
            [0, 0],
            [100, 7000],
            2400,
            "[0,-2000,100,5000,0,0,2400],[0,5700,100,1300,0,0,2400]",
        ),
        boxes(
            "low",
            [0, 3700],
            [600, 700],
            1980,
            "[0,0,600,700,0,1880,1980]",
        ),
    ];
    let (from, to) = ([-3000, 0], [3000, 0]);
    assert!(went(&things, 1750, from, to).arrived, "the way is there");
    let w = went(&things, 1900, from, to);
    assert!(!w.arrived);
    assert_eq!(w.ended, Some("no-route"), "{}", w.skill);
    assert!(w.searches <= 5, "{} searches", w.searches);
    for p in &w.places {
        assert!(
            p.x.abs() > 600_000 || (p.z - 3_700_000).abs() > 700_000,
            "under it at {p:?}"
        );
    }
}

/// #8145: nothing is between a body and its goal but what hangs 1.88 m up. One of 1.75 m walks straight under it; one of
/// 1.9 m goes round it and is never under it. Before, it stood where the thing began until its walk ended.
#[test]
fn headroom_is_gone_round_where_the_ground_under_it_is_open() {
    let things = [boxes(
        "low",
        [0, 0],
        [300, 3000],
        1980,
        "[0,0,300,3000,0,1880,1980]",
    )];
    let (from, to) = ([-3000, 0], [3000, 0]);
    let usual = went(&things, 1750, from, to);
    assert!(usual.arrived, "{:?} {}", usual.ended, usual.skill);
    assert!(usual.places.iter().all(|p| p.z.abs() < 50_000));
    let w = went(&things, 1900, from, to);
    assert!(w.arrived, "{:?} {}", w.ended, w.skill);
    assert!(w.searches <= 5, "{} searches", w.searches);
    for p in &w.places {
        assert!(
            p.x.abs() > 300_000 || p.z.abs() > 3_000_000,
            "under it at {p:?}"
        );
    }
}

/// The same round a beam on two pairs of posts, from beside it to a place on its other side: every turn is taken wide
/// enough that no step of it ends under the beam.
#[test]
fn headroom_is_gone_round_from_close_by() {
    let posts = "[-850,-1500,50,50,0,0,1800],[-850,1500,50,50,0,0,1800],[850,-1500,50,50,0,0,1800],\
                 [850,1500,50,50,0,0,1800]";
    let beam = "[-850,0,50,1550,0,1900,2000]";
    let solids = format!("{posts},{beam}");
    let things = [boxes("shade", [1000, 0], [900, 1550], 2000, &solids)];
    // Its room beside what stands: its radius and the ground's margin.
    let edge = 150 - 50 - 341;
    for (from, to) in [
        ([-300, 960], [1900, 960]),
        ([edge - 10, -960], [1900, 960]),
        ([1900, 960], [-300, 960]),
        ([-300, 960], [600, -960]),
    ] {
        let w = went(&things, 2000, from, to);
        assert!(w.arrived, "{from:?} to {to:?}: {:?} {}", w.ended, w.skill);
        assert!(
            w.searches <= 8,
            "{from:?} to {to:?}: {} searches",
            w.searches
        );
        for p in &w.places {
            let off = [(p.x - 150_000).abs() - 50_000, p.z.abs() - 1_550_000].map(|d| d.max(0));
            let far = off[0].pow(2) + off[1].pow(2) >= 280_000_i64.pow(2);
            assert!(far, "{from:?} to {to:?}: under it at {p:?}");
        }
    }
}

/// #8145: somebody stands at the beam's end, where the shortest way round it goes. The way goes round them too, not in
/// between, where a usual body would give way under the beam. With both ends shut the walk ends by name, as any other
/// does that comes no nearer.
#[test]
fn headroom_is_gone_round_past_somebody_who_stands_at_its_end() {
    let beam = "[-850,0,50,1550,0,1900,2000]";
    let things = [boxes("shade", [1000, 0], [900, 1550], 2000, beam)];
    let (from, to) = ([1400, 960], [-400, -700]);
    for height in [1750, 2000] {
        let w = went_past(&things, height, from, to, &[[1000, 1740]]);
        assert!(w.arrived, "{height} mm: {:?} {}", w.ended, w.skill);
        for p in &w.places {
            let off = [p.x - 1_000_000, p.z - 1_740_000];
            let far = off[0].pow(2) + off[1].pow(2) >= 500_000_i64.pow(2);
            assert!(far, "{height} mm: into who stands there, at {p:?}");
        }
    }
    let wall = "[-850,0,50,1550,0,1900,2000],[-850,1900,50,350,0,0,2400],[-850,-1900,50,350,0,0,2400],\
                [400,2200,1300,50,0,0,2400],[400,-2200,1300,50,0,0,2400],[1650,0,50,2250,0,0,2400]";
    let shut = [boxes("shut", [1000, 0], [1700, 2250], 2400, wall)];
    assert!(went(&shut, 1750, from, to).arrived, "a usual one walks out");
    let w = went_past(&shut, 2000, from, to, &[[1000, 1740]]);
    assert!(!w.arrived && w.ended.is_some(), "{:?} {}", w.ended, w.skill);
}

/// Two rails 1.90 m up, 1.6 m apart, each 3.1 m long: a body of 2.00 m has a strip between them, open at both ends.
const RAILS: &str = "[-850,0,50,1550,0,1900,2000],[850,0,50,1550,0,1900,2000]";

/// Whether a body at `p` is under one of them.
fn under_a_rail(p: Vec3) -> bool {
    let off = [
        ((p.x.abs() - 850_000).abs() - 50_000).max(0),
        (p.z.abs() - 1_550_000).max(0),
    ];
    off[0].pow(2) + off[1].pow(2) < 280_000_i64.pow(2)
}

fn of_height(height_mm: i64) -> replica::kinds::sizes::Build {
    replica::kinds::sizes::Build {
        height_mm,
        ..replica::kinds::sizes::Build::STANDARD
    }
}

/// #8145: a body's step beside something too low is the very step it was wherever that is allowed, over many at random,
/// with nothing there, a wall, and a wall and rails. Where it is refused, the body goes along the edge, half of what it
/// asked at least and no farther, never back and never under it, or stands as before. A usual body never meets the
/// difference.
#[test]
fn headroom_beside_a_step_changes_no_step_that_is_allowed() {
    use replica::pose::{ControllerInput, Mode};
    let wall = || {
        let solids = "[0,0,1500,50,0,0,2400]";
        boxes("wall", [0, 2600], [1500, 50], 2400, solids)
    };
    let rails = || boxes("rails", [0, 0], [900, 1550], 2000, RAILS);
    // A generator of whole numbers (xorshift), seeded: the same cases every run.
    let mut seed = 0x8145_u64;
    let mut n = |most: i64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        i64::try_from(seed >> 1).unwrap() % (2 * most + 1) - most
    };
    for things in [vec![], vec![wall()], vec![wall(), rails()]] {
        let (t, g, _) = yard(&things, [-7000, -7000, 7000, 7000]);
        let frame = Frame {
            node: g,
            slot: None,
        };
        for height in [1750, 2000] {
            let build = of_height(height);
            let s = &t.surfaces_for(build.size).unwrap()[&g];
            let (mut same, mut along, mut stood) = (0, 0, 0);
            for _ in 0..60_000 {
                let from = Vec3::new(n(2_500_000), 0, n(3_500_000));
                let v = Vec3::new(n(3_000_000), 0, n(3_000_000));
                let Ok(body) = s.place_built(id(2), frame, from, Quat::IDENTITY, build) else {
                    continue;
                };
                let input = ControllerInput {
                    velocity: v,
                    mode: Mode::Surface,
                };
                let (mut a, mut b) = (body, body);
                let was = s.step(&mut a, input, TICK, 0);
                let is = s.step_beside(&mut b, input, TICK, 0, &|_, _| true);
                if was.is_ok() {
                    assert_eq!((a, was), (b, is), "{from:?} {v:?}");
                    same += 1;
                    continue;
                }
                if is.is_err() {
                    assert_eq!((b, was), (body, is), "{from:?} {v:?}");
                    stood += 1;
                    continue;
                }
                along += 1;
                let (p, q) = (body.pose.position, b.pose.position);
                let d = [q.x - p.x, q.z - p.z];
                assert!(
                    s.head_clear(&body, p, q) && !under_a_rail(q),
                    "{p:?} {v:?} {q:?}"
                );
                assert!(d[0] * v.x + d[1] * v.z > 0, "back: {p:?} {v:?} {q:?}");
                let asked = (v.x.pow(2) + v.z.pow(2)).isqrt() / 20;
                let went = (d[0].pow(2) + d[1].pow(2)).isqrt();
                assert!(
                    (asked / 2 - 3..=asked + 3).contains(&went),
                    "{went} of {asked}: {p:?} {v:?} {q:?}"
                );
            }
            println!(
                "{height} mm, {} things: {same} the same, {along} along, {stood} stood",
                things.len()
            );
            assert!(same > 30_000);
            let low = things.len() == 2 && height == 2000;
            assert_eq!((along > 200, stood > 0), (low, low));
            assert!(low || along + stood == 0);
        }
    }
}

/// #8145: who pushes at a rail that is too low for them never gets under it, however long and at whatever slant. Straight
/// at it, more at it than along it, and in the corner of it and a wall, they stand quite still. One of usual height walks under.
#[test]
fn headroom_is_never_pushed_under_little_by_little() {
    use replica::pose::{ControllerInput, Mode};
    let solids = "[0,0,2500,50,0,0,2400]";
    let things = [
        boxes("rails", [0, 0], [900, 1550], 2000, RAILS),
        boxes("wall", [0, 1200], [2500, 50], 2400, solids),
    ];
    let (t, g, _) = yard(&things, [-7000, -7000, 7000, 7000]);
    let frame = Frame {
        node: g,
        slot: None,
    };
    let pushes = |height: i64, from: [i64; 2], v: [i64; 2]| -> Vec<Vec3> {
        let build = of_height(height);
        let s = &t.surfaces_for(build.size).unwrap()[&g];
        let at = Vec3::new(from[0] * 1000, 0, from[1] * 1000);
        let mut body = s
            .place_built(id(2), frame, at, Quat::IDENTITY, build)
            .unwrap();
        let input = ControllerInput {
            velocity: Vec3::new(v[0], 0, v[1]),
            mode: Mode::Surface,
        };
        (0..1200)
            .map(|_| {
                let _ = s.step_beside(&mut body, input, TICK, 0, &|_, _| true);
                body.pose.position
            })
            .collect()
    };
    let still = |places: &[Vec3]| places[600..].iter().all(|p| *p == places[599]);
    let usual = pushes(1750, [0, 0], [SPEED, 0]);
    assert!(usual.iter().any(|p| under_a_rail(*p)));
    for x in [-440, -300, 0, 170, 455] {
        for side in [1, -1] {
            let places = pushes(2000, [x, 0], [side * SPEED, 0]);
            assert!(places.iter().all(|p| !under_a_rail(*p) && p.z == 0));
            assert!(still(&places), "straight at it, from {x}");
            // Into the corner of the rail and the wall.
            for slant in [20, 200, 700, 1_400, 5_000] {
                let places = pushes(2000, [x, 0], [side * SPEED, slant * 1_000]);
                let under = places.iter().find(|p| under_a_rail(**p));
                assert_eq!(under, None, "from {x}, slant {slant}");
                assert!(places.iter().all(|p| p.z < 1_150_000), "through the wall");
                let last = places[1199];
                assert!(still(&places), "from {x}, slant {slant}: {last:?}");
            }
            // Out by the open end: past it, the rail is behind them.
            let places = pushes(2000, [x, 0], [side * 200_000, -SPEED]);
            let out = places.iter().position(|p| p.z < -1_900_000);
            let out = out.expect("out by the open end");
            assert!(places[..out].iter().all(|p| !under_a_rail(*p)));
        }
    }
}

/// #8145: two who go along something too low in the same tick, or one who does while the other goes as it asked, end no
/// nearer to each other than 315 mm, or than they were: over many at random about two rails that draw together, each
/// asking for no more than a walk's guard lets it. Some would, were nobody looked at. Who stands a metre higher, on a
/// deck above, holds nobody off.
#[test]
fn headroom_beside_a_step_keeps_two_apart_who_both_go_along_an_edge() {
    use replica::bodies::{Class, SkillShape, Want};
    use replica::pose::{ControllerInput, Mode};
    use sim::controller::{Controller, LANDING_ROOM};
    let legs = SkillShape {
        name: replica::encode::Name::new("test:legs").unwrap(),
        claims: vec![Want::All(Class::Locomotion)],
        blocks: Vec::new(),
        cancelled_by: Vec::new(),
    };
    let rails = "[-850,0,50,1550,10000,1900,2000],[850,0,50,1550,-10000,1900,2000]";
    let things = [boxes("rails", [0, 0], [1200, 1600], 2000, rails)];
    let (t, g, _) = yard(&things, [-7000, -7000, 7000, 7000]);
    let frame = Frame {
        node: g,
        slot: None,
    };
    let build = of_height(2000);
    let surfaces = t.surfaces_for(build.size).unwrap();
    let s = &surfaces[&g];
    let asks = |velocity: Vec3| ControllerInput {
        velocity,
        mode: Mode::Surface,
    };
    // Where the two are after one tick of the controller.
    let tick = |two: [(Body, Vec3); 2]| {
        let mut c = Controller::new();
        for (body, _) in two {
            c.add_built(common::humanoid(), body, build).unwrap();
        }
        let asked = two.map(|(b, v)| (b.id, c.claim(b.id, &legs).unwrap(), asks(v)));
        assert!(c.set_velocities(&asked).is_empty());
        c.step(surfaces, TICK, TICK);
        two.map(|(b, _)| c.body(b.id).unwrap().pose.position)
    };
    let mut seed = 0x4215_u64;
    let mut n = |most: i64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        i64::try_from(seed >> 1).unwrap() % (2 * most + 1) - most
    };
    let far = |a: Vec3, b: Vec3| ((a.x - b.x).pow(2) + (a.z - b.z).pow(2)).isqrt();
    // What the guard lets a walker ask for: toward the other, half of what is beyond the room, or nothing.
    let guarded = |from: Vec3, v: Vec3, other: Vec3| {
        let gap = far(from, other).max(1);
        let toward = (v.x / 20 * (other.x - from.x) + v.z / 20 * (other.z - from.z)) / gap;
        gap > 100_000 && toward <= (gap - LANDING_ROOM).max(0) / 2 - 10
    };
    let (mut some, mut both, mut kept_off, mut nearer) = (0, 0, 0, 0);
    for _ in 0..1_200_000 {
        let me = Vec3::new(n(900_000), 0, n(1_500_000));
        let them = Vec3::new(me.x + n(600_000), 0, me.z + n(600_000));
        let [v, w] = [(); 2].map(|()| Vec3::new(n(3_000_000), 0, n(3_000_000)));
        if !guarded(me, v, them) || !guarded(them, w, me) {
            continue;
        }
        let [Ok(a), Ok(b)] = [(2, me), (3, them)]
            .map(|(k, at)| s.place_built(id(k), frame, at, Quat::IDENTITY, build))
        else {
            continue;
        };
        let two = [(a, v), (b, w)];
        let low = two.map(|(mut body, v)| s.step(&mut body, asks(v), TICK, 0).is_err());
        if low == [false; 2] {
            continue;
        }
        let alone = two.map(|(mut body, v)| {
            let _ = s.step_beside(&mut body, asks(v), TICK, 0, &|_, _| true);
            body.pose.position
        });
        let [p, q] = tick(two);
        let least = far(me, them).min(LANDING_ROOM) - 3;
        assert!(
            far(p, q) >= least,
            "{} apart: {me:?} {v:?} to {p:?}, {them:?} {w:?} to {q:?}",
            far(p, q)
        );
        some += 1;
        both += u32::from(low == [true; 2] && p != me && q != them);
        nearer += u32::from(far(alone[0], alone[1]) < least);
        if p == me && alone[0] != me {
            kept_off += 1;
            let mut above = b;
            above.pose.position.y = skills::route::LEVEL;
            assert_eq!(tick([(a, v), (above, Vec3::ZERO)])[0], alone[0]);
            above.pose.position.y -= 1;
            assert_eq!(tick([(a, v), (above, Vec3::ZERO)])[0], me);
        }
    }
    println!(
        "{some} pairs with a step under a rail: {both} both along it, {kept_off} held off, {nearer} would end too near"
    );
    assert!(both > 200 && kept_off > 50 && nearer > 50);
}

/// #8145: two of 2.00 m set out through the strip between the rails from its two ends and meet there. Each steps aside for
/// the other and both come to the far end, never under a rail nor nearer to each other than 300 mm. Before, each stopped
/// at a rail's edge: its step went a little sideways too, and was refused whole.
#[test]
fn headroom_beside_the_way_holds_nobody_who_steps_aside_there() {
    let mut late = Vec::new();
    for x in [-280, 0, 280] {
        for z in [-280, 0, 280] {
            let things = [boxes("rails", [0, 0], [900, 1550], 2000, RAILS)];
            let (mut t, g, _) = yard(&things, [-7000, -7000, 7000, 7000]);
            let build = of_height(2000);
            let frame = Frame {
                node: g,
                slot: None,
            };
            let at = |p: [i64; 2]| Vec3::new(p[0] * 1000, 0, p[1] * 1000);
            let (mut r, mut l) = (Runner::new(TICK), Ladder::new());
            let two = [
                (id(2), [x, -1833], [0, 1740]),
                (id(3), [z, 1833], [0, -1740]),
            ];
            let bodies = two.map(|(who, from, _)| {
                let s = &t.surfaces_for(build.size).unwrap()[&g];
                s.place_built(who, frame, at(from), Quat::IDENTITY, build)
                    .unwrap()
            });
            for body in bodies {
                r.controller
                    .add_built(common::humanoid(), body, build)
                    .unwrap();
            }
            for (k, (body, (who, _, to))) in (10_001..).zip(bodies.into_iter().zip(two)) {
                let legs = walk(&mut r, &mut t, body, SPEED, g, at(to)).expect("a plan");
                l.add(who, id(k), SPEED, g, at(to), legs);
            }
            let mut ticks = 0;
            while !r.runs.is_empty() && ticks < 600 {
                l.step(&mut r, &mut t).unwrap();
                ticks += 1;
                let [p, q] = two.map(|(who, ..)| r.controller.body(who).unwrap().pose.position);
                for p in [p, q] {
                    assert!(!under_a_rail(p), "from {x} and {z}: under it at {p:?}");
                }
                let apart = ((p.x - q.x).pow(2) + (p.z - q.z).pow(2)).isqrt();
                assert!(apart >= 300_000, "from {x} and {z}: {apart} µm apart");
            }
            let there = two.map(|(who, ..)| arrived(&r, who).is_some());
            println!("from {x} and {z}: {there:?} after {ticks} ticks");
            if there != [true; 2] {
                late.push((x, z));
            }
        }
    }
    assert!(late.is_empty(), "never there, from {late:?}");
}

#[test]
fn headroom_preflights_track_and_glide_landings_before_departure() {
    use replica::kinds::sizes::Build;
    use sim::controller::{Glide, Track};
    use sim::host::Links;
    let area = [-7000, -6000, 7000, 6000];
    let (t, g, _) = yard(&[overhead(1900)], area);
    let (high, h, _) = yard(&[overhead(2100)], area);
    assert_eq!(g, h);
    let who = id(2);
    let from = Vec3::new(-3_000_000, 0, 0);
    let frame = Frame {
        node: g,
        slot: None,
    };
    for glide in [true, false] {
        for (build, fits) in [
            (Build::STANDARD, true),
            (
                Build {
                    height_mm: 1950,
                    ..Build::STANDARD
                },
                false,
            ),
            (
                Build {
                    hover_mm: 200,
                    ..Build::STANDARD
                },
                false,
            ),
        ] {
            let body = t.surfaces[&g]
                .place_built(who, frame, from, Quat::IDENTITY, build)
                .unwrap();
            assert_eq!(t.stands(&body, g, Vec3::ZERO), fits);
            assert!(t.stands(&body, g, from));
            // #8145: nor is it a place its walk could end at. One 20 mm under its edge is taken to be beside it.
            for (at, fits) in [(Vec3::ZERO, fits), (from, true)] {
                assert_eq!(t.may_walk_to(&body, at), fits, "{at:?}");
                assert_eq!(t.walk_spot(&body, g, at).is_some(), fits, "{at:?}");
                assert_eq!(t.beside_low(&body, g, at), at);
            }
            let edge = -(1_200 + 341) * 1000;
            let under = Vec3::new(edge + 20_000, 0, 0);
            let beside = if fits {
                under
            } else {
                Vec3::new(edge - 2_000, 0, 0)
            };
            assert_eq!(t.may_walk_to(&body, under), fits);
            assert_eq!(t.beside_low(&body, g, under), beside);
            assert!(t.may_walk_to(&body, beside));
            let launch = || {
                let mut r = Runner::new(TICK);
                let c = &mut r.controller;
                c.add_built(common::humanoid(), body, build).unwrap();
                if glide {
                    c.glide(
                        who,
                        Glide {
                            to: Vec3::ZERO,
                            from_at: 0,
                            by: 2 * TICK,
                            land: Some(g),
                        },
                    )
                    .unwrap();
                } else {
                    c.carry(
                        who,
                        Track {
                            link: Some(id(5)),
                            line: vec![Vec3::new(0, build.hover_mm * 1000, 0)],
                            speed: 30_000_000,
                            to: g,
                            arrive: Some(Vec3::ZERO),
                            hold: false,
                        },
                    )
                    .unwrap();
                }
                r
            };
            let mut r = launch();
            let c = &mut r.controller;
            let step = c.step(&t.surfaces, TICK, TICK);
            if fits {
                assert!(step.refused.is_empty());
                assert!(c.step(&t.surfaces, TICK, 2 * TICK).refused.is_empty());
                assert_eq!(c.body(who).unwrap().pose.position, Vec3::ZERO);
                assert!(!c.carried(who));
                continue;
            }
            assert_eq!(step.refused[0].1.name, "no-route");
            assert_eq!(c.body(who).unwrap(), &body);
            assert!(!c.carried(who));
            // A recut after departure may not abandon the body mid-crossing.
            let mut r = launch();
            let c = &mut r.controller;
            assert!(c.step(&high.surfaces, TICK, TICK).refused.is_empty());
            let midway = *c.body(who).unwrap();
            assert_ne!(midway.pose.position, from);
            let step = c.step(&t.surfaces, TICK, 2 * TICK);
            assert_eq!(step.refused[0].1.name, "no-route");
            assert_eq!(c.body(who).unwrap(), &midway);
            assert!(c.carried(who));
            assert!(c.step(&high.surfaces, TICK, 3 * TICK).refused.is_empty());
            assert!(!c.carried(who));
            let landed = c.body(who).unwrap();
            assert_eq!(landed.pose.position, Vec3::new(0, build.hover_mm * 1000, 0));
            assert_eq!(landed.pose.support, body.pose.support);
        }
    }
}

/// #8109: a load held across a walker's way, 2 m long and 0.9 m up, its two carriers at its ends, is walked round on
/// ground that rises 0 to 100 mm a metre as on level ground, up it, down it and across, and over a paving 100 mm high on
/// both sides; between two walls that leave no room beside the load it is not passed on any of them. Before, only
/// ground level to the micrometre had a way round: elsewhere the walker went straight on and stood before the load.
#[test]
fn i8109_a_held_load_on_a_slope_is_walked_round_as_on_level_ground() {
    use replica::kinds::sizes::{Build, Size};
    let walls = || {
        let solid = "[0,0,4000,100,0,0,2400]";
        [-1700, 1700]
            .map(|z| boxes("wall", [0, z], [4000, 100], 2400, solid))
            .into()
    };
    let turned = || {
        let solid = "[0,0,100,4000,0,0,2400]";
        [-1700, 1700]
            .map(|x| boxes("wall", [x, 0], [100, 4000], 2400, solid))
            .into()
    };
    let paving = || {
        let paving = |z| Placed {
            name: "paving".into(),
            entry: kit_box("paving", [3000, 100, 3000]),
            at: [0, z],
        };
        vec![paving(-3000), paving(3000)]
    };
    let mut wrong = Vec::new();
    let mut go = |build: Build, what: &str, things: Vec<Placed>, slope, along: bool, open: bool| {
        // The walk's own way is along x (up and down) or along z (across).
        let turn = |[a, b]: [i64; 2]| if along { [a, b] } else { [b, a] };
        for back in [false, true] {
            let (mut t, g, _) = yard_on(
                &things,
                [-9000, -9000, 9000, 9000],
                slope,
                Entries::AtImport,
            );
            t.prepare_classes([build.size]).unwrap();
            let mut r = Runner::new(TICK);
            let held = [-1200, 1200].map(|b| turn([0, b]));
            for (k, p) in (100..).zip(held) {
                let still = stood(&t, g, id(k), p[0], p[1]).expect("ground to stand on");
                r.add_body(common::humanoid(), still).unwrap();
            }
            let um = |p: [i64; 2]| turn(p).map(|v| v * 1000);
            let ends = (um([0, 1000]), um([0, -1000]));
            let mut load = sim::host::Carried::new(
                id(200),
                g,
                ends,
                20_000,
                0,
                Vec3::ZERO,
                vec![id(100), id(101)],
            );
            let ring = [[-20, -1000], [20, -1000], [20, 1000], [-20, 1000]];
            load.outline = Some((ring.map(um), [800_000, 1_000_000]));
            let points = load.points.clone();
            r.carrying(vec![load]);
            let side = if back { 4000 } else { -4000 };
            let [from, to] = [[side, 0], [-side, 0]].map(turn);
            let frame = Frame {
                node: g,
                slot: None,
            };
            let start = Vec3::new(from[0] * 1000, 0, from[1] * 1000);
            let body = t.surfaces_for(build.size).unwrap()[&g]
                .place_built(id(1), frame, start, Quat::IDENTITY, build)
                .expect("ground to start from");
            r.controller
                .add_built(common::humanoid(), body, build)
                .unwrap();
            walk(
                &mut r,
                &mut t,
                body,
                SPEED,
                g,
                Vec3::new(to[0] * 1000, 0, to[1] * 1000),
            )
            .expect("a plan");
            let (mut ticks, mut to_load, mut to_carrier) = (0, i64::MAX, i64::MAX);
            while r.running(id(1)) && ticks < 500 {
                r.tick(&mut t)
                    .unwrap_or_else(|e| panic!("{}: {}", e.name, e.detail));
                let p = r.controller.body(id(1)).unwrap().pose.position;
                let far = |x: i64, z: i64| ((p.x - x).pow(2) + (p.z - z).pow(2)).isqrt() / 1000;
                to_load = points.iter().map(|q| far(q.x, q.z)).fold(to_load, i64::min);
                to_carrier = held
                    .iter()
                    .map(|[x, z]| far(x * 1000, z * 1000))
                    .fold(to_carrier, i64::min);
                ticks += 1;
            }
            let how = r.ended.get(&id(1)).map(|(_, p)| format!("{p:?}"));
            let done = how.as_deref() == Some("Done");
            println!(
                "I8109 {what}, {slope} mm a metre, back {back}, {} of {} mm: {how:?} after {ticks} ticks, nearest \
                 {to_load} mm to a point of the load, {to_carrier} mm to a carrier",
                build.size.name(),
                build.height_mm
            );
            // A walk keeps two radii of 150 mm from each point of a held load and from whoever holds it.
            if done != open || to_load < 300 || to_carrier < 300 {
                wrong.push((
                    what.to_owned(),
                    build,
                    slope,
                    back,
                    how,
                    to_load,
                    to_carrier,
                ));
            }
        }
    };
    let usual = Build::STANDARD;
    let tall = Build {
        height_mm: 2000,
        ..usual
    };
    let wide = Build {
        size: Size::Medium,
        ..usual
    };
    for b in [usual, tall, wide] {
        for slope in [0, 1, 5, 10, 30, 100] {
            go(b, "up and down", Vec::new(), slope, true, true);
            go(b, "across", Vec::new(), slope, false, true);
            go(b, "between walls, up and down", walls(), slope, true, false);
            go(b, "between walls, across", turned(), slope, false, false);
        }
        go(b, "up onto a paving", paving(), 0, true, true);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn headroom_rechecks_alternate_ends_against_the_current_cut() {
    use replica::kinds::sizes::Build;
    use sim::controller::{EndSpot, Track};
    let (t, g, _) = yard(&[overhead(1900)], [-7000, -6000, 7000, 6000]);
    let who = id(2);
    let build = Build {
        height_mm: 1950,
        ..Build::STANDARD
    };
    let body = t.surfaces[&g]
        .place_built(
            who,
            Frame {
                node: g,
                slot: None,
            },
            Vec3::new(-3_000_000, 0, 0),
            Quat::IDENTITY,
            build,
        )
        .unwrap();
    let taken = stood(&t, g, id(3), 3000, 0).unwrap();
    let at = taken.pose.position;
    let free = Vec3::new(0, 0, 3_000_000);
    let mut r = Runner::new(TICK);
    let c = &mut r.controller;
    c.add_built(common::humanoid(), body, build).unwrap();
    c.add_built(common::humanoid(), taken, Build::STANDARD)
        .unwrap();
    c.carry(
        who,
        Track {
            link: Some(id(5)),
            line: vec![at],
            speed: 200_000_000,
            to: g,
            arrive: Some(at),
            hold: true,
        },
    )
    .unwrap();
    c.land_along(
        who,
        vec![
            EndSpot {
                stand: Vec3::ZERO,
                line: free,
            },
            EndSpot {
                stand: free,
                line: free,
            },
        ],
    )
    .unwrap();
    assert!(c.step(&t.surfaces, TICK, TICK).refused.is_empty());
    assert_eq!(c.body(who).unwrap().pose.position, free);
}

/// A walk from `from` to `to` (mm) on `yard_on`'s ground, bodies standing at `standing` (mm) all the while, with no
/// ladder: its places, how it ended, and the least it came to one of them, mm.
fn past_them(
    things: &[Placed],
    slope: i64,
    [from, to]: [[i64; 2]; 2],
    standing: &[[i64; 2]],
) -> (Vec<Vec3>, Option<String>, i64) {
    let (mut t, g, _) = yard_on(things, [-9000, -9000, 9000, 9000], slope, Entries::AtImport);
    let mut r = Runner::new(TICK);
    for (k, p) in (100..).zip(standing) {
        let still = stood(&t, g, id(k), p[0], p[1]).expect("ground to stand on");
        r.add_body(common::humanoid(), still).unwrap();
    }
    let body = stood(&t, g, id(1), from[0], from[1]).expect("ground to start from");
    let goal = Vec3::new(to[0] * 1000, 0, to[1] * 1000);
    walk(&mut r, &mut t, body, SPEED, g, goal).expect("a plan");
    let (mut places, mut least) = (vec![body.pose.position], i64::MAX);
    while r.running(id(1)) && places.len() <= 500 {
        r.tick(&mut t)
            .unwrap_or_else(|e| panic!("{}: {}", e.name, e.detail));
        let p = r.controller.body(id(1)).unwrap().pose.position;
        for s in standing {
            let off = [p.x / 1000 - s[0], p.z / 1000 - s[1]];
            least = least.min((off[0].pow(2) + off[1].pow(2)).isqrt());
        }
        places.push(p);
    }
    let how = r.ended.get(&id(1)).map(|(_, p)| format!("{p:?}"));
    (places, how, least)
}

/// #9252: who may walk over a piece of ground may walk round somebody who stands on it. On ground that rises 0 to 100 mm
/// a metre, up it, down it and across: past somebody straight ahead in the open, past somebody 100 mm outside a walker's
/// own way round the corner of a block, and on a pavement by a wall past somebody whom only a step off its edge and back
/// passes. It takes as long as on level ground, give or take a tenth. Before, any height between the walker and the point
/// beside them shut that way: on a slope it paced to and fro before them, and it never stepped off the pavement.
#[test]
fn i9252_somebody_on_a_slope_is_walked_round_as_on_level_ground() {
    const CORNER: i64 = -2500;
    let solid = "[0,0,2500,2500,0,0,2400]";
    let block = || vec![boxes("block", [0, 0], [2500, 2500], 2400, solid)];
    let by_it = [[500, -5500], [-5500, 500]];
    let street = || {
        let wall = "[0,0,100,6000,0,0,2400]";
        let pavement = kit_box("pavement", [800, 100, 12000]);
        vec![
            boxes("wall", [-500, 0], [100, 6000], 2400, wall),
            Placed {
                name: "pavement".into(),
                entry: pavement,
                at: [0, 0],
            },
        ]
    };
    // Off the corner: as far from it as a walker alone passes it, and 100 mm.
    let off_it = |slope| {
        let (places, ..) = past_them(&block(), slope, by_it, &[]);
        let near = (places.iter())
            .map(|p| [p.x / 1000, p.z / 1000])
            .min_by_key(|p| (p[0] - CORNER).pow(2) + (p[1] - CORNER).pow(2))
            .unwrap();
        let d = [near[0] - CORNER, near[1] - CORNER];
        let l = (d[0].pow(2) + d[1].pow(2)).isqrt().max(1);
        [0, 1].map(|k| near[k] + d[k] * 100 / l)
    };
    let (mut wrong, mut level) = (Vec::new(), std::collections::BTreeMap::new());
    let mut go = |what: &str, things: &[Placed], ends: [[i64; 2]; 2], at: [i64; 2], slope: i64| {
        for back in [false, true] {
            let way = if back { [ends[1], ends[0]] } else { ends };
            let (places, how, least) = past_them(things, slope, way, &[at]);
            let y = || places.iter().map(|p| p.y / 1000);
            println!(
                "I9252 {what}, {slope} mm a metre, back {back}: {how:?} after {} ticks, nearest {least} mm to {at:?}, \
                 heights {:?} to {:?} mm",
                places.len() - 1,
                y().min(),
                y().max()
            );
            let ticks = places.len();
            let as_level = *level.entry((what.to_owned(), back)).or_insert(ticks);
            if how.as_deref() != Some("Done") || least < 290 || ticks > as_level + as_level / 10 {
                wrong.push((what.to_owned(), slope, back, how, least, ticks));
            }
        }
    };
    for slope in [0, 1, 5, 10, 30, 100] {
        go("up and down", &[], [[-4000, 0], [4000, 0]], [0, 0], slope);
        go("across", &[], [[0, -4000], [0, 4000]], [0, 0], slope);
        go("a corner", &block(), by_it, off_it(slope), slope);
    }
    for slope in [0, 50] {
        go(
            "a pavement",
            &street(),
            [[0, -4500], [0, 4500]],
            [0, 0],
            slope,
        );
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The same places are open on a slope as on level ground ([`sim::ground::scene`]'s cut is the same in plan), and on
/// level ground a place is open exactly when a step as long as the way there ends on it: past a wall, a corner, a gap
/// too narrow and under something too low, nothing is.
#[test]
fn i9252_a_slope_opens_nothing_that_is_shut_on_level_ground() {
    let things = || {
        vec![
            boxes(
                "wall",
                [1500, 0],
                [100, 3000],
                2400,
                "[0,0,100,3000,0,0,2400]",
            ),
            boxes(
                "post",
                [-1500, 500],
                [150, 150],
                2400,
                "[0,0,150,150,0,0,2400]",
            ),
            boxes(
                "near",
                [-1500, 1200],
                [150, 150],
                2400,
                "[0,0,150,150,0,0,2400]",
            ),
            boxes(
                "low",
                [0, -2500],
                [1200, 300],
                1500,
                "[0,0,1200,300,0,1000,1500]",
            ),
        ]
    };
    let area = [-9000, -9000, 9000, 9000];
    let on = |slope| yard_on(&things(), area, slope, Entries::AtImport);
    let (level, g, _) = on(0);
    let slopes = [1, 10, 100].map(on);
    // xorshift, so that every run asks the same.
    let mut x = 0x9252_u64;
    let mut draw = |n: i64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        i64::try_from(x % (2 * n as u64 + 1)).unwrap() - n
    };
    let (mut open, mut shut, mut short) = (0, 0, 0);
    for _ in 0..40_000 {
        let from = [draw(4_000), draw(4_000)];
        let Some(b) = stood(&level, g, id(1), from[0], from[1]) else {
            continue;
        };
        let p = b.pose.position;
        let to = [p.x + draw(1_700_000), p.z + draw(1_700_000)];
        let step = |t: &Town, g: Id, b: &Body| {
            let v = Vec3::new(to[0] - p.x, 0, to[1] - p.z);
            let input = ControllerInput {
                velocity: v,
                mode: Mode::Surface,
            };
            sim::controller::Controller::probe(&t.surfaces[&g], b, input, 1_000_000, 0)
                .is_ok_and(|b| [b.pose.position.x, b.pose.position.z] == to)
        };
        let is = level.surfaces[&g].leads_to(&b, to);
        assert_eq!(is, step(&level, g, &b), "level, from {p:?} to {to:?}");
        if is {
            open += 1
        } else {
            shut += 1
        }
        for (t, g, _) in &slopes {
            let Some(b) = stood(t, *g, id(1), from[0], from[1]) else {
                panic!("no ground at {from:?} on a slope")
            };
            assert_eq!(
                t.surfaces[g].leads_to(&b, to),
                is,
                "a slope, from {p:?} to {to:?}"
            );
            short += u64::from(is && !step(t, *g, &b));
        }
    }
    println!("I9252 open {open}, shut {shut}; a step on a slope ends short of {short}");
    assert!(open > 5_000 && shut > 2_000 && short > 5_000);
}

/// `who`, a body `c` has, lies down where it stands, along the way it faces.
fn lies_down(c: &mut sim::controller::Controller, who: Id) {
    use replica::bodies::{Class, SkillShape, Want};
    use sim::controller::{Part, Stance};
    let legs = SkillShape {
        name: replica::encode::Name::new("test:lie").unwrap(),
        claims: vec![Want::All(Class::Locomotion)],
        blocks: Vec::new(),
        cancelled_by: Vec::new(),
    };
    let held = c.claim(who, &legs).unwrap();
    c.set(who, held, Part::Stance(Stance::Lie)).unwrap();
}

/// How somebody of a height walks from `from` (mm) past somebody at `at`, turned by `turned` degrees, who lies along that
/// way, or stands.
struct Passed {
    there: bool,
    ticks: u32,
    /// The nearest it came to their middle, or to their head or feet as they lie there, um.
    nearest: i64,
    /// The farthest off the line x = 0, um, and whether it was ever under a rail.
    out: i64,
    under: bool,
    /// The longest it stood still, ticks.
    stood: u32,
}

struct Past<'a> {
    things: &'a [Placed],
    height: i64,
    at: [i64; 2],
    turned: i64,
    /// Somebody else farther on, who lies or stands as they do: where (mm), and turned by how much.
    beyond: Option<([i64; 2], i64)>,
    lying: bool,
}

impl Past<'_> {
    /// Along the way to the first of `goals`, and from one to the next on a route the world gives it 0.3 m before.
    fn goes(&self, from: [i64; 2], goals: &[[i64; 2]]) -> Passed {
        use sim::walk::World;
        let (mut t, g, _) = yard(self.things, [-7000, -7000, 7000, 7000]);
        let build = of_height(self.height);
        let frame = Frame {
            node: g,
            slot: None,
        };
        let on = |[x, z]: [i64; 2]| Vec3::new(x * 1000, 0, z * 1000);
        let along = Quat::from_yaw_mdeg(self.turned * 1000).unwrap();
        let walker = t.surfaces_for(build.size).unwrap()[&g]
            .place_built(id(2), frame, on(from), Quat::IDENTITY, build)
            .unwrap();
        let other = t.surfaces[&g]
            .place(id(3), frame, on(self.at), along)
            .unwrap();
        let mut r = Runner::new(TICK);
        let c = &mut r.controller;
        c.add_built(common::humanoid(), walker, build).unwrap();
        c.add(common::humanoid(), other).unwrap();
        if self.lying {
            lies_down(c, id(3));
        }
        if let Some((at, turned)) = self.beyond {
            let along = Quat::from_yaw_mdeg(turned * 1000).unwrap();
            let further = t.surfaces[&g].place(id(4), frame, on(at), along).unwrap();
            let c = &mut r.controller;
            c.add(common::humanoid(), further).unwrap();
            if self.lying {
                lies_down(c, id(4));
            }
        }
        let end = along.rotate(Vec3::new(570_000, 0, 0)).unwrap();
        let mut goals = goals.iter().map(|p| on(*p));
        let mut to = goals.next().unwrap();
        walk(&mut r, &mut t, walker, SPEED, g, to).expect("a plan");
        let mut w = Passed {
            there: false,
            ticks: 0,
            nearest: i64::MAX,
            out: 0,
            under: false,
            stood: 0,
        };
        let (mut was, mut still) = (on(from), 0);
        while !r.runs.is_empty() && w.ticks < 600 {
            r.tick(&mut t).unwrap();
            w.ticks += 1;
            let body = *r.controller.body(id(2)).unwrap();
            let p = body.pose.position;
            still = if p == was { still + 1 } else { 0 };
            (was, w.stood) = (p, w.stood.max(still));
            w.under |= under_a_rail(p);
            w.out = w.out.max(p.x.abs());
            let q = r.controller.body(id(3)).unwrap().pose.position;
            for k in [-1, 0, 1] {
                let d = [p.x - q.x - k * end.x, p.z - q.z - k * end.z];
                w.nearest = w.nearest.min((d[0].pow(2) + d[1].pow(2)).isqrt());
            }
            if common::dist(p, to) < 300_000
                && let Some(next) = goals.next()
            {
                to = next;
                r.route(id(2), &t.plan(&body, g, to).expect("a plan"));
            }
        }
        w.there = arrived(&r, id(2)).is_some();
        w
    }
}

/// #10258 beside #8145: a body of 2.00 m goes through the strip between two rails too low for it, where somebody lies.
/// Never under a rail; and wherever it comes through past one who stands there, it does past one who lies: a step that
/// their head or feet bend at a rail is refused, and that ends no walk. One who lies along a rail it passes without
/// stepping over them, and it goes along the edge itself where that is what is left.
#[test]
fn headroom_along_a_rail_past_somebody_who_lies_beside_it() {
    let things = [boxes("rails", [0, 0], [900, 1550], 2000, RAILS)];
    // As far off the strip's middle as it can walk: up to its room from a rail.
    const EDGE: i64 = 457_000;
    let (mut n, mut wrong, mut edge, mut late) = (0, Vec::new(), 0, 0);
    let (mut along, mut nearest, mut stood_still) = (0, i64::MAX, 0);
    for lies in (-460..=460_i64).step_by(40) {
        for turned in [0, 10, 20, 30, 45, 60, 75, 90, 105, 120, 135, 150, 160, 170] {
            let goes = |lying| {
                let past = Past {
                    things: &things,
                    height: 2000,
                    at: [lies, 0],
                    turned,
                    beyond: None,
                    lying,
                };
                past.goes([0, -1833], &[[0, 1740]])
            };
            let (w, stood) = (goes(true), goes(false));
            n += 1;
            let beside = (75..=105).contains(&turned) && (100..=340).contains(&lies.abs());
            if beside {
                along += 1;
                nearest = nearest.min(w.nearest);
            }
            edge += u32::from(w.there && w.out > EDGE && w.nearest >= 300_000);
            late += u32::from(w.ticks > stood.ticks + 40);
            stood_still = stood_still.max(w.stood);
            // Held at a rail it finds its way on within 5 s.
            let held = w.stood >= 100;
            if w.under || held || stood.there && !w.there || beside && w.nearest < 300_000 {
                wrong.push(format!(
                    "lying at {lies} turned {turned}: there {}, {} ticks ({} past one who stands), nearest {} um, out to {} um, under {}, stood {} ticks",
                    w.there, w.ticks, stood.ticks, w.nearest, w.out, w.under, w.stood
                ));
            }
        }
    }
    println!(
        "#10258 {n} ways to lie between two rails: {} wrong, {late} over 2 s longer, {edge} along a rail's edge and clear of \
         them; {along} along a rail, nearest {nearest} um; the longest stand {stood_still} ticks",
        wrong.len()
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(edge >= 3 && along >= 20, "{edge} {along}");
}

/// #10258 beside #8145: between the same rails, with a second person lying farther on. Who has just come into sight pushes
/// a walker aside for a moment, toward a rail it may be: a step only that push bent, and refused, ends no walk either.
/// These are the 19 of 40,000 such ways chosen by chance that ended so before, within 4 s of setting off.
#[test]
fn headroom_along_a_rail_past_one_who_lies_and_another_farther_on() {
    let things = [boxes("rails", [0, 0], [900, 1550], 2000, RAILS)];
    // From x, where the one lies and turned by how much, the other likewise, and to x (mm, degrees).
    let ways: [(i64, [i64; 2], i64, [i64; 2], i64, i64); 19] = [
        (339, [-426, 216], 91, [124, 2373], 48, 141),
        (100, [216, 614], 18, [-185, 2477], 77, -394),
        (337, [130, -874], 72, [30, 68], 25, -319),
        (-71, [-100, 347], 74, [109, 2391], 147, 252),
        (254, [183, -177], 162, [-194, 1012], 89, -260),
        (299, [58, -898], 87, [-84, 1283], 72, -239),
        (355, [144, 543], 72, [-142, 2407], 121, -199),
        (-328, [-132, -874], 86, [-472, 80], 48, -133),
        (-336, [-118, -870], 86, [-204, -110], 86, -399),
        (380, [82, 571], 102, [205, 2550], 124, 317),
        (72, [28, 564], 179, [-189, 2432], 88, -219),
        (-231, [-115, -870], 86, [-334, 18], 173, -303),
        (-308, [302, 454], 113, [-68, 2415], 107, -194),
        (391, [-473, 427], 107, [103, 2422], 139, 13),
        (125, [210, 379], 93, [-209, 2547], 4, -249),
        (379, [68, -876], 92, [-379, 1308], 150, -300),
        (-282, [-124, 598], 115, [97, 2423], 137, 141),
        (-328, [-120, -888], 83, [466, 822], 155, -383),
        (283, [214, 603], 84, [-45, 2410], 176, -347),
    ];
    let mut wrong = Vec::new();
    for (from, at, turned, beyond, beyond_turned, to) in ways {
        let past = Past {
            things: &things,
            height: 2000,
            at,
            turned,
            beyond: Some((beyond, beyond_turned)),
            lying: true,
        };
        let w = past.goes([from, -1833], &[[to, 3600]]);
        if w.under || !w.there {
            wrong.push(format!(
                "from {from} past {at:?} and {beyond:?}: there {}, {} ticks, under {}",
                w.there, w.ticks, w.under
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// #10258: the world gives a walk another route, to a goal farther on, 0.9 m before somebody who lies half in its way. How
/// near it came to the old goal is no measure for the new one: it goes round their head and feet as one sent there at
/// first does.
#[test]
fn i10258_on_a_new_route_it_goes_round_who_lies_as_on_its_first() {
    let mut wrong = Vec::new();
    for x in [-300, 300] {
        for turned in [0, 20, 160] {
            let past = Past {
                things: &[],
                height: 1750,
                at: [x, 0],
                turned,
                beyond: None,
                lying: true,
            };
            let first = past.goes([0, -3000], &[[0, 3000]]);
            let again = past.goes([0, -3000], &[[0, -600], [0, 3000]]);
            let line = format!(
                "lying at {x} turned {turned}: {} ticks, nearest {} um; on a second route {} ticks, {} um",
                first.ticks, first.nearest, again.ticks, again.nearest
            );
            println!("#10258 {line}");
            let as_first = again.nearest + 50_000 >= first.nearest;
            if !(first.there && again.there && as_first && again.ticks <= first.ticks + 10) {
                wrong.push(line);
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// #10258 beside #9252: two walk toward each other, and somebody lies between them. On a slope as on level ground both
/// arrive, no more than 2 s after two who pass somebody standing there, and never through each other. Across the slope
/// they keep as far from the head and the feet as on level ground. Up and down it they are both sent by one point at a seam
/// of the terrain, whoever is there: that takes them longer than level ground does.
#[test]
fn i10258_two_go_round_one_who_lies_between_them_on_a_slope_too() {
    // Ticks until both are there, how each ended, the least either came to the middle, the head or the feet, and the
    // least they came to each other, mm.
    let go = |slope: i64, ends: [[i64; 2]; 2], turned: i64, lying: bool| {
        let (mut t, g, _) = yard_on(&[], [-7000, -7000, 7000, 7000], slope, Entries::AtImport);
        let frame = Frame {
            node: g,
            slot: None,
        };
        let along = Quat::from_yaw_mdeg(turned * 1000).unwrap();
        let lies = t.surfaces[&g]
            .place(id(100), frame, Vec3::ZERO, along)
            .unwrap();
        let mut r = Runner::new(TICK);
        r.controller.add(common::humanoid(), lies).unwrap();
        if lying {
            lies_down(&mut r.controller, id(100));
        }
        for (who, [from, to]) in [(id(1), ends), (id(2), [ends[1], ends[0]])] {
            let body = stood(&t, g, who, from[0], from[1]).expect("ground to start from");
            let goal = Vec3::new(to[0] * 1000, 0, to[1] * 1000);
            walk(&mut r, &mut t, body, SPEED, g, goal).expect("a plan");
        }
        let end = along.rotate(Vec3::new(570_000, 0, 0)).unwrap();
        let far = |a: Vec3, b: Vec3| (a.x - b.x).pow(2) + (a.z - b.z).pow(2);
        let (mut ticks, mut near, mut apart) = (0, i64::MAX, i64::MAX);
        while !r.runs.is_empty() && ticks < 600 {
            r.tick(&mut t).unwrap();
            ticks += 1;
            let at = [id(1), id(2)].map(|w| r.controller.body(w).unwrap().pose.position);
            for p in at {
                for k in [-1, 0, 1] {
                    near = near.min(far(p, Vec3::new(k * end.x, 0, k * end.z)));
                }
            }
            apart = apart.min(far(at[0], at[1]));
        }
        let there = [id(1), id(2)].map(|w| arrived(&r, w).is_some());
        let mm = |d2: i64| d2.isqrt() / 1000;
        (ticks, there == [true; 2], mm(near), mm(apart))
    };
    let mut wrong = Vec::new();
    for (ends, across) in [
        ([[-4000, 0], [4000, 0]], false),
        ([[0, -4000], [0, 4000]], true),
    ] {
        for turned in [0, 45, 90, 135] {
            let level = go(0, ends, turned, true);
            for slope in [0, 30, 100] {
                let stands = go(slope, ends, turned, false);
                let (ticks, there, near, apart) = go(slope, ends, turned, true);
                let line = format!(
                    "from {ends:?} past one turned {turned}, {slope} mm a metre: there {there} after {ticks} ticks ({} past \
                     one who stands), nearest {near} mm to them ({} on level ground), {apart} mm to each other",
                    stands.0, level.2
                );
                println!("#10258 {line}");
                let as_level = !across || near + 30 >= level.2 && ticks <= level.0 + 20;
                if !there || ticks > stands.0 + 40 || !as_level || apart < 290 {
                    wrong.push(line);
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
