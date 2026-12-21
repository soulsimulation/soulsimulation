//! #9283: a ladder's row is written when its thing is placed, and a release can change the kind's text after it. A world
//! seeded with a loft whose ladder has rungs in one place, then served with the kind's rungs moved, climbs the loft that
//! already stands on the new rungs. A loft given a ladder of its own keeps that ladder's. Served by `worldd serve` from
//! `worldd seed`; a Soul walks up through the world's socket, and every reading is from the world's log.

use std::path::Path;
use std::process::Command;

use replica::rules::json;

use super::*;
use crate::body_steps::parts;
use crate::put_on_a_floor::{Client as Seat, bodies, connect, serve as serve_dir};

/// The lofts' places, mm: one with its kind's ladder, one with a ladder of its own.
const KINDS: [i64; 2] = [-16_000, -8_000];
const OWN: [i64; 2] = [16_000, -8_000];
/// The rungs' heights, mm: as the kind's text had them at the seeding, as it has them when served, and the own ladder's.
const WAS: [i64; 7] = [300, 700, 1_100, 1_500, 1_900, 2_300, 2_700];
const NOW: [i64; 9] = [250, 550, 850, 1_150, 1_450, 1_750, 2_050, 2_350, 2_650];
const ITS_OWN: [i64; 5] = [400, 900, 1_400, 1_900, 2_400];

/// Rungs `at` these heights on the front face, 1.5 m from the loft's middle.
fn rungs(at: &[i64]) -> String {
    let rows: Vec<String> = at.iter().map(|y| format!("[0, {y}, 1500]")).collect();
    format!("[{}]", rows.join(", "))
}

/// A loft 3 m up, 3 m square, with a ladder up its front.
fn entry(at: &[i64]) -> String {
    format!(
        r#"{{"format": "souls-entry/1", "kind": "eden:loft", "owner": "thing",
            "geometry": {{"bounds_mm": [3000, 3000, 3000],
                          "floors": [{{"top_mm": 3000, "size_mm": [3000, 3000]}}],
                          "ladders": [{{"face": "front", "bottom_mm": 0, "top_mm": 3000, "run_mm": 600,
                                        "holds_mm": {}}}]}}}}"#,
        rungs(at)
    )
}

fn facts() -> String {
    let mut f = json::parse(&testworld::generate(1, 0).expect("the test world").text).unwrap();
    let Json::Obj(top) = &mut f else {
        panic!("facts")
    };
    let loft = |id: &str, [x, z]: [i64; 2], own: &str| {
        json::parse(&format!(
            r#"{{"id":"{id}","def":"core-loft@1","ref":"core-loft@1","parent":null,"pose":[{x},0,{z},0],
                "world":[{x},0,{z},0],"scale_ppm":1000000,"name":"{id}","solids":[]{own}}}"#
        ))
        .unwrap()
    };
    // Its foot 800 mm out, not the kind's 600: a line of its own.
    let own = format!(
        r#","floors":[{{"level":1,"y":3000,"polygon":[[-1500,-1500],[1500,-1500],[1500,1500],[-1500,1500]]}}],
            "stairs":[{{"id":"own-ladder","kind":"ladder","from":0,"to":1,"path":[[0,2300],[0,2300],[0,1500]],
                        "width":900,"y0":0,"y1":3000,"holds":{}}}]"#,
        rungs(&ITS_OWN)
    );
    for (key, value) in top.iter_mut() {
        match (key.as_str(), value) {
            ("kinds", Json::Arr(a)) => a.push(
                json::parse(&format!(
                    r#"{{"ref":"core-loft@1","hash":"{:064x}","name":"eden:loft","form":"point","layer":"solid","door":false,"mesh":false}}"#,
                    0x9283_0000u64
                ))
                .unwrap(),
            ),
            ("things", Json::Arr(a)) => {
                a.push(loft("kinds", KINDS, ""));
                a.push(loft("own", OWN, &own));
            }
            _ => {}
        }
    }
    f.to_json()
}

/// The heights of the line of holds each climb of `body` was published with, mm, between its foot and its landing.
fn climbed(dir: &Path, body: Id) -> Vec<Vec<i64>> {
    let list = |v: &Value| match v {
        Value::Array(a) => a.clone(),
        _ => panic!("a list: {v:?}"),
    };
    let mut out = Vec::new();
    for ev in parts(dir)
        .into_iter()
        .flat_map(|p| p.effects)
        .filter(|e| e.envelope.node == body)
        .flat_map(|e| e.events.unwrap_or_default())
    {
        let Some(Value::Map(r)) = ev.fields.get(&3) else {
            continue;
        };
        let Some(Value::Map(h)) = r.get(&11) else {
            continue;
        };
        let line: Vec<i64> = list(&h[&2])
            .iter()
            .map(|p| match &list(p)[1] {
                Value::Uint(y) => (*y as i64 + 500) / 1_000,
                Value::Nint(_) => 0,
                y => panic!("a height: {y:?}"),
            })
            .collect();
        out.push(line[1..line.len() - 1].to_vec());
    }
    out
}

#[test]
fn i9283_a_standing_things_ladder_is_climbed_on_its_kinds_rungs_as_they_are_now() {
    let d = std::env::temp_dir().join(format!("moved-rungs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let (entries, dir) = (d.join("entries"), d.join("w"));
    std::fs::create_dir_all(&entries).unwrap();
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    std::fs::copy(
        kinds.join("body/humanoid.json"),
        entries.join("humanoid.json"),
    )
    .unwrap();
    std::fs::write(entries.join("loft.json"), entry(&WAS)).unwrap();
    let text = facts();
    std::fs::write(d.join("facts.json"), &text).unwrap();
    let seeded = Command::new(env!("CARGO_BIN_EXE_worldd"))
        .args(["seed", "--facts"])
        .arg(d.join("facts.json"))
        .arg("--dir")
        .arg(&dir)
        .arg("--entries")
        .arg(&entries)
        .args(["--souls", "0", "--at", "0,14"])
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&seeded.stderr);
    assert!(seeded.status.success(), "seed: {said}");
    // A release: the kind's rungs moved, the lofts as they stood.
    let kept = dir.join("entries/eden.loft.json");
    assert!(kept.is_file(), "the entry the world was seeded with");
    std::fs::write(&kept, entry(&NOW)).unwrap();
    let im = import_eden::load_with(&text, &[("eden:loft".to_owned(), entry(&WAS))])
        .expect("the facts load");
    let served = serve_dir(&dir);
    let soul = Id::new(Scope([0xc1; 16]), 1).unwrap();
    let mut a: Seat = connect(&dir, Actor::Soul(soul), im.nodes["world"].scope());
    a.act(JOIN, None, BTreeMap::new()).expect("born");
    let body = *bodies(&dir).last().expect("its body");
    let mut got = Vec::new();
    for loft in ["kinds", "own"] {
        let mut names = im.nodes.iter();
        let top = names.find(|(n, _)| **n == format!("{loft}/floor-1"));
        let top = *top.expect("the loft's floor").1;
        a.walk(top, [0, 3_000, 0]);
        got.push(climbed(&dir, body).pop().expect("a climb's record"));
        println!("#9283 {loft}: rungs at {:?}", got.last());
    }
    assert_eq!(got[0], NOW, "the kind's rungs as they are now");
    assert_eq!(got[1], ITS_OWN, "a ladder of its own keeps its rungs");
    drop((a, served));
    let _ = std::fs::remove_dir_all(&d);
}
